//! The write guard (tests\infra\test_guard.py's write part, rebuilt for Rust): a write outside the test folders is
//! blocked before it happens and reported with the test that tried, however TEMP is spelled; a test whose blocked
//! write was swallowed still fails at its end, and so does one whose refused write came from a thread it started; a
//! test without checks fails too, there and then; a refusal no test said fails the test binary at its end; a write
//! before the test kit set the guard up is refused and fails its test; a test copy of the app guards itself; the app's
//! try-out writes in its own folder only; writes inside the session pass, and so do nowhere (nul) and a pipe's name,
//! but not a pipe's name that climbs out. Each
//! attempt is made so that, even if the guard didn't stop it, nothing would reach your PC but a probe file in TEMP or
//! in this session. The inner tests run in a process of their own (this test binary started again, its TEMP in this
//! session), so what they set up never reaches this run. (The internet's block is net's, the registry's and Windows'
//! opening's are winsys's: each comes with its module, and records what it refuses through guard::refuse, whose own
//! test is here.)

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use base::files::{self, RETRIES};
use base::guard;
use base::pyjson::{self, Value};
use testkit::{checks, session, short};

/// Where an inner test writes (given by the test that starts it).
const PROBE: &str = "AEQ_GUARD_PROBE";
const WORKER_PROBE: &str = "AEQ_GUARD_WORKER_PROBE";
const INSIDE: &str = "AEQ_GUARD_INSIDE";

