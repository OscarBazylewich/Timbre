//! What the lists' tests share: lists of their own (a folder of the test's, a stand-in for the internet, a clock the
//! test sets), the wait for a refresh's end, settings with only added databases, graph sites the stand-in serves,
//! databases and entries made from the fixture's forms, and the lists' answers in the fixture's forms.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use base::clock::{Clock, Moment};
use base::pyjson::{Dict, Value};
use databases::{Entry, ListFiles, Lists, ListsStatus, Ref, Site};
use net::{Kind, Net, StandIn};

/// The fixed clock's time of the recordings (fixtures_common.py's FIXED_TIME: 2026-12-19 12:00:00 UTC).
pub const FIXED_TIME: f64 = 1_797_681_600.0;

/// A clock the test sets.
pub struct TestClock(pub Mutex<f64>);

impl TestClock {
    pub fn at(unix: f64) -> Arc<TestClock> {
        Arc::new(TestClock(Mutex::new(unix)))
    }

    pub fn set(&self, unix: f64) {
        *self.0.lock().unwrap() = unix;
    }
}

impl Clock for TestClock {
    fn now(&self) -> Moment {
        Moment { unix: *self.0.lock().unwrap(), year: 2026, month: 12, day: 19, hour: 12, minute: 0, second: 0 }
    }
}

/// A test's lists: in `folder`, online, fetching through `stand_in`, at the clock's time.
pub struct TestLists {
    pub lists: Arc<Lists>,
    pub stand_in: Arc<StandIn>,
    pub clock: Arc<TestClock>,
    pub folder: PathBuf,
}

impl TestLists {
    pub fn new(folder: &Path) -> TestLists {
        let stand_in = Arc::new(StandIn::new());
        let net = Net::with_fetcher("2.0.0", stand_in.clone());
        net.set_offline(false);
        let clock = TestClock::at(FIXED_TIME);
        let lists = Lists::new(ListFiles::in_folder(folder), net, clock.clone());
        TestLists { lists, stand_in, clock, folder: folder.to_path_buf() }
    }

    /// The stand-in serves the fixture's saved answers ({address: {"text", "url"} or {"status"|"offline", "words"}}).
    pub fn serve(&self, saved: &Value) {
        for (url, a) in saved.as_dict().into_iter().flatten() {
            serve_one(&self.stand_in, url, a);
        }
    }

    pub fn write(&self, name: &str, text: &str) {
        base::files::write_atomic(&self.folder.join(name), text.as_bytes()).unwrap();
    }

    pub fn read(&self, name: &str) -> Option<String> {
        std::fs::read(self.folder.join(name)).ok().map(|b| String::from_utf8(b).unwrap())
    }
}

/// A message at each change the lists tell (loading starts or ends, the entries change), to wait on.
pub fn listen(t: &TestLists) -> mpsc::Receiver<()> {
    listen_to(&t.lists)
}

/// `listen` for lists a test made itself.
pub fn listen_to(lists: &Lists) -> mpsc::Receiver<()> {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    lists.on_change(move |_| {
        let _ = tx.lock().unwrap().send(());
    });
    rx
}

/// Waits until the lists aren't loading and `done` says so, woken by each change the lists tell (false after
/// `limit`).
pub fn wait_for(t: &TestLists, news: &mpsc::Receiver<()>, limit: Duration, done: impl Fn() -> bool) -> bool {
    wait_on(&t.lists, news, limit, done)
}

/// `wait_for` for lists a test made itself.
pub fn wait_on(lists: &Lists, news: &mpsc::Receiver<()>, limit: Duration, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + limit;
    while lists.status().loading || !done() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        let _ = news.recv_timeout(left);
    }
    true
}

