//! The runner's summary from made-up results, without running anything (tests\infra\test_runner.py's summary checks,
//! rebuilt for the new runner): a part's ok line, its FAIL, skip and note lines from a test program's JSON lines and
//! its check log, a program that ended early or badly, a test program with its own main (read from its Cargo.toml,
//! judged by its exit code), the end of a run (totals, what --quick left out, the last
//! line), the slowest parts and tests, GitHub's annotations; svelte-check's and Vitest's outputs, recorded from
//! svelte-check 4.8.1 and Vitest 5.1.2 on the Svelte trial with a failing test, a skipped one, a broken test file
//! and a type error (their folder written C:\project\web); the command line; and the bench tests (left out and
//! counted, found in a test program's list, run with every processor and no time limit).

use std::path::{Path, PathBuf};
use std::time::Duration;

use check::cli::{self, Options};
use check::page;
use check::report::{self, End, LeftOut, PartResult, annotation, duration, end_lines, read_check_log};
use check::rust::{self, Ended, panic_words, read_test_run};
use testkit::checks;

/// A test program's JSON lines, as Rust's test runner writes them (-Z unstable-options --format json --report-time).
fn json_lines(lines: &[&str]) -> String {
    let mut text = String::from("{ \"type\": \"suite\", \"event\": \"started\", \"test_count\": 9 }\n");
    for l in lines {
        text.push_str(l);
        text.push('\n');
    }
    text
}

fn started(name: &str) -> String {
    format!("{{ \"type\": \"test\", \"event\": \"started\", \"name\": \"{name}\" }}")
}

fn ok(name: &str, seconds: f64) -> String {
    format!("{{ \"type\": \"test\", \"name\": \"{name}\", \"event\": \"ok\", \"exec_time\": {seconds} }}")
}

fn failed(name: &str, stdout: &str) -> String {
    let said = serde_json::to_string(stdout).unwrap();
    format!(
        "{{ \"type\": \"test\", \"name\": \"{name}\", \"event\": \"failed\", \"exec_time\": 0.01, \"stdout\": {said} }}"
    )
}

fn ignored(name: &str, why: &str) -> String {
    format!("{{ \"type\": \"test\", \"name\": \"{name}\", \"event\": \"ignored\", \"message\": \"{why}\" }}")
}

const SUITE_OK: &str = "{ \"type\": \"suite\", \"event\": \"ok\", \"passed\": 2, \"failed\": 0, \"ignored\": 0 }";
const SUITE_FAILED: &str = "{ \"type\": \"suite\", \"event\": \"failed\", \"passed\": 1, \"failed\": 2 }";

fn check_line(test: &str, name: &str, ok: Option<bool>, detail: &str) -> String {
    let ok = match ok {
        Some(b) => b.to_string(),
        None => "null, \"skipped\": true".to_owned(),
    };
    format!(
        "{{\"event\": \"check\", \"test\": \"{test}\", \"name\": \"{name}\", \"ok\": {ok}, \"detail\": {}}}",
        serde_json::to_string(detail).unwrap()
    )
}

fn ended(code: i32) -> Ended {
    Ended { code: Some(code), output: "rust\\x.txt".to_owned(), ..Ended::default() }
}

fn result(run: &str, log: &[String], code: i32) -> PartResult {
    let log = read_check_log(&log.join("\n"));
    rust::tests_result("switcher", &read_test_run(run), &log, &ended(code), false)
}

#[test]
fn summary_of_a_part_that_passed() {
    let mut c = checks();
    let run = json_lines(&[&started("a"), &started("b"), &ok("a", 0.5), &ok("b", 0.25), SUITE_OK]);
    let log = [
        check_line("a", "one", Some(true), ""),
        check_line("a", "two", Some(true), ""),
        check_line("b", "three", Some(true), ""),
    ];
    let mut r = result(&run, &log, 0);
    r.seconds = 2.34;
    c.check(
        "test runner: a part that passed is one ok line: its checks, its tests and its time",
        r.lines(false) == ["ok   switcher: 3 checks in 2 tests (2.3 s)"] && r.fails.is_empty() && r.skips.is_empty(),
        &r.lines(false),
    );
    c.check(
        "test runner: times are said in seconds, or minutes and seconds",
        duration(2.34) == "2.3 s" && duration(171.0) == "2 min 51 s" && duration(59.96) == "1 min 0 s",
        &(duration(171.0), duration(59.96)),
    );
    let plain = rust::tests_result("curves", &read_test_run(&run), &read_check_log(""), &ended(0), false);
    c.check(
        "runner: a part whose tests log no checks says its tests only, and one with no tests that it has none",
        plain.lines(false)[0].starts_with("ok   curves: 2 tests (") && plain.times.len() == 2,
        &plain.lines(false),
    );
}

