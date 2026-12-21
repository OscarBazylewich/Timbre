//! What compare's test files share: a world of the test's own (the online lists in a folder of the test's, loaded
//! from the test session's small lists or a made database's; their downloads through a stand-in internet that answers
//! by address; This PC's rows as given; the rigs over those lists and a record file of the test's), the recorded
//! fixture, and a measurement's made-up facts.

// (each test file uses its own part of these)
#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

use base::files;
use base::pyjson::{self, Dict, Value};
use compare::World;
use databases::{Downloads, LIST_VERSION, ListFiles, Lists};
use library::Group;
use net::{Fetch, Kind, Limits, Net, NetError, Page};
use rigs::{Databases, EntryRef, Rig, Rigs};
use store::sources::Sources;

/// The sample target (5128, from its name) and the HMS one.
pub const SAMPLE_TARGET: &str = testkit::SAMPLE_TARGET;
pub const HMS_TARGET: &str = "HMS II.3 AutoEq in-ear (AutoEq).csv";

pub fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("compare.json"))
}

pub fn part(key: &str) -> &'static Value {
    fx().get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))
}

pub fn list(v: &Value) -> &[Value] {
    v.as_list().map(Vec::as_slice).unwrap_or_else(|| panic!("a list in the fixture, not {v:?}"))
}

pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("a text in the fixture, not {v:?}"))
}

pub fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

/// What the stand-in internet answers for an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Text(String),
    /// The server's answer with this HTTP status instead of the file.
    Status(u16),
}

#[derive(Default)]
struct Gate {
    held: bool,
    waiting: usize,
}

/// A test's internet: its answers by address, one answer for every other address, every address asked in order,
/// and a hold: while held, every fetch waits until let go.
pub struct Web {
    answers: Mutex<HashMap<String, Reply>>,
    otherwise: Mutex<Reply>,
    asked: Mutex<VecDeque<String>>,
    gate: Mutex<Gate>,
    moved: Condvar,
}

impl Web {
    pub fn new(otherwise: Reply) -> Web {
        Web {
            answers: Mutex::new(HashMap::new()),
            otherwise: Mutex::new(otherwise),
            asked: Mutex::new(VecDeque::new()),
            gate: Mutex::new(Gate::default()),
            moved: Condvar::new(),
        }
    }

    pub fn answer(&self, url: &str, reply: Reply) {
        self.answers.lock().unwrap().insert(url.to_owned(), reply);
    }

    pub fn otherwise(&self, reply: Reply) {
        *self.otherwise.lock().unwrap() = reply;
    }

    /// Every address asked so far, in order.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().iter().cloned().collect()
    }

    pub fn hold(&self) {
        self.gate.lock().unwrap().held = true;
    }

    pub fn release(&self) {
        self.gate.lock().unwrap().held = false;
        self.moved.notify_all();
    }

    /// Waits until `n` fetches wait at the hold (Err after `limit`, with how many did).
    pub fn wait_for_waiting(&self, n: usize, limit: Duration) -> Result<(), usize> {
        let gate = self.gate.lock().unwrap();
        let (gate, _) = self.moved.wait_timeout_while(gate, limit, |g| g.waiting < n).unwrap();
        if gate.waiting >= n { Ok(()) } else { Err(gate.waiting) }
    }
}

impl Fetch for Web {
    fn get(&self, url: &str, _limits: &Limits, _user_agent: &str) -> Result<Page, NetError> {
        self.asked.lock().unwrap().push_back(url.to_owned());
        let mut gate = self.gate.lock().unwrap();
        if gate.held {
            gate.waiting += 1;
            self.moved.notify_all();
            gate = self.moved.wait_while(gate, |g| g.held).unwrap();
            gate.waiting -= 1;
        }
        drop(gate);
        let reply =
            self.answers.lock().unwrap().get(url).cloned().unwrap_or_else(|| self.otherwise.lock().unwrap().clone());
        match reply {
            Reply::Text(text) => Ok(Page { text, url: url.to_owned() }),
            Reply::Status(code) => {
                Err(NetError::new(Kind::Status(code), format!("HTTP Error {code}: made in the test")))
            }
        }
    }
}

