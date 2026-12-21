//! The AppUserModelID (start.py's APP_ID, spike S7's rule for R16): set for the program and read back from Windows; a
//! test sets only one of its own (this test program has no window, so nothing on the screen changes), and 1.7.17's is
//! refused while the tests' guard is on, on the id alone.

mod common;

use testkit::checks;
use winsys::app_id::{APP_ID, get, set};

#[test]
fn the_app_id_set_and_read_back() {
    let mut c = checks();
    let refused = set(APP_ID).is_err() && set("autoeqstudio.autoeqstudio").is_err();
    let blocked = base::guard::take_blocked(std::thread::current().name().unwrap_or_default());
    let mine = "AutoEQStudio.WinsysTest";
    let took = set(mine).is_ok();
    let read = get();
    c.check(
        "app id: the program's AppUserModelID is set and Windows reads it back; while the tests' guard is on, the \
         copy you run's (\"AutoEQStudio.AutoEQStudio\") is refused and recorded",
        refused && blocked.len() == 2 && took && read.as_deref() == Some(mine),
        &(refused, blocked, took, read),
    );
}
