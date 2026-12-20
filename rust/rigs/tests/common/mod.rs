//! What the rigs test files share: the recorded fixture, a stand-in for the online databases made of the databases
//! and entries the Python app had when it was recorded (its table of databases, the tests' small lists and a few
//! made-up entries), records given as they are, and the shipped rigdata.json as a value to make test data from.
// (each test file uses its own part of these)
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use base::pyjson::{self, Dict, Value};
use rigs::{Databases, EntryRef, Records, Rig, RigData, RigMap, Rigs, Site, norm_url};

pub fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("rigs.json"))
}

pub fn part(path: &[&str]) -> &'static Value {
    path.iter().fold(fx(), |v, k| v.get(k).unwrap_or_else(|| panic!("the fixture has no {}", path.join("."))))
}

pub fn list(v: &Value) -> &[Value] {
    v.as_list().expect("a list in the fixture")
}

pub fn text(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

/// A part of a recorded object (null when it has none, as Python's dict.get).
pub trait At {
    fn at(&self, key: &str) -> &Value;
}

static NULL: Value = Value::Null;

impl At for Value {
    fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&NULL)
    }
}

impl At for Dict {
    fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&NULL)
    }
}

/// A recorded text or null.
pub fn opt_text(v: &Value) -> Option<&str> {
    if v.is_null() { None } else { Some(text(v)) }
}

/// A recorded number (NaN and the infinities recorded as their words).
pub fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("NaN") => f64::NAN,
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => v.as_f64().expect("a number in the fixture"),
    }
}

pub fn numbers(v: &Value) -> Vec<f64> {
    list(v).iter().map(number).collect()
}

/// Whether a number is the recorded one within 1e-6 (the recorder keeps 7 places; NaN as NaN).
pub fn close(got: f64, want: f64) -> bool {
    (got.is_nan() && want.is_nan()) || got == want || (got - want).abs() <= 1e-6
}

pub fn all_close(got: &[f64], want: &[f64]) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(a, b)| close(*a, *b))
}

/// Whether an array is the recorded fingerprint: its length and its first, middle and last values.
pub fn fingerprint_is(got: &[f64], want: &Value) -> bool {
    let want = numbers(want);
    let n = got.len();
    if n == 0 {
        return want == [0.0];
    }
    want.len() == 4 && want[0] == n as f64 && all_close(&[got[0], got[n / 2], got[n - 1]], &want[1..])
}

/// A recorded rig: [key or null, sure].
pub fn rig_is(got: &Rig, want: &Value) -> bool {
    let w = list(want);
    got.key.as_deref() == opt_text(&w[0]) && w[1].as_bool() == Some(got.sure)
}

fn site_of(v: &Value) -> Site {
    Site {
        name: text(v.get("name").expect("name")).to_owned(),
        short: text(v.get("short").expect("short")).to_owned(),
        url: text(v.get("url").expect("url")).to_owned(),
        rig: v.get("rig").filter(|r| !r.is_null()).map(|r| {
            let r = list(r);
            Rig { key: opt_text(&r[0]).map(str::to_owned), sure: r[1].as_bool().expect("sure") }
        }),
    }
}

/// An entry the stand-in holds.
#[derive(Clone, Debug)]
pub struct OwnedEntry {
    pub kind: String,
    pub name: String,
    pub sub: String,
    pub site: String,
    pub site_url: String,
}

/// The online databases as the Python app had them when the fixture was recorded.
pub struct StandIn {
    sites: Arc<[Site]>,
    by_url: HashMap<String, Site>,
    added: HashMap<String, Site>,
    entries: Mutex<Vec<OwnedEntry>>,
    version: AtomicU64,
    downloads: PathBuf,
    /// How many times the entries were gone through (rigs' indexes are made once per list).
    pub scans: AtomicUsize,
    /// A fault in find_site, for the check that a fault never stops the curves loading.
    pub faulty: bool,
}

