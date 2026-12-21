//! What studio's test files share: a studio of the test's own (the session's sample target and device, and its small
//! database lists, in a folder of the test's, so tests side by side never see each other's files), the events it
//! sent, the recorded fixture, and JSON compared as the fixtures' rules say (words exactly, maths within 1e-6).

// (each test file uses its own part of these)
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use base::files::{self, RETRIES};
use serde_json::{Value as J, json};
use studio::eq::{Emitter, Studio, World};

/// The events a studio sent, in order.
#[derive(Default)]
pub struct Events {
    seen: Mutex<Vec<(String, J)>>,
    moved: Condvar,
}

impl Emitter for Events {
    fn emit(&self, event: &str, payload: J) {
        self.seen.lock().unwrap().push((event.to_owned(), payload));
        self.moved.notify_all();
    }
}

impl Events {
    pub fn all(&self) -> Vec<(String, J)> {
        self.seen.lock().unwrap().clone()
    }

    pub fn of(&self, event: &str) -> Vec<J> {
        self.all().into_iter().filter(|(e, _)| e == event).map(|(_, p)| p).collect()
    }

    /// Waits until an event of this name for which `found` is true was sent (its payload), or `limit` passed.
    pub fn wait_for(&self, event: &str, limit: Duration, found: impl Fn(&J) -> bool) -> Option<J> {
        let end = Instant::now() + limit;
        let mut seen = self.seen.lock().unwrap();
        loop {
            if let Some((_, p)) = seen.iter().find(|(e, p)| e == event && found(p)) {
                return Some(p.clone());
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            seen = self.moved.wait_timeout(seen, left).unwrap().0;
        }
    }
}

/// A test's studio and its stand-ins.
pub struct Test {
    pub studio: Studio,
    pub folder: PathBuf,
    pub events: Arc<Events>,
    pub shell: Arc<winsys::programs::Recorder>,
    pub clipboard: Arc<winsys::clipboard::StandIn>,
    pub web: Arc<net::StandIn>,
}

fn copy_folder(src: &Path, dst: &Path) {
    files::make_folder(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            files::copy_atomic(&entry.path(), &dst.join(entry.file_name()), RETRIES).unwrap();
        }
    }
}

/// A studio in a new folder of the test's (its files' folder and data folder there, as the stand-in variables
/// AUTOEQSTUDIO_ROOT and AUTOEQSTUDIO_DATA give a test copy): the sample target in Targets, the sample device's
/// measurements in Measurements, the small database lists; no settings yet; offline, the internet a stand-in.
pub fn studio(name: &str) -> Test {
    studio_from(name, None, true)
}

/// A studio as `studio` makes it, its program in this folder of the test's when one is named (AutoEQ Local and the
/// first start's folder are then looked for there, in the test's own folder); without the samples: a new copy, with
/// no Targets or Measurements folder.
pub fn studio_from(name: &str, program: Option<&str>, samples: bool) -> Test {
    let session = testkit::session();
    let made = session.studio();
    let folder = session.folder(name);
    if samples {
        copy_folder(&made.join("Targets"), &folder.join("Targets"));
        copy_folder(&made.join("Measurements"), &folder.join("Measurements"));
    }
    copy_folder(&made.join("data").join("eq").join("cache"), &folder.join("data").join("eq").join("cache"));
    let mut env = session.env();
    env.set("AUTOEQSTUDIO_ROOT", &folder.to_string_lossy());
    env.set("AUTOEQSTUDIO_DATA", &folder.join("data").to_string_lossy());
    let program = program.map_or_else(|| folder.clone(), |p| folder.join(p));
    let places = base::places::Places::locate(&env, &folder.join("app"), &program, &session.system());
    let events = Arc::new(Events::default());
    let shell = Arc::new(winsys::programs::Recorder::new());
    let clipboard = Arc::new(winsys::clipboard::StandIn::new());
    let web = Arc::new(net::StandIn::new());
    let studio = Studio::new(World {
        places,
        clock: testkit::clock_at(2026, 12, 19, 12, 0, 0),
        net: net::Net::with_fetcher("2.0.0", web.clone()),
        shell: shell.clone(),
        clipboard: clipboard.clone(),
        emit: events.clone(),
    });
    Test { studio, folder, events, shell, clipboard, web }
}

impl Test {
    /// A command as the page calls it: its arguments through JSON, its answer back as JSON or its error's words.
    pub fn ask(&self, command: &str, args: J) -> Result<J, String> {
        studio::eq::call(&self.studio, command, args).map_err(|e| e.to_string())
    }

    /// A command that must answer (a test of a later step needs it).
    pub fn must(&self, command: &str, args: J) -> J {
        self.ask(command, args).unwrap_or_else(|e| panic!("{command}: {e}"))
    }

