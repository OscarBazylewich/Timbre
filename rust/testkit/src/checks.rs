//! The plain-words checks (tests\helpers\checks.py's, for Rust). A test makes `let mut c = checks();` and calls
//! `c.check("what is true, in plain words", condition, &detail)`: each prints "ok   name" or "FAIL name  (detail)",
//! and a failed one doesn't stop the test: every check of it runs, and the test then fails listing every failed name
//! (when `c` goes, or at `c.done()`), and anything the write guard refused for this test or in a thread it started
//! (see `finish`). A check that can't run here says so with `c.skipped(reason, &[names])`: its names are logged as
//! skipped, with the reason, never missing.
//!
//! Each check keeps its Python check's name, character for character, so acceptance can be traced check by check.
//!
//! The check log: when AUTOEQSTUDIO_CHECK_LOG names a file, every check adds one JSON line to it ({"event":
//! "check", "test", "name", "ok", "detail"}; a skipped one has "ok": null and "skipped": true), and the session one
//! line with its process and folder (the runner builds its summary from these).

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use base::pyjson::{self, Dict, Value};
use base::{files, guard};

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
}

/// The tests whose checks haven't finished yet, by name (a refusal kept under another name is theirs to say).
static OPEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The checks of the test running on this thread (and the session, so the write guard, made if it isn't yet).
pub fn checks() -> Checks {
    crate::session();
    let test = std::thread::current()
        .name()
        .unwrap_or("(no test)")
        .to_owned();
    OPEN.lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(test.clone());
    Checks {
        test,
        failed: Vec::new(),
        finished: false,
    }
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

    /// The test's end: Err with every failed check and everything the write guard refused for this test (the
    /// refusals are taken, so they are said once). A refusal kept under a name no running test has (a thread a test
    /// started: no name, or a worker's own) goes to the next test to finish: as a rule the one that started the
    /// thread, at worst one running beside it, so it never passes unsaid while a test is still to finish.
    pub fn finish(&mut self) -> Result<(), String> {
        let others: Vec<String> = {
            let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
            if !self.finished
                && let Some(i) = open.iter().position(|t| *t == self.test)
            {
                open.remove(i);
            }
            open.clone()
        };
        self.finished = true;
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
        let blocked = guard::take_blocked_if(|b| b.test == self.test || !others.contains(&b.test));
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
        if !self.finished
            && !std::thread::panicking()
            && let Err(text) = self.finish()
        {
            panic!("{text}");
        }
    }
}
