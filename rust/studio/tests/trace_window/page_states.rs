//! The states the page's tests of the tracer show (web\tests\tracer\states.json) are this session's own: a new
//! window, the sample graph opened with its axis values, its curve traced, and a website's graph with a target line
//! after its automatic read.

use base::files::{Newline, TextOptions, write_text};
use serde_json::json;

use crate::kit::{Reads, kit};

#[test]
fn the_page_s_tests_show_what_the_session_gives() {
    let k = kit("page_states");
    let empty = k.state();
    k.sample();
    let opened = k.state();
    k.go("trace_auto", json!({ "key": true }));
    let traced = k.state();
    k.remove();
    let website = k.traced(Reads::Good { target: true });
    let mut states = json!({ "empty": empty, "opened": opened, "traced": traced, "website": website });
    // (the test's own log is in its temporary folder)
    states.as_object_mut().unwrap().values_mut().for_each(|s| s["log"] = json!("C:\\Users\\you\\app.log"));
    let text = serde_json::to_string(&states).unwrap() + "\n";
    let file = testkit::project().join("web").join("tests").join("tracer").join("states.json");
    if std::fs::read_to_string(&file).unwrap_or_default() != text {
        // (the test's folder stays after the run with this variable)
        let new = k.t.folder.join("states.json");
        write_text(&new, &text, &TextOptions { newline: Newline::Keep, ..TextOptions::default() }).unwrap();
        panic!(
            "{} isn't what the session gives now: run this test with {}=1 and put {} in its place",
            file.display(),
            testkit::KEEP_VAR,
            new.display()
        );
    }
}