/// The online lists as rigs asks for them (what R25 builds in studio): a database by its address, every database,
/// the entries, the downloads folder.
pub struct Dbs {
    pub lists: Arc<Lists>,
    pub downloads: PathBuf,
}

fn rig_site(s: databases::Site) -> rigs::Site {
    rigs::Site { name: s.name, short: s.short, url: s.url, rig: s.rig.map(|(key, sure)| Rig { key, sure }) }
}

impl Databases for Dbs {
    fn find_site(&self, url: &str) -> Option<rigs::Site> {
        self.lists.find_site(url).map(rig_site)
    }

    fn sites(&self) -> Arc<[rigs::Site]> {
        let mut all = self.lists.all_sites();
        all.extend(self.lists.added_sites());
        all.into_iter().map(rig_site).collect()
    }

    fn version(&self) -> u64 {
        self.lists.status().changes
    }

    fn each_entry(&self, f: &mut dyn FnMut(&EntryRef<'_>)) {
        for e in self.lists.items().iter() {
            f(&EntryRef { kind: &e.kind, name: &e.name, sub: &e.sub, site: &e.site, site_url: &e.site_url });
        }
    }

    fn download_dir(&self) -> PathBuf {
        self.downloads.clone()
    }
}

/// A test's world: its folder, the lists, their downloads into "downloads" there, the stand-in internet (online,
/// HTTP 404 for every address at first), the rigs with the record file "sources.json" there, This PC's rows.
pub struct TestWorld {
    pub folder: PathBuf,
    pub lists: Arc<Lists>,
    pub downloads: Downloads,
    pub web: Arc<Web>,
    pub rigs: Rigs,
    pub pc: Vec<Group>,
}

impl TestWorld {
    /// In `folder`, whose lists files are there already: these databases' lists loaded.
    pub fn at(folder: PathBuf, sites: &[databases::Site]) -> TestWorld {
        let web = Arc::new(Web::new(Reply::Status(404)));
        let net = Net::with_fetcher("2.0.0", web.clone());
        net.set_offline(false);
        let lists = Lists::new(ListFiles::in_folder(&folder), net, testkit::clock_at(2026, 12, 19, 12, 0, 0));
        lists.refresh_now(sites, false);
        let into = folder.join("downloads");
        let downloads = Downloads::new(lists.clone(), into.clone());
        let dbs = Arc::new(Dbs { lists: lists.clone(), downloads: into });
        let rigs = Rigs::new(Arc::new(Sources::new(folder.join("sources.json"))), dbs);
        TestWorld { folder, lists, downloads, web, rigs, pc: Vec::new() }
    }

    pub fn world(&self) -> World<'_> {
        World { downloads: &self.downloads, pc: &self.pc, rigs: &self.rigs }
    }

    /// The case's folder in a path of the fixture ("{case}\…").
    pub fn path(&self, p: &str) -> String {
        p.replace("{case}", &self.folder.to_string_lossy())
    }

    pub fn set_offline(&self, on: bool) {
        self.lists.net().set_offline(on);
    }

    /// The lists loading (a refresh held by the stand-in internet, which `release` lets go).
    pub fn loading(&self) -> mpsc::Receiver<()> {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        self.lists.on_change(move |_| {
            let _ = tx.lock().unwrap().send(());
        });
        self.web.hold();
        assert!(self.lists.start_refresh(&Value::Dict(Dict::new()), true), "a refresh of the lists starts");
        rx
    }

    /// The stand-in let go, and the refresh's end waited for (false when it didn't end within `limit`).
    pub fn release(&self, news: &mpsc::Receiver<()>, limit: Duration) -> bool {
        self.web.release();
        let end = Instant::now() + limit;
        while self.lists.status().loading {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            let _ = news.recv_timeout(left);
        }
        true
    }

    /// The record of where files came from, written.
    pub fn records(&self, records: &Dict) {
        files::write_json(&self.folder.join("sources.json"), &Value::Dict(records.clone()), Some(1)).unwrap();
    }
}

