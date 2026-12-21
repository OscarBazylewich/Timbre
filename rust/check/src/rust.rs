//! The Rust parts: fmt, the build of the tests, clippy, and each test program's run. Each gives its command and reads
//! what the program wrote into a part's result.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::report::{self, CheckLog, PartResult, exit_code_text, shown};
use crate::workspace::{Workspace, relative};

/// cargo in the project's rust folder (where rust-toolchain.toml picks the Rust), its build never told to accept
/// unstable options (only the test programs' runs are: see test_command).
pub fn cargo(root: &Path, args: &[&str]) -> Command {
    let mut c = Command::new("cargo");
    c.args(args).current_dir(root.join("rust")).env_remove("RUSTC_BOOTSTRAP").env("CARGO_TERM_COLOR", "never");
    c
}

/// rustfmt's check of every crate, listing the files it would lay out differently.
pub fn fmt_command(root: &Path) -> Command {
    cargo(root, &["fmt", "--all", "--", "--check", "-l"])
}

/// The tests of these crates (every crate when None) built once, in cargo's test profile (what cargo test builds,
/// so a later cargo test builds nothing again), going on past a crate that doesn't build.
pub fn build_command(root: &Path, crates: Option<&[String]>) -> Command {
    let mut c = cargo(root, &["build", "--tests", "--profile", "test", "--keep-going", "--message-format=json"]);
    match crates {
        None => {
            c.arg("--workspace");
        }
        Some(names) => {
            for n in names {
                c.args(["-p", n]);
            }
        }
    }
    c
}

/// clippy over every crate and target, each warning an error.
pub fn clippy_command(root: &Path) -> Command {
    cargo(
        root,
        &["clippy", "--workspace", "--all-targets", "--keep-going", "--message-format=json", "--", "-D", "warnings"],
    )
}

/// A test program run by Rust's own test runner, saying each test's start, end and time as JSON lines (its unstable
/// output form, allowed by RUSTC_BOOTSTRAP for this run only: the Rust is pinned, so the form can't change under
/// it). `only`: only these tests, ignored ones (marked #[ignore = "slow: …"] or "bench: …").
pub fn test_command(exe: &Path, crate_dir: &Path, name: &str, only: Option<&[String]>) -> Command {
    let mut c = Command::new(exe);
    c.args(["-Z", "unstable-options", "--format", "json", "--report-time"])
        .current_dir(crate_dir)
        .env("RUSTC_BOOTSTRAP", "1")
        .env("CARGO_MANIFEST_DIR", crate_dir)
        .env("CARGO_PKG_NAME", name);
    if let Some(tests) = only {
        c.args(["--ignored", "--exact"]).args(tests);
    }
    c
}

/// A test program's list of its tests, each with its #[ignore] reason, as JSON lines (Rust's test runner, as
/// test_command runs it): no test runs.
pub fn list_command(exe: &Path, crate_dir: &Path, name: &str) -> Command {
    let mut c = Command::new(exe);
    c.args(["-Z", "unstable-options", "--format", "json", "--list"])
        .current_dir(crate_dir)
        .env("RUSTC_BOOTSTRAP", "1")
        .env("CARGO_MANIFEST_DIR", crate_dir)
        .env("CARGO_PKG_NAME", name);
    c
}

