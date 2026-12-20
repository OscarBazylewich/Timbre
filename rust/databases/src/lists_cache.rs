//! The lists kept on this PC (cache\databases.json, about 9 MB and 55,000 entries in use): {site address: {"time",
//! "items", "conf", "v"}}, written as json.dumps writes it, so 1.7.17 reads what this app writes and the other way
//! round. A list made by an older reading version ("v" below LIST_VERSION) is made again. A file of the wrong form,
//! damaged, or written by another program gives only its usable lists: no error, no refresh that fails until it is
//! deleted by hand.

use std::io;
use std::path::Path;

use base::files;
use base::pyjson::{self, Dict, Style, Value};
use sha1::{Digest, Sha1};

/// The version of the lists' reading: lists made by an older one are made again (2: modernGraphTool, comments taken
/// out of the configs).
pub const LIST_VERSION: i64 = 2;

/// The first part of an entry's id, the same for the same entry through every refresh: the first 12 hex digits of
/// sha1 over json.dumps([site address, kind, name, ref], sort_keys=True), as 1.7.17 made it, so Use buttons,
/// History's records and the list-only marks still find their entries (TS-T34). Kept with each entry in the lists
/// file ("h").
pub fn entry_base(site_url: &str, item: &Value) -> String {
    let get = |k: &str| item.get(k).cloned().unwrap_or(Value::Null);
    let key = Value::List(vec![Value::from(site_url), get("kind"), get("name"), get("ref")]);
    let text = pyjson::dumps(&key, &Style { sort_keys: true, ..Style::COMPACT });
    Sha1::digest(text.as_bytes()).iter().take(6).map(|b| format!("{b:02x}")).collect()
}

/// A number of the file as Python compares it (True and False are 1 and 0).
pub(crate) fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        other => other.as_f64(),
    }
}

/// The lists file's value: read whole; a file that holds one object and then more text gives that object (1.7.17
/// read it a site at a time and stopped at the object's end); anything that isn't JSON gives none.
fn read_value(path: &Path) -> Option<Value> {
    let text = files::read(path).ok()?;
    match pyjson::loads(&text) {
        Ok(v) => Some(v),
        Err(e) if e.words == "Extra data" && text.trim_start_matches([' ', '\t', '\n', '\r']).starts_with('{') => {
            pyjson::loads(&text[..e.at]).ok()
        }
        Err(_) => None,
    }
}

/// Every database's list as last downloaded (the lists file at `path`): {site address: its record}, each record
/// with its usable entries.
pub fn load_cache(path: &Path) -> Dict {
    read_value(path).map(good_cache).unwrap_or_default()
}

/// The records the app can use: {"time": a number, "items": [entries with a kind, a name, and no ref or one that is
/// an object]}, "conf" kept when it is an object (else null).
pub(crate) fn good_cache(cache: Value) -> Dict {
    let Value::Dict(sites) = cache else { return Dict::new() };
    let mut out = Dict::new();
    for (url, c) in sites {
        let Value::Dict(mut c) = c else { continue };
        if !c.get("time").is_some_and(|t| number(t).is_some()) || !matches!(c.get("items"), Some(Value::List(_))) {
            continue;
        }
        let Some(Value::List(items)) = c.get_mut("items").map(std::mem::take) else { continue };
        let items: Vec<Value> = items
            .into_iter()
            .filter_map(|it| match it {
                Value::Dict(it)
                    if matches!(it.get("kind"), Some(Value::Str(_)))
                        && matches!(it.get("name"), Some(Value::Str(_)))
                        && matches!(it.get("ref"), None | Some(Value::Dict(_))) =>
                {
                    Some(good_item(it))
                }
                _ => None,
            })
            .collect();
        let conf = match c.get_mut("conf").map(std::mem::take) {
            Some(Value::Dict(d)) => Value::Dict(d),
            _ => Value::Null,
        };
        c.insert("items".to_owned(), Value::List(items));
        c.insert("conf".to_owned(), conf);
        out.insert(url, Value::Dict(c));
    }
    out
}

/// A saved entry with each part the lists use of its type: words for sub and tag, an id part "h" in words (else made
/// again), the ref's file, files and url as words, samples a whole number. (A "h" of a list made the ids fail, a
/// ref's file of a list broke the links, a missing sub broke Find…'s rows.)
fn good_item(mut it: Dict) -> Value {
    for key in ["sub", "tag"] {
        let words = match it.get_mut(key).map(std::mem::take) {
            Some(Value::Str(s)) => s,
            _ => String::new(),
        };
        it.insert(key.to_owned(), Value::Str(words));
    }
    if !matches!(it.get("h"), Some(Value::Str(_))) {
        it.shift_remove("h");
    }
    if let Some(Value::Dict(r)) = it.get_mut("ref") {
        r.retain(|k, v| match (k.as_str(), &*v) {
            ("file" | "url", Value::Str(_)) => true,
            ("files", Value::List(l)) => l.iter().all(|x| matches!(x, Value::Str(_))),
            ("samples", Value::Int(_) | Value::BigInt(_)) => true,
            _ => false,
        });
    }
    Value::Dict(it)
}

/// The lists file written in one step, the same text as json.dumps (1.7.17 wrote it a site at a time).
pub fn save_cache(path: &Path, cache: &Dict) -> io::Result<()> {
    files::write_json(path, &Value::Dict(cache.clone()), None)
}