/// The test session's small database lists (tests\fixtures\db, stamped now), copied into a new folder of the test's;
/// with `entries` false only squig.link's list (no database's entries).
fn session_lists(name: &str, entries: bool) -> PathBuf {
    let cache = testkit::session().studio().join("data").join("eq").join("cache");
    let folder = testkit::session().folder(name);
    let names: &[&str] = if entries { &["databases.json", "squigsites.json"] } else { &["squigsites.json"] };
    for file in names {
        files::copy_atomic(&cache.join(file), &folder.join(file), files::RETRIES).unwrap();
    }
    folder
}

/// The databases of a lists file, in its order (the app's own table's, as the recorder loads them).
pub fn sites_of(folder: &Path) -> Vec<databases::Site> {
    let known = databases::known_sites();
    let saved = files::read_json(&folder.join("databases.json")).unwrap_or(Value::Null);
    saved.as_dict().into_iter().flatten().filter_map(|(url, _)| known.iter().find(|s| s.url == *url).cloned()).collect()
}

/// A world with the session's small lists loaded.
pub fn small_lists(name: &str) -> TestWorld {
    let folder = session_lists(name, true);
    let sites = sites_of(&folder);
    TestWorld::at(folder, &sites)
}

/// A world with squig.link's list only: no database's entries.
pub fn no_entries(name: &str) -> TestWorld {
    TestWorld::at(session_lists(name, false), &[])
}

/// A world with one database's list made now: these entries and its graph tool's settings.
pub fn made_lists(name: &str, site: &databases::Site, items: Vec<Value>, conf: Value) -> TestWorld {
    let folder = testkit::session().folder(name);
    let mut record = Dict::new();
    record.insert("time".to_owned(), Value::Float(1_797_681_600.0));
    record.insert("items".to_owned(), Value::List(items));
    record.insert("conf".to_owned(), conf);
    record.insert("v".to_owned(), Value::Int(LIST_VERSION));
    let mut cache = Dict::new();
    cache.insert(site.url.clone(), Value::Dict(record));
    files::write_json(&folder.join("databases.json"), &Value::Dict(cache), None).unwrap();
    TestWorld::at(folder, std::slice::from_ref(site))
}

/// A measurement entry of a made database's list.
pub fn entry(name: &str, tag: &str, file: &str) -> Value {
    let mut d = Dict::new();
    d.insert("kind".to_owned(), Value::from("measurement"));
    d.insert("name".to_owned(), Value::from(name));
    d.insert("sub".to_owned(), Value::from(tag));
    d.insert("tag".to_owned(), Value::from(tag));
    let mut r = Dict::new();
    r.insert("file".to_owned(), Value::from(file));
    d.insert("ref".to_owned(), Value::Dict(r));
    Value::Dict(d)
}

/// A graph tool's settings: its data folder, no numbered samples, these channels.
pub fn conf(url: &str, channels: &[&str]) -> Value {
    let chans: Vec<String> = channels.iter().map(|c| format!("\"{c}\"")).collect();
    v(&format!(
        r#"{{"base": "{url}data/", "phone_book": "{url}data/phone_book.json", "samples": 0, "channels": [{}],
            "targets": []}}"#,
        chans.join(", ")
    ))
}

/// A group of This PC's rows: a measurement of these files.
pub fn group(id: &str, name: &str, folder: &Path, files: &[PathBuf], in_app: bool) -> Group {
    Group {
        id: id.to_owned(),
        name: name.to_owned(),
        folder: folder.to_string_lossy().into_owned(),
        kind: store::Kind::Measurement,
        files: files.iter().map(|f| f.to_string_lossy().into_owned()).collect(),
        points: 0,
        in_app,
    }
}

/// "<Hz>\t<dB>" lines of a whole curve: 80 points from 20 Hz to about 40 kHz, at this level (the Python tests' CURVE).
pub fn curve(level: i32) -> String {
    (0..80).map(|k| format!("{:.2}\t{}\n", 20.0 * 1.1f64.powi(k), level + k % 5)).collect()
}