/// The bench tests of a test program's list (list_command's lines), by name.
pub fn listed_bench(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|m| m.get("event").and_then(Value::as_str) == Some("discovered"))
        .filter(|m| m.get("ignore").and_then(Value::as_bool) == Some(true))
        .filter(|m| m.get("ignore_message").and_then(Value::as_str).is_some_and(is_bench))
        .filter_map(|m| m.get("name").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

/// A test program with its own main (harness = false) run as cargo test runs it: with no options, since it has no
/// Rust test runner to read them.
pub fn own_main_command(exe: &Path, crate_dir: &Path, name: &str) -> Command {
    let mut c = Command::new(exe);
    c.current_dir(crate_dir).env("CARGO_MANIFEST_DIR", crate_dir).env("CARGO_PKG_NAME", name);
    c
}

/// The test programs of a crate that have their own main: the targets its Cargo.toml gives `harness = false`, as
/// (kind, name). Neither cargo metadata nor the build's messages say which they are, so the manifest is read: its
/// [lib] table and its [[bin]], [[test]], [[bench]] and [[example]] entries, one key a line (an entry written as an
/// inline table isn't seen). A [lib] without a name has the package's, with "_" for "-".
pub fn own_main_targets(manifest: &str, package: &str) -> Vec<(String, String)> {
    // (the target table being read: its kind, its name, and whether it says harness = false)
    type Table = (&'static str, Option<String>, bool);
    fn close(table: Option<Table>, package: &str, found: &mut Vec<(String, String)>) {
        let Some((kind, name, true)) = table else { return };
        let name = match name {
            Some(n) => n,
            None if kind == "lib" => package.replace('-', "_"),
            None => return,
        };
        found.push((kind.to_owned(), name));
    }
    let mut found = Vec::new();
    let mut table: Option<Table> = None;
    for raw in manifest.lines() {
        let line = without_comment(raw).trim();
        if line.starts_with('[') {
            close(table.take(), package, &mut found);
            let header = line.trim_start_matches('[').trim_end_matches(']').trim();
            table = match (line.starts_with("[["), header) {
                (false, "lib") => Some(("lib", None, false)),
                (true, "bin") => Some(("bin", None, false)),
                (true, "test") => Some(("test", None, false)),
                (true, "bench") => Some(("bench", None, false)),
                (true, "example") => Some(("example", None, false)),
                _ => None,
            };
            continue;
        }
        let (Some((_, name, off)), Some((key, value))) = (table.as_mut(), line.split_once('=')) else { continue };
        match key.trim() {
            "name" => *name = Some(value.trim().trim_matches(['"', '\'']).to_owned()),
            "harness" => *off = value.trim() == "false",
            _ => {}
        }
    }
    close(table, package, &mut found);
    found
}

/// A line of TOML without its comment (a "#" outside a quoted string).
fn without_comment(line: &str) -> &str {
    let mut quote = None;
    for (i, c) in line.char_indices() {
        match quote {
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '#' => return &line[..i],
            Some(q) if c == q => quote = None,
            _ => {}
        }
    }
    line
}

/// The kind a manifest's table gives a target, from the kind in cargo's messages (a library's is its crate types:
/// "lib", "rlib", "cdylib"…).
pub fn table_kind(kind: &str) -> &str {
    match kind {
        "bin" | "test" | "bench" | "example" => kind,
        _ => "lib",
    }
}

/// A crate's doc examples run (cargo test --doc; its plain output: the examples are built by rustdoc, which the
/// option for JSON lines would build again).
pub fn doc_command(root: &Path, krate: &str) -> Command {
    cargo(root, &["test", "--doc", "-p", krate])
}

/// Whether a crate's code has doc examples that rustdoc runs: a ``` fence in a /// or //! comment with no word after
/// it, or only rustdoc's own (rust, should_panic, no_run, compile_fail, edition…); ```text and the like are words.
pub fn has_doc_examples(src: &Path) -> bool {
    const RUSTDOC: &[&str] = &["rust", "should_panic", "no_run", "compile_fail", "test_harness", "standalone_crate"];
    let tested = |info: &str| {
        let words: Vec<&str> = info.split([',', ' ']).map(str::trim).filter(|w| !w.is_empty()).collect();
        words.iter().all(|w| RUSTDOC.contains(w) || w.starts_with("edition"))
    };
    let mut todo = vec![src.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap_or_default()).into_owned();
                let mut inside = false;
                for line in text.lines().map(str::trim_start) {
                    let Some(doc) = line.strip_prefix("///").or_else(|| line.strip_prefix("//!")) else { continue };
                    if let Some(info) = doc.trim_start().strip_prefix("```") {
                        if !inside && tested(info) {
                            return true;
                        }
                        inside = !inside;
                    }
                }
            }
        }
    }
    false
}