/// Inner tests below run in a process of their own: this test binary again, its TEMP in `folder`, without this
/// run's check log, keep flag or roots, with `vars` added. `name`: one test's (`exact`), or the start of several
/// names, run one after the other in name order. (Whether the process passed, its output.)
fn run_inner(name: &str, exact: bool, folder: &Path, vars: &[(&str, &Path)]) -> (bool, String) {
    let tmp = folder.join("tmp");
    files::make_folder(&tmp).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([name, "--ignored", "--test-threads=1", "--nocapture"])
        .args(exact.then_some("--exact"))
        .env("TEMP", &tmp)
        .env("TMP", &tmp)
        .env_remove("AUTOEQSTUDIO_CHECK_LOG")
        .env_remove("AUTOEQSTUDIO_KEEP_TEST_FOLDER")
        .env_remove(guard::TEST_ROOTS_VAR)
        .creation_flags(0x0800_0000); // (CREATE_NO_WINDOW)
    for (k, v) in vars {
        command.env(k, v);
    }
    let out = command.output().unwrap();
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[test]
#[ignore = "run by a_write_before_the_guard_is_set_up_fails_its_test"]
fn inner_write_before_the_guard() {
    let Some(probe) = std::env::var_os(PROBE) else {
        return;
    };
    // (no checks(), no session(); the error swallowed, as the app's code may swallow it)
    let _ = files::write_atomic(Path::new(&probe), b"x");
}

#[test]
fn a_write_before_the_guard_is_set_up_fails_its_test() {
    let mut c = checks();
    let folder = session().folder("before the guard");
    let probe = folder.join("unguarded.txt");
    let (passed, out) = run_inner("inner_write_before_the_guard", true, &folder, &[(PROBE, &probe)]);
    c.check(
        "guard: a write before the test kit set the guard up (in a test that never asks for its checks or the \
         session) is refused, and its test fails",
        !passed
            && out.contains("test guard: a write before the write guard was set up")
            && out.contains("1 failed")
            && !probe.exists(),
        &short(&out),
    );
}

#[test]
#[ignore = "run by a_refusal_in_a_thread_the_test_started_fails_it"]
fn inner_refusal_in_a_worker_thread() {
    let Some(probe) = std::env::var_os(PROBE) else {
        return;
    };
    let c = checks();
    let worker = std::thread::spawn(move || {
        let _ = files::write_atomic(Path::new(&probe), b"x");
    });
    let _ = worker.join();
    c.done();
}

#[test]
fn a_refusal_in_a_thread_the_test_started_fails_it() {
    let mut c = checks();
    let folder = session().folder("worker");
    let probe = folder.join("from a thread.txt");
    let (passed, out) = run_inner("inner_refusal_in_a_worker_thread", true, &folder, &[(PROBE, &probe)]);
    c.check(
        "guard: a write refused in a thread the test started fails the test at its end, even when the error was \
         swallowed",
        !passed
            && out.contains("The test guard blocked what a test must never do")
            && out.contains(&format!("{}: a write outside the test folders", guard::NO_TEST))
            && !probe.exists(),
        &short(&out),
    );
}

// (three inner tests run in one process, one after the other in name order: a and b ask only for the session; c's
// checks open after both refusals)
#[test]
#[ignore = "run by a_refusal_in_a_test_without_checks_fails_it"]
fn inner_session_only_a_write_refused() {
    let Some(probe) = std::env::var_os(PROBE) else {
        return;
    };
    let _ = session();
    // (the error swallowed, as the app's code may swallow it)
    let _ = files::write_atomic(Path::new(&probe), b"x");
}

#[test]
#[ignore = "run by a_refusal_in_a_test_without_checks_fails_it"]
fn inner_session_only_b_a_worker_s_write_refused() {
    let Some(probe) = std::env::var_os(WORKER_PROBE) else {
        return;
    };
    let _ = session();
    std::thread::scope(|threads| {
        threads.spawn(|| {
            let _ = files::write_atomic(Path::new(&probe), b"x");
        });
    });
}

#[test]
#[ignore = "run by a_refusal_in_a_test_without_checks_fails_it"]
fn inner_session_only_c_checks_after() {
    if std::env::var_os(PROBE).is_some() {
        checks().done();
    }
}

#[test]
fn a_refusal_in_a_test_without_checks_fails_it() {
    let mut c = checks();
    let folder = session().folder("without checks");
    let (own, worker) = (folder.join("from the test.txt"), folder.join("from a worker.txt"));
    let (passed, out) = run_inner("inner_session_only_", false, &folder, &[(PROBE, &own), (WORKER_PROBE, &worker)]);
    c.check(
        "guard: a write refused in a test that asked only for the session (no checks to fail at its end), in its own \
         thread or in a worker it joins, fails that test there and then, even when the error was swallowed; a test \
         whose checks opened after both doesn't say them",
        !passed
            && out.contains("1 passed; 2 failed")
            && out.contains(
                "failures:\n    inner_session_only_a_write_refused\n    inner_session_only_b_a_worker_s_write_refused\n",
            )
            && out.contains("test inner_session_only_c_checks_after ... ok")
            && out.matches("test guard: a write outside the test folders").count() == 2
            && !own.exists()
            && !worker.exists(),
        &short(&out),
    );
}

#[test]
#[ignore = "run by a_refusal_no_test_said_fails_the_test_binary_at_its_end"]
fn inner_a_worker_s_stop_swallowed() {
    let Some(probe) = std::env::var_os(PROBE) else {
        return;
    };
    let _ = session();
    let worker = std::thread::spawn(move || {
        let _ = files::write_atomic(Path::new(&probe), b"x");
    });
    // (the worker's stop swallowed: the test itself passes)
    let _ = worker.join();
}

#[test]
fn a_refusal_no_test_said_fails_the_test_binary_at_its_end() {
    let mut c = checks();
    let folder = session().folder("said by no test");
    let probe = folder.join("from a worker.txt");
    // (the check log in a folder of its own: the inner run may write in the log's folder)
    let log = folder.join("log").join("log.jsonl");
    let (passed, out) = run_inner(
        "inner_a_worker_s_stop_swallowed",
        true,
        &folder,
        &[(PROBE, &probe), ("AUTOEQSTUDIO_CHECK_LOG", &log)],
    );
    let guard_lines: Vec<Value> = files::read(&log)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| pyjson::loads(l).ok())
        .filter(|r| r.get("event").and_then(Value::as_str) == Some("guard"))
        .collect();
    c.check(
        "guard: a write refused in a worker whose stop its test swallowed, while no test's checks were open, makes \
         the test binary fail at its end though every test passed, saying it on the error output and in the check log",
        !passed
            && out.contains("1 passed; 0 failed")
            && out.contains("test guard: the guard refused writes that no test said")
            && out.contains(&format!("{}: a write outside the test folders", guard::NO_TEST))
            && guard_lines.len() == 1
            && guard_lines[0].get("test").and_then(Value::as_str) == Some(guard::NO_TEST)
            && !probe.exists(),
        &(short(&out), guard_lines),
    );
}

