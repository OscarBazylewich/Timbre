//! The summary in plain words: each part's lines (its ok line, or a FAIL line for each failure), the check log that a
//! part's tests write, and the end of a run (skips, notes, the slowest, the totals and the last line).

use std::path::Path;

use serde_json::Value;

/// One part's results, ready to be said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartResult {
    pub part: String,
    pub seconds: f64,
    pub checks: usize,
    pub tests: usize,
    /// What a part without tests found, for its ok line ("no warnings").
    pub what: Option<String>,
    /// Why a part that ran had nothing to run (an ok line all the same).
    pub nothing: Option<String>,
    /// Why the part was skipped (it isn't made yet, or what it needs failed elsewhere).
    pub skipped: Option<String>,
    /// "FAIL <part>: …" lines.
    pub fails: Vec<String>,
    /// "skip <part>: …" lines: checks that couldn't run here, with their reasons.
    pub skips: Vec<String>,
    /// "note <part>: …" lines.
    pub notes: Vec<String>,
    /// Every check's own line ("ok   name", "FAIL name  (detail)", "skip name  (reason)"), for --all.
    pub check_lines: Vec<String>,
    /// The slow tests that --quick left out.
    pub left_out: usize,
    /// The bench tests left out (every run but --bench's).
    pub bench_left_out: usize,
    /// Each test's time in seconds: ("<part> <test>", seconds).
    pub times: Vec<(String, f64)>,
}

impl PartResult {
    pub fn new(part: &str) -> PartResult {
        PartResult { part: part.to_owned(), ..PartResult::default() }
    }

    /// A part skipped, with why.
    pub fn skipped(part: &str, why: &str) -> PartResult {
        PartResult { skipped: Some(why.to_owned()), ..PartResult::new(part) }
    }

    /// A part with one FAIL line.
    pub fn failed(part: &str, what: &str) -> PartResult {
        let mut r = PartResult::new(part);
        r.fail(what);
        r
    }

    /// A FAIL line of this part: "FAIL <part>: <what>".
    pub fn fail(&mut self, what: &str) {
        let line = format!("FAIL {}: {}", self.part, testkit::short(what));
        if !self.fails.contains(&line) {
            self.fails.push(line);
        }
    }

    /// A piece of the same part (one test program of a crate) added: its counts, every line, and what it said of
    /// itself (skipped, nothing to run, what it found).
    pub fn absorb(&mut self, other: PartResult) {
        self.checks += other.checks;
        self.tests += other.tests;
        self.left_out += other.left_out;
        self.bench_left_out += other.bench_left_out;
        for line in other.fails {
            if !self.fails.contains(&line) {
                self.fails.push(line);
            }
        }
        for line in other.skips {
            if !self.skips.contains(&line) {
                self.skips.push(line);
            }
        }
        self.notes.extend(other.notes);
        self.check_lines.extend(other.check_lines);
        self.times.extend(other.times);
        self.what = self.what.take().or(other.what);
        self.skipped = self.skipped.take().or(other.skipped);
        self.nothing = self.nothing.take().or(other.nothing);
    }

    /// What is printed as the part ends: (with --all, every check's own line first, then) its FAIL lines, or its
    /// skip line, or its ok line.
    pub fn lines(&self, all: bool) -> Vec<String> {
        let mut out = if all { self.check_lines.clone() } else { Vec::new() };
        if !self.fails.is_empty() {
            out.extend(self.fails.iter().cloned());
        } else if let Some(why) = &self.skipped {
            out.push(format!("skip {}: {why}", self.part));
        } else if let Some(why) = &self.nothing {
            out.push(format!("ok   {}: nothing to run ({why})", self.part));
        } else {
            out.push(format!("ok   {}: {} ({})", self.part, self.found(), duration(self.seconds)));
        }
        out
    }

    fn found(&self) -> String {
        if let Some(what) = &self.what {
            what.clone()
        } else if self.checks > 0 {
            format!("{} in {}", plural(self.checks, "check"), plural(self.tests, "test"))
        } else {
            plural(self.tests, "test")
        }
    }

    /// Whether the part ran anything at all (a skipped part, or one with nothing to run, didn't).
    pub fn ran(&self) -> bool {
        self.skipped.is_none() && self.nothing.is_none()
    }
}

/// "1 check", "2 checks", "1 process", "2 processes".
pub fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else if word.ends_with('s') {
        format!("{n} {word}es")
    } else {
        format!("{n} {word}s")
    }
}

/// 2.3 s, or 2 min 51 s.
pub fn duration(seconds: f64) -> String {
    if seconds < 59.95 {
        format!("{seconds:.1} s")
    } else {
        let whole = seconds.round() as u64;
        format!("{} min {} s", whole / 60, whole % 60)
    }
}

