//! Which rig a database entry, a file of yours or a target has, and the tags the page shows (app\eq\rigs.py).
//!
//! A rig comes with "sure": stated by the source, or worked out from its measurements with high confidence (the rig
//! map), against a guess (the usual rig for that kind of database, a rig named in a file's name). The page shows it as
//! a tag: "5128" (sure), "711?" (a guess) or "" (unknown).
//!
//! - A database entry's rig (source_rig): a rig its record states, else the rig map's, else its database's (the
//!   app's table or squig.link's list), else AutoEq's by source and form.
//! - A file's (file_rig): from the record of where it came from (sources.json), else its database's download folder
//!   or the "(database)" tag in its name, else a rig named in its name (a guess).
//! - A target's (target_rig), with how it was known: its record ("from <database>", "from your adjusted <target>"),
//!   its name ("Harman IE" is 711, a "5128 DF" 5128, "OE" 43AG, "Innerfidelity" HMS …: "from its name"), a database
//!   target of its name ("from <database>"), or "unknown".
//!
//! The name patterns are 1.7.17's regular expressions, written so the regex crate reads them as Python did: Python's
//! own white space and word characters (py.rs), the letters Python's ignore-case matches (eqtext::py::ci), look-arounds
//! written out by hand, and Python's `$`, which also matches before a last line break.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use base::files;
use base::pyjson::{Dict, Value};
use base::words;
use eqtext::py::ci;
use indexmap::IndexMap;
use regex::Regex;
use store::inputs::InputsState;
use store::sources::Sources;

use crate::py::{self, SPACE, WORD};
use crate::rigconv::RigData;
use crate::rigmap::RigMap;

/// The four rigs the app knows, with the names the page shows.
pub const RIGS: [(&str, &str); 4] = [
    ("5128", "B&K 5128"),
    ("711", "711-type coupler (IEC 60318-4)"),
    ("43AG", "GRAS 43AG"),
    ("HMS", "Head Acoustics HMS II.3"),
];

/// Whether this is one of the four rigs' keys.
pub fn is_rig(key: &str) -> bool {
    RIGS.iter().any(|(k, _)| *k == key)
}

/// A rig's name ("B&K 5128"), for one of the four.
pub fn rig_name(key: &str) -> Option<&'static str> {
    RIGS.iter().find(|(k, _)| *k == key).map(|(_, name)| *name)
}

/// {key: name} of the four rigs, in their order (what the page gets as "rigs").
pub fn rig_names() -> IndexMap<String, String> {
    RIGS.iter().map(|(k, name)| ((*k).to_owned(), (*name).to_owned())).collect()
}

/// A rig, and how sure the app is of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rig {
    /// The rig's key ("5128" …), or None when it isn't known. (A rig map of other data could name a rig the app
    /// doesn't know: such a key gives no tag.)
    pub key: Option<String>,
    /// Stated by the source, or worked out from its measurements with high confidence; false for a guess.
    pub sure: bool,
}

impl Rig {
    pub fn new(key: &str, sure: bool) -> Rig {
        Rig { key: Some(key.to_owned()), sure }
    }

    pub fn unknown() -> Rig {
        Rig::default()
    }

    /// Whether a rig was found (1.7.17's `if rig[0]`: a key that isn't empty).
    pub fn found(&self) -> bool {
        self.key.as_deref().is_some_and(|k| !k.is_empty())
    }

    /// The tag the page shows: "5128" when sure, "711?" for a guess, "" when unknown (or not one of the four).
    pub fn tag(&self) -> String {
        match self.key.as_deref() {
            Some(k) if is_rig(k) => format!("{k}{}", if self.sure { "" } else { "?" }),
            _ => String::new(),
        }
    }
}

/// A target's rig and how it was known: "from <database>", "from your adjusted <target>", "from its name" or
/// "unknown" (the page shows it in brackets after the rig: "Automatic: B&K 5128 (from its name)").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetRig {
    pub rig: Option<String>,
    pub how: String,
}

