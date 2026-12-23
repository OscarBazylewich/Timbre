//! The page's parts, each through its script in web\package.json (npm run <script>, from web\):
//! - svelte-check ("check"): the page's type checks; the runner adds --output machine to read what it found;
//! - page ("test"): the page's tests in jsdom (Vitest); the runner adds Vitest's JSON report, and for a --since run
//!   --changed <ref>, so that Vitest runs only the tests that the changed files touch (it follows the imports);
//! - layout ("test:layout"): the layout tests in Edge (Vitest's browser group), the same way; slow;
//! - speed ("test:speed"): the layout tests that measure how long something takes (tests\layout\**\*-speed.test.ts),
//!   the same way, with nothing beside them; slow;
//! - e2e ("e2e"): the end-to-end tests of the app (S1's driver, G5's script); slow. The program the e2e tests start
//!   is the e2e script's to find or build; the runner runs its build first by itself (tests\e2e\build.mts), so that
//!   the tests then find it built and run with nothing beside them.
//!
//! The page and e2e scripts get AUTOEQSTUDIO_CHECK_LOG, so tests that log plain-words checks (as testkit does) have
//! them counted and named.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::chooser::{E2E, LAYOUT, PAGE, PAGE_SPEED, SVELTE_CHECK};
use crate::report::{self, CheckLog, PartResult, exit_code_text, shown};
use crate::workspace::Page;

/// The script each page part runs.
pub fn script(part: &str) -> &'static str {
    match part {
        SVELTE_CHECK => "check",
        PAGE => "test",
        LAYOUT => "test:layout",
        PAGE_SPEED => "test:speed",
        _ => "e2e",
    }
}

/// Why a page part can't run here (None: it can): the page isn't made yet, its script isn't there, its packages
/// aren't installed. A part that isn't made yet is skipped; packages not installed is a failure.
pub enum NotReady {
    Skip(String),
    Fail(String),
}

pub fn not_ready(page: &Page, part: &str) -> Option<NotReady> {
    if !page.made {
        return Some(NotReady::Skip("the page isn't made yet (no web\\package.json)".to_owned()));
    }
    if let Some(problem) = &page.problem {
        return Some(NotReady::Fail(problem.clone()));
    }
    if !page.scripts.contains(script(part)) {
        let why = if part == E2E {
            "the e2e tests aren't made yet (no \"e2e\" script in web\\package.json)".to_owned()
        } else {
            format!("web\\package.json has no \"{}\" script yet", script(part))
        };
        return Some(NotReady::Skip(why));
    }
    if !page.installed {
        return Some(NotReady::Fail(
            "the page's packages aren't installed (no web\\node_modules): run npm ci in the web folder".to_owned(),
        ));
    }
    None
}

/// npm running one of the page's scripts, from web\, with `extra` after "--" (npm hands them to the script).
pub fn npm_command(page: &Page, part: &str, extra: &[String]) -> Command {
    // (npm is a .cmd on Windows: Rust starts it through cmd, and refuses an argument that cmd would misread)
    let mut c = Command::new("npm.cmd");
    c.args(["run", script(part)]).current_dir(&page.dir).env_remove("RUSTC_BOOTSTRAP");
    if !extra.is_empty() {
        c.arg("--").args(extra);
    }
    c
}

/// The script that builds the test build for the e2e tests.
const E2E_BUILD: &str = "tests/e2e/build.mts";

pub fn has_e2e_build(page: &Page) -> bool {
    page.dir.join(E2E_BUILD).is_file()
}

pub fn e2e_build_command(page: &Page) -> Command {
    let mut c = Command::new("node");
    c.arg(E2E_BUILD).current_dir(&page.dir).env_remove("RUSTC_BOOTSTRAP");
    c
}

