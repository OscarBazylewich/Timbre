//! The plain-words checks and the check log (tests\infra\test_checks.py, rebuilt for Rust): names logged, a failed
//! check fails its test listing every failed name, skipped names logged with their reason, the session's line. The
//! inner tests run in a process of their own (this test binary started again, with its own check log and TEMP
//! inside this session), so their deliberate failures never reach this run. Python's xfail, Qt and raises() parts
//! have no Rust counterpart.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use base::pyjson::{self, Value};
use testkit::{checks, session, short};

#[test]
#[ignore = "run by check_fixture_and_log"]
fn inner_names() {
    let mut c = checks();
    c.check("inner: first", true, &"");
    c.check("inner: second", 1 == 1, &"");
}

#[test]
#[ignore = "run by check_fixture_and_log"]
fn inner_fails() {
    let mut c = checks();
    c.check("inner: one", true, &"");
    c.check("inner: two", false, &"detail2");
    c.check("inner: three", false, &"detail3");
}

#[test]
#[ignore = "run by check_fixture_and_log"]
fn inner_skips() {
    let mut c = checks();
    c.skipped(
        "no such thing here",
        &["inner: skipped one", "inner: skipped two"],
    );
}

/// The inner tests run in a process of their own: their output (stdout and stderr) and the check log's lines.
fn run_inner(folder: &Path) -> (bool, String, Vec<Value>) {
    let log = folder.join("log.jsonl");
    let tmp = folder.join("tmp");
    base::files::make_folder(&tmp).unwrap();
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["inner_", "--ignored", "--test-threads=1", "--nocapture"])
        .env("AUTOEQSTUDIO_CHECK_LOG", &log)
        .env("TEMP", &tmp)
        .env("TMP", &tmp)
        .env_remove("AUTOEQSTUDIO_KEEP_TEST_FOLDER")
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let lines = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| pyjson::loads(l).ok())
        .collect();
    (out.status.success(), text, lines)
}

fn field<'a>(r: &'a Value, k: &str) -> &'a Value {
    r.get(k).unwrap_or(&Value::Null)
}

#[test]
fn check_fixture_and_log() {
    let mut c = checks();
    let (passed, out, log) = run_inner(&session().folder("inner"));
    let checks: Vec<&Value> = log
        .iter()
        .filter(|r| field(r, "event").as_str() == Some("check"))
        .collect();
    let names: Vec<(&str, &Value)> = checks
        .iter()
        .map(|r| (field(r, "name").as_str().unwrap_or(""), field(r, "ok")))
        .collect();
    let want = [
        ("inner: first", true),
        ("inner: second", true),
        ("inner: one", true),
        ("inner: two", false),
        ("inner: three", false),
    ];
    c.check(
        "checks: each check is logged with its test, its name and ok (true or false, with the detail cut short)",
        want.iter().all(|(n, ok)| names.contains(&(*n, &Value::Bool(*ok))))
            && checks.iter().any(|r| field(r, "detail").as_str() == Some("\"detail2\"") && field(r, "test").as_str() == Some("inner_fails")),
        &names,
    );
    c.check(
        "checks: a failed check doesn't stop its test; the test then fails listing every failed check",
        !passed
            && out.contains("check(s) failed:")
            && out.contains("FAIL inner: two  (\"detail2\")")
            && out.contains("FAIL inner: three  (\"detail3\")")
            && out.contains("2 passed; 1 failed")
            && out.contains("failures:\n    inner_fails"),
        &short(&out),
    );
    let skipped: Vec<&&Value> = checks
        .iter()
        .filter(|r| field(r, "skipped") == &Value::Bool(true))
        .collect();
    // (a Rust test can't mark itself skipped: the log says it, and the runner shows it as skipped with its reason)
    c.check(
        "checks: check.skipped logs each name as skipped, with the reason, and skips the test",
        skipped
            .iter()
            .map(|r| field(r, "name").as_str().unwrap_or(""))
            .collect::<Vec<_>>()
            == ["inner: skipped one", "inner: skipped two"]
            && skipped.iter().all(|r| {
                field(r, "ok").is_null()
                    && field(r, "detail").as_str() == Some("no such thing here")
            })
            && out.contains("skip inner: skipped one  (no such thing here)"),
        &skipped,
    );
    let sessions: Vec<&Value> = log
        .iter()
        .filter(|r| field(r, "event").as_str() == Some("session"))
        .collect();
    c.check(
        "checks: the log has one line for the session, with its process and folder",
        sessions.len() == 1
            && sessions[0].get("pid").is_some()
            && sessions[0]
                .get("root")
                .and_then(Value::as_str)
                .is_some_and(|r| r.contains("aeq-rust-tests-")),
        &sessions,
    );
}

#[test]
fn a_detail_stays_on_one_line() {
    let mut c = checks();
    let long = "x".repeat(400);
    c.check(
        "checks: a failed check's detail is one line (line breaks shown as ⏎), cut to 300 characters",
        short("a\n\n  b\r\nc") == "a ⏎ b ⏎ c" && short(&long).chars().count() == 300 && short(&long).ends_with('…') && short("one") == "one",
        &short("a\n\n  b\r\nc"),
    );
}
