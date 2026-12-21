//! What the downloads' tests share: lists and downloads of their own (a folder of the test's, the downloads folder in
//! it, a stand-in internet that answers by address, a clock the test sets), the lists loaded from a list made here (as
//! test_list_only.py's fixture made them), the made database of the Python tests, and the files under a folder.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use base::pyjson::{self, Dict, Value};
use databases::{Downloads, Entry, LIST_VERSION, ListFiles, Lists, Site};
use net::{Fetch, Kind, Limits, Net, NetError, Page};

use crate::lists_kit::{FIXED_TIME, TestClock};

/// The made database's address (test_list_only.py's URL).
pub const URL: &str = "https://fake.squig.link/";

pub fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

/// The value with `key` set (an object).
pub fn with(value: &Value, key: &str, part: Value) -> Value {
    let mut d = value.as_dict().cloned().unwrap_or_default();
    d.insert(key.to_owned(), part);
    Value::Dict(d)
}

/// The made database: "Fake site", a 711 database.
pub fn site() -> Site {
    Site { group: "iem".to_owned(), ..Site::new("Fake site", "Fake", URL) }
}

/// The made database's graph tool's settings: its data folder, no numbered samples, channels L and R, two targets.
pub fn conf() -> Value {
    v(r#"{"base": "https://fake.squig.link/data/", "phone_book": "https://fake.squig.link/data/phone_book.json",
          "samples": 0, "channels": ["L", "R"],
          "targets": [{"type": "Reference", "files": ["Harman IE 2019", "IEF Neutral 2023"]}]}"#)
}

/// The made database's measurements: Truthear Gate (file "Gate") and Moondrop Aria (2023) (file "Aria 2023").
pub fn meas() -> Vec<Value> {
    vec![
        v(
            r#"{"kind": "measurement", "name": "Truthear Gate", "sub": "Truthear", "tag": "Fake", "ref": {"file": "Gate"}}"#,
        ),
        v(r#"{"kind": "measurement", "name": "Moondrop Aria (2023)", "sub": "Moondrop", "tag": "Fake",
              "ref": {"file": "Aria 2023"}}"#),
    ]
}

/// The made database's target in its list: Harman IE 2019.
pub fn target() -> Value {
    v(r#"{"kind": "target", "name": "Harman IE 2019", "sub": "Reference", "tag": "Fake",
          "ref": {"file": "Harman IE 2019 Target"}}"#)
}

/// A whole curve of 80 points, "<Hz>\t<dB>" lines (test_list_only.py's CURVE).
pub fn curve() -> String {
    (0..80).map(|i| format!("{:.2}\t{}\n", 20.0 * 1.1f64.powi(i), 80 + i % 5)).collect()
}

/// What the stand-in internet answers for an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// This text.
    Text(String),
    /// The server's answer with this HTTP status instead of the file.
    Status(u16),
    /// A failure with no status (the connection, a time-out), with these words.
    Fails(String),
}

#[derive(Default)]
struct Gate {
    held: bool,
    waiting: usize,
}

/// A test's internet: its answers by address; then, for every other address, the next answer of a queue, else one
/// answer for all; every address asked, in order; and a hold: while held, every fetch waits until let go.
pub struct Web {
    answers: Mutex<HashMap<String, Reply>>,
    queue: Mutex<VecDeque<Reply>>,
    otherwise: Mutex<Reply>,
    asked: Mutex<Vec<String>>,
    gate: Mutex<Gate>,
    moved: Condvar,
}

impl Web {
    pub fn new(otherwise: Reply) -> Web {
        Web {
            answers: Mutex::new(HashMap::new()),
            queue: Mutex::new(VecDeque::new()),
            otherwise: Mutex::new(otherwise),
            asked: Mutex::new(Vec::new()),
            gate: Mutex::new(Gate::default()),
            moved: Condvar::new(),
        }
    }

    /// The address answers so from now on.
    pub fn answer(&self, url: &str, reply: Reply) {
        self.answers.lock().unwrap().insert(url.to_owned(), reply);
    }

    /// These answers by address, in place of those given before.
    pub fn set_answers(&self, answers: HashMap<String, Reply>) {
        *self.answers.lock().unwrap() = answers;
    }

    /// Every address without an answer of its own answers so from now on.
    pub fn otherwise(&self, reply: Reply) {
        *self.otherwise.lock().unwrap() = reply;
    }

    /// The next fetches of addresses without an answer of their own take these answers in turn.
    pub fn queue(&self, replies: Vec<Reply>) {
        *self.queue.lock().unwrap() = replies.into();
    }

    /// Every address asked for so far, in order.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    /// The addresses asked for so far, sorted, forgotten for the next count.
    pub fn take_asked(&self) -> Vec<String> {
        let mut asked = std::mem::take(&mut *self.asked.lock().unwrap());
        asked.sort();
        asked
    }

    /// Every fetch from now on waits until `release`.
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
        self.asked.lock().unwrap().push(url.to_owned());
        let mut gate = self.gate.lock().unwrap();
        if gate.held {
            gate.waiting += 1;
            self.moved.notify_all();
            gate = self.moved.wait_while(gate, |g| g.held).unwrap();
            gate.waiting -= 1;
        }
        drop(gate);
        let own = self.answers.lock().unwrap().get(url).cloned();
        let reply = own
            .or_else(|| self.queue.lock().unwrap().pop_front())
            .unwrap_or_else(|| self.otherwise.lock().unwrap().clone());
        match reply {
            Reply::Text(text) => Ok(Page { text, url: url.to_owned() }),
            Reply::Status(code) => {
                Err(NetError::new(Kind::Status(code), format!("HTTP Error {code}: made in the test")))
            }
            Reply::Fails(words) => Err(NetError::new(Kind::Failed, words)),
        }
    }
}

