//! Make an EQ's windows as the page calls them (R26a's commands: Find and Sources, Other measurements, Listen, the
//! wait for a picture), one test program: tests\eq\test_service.py's checks of these routes, test_sources.py's and
//! test_picture_wait.py's that the back end decides, and the commands' own checks. Answers that python-final gave are
//! compared with tests\fixtures\service_windows.json (rust\tools\record_service_windows_fixtures.py): words exactly.
//!
//! Each test has a studio of its own (common's, with a Downloads folder of its own for the wait), offline, the
//! internet, the clipboard, Windows' shell and the sound card stood in: nothing opens, no sound plays.

#[path = "../common/mod.rs"]
mod common;

mod compare;
mod find;
mod listen;
mod malformed;
mod sources;
mod wait;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base::files::{self, RETRIES};
use base::pyjson::Value;
use common::{Events, Test};
use serde_json::Value as J;
use studio::eq::{Studio, World};

/// The fixture of python-final's answers.
pub fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("service_windows.json"))
}

/// A part of the fixture as JSON.
pub fn part(key: &str) -> J {
    serde_json::to_value(fx().get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))).unwrap()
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

/// A test's studio as common::studio makes it (the samples, the small database lists, offline), with a Downloads
/// folder of its own, which the wait looks at (AUTOEQSTUDIO_DOWNLOADS): tests side by side never see each other's
/// files there.
pub fn studio(name: &str) -> (Test, PathBuf) {
    let session = testkit::session();
    let made = session.studio();
    let folder = session.folder(name);
    copy_folder(&made.join("Targets"), &folder.join("Targets"));
    copy_folder(&made.join("Measurements"), &folder.join("Measurements"));
    copy_folder(&made.join("data").join("eq").join("cache"), &folder.join("data").join("eq").join("cache"));
    let downloads = folder.join("Downloads");
    files::make_folder(&downloads).unwrap();
    let mut env = session.env();
    env.set("AUTOEQSTUDIO_ROOT", &folder.to_string_lossy());
    env.set("AUTOEQSTUDIO_DATA", &folder.join("data").to_string_lossy());
    env.set("AUTOEQSTUDIO_DOWNLOADS", &downloads.to_string_lossy());
    let places = base::places::Places::locate(&env, &folder.join("app"), &folder, &session.system());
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
    (Test { studio, folder, events, shell, clipboard, web }, downloads)
}

/// A command of these windows as the page calls it: its answer as JSON, or its error's words.
pub fn ask(t: &Test, command: &str, args: J) -> Result<J, String> {
    studio::eq_windows::call(&t.studio, command, args).map_err(|e| e.to_string())
}

/// The online lists of the studio's settings loaded now (offline: the saved ones), on this thread.
pub fn load_lists(t: &Test) {
    let cfg = t.studio.load_settings().unwrap();
    t.studio.lists.refresh_now(&t.studio.lists.sites_for(&cfg), false);
}

/// The id of the lists' "Truthear Gate" that has a link (the website entry of test_picture_wait.py).
pub fn gate_id(t: &Test) -> String {
    t.studio
        .lists
        .items()
        .iter()
        .find(|e| e.name == "Truthear Gate" && e.link.is_some())
        .map(|e| e.id.clone())
        .expect("the lists' Truthear Gate with a link")
}

/// The bytes of a picture the recorder made (hex in the fixture).
pub fn picture(name: &str) -> Vec<u8> {
    let hex = fx().get("looks").and_then(|l| l.get("pictures")).and_then(|p| p.get(name)).and_then(Value::as_str);
    let hex = hex.unwrap_or_else(|| panic!("the fixture has no picture {name}"));
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
}