/// How a target's rig was known when it comes from its name.
pub const FROM_ITS_NAME: &str = "from its name";
/// A target's rig not known.
pub const UNKNOWN: &str = "unknown";
/// The source of a target saved from Adjust is these words and the name of the target it was made from (target_rig
/// shows it after "from").
pub const ADJUSTED: &str = "your adjusted ";
/// The words in records made before 2026-11-24, which stay in the file as they are and show with today's words.
pub const OLD_ADJUSTED: &str = "your adjustments of ";

/// AutoEq's sources by source and form, with their rigs as the sources describe their setups (sure).
const AUTOEQ_RIGS: [(&str, &str, &str); 5] = [
    ("oratory1990", "in-ear", "711"),
    ("oratory1990", "over-ear", "43AG"),
    ("Innerfidelity", "in-ear", "HMS"),
    ("Innerfidelity", "over-ear", "HMS"),
    ("Innerfidelity", "earbud", "HMS"),
];
/// AutoEq's sources whose rigs changed over time or aren't documented.
const AUTOEQ_UNKNOWN: [&str; 3] = ["rtings", "Rtings", "Headphone.com Legacy"];

/// (source, form) of an AutoEq entry's "sub" ("oratory1990 · in-ear").
pub fn autoeq_source(sub: &str) -> (&str, &str) {
    sub.split_once(" · ").unwrap_or((sub, ""))
}

/// What a rig is worked out from (source_rig): a database entry, the record of where a file of yours came from, or a
/// database's address with a model's name. A part that is missing, or isn't a text in a record, is None.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Item<'a> {
    /// A rig the record states (an average or an adjusted target carries its rig).
    pub rig: Option<&'a str>,
    pub site_url: Option<&'a str>,
    pub name: Option<&'a str>,
    /// What Find… shows under the name: AutoEq's "source · form".
    pub sub: Option<&'a str>,
}

impl<'a> Item<'a> {
    /// A record of sources.json. (A part of another kind is left out: 1.7.17 stopped with an error on one.)
    pub fn of_record(rec: &'a Dict) -> Item<'a> {
        let text = |k: &str| rec.get(k).and_then(Value::as_str);
        Item { rig: text("rig"), site_url: text("site_url"), name: text("name"), sub: text("sub") }
    }

    /// A database entry.
    pub fn of_entry(e: &EntryRef<'a>) -> Item<'a> {
        Item { rig: None, site_url: Some(e.site_url), name: Some(e.name), sub: Some(e.sub) }
    }
}

/// A database as rigs needs it (databases.py's site): its names, its address and the rig it is known to measure on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub name: String,
    /// The short name its downloaded files are tagged with ("Super" in "HD 600 (Super) L.txt"; AutoEq's is "AutoEq").
    pub short: String,
    pub url: String,
    /// The rig the app's table or squig.link's list gives it, and whether the database states it; None when nothing
    /// is known (AutoEq's rig depends on each source).
    pub rig: Option<Rig>,
}

/// A database entry as the lists hold it.
#[derive(Clone, Copy, Debug)]
pub struct EntryRef<'a> {
    /// "measurement" or "target".
    pub kind: &'a str,
    pub name: &'a str,
    pub sub: &'a str,
    /// Its database's name and address.
    pub site: &'a str,
    pub site_url: &'a str,
}

/// What rigs asks of the online databases (app\eq\databases.py). The databases' lists answer it in the app, a stand-in
/// in tests. Its calls never call back into rigs.
pub trait Databases: Send + Sync {
    /// The database of an address: one the app knows, one of squig.link's list, or one you added (find_site, which
    /// compares addresses by norm_url).
    fn find_site(&self, url: &str) -> Option<Site>;
    /// Every database the app knows, then those you added (all_sites() + added_sites()). It is asked for each file
    /// whose rig comes from its name or folder: keep it cheap (one shared list).
    fn sites(&self) -> Arc<[Site]>;
    /// A number that changes whenever the lists' entries change: rigs makes its indexes of them again then.
    fn version(&self) -> u64;
    /// Each entry of the lists in use, in their order (items()).
    fn each_entry(&self, f: &mut dyn FnMut(&EntryRef<'_>));
    /// The downloads folder: each database's files are in a folder of its name there.
    fn download_dir(&self) -> std::path::PathBuf;
}

/// Where rigs reads the record of where your files came from (data\eq\sources.json): store's Sources in the app.
pub trait Records: Send + Sync {
    /// {file name in the app: where it came from}; none when the file is missing or can't be read.
    fn read(&self) -> Dict;
}

impl Records for Sources {
    fn read(&self) -> Dict {
        Sources::read(self)
    }
}

/// A group of files found on this PC, as library_rigs reads it.
#[derive(Clone, Copy, Debug)]
pub struct FoundGroup<'a> {
    /// "target" or "measurement".
    pub kind: &'a str,
    pub name: &'a str,
    /// Its files (whole paths): the first one is looked at.
    pub files: &'a [String],
    pub folder: Option<&'a Path>,
}

/// An entry kept in rigs' own indexes.
#[derive(Clone, Debug)]
struct Entry {
    name: String,
    sub: String,
    site: String,
    site_url: String,
}

impl Entry {
    fn of(e: &EntryRef<'_>) -> Entry {
        Entry {
            name: e.name.to_owned(),
            sub: e.sub.to_owned(),
            site: e.site.to_owned(),
            site_url: e.site_url.to_owned(),
        }
    }

