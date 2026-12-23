//! The chooser (tests\infra\test_relevant.py, rebuilt for the new runner): how each kind of changed file chooses its
//! parts, on a made-up workspace; git's list of changes on a made-up repository; and --since with --list through the
//! program itself.

use std::collections::BTreeSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use base::files;
use check::changes::{self, Changes};
use check::chooser::{self, Choice, choose, describe, describe_run, matches};
use check::workspace::{Crate, Workspace};
use testkit::{checks, session};

fn krate(name: &str, uses: &[&str], covers: &[&str]) -> Crate {
    Crate {
        name: name.to_owned(),
        dir: PathBuf::from(format!(r"C:\p\rust\{name}")),
        rel: format!("rust/{name}"),
        uses: uses.iter().map(|u| (*u).to_owned()).collect(),
        covers: covers.iter().map(|c| (*c).to_owned()).collect(),
        lib: true,
    }
}

/// kit is used by good and bad, app uses good (so kit's users reach app through good); check's tests read the new
/// app's workflow; rules reads every file.
fn made_up() -> Workspace {
    Workspace {
        crates: vec![
            krate("app", &["good"], &[]),
            krate("bad", &["kit"], &[]),
            krate("check", &[], &[".github/workflows/new-app.yml"]),
            krate("good", &["kit"], &[]),
            krate("kit", &[], &[]),
            krate("rules", &[], &[]),
        ],
    }
}

fn chosen(files: &[&str]) -> Choice {
    choose(&Changes::of(Path::new(r"C:\p"), files), &made_up())
}

fn parts(choice: &Choice) -> BTreeSet<&str> {
    choice.parts.keys().map(String::as_str).collect()
}

fn set<'a>(names: &[&'a str]) -> BTreeSet<&'a str> {
    names.iter().copied().collect()
}

