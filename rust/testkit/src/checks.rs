//! The plain-words checks (tests\helpers\checks.py's, for Rust). A test makes `let mut c = checks();` and calls
//! `c.check("what is true, in plain words", condition, &detail)`: each prints "ok   name" or "FAIL name  (detail)",
//! and a failed one doesn't stop the test: every check of it runs, and the test then fails listing every failed name
//! (when `c` goes, or at `c.done()`), and anything the write guard refused for this test or in a thread it started
//! (see `finish`). A check that can't run here says so with `c.skipped(reason, &[names])`: its names are logged as
//! skipped, with the reason, never missing.
//!
//! Each check keeps its Python check's name, character for character, so acceptance can be traced check by check.
//!
//! Every refusal of the write guard is said once (`stops`, `finish`, `say_what_is_left`): by the test whose checks
//! are open, at its end; by a test without open checks there and then (its write stops its thread); and what no
//! test said makes the test binary fail at its end.
//!
//! The check log: when AUTOEQSTUDIO_CHECK_LOG names a file, every check adds one JSON line to it ({"event":
//! "check", "test", "name", "ok", "detail"}; a skipped one has "ok": null and "skipped": true), the session one line
//! with its process and folder, and a refusal no test said one line {"event": "guard", "test", "what"} (the runner
//! builds its summary from these).

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use base::files;
use base::guard::{self, Blocked};
use base::pyjson::{self, Dict, Value};

/// How a line break in a detail is shown: each FAIL line stays one line.
const LINE_BREAK: &str = " ⏎ ";

/// Text on one line (each line break shown as " ⏎ ", blank lines left out), cut to 300 characters.
pub fn short(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let one = if text.lines().count() > 1 || text.contains(['\n', '\r']) {
        lines.join(LINE_BREAK)
    } else {
        text.to_owned()
    };
    if one.chars().count() <= 300 {
        one
    } else {
        format!("{}…", one.chars().take(299).collect::<String>())
    }
}

/// The check log's file, taken once (a test can't move this run's log).
pub(crate) fn log_path() -> Option<&'static Path> {
    static LOG: OnceLock<Option<PathBuf>> = OnceLock::new();
    LOG.get_or_init(|| {
        std::env::var_os("AUTOEQSTUDIO_CHECK_LOG")
            .map(|p| std::path::absolute(PathBuf::from(&p)).unwrap_or_else(|_| PathBuf::from(p)))
    })
    .as_deref()
}

/// One line in the check log (nothing when AUTOEQSTUDIO_CHECK_LOG isn't set).
pub(crate) fn log_line(record: &Value) {
    static WRITING: Mutex<()> = Mutex::new(());
    let Some(path) = log_path() else { return };
    let style = pyjson::Style {
        ensure_ascii: false,
        ..pyjson::Style::COMPACT
    };
    let line = format!("{}\n", pyjson::dumps(record, &style));
    let _one_at_a_time = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(folder) = path.parent() {
        let _ = files::make_folder(folder);
    }
    let _ = files::append(path, line.as_bytes());
}

fn record(pairs: Vec<(&str, Value)>) -> Value {
    Value::Dict(
        pairs
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect::<Dict>(),
    )
}

/// The checks of one test.
pub struct Checks {
    test: String,
    failed: Vec<(String, String)>,
    finished: bool,
    /// guard::refusals() when the checks began: a refusal numbered above it happened while they were open.
    since: u64,
}

/// The open checks: their test's name and their `since` (one entry per open Checks: a test may hold two).
static OPEN: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());
/// The tests that set the guard up (asked for the session, or for checks, which asks for it), by name.
static GUARDED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The test running on this thread noted as one that set the guard up (a thread without a name is no test's own).
pub(crate) fn note_guarded() {
    if let Some(name) = std::thread::current().name() {
        let mut guarded = GUARDED.lock().unwrap_or_else(|e| e.into_inner());
        if !guarded.iter().any(|g| g == name) {
            guarded.push(name.to_owned());
        }
    }
}

fn guarded(test: &str) -> bool {
    GUARDED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|g| g == test)
}

/// The guard's question after each refusal (kept already): whether it also stops the thread that tried. A test
/// whose checks are open says it at its end, and the write only gets its error, as Python's guard did. A test without
/// open checks (it asked only for the session, or its checks are done) has nothing to say it at its end, so its
/// write stops it there and then. Any other thread (a worker a test started) is said by the first of the checks open
/// when it happened to finish (as a rule those of the test that started it); while none is open, the worker stops
/// too, so the test that joins it fails by its panic.
pub(crate) fn stops(b: &Blocked) -> bool {
    let open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    if open.iter().any(|(test, _)| *test == b.test) {
        return false;
    }
    if guarded(&b.test) {
        return true;
    }
    // (the same test as `finish`'s: checks that began before the refusal take it)
    !open.iter().any(|(_, since)| *since < b.number)
}

/// The checks of the test running on this thread (and the session, so the write guard, made if it isn't yet).
pub fn checks() -> Checks {
    crate::session();
    let test = std::thread::current()
        .name()
        .unwrap_or("(no test)")
        .to_owned();
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let since = guard::refusals();
    open.push((test.clone(), since));
    drop(open);
    Checks {
        test,
        failed: Vec::new(),
        finished: false,
        since,
    }
}

