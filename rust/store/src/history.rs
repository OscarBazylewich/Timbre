//! History (app\eq\history.py): past EQs kept between sessions in data\eq\history.json, oldest first, one line of
//! JSON as 1.7.17 writes it. Each entry: its key, the run it came from (base), the IEM or headphone, the target and
//! its file, the measurement files, the method and a line about it, when, whether it was saved (Save filters or
//! Copy), the filters, the scores and pre-amp, the target adjustments, Rig change on or off, the fit range and the
//! curves' own values (site).
//!
//! The page adds an entry when an EQ is saved or copied (and after every run when History keeps "All results"). Its
//! key names the run and its filters (the page's EqHistory.filters_fingerprint), so the same EQ saved again updates its
//! entry (it stays saved once saved) and an edited version gets its own. At most 1,000 entries: past that the oldest
//! unsaved go first. Undo puts removed entries back as they were, their times kept. One change of the file at a time.
//! A file that isn't a list of entries is set aside as history.json.bad and said once; one another program has open
//! is an error, so nothing is written over it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base::clock::Clock;
use base::files::{self, Kind as FileKind};
use base::places::Places;
use base::pyjson::{self, Dict, Style, Value};
use base::words;
use eqset::py as pyv;
use sha1::{Digest, Sha1};

use crate::filters::clean_filters;
use crate::py::{self, int_of, number, text_cut};
use crate::{StoreError, locks};

/// The most entries kept.
pub const MAX: usize = 1000;
/// The entry's words, each kept to 300 characters.
pub const TEXT: [&str; 7] = ["key", "base", "device", "target", "target_file", "mode", "label"];

pub struct History {
    path: PathBuf,
    clock: Arc<dyn Clock>,
    max: usize,
}

/// A plain object (history._plain): numbers, words, yes/no and null only (a result's scores, the target
/// adjustments, the curves' values), its first 60 parts, keys cut to 40 characters and words to 200.
fn plain(v: Option<&Value>) -> Value {
    let mut out = Dict::new();
    if let Some(Value::Dict(d)) = v {
        for (k, v) in d.iter().take(60) {
            let kept = match v {
                Value::Str(s) => Value::Str(words::cut(s, 200).to_owned()),
                Value::Null | Value::Bool(_) | Value::Int(_) | Value::BigInt(_) | Value::Float(_) => v.clone(),
                Value::List(_) | Value::Dict(_) => continue,
            };
            // (two keys alike in their first 40 characters: the first one's place, the last one's value, as Python's
            // dict keeps them)
            out.insert(words::cut(k, 40).to_owned(), kept);
        }
    }
    Value::Dict(out)
}

/// An entry as it is kept (history._clean): its words short, its numbers numbers, its parts plain, its time `now`.
/// "EQ has no name" without a key; the filters' words when they can't be used.
pub fn clean(entry: &Value, now: f64) -> Result<Dict, StoreError> {
    let Value::Dict(d) = entry else { return Err(StoreError::words("EQ has no name")) };
    if !matches!(d.get("key"), Some(Value::Str(k)) if !words::strip(k).is_empty()) {
        return Err(StoreError::words("EQ has no name"));
    }
    let mut e = Dict::new();
    for k in TEXT {
        e.insert(k.to_owned(), Value::Str(text_cut(d.get(k), 300)));
    }
    // (the parts in 1.7.17's order: the first one that is wrong is the one said)
    e.insert("when".to_owned(), Value::Float(now));
    e.insert("saved".to_owned(), Value::Bool(d.get("saved").is_some_and(pyv::truthy)));
    e.insert("filters".to_owned(), Value::List(clean_filters(d.get("filters"))?));
    let files: Vec<Value> = match d.get("meas_files") {
        Some(Value::List(l)) => {
            l.iter().take(200).map(|n| Value::Str(words::cut(&pyv::str_of(n), 300).to_owned())).collect()
        }
        _ => Vec::new(),
    };
    e.insert("meas_files".to_owned(), Value::List(files));
    e.insert("adjust".to_owned(), plain(d.get("adjust")));
    e.insert("result".to_owned(), plain(d.get("result")));
    e.insert("rms".to_owned(), number(d.get("rms"))?.map_or(Value::Null, Value::Float));
    e.insert("preamp".to_owned(), Value::Float(number(d.get("preamp"))?.unwrap_or(0.0)));
    let n = number(d.get("n_filters"))?.unwrap_or(0.0);
    e.insert("n_filters".to_owned(), if n.is_finite() { int_of(n) } else { Value::Int(0) });
    e.insert("site".to_owned(), plain(d.get("site")));
    e.insert("rig_convert".to_owned(), Value::Bool(d.get("rig_convert") != Some(&Value::Bool(false))));
    e.insert("band".to_owned(), band(d.get("band"))?);
    Ok(e)
}