#[test]
fn summary_of_failures_skips_and_notes() {
    let mut c = checks();
    let panicked = "ok   one\nFAIL numbers kept within their limits  (too big)\n\nthread 'checks' (4) panicked at testkit\\src\\checks.rs:255:13:\ncheck(s) failed:\nFAIL numbers kept within their limits  (too big)\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    let plain = "\nthread 'plain' (5) panicked at base\\tests\\x.rs:3:5:\nassertion `left == right` failed: one and one\n  left: 2\n right: 3\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    let guarded = "thread 'guarded' (6) panicked at testkit\\src\\checks.rs:255:13:\nThe test guard blocked what a test must never do:\nguarded: a write outside the test folders (write: C:\\x)\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    let run = json_lines(&[
        &started("checks"),
        &started("plain"),
        &started("guarded"),
        &started("skips"),
        &started("slow"),
        &started("inner"),
        &failed("checks", panicked),
        &failed("plain", plain),
        &failed("guarded", guarded),
        &ok("skips", 0.1),
        &ignored("slow", "slow: a long fit"),
        &ignored("inner", "run by checks"),
        SUITE_FAILED,
    ]);
    let log = [
        check_line("checks", "one", Some(true), ""),
        check_line("checks", "numbers kept within their limits", Some(false), "too big"),
        check_line("skips", "installer compiles", None, "Inno Setup 6 isn't installed here"),
        "{\"event\": \"guard\", \"test\": \"(a thread with no test's name)\", \"what\": \"a write outside the test \
         folders (write: C:\\\\y)\"}"
            .to_owned(),
    ];
    let r = result(&run, &log, 101);
    let fails = &r.fails;
    c.check(
        "test runner: a failed check is one FAIL line naming its test, and the test's failure because of it isn't \
         counted again",
        fails.first().map(String::as_str)
            == Some("FAIL switcher: numbers kept within their limits  (too big)  [checks]")
            && fails.iter().filter(|f| f.contains("[checks]")).count() == 1,
        fails,
    );
    c.check(
        "runner: a test that failed with no failed check is one FAIL line with its panic's words, and the test guard's \
         refusals are lines of their own (in a test, and after the last test)",
        fails.iter().any(|f| {
            f == "FAIL switcher: the test failed: assertion `left == right` failed: one and one ⏎ left: 2 ⏎ right: 3  \
                  [plain]"
        }) && fails.iter().any(|f| {
            f == "FAIL switcher: The test guard blocked what a test must never do: ⏎ guarded: a write outside the test \
                  folders (write: C:\\x)  [guarded]"
        }) && fails.iter().any(|f| {
            f == "FAIL switcher: the test guard blocked, after the last test: a write outside the test folders (write: \
                  C:\\y)  [(a thread with no test's name)]"
        }) && fails.len() == 4,
        fails,
    );
    c.check(
        "runner: a skipped check is a skip line with its reason; an ignored test is no failure and isn't counted",
        r.skips == ["skip switcher: installer compiles  (Inno Setup 6 isn't installed here)"]
            && r.checks == 2
            && r.tests == 4,
        &(&r.skips, r.checks, r.tests),
    );
    let every = r.lines(true);
    c.check(
        "runner: --all prints every check's own line first (ok, FAIL, skip), then the part's lines",
        every[..3]
            == [
                "ok   one".to_owned(),
                "FAIL numbers kept within their limits  (too big)".to_owned(),
                "skip installer compiles  (Inno Setup 6 isn't installed here)".to_owned(),
            ]
            && every[3..] == fails[..],
        &every,
    );
    let quick = rust::tests_result("switcher", &read_test_run(&run), &read_check_log(""), &ended(101), true);
    c.check(
        "runner: only a test marked #[ignore = \"slow…\"] counts as slow, left out by --quick; any other #[ignore] is \
         one that another test starts",
        quick.left_out == 1
            && read_test_run(&run).slow() == ["slow"]
            && rust::is_slow("slow: a long fit")
            && !rust::is_slow("run by a_slow_test"),
        &(quick.left_out, read_test_run(&run).slow()),
    );
    c.check(
        "runner: a panic's words are read after \"panicked at\", up to Rust's note on backtraces",
        panic_words(plain) == "assertion `left == right` failed: one and one\n  left: 2\n right: 3"
            && panic_words("one\ntwo\nthree\nfour") == "two\nthree\nfour",
        &panic_words(plain),
    );
}

#[test]
fn check_log_read_line_by_line() {
    let mut c = checks();
    let text = "{\"event\": \"check\", \"test\": \"a\", \"name\": \"n\", \"ok\": true, \"detail\": \"\"}\nnot json\n[1, 2]\n{\"event\": \"check\", \"test\": \"a\", \"na";
    let log = read_check_log(text);
    c.check(
        "test runner: the check log is read line by line, and a line cut short (a process ended mid-write) is left out",
        log.checks.len() == 1 && log.checks[0].name == "n" && log.guards.is_empty(),
        &log,
    );
}

