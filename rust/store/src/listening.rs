//! Your EQs to compare (app\eq\listening.py): one list per IEM or headphone (the measurement's name), kept between
//! sessions in data\eq\listen.json, {device: {"used": time, "eqs": [EQ]}}. Each EQ: its name, filters, a note on
//! where it came from, whether it's drawn on the graph, its colour, when it was added, and for a graphic EQ's result
//! its engine ("graphic", so its row says "10 bands").
//!
//! At most 12 EQs a list (each plays through its own filters all the time, so switching is instant) and 300 lists:
//! past that, the one used longest ago goes. Looking at a list counts as using it, noted at most once a day. A list
//! read back is checked as a list saved is (a hand-edited EQ that isn't one is left out; two with one key are told
//! apart). One change of the file at a time; a file that isn't an object is set aside as listen.json.bad and said
//! once; one another program has open is an error, so nothing is written over it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base::clock::Clock;
use base::files::{self, Kind as FileKind};
use base::places::Places;
use base::pyjson::{Dict, Value};
use base::words;
use eqset::py as pyv;

use crate::filters::clean_filters;
use crate::py::{big_float, text_cut};
use crate::{StoreError, locks};

/// The most EQs in one list.
pub const MAX_EQS: usize = 12;
/// The most lists.
pub const MAX_LISTS: usize = 300;
/// A list looked at is noted as used at most this often (seconds).
const NOTED_EVERY: f64 = 86400.0;

pub struct Listening {
    path: PathBuf,
    clock: Arc<dyn Clock>,
    max_lists: usize,
}

/// The device's name as lists are kept under it: runs of spaces made one, none at the ends, 300 characters at most;
/// "Select a measurement first" when nothing is left.
pub fn clean_device_name(name: &str) -> Result<String, StoreError> {
    let name = words::cut(&words::collapse_spaces(name), 300).to_owned();
    if name.is_empty() {
        return Err(StoreError::words("Select a measurement first"));
    }
    Ok(name)
}

/// One EQ of a list checked (listening._clean), `i` its place: no name gets "EQ <i + 1>"; no filters: "“<name>” has
/// no filters"; one that isn't an EQ: "EQ <i + 1> in the list is invalid".
pub fn clean(e: &Value, i: usize, now: f64) -> Result<Dict, StoreError> {
    let Value::Dict(d) = e else {
        return Err(StoreError::words(format!("EQ {} in the list is invalid", i + 1)));
    };
    let mut name = words::cut(&words::collapse_spaces(&text_cut(d.get("name"), usize::MAX)), 80).to_owned();
    if name.is_empty() {
        name = format!("EQ {}", i + 1);
    }
    let filters = clean_filters(d.get("filters"))?;
    if filters.is_empty() {
        return Err(StoreError::words(format!("\u{201c}{}\u{201d} has no filters", words::cut(&name, 60))));
    }
    let mut out = Dict::new();
    if d.get("engine").and_then(Value::as_str) == Some("graphic") {
        out.insert("engine".to_owned(), Value::from("graphic"));
    }
    let key = match d.get("key") {
        Some(k) if pyv::truthy(k) => words::cut(&pyv::str_of(k), 40).to_owned(),
        _ => words::cut(&format!("eq{i}"), 40).to_owned(),
    };
    out.insert("key".to_owned(), Value::Str(key));
    out.insert("name".to_owned(), Value::Str(name));
    out.insert("note".to_owned(), Value::Str(text_cut(d.get("note"), 200)));
    out.insert("filters".to_owned(), Value::List(filters));
    out.insert("shown".to_owned(), Value::Bool(d.get("shown") != Some(&Value::Bool(false))));
    let color = match d.get("color") {
        Some(Value::Int(c)) if (0..64).contains(c) => Value::Int(*c),
        _ => Value::Int(i as i64),
    };
    out.insert("color".to_owned(), color);
    let added = match d.get("added") {
        Some(Value::Int(a)) => *a as f64,
        Some(Value::BigInt(t)) => big_float(t)?,
        Some(Value::Float(a)) => *a,
        _ => now,
    };
    out.insert("added".to_owned(), Value::Float(added));
    Ok(out)
}

/// Cleaned EQs, each with its place in the list, read back with every key different (listening.get): an EQ whose key
/// one before it has gets "<key>-<place>" (two with one key: ✕ would remove the wrong one). The keys are kept in a set,
/// as listening.py's, so a hand-edited list of thousands of EQs is checked in a moment.
pub fn keys_told_apart(eqs: impl IntoIterator<Item = (usize, Dict)>) -> Vec<Value> {
    let mut keys: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for (i, mut e) in eqs {
        let mut key = e.get("key").and_then(Value::as_str).unwrap_or_default().to_owned();
        if keys.contains(&key) {
            key = format!("{key}-{i}");
            e.insert("key".to_owned(), Value::Str(key.clone()));
        }
        keys.insert(key);
        out.push(Value::Dict(e));
    }
    out
}