    fn item(&self) -> Item<'_> {
        Item { rig: None, site_url: Some(&self.site_url), name: Some(&self.name), sub: Some(&self.sub) }
    }
}

/// rigs' indexes of the lists' entries, made again when the lists change (a scan of all 55,000 entries for each
/// file was slow with many files on this PC).
#[derive(Default)]
struct Index {
    version: Option<u64>,
    /// AutoEq's measurements by (lower-case name, lower-case source), for each AutoEq address asked; the first of a
    /// name and source is kept.
    autoeq: HashMap<String, HashMap<(String, String), Entry>>,
    /// The targets by lower-case name, in the lists' order.
    targets: Option<HashMap<String, Vec<Entry>>>,
}

/// Rigs: the rig map, the conversions, your files' records and the online databases, together.
pub struct Rigs {
    records: Arc<dyn Records>,
    dbs: Arc<dyn Databases>,
    map: Arc<RigMap>,
    data: Arc<RigData>,
    index: Mutex<Index>,
    /// databases.folder_name of each database's name (asked for every database for each downloaded file).
    folders: Mutex<HashMap<String, String>>,
}

/// A lock that a panic in another thread didn't spoil (what it guards is made again when needed).
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The record of a file: an object with something in it (1.7.17 stopped with an error on one of another kind).
pub(crate) fn record<'a>(recorded: &'a Dict, name: &str) -> Option<&'a Dict> {
    match recorded.get(name) {
        Some(Value::Dict(d)) if !d.is_empty() => Some(d),
        _ => None,
    }
}

/// `\(([^()]+)\)(?:[\s_-]*(?:L|R|Left|Right)?[\s_-]*\d{0,2})?$` (ignoring case): a file's "(database)" tag at its
/// name's end, a channel and a number after it allowed ("(Amigo) L", "(L800 IEM) R3").
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    let channel = format!("{}|{}|{}|{}", ci("L"), ci("R"), ci("Left"), ci("Right"));
    Regex::new(&format!(r"\(([^()]+)\)(?:[{SPACE}_-]*(?:{channel})?[{SPACE}_-]*\d{{0,2}})?\z")).expect("the tag")
});

/// `\s*target$` (ignoring case): " target" at a target's name's end.
static TARGET_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"[{SPACE}]*{}\z", ci("target"))).expect("a target's end"));

/// A target's rig from its name, searched in its lower-case name, in this order (over-ear words before the 711 ones,
/// whole words: "Crinacle OE", "IEF OE" and "Harman OE 2018 Linear", whose "l-inear" would read as in-ear, are 43AG
/// targets).
static TARGET_NAME_RIGS: LazyLock<[(Regex, &'static str); 4]> = LazyLock::new(|| {
    let (start, end) = (format!("(?:^|[^{WORD}])"), format!("(?:$|[^{WORD}])"));
    let re = |p: String| Regex::new(&p).expect("a target name's rig");
    [
        (re(r"5128|hcom|hpdc|^(?:iem|headphone) - ".to_owned()), "5128"),
        (re(format!(r"{start}(?:oe|over-?ear){end}|43ag")), "43AG"),
        (
            re(format!(
                r"{start}711{end}|harman.*[^{WORD}\n](?:ie|in-?ear){end}|{start}ief{end}|crinacle|{start}in-ear 20(?:17|19)"
            )),
            "711",
        ),
        (re(format!(r"innerfidelity|{start}hms{end}")), "HMS"),
    ]
});

