//! Your targets and measurements (app\eq\inputs.py): the .txt, .csv, .tsv and .frd files of the Targets and
//! Measurements folders, which of them are in use (Make an EQ's settings "files": the target in use, the measurements
//! left out), and the names read from the files' names.
//!
//! - The device's name: the ticked files' names without their channel and seating ("GATe Wide L1" … "R5" are "GATe
//!   Wide") and without a download's number after its "(database)" tag; with several names, the most common one.
//! - A target is told apart by its name ("target", "harman", "diffuse", "df" …), else it is a measurement.
//! - A file added: its decimal commas and semicolons made plain, at least 32 points, stored under a name Windows
//!   accepts, in one step. A different file of that name is never replaced: the new set is saved as "<name> (2)"
//!   (before a channel: "GATe (2) L1.txt"), one number for the whole set; the same curve again counts as that file.
//! - Removed for good (no Recycle Bin), tried again for a second while Windows says a file is in use (a curves load
//!   may be reading it); moved to the other folder, never onto a different file of its name.
//!
//! The name patterns are 1.7.17's regular expressions, written so the regex crate reads them as Python did: Python's
//! own white space for `\s`, a word's edge (`\b`) by Python's letters and numbers (Rust's `\w` also counts combining
//! marks), and the two letters Python's ignore-case matches to "i" ("İ", "ı"). File names hold no line break, so `$`
//! is the end of the name (Python's `$` also matched before a last line break).

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use base::files::{self, TextOptions};
use base::places::Places;
use base::pyjson::{Dict, Value};
use base::words::{self, Call, replace_worded, worded};
use regex::Regex;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::StoreError;
use crate::py::{self, SPACE_CLASS as S, WORD_CLASS as W};
use crate::sources::Sources;

/// The curve files' endings (frequency-response text).
pub const EXTS: [&str; 4] = [".txt", ".csv", ".tsv", ".frd"];
/// A file with fewer frequency/dB points is refused (the refusal's words give this number).
pub const MIN_POINTS: usize = 32;
/// The numbers a new set of a taken name may get: "(2)" to "(999)".
const NUMBERS: std::ops::Range<usize> = 1..1000;
/// A file in use is tried again this many times, 0.1 s apart (a second in all).
const IN_USE_TRIES: usize = 11;
const IN_USE_WAIT: Duration = Duration::from_millis(100);

/// inputs.CHANNEL_RE: "GATe Wide L1", "HD600_R", "X (Left)" (device, channel, seating number). The one copy of it: read
/// through `channel`.
static CHANNEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"(?i)^(.*?)[{S}_-]+(?:\(|\[)?(L|R|Left|R[iİı]ght)(?:\)|\])?[{S}_-]*(\d{{0,2}})$"))
        .expect("CHANNEL_RE")
});

/// The parts of a file's name (no extension) that ends in a channel and seating, each as it is written there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel<'a> {
    /// The name before the channel, not stripped ("GATe Wide" of "GATe Wide L1"; it can be empty).
    pub device: &'a str,
    /// "L", "R", "Left" or "Right", in the name's capitals.
    pub side: &'a str,
}

/// The device and the channel of a name that ends in a channel and seating ("GATe Wide L1", "HD600_R", "X (Left)");
/// None for one that doesn't. For store, This PC (library) and Other measurements (compare).
pub fn channel(stem: &str) -> Option<Channel<'_>> {
    let c = CHANNEL.captures(stem)?;
    Some(Channel { device: c.get(1)?.as_str(), side: c.get(2)?.as_str() })
}

/// TARGET_RE: target|\btgt\b|harman|diffuse|\bdf\b|preference|\bjm-?1\b|\bise\b|\bksi\b|\biso\s*11904
static TARGET: LazyLock<Regex> = LazyLock::new(|| {
    let i = "[iİı]";
    // (a word's edge by Python's own letters and numbers; out of ignore-case, which would add a combining mark that
    // folds to a letter: U+0345 and "ι")
    let (before, after) = (format!("(?:^|(?-i:[^{W}]))"), format!("(?:$|(?-i:[^{W}]))"));
    Regex::new(&format!(
        "(?i)target|harman|d{i}ffuse|preference|{before}(?:tgt|df|jm-?1|{i}se|ks{i}){after}|{before}{i}so[{S}]*11904"
    ))
    .expect("TARGET_RE")
});

