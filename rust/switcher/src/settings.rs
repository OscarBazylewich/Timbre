//! settings.json, the app's one settings file (data folder), as the switcher reads it (app\switcher\core.py's
//! _load): every key kept, the keys of other parts (Listen's, Find's, the graph's, Features…) as they are, and the
//! switcher's own checked as they are read, so no value a hand edit, a restored backup or EQ Switcher left can break
//! a screen or begin a line of Equalizer APO's own:
//! - profiles: {id (10 hex): {"name", "file" (its copy in APO's "Timbre\profiles"), "filters" (switched on),
//!   "preamp" (dB), "graphic", "source" (the file it was made from), "added", "changed"}}; EQ Switcher's records may
//!   carry other keys, kept;
//! - devices: {key ("Headset|EarPods"): {"label" (Windows' name), "nickname" (yours, 60 characters at most),
//!   "guids" (every endpoint seen for it), "profiles" [ids, in the hotkey's order], "active" (id or null), "last"
//!   (the EQ before Off)}}, in the order that switcher.txt lists them and Undo puts a device back in;
//! - hidden_devices: [keys] of the devices that you removed while Windows still lists them;
//! - notify, hotkey, onoff_hotkey, autostart, told_tray, offline, page, onoff_matched, profiles_matched.
//!
//! The keys come back in 1.7.17's order: the keys the switcher doesn't own first, in the file's order, then its own
//! (DEFAULTS' order), then hidden_devices where the file had it or last.

use std::path::Path;

use base::files::{self, Kind};
use base::pyjson::{Dict, Value};
use base::words;

use crate::apo::{device_id_ok, plain_profile_file};
use crate::py::{self, Call, py_str, truthy};

/// The switcher's own settings and their values at first.
pub fn defaults() -> Vec<(&'static str, Value)> {
    vec![
        ("profiles", Value::Dict(Dict::new())),
        ("devices", Value::Dict(Dict::new())),
        ("notify", Value::Bool(true)),
        ("hotkey", Value::from("Ctrl+Alt+E")),
        ("autostart", Value::Bool(false)),
        ("told_tray", Value::Bool(false)),
        ("offline", Value::Bool(false)),
        ("page", Value::from("eq")),
        ("onoff_hotkey", Value::from("Ctrl+Alt+Space")),
        ("onoff_matched", Value::Bool(true)),
        ("profiles_matched", Value::Bool(false)),
    ]
}

/// Whether a value is of the kind of a setting's default (Python's isinstance: true is no number here).
fn same_kind(v: &Value, default: &Value) -> bool {
    matches!(
        (v, default),
        (Value::Dict(_), Value::Dict(_)) | (Value::Bool(_), Value::Bool(_)) | (Value::Str(_), Value::Str(_))
    )
}

/// A profile record from a settings file, its values of the types the app uses: a pre-amp that is no finite number is
/// 0, filters that are no whole number of 0 or more 0, a source that is no text left out (a hand edit, a restored
/// backup or EQ Switcher's record had null or words there, and the Devices and Profiles screens failed as they were
/// drawn). Its other keys stay as they are, in their order.
pub fn checked_profile(p: &Dict) -> Dict {
    let mut p = p.clone();
    let preamp = match p.get("preamp") {
        Some(Value::Int(i)) => *i as f64,
        // (an integer past 64 bits: a number too large for a float stopped 1.7.17's start; 0 here)
        Some(Value::BigInt(t)) => t.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(0.0),
        Some(Value::Float(x)) if x.is_finite() => *x,
        _ => 0.0,
    };
    p.insert("preamp".to_owned(), Value::Float(preamp));
    let filters = match p.get("filters") {
        Some(Value::Int(n)) if *n >= 0 => Value::Int(*n),
        Some(Value::BigInt(t)) if !t.starts_with('-') => Value::BigInt(t.clone()),
        _ => Value::Int(0),
    };
    p.insert("filters".to_owned(), filters);
    if p.get("source").is_some_and(|s| !matches!(s, Value::Str(_))) {
        p.shift_remove("source");
    }
    p
}

/// A device record from a settings file, made again from what can be used: Windows' name (text; else the key),
/// Windows ids only, its profiles that exist (in their order), the one on and the one on last only among them, your
/// name trimmed to 60 characters. Other keys of the record go.
fn checked_device(key: &str, d: &Dict, profiles: &Dict) -> Dict {
    let ids: Vec<Value> = match d.get("profiles") {
        Some(Value::List(l)) => {
            l.iter().filter(|i| i.as_str().is_some_and(|i| profiles.contains_key(i))).cloned().collect()
        }
        _ => Vec::new(),
    };
    let label = match d.get("label") {
        Some(v) if truthy(v) => py_str(v),
        _ => key.to_owned(),
    };
    let guids: Vec<Value> = match d.get("guids") {
        Some(Value::List(l)) => l.iter().filter(|g| g.as_str().is_some_and(device_id_ok)).cloned().collect(),
        _ => Vec::new(),
    };
    let active = d.get("active").filter(|a| ids.contains(a)).cloned().unwrap_or(Value::Null);
    let mut out = Dict::new();
    out.insert("label".to_owned(), Value::Str(label));
    out.insert("guids".to_owned(), Value::List(guids));
    out.insert("profiles".to_owned(), Value::List(ids.clone()));
    out.insert("active".to_owned(), active);
    if let Some(Value::Str(name)) = d.get("nickname") {
        let name = words::strip(name);
        if !name.is_empty() {
            out.insert("nickname".to_owned(), Value::from(words::cut(name, 60)));
        }
    }
    // (the EQ it had before it was switched off: the on/off hotkey's way back)
    if let Some(last) = d.get("last").filter(|l| ids.contains(l)) {
        out.insert("last".to_owned(), last.clone());
    }
    out
}

