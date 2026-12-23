//! The chooser (relevant_tests.py's successor): from the files changed, the parts the change needs, each with its
//! first reason. How a changed file chooses (paths from the project's folder; case doesn't matter):
//!
//! - the workspace's and the page's settings, their lock files, the test kit and the samples: everything (EVERYTHING);
//! - a file that a crate's tests read (the crate's [package.metadata.check] covers): that crate;
//! - a file of a crate (its code, its fixtures, its inputs): that crate and every crate that uses it (cargo metadata),
//!   and for Rust code (.rs, Cargo.toml) fmt and clippy; a file of rust\app or rust\studio the e2e tests too
//!   (E2E_CRATES);
//! - a file of web\: svelte-check, and the page's tests that it touches (Vitest's --changed run: Vitest follows the
//!   imports), its layout and speed tests the same way, and the e2e tests;
//! - the rules crate (when there is one) for any file of rust\, web\, installer\ or the main folder itself: its scans
//!   read them all;
//! - a file outside web\ that the page's tests read, README.txt for one: all of the page's tests (READ_BY_THE_PAGE);
//! - a .py or .bat file anywhere: the rules crate, which allows only one;
//! - GitHub's files and docs\: nothing (NO_PART);
//! - a file in a folder of rust\ that isn't a crate's, and anything else: everything ("no rule covers it").
//!
//! A chosen crate's tests come with the build part (which compiles nothing when no Rust changed).

use std::collections::BTreeMap;

use crate::changes::Changes;
use crate::workspace::Workspace;

pub const FMT: &str = "fmt";
pub const BUILD: &str = "build";
pub const CLIPPY: &str = "clippy";
pub const SVELTE_CHECK: &str = "svelte-check";
pub const PAGE: &str = "page";
pub const LAYOUT: &str = "layout";
/// The page's tests that measure how long something takes.
pub const PAGE_SPEED: &str = "speed";
pub const E2E: &str = "e2e";
/// The crate of the project's rules, which reads every file of the project.
pub const RULES: &str = "rules";

/// The page's parts, in their order.
pub const PAGE_PARTS: [&str; 5] = [SVELTE_CHECK, PAGE, LAYOUT, PAGE_SPEED, E2E];

/// The crates, by folder, whose change chooses the e2e tests too: the program they start and the studio whose
/// commands they call. (Not the crates under them: those changes have their own tests, and the e2e tests are slow.)
pub const E2E_CRATES: &[&str] = &["rust/app", "rust/studio"];

/// Changes that need every part, with why.
pub const EVERYTHING: &[(&str, &str)] = &[
    ("rust/Cargo.toml", "the workspace's crates and the versions they build with"),
    ("rust/Cargo.lock", "the exact versions every crate builds with"),
    ("rust/rust-toolchain.toml", "the Rust that builds and checks everything"),
    ("rust/rustfmt.toml", "how every Rust file is laid out"),
    ("rust/.cargo/**", "the build's settings"),
    ("rust/testkit/**", "the test kit that every crate's tests use"),
    ("web/package.json", "the page's packages and scripts"),
    ("web/package-lock.json", "the exact versions of the page's packages"),
    ("web/vite.config.*", "the page's build and test settings"),
    ("web/vitest.config.*", "the page's test settings"),
    ("web/svelte.config.*", "the page's Svelte settings"),
    ("web/tsconfig*.json", "the page's TypeScript settings"),
    ("samples/**", "the sample curves that the test kit's studio and the fixtures read"),
];

/// Changes that need no part, with why.
pub const NO_PART: &[(&str, &str)] =
    &[(".github/**", "a file for GitHub"), ("docs/**", "the GitHub page's words and pictures")];