/// The "(database)" tag of a file name without its extension: where the tag's "(" is, and the words inside it.
/// (Python's `$` also matched before a last line break.)
fn tag_of(base: &str) -> Option<(usize, &str)> {
    fn at_end(text: &str) -> Option<(usize, &str)> {
        let c = TAG.captures(text)?;
        Some((c.get(0)?.start(), c.get(1)?.as_str()))
    }
    let whole = at_end(base);
    let before_break = base.strip_suffix('\n').and_then(at_end);
    match (whole, before_break) {
        (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
        (a, b) => a.or(b),
    }
}

/// A target's name without its extension and " target", in lower case: as the database targets are looked up.
fn target_stem(name: &str) -> String {
    let root = py::splitext_root(name);
    let (body, line_break) = match root.strip_suffix('\n') {
        Some(body) => (body, "\n"),
        None => (root, ""),
    };
    let cut = TARGET_END.replace(body, "");
    words::lower(words::strip(&format!("{cut}{line_break}")))
}

/// Whether `word` is in `text` with no character of `joined` right before or after it (1.7.17's look-arounds).
fn alone(text: &str, word: &str, joined: fn(&char) -> bool) -> bool {
    text.match_indices(word).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(|c| joined(&c))
            && !text[at + word.len()..].chars().next().is_some_and(|c| joined(&c))
    })
}

/// A rig named in a file's lower-case name ("…_bk5128_raw"), as a guess: a longer number holding 5128 or 711 is none.
fn name_rig(low: &str) -> Rig {
    if alone(low, "5128", char::is_ascii_digit) {
        Rig::new("5128", false)
    } else if alone(low, "711", char::is_ascii_digit) {
        Rig::new("711", false)
    } else if low.contains("43ag") {
        Rig::new("43AG", false)
    } else if alone(low, "hms", char::is_ascii_lowercase) || low.contains("innerfidelity") {
        Rig::new("HMS", false)
    } else {
        Rig::unknown()
    }
}

impl Rigs {
    /// Rigs with the shipped rig map and conversions.
    pub fn new(records: Arc<dyn Records>, dbs: Arc<dyn Databases>) -> Rigs {
        Rigs::with_data(records, dbs, RigMap::shipped(), RigData::shipped())
    }

    /// Rigs with this rig map and these conversions (a test's own).
    pub fn with_data(records: Arc<dyn Records>, dbs: Arc<dyn Databases>, map: Arc<RigMap>, data: Arc<RigData>) -> Rigs {
        Rigs { records, dbs, map, data, index: Mutex::default(), folders: Mutex::default() }
    }

    pub fn map(&self) -> &RigMap {
        &self.map
    }

    pub fn data(&self) -> &RigData {
        &self.data
    }

    pub fn databases(&self) -> &dyn Databases {
        self.dbs.as_ref()
    }

    /// {file name in the app: where it came from (site_url, site, sub, name, rig, of)}.
    pub fn sources(&self) -> Dict {
        self.records.read()
    }

    /// The rig of a database entry or of a record: the rig the record states, else the one worked out from the
    /// database's measurements (the rig map), else what the database states or usually uses.
    pub fn source_rig(&self, it: &Item<'_>) -> Rig {
        if let Some(rig) = it.rig.filter(|r| is_rig(r)) {
            return Rig::new(rig, true);
        }
        if let Some(rig) = self.map.lookup(it) {
            return rig;
        }
        let Some(site) = self.dbs.find_site(it.site_url.unwrap_or("")) else {
            return Rig::unknown();
        };
        if let Some(rig) = site.rig {
            return rig;
        }
        if site.short == "AutoEq" {
            let (src, form) = autoeq_source(it.sub.unwrap_or(""));
            if let Some((_, _, rig)) = AUTOEQ_RIGS.iter().find(|(s, f, _)| *s == src && *f == form) {
                return Rig::new(rig, true);
            }
            if AUTOEQ_UNKNOWN.contains(&src) || form != "in-ear" {
                return Rig::unknown();
            }
            // (hobbyist IEM measurements almost all use 711-type couplers or their clones)
            return Rig::new("711", false);
        }
        Rig::unknown()
    }