/// Make an EQ's settings with every database of the app's switched off and these databases added.
pub fn only_added(urls: &[&str]) -> Value {
    let quoted = |names: Vec<String>| names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
    let known = quoted(databases::known_sites().into_iter().map(|s| s.name).collect());
    let added = quoted(urls.iter().map(|u| (*u).to_owned()).collect());
    base::pyjson::loads(&format!(r#"{{"databases": {{"disabled": [{known}], "extra": [{added}]}}}}"#)).unwrap()
}

/// A graph site at `url` that the stand-in serves: its page, a config with its data folder, and this phone book.
pub fn graph_site(stand_in: &StandIn, url: &str, book: &str) {
    stand_in.page(url, r#"<script src="config.js"></script>"#);
    stand_in.page(&format!("{url}config.js"), r#"DIR = "data/";"#);
    stand_in.page(&format!("{url}data/phone_book.json"), book);
}

pub fn serve_one(stand_in: &StandIn, url: &str, a: &Value) {
    let words = a.get("words").and_then(Value::as_str).unwrap_or("");
    if let Some(text) = a.get("text").and_then(Value::as_str) {
        stand_in.moved(url, text, a.get("url").and_then(Value::as_str).unwrap_or(url));
    } else if let Some(code) = a.get("status").and_then(Value::as_i64) {
        stand_in.fails(url, Kind::Status(code as u16), words);
    } else if a.get("offline").is_some() {
        stand_in.fails(url, Kind::Offline, words);
    } else {
        stand_in.fails(url, Kind::Failed, words);
    }
}

/// A database from the fixture's form (databases.py's site dict: its rig as a list).
pub fn site_of(v: &Value) -> Site {
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    Site {
        name: text("name"),
        short: text("short"),
        url: text("url"),
        group: v.get("group").and_then(Value::as_str).unwrap_or("added").to_owned(),
        autoeq: v.get("type").and_then(Value::as_str) == Some("autoeq"),
        rig: v
            .get("rig")
            .and_then(Value::as_list)
            .map(|r| (r[0].as_str().map(str::to_owned), r[1].as_bool().unwrap_or(false))),
        browse: flag("browse"),
        dir: flag("dir"),
        extra: flag("extra"),
        on: v.get("on").and_then(Value::as_bool).unwrap_or(true),
    }
}

fn dict(pairs: Vec<(&str, Value)>) -> Value {
    Value::Dict(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Dict>())
}

/// A database in one form for comparing (the parts Rust's Site has).
pub fn site_value(s: &Site) -> Value {
    dict(vec![
        ("name", Value::from(s.name.as_str())),
        ("short", Value::from(s.short.as_str())),
        ("url", Value::from(s.url.as_str())),
        ("group", Value::from(s.group.as_str())),
        ("autoeq", Value::Bool(s.autoeq)),
        (
            "rig",
            s.rig.as_ref().map_or(Value::Null, |(r, sure)| {
                Value::List(vec![r.as_deref().map_or(Value::Null, Value::from), Value::Bool(*sure)])
            }),
        ),
        ("browse", Value::Bool(s.browse)),
        ("dir", Value::Bool(s.dir)),
        ("extra", Value::Bool(s.extra)),
        ("on", Value::Bool(s.on)),
    ])
}

/// The fixture's site dict in the same form.
pub fn site_dict_value(v: &Value) -> Value {
    site_value(&site_of(v))
}

/// An entry from the fixture's dict (its parts as the lists keep them).
pub fn entry_of(v: &Value) -> Entry {
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    Entry {
        id: text("id"),
        h: text("h"),
        kind: text("kind"),
        name: text("name"),
        sub: text("sub"),
        tag: text("tag"),
        reference: v.get("ref").and_then(Value::as_dict).map(|r| Ref {
            file: r.get("file").and_then(Value::as_str).map(str::to_owned),
            url: r.get("url").and_then(Value::as_str).map(str::to_owned),
            files: r
                .get("files")
                .and_then(Value::as_list)
                .map(|l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect()),
            samples: r.get("samples").and_then(Value::as_i64),
        }),
        link: v.get("link").and_then(Value::as_str).map(str::to_owned),
        site: text("site"),
        site_url: text("site_url"),
        dup: v.get("dup").and_then(Value::as_bool).unwrap_or(false),
        form: v.get("form").and_then(Value::as_str).map(str::to_owned),
    }
}

/// An entry in the fixture's form (recorder's entry_out).
pub fn entry_value(e: &Entry) -> Value {
    let opt = |s: &Option<String>| s.as_deref().map_or(Value::Null, Value::from);
    dict(vec![
        ("id", Value::from(e.id.as_str())),
        ("h", Value::from(e.h.as_str())),
        ("kind", Value::from(e.kind.as_str())),
        ("name", Value::from(e.name.as_str())),
        ("sub", Value::from(e.sub.as_str())),
        ("tag", Value::from(e.tag.as_str())),
        ("ref", e.reference.as_ref().map_or(Value::Null, |_| e.ref_value())),
        ("link", opt(&e.link)),
        ("site", Value::from(e.site.as_str())),
        ("site_url", Value::from(e.site_url.as_str())),
        ("dup", Value::Bool(e.dup)),
        ("form", opt(&e.form)),
    ])
}

/// The lists' status in the form databases.status() gave it.
pub fn status_value(st: &ListsStatus) -> Value {
    let sites = st
        .sites
        .iter()
        .map(|s| {
            dict(vec![
                ("name", Value::from(s.name.as_str())),
                ("url", Value::from(s.url.as_str())),
                ("count", Value::Int(s.count as i64)),
                ("error", s.error.as_deref().map_or(Value::Null, Value::from)),
                ("group", Value::from(s.group.as_str())),
                ("extra", Value::Bool(s.extra)),
                ("updated", s.updated.map_or(Value::Null, Value::Float)),
                ("list_only", Value::Bool(s.list_only)),
            ])
        })
        .collect();
    dict(vec![
        ("loading", Value::Bool(st.loading)),
        ("sites", Value::List(sites)),
        ("count", Value::Int(st.count as i64)),
        ("updated", st.updated.map_or(Value::Null, Value::Float)),
        ("changes", Value::Int(st.changes as i64)),
    ])
}

/// Whether two values are the same, numbers by their value (1 and 1.0 alike), objects' keys in any order.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(_) | Value::Float(_) | Value::BigInt(_), Value::Int(_) | Value::Float(_) | Value::BigInt(_)) => {
            a.as_f64() == b.as_f64()
        }
        (Value::List(x), Value::List(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Dict(x), Value::Dict(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// What the app showed for a recorded error ({"raises", "words"}): the words alone for an error with words of its
/// own (Python's OSError and ValueError families), the type's name before them for a fault of the code.
pub fn shown(v: &Value) -> Option<String> {
    let kind = v.get("raises")?.as_str()?;
    let words = v.get("words").and_then(Value::as_str).unwrap_or("");
    let code =
        matches!(kind, "TypeError" | "KeyError" | "AttributeError" | "IndexError" | "RecursionError" | "InvalidURL");
    Some(if code {
        if words.is_empty() { kind.to_owned() } else { format!("{kind}: {words}") }
    } else {
        words.to_owned()
    })
}

/// A test's lists with the session's small lists in their folder (the tests' databases.json, stamped now, and
/// squigsites.json), as the Python tests' session had them in data\eq\cache.
pub fn studio_lists(name: &str) -> TestLists {
    let studio = testkit::session().studio().to_path_buf();
    let cache = studio.join("data").join("eq").join("cache");
    let t = TestLists::new(&testkit::session().folder(name));
    for file in ["databases.json", "squigsites.json"] {
        base::files::copy_atomic(&cache.join(file), &t.folder.join(file), base::files::RETRIES).unwrap();
    }
    t.clock.set(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64());
    t
}
