//! Which database each of your files came from (rigs.py's sources(), record_source and forget_source), so its rig is
//! known later: data\eq\sources.json, {file name in the app: {site_url, site, sub, name, rig, of}} with only the parts
//! a source has, written as 1.7.17 wrote it (an indent of 1, \u escapes, CRLF). It is a cache of a kind: a file that
//! can't be read counts as no records and is written again at the next record, with no error (BE-SAFE-02), and a
//! record that couldn't be saved is simply not kept.

use std::path::{Path, PathBuf};

use base::files;
use base::places::Places;
use base::pyjson::{Dict, Value};

use crate::locks;

/// The parts of a source that are kept, in this order.
pub const RECORDED: [&str; 6] = ["site_url", "site", "sub", "name", "rig", "of"];

pub struct Sources {
    path: PathBuf,
}

impl Sources {
    pub fn new(path: impl Into<PathBuf>) -> Sources {
        Sources { path: path.into() }
    }

    pub fn of(places: &Places) -> Sources {
        Sources::new(&places.sources)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// {file name: where it came from}; none when the file is missing, can't be read or holds no object.
    pub fn read(&self) -> Dict {
        match files::read_json(&self.path) {
            Some(Value::Dict(d)) => d,
            _ => Dict::new(),
        }
    }

    fn save(&self, d: Dict) {
        // (quiet: a record that couldn't be saved is not kept, and the add it belongs to goes on)
        let _ = files::write_json(&self.path, &Value::Dict(d), Some(1));
    }

    /// These files came from this database entry (or average, or adjusted target): its parts that aren't null.
    pub fn record(&self, names: &[String], it: &Dict) {
        let lock = locks::of(&self.path);
        let _one = locks::hold(&lock);
        let mut d = self.read();
        for n in names {
            let rec: Dict = RECORDED
                .iter()
                .filter_map(|&k| it.get(k).filter(|v| !v.is_null()).map(|v| (k.to_owned(), v.clone())))
                .collect();
            d.insert(n.clone(), Value::Dict(rec));
        }
        self.save(d);
    }

    /// These files came from no database (dropped, from this PC) or are gone: an old record under their names would
    /// give them that database's rig. The file is written only when one of them had a record.
    pub fn forget(&self, names: &[String]) {
        let lock = locks::of(&self.path);
        let _one = locks::hold(&lock);
        let mut d = self.read();
        if names.iter().any(|n| d.contains_key(n)) {
            for n in names {
                d.shift_remove(n);
            }
            self.save(d);
        }
    }
}
