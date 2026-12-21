//! Every Make an EQ command with malformed requests (app\tools\edge_probe.py's probe_requests, as a Rust test): a
//! body that isn't an object, an empty one, and one whose every part is of the wrong kind. Each is answered, or
//! refused in plain words: never a fault of the code, never words that read like one (edge_probe.py's TECHNICAL).

mod common;

use serde_json::json;
use studio::contract::CmdError;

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
    let t = common::studio("malformed requests");
    let bodies = [
        ("a list", json!([1, 2])),
        ("empty", json!({})),
        (
            "wrong types",
            json!({ "settings": "x", "name": 5, "kind": [], "filters": "x", "id": { "a": 1 }, "mode": 7, "preamp": "x",
                    "files": 3, "content": 9, "names": 4, "device": [], "eqs": "x", "text": 5, "keys": "x", "query": 3,
                    "src": 2, "as": 1, "entry": "x", "entries": "x", "what": [], "form": 3, "path": [], "choice": 4,
                    "analysis": "x", "seq": "x", "paths": 6, "source": 7, "unsmoothed": "x", "listen": [] }),
        ),
    ];
    let mut faults = Vec::new();
    for command in studio::eq::CALLED {
        for (label, body) in &bodies {
            match studio::eq::call(&t.studio, command, body.clone()) {
                Err(CmdError::Internal { words }) => faults.push(format!("{command} {label}: {words}")),
                Err(e) if TECHNICAL.iter().any(|w| e.to_string().contains(w)) => {
                    faults.push(format!("{command} {label}: {e}"))
                }
                _ => {}
            }
            // (a run a body started ends before the next request)
            studio::run::run_cancel(&t.studio);
        }
    }
    c.check(
        "requests: every command with a body that isn't an object, an empty one, or parts of the wrong kinds is \
         answered or refused in plain words (no fault of the code)",
        faults.is_empty(),
        &faults,
    );
    let unknown = studio::eq::call(&t.studio, "nope", json!({}));
    c.check(
        "requests: an unknown command is refused in plain words",
        matches!(&unknown, Err(CmdError::Words { words }) if words == "Unknown nope"),
        &unknown,
    );
    let big = "1 2\n".repeat(12_500_000);
    let r =
        studio::eq::call(&t.studio, "files_add", json!({ "kind": "measurement", "name": "big.txt", "content": big }));
    c.check(
        "requests: a file of 50 MB sent to add is refused in plain words",
        matches!(&r, Err(CmdError::Words { words }) if words == "big.txt: only 1 frequency/dB points found (at least 32 required)"),
        &r,
    );
    c.check("requests: nothing was opened with Windows", t.shell.asked().is_empty(), &t.shell.asked());
    c.done();
}
