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

const CRATES: [&str; 8] = ["kit", "good", "bad", "waits", "leaves", "messy", "lints", "docs"];

/// The made-up project, copied into the session once per test binary: rust\Cargo.toml (every folder a crate), the
/// project's own rust-toolchain.toml and rustfmt.toml, and the crates of tests\fixtures\made-up (kit a
/// dev-dependency of the four whose tests log checks). Its tests are built once here, every crate's at a time: the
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
            let kit = if ["good", "bad", "waits", "leaves"].contains(&name) {
                "\n[dev-dependencies]\nkit = { path = \"../kit\" }\n"
            } else {
                ""
            };
            let manifest = format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n{kit}"
            );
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
    let mut command = Command::new(env!("CARGO_BIN_EXE_check"));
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
    let said = runner(made_up(), &["--only", "good", "--quick"], &session().folder("tmp d"), &[]);
    c.check(
        "runner: --quick leaves out the slow tests, says how many in a note before the last line, and then ends \
         \"All the checks that ran passed.\"",
        said.code == Some(0)
            && said.starts("ok   good: 2 checks in 2 tests (")
            && said.lines[said.lines.len() - 2..]
                == [
                    "note: --quick left out 1 slow test: run without --quick before you say you're done".to_owned(),
                    "All the checks that ran passed.".to_owned(),
                ],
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
    let none = runner(made_up(), &["--only", "svelte-check,page,layout,e2e"], &session().folder("tmp h"), &[]);
    c.check(
        "runner: a part that isn't made yet (the page, the e2e tests) is a skip line with its reason, never ok, and a \
         run of only such parts says nothing ran",
        none.code == Some(0)
            && ["svelte-check", "page", "layout", "e2e"]
                .iter()
                .all(|p| none.has(&format!("skip {p}: the page isn't made yet (no web\\package.json)")))
            && !none.starts("ok   ")
            && none.last() == "Nothing ran: no check was left to run.",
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
    let said = runner(&top, &["--only", "svelte-check,page,layout,e2e"], &session().folder("tmp i"), &[]);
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
            && said.has("skip e2e: the e2e tests aren't made yet (no \"e2e\" script in web\\package.json)")
            && said.last() == "1 check(s) failed.",
        &said.text,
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
                == ["Parts to run: fmt, build, bad, docs, good, kit, leaves, lints, messy, waits, clippy, svelte-check, \
                     page, layout, e2e"],
        &listed.text,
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