/// The settings as the switcher uses them, from what a settings file holds (see the module's words).
pub fn checked(s: &Dict) -> Dict {
    let defaults = defaults();
    let mut out: Dict =
        s.iter().filter(|(k, _)| !defaults.iter().any(|(d, _)| d == k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    for (key, default) in defaults {
        let value = s.get(key).filter(|v| same_kind(v, &default)).cloned().unwrap_or(default);
        out.insert(key.to_owned(), value);
    }
    let profiles: Dict = match out.get("profiles") {
        Some(Value::Dict(all)) => all
            .iter()
            .filter_map(|(id, p)| {
                let p = p.as_dict()?;
                p.get("name")?.as_str()?;
                let file = p.get("file")?.as_str()?;
                plain_profile_file(file).then(|| (id.clone(), Value::Dict(checked_profile(p))))
            })
            .collect(),
        _ => Dict::new(),
    };
    let devices: Dict = match out.get("devices") {
        Some(Value::Dict(all)) => all
            .iter()
            .filter_map(|(k, d)| Some((k.clone(), Value::Dict(checked_device(k, d.as_dict()?, &profiles)))))
            .collect(),
        _ => Dict::new(),
    };
    out.insert("profiles".to_owned(), Value::Dict(profiles));
    out.insert("devices".to_owned(), Value::Dict(devices));
    // (older settings have none; a damaged value: none hidden)
    let hidden = match s.get("hidden_devices") {
        Some(Value::List(l)) if l.iter().all(|k| matches!(k, Value::Str(_))) => Value::List(l.clone()),
        _ => Value::List(Vec::new()),
    };
    out.insert("hidden_devices".to_owned(), hidden);
    // (Match loudness's two settings, which versions before 1.7.17 put aside in Features while it was hidden, come
    // back: its tick boxes always show)
    let mine = match out.get_mut("features_kept") {
        Some(Value::Dict(kept)) => kept.shift_remove("match loudness"),
        _ => None,
    };
    if let Some(Value::Dict(mine)) = mine {
        for key in ["onoff_matched", "profiles_matched"] {
            if let Some(v) = mine.get(key) {
                out.insert(key.to_owned(), Value::Bool(truthy(v)));
            }
        }
    }
    out
}

/// What reading settings.json gave.
pub(crate) struct Loaded {
    pub s: Dict,
    /// The words to say once at start ("" when none).
    pub problem: String,
    /// Another program holds the file: nothing is saved, and nothing of APO's is changed, until the next start.
    pub read_only: bool,
    /// The settings were damaged and set aside: switcher.txt isn't written by itself until you change something.
    pub hold: bool,
    /// The file was there before this start.
    pub existed: bool,
}

/// The settings in `path`, checked. One that can't be read isn't written over: a damaged one is kept as .bad (and
/// said), a locked one (another program has it open) makes the switcher read-only until the next start, so neither
/// the settings nor APO's file are changed. `own_folder`: the app's folder in APO's config folder, for the words.
pub(crate) fn load(path: &Path, own_folder: &str) -> Loaded {
    let existed = path.exists();
    let (mut problem, mut read_only) = (String::new(), false);
    let raw = match files::read_json_kept(path, Kind::Dict) {
        Ok(Value::Dict(d)) => d,
        Ok(_) => Dict::new(),
        Err(e) => {
            read_only = true;
            problem = format!(
                "Couldn't read the settings file ({}). Your device EQs are unchanged. Close any app using this file and \
                 restart Timbre.",
                py::os_words(&e, Call::Open, path)
            );
            Dict::new()
        }
    };
    // (the files set aside in the data folder since they were last taken: at the app's start, the switcher reads the
    // first; taken from the settings' own folder only, so tests side by side each take their own)
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let aside = files::take_set_aside_files_under(folder);
    let mut hold = false;
    if !aside.is_empty() {
        let mine: Vec<bool> = aside.iter().map(|(p, _)| py::same_path(p, path)).collect();
        // (APO's file not written until you change a device's EQ, only when the switcher's own settings were set
        // aside: from those empty settings every EQ would go off. A file of another part, e.g. history.json, set
        // aside before this start leaves the settings, and so APO's file, as they were)
        hold = mine.contains(&true);
        // (the settings' own words, the text survey 2026-11-24; a file of another part keeps the shared words. Joined
        // after a problem already said, e.g. a locked settings file, so that one is not lost)
        let mut parts: Vec<String> = Vec::new();
        if !problem.is_empty() {
            parts.push(problem);
        }
        for ((p, bad), own) in aside.iter().zip(&mine) {
            parts.push(if *own {
                format!(
                    "Couldn't read {}. Backed it up as {} in the data folder and created a new settings file. Your \
                     device EQs are unchanged, but profiles were reset: re-import them in Profiles from Equalizer \
                     APO's “{}\\profiles” folder.",
                    py::basename(p),
                    py::basename(bad),
                    own_folder
                )
            } else {
                files::set_aside_words(p, bad)
            });
        }
        problem = parts.join(" ");
    }
    Loaded { s: checked(&raw), problem, read_only, hold, existed }
}
