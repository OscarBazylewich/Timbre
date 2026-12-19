//! The project's own files that the runner stands behind: GitHub's workflow for the new app (the same one command as
//! on the PC, on GitHub's Windows machine), the Python app's workflow kept beside it, and the AI notes' length
//! (tests\tools\test_notes.py, kept as a check).

use testkit::checks;

fn read(path: &[&str]) -> String {
    let mut p = testkit::project();
    for part in path {
        p.push(part);
    }
    String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned()
}

#[test]
fn github_runs_the_same_one_command() {
    let mut c = checks();
    let workflow = read(&[".github", "workflows", "new-app.yml"]);
    let lines: Vec<&str> = workflow.lines().map(str::trim).collect();
    let has = |line: &str| lines.contains(&line);
    let toolchain = read(&["rust", "rust-toolchain.toml"]);
    let pinned = toolchain.lines().any(|l| l.trim().starts_with("channel = \"1."));
    let missing: Vec<&str> = [
        "runs-on: windows-latest",
        "working-directory: rust",
        "run: cargo run -p check --release -- --ci --out ../test-output",
        "AUTOEQSTUDIO_TIME_FACTOR: \"4\"",
        "AUTOEQSTUDIO_MAX_WORKERS: \"2\"",
        "rustup toolchain install $channel --profile minimal --component rustfmt,clippy",
        "rust/target",
        "~/.cargo/registry/cache",
        "key: rust-${{ runner.os }}-${{ hashFiles('rust/rust-toolchain.toml', 'rust/Cargo.lock') }}",
        "node-version: \"26\"",
        "cache: npm",
        "run: npm ci --no-audit --no-fund",
        "if: failure()",
        "path: test-output",
        "retention-days: 7",
    ]
    .into_iter()
    .filter(|l| !has(l))
    .collect();
    c.check(
        "github: the new app's workflow runs the same one command on GitHub's Windows machine (windows-latest, the \
         pinned Rust with rustfmt and clippy, Node 26, the Rust and npm caches, TIME_FACTOR 4, MAX_WORKERS 2), and \
         keeps the logs 7 days when something failed",
        missing.is_empty() && pinned && workflow.contains("Select-String -Path rust-toolchain.toml"),
        &missing,
    );
    let python = read(&[".github", "workflows", "tests.yml"]);
    c.check(
        "github: the Python app's workflow (tests.yml) still runs its self-test, beside the new app's",
        python.contains("app\\tools\\selftest.py --out test-output") && python.contains("name: Tests"),
        &python.lines().count(),
    );
}

const NOTES: &str =
    "files: NOTES.md and WORKLOG.md short (read at the start of every session: 1,500 words at most, 5 entries)";

/// What makes the notes too long: either file over 1,500 words, the worklog over 5 entries.
fn too_long(notes: &str, worklog: &str) -> Vec<String> {
    let mut long = Vec::new();
    for (name, text) in [("NOTES.md", notes), ("WORKLOG.md", worklog)] {
        let words = text.split_whitespace().count();
        if words > 1500 {
            long.push(format!("{name}: {words} words"));
        }
    }
    let entries = worklog.matches("\n## 20").count();
    if entries > 5 {
        long.push(format!("WORKLOG.md: {entries} entries (move the oldest to WORKLOG-archive.md)"));
    }
    long
}

#[test]
fn claude_s_notes_short() {
    let mut c = checks();
    // (the check on made-up notes first: it proves itself in a worktree and on GitHub too, where the notes aren't)
    let words = |n: usize| "word ".repeat(n);
    let entries = |n: usize| format!("# Worklog\n{}", "\n## 2026-12-19\nwhat was done\n".repeat(n));
    c.check(
        "files: the notes' length check finds notes that are too long (over 1,500 words in either file, a sixth \
         worklog entry), and lets notes at the limits through",
        too_long(&words(1500), &entries(5)).is_empty()
            && too_long(&words(1501), "") == ["NOTES.md: 1501 words"]
            && too_long("", &words(1501)) == ["WORKLOG.md: 1501 words"]
            && too_long("", &entries(6)) == ["WORKLOG.md: 6 entries (move the oldest to WORKLOG-archive.md)"],
        &too_long(&words(1501), &entries(6)),
    );
    // (on the developer's PC only: git leaves the AI notes out, so a worktree or GitHub has none)
    if !testkit::project().join("NOTES.md").is_file() {
        c.skipped("no NOTES.md here (the AI notes are on the developer's PC only: git leaves them out)", &[NOTES]);
        return;
    }
    let long = too_long(&read(&["NOTES.md"]), &read(&[".claude", "notes", "WORKLOG.md"]));
    c.check(NOTES, long.is_empty(), &long);
}