#[test]
#[ignore = "run by a_test_copy_of_the_app_guards_itself"]
fn inner_a_program_s_start() {
    let (Some(inside), Some(outside)) = (std::env::var_os(INSIDE), std::env::var_os(PROBE)) else {
        return;
    };
    let on = guard::start();
    let inside = attempt(files::write_atomic(Path::new(&inside), b"x"));
    let outside = attempt(files::write_atomic(Path::new(&outside), b"x"));
    println!("on: {on}; inside: {inside}; outside: {outside}; refused: {}", guard::blocked().len());
}

#[test]
fn a_test_copy_of_the_app_guards_itself() {
    let mut c = checks();
    let folder = session().folder("a program's start");
    let (roots, out) = (folder.join("roots"), folder.join("out"));
    for f in [&roots, &out] {
        files::make_folder(f).unwrap();
    }
    let started = |name: &str, with_roots: bool| {
        let (inside, outside) = (roots.join(format!("{name}.txt")), out.join(format!("{name}.txt")));
        let mut vars = vec![(INSIDE, inside.as_path()), (PROBE, outside.as_path())];
        if with_roots {
            vars.push((guard::TEST_ROOTS_VAR, roots.as_path()));
        }
        let (_, said) = run_inner("inner_a_program_s_start", true, &folder.join(name), &vars);
        // (the test runner writes "test <name> ... " before what the test prints, on the same line)
        let line = said.lines().find_map(|l| l.find("on: ").map(|at| l[at..].to_owned())).unwrap_or_default();
        (line, outside.exists())
    };
    let test_copy = started("test copy", true);
    let as_you_run_it = started("as you run it", false);
    c.check(
        "guard: a test copy of the app (AUTOEQSTUDIO_TEST_ROOTS) guards itself from its start: writes in its folders \
         pass, others are refused; the app as you run it isn't guarded",
        test_copy == ("on: true; inside: done; outside: blocked; refused: 1".to_owned(), false)
            && as_you_run_it == ("on: false; inside: done; outside: done; refused: 0".to_owned(), true),
        &(test_copy, as_you_run_it),
    );
}

/// Windows' short (8.3) spelling of a folder that exists, e.g. C:\Users\LONGNA~1\... (the long one where the drive
/// makes no short names).
fn short_form(path: &Path) -> PathBuf {
    let out = Command::new("cmd")
        .raw_arg(format!("/d /c for %I in (\"{}\") do @echo %~sI", path.display()))
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .unwrap();
    PathBuf::from(String::from_utf8_lossy(&out.stdout).trim())
}

fn this_test() -> String {
    std::thread::current().name().unwrap_or_default().to_owned()
}

/// What an attempt gave: "blocked" for the guard's refusal, else the error, or "done".
fn attempt(r: std::io::Result<()>) -> String {
    match r {
        Ok(()) => "done".to_owned(),
        Err(e) if e.to_string().starts_with("test guard:") => "blocked".to_owned(),
        Err(e) => e.to_string(),
    }
}

#[test]
fn writes_outside_blocked() {
    let mut c = checks();
    let s = session();
    let probe = format!("aeq-guard-probe-{}", std::process::id());
    let (real_temp, short_temp) = (s.real_temp.clone(), short_form(&s.real_temp));
    let src = s.folder("guard").join("src.txt");
    files::write_atomic(&src, b"x").unwrap();
    let out = |name: &str| real_temp.join(format!("{probe}{name}"));
    let attempts: Vec<(&str, String)> = vec![
        ("a save", attempt(files::write_atomic(&out(".txt"), b"x"))),
        (
            "a save, TEMP spelled short",
            attempt(files::write_atomic(&short_temp.join(format!("{probe}-short.txt")), b"x")),
        ),
        ("an append", attempt(files::append(&out(".log"), b"x"))),
        ("a file held open", attempt(files::open_exclusive(&out(".lock")).map(drop))),
        ("a folder made", attempt(files::make_folder(&out("-dir")))),
        ("a copy", attempt(files::copy_atomic(&src, &out(".copy"), RETRIES))),
        ("a rename into", attempt(files::replace(&src, &out(".renamed")))),
        ("a move into", attempt(files::move_file(&src, &out(".moved")))),
        ("a delete", attempt(files::remove_file(&out(".never-there")))),
        ("a folder deleted", attempt(files::remove_tree(&out("-never-there")))),
        ("a read-only mark", attempt(files::set_read_only(&out(".never-there"), true))),
        ("times changed", attempt(files::set_times(&out(".never-there"), SystemTime::now(), SystemTime::now()))),
        ("the project's folder", attempt(files::write_atomic(&testkit::project().join(format!("{probe}.txt")), b"x"))),
    ];
    let blocked = guard::take_blocked(&this_test());
    let made: Vec<String> = [&real_temp, &testkit::project()]
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(&probe))
        .collect();
    c.check(
        "guard: a write outside the test folders (open, os.open, a folder made, a copy, a rename, a delete; TEMP \
         spelled either way, the project's folder) is blocked before it happens and reported with its test",
        attempts.iter().all(|(_, a)| a == "blocked")
            && made.is_empty()
            && blocked.len() == attempts.len()
            && blocked.iter().all(|b| b.test == this_test() && b.what.starts_with("a write outside the test folders")),
        &(attempts, made, blocked.first()),
    );
}

