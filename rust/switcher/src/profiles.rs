//! Profiles (app\switcher\core.py's profile parts, and eqfile.read_eq): an EQ file copied into APO's
//! "AutoEQ Studio\profiles" folder as it is (any encoding, any line ends: APO read it like that already), its name made
//! from the file's name and unique, its file name safe and unique, its record in the settings; and what the screens
//! ask of a profile (its devices, its file missing, a file like it).

use std::fmt;
use std::io;
use std::path::Path;
use std::sync::LazyLock;

use base::files;
use base::pyjson::{Dict, Value};
use base::words::{self, SPACE_CLASS as S};
use eqtext::{NotAnEqFile, Summary};
use regex::Regex;
use serde::Serialize;
use ts_rs::TS;

use crate::apo::{OLD_TRIAL_FILE, RESERVED};
use crate::py::{self, Call, truthy, worded};
use crate::state::{COMPARE_FILE, Switcher, Told, What, shown, text_of};

/// The largest EQ file made a profile (a file of gigabytes chosen under "All files" froze the window).
pub const EQ_FILE_LIMIT: u64 = 2_000_000;

/// Why a file couldn't be made a profile, in the words 1.7.17 showed ("{file}: {why}").
#[derive(Debug)]
pub enum Error {
    /// The file can't be a profile: eqfile's words.
    NotAnEqFile(NotAnEqFile),
    /// A file couldn't be read or written, or the app refused (no APO, read-only settings).
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotAnEqFile(e) => e.fmt(out),
            Error::Io(e) => e.fmt(out),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Error {
        Error::Io(e)
    }
}

impl From<NotAnEqFile> for Error {
    fn from(e: NotAnEqFile) -> Error {
        Error::NotAnEqFile(e)
    }
}

/// A profile's record, as the screens read it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Its file in APO's "AutoEQ Studio\profiles".
    pub file: String,
    /// The filters switched on.
    pub filters: u64,
    /// The Preamp lines added up, in dB.
    pub preamp: f64,
    /// It has a GraphicEQ line.
    pub graphic: bool,
    /// The file it was made from (its "From"; may be a gone temporary file).
    pub source: Option<String>,
    /// "YYYY-MM-DD HH:MM".
    pub added: Option<String>,
    pub changed: Option<String>,
}

/// An EQ file read to make a profile of it: its bytes, copied as they are, and what it holds. Refused: a file over
/// 2 MB, one that isn't an EQ file or has a line a profile can't keep (eqfile's words).
pub fn read_eq(path: &Path) -> Result<(Vec<u8>, Summary), Error> {
    let size = std::fs::metadata(path).map_err(worded(Call::Windows, path))?.len();
    if size > EQ_FILE_LIMIT {
        return Err(NotAnEqFile("File exceeds the 2 MB limit".to_owned()).into());
    }
    let raw = std::fs::read(path).map_err(worded(Call::Open, path))?;
    let summary = eqtext::summary(&files::decode(&raw))?;
    Ok((raw, summary))
}

/// A name with the number of a second name of the same words at its end ("EarPods (2)").
static NUMBERED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?s)^(.*[^{S}])( \(\d+\))$")).expect("a valid pattern"));

/// What a cut name may not end in: "…A (" of "…A (2)", a dash or a comma left alone.
const CUT_END: &[char] = &[' ', '.', '-', ',', '(', '['];

/// A reserved device name, also as "CON .txt" or "CON.anything" (textfile._reserved).
fn reserved(name: &str) -> bool {
    let first = name.split('.').next().unwrap_or("").trim_end_matches(' ');
    RESERVED.contains(&words::upper(first).as_str())
}

/// Python's s[:end] for an end of 0 or less: counted from the text's end.
fn cut_from_end(s: &str, end: i64) -> String {
    let keep = (words::char_len(s) as i64 + end).max(0) as usize;
    if end == 0 { String::new() } else { words::cut(s, keep).to_owned() }
}

/// textfile.safe_name(name, fallback, room, keep_ext=False), where the room can be 0 or less (a name ending in a
/// number of 75 digits or more): Python then cut from the name's end.
fn safe_name_room(name: &str, fallback: &str, room: i64) -> String {
    if room > 0 {
        return files::safe_name(name, fallback, room as usize, false);
    }
    let cleaned = files::safe_name(name, "", usize::MAX, false);
    if words::char_len(&cleaned) as i64 <= room {
        return if cleaned.is_empty() { fallback.to_owned() } else { cleaned };
    }
    let cut = |s: &str| cut_from_end(s, room).trim_end_matches(CUT_END).to_owned();
    let mut out = cut(&cleaned);
    if out.is_empty() {
        out = cut(if fallback.is_empty() { "file" } else { fallback });
    }
    if reserved(&out) {
        out = cut(&format!("_{out}"));
    }
    if out.is_empty() { fallback.to_owned() } else { out }
}

