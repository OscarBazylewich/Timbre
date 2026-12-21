//! Every command of Make an EQ's windows with malformed requests (app\tools\edge_probe.py's probe_requests, as
//! tests\malformed.rs does for Make an EQ's): a body that isn't an object, an empty one, and one whose every part is of
//! the wrong kind. Each is answered, or refused in plain words: never a fault of the code.

use serde_json::json;
use studio::contract::CmdError;

use crate::studio;

/// Words that mean a fault of the code reached the person (edge_probe.py's list, and Rust's own).
const TECHNICAL: &[&str] = &[
    "Traceback",
    "NoneType",
    "object has no attribute",
    "could not convert",
    "index out of range",
    "unsupported operand",
    "not subscriptable",
    "Errno",
    "KeyError",
    "invalid literal",
    "list index",
    "division by zero",
    "not iterable",
    "unhashable",
    "expected str",
    "Expecting value",
    "WinError",
    "panicked",
    "invalid type",
    "unwrap",
    "os error",
];

#[test]
fn malformed_requests_get_plain_words() {
    let mut c = testkit::checks();
    let (t, _) = studio("windows' malformed requests");
    let bodies = [
        ("a list", json!([1, 2])),
        ("empty", json!({})),
        (
            "wrong types",
            json!({ "settings": "x", "kind": [], "tab": 4, "words": 5, "filters": "x", "any_kind": "x", "expanded": 3,
                    "previews": { "a": 1 }, "busy": [], "force": "x", "refresh": [], "urls": "x", "id": { "a": 1 },
                    "search": 3, "show": [], "change": "x", "query": 3, "rig": 2, "auto": [], "keys": "x", "name": 3,
                    "device": [], "eqs": "x", "source": 2, "versions": "x", "chosen": 1, "volume": "x",
                    "same_level": "x", "tone_hz": [], "path": [], "as": 1, "from": 2 }),
        ),
    ];
    let mut faults = Vec::new();
    for command in studio::eq_windows::CALLED {
        for (label, body) in &bodies {
            match studio::eq_windows::call(&t.studio, command, body.clone()) {
                Err(CmdError::Internal { words }) => faults.push(format!("{command} {label}: {words}")),
                Err(e) if TECHNICAL.iter().any(|w| e.to_string().contains(w)) => {
                    faults.push(format!("{command} {label}: {e}"))
                }
                _ => {}
            }
        }
    }
    studio::listen::audio_stop(&t.studio);
    studio::wait::wait_cancel(&t.studio);
    c.check(
        "requests: every command of Make an EQ's windows with a body that isn't an object, an empty one, or parts of \
         the wrong kinds is answered or refused in plain words (no fault of the code)",
        faults.is_empty(),
        &faults,
    );
    let through = studio::eq_windows::call(&t.studio, "eq_state", json!({}));
    let unknown = studio::eq_windows::call(&t.studio, "nope", json!({}));
    c.check(
        "requests: the windows' call passes Make an EQ's commands on, and refuses an unknown one in plain words",
        through.is_ok() && matches!(&unknown, Err(CmdError::Words { words }) if words == "Unknown nope"),
        &unknown,
    );
    c.check(
        "requests: the windows' malformed requests opened nothing with Windows",
        t.shell.asked().is_empty(),
        &t.shell.asked(),
    );
    c.done();
}