impl StandIn {
    pub fn new(downloads: &Path) -> StandIn {
        let env = part(&["env"]);
        let sites: Vec<Site> = list(env.get("sites").expect("sites")).iter().map(site_of).collect();
        let added: Vec<Site> = list(env.get("added").expect("added")).iter().map(site_of).collect();
        let entries = list(env.get("entries").expect("entries"))
            .iter()
            .map(|e| {
                let t = |k: &str| text(e.get(k).expect("an entry's part")).to_owned();
                OwnedEntry { kind: t("kind"), name: t("name"), sub: t("sub"), site: t("site"), site_url: t("site_url") }
            })
            .collect();
        // (databases.find_site: a later database of an address in its table wins, then the ones you added)
        let by_url = sites.iter().map(|s| (norm_url(&s.url), s.clone())).collect();
        let added_by_url = added.iter().map(|s| (norm_url(&s.url), s.clone())).collect();
        let all: Vec<Site> = sites.into_iter().chain(added).collect();
        StandIn {
            sites: Arc::from(all),
            by_url,
            added: added_by_url,
            entries: Mutex::new(entries),
            version: AtomicU64::new(0),
            downloads: downloads.to_path_buf(),
            scans: AtomicUsize::new(0),
            faulty: false,
        }
    }

    /// The lists changed: these entries in place of the old ones.
    pub fn set_entries(&self, entries: Vec<OwnedEntry>) {
        *self.entries.lock().unwrap() = entries;
        self.version.fetch_add(1, Ordering::SeqCst);
    }

    pub fn entries(&self) -> Vec<OwnedEntry> {
        self.entries.lock().unwrap().clone()
    }
}

impl Databases for StandIn {
    fn find_site(&self, url: &str) -> Option<Site> {
        if self.faulty {
            panic!("a made-up fault of the databases");
        }
        let key = norm_url(url);
        self.by_url.get(&key).or_else(|| self.added.get(&key)).cloned()
    }

    fn sites(&self) -> Arc<[Site]> {
        self.sites.clone()
    }

    fn version(&self) -> u64 {
        self.version.load(Ordering::SeqCst)
    }

    fn each_entry(&self, f: &mut dyn FnMut(&EntryRef<'_>)) {
        self.scans.fetch_add(1, Ordering::SeqCst);
        for e in self.entries.lock().unwrap().iter() {
            f(&EntryRef { kind: &e.kind, name: &e.name, sub: &e.sub, site: &e.site, site_url: &e.site_url });
        }
    }

    fn download_dir(&self) -> PathBuf {
        self.downloads.clone()
    }
}

/// Records given as they are (no file), counting how often they are read.
pub struct Given {
    records: Dict,
    pub reads: AtomicUsize,
}

impl Given {
    pub fn new(records: Dict) -> Given {
        Given { records, reads: AtomicUsize::new(0) }
    }
}

impl Records for Given {
    fn read(&self) -> Dict {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.records.clone()
    }
}

/// The recorded set of records (the samples' sources.json and records of every kind).
pub fn recorded() -> Dict {
    part(&["env", "records"]).as_dict().expect("the records").clone()
}

/// A folder for the stand-in's downloads, inside this test's session.
pub fn downloads(name: &str) -> PathBuf {
    testkit::session().folder(name).join("downloads")
}

/// Rigs with the shipped data, these records and the stand-in databases.
pub fn rigs_with(records: Dict, downloads: &Path) -> (Rigs, Arc<StandIn>, Arc<Given>) {
    let dbs = Arc::new(StandIn::new(downloads));
    let given = Arc::new(Given::new(records));
    (Rigs::new(given.clone(), dbs.clone()), dbs, given)
}

/// Rigs with made-up data.
pub fn rigs_with_data(records: Arc<dyn Records>, dbs: Arc<StandIn>, map: RigMap, data: RigData) -> Rigs {
    Rigs::with_data(records, dbs, Arc::new(map), Arc::new(data))
}

/// The shipped rigdata.json as a value (read once per test binary), to make test data from.
pub fn shipped_value() -> &'static Value {
    static V: OnceLock<Value> = OnceLock::new();
    V.get_or_init(|| pyjson::loads(rigs::rigconv::SHIPPED).expect("rigdata.json"))
}

/// A JSON value from its text.
pub fn json(t: &str) -> Value {
    pyjson::loads(t).expect("JSON")
}

pub fn dict(v: Value) -> Dict {
    match v {
        Value::Dict(d) => d,
        _ => panic!("an object"),
    }
}