#[test]
fn how_a_change_chooses() {
    let mut c = checks();
    let kit = chosen(&["rust/kit/src/lib.rs"]);
    c.check(
        "chooser: a changed crate chooses its tests and those of every crate that uses it (through others too), the \
         build, fmt and clippy for Rust code, and the rules",
        parts(&kit) == set(&["app", "bad", "build", "clippy", "fmt", "good", "kit", "rules"])
            && kit.parts["kit"] == "rust/kit/src/lib.rs"
            && kit.parts["app"] == "uses kit"
            && kit.parts["fmt"] == "rust/kit/src/lib.rs: Rust code"
            && kit.everything.is_empty(),
        &kit.parts,
    );
    let data = chosen(&["rust/good/tests/fixtures/good.json"]);
    c.check(
        "chooser: a crate's data file (a fixture, an input) chooses that crate and its users, without fmt or clippy",
        parts(&data) == set(&["app", "build", "good", "rules"]),
        &data.parts,
    );
    let workflow = chosen(&[".github/workflows/new-app.yml"]);
    let nothing = chosen(&[".github/workflows/tests.yml", "docs/index.md", "app/eq/engines.py", "tests/eq/test_x.py"]);
    c.check(
        "chooser: a file a crate's tests read (its covers) chooses that crate; GitHub's other files, docs, the Python \
         app and its tests choose nothing",
        parts(&workflow) == set(&["build", "check"])
            && workflow.parts["check"] == ".github/workflows/new-app.yml, which its tests read"
            && nothing.parts.is_empty()
            && nothing.everything.is_empty()
            && nothing.none.len() == 4
            && nothing.none[2] == "app/eq/engines.py: the Python app (its own tests check it until the switch)",
        &(&workflow.parts, &nothing.none),
    );
    let everything = [
        "rust/testkit/src/session.rs",
        "rust/Cargo.toml",
        "rust/Cargo.lock",
        "rust/rust-toolchain.toml",
        "rust/.cargo/config.toml",
        "web/package.json",
        "web/package-lock.json",
        "web/vite.config.ts",
        "web/tsconfig.json",
        "samples/targets/x.csv",
    ];
    let every: Vec<usize> = everything.iter().map(|f| chosen(&[f]).everything.len()).collect();
    c.check(
        "chooser: the test kit, the workspace's and the page's settings and lock files, and the samples choose \
         everything",
        every.iter().all(|n| *n == 1)
            && chosen(&["rust/Cargo.lock"]).everything
                == ["rust/Cargo.lock: the exact versions every crate builds with"]
            && chosen(&["rust/Cargo.lock"]).chosen(&made_up()) == chooser::all_parts(&made_up()),
        &every,
    );
    let page = chosen(&["web/src/App.svelte"]);
    c.check(
        "chooser: a page file chooses svelte-check, the page's tests it touches, its layout, speed and e2e tests, \
         and the rules, which read the page (their build compiles nothing: no Rust changed), but neither fmt nor clippy",
        parts(&page) == set(&["build", "e2e", "layout", "page", "rules", "speed", "svelte-check"]),
        &page.parts,
    );
    // (the program the e2e tests start, and the studio whose commands they call: a made-up workspace with both)
    let shell = |file: &str| {
        let mut ws = made_up();
        ws.crates.push(krate("studio", &["good"], &[]));
        choose(&Changes::of(Path::new(r"C:\p"), &[file]), &ws)
    };
    let (app, studio, good) =
        (shell("rust/app/src/main.rs"), shell("rust/studio/tests/x.rs"), shell("rust/good/src/lib.rs"));
    c.check(
        "chooser: a change to the program (rust\\app) or to the studio under it (rust\\studio) chooses the e2e tests \
         too, which start that program, but not the page's other parts; a change to a crate they use doesn't",
        app.parts.get(chooser::E2E).map(String::as_str) == Some("rust/app/src/main.rs")
            && studio.parts.get(chooser::E2E).map(String::as_str) == Some("rust/studio/tests/x.rs")
            && !good.parts.contains_key(chooser::E2E)
            && good.parts.contains_key("app")
            && [chooser::SVELTE_CHECK, chooser::PAGE, chooser::LAYOUT, chooser::PAGE_SPEED]
                .iter()
                .all(|p| !app.parts.contains_key(*p) && !studio.parts.contains_key(*p)),
        &(&app.parts, &studio.parts, &good.parts),
    );
    let read = chosen(&["README.md", "rust/tools/record_x.py", "installer/AutoEQ Studio.iss"]);
    let unknown = chosen(&["elsewhere/notes.xyz"]);
    let not_a_crate = chosen(&["rust/newthing/src/lib.rs"]);
    c.check(
        "chooser: a file of the main folder, of rust\\tools or of installer\\ chooses the rules (they read every file); \
         a file no rule covers, or a folder of rust\\ that isn't a crate, chooses everything",
        parts(&read) == set(&["build", "rules"])
            && read.parts["rules"] == "reads README.md"
            && unknown.everything == ["elsewhere/notes.xyz: no rule covers it"]
            && not_a_crate.everything == ["rust/newthing/src/lib.rs: a folder of rust\\ that isn't a crate"],
        &(&read.parts, &unknown.everything, &not_a_crate.everything),
    );
    let several = chosen(&["rust/bad/src/lib.rs", "web/src/main.ts", "rust/kit/Cargo.toml"]);
    c.check(
        "chooser: several changes choose the union of their parts, each with the first reason found",
        parts(&several)
            == set(&[
                "app",
                "bad",
                "build",
                "clippy",
                "e2e",
                "fmt",
                "good",
                "kit",
                "layout",
                "page",
                "rules",
                "speed",
                "svelte-check",
            ])
            && several.parts["bad"] == "rust/bad/src/lib.rs"
            && several.parts["rules"] == "reads rust/bad/src/lib.rs"
            && several.parts["page"] == "web/src/main.ts",
        &several.parts,
    );
}

