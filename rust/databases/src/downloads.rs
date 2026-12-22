//! Downloads of the online entries' files (databases.py's download, item, _conf_for and the list-only answers): Use,
//! Preview and Other measurements fetch an entry's files when they need them, into the downloads folder, each
//! database in a folder of its own, and use a whole copy already there again, offline too. Also one entry looked up
//! by its id, with the words when the lists no longer have it, and what Use and Preview answer for an entry the app
//! can't download.
//!
//! - What is fetched: AutoEq's CSV; a graph site's target from modernGraphTool's own targets folder, else the graph
//!   tool's targets/ folder, else beside the measurements; a measurement's channels as the site's settings name them
//!   (8 at most), its numbered samples first (20 at most), then plain names, in the data folder or its measurements/
//!   folder (the one that worked is tried first next time). 8 requests at a time.
//! - The names: "<name>[ [<own>]] (<tag>)[ <n>] <channel><sample>.txt", "<name> Target (<tag>).txt", AutoEq's
//!   "<name> (<tag>).csv", made safe for Windows ("<own>": the file of an entry whose name another entry of its
//!   database has). A whole path stays within 259 characters, Windows' limit while its long paths are off (Windows 11
//!   Home's default): the database's folder and the file's name are cut to fit.
//! - A copy from before is used when it is a whole curve (32 points, as the caller counts them: This PC's check);
//!   one with fewer is fetched again. A file is written in one step: an interrupted download leaves no half file.
//! - A graph site that answers every address of an entry with HTTP 401 or 403 refuses other programs: it is list
//!   only from then on (lists_only.rs), and the Use goes on with the trace from its website. Never AutoEq (GitHub).
//!   A 404, a time-out, a network error or a page that is not a curve is no refusal. A download the website answered
//!   takes the mark away; one from the copies on this PC alone keeps it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use base::files::{self, TextOptions};
use base::pyjson::Value;
use base::words::{self, Call};
use net::{Limits, url};
use serde::Serialize;
use sha1::{Digest, Sha1};
use ts_rs::TS;

use crate::lists::{Entry, Lists, Ref, lock};
use crate::lists_py::{py_str, truthy, type_name};
use crate::lists_read::{MAX_CHANNELS, MAX_SAMPLES};
use crate::lists_sites::{folder_name, norm_url};

/// Characters of a whole path that Windows takes while its long paths are off (Windows 11 Home's default).
pub const PATH_MAX: usize = 259;
/// An entry's files fetched at the same time.
pub const FILES_AT_A_TIME: usize = 8;
/// Points a curve file needs to be whole.
const WHOLE: usize = 32;
/// Characters kept for the longest ending of a file's name: " 12 <a channel of 20 characters>20.txt".
const ENDING: usize = 40;
/// Characters kept for a file's name while the database's folder is named.
const NAME_ROOM: usize = 24;
/// The shortest name a database's folder or a file is cut to.
const SHORTEST: usize = 12;
/// The longest name of a database's folder or of a file.
const LONGEST: usize = 110;

/// An entry the lists no longer have (they were made again since Find… listed it).
pub const NOT_FOUND: &str =
    "Entry not found in the database lists. Click Update the lists in Find… › Sources…, then try again.";
/// A database whose lists hold no settings of its graph tool.
pub const NO_DATA: &str = "Database data is missing. Click Update the lists in Find… › Sources….";

/// Find…'s words for Use or Preview on an entry of a list-only database (1.7.17's name Use: its rows have Trace now, the
/// owner's decision of 2026-12-18).
pub fn browse_note(site: &str) -> String {
    format!("{site} blocks direct downloads. Click Trace to open the page and trace the graph.")
}

/// Use's words when the database refused the download just now: the Use goes on with the trace.
pub fn refused_note(site: &str) -> String {
    format!("{site} blocks direct downloads. Opening the page to trace the graph instead.")
}

/// What Use and Preview answer for an entry the app can't download (`list_only` in their answers): the entry, which
/// Find… then traces from its website, and the words said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct ListOnly {
    pub id: String,
    pub message: String,
}

/// Why a download gave no files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadError {
    /// The app can't download the entry: its database is list only, or it refused the download just now.
    ListOnly(ListOnly),
    /// Offline, with no whole copy on this PC.
    Offline(String),
    /// A part that the entry or its database's settings lack (a damaged lists file): 1.7.17 said "Missing <part>".
    Missing(String),
    /// The app's words (the entry gone, its database's data missing, the path too long, the file missing on the
    /// site, a download that failed), Python's words for a part of the wrong type (a damaged lists file), or the
    /// system's for a file that couldn't be written.
    Words(String),
}