/// The fit range of the scores, [from, to] as floats, or null.
fn band(v: Option<&Value>) -> Result<Value, StoreError> {
    let Some(Value::List(b)) = v else { return Ok(Value::Null) };
    if b.len() != 2 {
        return Ok(Value::Null);
    }
    let mut out = Vec::with_capacity(2);
    for x in b {
        // (one that is no number ends the test before the next is read, as Python's all() does)
        match number(Some(x))? {
            Some(f) => out.push(Value::Float(f)),
            None => return Ok(Value::Null),
        }
    }
    Ok(Value::List(out))
}

/// An entry of the file as the screens can use it (history._as_read), its own time kept (one that is no finite
/// number: 0); none for what isn't an entry (a key that is a list, no filters, numbers no float holds).
fn as_read(e: &Value, now: f64) -> Option<Value> {
    let mut kept = clean(e, now).ok()?;
    // (1.7.17 stopped History from opening on a time of more than 308 digits: math.isfinite raised; here it is 0)
    let when = match e.get("when") {
        Some(Value::Int(i)) => *i as f64,
        Some(Value::BigInt(t)) => t.parse().unwrap_or(f64::INFINITY),
        Some(Value::Float(x)) => *x,
        _ => 0.0,
    };
    kept.insert("when".to_owned(), Value::Float(if when.is_finite() { when } else { 0.0 }));
    Some(Value::Dict(kept))
}

fn key(e: &Value) -> &str {
    e.get("key").and_then(Value::as_str).unwrap_or_default()
}

fn saved(e: &Value) -> bool {
    e.get("saved").is_some_and(pyv::truthy)
}

impl History {
    pub fn new(path: impl Into<PathBuf>, clock: Arc<dyn Clock>) -> History {
        History { path: path.into(), clock, max: MAX }
    }

    pub fn of(places: &Places, clock: Arc<dyn Clock>) -> History {
        History::new(places.eq_data.join("history.json"), clock)
    }