/// A doc examples' run from cargo test --doc's plain output: "test <name> ... ok" (FAILED, ignored) lines, each
/// failure's output under "---- <name> stdout ----", and "test result:" at the end.
pub fn read_doc_run(stdout: &str) -> TestRun {
    let mut run = TestRun::default();
    let mut said: BTreeMap<String, String> = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in stdout.lines() {
        if let Some(name) = line.strip_prefix("---- ").and_then(|l| l.strip_suffix(" stdout ----")) {
            current = Some(name.to_owned());
            continue;
        }
        if line == "failures:" {
            current = None;
        } else if let Some(name) = &current {
            let text = said.entry(name.clone()).or_default();
            text.push_str(line);
            text.push('\n');
            continue;
        }
        if line.starts_with("test result: ") {
            run.finished = true;
        } else if let Some((name, result)) = line.strip_prefix("test ").and_then(|l| l.rsplit_once(" ... ")) {
            run.started.push(name.to_owned());
            match result.trim() {
                "ok" => run.passed.push((name.to_owned(), 0.0)),
                "FAILED" => run.failed.push((name.to_owned(), 0.0, String::new())),
                r if r.starts_with("ignored") => run.ignored.push((name.to_owned(), String::new())),
                _ => {}
            }
        }
    }
    for (name, _, text) in &mut run.failed {
        *text = said.remove(name.as_str()).unwrap_or_default();
    }
    run
}

// ---------------------------------------------------------------- fmt

/// fmt's result from its output: a FAIL line for each file it would lay out differently.
pub fn fmt_result(code: Option<i32>, stdout: &str, stderr: &str, root: &Path) -> PartResult {
    let mut r = PartResult::new(crate::chooser::FMT);
    let files: Vec<&str> = stdout.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    for f in &files {
        r.fail(&format!("{} isn't laid out as rustfmt.toml says (cargo fmt lays it out)", shown(Path::new(f), root)));
    }
    if code != Some(0) && files.is_empty() {
        r.fail(&format!(
            "rustfmt couldn't check the files (exit code {}): {}",
            exit_code_text(code),
            first_error(stderr)
        ));
    }
    r.what = Some("every Rust file laid out as rustfmt.toml says".to_owned());
    r
}

/// The first line of an error in a program's error output (or its last line).
fn first_error(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.iter().find(|l| l.starts_with("error")).or(lines.last()).map(|l| (*l).to_owned()).unwrap_or_default()
}

// ---------------------------------------------------------------- cargo's messages (the build, clippy)

/// What cargo said as JSON lines: the compiler's errors and warnings (each once), the test programs built (by
/// crate), whether the build finished well.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CargoSaid {
    /// (level, "rust\…\file.rs:12: message (code)").
    pub messages: Vec<(String, String)>,
    /// crate → its test programs: (target's name, its kind, the program).
    pub programs: BTreeMap<String, Vec<(String, String, PathBuf)>>,
    pub finished_well: Option<bool>,
}

