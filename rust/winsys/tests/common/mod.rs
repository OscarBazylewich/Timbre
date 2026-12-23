//! What winsys's tests share: the recorded fixture (rust\tools\record_winsys_fixtures.py), a test's own folder, and
//! helpers in a process of their own (this test program started again for one ignored test, which does nothing unless
//! started so).
// (each test file takes the helpers it needs)
#![allow(dead_code)]

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use base::pyjson::Value;

/// The variable that tells a helper what to do (a helper started any other way returns at once).
pub const HELPER: &str = "AEQ_WINSYS_HELPER";

/// The recorded fixture, read once per test program. (Under 1.7.17's name: over it the program keeps that file name.)
pub fn fixture() -> &'static Value {
    testkit::fixture_as_recorded(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("winsys.json"),
    )
}

/// One part of the fixture.
pub fn part(name: &str) -> &'static Value {
    fixture().get(name).unwrap_or_else(|| panic!("the fixture has no {name}"))
}

pub fn list(v: &Value) -> &Vec<Value> {
    v.as_list().unwrap_or_else(|| panic!("a list in the fixture, not {v:?}"))
}

pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("a text in the fixture, not {v:?}"))
}

pub fn int(v: &Value) -> i64 {
    match v {
        Value::Int(n) => *n,
        _ => panic!("a whole number in the fixture, not {v:?}"),
    }
}

/// A test's own new folder in the session.
pub fn folder(name: &str) -> PathBuf {
    testkit::session().folder(name)
}

/// A timed check's limit: these seconds times AUTOEQSTUDIO_TIME_FACTOR.
pub fn limit(s: f64) -> Duration {
    testkit::seconds(s)
}

/// A helper: this test program started again to run one ignored test, which reads what to do from HELPER. Its
/// lines are read as they come; it is ended when dropped.
pub struct Helper {
    child: Child,
    _input: Option<ChildStdin>,
    lines: Receiver<String>,
    pub seen: Vec<String>,
}

fn command(test: &str, what: &str, vars: &[(&str, &str)]) -> Command {
    let tmp = testkit::session().tmp.clone();
    let mut c = Command::new(std::env::current_exe().expect("this test program"));
    c.args([test, "--ignored", "--exact", "--nocapture", "--test-threads=1"])
        .env(HELPER, what)
        .env("TEMP", &tmp)
        .env("TMP", &tmp)
        .env_remove("AUTOEQSTUDIO_CHECK_LOG")
        .env_remove("AUTOEQSTUDIO_KEEP_TEST_FOLDER");
    for (k, v) in vars {
        c.env(k, v);
    }
    c
}

impl Helper {
    pub fn start(test: &str, what: &str, vars: &[(&str, &str)]) -> Helper {
        let mut child = command(test, what, vars)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the helper starts");
        let out = child.stdout.take().expect("its output");
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let input = child.stdin.take();
        Helper { child, _input: input, lines, seen: Vec::new() }
    }

    /// Waits for a new line of the helper's that starts with `what`, keeping each of its lines seen; false when none
    /// came in time.
    pub fn wait_for(&mut self, what: &str, within: Duration) -> bool {
        let until = Instant::now() + within;
        while let Ok(line) = self.lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
            let Some(said) = said(&line) else { continue };
            let hit = said.starts_with(what);
            self.seen.push(said.to_owned());
            if hit {
                return true;
            }
        }
        false
    }

    pub fn running(&mut self) -> bool {
        self.child.try_wait().ok().flatten().is_none()
    }

    /// Waits up to `within` for it to end: its exit code.
    pub fn ended(&mut self, within: Duration) -> Option<i32> {
        let until = Instant::now() + within;
        loop {
            if let Ok(Some(status)) = self.child.try_wait() {
                return status.code();
            }
            if Instant::now() >= until {
                return None;
            }
            // (a line or the end, whichever comes first: its output closes as it ends)
            match self.lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(line) => {
                    if let Some(said) = said(&line) {
                        self.seen.push(said.to_owned());
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return self.child.wait().ok().and_then(|s| s.code());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A helper run to its end: (its exit code, its own lines, how long it took).
pub fn run_helper(test: &str, what: &str, vars: &[(&str, &str)]) -> (i32, Vec<String>, Duration) {
    let t = Instant::now();
    let out = command(test, what, vars).stdin(Stdio::null()).output().expect("the helper runs");
    let lines = String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| said(l).map(str::to_owned)).collect();
    (out.status.code().unwrap_or(-1), lines, t.elapsed())
}

/// What a helper said on one line of its output (the test runner may print the test's name before it on the line).
fn said(line: &str) -> Option<&str> {
    line.find("helper: ").map(|at| &line[at + "helper: ".len()..])
}

/// What a helper was asked to do, when it was started as one.
pub fn helper_asked() -> Option<String> {
    std::env::var(HELPER).ok()
}

/// A line a helper says (its parent reads it).
pub fn say(line: &str) {
    println!("helper: {line}");
}