impl std::fmt::Display for DownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DownloadError::ListOnly(lo) => f.write_str(&lo.message),
            DownloadError::Offline(words) | DownloadError::Words(words) => f.write_str(words),
            DownloadError::Missing(part) => write!(f, "Missing {part}"),
        }
    }
}

impl std::error::Error for DownloadError {}

/// One entry for the wait for a graph screenshot (db_entry): its names, its database, the link that opens it on the
/// website (list only), and whether that link is only the database's page, where the window says to select the
/// entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct EntryInfo {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub sub: String,
    pub tag: String,
    pub site: String,
    pub site_url: String,
    pub link: Option<String>,
    pub site_page: bool,
}

impl Lists {
    /// One entry by its id, or the words when the lists no longer have it.
    pub fn item(&self, id: &str) -> Result<Entry, String> {
        self.entry(id).ok_or_else(|| NOT_FOUND.to_owned())
    }

    /// One entry by its id for the wait for a graph screenshot, from the lists in memory (no internet).
    pub fn entry_info(&self, id: &str) -> Result<EntryInfo, String> {
        let it = self.item(id)?;
        let site_page = it.link.as_deref().is_some_and(|l| !l.is_empty() && norm_url(l) == norm_url(&it.site_url));
        Ok(EntryInfo {
            id: it.id,
            kind: it.kind,
            name: it.name,
            sub: it.sub,
            tag: it.tag,
            site: it.site,
            site_url: it.site_url,
            link: it.link,
            site_page,
        })
    }

    /// Preview's answer for an entry it can't download: it names Find…'s Trace, also after a refusal just now (Preview
    /// opens no website, so it doesn't say it does).
    pub fn preview_list_only(&self, lo: &ListOnly) -> Result<ListOnly, String> {
        let it = self.item(&lo.id)?;
        Ok(ListOnly { id: lo.id.clone(), message: browse_note(&it.site) })
    }
}

/// What one address answered: a file (a whole curve or not), or a failure with the server's HTTP status if it sent
/// one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Sent,
    Failed(Option<u16>),
}

/// One try: the folder under the site's data folder it looks in (measurements only), and the files it fetches, each
/// (address, path).
type Try = (Option<&'static str>, Vec<(String, PathBuf)>);

/// The downloads of the online entries' files, into the downloads folder (installed: %LOCALAPPDATA%\AutoEQ
/// Studio\downloads).
pub struct Downloads {
    lists: Arc<Lists>,
    folder: PathBuf,
    /// For each graph site, the folder under its data folder where its measurements turned out to be ("" or
    /// "measurements/"): tried first next time.
    found_in: Mutex<HashMap<String, String>>,
}

/// Characters of the folder's path with a "\" after it (os.path.join(folder, "")): code points, as 1.7.17 counted.
fn joined_len(folder: &Path) -> isize {
    let text = folder.to_string_lossy();
    let n = text.chars().count() as isize;
    if text.ends_with(['\\', '/']) { n } else { n + 1 }
}

/// The first 6 hexadecimal digits of the text's sha1: the own part of an AutoEq entry's name.
fn hex6(text: &str) -> String {
    Sha1::digest(text.as_bytes()).iter().take(3).map(|b| format!("{b:02x}")).collect()
}

/// A part of the database's settings, or "Missing <part>" (a damaged lists file).
fn part<'a>(conf: &'a Value, key: &str) -> Result<&'a Value, DownloadError> {
    conf.get(key).ok_or_else(|| DownloadError::Missing(key.to_owned()))
}

/// `value + rest` as Python adds them: an address joined, or Python's words for a value that is no text.
fn add_text(value: &Value, rest: &str) -> Result<String, DownloadError> {
    match value {
        Value::Str(s) => Ok(format!("{s}{rest}")),
        Value::List(_) => Err(DownloadError::Words("can only concatenate list (not \"str\") to list".to_owned())),
        other => {
            Err(DownloadError::Words(format!("unsupported operand type(s) for +: '{}' and 'str'", type_name(other))))
        }
    }
}

