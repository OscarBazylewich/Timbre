//! The tracer's commands with malformed requests (as malformed.rs has Make an EQ's), and hostile pictures and paths
//! (test_pictures_hostile.py).

use serde_json::{Value as J, json};
use studio::contract::CmdError;

use crate::kit::*;

/// Words that mean a fault of the code reached the person.
const TECHNICAL: &[&str] =
    &["index out of", "panicked", "invalid type", "unwrap", "os error", "WinError", "expected", "NaN"];

fn words(a: &J) -> Vec<&str> {
    a["boxes"].as_array().unwrap().iter().map(|b| b["words"].as_str().unwrap()).collect()
}

#[test]
fn malformed_requests_get_plain_words() {
    let mut c = testkit::checks();
    let k = kit("malformed requests");
    let far = k.t.folder.join("no such folder\u{0}").join("x.png").to_string_lossy().into_owned();
    let bodies = [
        ("a list", json!([1, 2])),
        ("empty", json!({})),
        (
            "wrong types",
            json!({ "from": 3, "path": [], "away": "x", "have": "x", "picture": "x", "opened": 1, "wait": [], "key": 4,
                    "what": 5, "value": {}, "left": "x", "line": 7, "at": "x", "end": 0, "arrow": 1, "shift": "x",
                    "zoom": "x", "tool": 9, "points": "x", "start": "x", "action": [], "index": "x", "name": 5,
                    "folder": 3, "replace": "x", "yes": "x" }),
        ),
        (
            "wrong values",
            json!({ "from": "elsewhere", "path": "", "picture": -1, "wait": -5, "what": "nothing", "value": -1e300,
                    "line": "z9", "at": 1e300, "zoom": -1, "tool": "saw", "points": [[1, 2, 3]], "action": "explode",
                    "index": 1e12, "name": "", "folder": "", "have": -1 }),
        ),
        (
            "far away",
            json!({ "from": "file", "path": far, "picture": 1, "what": "d1",
                    "value": "1e999", "left": true, "line": "y1", "at": -1e300, "end": true, "zoom": 1e-300,
                    "tool": "draw", "points": [[-1e300, 1e300], [1e300, 5.0]], "start": true, "action": "remove",
                    "index": 4_000_000_000u64, "name": "x\u{202e}\n" }),
        ),
        ("a tool", json!({ "tool": "erase", "points": [[1e300, -1e300], [-1e300, 1e300]], "action": "smooth" })),
        ("a click", json!({ "tool": "trace", "points": [[1e9, -3.0]], "action": "rename", "index": 99, "name": "x" })),
        ("a selection", json!({ "action": "select", "index": 99, "what": "comp", "value": "no such target" })),
    ];
    let mut faults = Vec::new();
    for picture in [false, true] {
        for command in studio::tracer::COMMANDS.iter().map(|c| c.name) {
            for (label, body) in &bodies {
                // (a command may have removed or replaced the picture)
                if picture && k.state()["name"] != "Sample IEM" {
                    k.sample();
                    k.go("trace_auto", json!({}));
                }
                // (trace_state would wait for a change that never comes)
                if command == "trace_state" && body["wait"].is_number() && body["wait"].as_f64() >= Some(0.0) {
                    continue;
                }
                match k.ask(command, body.clone()) {
                    Err(CmdError::Internal { words }) => faults.push(format!("{command} {label}: {words}")),
                    Err(e) if TECHNICAL.iter().any(|w| e.to_string().contains(w)) => {
                        faults.push(format!("{command} {label}: {e}"));
                    }
                    Ok(a) if a.is_object() => {
                        let said = [words(&a).join(" "), a["state"]["status"].to_string()].concat();
                        if TECHNICAL.iter().any(|w| said.contains(w)) {
                            faults.push(format!("{command} {label}: {said}"));
                        }
                    }
                    _ => {}
                }
                k.s.settled(LIMIT);
            }
        }
    }
    c.check(
        "requests: every command of the tracer with a body that isn't an object, an empty one, parts of the wrong kinds, \
         or numbers far out of the picture is answered or refused in plain words (no fault of the code)",
        faults.is_empty(),
        &faults,
    );
    c.check(
        "requests: an unknown command of the tracer is refused in plain words",
        matches!(k.ask("trace_nope", json!({})), Err(CmdError::Words { words }) if words == "Unknown trace_nope"),
        &"",
    );
    c.check("requests: nothing was opened with Windows", k.t.shell.asked().is_empty(), &k.t.shell.asked());
    c.done();
}

#[test]
fn hostile_pictures_and_paths() {
    let mut c = testkit::checks();
    let k = kit("hostile pictures");
    let before = testkit::snapshot(&k.t.folder);
    let a = k.go("trace_load", json!({ "from": "file", "path": "\\\\localhost\\no such share\\graph.png" }));
    c.check(
        "tracer: a picture path on another computer that can't be read is said, nothing written or opened",
        words(&a).len() == 1
            && words(&a)[0].contains("Can't read this image file")
            && k.t.shell.asked().is_empty()
            && testkit::snapshot(&k.t.folder) == before,
        &words(&a),
    );
    // (the header alone says 30,000 x 30,000: 2.5 GB of pixels)
    let mut bomb = studio::tracer_session::SAMPLE[..200].to_vec();
    bomb[16..24].copy_from_slice(&[0, 0, 0x75, 0x30, 0, 0, 0x75, 0x30]);
    let path = k.file("bomb.png", &bomb);
    // (refused quickly, its words come with this answer; else with the next)
    let first = k.go("trace_load", json!({ "from": "file", "path": path }));
    k.t.clipboard.copy_picture(winsys::clipboard::Data::Png(bomb.clone()), 0);
    let a = {
        k.s.settled(LIMIT);
        k.go("trace_state", json!({}))
    };
    let pasted = {
        k.go("trace_load", json!({ "from": "clipboard" }));
        k.settle()
    };
    c.check(
        "tracer: a picture too large to open, in a file or on the clipboard, is said; the app goes on",
        (words(&first).join("") + &words(&a).join("")).contains("Can't read this image file")
            && a["state"]["busy"] == ""
            && pasted["status"].as_str().unwrap().starts_with("No image on clipboard."),
        &(words(&first), words(&a), &pasted["status"]),
    );
    k.sample();
    k.t.clipboard
        .copy_picture(winsys::clipboard::Data::Bmp(b"BM not a picture, only its first two letters......".to_vec()), 0);
    let a = k.go("trace_load", json!({ "from": "files", "away": true }));
    let folder = k.folder("a folder.png");
    let b = k.go("trace_load", json!({ "from": "drop", "path": folder.to_string_lossy(), "away": true }));
    let later = k.go("trace_state", json!({ "opened": true }));
    c.check(
        "Make an EQ: a pasted or dropped picture that can't be read opens the tracer, keeps its picture, no error",
        a["state"]["name"] == "Sample IEM"
            && b["state"]["name"] == "Sample IEM"
            && b["boxes"] == json!([])
            && words(&later).len() == 1,
        &(&a["state"]["name"], words(&later)),
    );
    c.done();
}