#[test]
fn the_project_s_own_covers_lists() {
    let mut c = checks();
    // (this project's crates as the runner reads them: cargo metadata, each crate's covers list among them)
    let project = testkit::project();
    let read = Workspace::read(&project);
    let ws = read.clone().unwrap_or_default();
    let one = |file: &str| choose(&Changes::of(&project, &[file]), &ws);
    let (lists, sites) = (one("tests/fixtures/db/databases.json"), one("tests/fixtures/db/squigsites.json"));
    let (readme, workflow) = (one("tests/fixtures/db/README.txt"), one(".github/workflows/new-app.yml"));
    c.check(
        "chooser: this project's covers lists, read through cargo metadata: the Python tests' small database lists \
         choose testkit (its isolation check compares them with its own), the new app's workflow chooses check, and \
         another file of the Python tests chooses nothing",
        parts(&lists) == set(&["build", "testkit"])
            && lists.parts["testkit"] == "tests/fixtures/db/databases.json, which its tests read"
            && parts(&sites) == set(&["build", "testkit"])
            && readme.parts.is_empty()
            && readme.everything.is_empty()
            && readme.none == ["tests/fixtures/db/README.txt: the Python app's tests"]
            && parts(&workflow) == set(&["build", "check"]),
        &(read.err(), &lists.parts, &sites.parts, &readme.none, &workflow.parts),
    );
}

#[test]
fn path_patterns() {
    let mut c = checks();
    let cases = [
        ("rust/testkit/**", "rust/testkit/src/lib.rs", true),
        ("rust/testkit/**", "rust/testkit2/x", false),
        ("samples/**", "SAMPLES/Targets/X.csv", true),
        ("web/vite.config.*", "web/vite.config.ts", true),
        ("web/vite.config.*", "web/vite.config.d/x.ts", false),
        ("web/tsconfig*.json", "web/tsconfig.node.json", true),
        ("a/**/b.txt", "a/b.txt", true),
        ("a/**/b.txt", "a/x/y/b.txt", true),
        ("a/?.txt", "a/x.txt", true),
        ("a/?.txt", "a/xy.txt", false),
        (".github/workflows/new-app.yml", ".github\\workflows\\new-app.yml", true),
    ];
    let wrong: Vec<&(&str, &str, bool)> = cases.iter().filter(|(p, s, want)| matches(p, s) != *want).collect();
    c.check(
        "chooser: path patterns: ** any folders (none too), * within one name, ? one character, case and \\ or / \
         ignored",
        wrong.is_empty(),
        &wrong,
    );
}

/// A chosen part's line: its name padded to the longest chosen name, then its reason.
fn row(part: &str, why: &str, width: usize) -> String {
    format!("  {part:width$}   ({why})")
}

#[test]
fn what_the_chooser_says() {
    let mut c = checks();
    let ws = made_up();
    let some = describe(&chosen(&["rust/bad/src/lib.rs", "docs/x.md"]), &ws, "main");
    let every = describe(&chosen(&["rust/Cargo.lock"]), &ws, "main");
    let none = describe(&chosen(&["docs/x.md"]), &ws, "main");
    // (every part chosen, and the options leave none of them)
    let left_none = describe_run(&chosen(&["rust/Cargo.lock"]), &ws, "main", &[]);
    let w = "clippy".len();
    c.check(
        "chooser: it says what changed, how many parts of how many it chose, each with its reason, and why other \
         changes need nothing (or every part, with why; or none, with why)",
        some == [
            "Changed since main: 2 files".to_owned(),
            "  rust/bad/src/lib.rs".to_owned(),
            "  docs/x.md".to_owned(),
            "Parts to run: 5 of 14".to_owned(),
            row("fmt", "rust/bad/src/lib.rs: Rust code", w),
            row("build", "the chosen crates' tests", w),
            row("bad", "rust/bad/src/lib.rs", w),
            row("rules", "reads rust/bad/src/lib.rs", w),
            row("clippy", "rust/bad/src/lib.rs: Rust code", w),
            "Nothing for docs/x.md: the GitHub page's words and pictures".to_owned(),
        ] && every.last().map(String::as_str)
            == Some("Every part (why: rust/Cargo.lock: the exact versions every crate builds with): 14 parts")
            && none.last().map(String::as_str)
                == Some("No part for these changes (docs/x.md: the GitHub page's words and pictures)."),
        &(some, every, none),
    );
    c.check(
        "chooser: when the options leave none of the parts chosen, it says \"none\" after their count, never nothing",
        left_none.last().map(String::as_str)
            == Some(
                "Every part (why: rust/Cargo.lock: the exact versions every crate builds with): 14 parts; with these \
                 options 0: none",
            ),
        &left_none,
    );
}

