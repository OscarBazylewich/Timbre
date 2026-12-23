//! Whole runs of the runner on a made-up project (tests\infra\test_runner.py and test_selftest.py, rebuilt for the
//! new runner): the program itself, on a small Cargo workspace copied into the session (tests\fixtures\made-up), its
//! own writes kept inside the session by the write guard (AUTOEQSTUDIO_TEST_ROOTS) and its TEMP there too. Each run
//! builds the made-up crates it needs (cargo's lock lets one build at a time); its lines are read back.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use base::files;
use check::procs::{self, Job};
use testkit::{checks, seconds, session};

const CRATES: [&str; 11] =
    ["kit", "good", "bad", "waits", "leaves", "messy", "lints", "docs", "slow", "mains", "bench"];

/// mains' test programs with their own main: (name, fixture), each tests\<name>.rs.
const OWN_MAINS: [(&str, &str); 2] = [("passes", "mains-passes.rs.txt"), ("fails", "mains-fails.rs.txt")];

/// The made-up project, copied into the session once per test binary: rust\Cargo.toml (every folder a crate), the
/// project's own rust-toolchain.toml and rustfmt.toml, and the crates of tests\fixtures\made-up (kit a
/// dev-dependency of the five whose tests log checks). Its tests are built once here, every crate's at a time: the
/// runs then find them built (cargo's lock lets one build at a time, so the runs' own builds would wait in turn).
fn made_up() -> &'static Path {
    static MADE: OnceLock<PathBuf> = OnceLock::new();
    MADE.get_or_init(|| {
        let top = session().folder("made-up project");
        let rust = top.join("rust");
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("made-up");
        let ours = testkit::project().join("rust");
        files::make_folder(&rust).unwrap();
        let workspace = "[workspace]\nmembers = [\"*\"]\nexclude = [\"target\"]\nresolver = \"3\"\n";
        files::write_atomic(&rust.join("Cargo.toml"), workspace.as_bytes()).unwrap();
        for name in ["rust-toolchain.toml", "rustfmt.toml"] {
            files::copy_atomic(&ours.join(name), &rust.join(name), files::RETRIES).unwrap();
        }
        for name in CRATES {
            let dir = rust.join(name);
            files::make_folder(&dir.join("src")).unwrap();
            let kit = if ["good", "bad", "waits", "leaves", "mains", "bench"].contains(&name) {
                "\n[dev-dependencies]\nkit = { path = \"../kit\" }\n"
            } else {
                ""
            };
            let mut manifest = format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n{kit}"
            );
            if name == "mains" {
                files::make_folder(&dir.join("tests")).unwrap();
                for (program, fixture) in OWN_MAINS {
                    manifest.push_str(&format!(
                        "\n[[test]]\nname = \"{program}\"\npath = \"tests/{program}.rs\"\nharness = false\n"
                    ));
                    let to = dir.join("tests").join(format!("{program}.rs"));
                    files::copy_atomic(&fixtures.join(fixture), &to, 0).unwrap();
                }
            }
            files::write_atomic(&dir.join("Cargo.toml"), manifest.as_bytes()).unwrap();
            files::copy_atomic(&fixtures.join(format!("{name}.rs.txt")), &dir.join("src").join("lib.rs"), 0).unwrap();
        }
        // (as the runner builds them: the same command, so its own build then finds them built)
        let _ = Command::new("cargo")
            .args(["build", "--tests", "--profile", "test", "--keep-going", "--workspace", "--quiet"])
            .current_dir(&rust)
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_TERM_COLOR", "never")
            .env_remove("RUSTC_BOOTSTRAP")
            .env_remove("CARGO_TARGET_DIR")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(procs::CREATE_NO_WINDOW)
            .status();
        top
    })
}

/// What a run said: its exit code, its output, and its lines.
struct Said {
    code: Option<i32>,
    text: String,
    lines: Vec<String>,
}

impl Said {
    fn has(&self, line: &str) -> bool {
        self.lines.iter().any(|l| l == line)
    }

    fn starts(&self, start: &str) -> bool {
        self.lines.iter().any(|l| l.starts_with(start))
    }

    fn last(&self) -> &str {
        self.lines.last().map_or("", String::as_str)
    }

    /// The logs' folder the first line names.
    fn logs(&self) -> PathBuf {
        let first = self.lines.first().map_or("", String::as_str);
        let at = first.find("each part's log: ").map_or(first.len(), |i| i + "each part's log: ".len());
        PathBuf::from(first[at..].trim_end_matches(')'))
    }
}

/// The runner on `project` with these arguments, its TEMP and TMP in `temp` (its temporary logs, its sweep), its
/// writes allowed in the session only, cargo offline.
fn runner(project: &Path, args: &[&str], temp: &Path, more: &[(&str, &Path)]) -> Said {
    runner_in(None, project, args, temp, more)
}

/// runner(), started in the folder `current` (where a relative --out is read from).
fn runner_in(current: Option<&Path>, project: &Path, args: &[&str], temp: &Path, more: &[(&str, &Path)]) -> Said {
    runner_with(current, project, args, temp, more, &[])
}

