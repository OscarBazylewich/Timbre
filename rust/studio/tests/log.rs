//! What the app's log gets of a command or a run that fails (plan 2.3): 1.7.17 wrote each error there. In a test
//! program of its own, as the app's log is one for the whole process.

mod common;

use std::sync::Arc;

use base::log::{self, Log};
use common::studio;
use serde_json::json;

#[test]
fn a_refused_row_and_a_refused_run_are_logged() {
    let mut c = testkit::checks();
    let t = studio("logged");
    let path = t.folder.join("logged.log");
    log::install(Log::open(&path, Arc::new(base::clock::SystemClock)).unwrap());
    let lines = || std::fs::read_to_string(&path).unwrap_or_default().lines().map(str::to_owned).collect::<Vec<_>>();
    let logged = |command: &str, args: serde_json::Value| {
        let before = lines().len();
        let said = t.ask(command, args).err().unwrap_or_default();
        (said, lines().split_off(before))
    };
    let one_line = |(said, new): &(String, Vec<String>)| !said.is_empty() && new.len() == 1 && new[0].ends_with(said);

    let no_id = logged("eq_preview", json!({ "src": "pc" }));
    let no_id_db = logged("files_use", json!({ "src": "db" }));
    let gone = logged("files_use", json!({ "src": "app", "kind": "target", "name": "Gone.txt" }));
    c.check(
        "log: a row without its id and a file no longer in the app are in the log, in the words the page gets",
        no_id.0 == "Missing id"
            && no_id_db.0 == "Missing id"
            && gone.0 == "Gone.txt is not in the app."
            && [&no_id, &no_id_db, &gone].into_iter().all(one_line),
        &(&no_id, &no_id_db, &gone),
    );

    let mut high = common::small(t.must("eq_state", json!({}))["settings"].clone());
    high["scoring"]["band_hz"] = json!([19900, 19950]);
    let before = lines().len();
    let started = t.must("run_start", json!({ "mode": "best_fit", "settings": high }));
    let ended = t.ended(&started["id"], testkit::seconds(30.0)).unwrap_or_default();
    let new = lines().split_off(before);
    let said = ended["message"].as_str().unwrap_or_default();
    c.check(
        "log: a run that is refused is in the log, in the words the page gets",
        ended["status"] == "error"
            && !said.is_empty()
            && new.iter().filter(|l| l.ends_with(&format!("Calculate: {said}"))).count() == 1,
        &(&ended, &new),
    );
    c.done();
}