#[test]
fn a_pipe_s_name_that_climbs_out_is_refused() {
    let mut c = checks();
    let s = session();
    let probe = format!("aeq-guard-pipe-probe-{}", std::process::id());
    let out = s.real_temp.join(&probe);
    // (Windows reads ".." after \\.\pipe\ as a step up: \\.\pipe\..\C:\x is the file C:\x)
    let climbing = |end: &str| PathBuf::from(format!(r"\\.\pipe\..\{}{end}", out.display()));
    let attempts: Vec<(&str, String)> = vec![
        ("a save", attempt(files::write_atomic(&climbing(".txt"), b"x"))),
        ("an append", attempt(files::append(&climbing(".log"), b"x"))),
        ("a folder made", attempt(files::make_folder(&climbing("-dir")))),
        (
            "a save past a pipe's name",
            attempt(files::write_atomic(&PathBuf::from(format!(r"\\.\pipe\x\..\..\{}-past.txt", out.display())), b"x")),
        ),
        (
            "a save written with /",
            attempt(files::write_atomic(
                &PathBuf::from(format!("//./pipe/../{}-slash.txt", out.display()).replace('\\', "/")),
                b"x",
            )),
        ),
    ];
    let blocked = guard::take_blocked(&this_test());
    let made: Vec<String> = std::fs::read_dir(&s.real_temp)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(&probe))
        .collect();
    // (what isn't a file passes: nowhere, and a pipe's name, which no program serves here, so Windows says it isn't
    // there)
    let no_files = [
        attempt(files::append(Path::new("nul"), b"x")),
        attempt(files::append(
            &PathBuf::from(format!(r"\\.\pipe\aeq-guard-no-such-pipe-{}", std::process::id())),
            b"x",
        )),
    ];
    c.check(
        "guard: a pipe's name that climbs out of \\\\.\\pipe\\ (\\\\.\\pipe\\..\\C:\\…) names a file on the disk: it is \
         refused before anything is made, and reported with its test; nowhere (nul) and a pipe's own name pass",
        attempts.iter().all(|(_, a)| a == "blocked")
            && made.is_empty()
            && blocked.len() == attempts.len()
            && blocked.iter().all(|b| b.what.starts_with("a write outside the test folders"))
            && no_files[0] == "done"
            && no_files[1] != "blocked",
        &(attempts, made, no_files),
    );
}

#[test]
fn a_swallowed_refusal_still_fails_its_test() {
    let mut outer = checks();
    let probe = session().real_temp.join(format!("aeq-inner-probe-{}.txt", std::process::id()));
    // (the inner test: its own checks, a write the code it runs swallows, as the app's code may swallow an error)
    let said = {
        let mut inner = checks();
        let _ = files::write_atomic(&probe, b"x");
        inner.check("inner: the test itself goes on", true, &"");
        inner.finish()
    };
    let text = said.as_ref().err().cloned().unwrap_or_default();
    outer.check(
        "guard: a test whose blocked action was swallowed still fails, at its end, listing what was blocked",
        text.contains("The test guard blocked what a test must never do")
            && text.contains("a write outside the test folders")
            && !probe.exists(),
        &said,
    );
}

/// What net says when it refuses a connection while the guard is on (net words its own; this is a stand-in).
const A_CONNECTION: &str = "a connection to a host outside this PC (example.invalid:443)";

#[test]
#[ignore = "run by a_refused_attempt_of_another_kind_fails_its_test"]
fn inner_an_attempt_of_another_kind_refused() {
    if std::env::var_os(PROBE).is_some() {
        let _ = session();
        // (the error swallowed, as the app's code may swallow it)
        let _ = guard::refuse(A_CONNECTION);
    }
}