    /// The indexes, emptied when the lists have changed since they were made.
    fn index_now(&self) -> MutexGuard<'_, Index> {
        let version = self.dbs.version();
        let mut index = lock(&self.index);
        if index.version != Some(version) {
            *index = Index { version: Some(version), ..Index::default() };
        }
        index
    }

    /// The AutoEq entry for "<name> (<source>)" at this address: for its rig, which depends on the source and form.
    fn autoeq_item(&self, site_url: &str, name: &str, src: &str) -> Option<Entry> {
        let mut index = self.index_now();
        if !index.autoeq.contains_key(site_url) {
            let mut found: HashMap<(String, String), Entry> = HashMap::new();
            self.dbs.each_entry(&mut |e| {
                if e.site_url == site_url && e.kind == "measurement" {
                    let key = (words::lower(e.name), words::lower(autoeq_source(e.sub).0));
                    found.entry(key).or_insert_with(|| Entry::of(e));
                }
            });
            index.autoeq.insert(site_url.to_owned(), found);
        }
        index.autoeq.get(site_url)?.get(&(words::lower(name), words::lower(src))).cloned()
    }

    /// The database targets of a lower-case name, in the lists' order.
    fn targets_named(&self, low: &str) -> Vec<Entry> {
        let mut index = self.index_now();
        let targets = index.targets.get_or_insert_with(|| {
            let mut found: HashMap<String, Vec<Entry>> = HashMap::new();
            self.dbs.each_entry(&mut |e| {
                if e.kind == "target" {
                    found.entry(words::lower(e.name)).or_default().push(Entry::of(e));
                }
            });
            found
        });
        targets.get(low).cloned().unwrap_or_default()
    }

    /// The database a file was downloaded from: by its download folder, else by its "(database)" name tag.
    fn site_of_file(&self, tag: &str, folder: Option<&Path>) -> Option<Site> {
        let mut sites = None;
        let folder = folder.map(|f| f.to_string_lossy()).filter(|f| !f.is_empty());
        if let Some(folder) = folder {
            let norm = py::normpath(&folder);
            let downloads = self.dbs.download_dir();
            if words::normcase(&py::dirname(&norm)) == words::normcase(&downloads.to_string_lossy()) {
                let here = py::basename(&norm);
                let all = self.dbs.sites();
                let mut names = lock(&self.folders);
                let found = all.iter().find(|s| {
                    if !names.contains_key(&s.name) {
                        names.insert(s.name.clone(), files::safe_name(&s.name, "file", 110, true));
                    }
                    names.get(&s.name).is_some_and(|f| f == here)
                });
                if let Some(site) = found {
                    return Some(site.clone());
                }
                sites = Some(all.clone());
            }
        }
        if tag.is_empty() {
            return None;
        }
        sites.unwrap_or_else(|| self.dbs.sites()).iter().find(|s| s.short == tag).cloned()
    }

    /// A file's rig: from where the app downloaded it (its record), else from its database's download folder or its
    /// "(database)" name tag, else a rig named in its name (a guess). `recorded`: sources(), read once for a list.
    pub fn file_rig(&self, name: &str, folder: Option<&Path>, recorded: &Dict) -> Rig {
        if let Some(rec) = record(recorded, name) {
            let rig = self.source_rig(&Item::of_record(rec));
            if rig.found() {
                return rig;
            }
        }
        let base = py::splitext_root(name);
        let found = tag_of(base);
        let tag = found.map_or("", |(_, t)| words::strip(t));
        let before = || words::strip(&base[..found.map_or(0, |(at, _)| at)]);
        if let Some(site) = self.site_of_file(tag, folder) {
            if site.short == "AutoEq" {
                if !tag.is_empty()
                    && let Some(e) = self.autoeq_item(&site.url, before(), tag)
                {
                    return self.source_rig(&e.item());
                }
            } else {
                // (as a recorded file's: the rig worked out from the database's measurements first. The database's
                // rig in the list alone would give "711?" where a record gives "711", and no rig for the headphone
                // databases the list has none for)
                let model = if tag.is_empty() { base } else { before() };
                let rig = self.source_rig(&Item { site_url: Some(&site.url), name: Some(model), ..Item::default() });
                if rig.found() {
                    return rig;
                }
            }
        }
        name_rig(&words::lower(name))
    }

    /// The database (the rig map's unit key) a file in the app came from: from where the app downloaded it, else its
    /// database's download folder or "(database)" tag; else None.
    pub fn file_unit(&self, name: &str, folder: Option<&Path>, recorded: &Dict) -> Option<String> {
        if let Some(rec) = record(recorded, name) {
            let it = Item::of_record(rec);
            if it.site_url.is_some_and(|u| !u.is_empty()) {
                return Some(crate::rigmap::unit_key(&it));
            }
        }
        let base = py::splitext_root(name);
        let found = tag_of(base);
        let tag = found.map_or("", |(_, t)| words::strip(t));
        let site = self.site_of_file(tag, folder)?;
        if site.short == "AutoEq" {
            if tag.is_empty() {
                return None;
            }
            let before = words::strip(&base[..found.map_or(0, |(at, _)| at)]);
            return self.autoeq_item(&site.url, before, tag).map(|e| crate::rigmap::unit_key(&e.item()));
        }
        Some(crate::rigmap::unit_key(&Item { site_url: Some(&site.url), ..Item::default() }))
    }

    /// A target's rig and how it was known. `recorded`: sources(), read once for a list.
    pub fn target_rig(&self, name: &str, recorded: &Dict) -> TargetRig {
        if let Some(rec) = record(recorded, name) {
            let rig = self.source_rig(&Item::of_record(rec));
            // (a record without its database's words is read as none here: 1.7.17 stopped with an error on one)
            if rig.found()
                && let Some(site) = rec.get("site").and_then(Value::as_str)
            {
                let site = match site.strip_prefix(OLD_ADJUSTED) {
                    Some(target) => format!("{ADJUSTED}{target}"),
                    None => site.to_owned(),
                };
                return TargetRig { rig: rig.key, how: format!("from {site}") };
            }
        }
        let low = words::lower(name);
        if let Some((_, rig)) = TARGET_NAME_RIGS.iter().find(|(pattern, _)| pattern.is_match(&low)) {
            return TargetRig { rig: Some((*rig).to_owned()), how: FROM_ITS_NAME.to_owned() };
        }
        let stem = target_stem(name);
        let mut named = self.targets_named(&stem);
        named.extend(self.targets_named(&format!("{stem} target")));
        for e in named {
            let rig = self.source_rig(&e.item());
            if rig.found() {
                return TargetRig { rig: rig.key, how: format!("from {}", e.site) };
            }
        }
        TargetRig { rig: None, how: UNKNOWN.to_owned() }
    }

    /// A target's rig tag: the rig it is made for ("?" when that comes only from its name).
    pub fn target_tag(&self, name: &str, recorded: &Dict) -> String {
        let t = self.target_rig(name, recorded);
        Rig { key: t.rig, sure: t.how != FROM_ITS_NAME }.tag()
    }

    /// {file name: rig tag} for the files in the app: the measurements, and the targets by what they're made for.
    pub fn inputs_rigs(&self, inputs: &InputsState) -> IndexMap<String, String> {
        let recorded = self.sources();
        let mut out = IndexMap::new();
        for m in &inputs.measurements {
            out.insert(m.name.clone(), self.file_rig(&m.name, None, &recorded).tag());
        }
        for t in &inputs.targets {
            out.insert(t.clone(), self.target_tag(t, &recorded));
        }
        out
    }

    /// The rig tag of each group of files found on this PC (sources.json read once for the list).
    pub fn library_rigs(&self, groups: &[FoundGroup<'_>]) -> Vec<String> {
        let recorded = self.sources();
        groups
            .iter()
            .map(|g| {
                let name = g.files.first().map_or(g.name, |f| py::basename(f));
                if g.kind == "target" {
                    self.target_tag(name, &recorded)
                } else {
                    self.file_rig(name, g.folder, &recorded).tag()
                }
            })
            .collect()
    }
}