/// Files outside web\ that the page's tests read: a change to one runs all of the page's tests (Vitest's --changed run
/// doesn't follow such an import: tried 2026-12-23).
pub const READ_BY_THE_PAGE: &[&str] = &[
    "README.md",
    "README.txt",
    "rust/eqset/data/eq_apps.json",
    "rust/store/tests/fixtures/store.json",
    "rust/studio/tests/fixtures/service.json",
    "rust/winsys/tests/fixtures/winsys.json",
    "rust/databases/src/lists_sites.rs",
    "rust/find/src/answer.rs",
    "rust/studio/src/eq.rs",
];

/// Every part, in the order they are listed: fmt, build, each crate, clippy, then the page's.
pub fn all_parts(ws: &Workspace) -> Vec<String> {
    let mut parts = vec![FMT.to_owned(), BUILD.to_owned()];
    parts.extend(ws.names());
    parts.push(CLIPPY.to_owned());
    parts.extend(PAGE_PARTS.iter().map(|p| (*p).to_owned()));
    parts
}

/// What a change needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub changed: Vec<String>,
    /// Why every part is needed (empty when not).
    pub everything: Vec<String>,
    /// Each part chosen, with its first reason (when not everything).
    pub parts: BTreeMap<String, String>,
    /// Changed files that need no part, with why.
    pub none: Vec<String>,
    /// All of the page's tests are needed, not only those that Vitest finds for the changes.
    pub whole_page: bool,
}

impl Choice {
    /// The parts to run, in all_parts' order.
    pub fn chosen(&self, ws: &Workspace) -> Vec<String> {
        all_parts(ws).into_iter().filter(|p| !self.everything.is_empty() || self.parts.contains_key(p)).collect()
    }
}

/// A path pattern (from the project's folder, "/") matched: ** any number of folders (none too), * anything within
/// one name, ? one character. Case doesn't matter.
pub fn matches(pattern: &str, path: &str) -> bool {
    fn go(p: &[char], s: &[char]) -> bool {
        match p {
            [] => s.is_empty(),
            ['*', '*', '/', rest @ ..] => {
                go(rest, s) || s.iter().enumerate().any(|(i, c)| *c == '/' && go(rest, &s[i + 1..]))
            }
            ['*', '*', rest @ ..] => (0..=s.len()).any(|i| go(rest, &s[i..])),
            ['*', rest @ ..] => (0..=s.len()).take_while(|&i| i == 0 || s[i - 1] != '/').any(|i| go(rest, &s[i..])),
            ['?', rest @ ..] => matches!(s, [c, ..] if *c != '/') && go(rest, &s[1..]),
            [c, rest @ ..] => matches!(s, [d, ..] if d == c) && go(rest, &s[1..]),
        }
    }
    let p: Vec<char> = pattern.to_lowercase().replace('\\', "/").chars().collect();
    let s: Vec<char> = path.to_lowercase().replace('\\', "/").chars().collect();
    go(&p, &s)
}

fn rule<'a>(table: &'a [(&str, &str)], path: &str) -> Option<&'a str> {
    table.iter().find(|(p, _)| matches(p, path)).map(|(_, why)| *why)
}