pub fn read_cargo(stdout: &str, ws: &Workspace, root: &Path) -> CargoSaid {
    let mut said = CargoSaid::default();
    for line in stdout.lines() {
        let Ok(m) = serde_json::from_str::<Value>(line) else { continue };
        match m.get("reason").and_then(Value::as_str) {
            Some("compiler-message") => {
                let Some(msg) = m.get("message") else { continue };
                let level = msg.get("level").and_then(Value::as_str).unwrap_or("").to_owned();
                if level != "error" && level != "warning" {
                    continue;
                }
                let mut text = msg.get("message").and_then(Value::as_str).unwrap_or("").to_owned();
                // (a linker's failure says why only in its notes: "LINK : fatal error LNK1104: cannot open file …")
                let rendered = msg.get("rendered").and_then(Value::as_str).unwrap_or("");
                for fatal in rendered.lines().filter(|l| l.contains("fatal error")) {
                    text.push_str(&format!("; {}", fatal.trim().trim_start_matches("= note:").trim()));
                }
                // (a summary such as "aborting due to 2 previous errors" has no place of its own)
                let Some(span) = msg
                    .get("spans")
                    .and_then(Value::as_array)
                    .and_then(|s| s.iter().find(|s| s.get("is_primary").and_then(Value::as_bool) == Some(true)))
                else {
                    if level == "error" && !text.starts_with("aborting due to") {
                        let line = (level, text);
                        if !said.messages.contains(&line) {
                            said.messages.push(line);
                        }
                    }
                    continue;
                };
                let file = span.get("file_name").and_then(Value::as_str).unwrap_or("");
                let at = span.get("line_start").and_then(Value::as_u64).unwrap_or(0);
                let place = shown(&root.join("rust").join(file), root);
                let code = msg.pointer("/code/code").and_then(Value::as_str);
                let words = match code {
                    Some(c) => format!("{place}:{at}: {text} ({c})"),
                    None => format!("{place}:{at}: {text}"),
                };
                let line = (level, words);
                if !said.messages.contains(&line) {
                    said.messages.push(line);
                }
            }
            Some("compiler-artifact") => {
                let test = m.pointer("/profile/test").and_then(Value::as_bool) == Some(true);
                let (Some(exe), Some(manifest)) =
                    (m.get("executable").and_then(Value::as_str), m.get("manifest_path").and_then(Value::as_str))
                else {
                    continue;
                };
                if !test {
                    continue;
                }
                let dir = Path::new(manifest).parent().unwrap_or(Path::new(""));
                let Some(krate) =
                    relative(dir, root).and_then(|rel| ws.crates.iter().find(|c| c.rel.eq_ignore_ascii_case(&rel)))
                else {
                    continue;
                };
                let target = m.pointer("/target/name").and_then(Value::as_str).unwrap_or("").to_owned();
                let kind = m.pointer("/target/kind/0").and_then(Value::as_str).unwrap_or("").to_owned();
                said.programs.entry(krate.name.clone()).or_default().push((target, kind, PathBuf::from(exe)));
            }
            Some("build-finished") => said.finished_well = m.get("success").and_then(Value::as_bool),
            _ => {}
        }
    }
    said
}

/// The build's result: a FAIL line for each error of the compiler (each once), or for a build that stopped without
/// saying why in a message.
pub fn build_result(code: Option<i32>, said: &CargoSaid, stderr: &str, crates: usize) -> PartResult {
    let mut r = PartResult::new(crate::chooser::BUILD);
    for (level, text) in &said.messages {
        if level == "error" {
            r.fail(text);
        }
    }
    if r.fails.is_empty() && (code != Some(0) || said.finished_well == Some(false)) {
        r.fail(&format!("cargo stopped (exit code {}): {}", exit_code_text(code), first_error(stderr)));
    }
    r.what = Some(format!("the tests of {} built", report::plural(crates, "crate")));
    r
}

/// clippy's result: a FAIL line for each warning or error (each once).
pub fn clippy_result(code: Option<i32>, said: &CargoSaid, stderr: &str) -> PartResult {
    let mut r = PartResult::new(crate::chooser::CLIPPY);
    for (_, text) in &said.messages {
        r.fail(text);
    }
    if r.fails.is_empty() && (code != Some(0) || said.finished_well == Some(false)) {
        r.fail(&format!("cargo clippy stopped (exit code {}): {}", exit_code_text(code), first_error(stderr)));
    }
    r.what = Some("no warnings".to_owned());
    r
}

// ---------------------------------------------------------------- a test program's run

/// What Rust's test runner said about one test program's run (its JSON lines).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TestRun {
    /// Every test started (ignored ones too), in order.
    pub started: Vec<String>,
    /// (test, seconds).
    pub passed: Vec<(String, f64)>,
    /// (test, seconds, what it printed: its panic's words among them).
    pub failed: Vec<(String, f64, String)>,
    /// (test, the reason of its #[ignore]).
    pub ignored: Vec<(String, String)>,
    /// The run's last line came (the program wasn't ended before it).
    pub finished: bool,
}

impl TestRun {
    /// The tests that started and never ended.
    pub fn unfinished(&self) -> Vec<&str> {
        let ended: std::collections::BTreeSet<&str> = (self.passed.iter().map(|(t, _)| t.as_str()))
            .chain(self.failed.iter().map(|(t, _, _)| t.as_str()))
            .chain(self.ignored.iter().map(|(t, _)| t.as_str()))
            .collect();
        self.started.iter().map(String::as_str).filter(|t| !ended.contains(t)).collect()
    }