#[test]
fn summary_of_a_program_that_ended_early() {
    let mut c = checks();
    let early = json_lines(&[&started("a"), &started("b"), &ok("a", 0.1)]);
    let at_once = result(&early, &[], 0);
    let crashed = result(&early, &[], -1_073_741_819);
    c.check(
        "runner: a test program that ended mid-test (a crash, a test that ended the process) is one FAIL line naming \
         the tests still running, whatever its exit code",
        at_once.fails
            == ["FAIL switcher: the test program ended without finishing (exit code 0; still running: b; see rust\\x.txt)"]
            && crashed.fails
                == [
                    "FAIL switcher: the test program ended without finishing (exit code 3221225477 (0xC0000005); still \
                     running: b; see rust\\x.txt)",
                ],
        &(&at_once.fails, &crashed.fails),
    );
    let over = rust::tests_result(
        "switcher",
        &read_test_run(&early),
        &read_check_log(""),
        &Ended { timed_out: Some(30.0), ..ended(1) },
        false,
    );
    c.check(
        "runner: a part past --timeout is one FAIL line saying so, with the tests still running",
        over.fails
            == ["FAIL switcher: still running after 30.0 s (--timeout), so it was ended with everything it started \
                 (still running: b; see rust\\x.txt)"],
        &over.fails,
    );
    let finished = json_lines(&[&started("a"), &ok("a", 0.1), SUITE_OK]);
    let crash_after = result(&finished, &[], -1_073_741_819);
    let quiet = result(&finished, &[], 101);
    c.check(
        "test runner: an exit code the log doesn't explain is never taken for a pass (a crash after the last test, \
         exit code 1 with no failure logged)",
        crash_after.fails
            == ["FAIL switcher: the test program ended badly after its last test (exit code 3221225477 (0xC0000005); \
                 see rust\\x.txt)"]
            && quiet.fails
                == ["FAIL switcher: the test program ended badly after its last test (exit code 101; see rust\\x.txt)"],
        &(&crash_after.fails, &quiet.fails),
    );
    let mut left = ended(0);
    left.left_running = 2;
    let leaving = rust::tests_result("switcher", &read_test_run(&finished), &read_check_log(""), &left, false);
    c.check(
        "runner: processes a test program left running are a note (the part still passes)",
        leaving.fails.is_empty()
            && leaving.notes
                == ["note switcher: 2 processes its tests started were still running when they ended (ended now, \
                     with the part's job object)"],
        &leaving.notes,
    );
}

#[test]
fn a_test_program_with_its_own_main() {
    let mut c = checks();
    let manifest = "[package]\nname = \"my-tools\"\n\n[lib]\nharness = false\n\n[[test]]\nname = 'custom' # its own \
                    main\npath = \"tests/custom.rs\"\nharness=false\n\n[[test]]\nname = \"plain\"\n\n[[bin]]\nname = \
                    \"tool\"\nharness = true\n\n[package.metadata.x]\nharness = false\n\n[[bench]]\nname = \"speed\"\n\
                    harness = false # (its own main)\n";
    let own = rust::own_main_targets(manifest, "my-tools");
    let want = [("lib", "my_tools"), ("test", "custom"), ("bench", "speed")].map(|(k, n)| (k.to_owned(), n.to_owned()));
    c.check(
        "runner: the test programs with their own main are read from the crate's Cargo.toml: harness = false in its \
         [lib] (named as the package, \"_\" for \"-\") or in a [[test]], [[bin]], [[bench]] or [[example]] entry, \
         comments and either quote allowed; no other table counts",
        own == want && rust::table_kind("cdylib") == "lib" && rust::table_kind("test") == "test",
        &own,
    );
    let log = read_check_log(&check_line("main", "made-up: its own main ran", Some(true), ""));
    let mut passed = rust::own_main_result("mains", "passes", &log, &ended(0), "all fine\n", 0.25);
    passed.seconds = 0.3;
    let panic = "thread 'main' (7) panicked at tests\\fails.rs:2:5:\nan own main fails on purpose\nnote: run with \
                 `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    let failed = rust::own_main_result("mains", "fails", &read_check_log(""), &ended(101), panic, 0.1);
    let quiet = rust::own_main_result(
        "mains",
        "cases",
        &read_check_log(""),
        &ended(1),
        "case 1 ok\ncase 2 wrong: 3 isn't 4\n\n2 of 3 cases passed\n",
        0.1,
    );
    c.check(
        "runner: a test program with its own main is one test judged by its exit code, as cargo test judges it: 0 \
         passed (its checks counted, its time among the tests'); any other is a FAIL line with the exit code, where \
         its output is, and its panic's words or its last lines",
        passed.lines(false) == ["ok   mains: 1 check in 1 test (0.3 s)"]
            && passed.times == [("mains passes".to_owned(), 0.25)]
            && failed.fails
                == ["FAIL mains: fails, a test program with its own main, ended with exit code 101 (see rust\\x.txt): an \
                     own main fails on purpose"]
            && failed.tests == 1
            && quiet.fails
                == ["FAIL mains: cases, a test program with its own main, ended with exit code 1 (see rust\\x.txt): \
                     case 1 ok ⏎ case 2 wrong: 3 isn't 4 ⏎ 2 of 3 cases passed"],
        &(passed.lines(false), &failed.fails, &quiet.fails),
    );
    let failed_check = read_check_log(&check_line("main", "made-up: one and one", Some(false), "3"));
    let said = "thread 'main' (7) panicked at testkit\\src\\checks.rs:255:13:\ncheck(s) failed:\nFAIL made-up: one and \
                one  (3)\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    let by_check = rust::own_main_result("mains", "sums", &failed_check, &ended(101), said, 0.1);
    let guarded = said.replace(
        "(3)\nnote:",
        "(3)\nThe test guard blocked what a test must never do:\nmain: a write outside the test folders (write: C:\\x)\nnote:",
    );
    let both = rust::own_main_result("mains", "sums", &failed_check, &ended(101), &guarded, 0.1);
    let silent = rust::own_main_result("mains", "exits", &read_check_log(""), &ended(3), "", 0.1);
    let over = rust::own_main_result(
        "mains",
        "waits",
        &read_check_log(""),
        &Ended { timed_out: Some(30.0), ..ended(1) },
        "",
        30.0,
    );
    c.check(
        "runner: a test program with its own main that failed by a failed check is that check's FAIL line only, named \
         after the program (and the test guard's refusal it said, a line of its own); one that said nothing is its \
         exit code; one past --timeout is one FAIL line saying so",
        by_check.fails == ["FAIL mains: made-up: one and one  (3)  [sums]"]
            && both.fails
                == [
                    "FAIL mains: made-up: one and one  (3)  [sums]",
                    "FAIL mains: The test guard blocked what a test must never do: ⏎ main: a write outside the test \
                     folders (write: C:\\x)  [sums]",
                ]
            && silent.fails
                == ["FAIL mains: exits, a test program with its own main, ended with exit code 3 (see rust\\x.txt)"]
            && over.fails
                == ["FAIL mains: still running after 30.0 s (--timeout), so it was ended with everything it started \
                     (still running: waits; see rust\\x.txt)"]
            && over.tests == 0,
        &(&by_check.fails, &both.fails, &silent.fails, &over.fails),
    );
}

