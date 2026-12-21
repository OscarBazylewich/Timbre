//! The search's cache, cache\library.json (library.py's CACHE_PATH and _good_cache): {lower-case path: [time, size,
//! null or {"points", "fmin", "fmax"}]}, so a file of the same time and size isn't read again. 1.7.17 and this app
//! read each other's.

use base::pyjson::{Dict, Value};
use indexmap::IndexMap;

use crate::sniff::Sniff;

/// A file's line of the cache, its values as the file has them (written back unchanged).
#[derive(Clone, Debug, PartialEq)]
pub struct CacheEntry {
    pub mtime: Value,
    pub size: Value,
    /// What its sniff found; None for a file that isn't a curve.
    pub info: Option<Dict>,
}

/// A number of the cache (an int or a float; never true or false).
fn is_number(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::BigInt(_) | Value::Float(_))
}

/// Python's `number == x` of a cached number and a float (an int compared exactly, not as a float).
fn equals_float(v: &Value, x: f64) -> bool {
    match v {
        Value::Float(f) => *f == x,
        Value::Int(i) => x.fract() == 0.0 && x.abs() < 1e19 && i128::from(*i) == x as i128,
        _ => false,
    }
}

fn equals_size(v: &Value, size: u64) -> bool {
    match v {
        Value::Int(i) => u64::try_from(*i).is_ok_and(|i| i == size),
        Value::Float(f) => *f == size as f64 && size < (1 << 53),
        _ => false,
    }
}

impl CacheEntry {
    /// A file just read: its time, size and what its sniff found.
    pub fn fresh(mtime: f64, size: u64, info: Option<Sniff>) -> CacheEntry {
        let info = info.map(|s| {
            let mut d = Dict::new();
            d.insert("points".to_owned(), Value::Int(s.points as i64));
            d.insert("fmin".to_owned(), Value::Float(s.fmin));
            d.insert("fmax".to_owned(), Value::Float(s.fmax));
            d
        });
        CacheEntry { mtime: Value::Float(mtime), size: Value::Int(size as i64), info }
    }

    /// Whether it was made for a file of this time and size (the file hasn't changed since).
    pub fn same(&self, mtime: f64, size: u64) -> bool {
        equals_float(&self.mtime, mtime) && equals_size(&self.size, size)
    }

    /// What it says the file holds.
    pub fn sniff(&self) -> Option<Sniff> {
        let d = self.info.as_ref()?;
        let n = |k: &str| d.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        // (an odd cache's points that aren't a whole number count as their whole part: they are never shown)
        Some(Sniff { points: n("points").max(0.0) as u64, fmin: n("fmin"), fmax: n("fmax") })
    }

    fn value(&self) -> Value {
        let info = self.info.clone().map_or(Value::Null, Value::Dict);
        Value::List(vec![self.mtime.clone(), self.size.clone(), info])
    }
}

/// The cache's lines of the form the search writes: [time, size, null or {"points", "fmin", "fmax"} of numbers]. A
/// cache of another form (AutoEQ Local's brought over, another program's) made every search of 1.7.17 end in an error,
/// and was never written again; here its other lines are left out.
pub fn good_cache(cache: &Value) -> IndexMap<String, CacheEntry> {
    let Some(d) = cache.as_dict() else { return IndexMap::new() };
    d.iter()
        .filter_map(|(k, c)| {
            let [mtime, size, info] = c.as_list()?.as_slice() else { return None };
            if !is_number(mtime) || !is_number(size) {
                return None;
            }
            let info = match info {
                Value::Null => None,
                Value::Dict(i) if ["points", "fmin", "fmax"].iter().all(|f| i.get(*f).is_some_and(is_number)) => {
                    Some(i.clone())
                }
                _ => return None,
            };
            Some((k.clone(), CacheEntry { mtime: mtime.clone(), size: size.clone(), info }))
        })
        .collect()
}

/// The cache as its file holds it.
pub fn cache_value(entries: &IndexMap<String, CacheEntry>) -> Value {
    Value::Dict(entries.iter().map(|(k, c)| (k.clone(), c.value())).collect())
}