/// The end of a test binary whose tests all passed (the C runtime runs it as the program ends; a binary with a failed
/// test ends without it): a refusal no test said (a worker's, its error or stop swallowed while no test's checks were
/// open) is said now, in the check log too, and the binary fails.
fn say_what_is_left() {
    let left = guard::take_blocked_if(|_| true);
    if left.is_empty() {
        return;
    }
    for b in &left {
        log_line(&record(vec![
            ("event", Value::from("guard")),
            ("test", Value::from(b.test.as_str())),
            ("what", Value::from(b.what.as_str())),
        ]));
    }
    eprintln!(
        "test guard: the guard refused writes that no test said, so this test binary fails:\n{}",
        left.iter()
            .map(|b| format!("{}: {}", b.test, b.what))
            .collect::<Vec<_>>()
            .join("\n")
    );
    // SAFETY: _exit ends the process at once (exit's own list is running already: exit can't be called again).
    unsafe { _exit(101) }
}

// The C runtime's list of what runs as a program ends (Rust has none of its own), and its quick end.
unsafe extern "C" {
    fn atexit(run: extern "C" fn()) -> i32;
    fn _exit(code: i32) -> !;
}

extern "C" fn at_the_end() {
    say_what_is_left();
}

/// `say_what_is_left` run as the test binary ends (once: the session asks for it as it is made).
pub(crate) fn say_what_is_left_at_the_end() {
    // SAFETY: atexit takes a function with no arguments that lives as long as the program, which a fn item does.
    unsafe { atexit(at_the_end) };
}

impl Checks {
    /// The self-test's check(): prints "ok   name" or "FAIL name  (detail)", keeps a failed name, and logs it. The
    /// detail is written out only when the check fails.
    pub fn check(&mut self, name: &str, ok: bool, detail: &dyn Debug) -> bool {
        let detail = if ok {
            String::new()
        } else {
            short(&format!("{detail:?}"))
        };
        if ok {
            println!("ok   {name}");
        } else {
            println!("FAIL {name}  ({detail})");
            self.failed.push((name.to_owned(), detail.clone()));
        }
        log_line(&record(vec![
            ("event", Value::from("check")),
            ("test", Value::from(self.test.as_str())),
            ("name", Value::from(name)),
            ("ok", Value::Bool(ok)),
            ("detail", Value::from(detail)),
        ]));
        ok
    }

    /// Checks that can't run here (no text reader, no desktop, no installer tool): each name logged as skipped, with
    /// the reason. The test then returns (Rust's tests can't mark themselves skipped: the log says it).
    pub fn skipped(&mut self, reason: &str, names: &[&str]) {
        for name in names {
            println!("skip {name}  ({reason})");
            log_line(&record(vec![
                ("event", Value::from("check")),
                ("test", Value::from(self.test.as_str())),
                ("name", Value::from(*name)),
                ("ok", Value::Null),
                ("skipped", Value::Bool(true)),
                ("detail", Value::from(short(reason))),
            ]));
        }
    }

    /// The failed checks so far: (name, detail).
    pub fn failed(&self) -> &[(String, String)] {
        &self.failed
    }

    /// These checks no longer open (once): a refusal after this is no longer theirs to say.
    fn close(&mut self) {
        if !self.finished {
            let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(i) = open
                .iter()
                .position(|(t, s)| *t == self.test && *s == self.since)
            {
                open.remove(i);
            }
        }
        self.finished = true;
    }

    /// The test's end: Err with every failed check and everything the write guard refused for this test (the
    /// refusals are taken, so they are said once). A refusal kept under the name of a thread that is no test's (a
    /// worker a test started: no name, or its own) goes to the first test to finish of those whose checks were open
    /// when it happened: as a rule the one that started the worker, at worst one running beside it. (A test's own
    /// refusals are its own to say: by its checks, or by its stop when it had none open.)
    pub fn finish(&mut self) -> Result<(), String> {
        self.close();
        let mut said = Vec::new();
        if !self.failed.is_empty() {
            said.push(format!(
                "check(s) failed:\n{}",
                self.failed
                    .iter()
                    .map(|(n, d)| format!("FAIL {n}  ({d})"))
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
        }
        let blocked = guard::take_blocked_if(|b| {
            b.test == self.test || (!guarded(&b.test) && b.number > self.since)
        });
        if !blocked.is_empty() {
            said.push(format!(
                "The test guard blocked what a test must never do:\n{}",
                blocked
                    .iter()
                    .map(|b| format!("{}: {}", b.test, b.what))
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
        }
        if said.is_empty() {
            Ok(())
        } else {
            Err(said.join("\n"))
        }
    }

    /// The test's end: it fails here, listing every failed check and every refusal of the guard.
    pub fn done(mut self) {
        if let Err(text) = self.finish() {
            panic!("{text}");
        }
    }
}

impl Drop for Checks {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        if std::thread::panicking() {
            // (the test fails by its panic: the checks only close, so they no longer count as open)
            self.close();
        } else if let Err(text) = self.finish() {
            panic!("{text}");
        }
    }
}