/// What the runner adds to a part's script: svelte-check's machine output; Vitest's JSON report into `report`, and
/// for a --since run only the tests the changes touch.
pub fn extra_args(part: &str, report: &Path, since: Option<&str>) -> Vec<String> {
    match part {
        SVELTE_CHECK => vec!["--output".to_owned(), "machine".to_owned()],
        PAGE | LAYOUT | PAGE_SPEED => {
            let mut a = vec![
                "--reporter=default".to_owned(),
                "--reporter=json".to_owned(),
                format!("--outputFile.json={}", report.display()),
            ];
            if let Some(reference) = since {
                // (its cache left alone: what such a run writes there makes the next whole run refuse the fixtures read
                // as text, "Denied ID ... ?raw")
                a.push("--fsModuleCache=false".to_owned());
                a.extend(["--changed".to_owned(), reference.to_owned(), "--passWithNoTests".to_owned()]);
            }
            a
        }
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- svelte-check

/// svelte-check's result from its machine output (`<time> ERROR "<file>" <line>:<column> "<message>"`, and
/// `COMPLETED <n> FILES <e> ERRORS <w> WARNINGS …`): a FAIL line for each error; the warnings counted (their lines
/// with --all), or each a FAIL line of its own when they alone failed it (the script's --fail-on-warnings).
pub fn svelte_check_result(code: Option<i32>, stdout: &str, web: &Path, root: &Path, output: &str) -> PartResult {
    let mut r = PartResult::new(SVELTE_CHECK);
    let mut files = None;
    let mut warnings: Vec<String> = Vec::new();
    for line in stdout.lines() {
        let mut words = line.splitn(3, ' ');
        let (Some(_time), Some(kind), Some(rest)) = (words.next(), words.next(), words.next()) else { continue };
        match kind {
            "ERROR" | "WARNING" => {
                let mut stream = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
                let file = stream.next().and_then(Result::ok).and_then(|v| v.as_str().map(str::to_owned));
                let after = &rest[stream.byte_offset()..];
                let (place, message_text) = after.trim_start().split_once(' ').unwrap_or(("", ""));
                let message: String = serde_json::from_str(message_text.trim()).unwrap_or_default();
                let line_no = place.split(':').next().unwrap_or("");
                let at = match file {
                    Some(f) => format!("{}:{line_no}", shown(&web.join(f), root)),
                    None => String::new(),
                };
                let said = format!("{at}: {}", testkit::short(&message));
                if kind == "ERROR" {
                    r.fail(&said);
                    r.check_lines.push(format!("FAIL {said}"));
                } else {
                    r.check_lines.push(format!("warning {said}"));
                    warnings.push(said);
                }
            }
            "COMPLETED" => {
                files = rest.split(' ').next().and_then(|n| n.parse::<usize>().ok());
            }
            _ => {}
        }
    }
    if r.fails.is_empty() && code != Some(0) {
        // (svelte-check ends with its COMPLETED line, then exits with 1 when --fail-on-warnings counted a warning: those
        // warnings are what failed; one that ended without that line stopped)
        if files.is_some() && !warnings.is_empty() {
            for said in &warnings {
                r.fail(said);
            }
        } else {
            let last = stdout.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
            r.fail(&format!("it stopped (exit code {}): {last}; see {output}", exit_code_text(code)));
        }
    }
    let warned =
        if warnings.is_empty() { String::new() } else { format!(", {}", report::plural(warnings.len(), "warning")) };
    r.what = Some(match files {
        Some(n) => format!("no errors in {}{warned}", report::plural(n, "file")),
        None => format!("no errors{warned}"),
    });
    r
}

// ---------------------------------------------------------------- Vitest

/// The result of the page's tests (or its layout or speed tests) from Vitest's JSON report: a FAIL line for each failed test
/// and each test file that couldn't run, a skip line for each test marked to skip or as to do; and the plain-words
/// checks of the check log. `report` is None when Vitest wrote none: with `changed`, no test was touched.
pub fn vitest_result(
    part: &str,
    code: Option<i32>,
    report: Option<&Value>,
    log: &CheckLog,
    changed: bool,
    web: &Path,
    output: &str,
) -> PartResult {
    let mut r = PartResult::new(part);
    report::add_checks(&mut r, log);
    let Some(json) = report else {
        if code == Some(0) && changed {
            r.nothing = Some("no page test is touched by the changes".to_owned());
        } else {
            r.fail(&format!(
                "Vitest wrote no report (exit code {}): is the \"{}\" script Vitest's? See {output}",
                exit_code_text(code),
                script(part)
            ));
        }
        return r;
    };
    let empty = Vec::new();
    for file in json.get("testResults").and_then(Value::as_array).unwrap_or(&empty) {
        let name = file.get("name").and_then(Value::as_str).unwrap_or("");
        let place = shown(Path::new(name), web);
        let tests = file.get("assertionResults").and_then(Value::as_array).unwrap_or(&empty);
        if file.get("status").and_then(Value::as_str) == Some("failed") && tests.is_empty() {
            let why = file.get("message").and_then(Value::as_str).unwrap_or("");
            r.fail(&format!("{place} couldn't run: {}", first_line(why)));
            continue;
        }
        for t in tests {
            let full = t.get("fullName").and_then(Value::as_str).unwrap_or("").to_owned();
            let seconds = t.get("duration").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
            match t.get("status").and_then(Value::as_str) {
                Some("passed") => {
                    r.tests += 1;
                    r.times.push((format!("{part} {full}"), seconds));
                }
                Some("failed") => {
                    r.tests += 1;
                    r.times.push((format!("{part} {full}"), seconds));
                    let why = t
                        .get("failureMessages")
                        .and_then(Value::as_array)
                        .and_then(|m| m.first())
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    r.fail(&format!("{full}  ({})  [{place}]", first_line(why)));
                }
                Some("todo") => r.skips.push(format!("skip {part}: {full}  (marked as to do)  [{place}]")),
                _ => r.skips.push(format!("skip {part}: {full}  (marked to skip)  [{place}]")),
            }
        }
    }
    if r.fails.is_empty() && code != Some(0) {
        r.fail(&format!(
            "Vitest says something failed (exit code {}), but its report shows no failure; see {output}",
            exit_code_text(code)
        ));
    }
    if r.tests == 0 && r.fails.is_empty() {
        r.nothing = Some(if changed {
            "no page test is touched by the changes".to_owned()
        } else {
            "it has no tests yet".to_owned()
        });
    }
    r
}

fn first_line(text: &str) -> String {
    text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_owned()
}

// ---------------------------------------------------------------- e2e

/// The e2e tests' result: their plain-words checks from the check log, counted with the tests that logged them (the
/// runner reads no other count of the e2e tests), and the script's exit code.
pub fn e2e_result(code: Option<i32>, log: &CheckLog, output: &str) -> PartResult {
    let mut r = PartResult::new(E2E);
    report::add_checks(&mut r, log);
    r.tests = log.tests().len();
    if code != Some(0) && r.fails.is_empty() {
        r.fail(&format!("the e2e tests failed (exit code {}); see {output}", exit_code_text(code)));
    }
    if r.tests == 0 && r.fails.is_empty() {
        r.what = Some("passed".to_owned());
    }
    r
}