/// A channel and seating at a name's end, with what separates them ("GATe Wide L1" -> "GATe Wide").
static CHANNEL_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"(?i)[{S}_-]*(?:L|R|Left|R[iİı]ght)?[{S}]*\d*$")).expect("the channel's end")
});
/// A number at a name's end ("Foo 1" -> "Foo"): a database's several measurements.
static NUMBER_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"[{S}]+\d+$")).expect("a number's end"));
/// A download's own number after its "(database)" tag ("Foo (Bar) 1" -> "Foo (Bar)").
static TAG_NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"\)[{S}]+\d+$")).expect("a tag's number"));

/// Targets or measurements.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Target,
    Measurement,
}

impl Kind {
    /// The word 1.7.17 uses ("target", "measurement").
    pub fn name(self) -> &'static str {
        match self {
            Kind::Target => "target",
            Kind::Measurement => "measurement",
        }
    }

    pub fn parse(word: &str) -> Option<Kind> {
        match word {
            "target" => Some(Kind::Target),
            "measurement" => Some(Kind::Measurement),
            _ => None,
        }
    }

    pub fn other(self) -> Kind {
        match self {
            Kind::Target => Kind::Measurement,
            Kind::Measurement => Kind::Target,
        }
    }
}

/// What the page's Target and Measurement fields show (inputs.state): every target, the one in use, every
/// measurement with its tick, and the device's name.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct InputsState {
    pub targets: Vec<String>,
    pub active_target: String,
    pub measurements: Vec<MeasurementRow>,
    pub device: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct MeasurementRow {
    pub name: String,
    pub included: bool,
}

/// The files an add stored (in the order given) and which of them are new (Undo after a Use removes only these).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Added {
    pub names: Vec<String>,
    pub created: Vec<String>,
}

/// The two folders of your files.
pub struct Inputs {
    targets: PathBuf,
    measurements: PathBuf,
}

/// Whether a name ends in a curve file's ending, in any case ("x.TXT" too).
fn is_curve_name(name: &str) -> bool {
    let low = words::lower(name);
    EXTS.iter().any(|e| low.ends_with(e))
}

/// Every name in a folder (os.listdir: files and folders alike); none when it isn't there. A name Windows holds that
/// isn't text (a lone UTF-16 half) can't be shown or opened by its text, so it is left out.
fn names_in(folder: &Path) -> io::Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(worded(Call::Windows, folder))? {
        if let Ok(name) = entry.map_err(worded(Call::Windows, folder))?.file_name().into_string() {
            out.push(name);
        }
    }
    Ok(out)
}