fn part(name: &str, checks: usize, tests: usize, seconds: f64) -> PartResult {
    PartResult { checks, tests, seconds, ..PartResult::new(name) }
}

#[test]
fn the_end_of_a_run() {
    let mut c = checks();
    let passed = [part("base", 3, 2, 1.0), part("rules", 2, 2, 0.5)];
    let end = End { seconds: 3.0, ..End::default() };
    let (lines, code) = end_lines(&passed, &end);
    c.check(
        "runner: when everything passed: the totals (the checks that ran, the tests, the parts, the time), then \
         \"All checks passed.\", exit code 0",
        lines == ["5 checks, 4 tests, 2 parts, 3.0 s", "All checks passed."] && code == 0,
        &lines,
    );
    let left_out = LeftOut { slow_tests: 2, layout: true, e2e: true };
    let (quick, code_quick) = end_lines(&passed, &End { left_out, ..end.clone() });
    let one = LeftOut { slow_tests: 1, ..LeftOut::default() };
    c.check(
        "runner: a quick run says what --quick left out (the slow tests, the page's layout tests, the e2e tests) in a \
         note before the last line, and then ends \"All the checks that ran passed.\"",
        quick[quick.len() - 2..]
            == [
                "note: --quick left out 2 slow tests, the page's layout tests and the e2e tests: run without --quick \
                 before you say you're done"
                    .to_owned(),
                "All the checks that ran passed.".to_owned(),
            ]
            && code_quick == 0
            && one.note() == "note: --quick left out 1 slow test: run without --quick before you say you're done",
        &quick,
    );
    let mut failing = passed.to_vec();
    failing[1].fail("rules: a planted case");
    failing[1].skips.push("skip rules: the page  (not made yet)".to_owned());
    failing[0].notes.push("note base: a process was left running".to_owned());
    let (failed, code_failed) = end_lines(&failing, &End { kept_logs: Some("C:\\logs".to_owned()), ..end.clone() });
    c.check(
        "test runner: when something failed, the skips and notes come first, the logs' place is said, and the run \
         ends \"<n> check(s) failed.\" with exit code 1",
        failed
            == [
                "skip rules: the page  (not made yet)",
                "note base: a process was left running",
                "The logs are kept: C:\\logs (each part's output, <name>.txt, and its tests' check log, <name>.jsonl)",
                "5 checks, 4 tests, 2 parts, 3.0 s",
                "1 check(s) failed.",
            ]
            && code_failed == 1,
        &failed,
    );
    let skipped = [PartResult::skipped("page", "the page isn't made yet (no web\\package.json)")];
    let (nothing, code_nothing) = end_lines(&skipped, &end);
    c.check(
        "runner: a skipped part is a skip line with its reason, never ok; a run where nothing ran says so",
        skipped[0].lines(false) == ["skip page: the page isn't made yet (no web\\package.json)"]
            && nothing.last().map(String::as_str) == Some("Nothing ran: no test was left to run.")
            && code_nothing == 0,
        &(skipped[0].lines(false), nothing),
    );
}

#[test]
fn the_slowest_after_a_full_run() {
    let mut c = checks();
    let mut a = part("base", 1, 3, 4.0);
    a.times = vec![("base x".to_owned(), 0.5), ("base y".to_owned(), 2.0), ("base z".to_owned(), 0.1)];
    let mut b = part("curves", 0, 1, 9.0);
    b.times = vec![("curves w".to_owned(), 7.0)];
    let parts = [a, b, PartResult::skipped("page", "not made yet")];
    let (lines, _) = end_lines(&parts, &End { seconds: 10.0, full: true, ..End::default() });
    c.check(
        "runner: after a full run the slowest parts and tests are named (5 of each), the slowest first",
        lines[..2]
            == [
                "The slowest parts: curves 9.0 s, base 4.0 s".to_owned(),
                "The slowest tests: curves w 7.0 s, base y 2.0 s, base x 0.5 s, base z 0.1 s".to_owned(),
            ]
            && report::times_text(&parts).lines().next() == Some("    7.000 s  curves w"),
        &lines,
    );
}

#[test]
fn github_annotations() {
    let mut c = checks();
    c.check(
        "runner: on GitHub (--ci) each FAIL line is also an error annotation, its % and line breaks written as \
         GitHub reads them",
        annotation("base", "FAIL base: 50% done\nnext") == "::error title=base::FAIL base: 50%25 done%0Anext"
            && annotation("a:b,c", "x") == "::error title=a%3Ab%2Cc::x",
        &annotation("base", "FAIL base: 50% done\nnext"),
    );
}