/// The site's channels as its settings name them (conf["channels"][:8]), each as Python's str() writes it.
fn channels_of(conf: &Value) -> Result<Vec<String>, DownloadError> {
    match part(conf, "channels")? {
        Value::List(l) => Ok(l.iter().take(MAX_CHANNELS).map(py_str).collect()),
        // (a text is a list of its characters to Python)
        Value::Str(s) => Ok(s.chars().take(MAX_CHANNELS).map(String::from).collect()),
        // (Python 3.12 and later look a slice up as a key of an object: a KeyError, which 1.7.17 said as "Missing …")
        Value::Dict(_) => Err(DownloadError::Missing(format!("slice(None, {MAX_CHANNELS}, None)"))),
        other => Err(DownloadError::Words(format!("'{}' object is not subscriptable", type_name(other)))),
    }
}

/// A count of samples as Python's `isinstance(v, int) and v > 0` takes it (True is 1).
fn positive(v: Option<&Value>) -> Option<i64> {
    match v {
        Some(Value::Int(n)) if *n > 0 => Some(*n),
        Some(Value::Bool(true)) => Some(1),
        Some(Value::BigInt(t)) if !t.starts_with('-') => Some(i64::MAX),
        _ => None,
    }
}

impl Downloads {
    /// The downloads of these lists' entries into `folder`.
    pub fn new(lists: Arc<Lists>, folder: PathBuf) -> Downloads {
        Downloads { lists, folder, found_in: Mutex::new(HashMap::new()) }
    }

