//! The states the page's tests of the tracer show (web\tests\tracer\states.json) are this session's own: a new
//! window, the sample graph opened with its axis values, and its curve traced.

use base::files::{Newline, TextOptions, write_text};
use serde_json::json;

use crate::kit::kit;

#[test]
fn the_page_s_tests_show_what_the_session_gives() {
    let k = kit("page_states");
    let empty = k.state();
    k.sample();
    let opened = k.state();
    k.go("trace_auto", json!({ "key": true }));
    let states = json!({ "empty": empty, "opened": opened, "traced": k.state() });
    let text = serde_json::to_string(&states).unwrap() + "\n";
    let file = testkit::project().join("web").join("tests").join("tracer").join("states.json");
    if std::fs::read_to_string(&file).unwrap_or_default() != text {
        let new = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("states.json");
        write_text(&new, &text, &TextOptions { newline: Newline::Keep, ..TextOptions::default() }).unwrap();
        panic!("{} isn't what the session gives now: put {} in its place", file.display(), new.display());
    }
}