/// An exit code, with Windows' own form for a crash's (3221225477 is 0xC0000005, an access violation).
pub fn exit_code_text(code: Option<i32>) -> String {
    match code {
        None => "none".to_owned(),
        Some(c) => {
            let u = c as u32;
            if u > 255 { format!("{u} (0x{u:08X})") } else { u.to_string() }
        }
    }
}

/// A path as the summary shows it: from the project's folder, with Windows' "\" (the full path when it is elsewhere).
pub fn shown(path: &Path, root: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned();
    let top = root.to_string_lossy().replace('/', "\\");
    let top = top.strip_prefix(r"\\?\").unwrap_or(&top).trim_end_matches('\\').to_owned();
    match (text.get(..top.len()), text.get(top.len()..)) {
        (Some(head), Some(rest)) if head.eq_ignore_ascii_case(&top) && rest.starts_with('\\') => rest[1..].to_owned(),
        _ => text,
    }
}

// ---------------------------------------------------------------- the check log

/// A check that a test logged: its test, its name, ok (None: skipped) and its detail (or the skip's reason).
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub test: String,
    pub name: String,
    pub ok: Option<bool>,
    pub detail: String,
}

/// What a check log holds: the checks, and the test guard's refusals that no test said ((test, what)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CheckLog {
    pub checks: Vec<Check>,
    pub guards: Vec<(String, String)>,
}

impl CheckLog {
    /// The tests that logged a check (a skipped one too), each once, in the order they first did.
    pub fn tests(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for c in &self.checks {
            if !out.contains(&c.test.as_str()) {
                out.push(&c.test);
            }
        }
        out
    }
}

fn text_of(record: &Value, key: &str) -> String {
    match record.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// A check log's lines (one JSON object each, as testkit writes them); a line that can't be read (cut short as a
/// process was ended) is left out.
pub fn read_check_log(text: &str) -> CheckLog {
    let mut log = CheckLog::default();
    for line in text.lines() {
        let Ok(record) = serde_json::from_str::<Value>(line) else { continue };
        match record.get("event").and_then(Value::as_str) {
            Some("check") => {
                let skipped = record.get("skipped").and_then(Value::as_bool).unwrap_or(false);
                let ok = if skipped { None } else { record.get("ok").and_then(Value::as_bool) };
                log.checks.push(Check {
                    test: text_of(&record, "test"),
                    name: text_of(&record, "name"),
                    ok,
                    detail: text_of(&record, "detail"),
                });
            }
            Some("guard") => log.guards.push((text_of(&record, "test"), text_of(&record, "what"))),
            _ => {}
        }
    }
    log
}

/// The check log file's checks (none when the file isn't there).
pub fn check_log_file(path: &Path) -> CheckLog {
    read_check_log(&String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()))
}

/// The checks of a log added to a part: counts, every check's line, a FAIL line for each failed check (naming its
/// test), a skip line for each skipped one, a FAIL line for each refusal of the test guard that no test said.
/// Returns the tests that had a failed check.
pub fn add_checks(res: &mut PartResult, log: &CheckLog) -> Vec<String> {
    let mut failed_tests = Vec::new();
    for c in &log.checks {
        let detail = testkit::short(&c.detail);
        match c.ok {
            None => {
                res.check_lines.push(format!("skip {}  ({detail})", c.name));
                let line = format!("skip {}: {}  ({detail})", res.part, c.name);
                if !res.skips.contains(&line) {
                    res.skips.push(line);
                }
            }
            Some(true) => {
                res.checks += 1;
                res.check_lines.push(format!("ok   {}", c.name));
            }
            Some(false) => {
                res.checks += 1;
                let with_detail = if detail.is_empty() { c.name.clone() } else { format!("{}  ({detail})", c.name) };
                res.check_lines.push(format!("FAIL {with_detail}"));
                res.fails.push(format!("FAIL {}: {with_detail}  [{}]", res.part, c.test));
                if !failed_tests.contains(&c.test) {
                    failed_tests.push(c.test.clone());
                }
            }
        }
    }
    for (test, what) in &log.guards {
        res.fail(&format!("the test guard blocked, after the last test: {what}  [{test}]"));
    }
    failed_tests
}

// ---------------------------------------------------------------- the end of a run

/// What --quick left out: slow Rust tests, and whether the page's layout tests and the e2e tests would have run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LeftOut {
    pub slow_tests: usize,
    pub layout: bool,
    pub e2e: bool,
}

impl LeftOut {
    pub fn any(&self) -> bool {
        self.slow_tests > 0 || self.layout || self.e2e
    }