/// The parts that these changes need.
pub fn choose(changes: &Changes, ws: &Workspace) -> Choice {
    let mut choice = Choice { changed: changes.files.clone(), ..Choice::default() };
    let has_rules = ws.get(RULES).is_some();
    for path in &changes.files {
        let low = path.to_lowercase();
        if let Some(why) = rule(EVERYTHING, path) {
            choice.everything.push(format!("{path}: {why}"));
            continue;
        }
        // (each part with its first reason, for this file)
        let mut chosen: BTreeMap<String, String> = BTreeMap::new();
        let mut add = |part: &str, why: String| {
            chosen.entry(part.to_owned()).or_insert(why);
        };
        for c in &ws.crates {
            if c.covers.iter().any(|g| matches(g, path)) {
                add(&c.name, format!("{path}, which its tests read"));
            }
        }
        if let Some(c) = ws.crate_of(path) {
            add(&c.name, path.clone());
            for user in ws.users(&c.name) {
                add(&user, format!("uses {}", c.name));
            }
            if low.ends_with(".rs") || low.ends_with("/cargo.toml") {
                add(FMT, format!("{path}: Rust code"));
                add(CLIPPY, format!("{path}: Rust code"));
            }
            if E2E_CRATES.iter().any(|r| c.rel.eq_ignore_ascii_case(r)) {
                add(E2E, path.clone());
            }
        } else if low.starts_with("web/") {
            for part in PAGE_PARTS {
                add(part, path.clone());
            }
        } else if let Some(inside) = low.strip_prefix("rust/")
            && inside.contains('/')
        {
            // (a folder of rust\ that isn't a crate: cargo stops every command of the workspace on it)
            choice.everything.push(format!("{path}: a folder of rust\\ that isn't a crate"));
            continue;
        }
        if READ_BY_THE_PAGE.iter().any(|f| f.eq_ignore_ascii_case(path)) {
            add(PAGE, format!("{path}, which its tests read"));
            choice.whole_page = true;
        }
        let read_by_rules = !low.contains('/')
            || ["rust/", "web/", "installer/"].iter().any(|f| low.starts_with(f))
            || [".py", ".bat"].iter().any(|e| low.ends_with(e));
        if has_rules && read_by_rules {
            add(RULES, format!("reads {path}"));
        }
        if chosen.is_empty() {
            if let Some(why) = rule(NO_PART, path) {
                choice.none.push(format!("{path}: {why}"));
            } else if read_by_rules {
                // (a project with no rules crate: nothing reads the main folder's files)
                choice.none.push(format!("{path}: no part reads it"));
            } else {
                choice.everything.push(format!("{path}: no rule covers it"));
            }
            continue;
        }
        if chosen.keys().any(|p| ws.get(p).is_some()) {
            chosen.entry(BUILD.to_owned()).or_insert_with(|| "the chosen crates' tests".to_owned());
        }
        for (part, why) in chosen {
            choice.parts.entry(part).or_insert(why);
        }
    }
    choice
}

/// What the chooser says before a run, and with --list: what changed, then the parts to run with their reasons (or
/// every part, with why; or none, with why).
pub fn describe(choice: &Choice, ws: &Workspace, since: &str) -> Vec<String> {
    describe_run(choice, ws, since, &choice.chosen(ws))
}

/// describe's words for the parts that `run` keeps of the choice: what the options (--only, --bench, --quick) leave
/// of it, counted and listed after them.
pub fn describe_run(choice: &Choice, ws: &Workspace, since: &str, run: &[String]) -> Vec<String> {
    let total = all_parts(ws).len();
    let mut out = vec![format!("Changed since {since}: {}", crate::report::plural(choice.changed.len(), "file"))];
    out.extend(choice.changed.iter().map(|f| format!("  {f}")));
    if !choice.everything.is_empty() {
        let shown: Vec<&str> = choice.everything.iter().take(3).map(String::as_str).collect();
        let more = choice.everything.len().saturating_sub(3);
        let more = if more > 0 { format!(" (and {more} more)") } else { String::new() };
        let parts = crate::report::plural(total, "part");
        out.push(if run.len() == total {
            format!("Every part (why: {}{more}): {parts}", shown.join("; "))
        } else {
            format!(
                "Every part (why: {}{more}): {parts}; with these options {}: {}",
                shown.join("; "),
                run.len(),
                if run.is_empty() { "none".to_owned() } else { run.join(", ") }
            )
        });
    } else if !choice.parts.is_empty() {
        out.push(format!("Parts to run: {} of {total}", run.len()));
        let width = run.iter().map(|p| p.chars().count()).max().unwrap_or(0);
        for part in run {
            let why = choice.parts.get(part).map_or("the chosen crates' tests", String::as_str);
            out.push(format!("  {part:width$}   ({why})"));
        }
        out.extend(choice.none.iter().map(|n| format!("Nothing for {n}")));
    } else {
        out.push(format!("No part for these changes ({}).", choice.none.join("; ")));
    }
    out
}