/// A list's "used" time as the 300-list limit and the once-a-day note read it: a number (true is 1), else 0. An
/// integer no float holds is past every time.
fn used_of(list: &Dict) -> f64 {
    match list.get("used") {
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Int(u)) => *u as f64,
        Some(Value::BigInt(t)) => t.parse().unwrap_or(f64::INFINITY),
        Some(Value::Float(u)) => *u,
        _ => 0.0,
    }
}

impl Listening {
    pub fn new(path: impl Into<PathBuf>, clock: Arc<dyn Clock>) -> Listening {
        Listening { path: path.into(), clock, max_lists: MAX_LISTS }
    }

    pub fn of(places: &Places, clock: Arc<dyn Clock>) -> Listening {
        Listening::new(places.eq_data.join("listen.json"), clock)
    }

    /// The same lists with another limit of lists (the tests' small one).
    pub fn with_max_lists(self, max_lists: usize) -> Listening {
        Listening { max_lists, ..self }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read(&self) -> Result<Dict, StoreError> {
        match files::read_json_kept(&self.path, FileKind::Dict)? {
            Value::Dict(d) => Ok(d),
            _ => Ok(Dict::new()),
        }
    }

    /// This IEM's list ([] when it has none), each EQ checked as a saved one is (listening.get). Looking at it counts
    /// as using it, written at most once a day (that write is quiet: a list shown needn't fail on it).
    pub fn get(&self, device: &str) -> Result<Vec<Value>, StoreError> {
        let device = clean_device_name(device)?;
        let now = self.clock.now().unix;
        let lst = {
            let lock = locks::of(&self.path);
            let _one = locks::hold(&lock);
            let mut data = self.read()?;
            if let Some(Value::Dict(l)) = data.get_mut(&device)
                && now - used_of(l) > NOTED_EVERY
            {
                l.insert("used".to_owned(), Value::Float(now));
                let _ = files::write_json(&self.path, &Value::Dict(data.clone()), None);
            }
            data.shift_remove(&device)
        };
        let eqs = match &lst {
            Some(Value::Dict(l)) => l.get("eqs").and_then(Value::as_list).cloned().unwrap_or_default(),
            _ => Vec::new(),
        };
        // (1.7.17 stopped the whole list on a hand-edited number no float holds; here that EQ is left out too)
        Ok(keys_told_apart(eqs.iter().enumerate().filter_map(|(i, e)| clean(e, i, now).ok().map(|e| (i, e)))))
    }

    /// This IEM's list replaced (listening.put), checked and cleaned: "EQ list is missing", "Limit of 12 EQs per
    /// headphone or IEM reached. Remove one first."; an emptied list goes. The list as kept.
    pub fn put(&self, device: &str, eqs: &Value) -> Result<Vec<Value>, StoreError> {
        let device = clean_device_name(device)?;
        let Value::List(eqs) = eqs else { return Err(StoreError::words("EQ list is missing")) };
        if eqs.len() > MAX_EQS {
            return Err(StoreError::words(format!(
                "Limit of {MAX_EQS} EQs per headphone or IEM reached. Remove one first."
            )));
        }
        let now = self.clock.now().unix;
        let eqs: Vec<Value> =
            eqs.iter().enumerate().map(|(i, e)| clean(e, i, now).map(Value::Dict)).collect::<Result<_, _>>()?;
        let lock = locks::of(&self.path);
        let _one = locks::hold(&lock);
        let mut data = self.read()?;
        data.shift_remove(&device);
        if !eqs.is_empty() {
            let mut list = Dict::new();
            list.insert("used".to_owned(), Value::Float(now));
            list.insert("eqs".to_owned(), Value::List(eqs.clone()));
            data.insert(device, Value::Dict(list));
        }
        while data.len() > self.max_lists {
            // (Python's min(): the first of the lists used longest ago; a time that is no number never counts as
            // earlier, so the first list holding one goes only when nothing before it is earlier)
            let mut oldest: Option<(usize, f64)> = None;
            for (at, list) in data.values().enumerate() {
                let used = match list {
                    Value::Dict(l) => used_of(l),
                    _ => 0.0,
                };
                if oldest.is_none_or(|(_, o)| used < o) {
                    oldest = Some((at, used));
                }
            }
            let at = oldest.map_or(0, |(at, _)| at);
            data.shift_remove_index(at);
        }
        files::write_json(&self.path, &Value::Dict(data), None)?;
        Ok(eqs)
    }
}