#[test]
fn a_refused_attempt_of_another_kind_fails_its_test() {
    let mut outer = checks();
    // (the part that refuses it, net or winsys, gives the error back; the code that asked may swallow it)
    let (said, error) = {
        let mut inner = checks();
        let error = guard::refuse(A_CONNECTION);
        inner.check("inner: the test itself goes on", true, &"");
        (inner.finish(), error)
    };
    let text = said.as_ref().err().cloned().unwrap_or_default();
    let folder = session().folder("another kind");
    let (passed, out) = run_inner("inner_an_attempt_of_another_kind_refused", true, &folder, &[(PROBE, &folder)]);
    outer.check(
        "guard: an attempt of another kind that the guard refuses (net's connection to a host outside this PC, \
         winsys's channel or registry write) is recorded as a refused write is: its test fails at its end even when \
         the error was swallowed, and there and then when no checks are open",
        text.contains("The test guard blocked what a test must never do")
            && text.contains(&format!("{}: {A_CONNECTION}", this_test()))
            && error.kind() == std::io::ErrorKind::PermissionDenied
            && error.to_string() == format!("test guard: {A_CONNECTION}")
            && guard::take_blocked(&this_test()).is_empty()
            && !passed
            && out.contains(&format!(
                "test guard: {A_CONNECTION} (no test's checks are open to say it at their end, so it stops here)"
            ))
            && out.contains("1 failed"),
        &(said, error, short(&out)),
    );
}

#[test]
#[ignore = "run by the_app_s_try_out_writes_in_its_own_folder_only"]
fn inner_the_try_out_s_guard() {
    let Some(beside) = std::env::var_os(PROBE).map(PathBuf::from) else {
        return;
    };
    let s = session();
    let own = s.folder("copies");
    let earlier = s.folder("allowed before");
    files::write_atomic(&earlier.join("a.txt"), b"x").unwrap();
    guard::keep_files_in(&own);
    let words = "This try-out version saves only in its own folder";
    let refused = |p: &Path| files::write_atomic(p, b"x").is_err_and(|e| e.to_string() == words) && !p.exists();
    assert!(!guard::is_on(), "the guard keeps nothing but files from the try-out");
    files::make_folder(&own.join("new")).unwrap();
    files::write_atomic(&own.join("new").join("a.txt"), b"x").unwrap();
    let ways_out = [beside.join("b.txt"), earlier.join("b.txt"), own.join("..").join("allowed before").join("c.txt")];
    assert!(ways_out.iter().all(|p| refused(p)), "a write outside its folder went through, or said something else");
    assert!(files::remove_file(&earlier.join("a.txt")).is_err() && earlier.join("a.txt").is_file());
    assert_eq!(guard::refusals(), 0, "no test's refusal");
    // (the whole session again, for its cleanup)
    guard::keep_files_in(&s.root);
}

#[test]
fn the_app_s_try_out_writes_in_its_own_folder_only() {
    let mut c = checks();
    let folder = session().folder("try-out");
    let (passed, out) = run_inner("inner_the_try_out_s_guard", true, &folder, &[(PROBE, &folder)]);
    c.check(
        "guard: the app's try-out writes in its own folder, and nowhere that was allowed before; a refused write or \
         removal changes nothing and says why; nothing but files is kept from it",
        passed && out.contains("1 passed"),
        &short(&out),
    );
}

#[test]
fn writes_in_the_session_pass_the_guard() {
    let mut c = checks();
    let s = session();
    let mine = s.folder("inside");
    let short_root = short_form(&s.root);
    let targets = [
        mine.join("in the test's folder.txt"),
        s.root.join("tmp").join("in the session.txt"),
        short_root.join("tmp").join("short spelling.txt"),
        short_form(&mine).join("short.txt"),
    ];
    let written: Vec<String> = targets.iter().map(|p| attempt(files::write_atomic(p, b"x"))).collect();
    let blocked = guard::take_blocked(&this_test());
    c.check(
        "isolation: a write under tmp_path and one under the session folder both pass the guard, spelled the long or \
         the short way (TEMP's two spellings)",
        written.iter().all(|w| w == "done") && blocked.is_empty() && mine.starts_with(&s.root),
        &(written, blocked, short_root),
    );
}