/// runner(), without these variables of this process (`unset`).
fn runner_with(
    current: Option<&Path>,
    project: &Path,
    args: &[&str],
    temp: &Path,
    more: &[(&str, &Path)],
    unset: &[&str],
) -> Said {
    let mut command = Command::new(env!("CARGO_BIN_EXE_check"));
    if let Some(folder) = current {
        command.current_dir(folder);
    }
    for name in unset {
        command.env_remove(name);
    }
    command
        .args(args)
        .args(["--root".as_ref(), project.as_os_str()])
        .env("TEMP", temp)
        .env("TMP", temp)
        .env(base::guard::TEST_ROOTS_VAR, &session().root)
        .env("CARGO_NET_OFFLINE", "true")
        .env_remove("RUSTC_BOOTSTRAP")
        .env_remove("AUTOEQSTUDIO_CHECK_LOG")
        .env_remove("AUTOEQSTUDIO_TEST_OUT")
        .env_remove("AUTOEQSTUDIO_TEST_JOBS")
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("GITHUB_STEP_SUMMARY")
        .stdin(Stdio::null())
        .creation_flags(procs::CREATE_NO_WINDOW);
    for (k, v) in more {
        command.env(k, v);
    }
    let out = command.output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let lines = String::from_utf8_lossy(&out.stdout).lines().map(str::to_owned).collect();
    Said { code: out.status.code(), text, lines }
}

/// Waits (within the time factor) until none of these processes runs; the ones still running.
fn still_running(pids: &[u32]) -> Vec<u32> {
    let end = Instant::now() + seconds(10.0);
    while pids.iter().any(|p| procs::alive(*p)) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    pids.iter().copied().filter(|p| procs::alive(*p)).collect()
}

fn pids_in(file: &Path) -> Vec<u32> {
    files::read(file).unwrap_or_default().split_whitespace().filter_map(|p| p.parse().ok()).collect()
}

/// Processes a run should have ended, ended now with what they started (only when its check fails: nothing is left
/// running either way).
fn end_left_over(pids: &[u32]) {
    for pid in pids {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(procs::CREATE_NO_WINDOW)
            .status();
    }
}

