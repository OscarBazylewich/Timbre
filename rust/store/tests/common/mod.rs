//! What the store's test files share: a clock that moves on at each look, the tests' curve, the damaged texts, and a
//! folder link made the way Windows makes one.
// (each test file uses its own part of these)
#![allow(dead_code)]

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

use base::clock::{Clock, Moment};

/// A clock one second further at each look (History's times in the order of the adds, the same each run).
pub struct TickClock(Mutex<f64>);

impl TickClock {
    pub fn new() -> TickClock {
        TickClock(Mutex::new(1_797_681_600.0))
    }
}

impl Clock for TickClock {
    fn now(&self) -> Moment {
        let mut t = self.0.lock().unwrap();
        *t += 1.0;
        Moment { unix: *t, year: 1970, month: 1, day: 1, hour: 0, minute: 0, second: 0 }
    }
}

/// The tests' made-up curve: 80 points from 20 Hz ("{20 * 1.1 ** i:.2f}\t{80 + i % 5}").
pub fn curve() -> String {
    (0..80).map(|i| format!("{:.2}\t{}\n", 20.0 * 1.1f64.powi(i), 80 + i % 5)).collect()
}

/// tests\eq\test_files_survive.py's damaged texts: empty, cut off, binary, nested too deep.
pub fn damaged() -> [String; 4] {
    ["".to_owned(), "{\"cut off".to_owned(), "\u{0}\u{ff}".repeat(50), "[".repeat(50_000)]
}

/// A folder link (a junction, as Python's _winapi.CreateJunction made one) at `link`, pointing at `to`: made by
/// Windows' own mklink, inside the test's session folder only.
pub fn junction(to: &Path, link: &Path) -> bool {
    let root = &testkit::session().root;
    if !base::files::inside(link, root) || !base::files::inside(to, root) {
        panic!("a folder link only inside the test session's folder: {}", link.display());
    }
    Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(link)
        .arg(to)
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}