/// A refusal of Windows while another program has the file open (Python's PermissionError).
fn in_use(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// `act`, tried again for up to a second while Windows says the file is in use (inputs._in_use_retry).
fn in_use_retry(act: impl Fn() -> io::Result<()>) -> io::Result<()> {
    for i in 0..IN_USE_TRIES {
        match act() {
            Err(e) if in_use(&e) && i + 1 < IN_USE_TRIES => std::thread::sleep(IN_USE_WAIT),
            done => return done,
        }
    }
    unreachable!("the last try returns")
}

/// A file's name without any folder part (inputs._plain_name); never empty, "." or ".." (the folder itself).
fn plain_name(name: &str) -> Result<&str, StoreError> {
    let base = py::basename(name);
    if base.trim_matches([' ', '.']).is_empty() {
        return Err(StoreError::words("Missing file name"));
    }
    Ok(base)
}

/// Whether `content` can be saved at `path` (inputs._free_or_same): nothing is there, or the same curve.
///
/// 1.7.17 compared the texts with "\r\n" made "\n", but saves a text that has "\r\n" (any file with Windows' line ends)
/// as "\r\r\n" (Python's text files write each "\n" as "\r\n"), so the same file added again got a "(2)": here every
/// "\r" is left out of both before they are compared, "line ends aside" as the add promises (BE-FILE-07).
pub fn free_or_same(path: &Path, content: &str) -> bool {
    if !path.exists() {
        return true;
    }
    let Ok(old) = files::read(path) else { return false };
    let plain = |t: &str| words::strip(&t.replace('\r', "")).to_owned();
    plain(&old) == plain(content)
}

/// The k-th file of a name: "GATe L1.txt" as the second is "GATe (2) L1.txt"; one without a channel "T (2).txt".
pub fn numbered(name: &str, k: usize) -> String {
    if k == 1 {
        return name.to_owned();
    }
    let (stem, ext) = py::splitext(name);
    if let Some(Channel { device, .. }) = channel(stem)
        && !words::strip(device).is_empty()
    {
        let rest = stem[device.len()..].trim_matches([' ', '_', '-']);
        return format!("{} ({k}) {rest}{ext}", words::strip(device));
    }
    format!("{stem} ({k}){ext}")
}

/// Target or measurement, by the name (inputs.guess_kind): "Harman IE 2019.txt" is a target.
pub fn guess_kind(name: &str) -> Kind {
    if TARGET.is_match(name) { Kind::Target } else { Kind::Measurement }
}

/// The device's name from its files' names (inputs.device_name): "GATe Wide L1.txt" … "GATe Wide R5.txt" are "GATe
/// Wide", and so is "GATe Wide L1.txt" alone (its EQs to compare, History, file names); "" for none.
pub fn device_name<S: AsRef<str>>(names: &[S]) -> String {
    let stems: Vec<&str> = names.iter().map(|n| py::splitext(n.as_ref()).0).collect();
    match stems.as_slice() {
        [] => String::new(),
        [one] => {
            let found = channel(words::strip(one)).map(|c| words::strip(c.device).to_owned());
            let name = match found {
                Some(device) if !device.is_empty() => device,
                _ => (*one).to_owned(),
            };
            TAG_NUMBER.replace_all(words::strip(&name), ")").into_owned()
        }
        _ => {
            let mut bases: Vec<String> = stems
                .iter()
                .map(|s| {
                    let cut = CHANNEL_END.replace_all(s, "");
                    match words::strip(&cut) {
                        "" => (*s).to_owned(),
                        b => b.to_owned(),
                    }
                })
                .collect();
            let distinct = |b: &[String]| b.iter().collect::<HashSet<_>>().len();
            if distinct(&bases) > 1 {
                // (a database's several measurements, "Foo 1 L", "Foo 2 L": the number before the channel too)
                let nums: Vec<String> = bases.iter().map(|b| NUMBER_END.replace_all(b, "").into_owned()).collect();
                if distinct(&nums) == 1 {
                    bases = nums;
                }
            }
            // (a download's own number after its "(database)" tag; a model's number, "IE 900", never follows a
            // bracket)
            let bases: Vec<String> = bases.iter().map(|b| TAG_NUMBER.replace_all(b, ")").into_owned()).collect();
            // (the most common name, the first of equals: Python's max over the names in their first order)
            let mut best: Option<(&String, usize)> = None;
            for b in &bases {
                let count = bases.iter().filter(|x| *x == b).count();
                if best.is_none_or(|(_, n)| count > n) {
                    best = Some((b, count));
                }
            }
            best.map(|(b, _)| b.clone()).unwrap_or_default()
        }
    }
}

/// A frequency-response file's text, as the app reads one you chose (within 20 MB, decimal commas made points); one
/// that can't be read is said in Python's words ("[Errno 2] No such file or directory: '…'").
pub fn read_text(path: &Path) -> io::Result<String> {
    files::read_fr(path).map_err(worded(Call::Open, path))
}

/// The settings' target in use and measurements left out (cfg["files"]).
fn chosen(cfg: &Value) -> (Option<&str>, HashSet<&str>) {
    let files = cfg.get("files");
    let active = files.and_then(|f| f.get("active_target")).and_then(Value::as_str);
    let excluded = files
        .and_then(|f| f.get("excluded"))
        .and_then(Value::as_list)
        .map(|l| l.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    (active, excluded)
}

fn files_part(cfg: &mut Value) -> Option<&mut Dict> {
    match cfg {
        Value::Dict(d) => match d.get_mut("files") {
            Some(Value::Dict(f)) => Some(f),
            _ => None,
        },
        _ => None,
    }
}

fn set_excluded(cfg: &mut Value, left_out: impl Iterator<Item = String>) {
    if let Some(f) = files_part(cfg) {
        f.insert("excluded".to_owned(), Value::List(left_out.map(Value::from).collect()));
    }
}

fn set_active(cfg: &mut Value, name: &str) {
    if let Some(f) = files_part(cfg) {
        f.insert("active_target".to_owned(), Value::from(name));
    }
}

/// The text values of a source the tracer sends with an add (service.files_add), when they name a database's address
/// ("site_url"); else none. The caller then checks that the address is a database the app knows.
pub fn source_of(value: Option<&Value>) -> Option<Dict> {
    let Some(Value::Dict(d)) = value else { return None };
    let texts: Dict =
        d.iter().filter(|(_, v)| matches!(v, Value::Str(_))).map(|(k, v)| (k.clone(), v.clone())).collect();
    texts.contains_key("site_url").then_some(texts)
}

impl Inputs {
    pub fn new(targets: impl Into<PathBuf>, measurements: impl Into<PathBuf>) -> Inputs {
        Inputs { targets: targets.into(), measurements: measurements.into() }
    }

    pub fn of(places: &Places) -> Inputs {
        Inputs::new(&places.targets, &places.measurements)
    }

    pub fn folder(&self, kind: Kind) -> &Path {
        match kind {
            Kind::Target => &self.targets,
            Kind::Measurement => &self.measurements,
        }
    }

    /// The curve files of a folder by name, the folder made when it is missing (inputs._files).
    pub fn names(&self, kind: Kind) -> io::Result<Vec<String>> {
        let folder = self.folder(kind);
        files::make_folder(folder).map_err(worded(Call::Windows, folder))?;
        let mut names: Vec<String> = names_in(folder)?.into_iter().filter(|n| is_curve_name(n)).collect();
        names.sort();
        Ok(names)
    }

    /// The lists (inputs.state): the target in use is the chosen one, else the first; every measurement is ticked
    /// but those left out.
    pub fn state(&self, cfg: &Value) -> io::Result<InputsState> {
        let targets = self.names(Kind::Target)?;
        let (active, excluded) = chosen(cfg);
        let active_target = match active {
            Some(a) if targets.iter().any(|t| t == a) => a.to_owned(),
            _ => targets.first().cloned().unwrap_or_default(),
        };
        let measurements: Vec<MeasurementRow> = self
            .names(Kind::Measurement)?
            .into_iter()
            .map(|name| MeasurementRow { included: !excluded.contains(name.as_str()), name })
            .collect();
        let on: Vec<&str> = measurements.iter().filter(|m| m.included).map(|m| m.name.as_str()).collect();
        Ok(InputsState { device: device_name(&on), targets, active_target, measurements })
    }

    /// The target in use and the ticked measurements (inputs.selected): "No target selected", "No measurement
    /// selected".
    pub fn selected(&self, cfg: &Value) -> Result<(PathBuf, Vec<PathBuf>), StoreError> {
        let st = self.state(cfg)?;
        if st.active_target.is_empty() {
            return Err(StoreError::words("No target selected"));
        }
        let measurements: Vec<PathBuf> =
            st.measurements.iter().filter(|m| m.included).map(|m| self.measurements.join(&m.name)).collect();
        if measurements.is_empty() {
            return Err(StoreError::words("No measurement selected"));
        }
        Ok((self.targets.join(&st.active_target), measurements))
    }

    /// Files [(name, text)] saved into a folder (inputs.add_files); the names stored, in order.
    pub fn add_files(&self, kind: Kind, files: &[(String, String)]) -> Result<Vec<String>, StoreError> {
        self.add_files_checked(kind, files, &free_or_same)
    }

    /// add_files with its own test of whether a name can take a file (`free`: free_or_same, or a stand-in in tests).
    pub fn add_files_checked(
        &self,
        kind: Kind,
        files: &[(String, String)],
        free: &dyn Fn(&Path, &str) -> bool,
    ) -> Result<Vec<String>, StoreError> {
        let folder = self.folder(kind);
        files::make_folder(folder).map_err(worded(Call::Windows, folder))?;
        let mut ready: Vec<(String, String)> = Vec::with_capacity(files.len());
        for (filename, content) in files {
            let mut name = files::safe_name(words::strip(py::basename(filename)), "file.txt", 150, true);
            if !is_curve_name(&name) {
                name.push_str(".txt");
            }
            let low = words::lower(&name);
            let ext = EXTS.iter().find(|e| low.ends_with(*e)).expect("a curve file's ending");
            let stem: String = name.chars().take(name.chars().count() - ext.len()).collect();
            if stem.trim_matches(['.', ' ']).is_empty() {
                name = format!("file{ext}");
            }
            let content = files::normalize_fr(content);
            let n = curves::text::count_points(&content);
            if n < MIN_POINTS {
                return Err(StoreError::words(format!(
                    "{name}: only {n} frequency/dB points found (at least {MIN_POINTS} required)"
                )));
            }
            ready.push((name, content));
        }
        let mut names = None;
        for k in NUMBERS {
            let these: Vec<String> = ready.iter().map(|(n, _)| numbered(n, k)).collect();
            if these.iter().zip(&ready).all(|(n, (_, c))| free(&folder.join(n), c)) {
                names = Some(these);
                break;
            }
        }
        let Some(names) = names else {
            let first = ready.first().map(|(n, _)| n.as_str()).unwrap_or_default();
            return Err(StoreError::words(format!(
                "{first}: 999 files of this name are there already. Rename the file, then add it again."
            )));
        };
        for (n, (_, content)) in names.iter().zip(&ready) {
            let path = folder.join(n);
            files::write_text(&path, content, &TextOptions::default()).map_err(worded(Call::Windows, &path))?;
        }
        Ok(names)
    }

    /// An add with its source recorded (service.files_add, use): the database entry the files came from, or else no
    /// record for the new files (one under their names would give them that database's rig; a file the app had
    /// already keeps its record).
    pub fn add_recorded(
        &self,
        kind: Kind,
        files: &[(String, String)],
        source: Option<&Dict>,
        sources: &Sources,
    ) -> Result<Added, StoreError> {
        let there: HashSet<String> = names_in(self.folder(kind)).unwrap_or_default().into_iter().collect();
        let names = self.add_files(kind, files)?;
        let created: Vec<String> = names.iter().filter(|n| !there.contains(*n)).cloned().collect();
        match source {
            Some(it) => sources.record(&names, it),
            None => sources.forget(&created),
        }
        Ok(Added { names, created })
    }

    /// The settings after an add (service.files_add): a target added becomes the target in use; measurements added
    /// are the ones in use, with the files of the same device that were ticked already ("GATe R" after "GATe L").
    /// 1.7.17 left the other devices' files ticked too, and averaged two headphones without saying so (the owner,
    /// 2026-12-22).
    pub fn use_added(&self, cfg: &mut Value, kind: Kind, names: &[String]) -> io::Result<()> {
        let Some(first) = names.first() else { return Ok(()) };
        if kind == Kind::Target {
            set_active(cfg, first);
            return Ok(());
        }
        let device = |n: &String| device_name(std::slice::from_ref(n));
        let devices: HashSet<String> = names.iter().map(device).collect();
        let there = self.names(Kind::Measurement)?;
        let (_, excluded) = chosen(cfg);
        let stays = |n: &String| !excluded.contains(n.as_str()) && devices.contains(&device(n));
        let left_out: Vec<String> = there.into_iter().filter(|n| !names.contains(n) && !stays(n)).collect();
        set_excluded(cfg, left_out.into_iter());
        Ok(())
    }

    /// The settings after a move (service.files_move): the file is in use as one added is.
    pub fn use_moved(&self, cfg: &mut Value, from: Kind, name: &str) -> io::Result<()> {
        self.use_added(cfg, from.other(), &[name.to_owned()])
    }

    /// The settings after a Use of measurements (service._use_measurements): only these files ticked.
    pub fn use_only(&self, cfg: &mut Value, names: &[String]) -> io::Result<()> {
        set_excluded(cfg, self.names(Kind::Measurement)?.into_iter().filter(|n| !names.contains(n)));
        Ok(())
    }

    /// A file removed for good (inputs.remove_file); nothing when it isn't there. A read-only one is refused at once
    /// in plain words, "Couldn't delete <name>: the file is read-only." (the owner, 2026-12-21: 1.7.17 tried it for a
    /// second, then said Windows' "[WinError 5] Access is denied: '<file>'").
    pub fn remove_file(&self, kind: Kind, name: &str) -> Result<(), StoreError> {
        let name = plain_name(name)?;
        let path = self.folder(kind).join(name);
        if path.is_file() {
            if std::fs::metadata(&path).is_ok_and(|m| m.permissions().readonly()) {
                return Err(StoreError::words(format!("Couldn't delete {name}: the file is read-only.")));
            }
            in_use_retry(|| files::remove_file(&path)).map_err(worded(Call::Windows, &path))?;
        }
        Ok(())
    }

    /// Files removed for good with their records of where they came from (service.files_remove: Delete, and the Undo
    /// of an add or a Use): each in turn, the first that can't be removed stopping the rest; the records once all are
    /// gone.
    pub fn remove_recorded(&self, kind: Kind, names: &[String], sources: &Sources) -> Result<(), StoreError> {
        for n in names {
            self.remove_file(kind, n)?;
        }
        sources.forget(names);
        Ok(())
    }

    /// A file moved to the other folder (inputs.move_file); its name.
    pub fn move_file(&self, kind: Kind, name: &str) -> Result<String, StoreError> {
        let name = plain_name(name)?;
        let (from, to) = (self.folder(kind), self.folder(kind.other()));
        let src = from.join(name);
        if !src.is_file() {
            return Err(StoreError::words(format!("{name} is not in the {} folder", kind.name())));
        }
        files::make_folder(to).map_err(worded(Call::Windows, to))?;
        let dst = to.join(name);
        if !free_or_same(&dst, &files::read(&src).map_err(worded(Call::Open, &src))?) {
            let other = match kind {
                Kind::Target => "Measurement",
                Kind::Measurement => "Target",
            };
            return Err(StoreError::words(format!(
                "{other} already has a different \u{201c}{name}\u{201d}. Delete or rename one of the files first."
            )));
        }
        in_use_retry(|| files::replace(&src, &dst)).map_err(replace_worded(&src, &dst))?;
        Ok(name.to_owned())
    }
}