    /// The note before the last line of a quick run that left something out.
    pub fn note(&self) -> String {
        let mut what = Vec::new();
        if self.slow_tests > 0 {
            what.push(plural(self.slow_tests, "slow test"));
        }
        if self.layout {
            what.push("the page's layout tests".to_owned());
        }
        if self.e2e {
            what.push("the e2e tests".to_owned());
        }
        let list = match what.len() {
            0 | 1 => what.concat(),
            n => format!("{} and {}", what[..n - 1].join(", "), what[n - 1]),
        };
        format!("note: --quick left out {list}: run without --quick before you say you're done")
    }
}

/// The note before the last line of a run that left bench tests out.
pub fn bench_note(n: usize) -> String {
    format!("note: {} left out: measurements, run on demand with --bench", plural(n, "bench test"))
}

/// The end of a run.
#[derive(Clone, Debug, Default)]
pub struct End {
    pub seconds: f64,
    pub left_out: LeftOut,
    /// The bench tests left out (they are no checks a run misses: the last line doesn't count them).
    pub bench_left_out: usize,
    /// The temporary logs folder, kept because something failed.
    pub kept_logs: Option<String>,
    /// A full run (no --since, no --only): the slowest parts and tests are said.
    pub full: bool,
}

/// How many of the slowest parts and tests a full run names.
pub const SLOWEST: usize = 5;

/// The lines after the parts' own lines, and the exit code: the skipped checks, the notes, where the kept logs are,
/// after a full run the slowest parts and tests, the totals, the bench tests and what --quick left out, and the last
/// line ("All checks passed.", "All the checks that ran passed.", "Nothing ran: no test was left to run." or "<n>
/// check(s) failed.": 1.7.17's words, which the owner reads).
pub fn end_lines(results: &[PartResult], end: &End) -> (Vec<String>, i32) {
    let mut out = Vec::new();
    for r in results {
        out.extend(r.skips.iter().cloned());
    }
    for r in results {
        out.extend(r.notes.iter().cloned());
    }
    let failed: usize = results.iter().map(|r| r.fails.len()).sum();
    if failed > 0
        && let Some(kept) = &end.kept_logs
    {
        out.push(format!(
            "The logs are kept: {kept} (each part's output, <name>.txt, and its tests' check log, <name>.jsonl)"
        ));
    }
    if end.full {
        out.extend(slowest(results));
    }
    let checks: usize = results.iter().map(|r| r.checks).sum();
    let tests: usize = results.iter().map(|r| r.tests).sum();
    out.push(format!(
        "{}, {}, {}, {}",
        plural(checks, "check"),
        plural(tests, "test"),
        plural(results.len(), "part"),
        duration(end.seconds)
    ));
    if end.bench_left_out > 0 {
        out.push(bench_note(end.bench_left_out));
    }
    if end.left_out.any() {
        out.push(end.left_out.note());
    }
    if failed > 0 {
        out.push(format!("{failed} check(s) failed."));
        return (out, 1);
    }
    let last = if !results.iter().any(PartResult::ran) {
        "Nothing ran: no test was left to run."
    } else if end.left_out.any() {
        "All the checks that ran passed."
    } else {
        "All checks passed."
    };
    out.push(last.to_owned());
    (out, 0)
}

/// "The slowest parts: …" and "The slowest tests: …" (the parts and tests that took longest, SLOWEST of each).
pub fn slowest(results: &[PartResult]) -> Vec<String> {
    let mut parts: Vec<(&str, f64)> =
        results.iter().filter(|r| r.ran()).map(|r| (r.part.as_str(), r.seconds)).collect();
    parts.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let mut tests: Vec<&(String, f64)> = results.iter().flat_map(|r| &r.times).collect();
    tests.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut out = Vec::new();
    if !parts.is_empty() {
        let named: Vec<String> = parts.iter().take(SLOWEST).map(|(p, s)| format!("{p} {}", duration(*s))).collect();
        out.push(format!("The slowest parts: {}", named.join(", ")));
    }
    if !tests.is_empty() {
        let named: Vec<String> = tests.iter().take(SLOWEST).map(|(t, s)| format!("{t} {}", duration(*s))).collect();
        out.push(format!("The slowest tests: {}", named.join(", ")));
    }
    out
}

/// Every test's time, the slowest first, one a line (times.txt in the logs folder after a full run).
pub fn times_text(results: &[PartResult]) -> String {
    let mut tests: Vec<&(String, f64)> = results.iter().flat_map(|r| &r.times).collect();
    tests.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    tests.iter().map(|(t, s)| format!("{s:9.3} s  {t}\n")).collect()
}

/// A FAIL line as GitHub's error annotation (a workflow command: "%", line breaks, and in its title ":" and ","
/// written as GitHub reads them).
pub fn annotation(part: &str, line: &str) -> String {
    let data = |s: &str| s.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A");
    let title = data(part).replace(':', "%3A").replace(',', "%2C");
    format!("::error title={title}::{}", data(line))
}