    /// The same History with another limit (the tests' small one).
    pub fn with_max(self, max: usize) -> History {
        History { max, ..self }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn now(&self) -> f64 {
        self.clock.now().unix
    }

    /// Every entry, oldest first (history.entries).
    pub fn entries(&self) -> Result<Vec<Value>, StoreError> {
        let now = self.now();
        let read = files::read_json_kept(&self.path, FileKind::List)?;
        Ok(read.as_list().map(|l| l.iter().filter_map(|e| as_read(e, now)).collect()).unwrap_or_default())
    }

    fn write(&self, items: &[Value]) -> Result<(), StoreError> {
        files::write_json(&self.path, &Value::List(items.to_vec()), None)?;
        Ok(())
    }

    /// Past the limit, the oldest unsaved entry goes first, else the oldest (history._trim).
    fn trim(&self, items: &mut Vec<Value>) {
        while items.len() > self.max {
            let at = items.iter().position(|x| !saved(x)).unwrap_or(0);
            items.remove(at);
        }
    }

    /// An entry added, or the one with its key updated (it stays saved once saved): every entry.
    pub fn add(&self, entry: &Value) -> Result<Vec<Value>, StoreError> {
        let mut e = clean(entry, self.now())?;
        let lock = locks::of(&self.path);
        let _one = locks::hold(&lock);
        let mut items = self.entries()?;
        let k = e.get("key").and_then(Value::as_str).unwrap_or_default().to_owned();
        if let Some(at) = items.iter().position(|x| key(x) == k) {
            let was_saved = saved(&items[at]);
            if was_saved {
                e.insert("saved".to_owned(), Value::Bool(true));
            }
            items.remove(at);
        }
        items.push(Value::Dict(e));
        self.trim(&mut items);
        self.write(&items)?;
        Ok(items)
    }

    /// Entries removed a moment ago put back as they were (History's Undo, history.restore): each with its own time,
    /// in its place by that time; one whose key is back meanwhile stays as it is now; still at most the limit.
    pub fn restore(&self, back: &Value) -> Result<Vec<Value>, StoreError> {
        let Value::List(back) = back else {
            return Err(StoreError::words("No history entries to restore"));
        };
        let lock = locks::of(&self.path);
        let _one = locks::hold(&lock);
        let mut items = self.entries()?;
        let mut have: Vec<String> = items.iter().map(|x| key(x).to_owned()).collect();
        let now = self.now();
        for entry in back {
            let when = match entry {
                Value::Dict(d) => number(d.get("when"))?,
                _ => None,
            };
            let Some(when) = when else { continue };
            let Some(k) = entry.get("key").and_then(Value::as_str) else { continue };
            if have.iter().any(|h| h == k) {
                continue;
            }
            let mut e = clean(entry, now)?;
            e.insert("when".to_owned(), Value::Float(when));
            have.push(e.get("key").and_then(Value::as_str).unwrap_or_default().to_owned());
            items.push(Value::Dict(e));
        }
        // (by time, the same times in their order; Python's `when or 0` makes -0.0 a 0, and a time that is no number,
        // which never comes from History's own entries, goes last)
        let when_of = |x: &Value| {
            let w = x.get("when").and_then(Value::as_f64).unwrap_or(0.0);
            if w == 0.0 { 0.0 } else { w }
        };
        items.sort_by(|a, b| when_of(a).total_cmp(&when_of(b)));
        self.trim(&mut items);
        self.write(&items)?;
        Ok(items)
    }

    /// The entries with these keys removed (None: all of them, the file not read first): what is left.
    pub fn remove(&self, keys: Option<&[String]>) -> Result<Vec<Value>, StoreError> {
        let lock = locks::of(&self.path);
        let _one = locks::hold(&lock);
        let items = match keys {
            None => Vec::new(),
            Some(keys) => self.entries()?.into_iter().filter(|x| !keys.iter().any(|k| k == key(x))).collect(),
        };
        self.write(&items)?;
        Ok(items)
    }
}

/// Every entry's key, in order (an add answers with these and the entry as kept, not the whole History).
pub fn keys(items: &[Value]) -> Vec<String> {
    items.iter().map(|x| key(x).to_owned()).collect()
}

/// A short fingerprint of filters (the page's EqHistory.filters_fingerprint): the same EQ saved as it is and edited
/// are two entries; the same filters in another order are one. The first 8 hex digits of sha1 over Python's JSON
/// text of the sorted rows [type, freq, gain, q, on]. None when a filter has no number where one must be.
pub fn fingerprint(filters: &[Value]) -> Option<String> {
    let mut rows = Vec::with_capacity(filters.len());
    for f in filters {
        let num = |k: &str| -> Option<Value> {
            match f.get(k)? {
                Value::Int(i) => Some(Value::Float(*i as f64)),
                Value::BigInt(t) => py::big_float(t).ok().map(Value::Float),
                Value::Float(x) => Some(Value::Float(*x)),
                Value::Bool(b) => Some(Value::Float(if *b { 1.0 } else { 0.0 })),
                Value::Str(s) => pyv::float_of(s).map(Value::Float),
                _ => None,
            }
        };
        let row = Value::List(vec![
            f.get("type").cloned().unwrap_or_else(|| Value::from("PK")),
            num("freq")?,
            num("gain")?,
            num("q")?,
            Value::Bool(f.get("enabled") != Some(&Value::Bool(false))),
        ]);
        rows.push(pyjson::dumps(&row, &Style::COMPACT));
    }
    rows.sort();
    let text = pyjson::dumps(&Value::List(rows.into_iter().map(Value::Str).collect()), &Style::COMPACT);
    let hash = Sha1::digest(text.as_bytes());
    Some(hash.iter().take(4).map(|b| format!("{b:02x}")).collect())
}

/// An entry's key: its run and its filters' fingerprint ("<base>-<8 hex>").
pub fn key_of(base: &str, filters: &[Value]) -> Option<String> {
    Some(format!("{base}-{}", fingerprint(filters)?))
}

/// Whether a result goes into History (the page's add_to_history): a saved or copied EQ always; a run's result only
/// when History keeps "all" (history.keep), and not an EQ shown again from History.
pub fn should_add(saved: bool, keep: &str, from_history: bool) -> bool {
    saved || (keep == "all" && !from_history)
}

/// "Previously EQ'd" under Measurement: how many entries this device has and when the last one was made (the page
/// writes the words: "Previously EQ'd once · Last: <day>", "N times"); none when it has none.
pub fn previously(entries: &[Value], device: &str) -> Option<(usize, f64)> {
    let mine: Vec<f64> = entries
        .iter()
        .filter(|e| e.get("device").and_then(Value::as_str) == Some(device))
        .map(|e| e.get("when").and_then(Value::as_f64).unwrap_or(0.0))
        .collect();
    let last = mine.iter().copied().reduce(|a, b| if b > a { b } else { a })?;
    Some((mine.len(), last))
}