/// A test's lists and downloads: the lists' files in `folder`, online through `web` (a whole curve for every address
/// at first), at the clock's time (fixtures_common.py's FIXED_TIME at first).
pub struct TestDownloads {
    pub lists: Arc<Lists>,
    pub downloads: Downloads,
    pub web: Arc<Web>,
    pub clock: Arc<TestClock>,
    pub folder: PathBuf,
}

impl TestDownloads {
    /// In a new folder of the test's, the downloads folder in it ("downloads").
    pub fn new(name: &str) -> TestDownloads {
        let folder = testkit::session().folder(name);
        let downloads = folder.join("downloads");
        TestDownloads::at(folder, downloads)
    }

    /// In a new folder of the test's, with a downloads folder whose path is exactly `len` characters long (the names
    /// are cut to the room it leaves), or None when the test's folder is that long already.
    pub fn with_downloads_folder(name: &str, len: usize) -> Option<TestDownloads> {
        let folder = testkit::session().folder(name);
        let used = folder.to_string_lossy().chars().count() + 1;
        if len <= used {
            return None;
        }
        let downloads = folder.join("d".repeat(len - used));
        Some(TestDownloads::at(folder, downloads))
    }

    /// In `folder`, downloading into `downloads`.
    pub fn at(folder: PathBuf, downloads: PathBuf) -> TestDownloads {
        let web = Arc::new(Web::new(Reply::Text(curve())));
        let net = Net::with_fetcher("2.0.0", web.clone());
        net.set_offline(false);
        let clock = TestClock::at(FIXED_TIME);
        let lists = Lists::new(ListFiles::in_folder(&folder), net, clock.clone());
        let downloads = Downloads::new(lists.clone(), downloads);
        TestDownloads { lists, downloads, web, clock, folder }
    }

    /// Seconds since 1970 by the test's clock.
    pub fn now(&self) -> f64 {
        *self.clock.0.lock().unwrap()
    }

    /// The lists of these databases (test_list_only.py's lists fixture): with `force`, each one's list made now into
    /// the lists file (these entries, else meas() and target(); these settings, else conf()), then a refresh reads the
    /// file; without, the file as it is. The entries of these databases.
    pub fn load(
        &self,
        sites: &[&Site],
        items: Option<&[Value]>,
        conf_given: Option<&Value>,
        force: bool,
    ) -> Vec<Entry> {
        if force {
            let path = self.lists.files().lists.clone();
            let mut cache = match base::files::read_json(&path) {
                Some(Value::Dict(d)) => d,
                _ => Dict::new(),
            };
            for s in sites {
                let list = items.map_or_else(
                    || {
                        let mut all = meas();
                        all.push(target());
                        all
                    },
                    <[Value]>::to_vec,
                );
                let mut record = Dict::new();
                record.insert("time".to_owned(), Value::Float(self.now()));
                record.insert("items".to_owned(), Value::List(list));
                record.insert("conf".to_owned(), conf_given.cloned().unwrap_or_else(conf));
                record.insert("v".to_owned(), Value::Int(LIST_VERSION));
                cache.insert(s.url.clone(), Value::Dict(record));
            }
            base::files::write_json(&path, &Value::Dict(cache), None).unwrap();
        }
        let owned: Vec<Site> = sites.iter().map(|s| (*s).clone()).collect();
        self.lists.refresh_now(&owned, false);
        self.of(sites)
    }

    /// The entries of these databases in the lists in use.
    pub fn of(&self, sites: &[&Site]) -> Vec<Entry> {
        self.lists.items().iter().filter(|e| sites.iter().any(|s| s.url == e.site_url)).cloned().collect()
    }

    /// The marks file written with these marks ({address: time}).
    pub fn write_marks(&self, marks: &[(&str, f64)]) {
        let sites: Dict = marks.iter().map(|(u, t)| ((*u).to_owned(), Value::Float(*t))).collect();
        let mut top = Dict::new();
        top.insert("sites".to_owned(), Value::Dict(sites));
        base::files::write_json(&self.lists.files().marks, &Value::Dict(top), None).unwrap();
    }

    /// The database's line in the lists' status.
    pub fn line(&self, url: &str) -> Option<databases::SiteStatus> {
        self.lists.status().sites.into_iter().find(|s| s.url == url)
    }
}

/// Entries by (kind, name).
pub fn by_name(entries: &[Entry]) -> HashMap<(String, String), Entry> {
    entries.iter().map(|e| ((e.kind.clone(), e.name.clone()), e.clone())).collect()
}

/// The entry of this name.
pub fn named<'a>(entries: &'a [Entry], name: &str) -> &'a Entry {
    entries.iter().find(|e| e.name == name).unwrap_or_else(|| panic!("no entry {name}"))
}

/// The files under `top` with their bytes, and its folders, by their paths in it ("<folder>\<file>").
pub fn tree(top: &Path) -> (BTreeMap<String, Vec<u8>>, Vec<String>) {
    let mut files = BTreeMap::new();
    let mut folders = Vec::new();
    let mut todo = vec![top.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let rel = path.strip_prefix(top).unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(rel);
                todo.push(path);
            } else {
                files.insert(rel, std::fs::read(&path).unwrap());
            }
        }
    }
    folders.sort();
    (files, folders)
}

/// A path's place in `top` ("<folder>\<file>").
pub fn rel(path: &Path, top: &Path) -> String {
    path.strip_prefix(top).map_or_else(|_| path.to_string_lossy().into_owned(), |p| p.to_string_lossy().into_owned())
}