#[test]
fn failures_and_the_slow_tests_of_a_full_run() {
    let mut c = checks();
    let out = session().folder("logs a");
    let said = runner(
        made_up(),
        &["--only", "good,bad", "--all", "--out", out.to_str().unwrap()],
        &session().folder("tmp a"),
        &[],
    );
    c.check(
        "test runner: a failing check's FAIL line names it and its test; the run then ends \"<n> check(s) failed.\" \
         with exit code 1",
        said.has("FAIL bad: made-up: deliberately failing  (on purpose)  [tests::broken]")
            && said.has("FAIL bad: the test failed: assertion `left == right` failed: one and one ⏎ left: 2 ⏎ right: 3  [tests::plain]")
            && said.last() == "3 check(s) failed."
            && said.code == Some(1),
        &said.text,
    );
    c.check(
        "test runner: a failed check whose detail runs over several lines (Ruff's report) is one FAIL line, the \
         detail on it, and counted once",
        said.lines.iter().filter(|l| l.contains("a report over several lines")).count() == 2
            && said.has(
                "FAIL bad: made-up: a report over several lines  (first line ⏎ second line ⏎ Found 1 error.)  \
                 [tests::broken]",
            ),
        &said.text,
    );
    c.check(
        "runner: each crate's tests run in its test programs, built once by the build part, and each part says ok or \
         FAIL; a full run also runs the slow tests (#[ignore = \"slow: …\"]) and never a test that another test starts \
         (any other #[ignore])",
        said.starts("ok   build: the tests of 2 crates built (")
            && said.starts("ok   good: 3 checks in 3 tests (")
            && said.has("ok   made-up: slow one")
            && !said.text.contains("an inner test")
            && said.starts("7 checks, 6 tests, 3 parts, "),
        &said.text,
    );
    let kept =
        ["good.good.lib.txt", "good.good.lib.jsonl", "good.good.lib.slow.jsonl", "bad.bad.lib.jsonl", "build.txt"];
    c.check(
        "test runner: --out keeps the logs there (each part's output and check log), and --all shows every check's \
         own line",
        kept.iter().all(|f| out.join(f).is_file())
            && said.has("ok   made-up: one")
            && said.has("FAIL made-up: deliberately failing  (on purpose)")
            && said.has("skip made-up: needs what isn't here  (no such thing here)")
            && said.has("skip good: made-up: needs what isn't here  (no such thing here)"),
        &(kept.iter().filter(|f| !out.join(f).is_file()).collect::<Vec<_>>(), &said.text),
    );
    // (made_up() built every crate's tests before the runs, as the runner builds them: cargo's messages of this run's
    // build say whether each crate was compiled again, "fresh": false)
    let built: Vec<serde_json::Value> = files::read(&out.join("build.txt"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact")
        .collect();
    let compiled: Vec<&str> =
        built.iter().filter(|m| m["fresh"] != true).filter_map(|m| m["target"]["name"].as_str()).collect();
    c.check(
        "runner: a run whose crates are built already compiles nothing again (cargo finds each one up to date), so a \
         change that isn't Rust, such as a page file, builds no Rust",
        !built.is_empty() && compiled.is_empty(),
        &(built.len(), &compiled),
    );
}

/// A small project of its own for full runs (a full run of the made-up project would run every crate, and wait for
/// the one that waits): kit and good of tests\fixtures\made-up, whose tests pass, one of them slow; no page.
fn small_project(top: &Path) {
    let rust = top.join("rust");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("made-up");
    let ours = testkit::project().join("rust");
    files::make_folder(&rust).unwrap();
    let workspace = "[workspace]\nmembers = [\"*\"]\nexclude = [\"target\"]\nresolver = \"3\"\n";
    files::write_atomic(&rust.join("Cargo.toml"), workspace.as_bytes()).unwrap();
    for name in ["rust-toolchain.toml", "rustfmt.toml"] {
        files::copy_atomic(&ours.join(name), &rust.join(name), files::RETRIES).unwrap();
    }
    for (name, uses) in [("kit", ""), ("good", "\n[dev-dependencies]\nkit = { path = \"../kit\" }\n")] {
        let dir = rust.join(name);
        files::make_folder(&dir.join("src")).unwrap();
        let manifest =
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n{uses}");
        files::write_atomic(&dir.join("Cargo.toml"), manifest.as_bytes()).unwrap();
        files::copy_atomic(&fixtures.join(format!("{name}.rs.txt")), &dir.join("src").join("lib.rs"), 0).unwrap();
    }
}

#[test]
fn the_slowest_and_every_test_s_time_after_a_full_run() {
    let mut c = checks();
    let top = session().folder("small project");
    small_project(&top);
    let (out, out_some) = (session().folder("logs p"), session().folder("logs q"));
    let full = runner(&top, &["--out", out.to_str().unwrap()], &session().folder("tmp p"), &[]);
    let some = runner(&top, &["--only", "good", "--out", out_some.to_str().unwrap()], &session().folder("tmp q"), &[]);
    // (then a page whose packages aren't installed: a full run that fails, its temporary logs kept)
    files::make_folder(&top.join("web")).unwrap();
    files::write_atomic(&top.join("web").join("package.json"), b"{\"scripts\": {\"check\": \"svelte-check\"}}\n")
        .unwrap();
    let failed = runner(&top, &[], &session().folder("tmp r"), &[]);
    let before_totals = |said: &Said| -> Vec<String> {
        let n = said.lines.len();
        said.lines[n.saturating_sub(4)..n.saturating_sub(2)].to_vec()
    };
    let times = files::read(&out.join("times.txt")).unwrap_or_default();
    // (each line "<seconds> s  <part> <test>")
    let rows: Vec<(f64, &str)> = times
        .lines()
        .filter_map(|l| l.split_once(" s  ").and_then(|(s, test)| s.trim().parse::<f64>().ok().map(|s| (s, test))))
        .collect();
    let timed: Vec<&str> = rows.iter().map(|(_, test)| *test).collect();
    let slowest = before_totals(&full);
    c.check(
        "runner: after a full run (no --since, no --only) the slowest parts and tests are named just before the \
         totals, and every test's time, the slowest first, is in times.txt when the logs are kept (--out, or the \
         temporary logs of a run that failed); a run of some parts names none and writes no times.txt",
        full.code == Some(0)
            && full.last() == "All checks passed."
            && slowest.len() == 2
            && slowest[0].starts_with("The slowest parts: ")
            && slowest[1].starts_with("The slowest tests: good tests::")
            && timed.len() == 3
            && ["good tests::one", "good tests::two", "good tests::slow_one"].iter().all(|t| timed.contains(t))
            && rows.windows(2).all(|w| w[0].0 >= w[1].0)
            && some.code == Some(0)
            && !some.starts("The slowest")
            && !out_some.join("times.txt").exists()
            && failed.code == Some(1)
            && before_totals(&failed).first().is_some_and(|l| l.starts_with("The slowest parts: "))
            && failed.logs().join("times.txt").is_file(),
        &(&times, &full.text, &some.text, &failed.text),
    );
}

/// A session folder made for the sweep: its owner.txt and owner.lock (not held: its program has ended).
fn session_like(temp: &Path, name: &str, owner: &str) -> PathBuf {
    let path = temp.join(name);
    files::make_folder(&path).unwrap();
    files::write_atomic(&path.join("owner.lock"), b"").unwrap();
    files::write_atomic(&path.join("owner.txt"), owner.as_bytes()).unwrap();
    path
}

#[test]
fn logs_deleted_when_everything_passed_and_the_test_folders_swept() {
    let mut c = checks();
    let temp = session().folder("tmp b");
    let ended = session_like(&temp, &format!("{}ended", testkit::PREFIX), "4294967294 1\n");
    let kept = session_like(&temp, &format!("{}kept", testkit::PREFIX), &format!("4294967294 1 {}\n", testkit::KEPT));
    let said = runner(made_up(), &["--only", "good"], &temp, &[]);
    let logs = said.logs();
    c.check(
        "runner: when everything passed the last line is \"All checks passed.\" with exit code 0, and the temporary \
         logs are deleted",
        said.code == Some(0)
            && said.last() == "All checks passed."
            && logs.starts_with(&temp)
            && logs.file_name().is_some_and(|n| n.to_string_lossy().starts_with("aeq-check-"))
            && !logs.exists(),
        &(&logs, &said.text),
    );
    c.check(
        "runner: at the end of a run the test sessions' folders that ended programs left in TEMP are deleted \
         (testkit's sweep), and one kept on purpose stays",
        !ended.exists() && kept.is_dir(),
        &(ended.exists(), kept.is_dir()),
    );
}

#[test]
fn logs_kept_when_something_failed_and_said_on_github() {
    let mut c = checks();
    let temp = session().folder("tmp c");
    let summary = temp.join("summary.md");
    let said = runner(made_up(), &["--only", "bad", "--ci"], &temp, &[("GITHUB_STEP_SUMMARY", &summary)]);
    let logs = said.logs();
    c.check(
        "test runner: when something failed, the temporary logs are kept and their place said; the totals count the \
         checks that ran, the tests started and the parts",
        said.code == Some(1)
            && logs.join("bad.bad.lib.txt").is_file()
            && logs.join("bad.bad.lib.jsonl").is_file()
            && said.starts(&format!("The logs are kept: {} (", logs.display()))
            && said.starts("4 checks, 3 tests, 2 parts, "),
        &said.text,
    );
    let page = files::read(&summary).unwrap_or_default();
    c.check(
        "runner: with --ci each FAIL line is also an error for GitHub's page, and the summary goes on the job's \
         summary page",
        said.has("::error title=bad::FAIL bad: made-up: deliberately failing  (on purpose)  [tests::broken]")
            && said.lines.iter().filter(|l| l.starts_with("::error ")).count() == 3
            && page.starts_with("## The new app's checks")
            && page.contains("FAIL bad: made-up: deliberately failing")
            && page.contains("3 check(s) failed."),
        &(&said.text, &page),
    );
}

#[test]
fn quick_leaves_out_the_slow_tests() {
    let mut c = checks();
    let said = runner(made_up(), &["--only", "good,slow", "--quick"], &session().folder("tmp d"), &[]);
    c.check(
        "runner: --quick leaves out the slow tests, says how many in a note before the last line, and then ends \
         \"All the checks that ran passed.\"",
        said.code == Some(0)
            && said.starts("ok   good: 2 checks in 2 tests (")
            && said.lines[said.lines.len() - 2..]
                == [
                    "note: --quick left out 3 slow tests: run without --quick before you say you're done".to_owned(),
                    "All the checks that ran passed.".to_owned(),
                ],
        &said.text,
    );
    c.check(
        "test runner: with --quick a part whose every test is slow says it has nothing to run, and that's no failure",
        said.has("ok   slow: nothing to run (every test here is slow, and --quick leaves those out)")
            && !said.starts("FAIL slow"),
        &said.text,
    );
}

#[test]
fn bench_tests_left_out_and_counted() {
    let mut c = checks();
    let said = runner(made_up(), &["--only", "bench", "--ci"], &session().folder("tmp s"), &[]);
    c.check(
        "runner: a run without --bench (--ci's too) leaves the bench tests out (#[ignore = \"bench: …\"]: measurements \
         run on demand) and says how many in a note before the last line, which still says \"All checks passed.\"",
        said.code == Some(0)
            && said.starts("ok   bench: 2 checks in 2 tests (")
            && !said.text.contains("made-up: a bench test")
            && !said.text.contains("made-up: a second bench test")
            && said.lines[said.lines.len() - 2..]
                == [
                    "note: 2 bench tests left out: measurements, run on demand with --bench".to_owned(),
                    "All checks passed.".to_owned(),
                ],
        &said.text,
    );
}

#[test]
fn bench_runs_only_the_bench_tests() {
    let mut c = checks();
    // (this test program has the settings its own runner gave it: here the bench run gives its own)
    let said = runner_with(
        None,
        made_up(),
        &["--bench", "--only", "bench,good", "--all"],
        &session().folder("tmp t"),
        &[],
        &["RUST_TEST_THREADS", "AUTOEQSTUDIO_MAX_WORKERS"],
    );
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    let first = format!(
        "Running the bench tests: 3 parts, one program and 1 test at a time with {cpus} workers, no time limit (each \
         part's log: "
    );
    c.check(
        "runner: --bench runs only the bench tests, one test program and one test at a time with every processor a \
         worker and no time limit; a crate without bench tests has nothing to run",
        said.code == Some(0)
            && said.lines.first().is_some_and(|l| l.starts_with(&first))
            && said.has("ok   made-up: a bench test runs alone with every processor a worker")
            && said.has("ok   made-up: a second bench test")
            && !said.text.contains("made-up: a plain test beside the bench tests")
            && !said.text.contains("made-up: a slow test beside the bench tests")
            && said.starts("ok   bench: 2 checks in 2 tests (")
            && said.has("ok   good: nothing to run (it has no bench tests)")
            && !said.text.contains("bench tests left out")
            && said.last() == "All checks passed.",
        &said.text,
    );
}

#[test]
fn timeout_ends_everything() {
    let mut c = checks();
    let out = session().folder("logs e");
    // (1.5 seconds, more on a busy PC: time for the test to start its child and say so, about 0.1 s here)
    let minutes = format!("{}", 0.025 * testkit::time_factor());
    let said = runner(
        made_up(),
        &["--only", "waits", "--timeout", &minutes, "--out", out.to_str().unwrap()],
        &session().folder("tmp e"),
        &[],
    );
    let pids = pids_in(&out.join("waits.pids"));
    let alive = still_running(&pids);
    // (no note of processes left running: the timeout itself ended them all, not the job's close after it)
    c.check(
        "runner: a part over --timeout is ended with everything it started (its test program and the child its test \
         started both gone), and the run says so",
        said.code == Some(1)
            && pids.len() == 2
            && alive.is_empty()
            && !said.starts("note waits:")
            && said.starts("FAIL waits: still running after ")
            && said.text.contains(
                "(--timeout), so it was ended with everything it started (still running: \
                                   tests::starts_a_child_and_waits; see ",
            ),
        &(&pids, &alive, &said.text),
    );
    end_left_over(&alive);
}

#[test]
fn a_process_left_running_is_named() {
    let mut c = checks();
    let out = session().folder("logs f");
    let said =
        runner(made_up(), &["--only", "leaves", "--out", out.to_str().unwrap()], &session().folder("tmp f"), &[]);
    let pids = pids_in(&out.join("leaves.pids"));
    let alive = still_running(&pids);
    // (a child can count as two processes: Windows' console host comes with a program that has no window)
    let noted = said.lines.iter().any(|l| {
        l.starts_with("note leaves: ")
            && l.ends_with(
                " its tests started were still running when they ended (ended now, with the part's job object)",
            )
    });
    c.check(
        "runner: a process a test leaves running is named in a note, and ended with the part's job object (the test \
         itself passed)",
        said.code == Some(0) && pids.len() == 1 && alive.is_empty() && noted,
        &(&pids, &alive, &said.text),
    );
    end_left_over(&alive);
}

#[test]
fn fmt_and_clippy() {
    let mut c = checks();
    let said = runner(made_up(), &["--only", "fmt,clippy"], &session().folder("tmp g"), &[]);
    c.check(
        "runner: fmt names each file that rustfmt would lay out differently, and clippy each warning with its file and \
         line (test_lint's successor: rustfmt, clippy)",
        said.code == Some(1)
            && said
                .has("FAIL fmt: rust\\messy\\src\\lib.rs isn't laid out as rustfmt.toml says (cargo fmt lays it out)")
            && said.has(
                "FAIL clippy: rust\\lints\\src\\lib.rs:4: writing `&Vec` instead of `&[_]` involves a new object where \
                 a slice will do (clippy::ptr_arg)",
            )
            && said.last() == "2 check(s) failed.",
        &said.text,
    );
}

#[test]
fn the_page_s_parts() {
    let mut c = checks();
    let none = runner(made_up(), &["--only", "svelte-check,page,layout,speed,e2e"], &session().folder("tmp h"), &[]);
    c.check(
        "runner: a part that isn't made yet (the page, the e2e tests) is a skip line with its reason, never ok, and a \
         run of only such parts says nothing ran",
        none.code == Some(0)
            && ["svelte-check", "page", "layout", "speed", "e2e"]
                .iter()
                .all(|p| none.has(&format!("skip {p}: the page isn't made yet (no web\\package.json)")))
            && !none.starts("ok   ")
            && none.last() == "Nothing ran: no test was left to run.",
        &none.text,
    );
    // (a page with two of its scripts and no packages installed)
    let top = session().folder("page project");
    files::make_folder(&top.join("rust")).unwrap();
    files::write_atomic(&top.join("rust").join("Cargo.toml"), b"[workspace]\nmembers = []\nresolver = \"3\"\n")
        .unwrap();
    let toolchain = testkit::project().join("rust").join("rust-toolchain.toml");
    files::copy_atomic(&toolchain, &top.join("rust").join("rust-toolchain.toml"), 0).unwrap();
    files::make_folder(&top.join("web")).unwrap();
    let scripts = "{\"scripts\": {\"check\": \"svelte-check\", \"test\": \"vitest run\"}}\n";
    files::write_atomic(&top.join("web").join("package.json"), scripts.as_bytes()).unwrap();
    let said = runner(&top, &["--only", "svelte-check,page,layout,speed,e2e"], &session().folder("tmp i"), &[]);
    c.check(
        "runner: a page whose packages aren't installed is one FAIL line saying how to install them, the page's other \
         parts wait for it, and a part whose script isn't there yet is skipped",
        said.code == Some(1)
            && said.has(
                "FAIL svelte-check: the page's packages aren't installed (no web\\node_modules): run npm ci in the web \
                 folder",
            )
            && said.has("skip page: needs the page's packages (see the FAIL line above)")
            && said.has("skip layout: web\\package.json has no \"test:layout\" script yet")
            && said.has("skip speed: web\\package.json has no \"test:speed\" script yet")
            && said.has("skip e2e: the e2e tests aren't made yet (no \"e2e\" script in web\\package.json)")
            && said.last() == "1 check(s) failed.",
        &said.text,
    );
}

/// Whether a program is in one of PATH's folders.
fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

#[test]
fn the_page_s_scripts_run_through_npm() {
    let mut c = checks();
    let names = [
        "runner: the page's parts run their scripts of web\\package.json through npm, with what the runner adds \
         (svelte-check's machine output; Vitest's JSON report, written into the logs folder), and their outputs are \
         read into the summary",
        "runner: the e2e tests' plain-words checks reach the runner through the check log it names, and are counted \
         with their tests in the part's line and the totals",
        "runner: each of the page's parts starts its script once a run: the e2e tests' script once for all of them \
         (finding or building the test build they start is that script's)",
    ];
    if !on_path("npm.cmd") {
        c.skipped("npm isn't installed here (it comes with Node, from nodejs.org)", &names);
        return;
    }
    // (a page whose scripts run tests\fixtures\page\stand-in.js.txt, beside the recorded outputs it gives back)
    let top = session().folder("npm project");
    let (rust, web) = (top.join("rust"), top.join("web"));
    files::make_folder(&rust).unwrap();
    files::write_atomic(&rust.join("Cargo.toml"), b"[workspace]\nmembers = []\nresolver = \"3\"\n").unwrap();
    let toolchain = testkit::project().join("rust").join("rust-toolchain.toml");
    files::copy_atomic(&toolchain, &rust.join("rust-toolchain.toml"), 0).unwrap();
    files::make_folder(&web.join("node_modules")).unwrap();
    let scripts = "{\"scripts\": {\"check\": \"node stand-in.js check\", \"test\": \"node stand-in.js test\", \
                   \"e2e\": \"node stand-in.js e2e\"}}\n";
    files::write_atomic(&web.join("package.json"), scripts.as_bytes()).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    for (from, to) in [
        (fixtures.join("page").join("stand-in.js.txt"), "stand-in.js"),
        (fixtures.join("svelte-check-machine.txt"), "svelte-check-machine.txt"),
        (fixtures.join("vitest-report.json"), "vitest-report.json"),
    ] {
        files::copy_atomic(&from, &web.join(to), 0).unwrap();
    }
    let out = session().folder("logs n");
    // (npm's own files, its log of each command among them, in the session: never the PC's npm folder in AppData;
    // and no look online for a newer npm)
    let npm_files = session().folder("npm files");
    let said = runner(
        &top,
        &["--only", "svelte-check,page,e2e", "--out", out.to_str().unwrap()],
        &session().folder("tmp n"),
        &[("npm_config_cache", &npm_files), ("npm_config_update_notifier", Path::new("false"))],
    );
    let args = |script: &str| {
        serde_json::from_str::<Vec<String>>(&files::read(&web.join(format!("{script}.args.json"))).unwrap_or_default())
            .unwrap_or_default()
    };
    let report = format!("--outputFile.json={}", out.join("page.json").display());
    c.check(
        names[0],
        args("check") == ["--output", "machine"]
            && args("test") == ["--reporter=default", "--reporter=json", report.as_str()]
            && said
                .has("FAIL svelte-check: web\\src\\lib\\wrong.ts:1: Type 'string' is not assignable to type 'number'.")
            && said.has(
                "FAIL page: made-up fails on purpose  (AssertionError: two and two: expected 4 to be 5 // Object.is \
                 equality)  [src\\lib\\made_up.test.ts]",
            )
            && said.lines.iter().filter(|l| l.starts_with("FAIL page: ")).count() == 2
            && said.last() == "3 check(s) failed."
            && said.code == Some(1),
        &(args("check"), args("test"), &said.text),
    );
    c.check(
        names[1],
        said.starts("ok   e2e: 2 checks in 2 tests (") && said.starts("2 checks, 9 tests, 3 parts, "),
        &said.text,
    );
    let starts: Vec<usize> = ["check", "test", "e2e"]
        .iter()
        .map(|s| files::read(&web.join(format!("{s}.starts.txt"))).map_or(0, |t| t.lines().count()))
        .collect();
    c.check(names[2], starts == [1, 1, 1], &starts);
}

/// A project of its own whose programs say what ran beside them (tests\fixtures\turns.rs.txt, turns.js.txt): the crates
/// one and two, each with a test in its library, which waits for the other crate's, and a test program `speed`; and a
/// page with speed tests, e2e tests and the script that builds their test build (`build`: whether that works).
fn project_of_turns(top: &Path, build: bool) {
    let (rust, web) = (top.join("rust"), top.join("web"));
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let ours = testkit::project().join("rust");
    files::make_folder(&rust).unwrap();
    let workspace = "[workspace]\nmembers = [\"*\"]\nexclude = [\"target\"]\nresolver = \"3\"\n";
    files::write_atomic(&rust.join("Cargo.toml"), workspace.as_bytes()).unwrap();
    files::copy_atomic(&ours.join("rust-toolchain.toml"), &rust.join("rust-toolchain.toml"), 0).unwrap();
    let turns = files::read(&fixtures.join("turns.rs.txt")).unwrap();
    for (name, other) in [("one", "two"), ("two", "one")] {
        let dir = rust.join(name);
        for folder in ["src", "tests"] {
            files::make_folder(&dir.join(folder)).unwrap();
        }
        let manifest =
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n");
        files::write_atomic(&dir.join("Cargo.toml"), manifest.as_bytes()).unwrap();
        let test = |call: &str| format!("{turns}\n#[test]\nfn runs() {{\n    {call}\n}}\n");
        let lib = test(&format!("turn(\"{name}\", Some(\"{other}\"));"));
        files::write_atomic(&dir.join("src").join("lib.rs"), lib.as_bytes()).unwrap();
        let speed = test(&format!("turn(\"{name}'s speed\", None);"));
        files::write_atomic(&dir.join("tests").join("speed.rs"), speed.as_bytes()).unwrap();
    }
    files::make_folder(&web.join("node_modules")).unwrap();
    files::make_folder(&web.join("tests").join("e2e")).unwrap();
    files::write_atomic(
        &web.join("package.json"),
        b"{\"scripts\": {\"test:speed\": \"node turns.js speed\", \"e2e\": \"node turns.js\"}}\n",
    )
    .unwrap();
    files::copy_atomic(&fixtures.join("turns.js.txt"), &web.join("turns.js"), 0).unwrap();
    let script = format!(
        "import {{ writeFileSync }} from \"node:fs\";\nwriteFileSync(\"built.txt\", \"\");\nprocess.exit({});\n",
        i32::from(!build)
    );
    files::write_atomic(&web.join("tests").join("e2e").join("build.mts"), script.as_bytes()).unwrap();
}

/// The runner on a project of turns, 4 parts at a time: what it said, and each program's line ("<name>: beside
/// <names>", the e2e tests' with whether their test build was built), in the order they ended.
fn run_turns(name: &str, build: bool, only: &str) -> (Said, Vec<String>) {
    let top = session().folder(&format!("turns {name}"));
    project_of_turns(&top, build);
    let out = session().folder(&format!("logs turns {name}"));
    let npm_files = session().folder("npm files");
    let said = runner(
        &top,
        &["--only", only, "--jobs", "4", "--out", out.to_str().unwrap()],
        &session().folder(&format!("tmp turns {name}")),
        &[("npm_config_cache", &npm_files), ("npm_config_update_notifier", Path::new("false"))],
    );
    let turns = files::read(&out.join("turns.txt")).unwrap_or_default().lines().map(str::to_owned).collect();
    (said, turns)
}

#[test]
fn speed_tests_run_with_nothing_beside_them() {
    let mut c = checks();
    let (said, turns) = run_turns("speed", true, "one,two");
    let find = |name: &str| turns.iter().position(|t| t.starts_with(&format!("{name}: ")));
    let speeds = ["one's speed", "two's speed"].map(find);
    c.check(
        "runner: a crate's test program named speed runs with nothing beside it, after the others, which run side by \
         side",
        said.code == Some(0)
            && turns.len() == 4
            && turns[..2].iter().any(|t| t != "one: beside nothing" && t != "two: beside nothing")
            && speeds.iter().all(|at| at.is_some_and(|at| at >= 2 && turns[at].ends_with(": beside nothing"))),
        &(&turns, &said.text),
    );
    c.check(
        "runner: a part with a speed test says one ok line with all its tests, and the totals count each once",
        said.starts("ok   one: 2 tests (")
            && said.starts("ok   two: 2 tests (")
            && said.starts("0 checks, 4 tests, 3 parts, "),
        &said.text,
    );
}

#[test]
fn the_page_s_speed_tests_run_with_nothing_beside_them() {
    let mut c = checks();
    let name = "runner: the page's speed tests run with nothing beside them, after the other parts";
    if !on_path("npm.cmd") {
        c.skipped("npm isn't installed here (it comes with Node, from nodejs.org)", &[name]);
        return;
    }
    // (made-up speed tests write no report of Vitest's: the part itself fails)
    let (said, turns) = run_turns("page speed", true, "one,two,speed");
    c.check(
        name,
        turns.len() == 5
            && turns.iter().any(|t| t == "speed: beside nothing")
            && turns[..2].iter().all(|t| t.starts_with("one: ") || t.starts_with("two: ")),
        &(&turns, &said.text),
    );
}

#[test]
fn e2e_tests_run_with_nothing_beside_them() {
    let mut c = checks();
    let names = [
        "runner: the e2e tests run with nothing beside them, after the other parts, and find their test build built \
         (its script ran before, beside the other parts)",
        "runner: when the e2e tests' test build doesn't build, the part is one FAIL line that names its log, and the \
         tests don't start",
    ];
    if !on_path("npm.cmd") {
        c.skipped("npm isn't installed here (it comes with Node, from nodejs.org)", &names);
        return;
    }
    let (said, turns) = run_turns("e2e", true, "one,two,e2e");
    c.check(
        names[0],
        said.code == Some(0)
            && turns.len() == 5
            && turns.iter().any(|t| t == "e2e: beside nothing, test build yes")
            && turns[..2].iter().all(|t| t.starts_with("one: ") || t.starts_with("two: "))
            && said.starts("ok   e2e: passed ("),
        &(&turns, &said.text),
    );
    let (said, turns) = run_turns("e2e fails", false, "e2e");
    c.check(
        names[1],
        said.code == Some(1)
            && turns.is_empty()
            && said.lines.iter().filter(|l| l.starts_with("FAIL ")).count() == 1
            && said.starts("FAIL e2e: the test build that the e2e tests start didn't build (exit code 1); see ")
            && said.last() == "1 check(s) failed.",
        &(&turns, &said.text),
    );
}

#[test]
fn wrong_command_lines_exit_with_2() {
    let mut c = checks();
    let temp = session().folder("tmp j");
    let not_a_project = session().folder("not a project");
    let codes: Vec<Option<i32>> = [
        vec!["--jobs", "0"],
        vec!["--timeout", "0"],
        vec!["--timeout", "soon"],
        vec!["--nothing"],
        vec!["--only", "nothing"],
    ]
    .iter()
    .map(|args| runner(made_up(), args, &temp, &[]).code)
    .chain(std::iter::once(runner(&not_a_project, &["--list"], &temp, &[]).code))
    .collect();
    let help = runner(made_up(), &["--help"], &temp, &[]);
    c.check(
        "test runner: a wrong command line (no number of parts, no minutes, an unknown option) exits with 2",
        codes == [Some(2); 6] && help.code == Some(0) && help.text.contains("--since REF"),
        &(&codes, help.code),
    );
    let listed = runner(made_up(), &["--list"], &temp, &[]);
    c.check(
        "runner: --list says which parts a run would run, and runs nothing",
        listed.code == Some(0)
            && listed.lines
                == [
                    "Parts to run: fmt, build, bad, bench, docs, good, kit, leaves, lints, mains, messy, slow, waits, \
                     clippy, svelte-check, page, layout, speed, e2e",
                ],
        &listed.text,
    );
}

#[test]
fn a_test_program_with_its_own_main() {
    let mut c = checks();
    let out = session().folder("logs o");
    let said = runner(
        made_up(),
        &["--only", "mains", "--all", "--out", out.to_str().unwrap()],
        &session().folder("tmp o"),
        &[],
    );
    let failed = said.lines.iter().filter(|l| l.starts_with("FAIL mains: ")).collect::<Vec<_>>();
    c.check(
        "runner: a test program with its own main (harness = false) runs as cargo test runs it, with no options, and \
         is judged by its exit code: one that ended with 0 passed (its checks counted), one that panicked is a FAIL \
         line with its exit code, where its output is, and its panic's words",
        failed.len() == 1
            && failed[0]
                .starts_with("FAIL mains: fails, a test program with its own main, ended with exit code 101 (see ")
            && failed[0].ends_with("mains.fails.test.txt): an own main fails on purpose")
            && files::read(&out.join("mains.fails.test.txt")).is_ok_and(|t| t.contains("an own main fails on purpose"))
            && said.has("ok   made-up: its own main ran with no options")
            && said.starts("1 check, 2 tests, 2 parts, ")
            && said.last() == "1 check(s) failed."
            && said.code == Some(1),
        &said.text,
    );
}

#[test]
fn a_timeout_too_large_to_count() {
    let mut c = checks();
    // (a run with nothing to build: the time limit is set before any part starts)
    let temp = session().folder("tmp m");
    let said = runner(made_up(), &["--only", "svelte-check", "--timeout", "1e18"], &temp, &[]);
    let left: Vec<PathBuf> = std::fs::read_dir(&temp).into_iter().flatten().flatten().map(|e| e.path()).collect();
    c.check(
        "runner: --timeout takes any number of minutes above 0, as 1.7.17's runner does: one too large to count (1e18) \
         is no time limit, never a crash, and the temporary logs go as after any run that passed",
        said.code == Some(0) && said.last() == "Nothing ran: no test was left to run." && left.is_empty(),
        &(said.code, &left, &said.text),
    );
}

#[test]
fn logs_never_inside_the_rust_folder() {
    let mut c = checks();
    // (a project of its own: a folder of logs made in the made-up project's rust folder would stop the other runs)
    let top = session().folder("out project");
    let rust = top.join("rust");
    files::make_folder(&rust).unwrap();
    let workspace = "[workspace]\nmembers = [\"*\"]\nexclude = [\"target\"]\nresolver = \"3\"\n";
    files::write_atomic(&rust.join("Cargo.toml"), workspace.as_bytes()).unwrap();
    let toolchain = testkit::project().join("rust").join("rust-toolchain.toml");
    files::copy_atomic(&toolchain, &rust.join("rust-toolchain.toml"), 0).unwrap();
    let temp = session().folder("tmp l");
    let run = |current: &Path, out: &str| {
        runner_in(Some(current), &top, &["--only", "svelte-check", "--out", out], &temp, &[])
    };
    // (the command line's own form, from the rust folder; then a folder in a crate's place, given in full)
    let relative = run(&rust, "logs");
    let in_full = rust.join("kit").join("logs");
    let absolute = run(&top, in_full.to_str().unwrap());
    let outside = run(&rust, "..\\test-output");
    c.check(
        "runner: --out inside the rust folder is refused with exit code 2 before anything is made (cargo takes each \
         folder there for a crate, so a folder of logs would stop every cargo command of the workspace); one outside \
         it, such as ..\\test-output from the rust folder, is used as given",
        relative.code == Some(2)
            && relative.text.contains("check: --out can't be inside the rust folder (")
            && absolute.code == Some(2)
            && !rust.join("logs").exists()
            && !rust.join("kit").exists()
            && outside.code == Some(0)
            && top.join("test-output").is_dir(),
        &(&relative.text, &absolute.text, &outside.text),
    );
}

#[test]
fn doc_examples_run_as_cargo_test_runs_them() {
    let mut c = checks();
    let said = runner(made_up(), &["--only", "docs"], &session().folder("tmp k"), &[]);
    c.check(
        "runner: a library's doc examples run as cargo test runs them: each is a test, a failed one a FAIL line with \
         its panic's words (a ```text block is no example)",
        said.code == Some(1)
            && said.has(
                "FAIL docs: the test failed: assertion `left == right` failed: three is three ⏎ left: 4 ⏎ right: 3  \
                 [docs\\src\\lib.rs - three (line 14)]",
            )
            && said.starts("0 checks, 2 tests, 2 parts, ")
            && said.last() == "1 check(s) failed.",
        &said.text,
    );
    let src = made_up().join("rust");
    c.check(
        "runner: only a crate whose code has doc examples gets the doc step (a fence with rustdoc's own words, or \
         none; ```text is no example)",
        check::rust::has_doc_examples(&src.join("docs").join("src"))
            && !check::rust::has_doc_examples(&src.join("good").join("src"))
            && !check::rust::has_doc_examples(&testkit::project().join("rust").join("check").join("src")),
        &said.text,
    );
}

/// Run by the job object's test, in a process of its own: it only waits.
#[test]
#[ignore = "started by inner_starts_a_child_and_waits"]
fn inner_waits() {
    std::thread::sleep(Duration::from_secs(600));
}

/// Run by the job object's test, in a process of its own: it starts a child (inner_waits), says its id, and waits.
#[test]
#[ignore = "started by job_object_ends_its_processes"]
#[allow(clippy::zombie_processes)] // (never waited for on purpose: the job ends it)
fn inner_starts_a_child_and_waits() {
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["inner_waits", "--exact", "--ignored"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    println!("child: {}", child.id());
    std::thread::sleep(Duration::from_secs(600));
}

/// A program started in a job of its own (procs::start) that starts a child: (it, its child's id, the processes the
/// job holds), once the child runs.
fn two_in_a_job() -> (procs::Started, Vec<u32>, u32) {
    use std::io::BufRead;
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["inner_starts_a_child_and_waits", "--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut started = procs::start(&mut command).unwrap();
    let out = started.child.stdout.take().unwrap();
    let child = std::io::BufReader::new(out)
        .lines()
        .map_while(Result::ok)
        .find_map(|l| l.find("child: ").and_then(|at| l[at + 7..].trim().parse::<u32>().ok()));
    let pids = [Some(started.child.id()), child].into_iter().flatten().collect();
    let active = started.job.as_ref().map_or(0, Job::active);
    (started, pids, active)
}

#[test]
fn job_object_ends_its_processes() {
    let mut c = checks();
    let (mut closed, closed_pids, closed_active) = two_in_a_job();
    let ran = closed_pids.iter().all(|p| procs::alive(*p));
    drop(closed.job.take());
    let left_after_close = still_running(&closed_pids);
    let (ended, ended_pids, _) = two_in_a_job();
    if let Some(job) = &ended.job {
        job.end();
    }
    let left_after_end = still_running(&ended_pids);
    end_left_over(&[left_after_close.clone(), left_after_end.clone()].concat());
    let _ = closed.child.wait();
    c.check(
        "test runner: a part's job object ends the processes in it when it's closed (Windows' \
         JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)",
        ran && closed_pids.len() == 2 && closed_active >= 2 && left_after_close.is_empty(),
        &(&closed_pids, closed_active, &left_after_close),
    );
    c.check(
        "runner: a part ended at --timeout (its job ended) ends every process its program started, the runner still \
         running",
        ended_pids.len() == 2 && left_after_end.is_empty(),
        &(&ended_pids, &left_after_end),
    );
}