/// A profile's file in APO's profiles folder: the name made safe, at most 80 characters before ".txt", with the
/// number of a second name of the same words (" (2)", from unique_name) and `suffix` (" 2") after the cut, so a cut
/// never ends in " (" or "(2" and two numbered names keep two files. Never one of the switcher's own files (a profile
/// named "_compare" was written over by the on/off hotkey): "EQ " in front then.
pub fn file_name(name: &str, suffix: &str) -> String {
    let long = words::char_len(name) + words::char_len(suffix) > 80;
    let (head, tail) = match NUMBERED.captures(name) {
        Some(m) if long => (m.get(1).map_or(name, |g| g.as_str()), m.get(2).map_or("", |g| g.as_str())),
        _ => (name, ""),
    };
    let room = 80 - (words::char_len(tail) + words::char_len(suffix)) as i64;
    let file = format!("{}{tail}{suffix}.txt", safe_name_room(head, "EQ", room));
    let lower = words::lower(&file);
    if lower == OLD_TRIAL_FILE || lower == COMPARE_FILE { format!("EQ {file}") } else { file }
}

/// An empty record list, for settings that have none.
static NO_PROFILES: LazyLock<Dict> = LazyLock::new(Dict::new);

impl Switcher {
    /// The profiles' records, by id.
    pub fn profiles(&self) -> &Dict {
        self.s.get("profiles").and_then(Value::as_dict).unwrap_or(&NO_PROFILES)
    }

    pub(crate) fn profiles_mut(&mut self) -> &mut Dict {
        let entry = self.s.entry("profiles".to_owned()).or_insert_with(|| Value::Dict(Dict::new()));
        if !matches!(entry, Value::Dict(_)) {
            *entry = Value::Dict(Dict::new());
        }
        match entry {
            Value::Dict(d) => d,
            _ => unreachable!("made a record list just above"),
        }
    }

    /// A profile's record (none when it has no record, or an empty one).
    fn profile_record(&self, pid: &str) -> Option<&Dict> {
        self.profiles().get(pid).and_then(Value::as_dict).filter(|p| !p.is_empty())
    }

    /// A profile, as the screens read it.
    pub fn profile(&self, pid: &str) -> Option<Profile> {
        let p = self.profile_record(pid)?;
        let filters = match p.get("filters") {
            Some(Value::Int(n)) => (*n).max(0) as u64,
            Some(Value::BigInt(t)) if !t.starts_with('-') => u64::MAX,
            _ => 0,
        };
        let text = |key: &str| text_of(p, key).map(str::to_owned);
        Some(Profile {
            id: pid.to_owned(),
            name: text("name")?,
            file: text("file")?,
            filters,
            preamp: p.get("preamp").and_then(Value::as_f64).unwrap_or(0.0),
            graphic: p.get("graphic").is_some_and(truthy),
            source: text("source"),
            added: text("added"),
            changed: text("changed"),
        })
    }

    pub fn profile_name(&self, pid: &str) -> Option<String> {
        text_of(self.profile_record(pid)?, "name").map(str::to_owned)
    }

    /// A profile's file name in the profiles folder.
    pub(crate) fn profile_file(&self, pid: &str) -> Option<String> {
        text_of(self.profile_record(pid)?, "file").map(str::to_owned)
    }

    /// A name no other profile has (in any case): " (2)", " (3)" … after it when taken. `but`: a profile whose own
    /// name doesn't count (its rename).
    pub(crate) fn unique_name(&self, name: &str, but: Option<&str>) -> String {
        let taken: Vec<String> = self
            .profiles()
            .iter()
            .filter(|(id, _)| Some(id.as_str()) != but)
            .filter_map(|(_, p)| p.as_dict().and_then(|p| text_of(p, "name")).map(words::lower))
            .collect();
        let (mut out, mut n) = (name.to_owned(), 2);
        while taken.contains(&words::lower(&out)) {
            out = format!("{name} ({n})");
            n += 1;
        }
        out
    }

