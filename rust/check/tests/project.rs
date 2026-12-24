//! The project's own files that the runner stands behind: GitHub's workflow (the same one command as on the PC, on
//! GitHub's Windows machine), "Make installer.bat", and the AI notes' length.

use check::chooser::{READ_BY_THE_PAGE, all_parts};
use check::workspace::Workspace;
use testkit::checks;

fn read(path: &[&str]) -> String {
    let mut p = testkit::project();
    for part in path {
        p.push(part);
    }
    String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned()
}

/// The parts that each of the workflow's machines runs: its `parts: "..."`, which a \ at a line's end carries on.
fn parts_of_each_machine(workflow: &str) -> Vec<Vec<&str>> {
    let lists = workflow.split("parts: \"").skip(1).filter_map(|rest| rest.split('"').next());
    lists
        .map(|l| l.split(',').map(|part| part.trim_matches(|c: char| c == '\\' || c.is_whitespace())).collect())
        .collect()
}

#[test]
fn github_runs_the_same_one_command() {
    let mut c = checks();
    let workflow = read(&[".github", "workflows", "tests.yml"]);
    let lines: Vec<&str> = workflow.lines().map(str::trim).collect();
    let has = |line: &str| lines.contains(&line);
    let toolchain = read(&["rust", "rust-toolchain.toml"]);
    let pinned = toolchain.lines().any(|l| l.trim().starts_with("channel = \"1."));
    let missing: Vec<&str> = [
        "runs-on: windows-latest",
        "working-directory: rust",
        r#"run: cargo run -p check --release -- --ci --only "${{ matrix.parts }}" --out ../test-output"#,
        "AUTOEQSTUDIO_TIME_FACTOR: \"4\"",
        "AUTOEQSTUDIO_MAX_WORKERS: \"2\"",
        "rustup toolchain install $channel --profile minimal --component rustfmt,clippy",
        "rust/target",
        "~/.cargo/registry/cache",
        "key: rust-${{ runner.os }}-${{ matrix.name }}-${{ hashFiles('rust/rust-toolchain.toml', 'rust/Cargo.lock') }}",
        "node-version: \"26\"",
        "cache: npm",
        "run: npm ci --no-audit --no-fund",
        "if: failure() || cancelled()",
        "path: test-output",
        "retention-days: 7",
    ]
    .into_iter()
    .filter(|l| !has(l))
    .collect();
    c.check(
        "github: the workflow runs the same one command on GitHub's Windows machine (windows-latest, the \
         pinned Rust with rustfmt and clippy, Node 26, the Rust and npm caches, TIME_FACTOR 4, MAX_WORKERS 2), and \
         keeps the logs 7 days when something failed",
        missing.is_empty() && pinned && workflow.contains("Select-String -Path rust-toolchain.toml"),
        &missing,
    );
    let mut shared: Vec<&str> = parts_of_each_machine(&workflow).into_iter().flatten().collect();
    let mut every = all_parts(&Workspace::read(&testkit::project()).expect("the workspace"));
    shared.sort_unstable();
    every.sort_unstable();
    c.check(
        "github: the workflow's machines together run every part, each part on exactly one of them (a new crate goes \
         into one's list)",
        shared == every,
        &(&shared, &every),
    );
    let bat = read(&["Make installer.bat"]);
    c.check(
        "installer: \"Make installer.bat\" (a double-click) runs the one command that makes it, from its own folder",
        bat.contains("cd /d \"%~dp0rust\"") && bat.contains("cargo run -p check --release -- installer %*"),
        &bat,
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

/// The .ts files below `folder`, but the e2e tests' (every change of the program or the page runs those whole).
fn page_tests(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if entry.file_name() != "e2e" {
                out.extend(page_tests(&path));
            }
        } else if path.extension().is_some_and(|e| e == "ts") {
            out.push(path);
        }
    }
    out
}

#[test]
fn the_chooser_knows_what_the_page_s_tests_read() {
    let mut c = checks();
    let mut read = std::collections::BTreeSet::new();
    let web = testkit::project().join("web");
    for file in page_tests(&web.join("tests")) {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        // (as many "../" as the file is deep lead out of web\)
        let deep = file.strip_prefix(&web).unwrap().components().count();
        let out_of_web = format!("from \"{}", "../".repeat(deep));
        for (before, folder) in [(out_of_web.as_str(), ""), ("rustSource(\"", "rust/")] {
            for after in text.split(before).skip(1) {
                let path = after.split(['"', '?']).next().unwrap_or_default();
                read.insert(format!("{folder}{path}"));
            }
        }
    }
    let known: std::collections::BTreeSet<String> = READ_BY_THE_PAGE.iter().map(|f| (*f).to_owned()).collect();
    c.check(
        "chooser: its list of the files outside web\\ that the page's tests read is exactly what they read",
        read == known && known.iter().all(|f| testkit::project().join(f).is_file()),
        &read.symmetric_difference(&known).collect::<Vec<_>>(),
    );
}
