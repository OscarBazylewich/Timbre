# A made-up project for the runner's own tests

tests\runs.rs copies these files into a test's session folder as a small Cargo workspace (`<name>.rs.txt` becomes
`rust\<name>\src\lib.rs`, with a Cargo.toml made by the test) and runs the runner on it. They are kept as `.txt`
files: they are data for the tests, not crates of this workspace, and their tests write the check log the way
testkit does (with std's own file calls, as a made-up crate can't use base).

- `kit`: the check log's lines, for the others (their tests' dev-dependency).
- `good`: tests that pass, a skipped check, a slow test (`#[ignore = "slow: …"]`) and a test that another test
  would start (any other `#[ignore]`: it fails on purpose, and the runner must never run it).
- `slow`: only slow tests, so --quick leaves it nothing to run.
- `bench`: two bench tests (`#[ignore = "bench: …"]`, which only --bench runs; one checks the settings it runs
  with), a plain test and a slow one.
- `bad`: a failed check, a failed check whose detail runs over several lines, and a plain failed assertion.
- `waits`: a test that starts a child and waits for ten minutes (ended by --timeout).
- `leaves`: a test that starts a child and leaves it running.
- `messy`: code that rustfmt would lay out differently; `lints`: code that clippy warns about.
- `docs`: doc examples, one that passes and one that fails, and a ```text block that is no example.
- `mains`: two test programs with their own main (`harness = false`, in the Cargo.toml the test makes):
  `mains-passes.rs.txt` (it logs a check and ends well) and `mains-fails.rs.txt` (it panics), each copied to
  `rust\mains\tests\<name>.rs`; its library has no tests.