    /// Answers with the test's folder written "{studio}", as the fixture has the copy's.
    pub fn plain(&self, v: &J) -> J {
        let text = serde_json::to_string(v).unwrap();
        let folder = serde_json::to_string(&self.folder.to_string_lossy()).unwrap();
        serde_json::from_str(&text.replace(&folder[1..folder.len() - 1], "{studio}")).unwrap()
    }

    /// The run's end (run-ended for this id), waited for up to `limit`.
    pub fn ended(&self, id: &J, limit: Duration) -> Option<J> {
        self.events.wait_for("run-ended", limit, |p| p.get("id") == Some(id))
    }
}

// ---------------------------------------------------------------- the fixture

pub fn fx() -> J {
    let v =
        testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("service.json"));
    serde_json::to_value(v).unwrap()
}

/// S made small for the runs (test_service.py's _small): automatic settings off, Best fit with 3 and 5 filters.
pub fn small(mut s: J) -> J {
    s["auto"]["enabled"] = json!(false);
    s["best_fit"]["filter_counts"] = json!([3, 5]);
    s["best_fit"]["q_max"] = json!([2]);
    s["best_fit"]["gain_max"] = json!([6]);
    s
}

/// Every file format switched on in S.
pub fn every_format(mut s: J) -> J {
    for k in exports::FORMATS {
        s["export"][k] = json!(true);
    }
    s
}

pub const F: &str =
    r#"[{"type": "PK", "freq": 1000, "gain": -2, "q": 1}, {"type": "PK", "freq": 3000, "gain": 3, "q": 2}]"#;

pub fn filters() -> J {
    serde_json::from_str(F).unwrap()
}

/// test_service.py's CURVE: 80 points from 20 Hz, at 80 dB with a small wave.
pub fn curve() -> String {
    (0..80).map(|k| format!("{:.2}\t{}\n", 20.0 * 1.1f64.powi(k), 80 + k % 5)).collect()
}

/// The dropped target of test_service.py: decimal commas and semicolons.
pub fn dropped() -> String {
    let mut s = String::from("Frequency;dB\n");
    for i in 0..80 {
        s.push_str(&format!("{:.2};{},5\n", 20.0 * 1.1f64.powi(i), 80 + i % 5).replacen('.', ",", 1));
    }
    s
}

// ---------------------------------------------------------------- JSON compared

/// Where two values differ ("" when they don't): numbers within `tol` (0: the same number and kind, an integer
/// stays an integer), everything else exactly; "NaN" in the fixture is a number that isn't one (null here).
pub fn differ(at: &str, ours: &J, theirs: &J, tol: f64) -> String {
    match (ours, theirs) {
        (J::Number(a), J::Number(b)) => {
            let same_kind = a.is_f64() == b.is_f64();
            let (x, y) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (tol == 0.0 && (x != y || !same_kind)) || (tol > 0.0 && (x - y).abs() > tol) {
                format!("{at}: {a} against {b}")
            } else {
                String::new()
            }
        }
        (J::Null, J::String(w)) if w == "NaN" => String::new(),
        (J::Array(a), J::Array(b)) => {
            if a.len() != b.len() {
                return format!("{at}: {} items against {}", a.len(), b.len());
            }
            a.iter()
                .zip(b)
                .enumerate()
                .map(|(i, (x, y))| differ(&format!("{at}[{i}]"), x, y, tol))
                .find(|d| !d.is_empty())
                .unwrap_or_default()
        }
        (J::Object(a), J::Object(b)) => {
            let keys: Vec<&String> = b.keys().collect();
            if a.keys().collect::<Vec<_>>() != keys {
                return format!("{at}: keys {:?} against {:?}", a.keys().collect::<Vec<_>>(), keys);
            }
            keys.iter()
                .map(|k| differ(&format!("{at}.{k}"), &a[*k], &b[*k], tol))
                .find(|d| !d.is_empty())
                .unwrap_or_default()
        }
        (a, b) if a == b => String::new(),
        (a, b) => format!("{at}: {} against {}", testkit::short(&a.to_string()), testkit::short(&b.to_string())),
    }
}

/// Only these keys of an object.
pub fn only(v: &J, keys: &[&str]) -> J {
    J::Object(keys.iter().filter_map(|k| v.get(*k).map(|x| ((*k).to_owned(), x.clone()))).collect())
}

/// An object without these keys.
pub fn without(v: &J, keys: &[&str]) -> J {
    match v {
        J::Object(m) => J::Object(
            m.iter().filter(|(k, _)| !keys.contains(&k.as_str())).map(|(k, x)| (k.clone(), x.clone())).collect(),
        ),
        other => other.clone(),
    }
}