// ---------------------------------------------------------------- git's list of changes, and --since through the program

fn git(root: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args([
            "-c",
            "user.name=Tests",
            "-c",
            "user.email=tests@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.hooksPath=",
        ])
        .args(args)
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success())
}

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    files::make_folder(path.parent().unwrap()).unwrap();
    files::write_atomic(&path, text.as_bytes()).unwrap();
}

/// A made-up project as a git repository: two crates (good uses kit), a page file, the main folder's README.
fn made_up_repo(root: &Path) {
    write(root, "rust/Cargo.toml", "[workspace]\nmembers = [\"*\"]\nexclude = [\"target\"]\nresolver = \"3\"\n");
    let toolchain = files::read(&testkit::project().join("rust").join("rust-toolchain.toml")).unwrap();
    write(root, "rust/rust-toolchain.toml", &toolchain);
    write(root, "rust/kit/Cargo.toml", "[package]\nname = \"kit\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    write(root, "rust/kit/src/lib.rs", "//! kit\n");
    write(
        root,
        "rust/good/Cargo.toml",
        "[package]\nname = \"good\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nkit = { path = \"../kit\" }\n",
    );
    write(root, "rust/good/src/lib.rs", "//! good\n");
    write(root, "web/src/main.ts", "export {};\n");
    write(root, "README.md", "# made up\n");
    write(root, "docs/index.md", "words\n");
    write(root, ".gitignore", "*.log\nrust/target/\n");
}

#[test]
fn changes_from_git() {
    let mut c = checks();
    let names = [
        "relevant tests: git's changes are found: changed (staged or not), new, deleted and renamed files, and not the \
         ignored ones nor the ones committed",
        "relevant tests: --since REF adds what this branch committed since it left REF",
        "chooser: --since REF --list says what changed and the parts it would run, and runs nothing; an unknown REF \
         exits with 2",
        "chooser: with nothing changed since REF it says \"Nothing changed since REF: no tests to run.\" (1.7.17's \
         words) and runs nothing",
        "chooser: --since REF --list with --bench or --only counts and lists the parts left after them, the ones that \
         would run",
    ];
    let root = session().folder("repo");
    made_up_repo(&root);
    if !git(&root, &["init", "-q"]) {
        c.skipped("git isn't installed here", &names);
        return;
    }
    let program = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_check"))
            .args(args)
            .args(["--root".as_ref(), root.as_os_str()])
            .env_remove("RUSTC_BOOTSTRAP")
            .env("CARGO_NET_OFFLINE", "true")
            .env(base::guard::TEST_ROOTS_VAR, &session().root)
            .stdin(Stdio::null())
            .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let setup = git(&root, &["add", "-A"])
        && git(&root, &["commit", "-q", "-m", "start"])
        && git(&root, &["checkout", "-q", "-b", "work"]);
    let unchanged = program(&["--since", "main"]);
    c.check(
        names[3],
        setup && unchanged == (Some(0), "Nothing changed since main: no tests to run.\n".to_owned()),
        &unchanged,
    );
    write(&root, "rust/good/src/lib.rs", "//! good\n// committed on the branch\n");
    let committed = setup && git(&root, &["commit", "-q", "-am", "a change"]);
    write(&root, "rust/kit/src/lib.rs", "//! kit\n// not staged\n");
    write(&root, "web/src/main.ts", "export {};\n// staged\n");
    let staged = git(&root, &["add", "web/src/main.ts"]) && git(&root, &["mv", "docs/index.md", "docs/home.md"]);
    write(&root, "rust/kit/src/new.rs", "// new\n");
    write(&root, "debug.log", "ignored\n");
    files::remove_file(&root.join("README.md")).unwrap();
    let since_head = changes::since(&root, "HEAD").unwrap_or_default();
    let mut found = since_head.files.clone();
    found.sort();
    c.check(
        names[0],
        committed
            && staged
            && found
                == [
                    "README.md",
                    "docs/home.md",
                    "docs/index.md",
                    "rust/kit/src/lib.rs",
                    "rust/kit/src/new.rs",
                    "web/src/main.ts",
                ]
            && since_head.deleted == ["README.md", "docs/index.md"].into_iter().map(str::to_owned).collect(),
        &(&found, &since_head.deleted),
    );
    let since_main = changes::since(&root, "main").unwrap_or_default();
    c.check(
        names[1],
        since_main.files.len() == found.len() + 1 && since_main.files.iter().any(|f| f == "rust/good/src/lib.rs"),
        &since_main.files,
    );
    let (code, said) = program(&["--since", "main", "--list"]);
    let (wrong, _) = program(&["--since", "no-such-branch", "--list"]);
    let lines: Vec<String> = said.lines().map(str::to_owned).collect();
    let w = "svelte-check".len();
    let web = "web/src/main.ts";
    // (git lists the changes by name, then the new files; this project has no rules crate to read README.md)
    let want = [
        "Changed since main: 7 files".to_owned(),
        "  README.md".to_owned(),
        "  docs/home.md".to_owned(),
        "  docs/index.md".to_owned(),
        "  rust/good/src/lib.rs".to_owned(),
        "  rust/kit/src/lib.rs".to_owned(),
        "  web/src/main.ts".to_owned(),
        "  rust/kit/src/new.rs".to_owned(),
        "Parts to run: 10 of 10".to_owned(),
        row("fmt", "rust/good/src/lib.rs: Rust code", w),
        row("build", "the chosen crates' tests", w),
        row("good", "rust/good/src/lib.rs", w),
        row("kit", "rust/kit/src/lib.rs", w),
        row("clippy", "rust/good/src/lib.rs: Rust code", w),
        row("svelte-check", web, w),
        row("page", web, w),
        row("layout", web, w),
        row("speed", web, w),
        row("e2e", web, w),
        "Nothing for README.md: no part reads it".to_owned(),
        "Nothing for docs/home.md: the GitHub page's words and pictures".to_owned(),
        "Nothing for docs/index.md: the GitHub page's words and pictures".to_owned(),
    ];
    c.check(names[2], code == Some(0) && lines == want && wrong == Some(2), &said);
    // (--bench keeps the build and the crates; --only the parts named)
    let rows = |rows: &[(&str, &str)]| {
        let w = rows.iter().map(|(p, _)| p.len()).max().unwrap_or(0);
        rows.iter().map(|(p, why)| row(p, why, w)).collect::<Vec<_>>()
    };
    let lines_of = |said: &str| said.lines().skip(8).map(str::to_owned).collect::<Vec<_>>();
    let (bench_code, bench) = program(&["--since", "main", "--bench", "--list"]);
    let (only_code, only) = program(&["--since", "main", "--only", "kit,page", "--list"]);
    let bench_want = [
        vec!["Parts to run: 3 of 10".to_owned()],
        rows(&[
            ("build", "the chosen crates' tests"),
            ("good", "rust/good/src/lib.rs"),
            ("kit", "rust/kit/src/lib.rs"),
        ]),
        want[want.len() - 3..].to_vec(),
    ]
    .concat();
    let only_want = [
        vec!["Parts to run: 3 of 10".to_owned()],
        rows(&[("build", "the chosen crates' tests"), ("kit", "rust/kit/src/lib.rs"), ("page", web)]),
        want[want.len() - 3..].to_vec(),
    ]
    .concat();
    c.check(
        names[4],
        (bench_code, only_code) == (Some(0), Some(0)) && lines_of(&bench) == bench_want && lines_of(&only) == only_want,
        &(bench, only),
    );
}