    /// The tests ignored as slow (#[ignore = "slow…"]); the others are started by other tests, or are bench tests.
    pub fn slow(&self) -> Vec<String> {
        self.ignored.iter().filter(|(_, why)| is_slow(why)).map(|(t, _)| t.clone()).collect()
    }

    /// The tests ignored as bench tests (#[ignore = "bench…"]), which only --bench runs.
    pub fn bench(&self) -> Vec<String> {
        self.ignored.iter().filter(|(_, why)| is_bench(why)).map(|(t, _)| t.clone()).collect()
    }
}

/// Whether an #[ignore] reason marks a slow test (it starts with "slow").
pub fn is_slow(reason: &str) -> bool {
    reason.trim_start().to_lowercase().starts_with("slow")
}

/// Whether an #[ignore] reason marks a bench test, a measurement run on demand (it starts with "bench").
pub fn is_bench(reason: &str) -> bool {
    reason.trim_start().to_lowercase().starts_with("bench")
}

pub fn read_test_run(stdout: &str) -> TestRun {
    let mut run = TestRun::default();
    for line in stdout.lines() {
        // (a line a test printed itself, from a thread the runner doesn't capture, isn't JSON: left out)
        let Ok(m) = serde_json::from_str::<Value>(line) else { continue };
        let kind = m.get("type").and_then(Value::as_str);
        let event = m.get("event").and_then(Value::as_str);
        let name = || m.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
        let time = m.get("exec_time").and_then(Value::as_f64).unwrap_or(0.0);
        match (kind, event) {
            (Some("test"), Some("started")) => run.started.push(name()),
            (Some("test"), Some("ok")) => run.passed.push((name(), time)),
            (Some("test"), Some("failed")) => {
                run.failed.push((name(), time, m.get("stdout").and_then(Value::as_str).unwrap_or("").to_owned()));
            }
            (Some("test"), Some("ignored")) => {
                run.ignored.push((name(), m.get("message").and_then(Value::as_str).unwrap_or("").to_owned()));
            }
            (Some("suite"), Some("ok" | "failed")) => run.finished = true,
            _ => {}
        }
    }
    run
}

/// What a failed test said when it panicked (one line): the words after "panicked at <place>:", up to Rust's note on
/// backtraces; else its last lines.
pub fn panic_words(stdout: &str) -> String {
    let lines: Vec<&str> = stdout.lines().collect();
    if let Some(at) = lines.iter().rposition(|l| l.starts_with("thread '") && l.contains("panicked at")) {
        let words: Vec<&str> = lines[at + 1..]
            .iter()
            .take_while(|l| !l.starts_with("note: run with `RUST_BACKTRACE") && !l.starts_with("stack backtrace:"))
            .copied()
            .collect();
        if !words.is_empty() {
            return words.join("\n");
        }
        return lines[at].to_owned();
    }
    let tail: Vec<&str> = lines.iter().rev().filter(|l| !l.trim().is_empty()).take(3).copied().collect();
    tail.into_iter().rev().collect::<Vec<_>>().join("\n")
}

/// How a test program ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ended {
    pub code: Option<i32>,
    /// It ran past --timeout and was ended (with this limit in seconds).
    pub timed_out: Option<f64>,
    /// Processes its tests started that still ran after it ended (ended with its job).
    pub left_running: u32,
    /// Where its output is, for the FAIL lines.
    pub output: String,
}