    pub fn lists(&self) -> &Arc<Lists> {
        &self.lists
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The entry's files on this PC (a whole copy from before, else downloaded now), sorted, and the entry.
    /// `count_points` counts a text's curve points (This PC's check; called on the download's own threads).
    pub fn download(
        &self,
        id: &str,
        count_points: &(dyn Fn(&str) -> usize + Sync),
    ) -> Result<(Vec<PathBuf>, Entry), DownloadError> {
        let it = self.lists.item(id).map_err(DownloadError::Words)?;
        if it.link.as_deref().is_some_and(|l| !l.is_empty()) {
            return Err(DownloadError::ListOnly(ListOnly { id: it.id.clone(), message: browse_note(&it.site) }));
        }
        // (the database's folder cut only when the path would pass Windows' limit, room kept for the file's name)
        let room_for_folder = PATH_MAX as isize - joined_len(&self.folder) - (ENDING + NAME_ROOM) as isize;
        let folder = self
            .folder
            .join(folder_name(&it.site, room_for_folder.clamp(SHORTEST as isize, LONGEST as isize) as usize));
        files::make_folder(&folder).map_err(|e| DownloadError::Words(words::os_words(&e, Call::Windows, &folder)))?;
        let missing_ref = || DownloadError::Missing("ref".to_owned());
        // (another entry of that database has this name: told apart by its file, or for AutoEq's by its address)
        let own = if it.dup {
            let r = it.reference.as_ref().ok_or_else(missing_ref)?;
            match r.file.as_deref() {
                Some(f) if !f.is_empty() => f.to_owned(),
                _ => hex6(r.url.as_deref().unwrap_or("")),
            }
        } else {
            String::new()
        };
        // (the name cut to the room its folder leaves: a path over 259 characters made Use fail with Windows' words,
        // "No such file or directory")
        let room = PATH_MAX as isize - joined_len(&folder) - ENDING as isize;
        if room < SHORTEST as isize {
            return Err(DownloadError::Words(format!(
                "The downloads folder's path is too long for {}'s files. Choose a folder for your files with a shorter \
                 path in Settings › Your files.",
                it.site
            )));
        }
        let longest = (room as usize).min(LONGEST);
        let own = if own.is_empty() { own } else { format!(" [{own}]") };
        let label = folder_name(&format!("{}{own} ({})", it.name, it.tag), longest);
        let r = it.reference.as_ref().ok_or_else(missing_ref)?;
        let tries = match &r.url {
            Some(address) => vec![(None, vec![(address.clone(), folder.join(format!("{label}.csv")))])],
            None if it.kind == "target" => self.target_tries(&it, r, &folder, longest)?,
            None => self.measurement_tries(&it, r, &folder, &label)?,
        };
        // (1.7.17's guard, kept: no input reaches its words, here or in 1.7.17, as each name is made safe and ends in
        // .txt or .csv, and inside() compares the paths as text)
        if !tries.iter().all(|(_, jobs)| jobs.iter().all(|(_, path)| files::inside(path, &folder))) {
            return Err(DownloadError::Words(format!(
                "{} referenced files outside its download folder, so they were skipped for safety",
                it.site
            )));
        }
        let answers = Mutex::new(Vec::new());
        let mut got = Vec::new();
        for (sub, jobs) in &tries {
            got = self.fetch_all(jobs, count_points, &answers)?;
            if !got.is_empty() {
                if let Some(sub) = sub {
                    lock(&self.found_in).insert(it.site_url.clone(), (*sub).to_owned());
                }
                break;
            }
        }
        let answers = answers.into_inner().unwrap_or_else(|e| e.into_inner());
        if got.is_empty() {
            return Err(self.failed(&it, r, &answers));
        }
        // (a new try after the 7 days: the website answered, so the database downloads again)
        if answers.contains(&Answer::Sent) && self.lists.refusals().contains_key(&norm_url(&it.site_url)) {
            self.lists.keep_refusal(&it.site_url, false);
        }
        got.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
        Ok((got, it))
    }

    /// The settings of the entry's database's graph tool, from the lists as last loaded.
    fn conf_for(&self, it: &Entry) -> Result<Value, DownloadError> {
        match self.lists.conf(&it.site_url) {
            Some(conf) if truthy(&conf) => Ok(conf),
            _ => Err(DownloadError::Words(NO_DATA.to_owned())),
        }
    }

    /// A target's tries: modernGraphTool's targets folder, then the graph tool's targets/ folder, then beside the
    /// measurements; one file each.
    fn target_tries(&self, it: &Entry, r: &Ref, folder: &Path, longest: usize) -> Result<Vec<Try>, DownloadError> {
        let conf = self.conf_for(it)?;
        let file = url::quote(r.file.as_deref().ok_or_else(|| DownloadError::Missing("file".to_owned()))?);
        let path = folder.join(format!("{}.txt", folder_name(&format!("{} Target ({})", it.name, it.tag), longest)));
        let mut tries = Vec::new();
        if let Some(own) = conf.get("targets_base").filter(|v| truthy(v)) {
            tries.push((None, vec![(add_text(own, &format!("{file}.txt"))?, path.clone())]));
        }
        let base = part(&conf, "base")?;
        tries.push((None, vec![(add_text(base, &format!("targets/{file}.txt"))?, path.clone())]));
        tries.push((None, vec![(add_text(base, &format!("{file}.txt"))?, path)]));
        Ok(tries)
    }

    /// A measurement's tries: in the folder that worked last for its database first, its numbered samples, then plain
    /// names; each try one file per channel of each of its files.
    fn measurement_tries(&self, it: &Entry, r: &Ref, folder: &Path, label: &str) -> Result<Vec<Try>, DownloadError> {
        let conf = self.conf_for(it)?;
        let n = r.samples.filter(|&n| n > 0).or_else(|| positive(conf.get("samples"))).unwrap_or(0).min(MAX_SAMPLES);
        let numbered: Vec<String> = (1..=n).map(|k| k.to_string()).collect();
        let mut names: Vec<String> = match &r.files {
            Some(fs) if !fs.is_empty() => fs.clone(),
            _ => vec![r.file.clone().ok_or_else(|| DownloadError::Missing("file".to_owned()))?],
        };
        names.truncate(MAX_SAMPLES as usize);
        let channels = channels_of(&conf)?;
        // (1.7.17 read the address's first part only for a file to fetch: with no channel, none is missed)
        let base = if channels.is_empty() { None } else { Some(part(&conf, "base")?) };
        let found = lock(&self.found_in).get(&it.site_url).cloned().unwrap_or_default();
        let subs = if found == "measurements/" { ["measurements/", ""] } else { ["", "measurements/"] };
        let sample_sets =
            if numbered.is_empty() { vec![vec![String::new()]] } else { vec![numbered, vec![String::new()]] };
        let mut tries = Vec::new();
        for sub in subs {
            for smp in &sample_sets {
                let mut jobs = Vec::new();
                for (i, f) in names.iter().enumerate() {
                    let number = if names.len() > 1 { format!(" {}", i + 1) } else { String::new() };
                    for ch in &channels {
                        // (the channel's name comes from the site's settings: made safe for the file's name)
                        let safe = files::safe_name(ch, "", 20, true);
                        for s in smp {
                            let Some(base) = base else { continue };
                            let address = add_text(base, &format!("{sub}{}.txt", url::quote(&format!("{f} {ch}{s}"))))?;
                            jobs.push((address, folder.join(format!("{label}{number} {safe}{s}.txt"))));
                        }
                    }
                }
                tries.push((Some(sub), jobs));
            }
        }
        Ok(tries)
    }

    /// One try's files, 8 at a time: each one's path when it is on this PC now, in the try's order (a failed fetch
    /// left out); the first error of a file that couldn't be written, in Python's words, the file named.
    fn fetch_all(
        &self,
        jobs: &[(String, PathBuf)],
        count_points: &(dyn Fn(&str) -> usize + Sync),
        answers: &Mutex<Vec<Answer>>,
    ) -> Result<Vec<PathBuf>, DownloadError> {
        let next = AtomicUsize::new(0);
        let results: Vec<Mutex<Option<std::io::Result<Option<PathBuf>>>>> =
            jobs.iter().map(|_| Mutex::new(None)).collect();
        std::thread::scope(|scope| {
            for _ in 0..FILES_AT_A_TIME.min(jobs.len()) {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        let Some((address, path)) = jobs.get(i) else { break };
                        let got = self.fetch(address, path, count_points, answers);
                        *lock(&results[i]) = Some(got);
                    }
                });
            }
        });
        let mut got = Vec::new();
        for result in results {
            match result.into_inner().unwrap_or_else(|e| e.into_inner()) {
                Some(Ok(Some(path))) => got.push(path),
                Some(Err(e)) => return Err(DownloadError::Words(e.to_string())),
                Some(Ok(None)) | None => {}
            }
        }
        Ok(got)
    }

    /// One file: a whole copy from before, else fetched and kept when it is a whole curve.
    fn fetch(
        &self,
        address: &str,
        path: &Path,
        count_points: &(dyn Fn(&str) -> usize + Sync),
        answers: &Mutex<Vec<Answer>>,
    ) -> std::io::Result<Option<PathBuf>> {
        if path.exists() && files::read(path).is_ok_and(|text| count_points(&text) >= WHOLE) {
            return Ok(Some(path.to_path_buf()));
        }
        let page = match self.lists.net().get(address, &Limits::default()) {
            Ok(page) => page,
            Err(e) => {
                lock(answers).push(Answer::Failed(e.status()));
                return Ok(None);
            }
        };
        lock(answers).push(Answer::Sent);
        if count_points(&page.text) < WHOLE {
            return Ok(None);
        }
        files::write_text(path, &page.text, &TextOptions::default()).map_err(words::worded(Call::Windows, path))?;
        Ok(Some(path.to_path_buf()))
    }

    /// Why an entry gave no file, in that order: offline; a refusal of every address (the database is list only from
    /// now on); every failure a 404; else a download that failed.
    fn failed(&self, it: &Entry, r: &Ref, answers: &[Answer]) -> DownloadError {
        if self.lists.net().offline() {
            return DownloadError::Offline(format!(
                "No local copy of {} from {}, and you're offline. Untick Offline in Settings to download it.",
                it.name, it.site
            ));
        }
        if r.url.is_none()
            && !answers.is_empty()
            && answers.iter().all(|a| matches!(a, Answer::Failed(Some(401 | 403))))
        {
            self.lists.learn_refusal(&it.site_url);
            return DownloadError::ListOnly(ListOnly { id: it.id.clone(), message: refused_note(&it.site) });
        }
        let failures: Vec<Option<u16>> = answers
            .iter()
            .filter_map(|a| match a {
                Answer::Failed(status) => Some(*status),
                Answer::Sent => None,
            })
            .collect();
        if !failures.is_empty() && failures.iter().all(|s| *s == Some(404)) {
            return DownloadError::Words(format!(
                "{} is listed on {}, but its file is missing there. Try an entry from another database.",
                it.name, it.site
            ));
        }
        DownloadError::Words(format!("Couldn't download {} from {}", it.name, it.site))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::Condvar;
    use std::time::{Duration, Instant};

    use net::{Kind, Net, NetError, Page};

    const URL: &str = "https://fake.squig.link/";

    #[derive(Default)]
    struct Gate {
        held: bool,
        waiting: usize,
        refused: usize,
    }

    /// The made site's internet: its page, settings and phone book (one measurement, Truthear Gate) answered at once;
    /// every other address, an entry's file, refused with HTTP 403, while held only once let go.
    #[derive(Default)]
    struct Refusing {
        gate: Mutex<Gate>,
        moved: Condvar,
    }

    impl Refusing {
        fn hold(&self, held: bool) {
            lock(&self.gate).held = held;
            self.moved.notify_all();
        }

        /// Waits until `done` says so (false after `limit`).
        fn until(&self, limit: Duration, done: impl Fn(&Gate) -> bool) -> bool {
            let gate = lock(&self.gate);
            let (gate, _) = self.moved.wait_timeout_while(gate, limit, |g| !done(g)).unwrap_or_else(|e| e.into_inner());
            done(&gate)
        }
    }

    impl net::Fetch for Refusing {
        fn get(&self, url: &str, _limits: &Limits, _user_agent: &str) -> Result<Page, NetError> {
            let text = match url {
                URL => r#"<script src="config.js"></script>"#,
                "https://fake.squig.link/config.js" => r#"DIR = "data/";"#,
                "https://fake.squig.link/data/phone_book.json" => {
                    r#"[{"name": "Truthear", "phones": [{"name": "Gate", "file": "Gate"}]}]"#
                }
                _ => {
                    let mut gate = lock(&self.gate);
                    gate.waiting += 1;
                    self.moved.notify_all();
                    gate = self.moved.wait_while(gate, |g| g.held).unwrap_or_else(|e| e.into_inner());
                    gate.waiting -= 1;
                    gate.refused += 1;
                    self.moved.notify_all();
                    return Err(NetError::new(Kind::Status(403), "HTTP Error 403: Forbidden"));
                }
            };
            Ok(Page { text: text.to_owned(), url: url.to_owned() })
        }
    }

    #[test]
    fn test_refusal_while_the_lists_load_keeps_the_links() {
        let mut c = testkit::checks();
        // (the refusal came after the refresh read the marks and before it gave the entries: the refresh then gave
        // them with no links, and Find… opened an empty address. Here the test holds the lists' settings of the
        // databases, which a refresh takes just between the two, so the refresh stops there while it holds the lists;
        // then the Use's refusal comes, and must wait for the refresh's end to give the links)
        let folder = testkit::session().folder("refusal while the lists load");
        let web = Arc::new(Refusing::default());
        let net = Net::with_fetcher("2.0.0", web.clone());
        net.set_offline(false);
        let lists = Lists::new(crate::ListFiles::in_folder(&folder), net, testkit::clock_at(2026, 12, 19, 12, 0, 0));
        let downloads = Downloads::new(lists.clone(), folder.join("downloads"));
        let site = crate::Site::new("Fake site", "Fake", URL);
        lists.refresh_now(std::slice::from_ref(&site), true);
        let gate = lists.items().iter().find(|e| e.name == "Truthear Gate").map(|e| e.id.clone()).unwrap_or_default();
        web.hold(true);
        let limit = testkit::seconds(5.0);
        let (got, asked, refused, kept_meanwhile, refreshed) = std::thread::scope(|scope| {
            let use_ = scope.spawn(|| downloads.download(&gate, &|_| 99));
            // (the Use has its entry and the database's settings, and waits for its files' answers)
            let asked = web.until(limit, |g| g.waiting == 2);
            let settings = lock(&lists.confs);
            let refresh = scope.spawn(|| lists.refresh_now(std::slice::from_ref(&site), true));
            let end = Instant::now() + limit;
            while lists.lists_lock.try_lock().is_ok() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(1));
            }
            web.hold(false);
            let refused = web.until(limit, |g| g.refused == 4);
            // (a wait for what must not happen: the refusal keeping its mark while the refresh holds the lists)
            let end = Instant::now() + testkit::seconds(0.2);
            let mut kept = false;
            while !kept && Instant::now() < end {
                kept = lists.refusals().contains_key(&norm_url(URL));
                std::thread::sleep(Duration::from_millis(5));
            }
            drop(settings);
            let refreshed = refresh.join().is_ok();
            (use_.join().ok(), asked, refused, kept, refreshed)
        });
        let link = lists.entry(&gate).and_then(|e| e.link);
        let line = lists.status().sites.into_iter().find(|s| s.url == URL).map(|s| s.list_only);
        let marked = lists.refusals().contains_key(&norm_url(URL));
        c.check(
            "list only: a refusal while the lists load keeps its links and the list-only status of the database",
            got == Some(Err(DownloadError::ListOnly(ListOnly {
                id: gate.clone(),
                message: refused_note("Fake site"),
            }))) && asked
                && refused
                && !kept_meanwhile
                && refreshed
                && link.as_deref() == Some("https://fake.squig.link/?share=Gate")
                && line == Some(true)
                && marked,
            &(got, asked, refused, kept_meanwhile, refreshed, link, line, marked),
        );
    }
}