/// cargo's messages, in the form cargo build --message-format=json and cargo clippy write them (seen on this PC's
/// cargo 1.100.1: a compiler error with its place, the same again for the crate's test target, a summary without a
/// place, a linker's failure whose reason is only in its notes, a clippy warning, a test program built, the end).
fn cargo_lines(root: &Path) -> String {
    let manifest = root.join("rust").join("bad").join("Cargo.toml");
    let exe = root.join("rust").join("target").join("debug").join("bad-1.exe");
    let message = |level: &str, text: &str, code: Option<&str>, file: Option<&str>, rendered: &str| {
        let spans = match file {
            Some(f) => serde_json::json!([{"file_name": f, "line_start": 4, "is_primary": true}]),
            None => serde_json::json!([]),
        };
        let code = code.map(|c| serde_json::json!({"code": c}));
        serde_json::json!({
            "reason": "compiler-message",
            "manifest_path": manifest,
            "target": {"name": "bad", "kind": ["lib"]},
            "message": {"level": level, "message": text, "code": code, "spans": spans, "rendered": rendered},
        })
        .to_string()
    };
    [
        message("error", "mismatched types", Some("E0308"), Some("bad\\src\\lib.rs"), "error[E0308]: mismatched types"),
        message("error", "mismatched types", Some("E0308"), Some("bad\\src\\lib.rs"), "error[E0308]: mismatched types"),
        message("error", "aborting due to 1 previous error", None, None, "error: aborting due to 1 previous error"),
        message(
            "error",
            "linking with `link.exe` failed: exit code: 1104",
            None,
            None,
            "error: linking with `link.exe` failed: exit code: 1104\n  |\n  = note: LINK : fatal error LNK1104: \
             cannot open file 'x.tmp'\n",
        ),
        message(
            "warning",
            "writing `&Vec` instead of `&[_]` involves a new object where a slice will do",
            Some("clippy::ptr_arg"),
            Some("bad\\src\\lib.rs"),
            "",
        ),
        message("failure-note", "For more information about this error, try `rustc --explain E0308`.", None, None, ""),
        serde_json::json!({
            "reason": "compiler-artifact",
            "manifest_path": manifest,
            "target": {"name": "bad", "kind": ["lib"]},
            "profile": {"test": true},
            "executable": exe,
        })
        .to_string(),
        serde_json::json!({"reason": "build-finished", "success": false}).to_string(),
    ]
    .join("\n")
}