/// One test program's result, as a piece of its crate's part: counts, every check's line, a FAIL line for each
/// failed check (naming its test), for each failed test that no failed check explains, for each refusal of the test
/// guard, and for a program that ended early or badly.
pub fn tests_result(krate: &str, run: &TestRun, log: &CheckLog, ended: &Ended, quick: bool) -> PartResult {
    let mut r = PartResult::new(krate);
    let failed_checks = report::add_checks(&mut r, log);
    r.tests = run.passed.len() + run.failed.len();
    for (test, seconds) in &run.passed {
        r.times.push((format!("{krate} {test}"), *seconds));
    }
    for (test, seconds, said) in &run.failed {
        r.times.push((format!("{krate} {test}"), *seconds));
        let words = panic_words(said);
        // (testkit's end of a test: "check(s) failed:" and its FAIL lines, then what the guard refused)
        let guard = words.find("The test guard blocked what a test must never do:").map(|at| words[at..].to_owned());
        if words.starts_with("check(s) failed:") && failed_checks.contains(test) {
            if let Some(g) = guard {
                r.fail(&format!("{g}  [{test}]"));
            }
            continue;
        }
        match guard {
            Some(g) => r.fail(&format!("{g}  [{test}]")),
            None => r.fail(&format!("the test failed: {}  [{test}]", testkit::short(&words))),
        }
    }
    if quick {
        r.left_out = run.slow().len();
    }
    // (none in a run of the bench tests themselves: there they aren't ignored)
    r.bench_left_out = run.bench().len();
    let unfinished = run.unfinished();
    let still =
        if unfinished.is_empty() { String::new() } else { format!("still running: {}; ", unfinished.join(", ")) };
    if let Some(limit) = ended.timed_out {
        r.fail(&format!(
            "still running after {} (--timeout), so it was ended with everything it started ({still}see {})",
            report::duration(limit),
            ended.output
        ));
    } else if !unfinished.is_empty() || !run.finished {
        r.fail(&format!(
            "the test program ended without finishing (exit code {}; {still}see {})",
            exit_code_text(ended.code),
            ended.output
        ));
    } else if ended.code != Some(0) && r.fails.is_empty() {
        r.fail(&format!(
            "the test program ended badly after its last test (exit code {}; see {})",
            exit_code_text(ended.code),
            ended.output
        ));
    }
    if ended.left_running > 0 {
        r.notes.push(left_running_note(krate, ended.left_running));
    }
    r
}

fn left_running_note(krate: &str, left_running: u32) -> String {
    let were = if left_running == 1 { "was" } else { "were" };
    format!(
        "note {krate}: {} its tests started {were} still running when they ended (ended now, with the part's job \
         object)",
        report::plural(left_running as usize, "process")
    )
}

/// A test program with its own main (harness = false), judged as cargo test judges it, by its exit code: one test,
/// named after the program, that passed with 0, else a FAIL line with the exit code and what it said (`output`: its
/// panic's words, or its last lines); and its plain-words checks, as any test program's (a failure that testkit's
/// failed checks explain is said by their FAIL lines).
pub fn own_main_result(
    krate: &str,
    target: &str,
    log: &CheckLog,
    ended: &Ended,
    output: &str,
    seconds: f64,
) -> PartResult {
    let mut r = PartResult::new(krate);
    // (testkit names a check's test after its thread: here "main", which the program's name says better)
    let mut log = log.clone();
    for test in log.checks.iter_mut().map(|c| &mut c.test).chain(log.guards.iter_mut().map(|(t, _)| t)) {
        if test == "main" {
            *test = target.to_owned();
        }
    }
    let failed_checks = report::add_checks(&mut r, &log);
    if let Some(limit) = ended.timed_out {
        r.fail(&format!(
            "still running after {} (--timeout), so it was ended with everything it started (still running: \
             {target}; see {})",
            report::duration(limit),
            ended.output
        ));
    } else {
        r.tests = 1;
        r.times.push((format!("{krate} {target}"), seconds));
        let words = panic_words(output);
        if ended.code != Some(0) {
            if words.starts_with("check(s) failed:") && !failed_checks.is_empty() {
                if let Some(at) = words.find("The test guard blocked what a test must never do:") {
                    r.fail(&format!("{}  [{target}]", &words[at..]));
                }
            } else {
                // (its output's place before its words: a FAIL line is cut at 300 characters)
                let said =
                    if words.trim().is_empty() { String::new() } else { format!(": {}", testkit::short(&words)) };
                r.fail(&format!(
                    "{target}, a test program with its own main, ended with exit code {} (see {}){said}",
                    exit_code_text(ended.code),
                    ended.output
                ));
            }
        }
    }
    if ended.left_running > 0 {
        r.notes.push(left_running_note(krate, ended.left_running));
    }
    r
}
