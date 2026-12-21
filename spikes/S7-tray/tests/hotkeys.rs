//! Whether a hotkey is the desktop's or the whole session's: two test builds, each on a desktop of its own, ask
//! for the same test key (Ctrl+Alt+Shift+F24: F24 is on no usual keyboard). If the second is refused, a key
//! registered on any desktop is taken from every desktop of the session, the owner's too: so the e2e copies must
//! never register the app's keys (AUTOEQSTUDIO_NO_HOTKEYS=1, plan 4.2), and no test may use the owner's keys.

mod common;

use common::{Desktop, Run, Shell, limit, scratch};
use serde_json::{Value, json};

fn start(desk: &Desktop, name: &str) -> (Run, Value) {
    let work = scratch(name);
    let run = Run::start(
        common::EXE,
        &["--bare"],
        desk,
        &work,
        &[
            ("S7_WORK".into(), work.display().to_string()),
            ("S7_AUMID".into(), format!("AutoEQStudio.S7Test.{name}")),
            ("S7_HOTKEY".into(), "Ctrl+Alt+Shift+F24".into()),
        ],
    );
    let registered = run.wait_nth(1, limit(20.0), |e| e["what"] == json!("hotkey-registered")).unwrap_or(Value::Null);
    (run, registered)
}

#[test]
fn a_hotkey_registered_on_a_desktop_of_its_own_is_taken_from_the_whole_session() {
    let (d1, d2) = (Desktop::new("keys1"), Desktop::new("keys2"));
    let (_s1, _s2) = (Shell::start(&d1), Shell::start(&d2));
    let (first, got1) = start(&d1, "keys1");
    let (second, got2) = start(&d2, "keys2");
    println!("S7 hotkeys: first {got1}, second {got2}");
    assert_eq!(got1["ok"], json!(true), "the first test build has the key: {got1}");
    assert_eq!(got2["ok"], json!(false), "the second, on another desktop, is refused: {got2}");
    for run in [first, second] {
        run.send("quit");
        assert_eq!(run.wait_exit(limit(10.0)), Some(0));
    }
}
