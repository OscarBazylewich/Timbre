//! Calculate when Windows can't start its thread. In a process of its own (this test program again), whose threads each
//! ask for 70 TB of address space: Windows has 128 TB for a program, so the test's own thread starts and the next one
//! is refused. No memory is used: the space is only kept free.

mod common;

use std::os::windows::process::CommandExt;

use common::studio;
use serde_json::json;

/// The size Rust gives each thread that doesn't name its own, read once when a program's first thread starts.
const EACH_THREAD: (&str, u64) = ("RUST_MIN_STACK", 70 << 40);

#[test]
#[ignore = "run by calculate_says_why_its_thread_can_t_start, in a process of its own"]
fn calculate_with_no_thread_to_start() {
    let t = studio("no thread");
    let s = common::small(t.must("eq_state", json!({}))["settings"].clone());
    for n in ["said", "then"] {
        let said = t.ask("run_start", json!({ "mode": "best_fit", "settings": s }));
        println!("{n}: {}", said.err().unwrap_or_else(|| "it started".to_owned()));
    }
    println!("state: {}", t.must("run_state", json!({}))["status"].as_str().unwrap_or_default());
}

#[test]
fn calculate_says_why_its_thread_can_t_start() {
    let mut c = testkit::checks();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["calculate_with_no_thread_to_start", "--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .env(EACH_THREAD.0, EACH_THREAD.1.to_string())
        .env_remove("AUTOEQSTUDIO_CHECK_LOG")
        .env_remove("AUTOEQSTUDIO_KEEP_TEST_FOLDER")
        .env_remove(base::guard::TEST_ROOTS_VAR)
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let line = |name: &str| text.lines().find_map(|l| l.split_once(name)).map(|(_, w)| w.to_owned());
    let said = line("said: ");
    // (ERROR_NOT_ENOUGH_MEMORY)
    c.check(
        "calculate: when Windows can't start its thread, the error says Windows' words as 1.7.17's boxes said them \
         (“[WinError n] …”), with no “(os error n)”",
        said.as_deref() == Some(base::words::win_error(8).as_str()),
        &(&said, out.status.code(), String::from_utf8_lossy(&out.stderr)),
    );
    let (then, state) = (line("then: "), line("state: "));
    c.check(
        "calculate: a run whose thread couldn't start has ended, so the next Calculate tries again",
        said.is_some() && then == said && state.as_deref() == Some("error"),
        &(&then, &state),
    );
    c.done();
}