    /// An EQ file copied into APO's profiles folder as a new profile, named `name` or from the file's name. Returns
    /// its id. Refused without APO ("Equalizer APO isn't installed. Install it to import and save profiles.") and while
    /// read-only; a file that can't be a profile says why (read_eq).
    pub fn import_profile(&mut self, path: &Path, name: Option<&str>) -> Result<String, Error> {
        if !self.apo.found() {
            return Err(
                io::Error::other("Equalizer APO isn't installed. Install it to import and save profiles.").into()
            );
        }
        self.require_writable()?;
        let (raw, info) = read_eq(path)?;
        let given = match name.filter(|n| !n.is_empty()) {
            Some(n) => n.to_owned(),
            None => eqtext::name_from_file(&path.to_string_lossy()),
        };
        let given = words::strip(&given);
        let name = self.unique_name(if given.is_empty() { "EQ" } else { given }, None);
        let folder = self.apo.profiles();
        let (mut file, mut n) = (file_name(&name, ""), 2);
        while folder.join(&file).exists() {
            // (the number after the cut: safe_name("<name of 77 or more> 2", 80) would cut it off, so each try would
            // give the same file name and this would never end)
            file = file_name(&name, &format!(" {n}"));
            n += 1;
        }
        files::make_folder(&folder).map_err(worded(Call::Windows, &folder))?;
        let target = folder.join(&file);
        files::write_atomic(&target, &raw).map_err(worded(Call::Windows, &target))?;
        let pid = loop {
            let id = (self.new_id)();
            if !self.profiles().contains_key(&id) {
                break id;
            }
        };
        let mut record = Dict::new();
        record.insert("name".to_owned(), Value::Str(name));
        record.insert("file".to_owned(), Value::Str(file));
        record.insert("filters".to_owned(), Value::Int(info.filters as i64));
        record.insert("preamp".to_owned(), Value::Float(info.preamp));
        record.insert("graphic".to_owned(), Value::Bool(info.graphic));
        record.insert("source".to_owned(), Value::Str(py::abspath(path).to_string_lossy().into_owned()));
        record.insert("added".to_owned(), Value::Str(self.clock.now().minute_stamp()));
        self.profiles_mut().insert(pid.clone(), Value::Dict(record));
        self.save()?;
        self.tell(Told::new(What::Profiles));
        Ok(pid)
    }

    /// A profile whose file is gone from the profiles folder ("  (file missing)" in Profiles).
    pub fn profile_missing(&self, pid: &str) -> bool {
        self.profile_file(pid).is_some_and(|file| !self.apo.profiles().join(file).is_file())
    }

    /// Is there a profile of this file already: made from it, or with the same contents (brought over from EQ
    /// Switcher, or imported from a copy)?
    pub fn has_profile_like(&self, path: &Path) -> bool {
        let Ok(raw) = std::fs::read(path) else { return false };
        let here = words::normcase(&py::abspath(path).to_string_lossy());
        self.profiles().values().filter_map(Value::as_dict).any(|p| {
            words::normcase(text_of(p, "source").unwrap_or("")) == here
                || text_of(p, "file")
                    .is_some_and(|f| std::fs::read(self.apo.profiles().join(f)).is_ok_and(|b| b == raw))
        })
    }

    /// The names shown of the devices that list a profile, in the order of the records ("Used by").
    pub fn used_by(&self, pid: &str) -> Vec<String> {
        let Some(records) = self.device_records() else { return Vec::new() };
        records
            .values()
            .filter_map(Value::as_dict)
            .filter(|d| {
                d.get("profiles").and_then(Value::as_list).is_some_and(|l| l.iter().any(|i| i.as_str() == Some(pid)))
            })
            .map(|d| shown(Some(d)))
            .collect()
    }

    /// The keys of the devices that have this profile switched on (not only in their list: used_by gives both), in
    /// the order of the lists of devices.
    pub fn on_for(&self, pid: &str) -> Vec<String> {
        let Some(records) = self.device_records() else { return Vec::new() };
        let mut keys: Vec<_> = records
            .iter()
            .filter(|(_, d)| d.as_dict().and_then(|d| text_of(d, "active")) == Some(pid))
            .map(|(k, _)| (self.device_sort_key(k), k.clone()))
            .collect();
        keys.sort_by(|a, b| a.0.cmp(&b.0));
        keys.into_iter().map(|(_, k)| k).collect()
    }
}
