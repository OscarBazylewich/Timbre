//! Timbre's checks in one command, for the new app (what selftest.py, run_tests.py and relevant_tests.py do
//! for the Python app). From the rust folder:
//!
//! ```text
//! cargo run -p check --release -- [--quick | --bench] [--since REF] [--only PART] [--out DIR] [--ci] [--all] [--list]
//! ```
//!
//! The parts, each a line in the summary as it ends:
//! - fmt: every Rust file laid out as rustfmt.toml says (cargo fmt --check);
//! - build: the tests of every chosen crate, built once (cargo's test profile, so cargo test reuses them);
//! - one part per crate: each of its test programs run by Rust's own test runner, several programs at once, and its
//!   library's doc examples when it has any (cargo test --doc). A test's plain-words checks come from the check log
//!   that testkit writes (AUTOEQSTUDIO_CHECK_LOG), so a FAIL line names the check and its test. A test program with
//!   its own main (harness = false in its Cargo.toml) runs as cargo test runs it, with no options, and its exit code
//!   says whether it passed;
//! - clippy: no warning in any crate (cargo clippy --all-targets -- -D warnings);
//! - svelte-check, page, layout, speed, e2e: the page's type checks, its tests in jsdom, its layout tests in Edge, its
//!   speed tests there and the end-to-end tests of the app, each through its script in web\package.json ("check", "test",
//!   "test:layout", "test:speed", "e2e": page.rs says what the runner adds to each). A part whose page or script isn't made yet is skipped with its
//!   reason, never counted as passed. The e2e script finds or builds the test build it starts.
//!
//! Then the skipped checks with their reasons, the notes, after a full run the slowest parts and tests, the totals,
//! and last "All checks passed." or "<n> check(s) failed." (exit code 0 or 1; 2 for a wrong command line). The
//! logs of every part stay in --out, or in a folder in TEMP that is deleted when everything passed. At the end the
//! test sessions' folders that the run's test programs left in TEMP are deleted (testkit's sweep).
//!
//! A slow Rust test is marked `#[ignore = "slow: <why>"]`: a full run runs it, --quick leaves it out and says how
//! many it left out (with the page's layout tests and the e2e tests). A bench test, a measurement run on demand (fit's
//! whole bench against Python), is marked `#[ignore = "bench: <why>"]`: every run leaves it out and says how many,
//! but --bench, which runs only the bench tests: each test program's list of tests read first, then its bench tests,
//! one program and one test at a time with every processor as a worker of its thread pools (RUST_TEST_THREADS 1 and
//! AUTOEQSTUDIO_MAX_WORKERS, unless set), with no time limit unless --timeout is given. Any other `#[ignore]` test is
//! one that another test starts in a process of its own (it fails on purpose, or waits): the runner never runs it.
//!
//! --since REF is the chooser (relevant_tests.py's successor): only the parts that the changes since this branch
//! left REF need (chooser.rs says how a changed file chooses). Every program the runner starts runs in a Windows job
//! object of its own, so nothing a test starts outlives its part, nor the runner; a test program or page script
//! still running after --timeout minutes (30; none for the bench tests unless given) is ended with everything it
//! started.
//!
//! `cargo run -p check --release -- installer` makes Timbre's installer and its test build (installer.rs), and
//! `… -- licenses` the file of the licenses of the outside software in it (licenses.rs).

pub mod changes;
pub mod chooser;
pub mod cli;
pub mod download_all;
pub mod installer;
pub mod licenses;
pub mod page;
pub mod procs;
pub mod report;
pub mod run;
pub mod rust;
pub mod workspace;