#[test]
fn cargo_s_messages() {
    let mut c = checks();
    let root = PathBuf::from(r"C:\project");
    let ws = check::workspace::Workspace {
        crates: vec![check::workspace::Crate {
            name: "bad".to_owned(),
            dir: root.join("rust").join("bad"),
            rel: "rust/bad".to_owned(),
            uses: Default::default(),
            covers: Vec::new(),
            lib: true,
        }],
    };
    let said = rust::read_cargo(&cargo_lines(&root), &ws, &root);
    let build = rust::build_result(Some(101), &said, "", 1);
    let clippy = rust::clippy_result(Some(101), &said, "");
    c.check(
        "runner: the build's FAIL lines are the compiler's errors, each once with its file and line (a linker's with \
         the reason from its notes); clippy's are its warnings and errors",
        build.fails
            == [
                "FAIL build: rust\\bad\\src\\lib.rs:4: mismatched types (E0308)",
                "FAIL build: linking with `link.exe` failed: exit code: 1104; LINK : fatal error LNK1104: cannot open \
                 file 'x.tmp'",
            ]
            && clippy.fails.len() == 3
            && clippy.fails[2]
                == "FAIL clippy: rust\\bad\\src\\lib.rs:4: writing `&Vec` instead of `&[_]` involves a new object \
                    where a slice will do (clippy::ptr_arg)",
        &(&build.fails, &clippy.fails),
    );
    let programs = said.programs.get("bad").cloned().unwrap_or_default();
    let stopped = rust::build_result(Some(101), &rust::CargoSaid::default(), "warning: x\nerror: no such crate\n", 2);
    c.check(
        "runner: the test programs built are found by their crate; a build that stopped without a compiler message \
         says cargo's own error",
        programs.len() == 1
            && programs[0].0 == "bad"
            && programs[0].2 == root.join("rust").join("target").join("debug").join("bad-1.exe")
            && said.finished_well == Some(false)
            && stopped.fails == ["FAIL build: cargo stopped (exit code 101): error: no such crate"],
        &(&programs, &stopped.fails),
    );
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name);
    String::from_utf8(std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn svelte_check_s_output() {
    let mut c = checks();
    let root = PathBuf::from(r"C:\project");
    let web = root.join("web");
    let r = page::svelte_check_result(Some(1), &fixture("svelte-check-machine.txt"), &web, &root, "out.txt");
    c.check(
        "runner: svelte-check's errors are FAIL lines with their file and line, its warnings counted (and shown with \
         --all)",
        r.fails == ["FAIL svelte-check: web\\src\\lib\\wrong.ts:1: Type 'string' is not assignable to type 'number'."]
            && r.check_lines.iter().filter(|l| l.starts_with("warning web\\src\\App.svelte:432: Buttons")).count() == 2
            && r.what.as_deref() == Some("no errors in 120 files, 6 warnings"),
        &(&r.fails, &r.what),
    );
    let stopped = page::svelte_check_result(Some(2), "> check\nError: no tsconfig\n", &web, &root, "out.txt");
    c.check(
        "runner: a svelte-check that stopped without saying an error is a FAIL line with its last words",
        stopped.fails == ["FAIL svelte-check: it stopped (exit code 2): Error: no tsconfig; see out.txt"],
        &stopped.fails,
    );
    // (the recorded run without its type error, as svelte-check 4.8.1 prints it with --fail-on-warnings: its
    // COMPLETED line, then exit code 1 for the warnings it counted)
    let recorded = fixture("svelte-check-machine.txt");
    let warnings_only: String = recorded
        .lines()
        .filter(|l| !l.contains(" ERROR "))
        .map(|l| {
            format!(
                "{}\n",
                l.replace("1 ERRORS 6 WARNINGS 2 FILES_WITH_PROBLEMS", "0 ERRORS 6 WARNINGS 1 FILES_WITH_PROBLEMS")
            )
        })
        .collect();
    let on_warnings = page::svelte_check_result(Some(1), &warnings_only, &web, &root, "out.txt");
    let words = "Buttons and links should either contain text or have an `aria-label`, `aria-labelledby` or `title` \
                 attribute ⏎ https://svelte.dev/e/a11y_consider_explicit_label";
    // (cut short before its COMPLETED line: it stopped, whatever it had said)
    let cut: String = warnings_only.lines().filter(|l| !l.contains(" COMPLETED ")).map(|l| format!("{l}\n")).collect();
    let cut_short = page::svelte_check_result(Some(1), &cut, &web, &root, "out.txt");
    c.check(
        "runner: a svelte-check that failed on its warnings alone (--fail-on-warnings) has a FAIL line for each, with \
         its file, line and words as an error has (the same words on one line once); one cut short before its \
         COMPLETED line stopped",
        warnings_only.contains(" COMPLETED 120 FILES 0 ERRORS 6 WARNINGS ")
            && on_warnings.fails
                == [432, 434, 464].map(|n| format!("FAIL svelte-check: web\\src\\App.svelte:{n}: {words}"))
            && cut_short.fails.len() == 1
            && cut_short.fails[0].starts_with("FAIL svelte-check: it stopped (exit code 1): ")
            && cut_short.fails[0].ends_with("; see out.txt"),
        &(&on_warnings.fails, &cut_short.fails),
    );
}

#[test]
fn vitest_s_report() {
    let mut c = checks();
    let root = PathBuf::from(r"C:\project");
    let web = root.join("web");
    let json: serde_json::Value = serde_json::from_str(&fixture("vitest-report.json")).unwrap();
    let r = page::vitest_result("page", Some(1), Some(&json), &read_check_log(""), false, &web, "out.txt");
    c.check(
        "runner: the page's tests from Vitest's report: a failed test is a FAIL line with its file, a file that \
         couldn't run is one too, a skipped or to-do test is a skip line, and the passed ones are counted",
        r.fails
            == [
                "FAIL page: src\\lib\\broken.test.ts couldn't run: Failed to resolve import \"./does-not-exist\" from \
                 \"src/lib/broken.test.ts\". Does the file exist?",
                "FAIL page: made-up fails on purpose  (AssertionError: two and two: expected 4 to be 5 // Object.is \
                 equality)  [src\\lib\\made_up.test.ts]",
            ]
            && r.skips
                == [
                    "skip page: made-up is skipped  (marked to skip)  [src\\lib\\made_up.test.ts]",
                    "skip page: made-up is to do  (marked as to do)  [src\\lib\\made_up.test.ts]",
                ]
            && r.tests == 7
            && r.times.len() == 7,
        &(&r.fails, &r.skips, r.tests),
    );
    let none = page::vitest_result("page", Some(0), None, &read_check_log(""), true, &web, "out.txt");
    let missing = page::vitest_result("page", Some(0), None, &read_check_log(""), false, &web, "out.txt");
    c.check(
        "runner: a --since run whose changes touch no page test has nothing to run; a full run with no report from \
         Vitest fails",
        none.lines(false) == ["ok   page: nothing to run (no page test is touched by the changes)"]
            && missing.fails.len() == 1
            && missing.fails[0].starts_with("FAIL page: Vitest wrote no report (exit code 0)"),
        &(none.lines(false), &missing.fails),
    );
    let args = page::extra_args("page", Path::new(r"C:\out\page.json"), Some("main"));
    c.check(
        "runner: the page's tests are asked for Vitest's JSON report, and in a --since run only the tests the changes \
         touch (--changed), with Vitest's cache left alone",
        args == [
            "--reporter=default",
            "--reporter=json",
            r"--outputFile.json=C:\out\page.json",
            "--fsModuleCache=false",
            "--changed",
            "main",
            "--passWithNoTests",
        ] && page::extra_args("svelte-check", Path::new("x"), None) == ["--output", "machine"],
        &args,
    );
}

#[test]
fn the_e2e_tests_result() {
    let mut c = checks();
    let log = read_check_log(
        &[
            check_line("opens the main window", "e2e: the main window opens", Some(true), ""),
            check_line("opens Find", "e2e: Find opens over the main window", Some(true), ""),
            check_line("opens Find", "e2e: Find closes with Esc", Some(true), ""),
        ]
        .join("\n"),
    );
    let mut r = page::e2e_result(Some(0), &log, "out.txt");
    r.seconds = 0.5;
    let (end, _) = end_lines(std::slice::from_ref(&r), &End { seconds: 0.5, ..End::default() });
    c.check(
        "runner: the e2e tests' checks are counted with their tests (each test that logged a check) in the part's ok \
         line and in the totals",
        r.lines(false) == ["ok   e2e: 3 checks in 2 tests (0.5 s)"] && end[0] == "3 checks, 2 tests, 1 part, 0.5 s",
        &(r.lines(false), &end),
    );
    let quiet = page::e2e_result(Some(0), &read_check_log(""), "out.txt");
    let failed = page::e2e_result(Some(1), &read_check_log(""), "out.txt");
    c.check(
        "runner: e2e tests that log no checks say they passed, or a FAIL line with the script's exit code",
        quiet.lines(false)[0].starts_with("ok   e2e: passed (")
            && quiet.tests == 0
            && failed.fails == ["FAIL e2e: the e2e tests failed (exit code 1); see out.txt"],
        &(quiet.lines(false), &failed.fails),
    );
}

#[test]
fn the_page_not_ready() {
    let mut c = checks();
    let none = check::workspace::Page::default();
    let made = check::workspace::Page {
        made: true,
        scripts: ["check".to_owned(), "test".to_owned()].into_iter().collect(),
        ..check::workspace::Page::default()
    };
    let say = |p: &check::workspace::Page, part: &str| match page::not_ready(p, part) {
        None => "ready".to_owned(),
        Some(page::NotReady::Skip(why)) => format!("skip: {why}"),
        Some(page::NotReady::Fail(why)) => format!("fail: {why}"),
    };
    let installed = check::workspace::Page { installed: true, ..made.clone() };
    c.check(
        "runner: a page part that isn't made yet (no page, no script) is skipped with its reason; a page whose \
         packages aren't installed fails, saying how to install them",
        say(&none, "page") == "skip: the page isn't made yet (no web\\package.json)"
            && say(&made, "layout") == "skip: web\\package.json has no \"test:layout\" script yet"
            && say(&made, "e2e") == "skip: the e2e tests aren't made yet (no \"e2e\" script in web\\package.json)"
            && say(&made, "page")
                == "fail: the page's packages aren't installed (no web\\node_modules): run npm ci in the web folder"
            && say(&installed, "svelte-check") == "ready",
        &(say(&made, "layout"), say(&made, "page")),
    );
}

fn args(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn command_line() {
    let mut c = checks();
    let all = cli::parse(&args(
        "--quick --since main --only base,rules --only page --out logs --all --list --jobs 3 --timeout 0.5 --ci --root \
         C:\\p",
    ))
    .unwrap();
    let equals = cli::parse(&args("--since=main --only=base --jobs=2 --timeout=1.5")).unwrap();
    let plain = cli::parse(&[]).unwrap();
    c.check(
        "runner: the command line reaches the run (--quick, --since, --only, --out, --all, --list, --jobs, --timeout, \
         --ci, --root), each option's value read whether given after \"=\" or on its own",
        all == Options {
            quick: true,
            bench: false,
            since: Some("main".to_owned()),
            only: vec!["base".to_owned(), "rules".to_owned(), "page".to_owned()],
            out: Some(PathBuf::from("logs")),
            all: true,
            list: true,
            jobs: Some(3),
            timeout_minutes: Some(0.5),
            ci: true,
            root: Some(PathBuf::from("C:\\p")),
            help: false,
        } && equals.since.as_deref() == Some("main")
            && equals.only == ["base"]
            && equals.jobs == Some(2)
            && equals.timeout_minutes == Some(1.5)
            && plain == Options::default()
            && plain.limit() == cli::time_limit(cli::DEFAULT_TIMEOUT),
        &(all, equals),
    );
    let wrong: Vec<String> =
        ["--jobs 0", "--timeout 0", "--timeout soon", "--nothing", "--since", "--only ,", "tests/eq", "--quick=yes"]
            .iter()
            .map(|a| cli::parse(&args(a)).err().unwrap_or_default())
            .collect();
    c.check(
        "runner: a wrong command line is refused in words before anything runs (no number of parts, no minutes, an \
         unknown option, an option without its value, a path)",
        wrong
            == [
                "--jobs needs a number of parts at once, 1 or more (not \"0\")",
                "--timeout needs a number of minutes above 0, e.g. 30 or 0.5 (not \"0\")",
                "--timeout needs a number of minutes above 0, e.g. 30 or 0.5 (not \"soon\")",
                "no such option: --nothing",
                "--since needs a git reference (e.g. --since main)",
                "--only needs the names of parts (e.g. --only base,rules)",
                "takes no paths or words: tests/eq (--only names the parts to run)",
                "--quick takes no value",
            ],
        &wrong,
    );
    let o = Options { jobs: None, ..Options::default() };
    c.check(
        "runner: how many parts run at once: --jobs, else AUTOEQSTUDIO_TEST_JOBS, else half the processors, 1 to 8",
        check::run::jobs_for(&Options { jobs: Some(3), ..o.clone() }, 32) == 3
            && (std::env::var_os("AUTOEQSTUDIO_TEST_JOBS").is_some()
                || (check::run::jobs_for(&o, 32) == 8
                    && check::run::jobs_for(&o, 4) == 2
                    && check::run::jobs_for(&o, 1) == 1)),
        &check::run::jobs_for(&o, 32),
    );
    let none = |_: &str| None;
    let given = |k: &str| (k != "RUST_TEST_THREADS").then(|| "3".to_owned());
    let side = check::run::shared_settings(8, 32, &none);
    let alone = check::run::shared_settings(1, 4, &none);
    let kept = check::run::shared_settings(8, 32, &given);
    c.check(
        "runner: each test program gets its share of the processors as threads, its pools' size, Vitest a quarter of the \
         processors as workers (it took all of them, and the page's tests ran out of time) and, with parts side by \
         side, a time factor of 2; what is set already is kept",
        side == [
            ("RUST_TEST_THREADS", "4".to_owned()),
            ("AUTOEQSTUDIO_MAX_WORKERS", "2".to_owned()),
            ("VITEST_MAX_WORKERS", "8".to_owned()),
            ("AUTOEQSTUDIO_TIME_FACTOR", "2".to_owned()),
        ] && alone
            == [
                ("RUST_TEST_THREADS", "4".to_owned()),
                ("AUTOEQSTUDIO_MAX_WORKERS", "2".to_owned()),
                ("VITEST_MAX_WORKERS", "2".to_owned()),
            ]
            && kept == [("RUST_TEST_THREADS", "4".to_owned())],
        &(side, alone, kept),
    );
}

/// A test program's list of its tests, as Rust 1.100.1's test runner writes it (-Z unstable-options --format json
/// --list, recorded from fit's bench test program, its names and reasons made up).
const LISTED: &str = r#"{ "type": "suite", "event": "discovery" }
{ "type": "test", "event": "discovered", "name": "measures", "ignore": true, "ignore_message": "bench: a measurement (minutes)", "source_path": "fit\\tests\\bench.rs", "start_line": 275, "start_col": 4, "end_line": 275, "end_col": 12 }
{ "type": "test", "event": "discovered", "name": "plain", "ignore": false, "ignore_message": "", "source_path": "fit\\tests\\bench.rs", "start_line": 229, "start_col": 4, "end_line": 229, "end_col": 9 }
{ "type": "test", "event": "discovered", "name": "slow", "ignore": true, "ignore_message": "slow: a long fit", "source_path": "fit\\tests\\bench.rs", "start_line": 257, "start_col": 4, "end_line": 257, "end_col": 8 }
{ "type": "suite", "event": "completed", "tests": 3, "benchmarks": 0, "total": 3, "ignored": 2 }
"#;

#[test]
fn the_bench_tests() {
    let mut c = checks();
    let run = json_lines(&[
        &started("plain"),
        &ok("plain", 0.01),
        &ignored("measures", "bench: a measurement run on demand"),
        &ignored("measures_again", "bench: another"),
        &ignored("slow", "slow: a long fit"),
        &ignored("inner", "run by plain"),
        SUITE_OK,
    ]);
    let read = read_test_run(&run);
    let result_of = |quick: bool| rust::tests_result("fit", &read, &read_check_log(""), &ended(0), quick);
    let (full, quick) = (result_of(false), result_of(true));
    c.check(
        "runner: a test marked #[ignore = \"bench…\"] is a bench test, a measurement run on demand: every run but \
         --bench's leaves it out and counts it, as neither a slow test nor one that another test starts",
        read.bench() == ["measures", "measures_again"]
            && read.slow() == ["slow"]
            && full.bench_left_out == 2
            && quick.bench_left_out == 2
            && quick.left_out == 1
            && full.tests == 1,
        &(read.bench(), full.bench_left_out, quick.bench_left_out),
    );
    c.check(
        "runner: --bench finds a test program's bench tests in its list of tests (Rust's test runner's JSON lines), by \
         name",
        rust::listed_bench(LISTED) == ["measures"],
        &rust::listed_bench(LISTED),
    );
    let (lines, code) =
        end_lines(&[part("fit", 3, 2, 1.0)], &End { seconds: 3.0, bench_left_out: 2, ..End::default() });
    c.check(
        "runner: a run that left bench tests out says how many in a note before the last line, which still says \"All \
         checks passed.\" (they are measurements, not checks the run missed)",
        lines
            == [
                "3 checks, 2 tests, 1 part, 3.0 s",
                "note: 2 bench tests left out: measurements, run on demand with --bench",
                "All checks passed.",
            ]
            && code == 0,
        &lines,
    );
    let bench = cli::parse(&args("--bench")).unwrap();
    let timed = cli::parse(&args("--bench --timeout 2")).unwrap();
    let refused = [cli::parse(&args("--bench --quick")).err(), cli::parse(&args("--bench=yes")).err()];
    let none = |_: &str| None;
    let given = |k: &str| (k == "AUTOEQSTUDIO_MAX_WORKERS").then(|| "3".to_owned());
    c.check(
        "runner: --bench runs one test program at a time, one test at a time with every processor a worker (what is \
         set already is kept), and with no time limit unless --timeout is given; with --quick it is refused",
        bench.bench
            && bench.limit() == Duration::MAX
            && timed.limit() == Duration::from_secs(120)
            && check::run::jobs_for(&Options { jobs: Some(3), ..bench.clone() }, 32) == 1
            && check::run::bench_settings(32, &none)
                == [("RUST_TEST_THREADS", "1".to_owned()), ("AUTOEQSTUDIO_MAX_WORKERS", "32".to_owned())]
            && check::run::bench_settings(32, &given) == [("RUST_TEST_THREADS", "1".to_owned())]
            && refused
                == [
                    Some(
                        "--bench runs only the bench tests, which --quick would leave out: give one of them".to_owned(),
                    ),
                    Some("--bench takes no value".to_owned()),
                ],
        &(bench, timed, refused),
    );
}

#[test]
fn help_says_how_the_bench_tests_run() {
    let mut c = checks();
    let usage = cli::USAGE.split_whitespace().collect::<Vec<_>>().join(" ");
    c.check(
        "runner: --help says how --bench runs the bench tests: one program and one test at a time, every processor a \
         worker",
        usage.contains("--bench only the bench tests")
            && usage.contains("one program and one test at a time with every processor as a worker"),
        &usage,
    );
}
