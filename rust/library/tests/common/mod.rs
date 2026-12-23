//! What the library's test files share: the recorded fixture, the tests' curve, a studio of a test's own (its
//! places, its This PC with the session's stand-in home, the end of its searches waited for), and a folder link made
//! the way Windows makes one.
// (each test file uses its own part of these)
#![allow(dead_code)]

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use base::clock::SystemClock;
use base::files;
use base::places::{Env, Facts, Places, VARS};
use base::pyjson::Value;
use base::words;
use library::{Folders, Library, Vars};

pub fn fx() -> &'static Value {
    testkit::fixture_as_recorded(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("library.json"),
    )
}

pub fn part(key: &str) -> &'static Value {
    fx().get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))
}

pub fn list(v: &Value) -> &[Value] {
    v.as_list().expect("a list in the fixture")
}

pub fn text(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

/// The tests' curve: 80 points from 20 Hz ("{20 * 1.1 ** i:.2f}\t{80 + i % 5}").
pub fn curve() -> String {
    (0..80).map(|i| format!("{:.2}\t{}\n", 20.0 * 1.1f64.powi(i), 80 + i % 5)).collect()
}

/// A text file written whole (its folder made).
pub fn write(path: &Path, text: &str) {
    files::make_folder(path.parent().expect("a file's folder")).expect("a test's folder");
    files::write_atomic(path, text.as_bytes()).expect("a test's file");
}

/// Variables answered from these pairs, by name in any case (as Windows' os.environ).
pub fn vars_of(pairs: &[(String, String)]) -> Vars {
    let map: HashMap<String, String> = pairs.iter().map(|(k, v)| (words::upper(k), v.clone())).collect();
    Arc::new(move |name: &str| map.get(&words::upper(name)).cloned())
}

/// The session's stand-in variables (its home): no test reads your folders.
pub fn session_vars() -> Vars {
    let env = testkit::session().env();
    let pairs: Vec<(String, String)> =
        VARS.iter().filter_map(|k| env.raw(k).map(|v| ((*k).to_owned(), v.to_owned()))).collect();
    vars_of(&pairs)
}

/// The places of a copy run from `root` with its files there (as the tests' studio): Targets, Measurements, Saved
/// EQs, downloads and data in it.
pub fn places_at(root: &Path) -> Places {
    let root_text = root.to_string_lossy().into_owned();
    let mut env = Env::from_pairs([
        ("AUTOEQSTUDIO_ROOT", root_text.clone()),
        ("AUTOEQSTUDIO_DATA", root.join("data").to_string_lossy().into_owned()),
    ]);
    env.set("USERPROFILE", &testkit::session().home.to_string_lossy());
    Places::work_out(&Facts {
        env: &env,
        program: &root_text,
        installed: false,
        test_build: false,
        chosen: None,
        documents: None,
        beside: &|_| false,
        old_name: false,
    })
}

/// A studio of a test's own: its folder, its This PC, and the end of each search waited for (by the library's own
/// news, never a fixed sleep).
pub struct Studio {
    pub root: PathBuf,
    pub places: Places,
    pub lib: Arc<Library>,
    ended: Arc<(Mutex<u64>, Condvar)>,
}

impl Studio {
    pub fn new(name: &str) -> Studio {
        let root = testkit::session().folder(name);
        let places = places_at(&root);
        files::make_folder(&places.targets).expect("Targets");
        files::make_folder(&places.measurements).expect("Measurements");
        let lib = Library::new(Folders::of(&places), session_vars(), Arc::new(SystemClock));
        let ended: Arc<(Mutex<u64>, Condvar)> = Arc::new((Mutex::new(0), Condvar::new()));
        let told = ended.clone();
        lib.on_change(move |news| {
            if !news.scanning {
                *told.0.lock().unwrap() += 1;
                told.1.notify_all();
            }
        });
        Studio { root, places, lib, ended }
    }

    /// Settings whose This PC folders are these.
    pub fn cfg(folders: &[&Path]) -> Value {
        let list: Vec<Value> = folders.iter().map(|f| Value::from(f.to_string_lossy().as_ref())).collect();
        let mut library = base::pyjson::Dict::new();
        library.insert("folders".to_owned(), Value::List(list));
        let mut cfg = base::pyjson::Dict::new();
        cfg.insert("library".to_owned(), Value::Dict(library));
        Value::Dict(cfg)
    }

    /// Waits for the running search to end (Err after the time limit).
    pub fn scan_ended(&self) -> bool {
        let limit = testkit::seconds(30.0);
        let (lock, moved) = &*self.ended;
        let mut n = lock.lock().unwrap();
        let start = std::time::Instant::now();
        while self.lib.status().scanning {
            let left = limit.saturating_sub(start.elapsed());
            if left.is_zero() {
                return false;
            }
            n = moved.wait_timeout(n, left.min(Duration::from_millis(200))).unwrap().0;
        }
        true
    }

    /// The names of This PC's rows.
    pub fn names(&self) -> Vec<String> {
        self.lib.items().iter().map(|g| g.name.clone()).collect()
    }
}

/// A folder link (a junction, as Python's _winapi.CreateJunction made one) at `link`, pointing at `to`: made by
/// Windows' own mklink, inside the test's session folder only.
pub fn junction(to: &Path, link: &Path) -> bool {
    let root = &testkit::session().root;
    if !files::inside(link, root) || !files::inside(to, root) {
        panic!("a folder link only inside the test session's folder: {}", link.display());
    }
    Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(link)
        .arg(to)
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}
