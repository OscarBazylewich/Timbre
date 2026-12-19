//! The project's rules, across the workspace and the page (scan\mod.rs says what each looks for). The last test
//! shows each rule catching a planted case, so none can pass by finding nothing.

mod scan;

use std::path::{Path, PathBuf};

use scan::*;
use testkit::checks;

/// The places allowed to do what a rule keeps to one place, each with its reason.
const WRITES_ALLOWED: &[(&str, &str)] = &[(
    "rust/base/src/files.rs",
    "the writer itself: every save, copy, move and delete of the app, each guarded in tests",
)];
const HTTP_ALLOWED: &[(&str, &str)] = &[(
    "rust/net/",
    "the one web client: web addresses only, time limits, offline",
)];
const WINSYS_ALLOWED: &[(&str, &str)] = &[(
    "rust/winsys/",
    "Windows' own calls, each with a stand-in in tests",
)];
const PROGRAMS_ALLOWED: &[(&str, &str)] = &[
    (
        "rust/winsys/",
        "starting the Configurator, Benchmark and the restart, recorded in tests",
    ),
    (
        "rust/check/",
        "the runner starts cargo, npm and the e2e tests",
    ),
];

/// Characters that show as nothing, known and left for their owner: (file, line, why).
const INVISIBLE_ALLOWED: &[(&str, usize, &str)] = &[(
    "rust/tools/record_curve_fixtures.py",
    125,
    "a byte-order mark in a crafted test text, written as itself (the curves unit's; written as \\ufeff, the same \
     text, this entry can go)",
)];

fn allowed(path: &Path, list: &[(&str, &str)]) -> bool {
    let r = rel(path);
    list.iter().any(|(p, _)| {
        if p.ends_with('/') {
            r.starts_with(p)
        } else {
            r == *p
        }
    })
}

/// The .rs files of every crate's folders named (src, tests…).
fn rust_files(folders: &[&str]) -> Vec<PathBuf> {
    crates()
        .iter()
        .flat_map(|(_, dir)| {
            folders
                .iter()
                .flat_map(move |f| files_under(&dir.join(f), &["rs"], &[]))
        })
        .collect()
}

fn web() -> PathBuf {
    project().join("web")
}

/// The page's own code and the built page.
fn page_files() -> Vec<PathBuf> {
    let exts = ["svelte", "ts", "js", "mjs", "css", "html", "json"];
    let mut out = files_under(&web().join("src"), &exts, &[]);
    out.extend(files_under(&web().join("dist"), &exts, &[]));
    out.extend(
        [web().join("index.html")]
            .into_iter()
            .filter(|p| p.is_file()),
    );
    out
}

fn findings(files: &[PathBuf], scan: impl Fn(&Path, &str) -> Vec<(usize, String)>) -> Vec<String> {
    files
        .iter()
        .flat_map(|f| {
            scan(f, &read(f))
                .into_iter()
                .map(move |(n, w)| format!("{}:{n}: {w}", rel(f)))
        })
        .collect()
}

#[test]
fn no_javascript_engine_in_the_build() {
    let mut c = checks();
    let lock = read(&project().join("rust").join("Cargo.lock"));
    let in_lock = js_engines(&lock);
    let in_manifests: Vec<String> = crates()
        .iter()
        .flat_map(|(name, dir)| {
            manifest_deps(&read(&dir.join("Cargo.toml")))
                .into_iter()
                .filter(|d| js_engine_name(d))
                .map(move |d| format!("{name}: {d}"))
        })
        .collect();
    c.check(
        "own code: no JavaScript engine in the build (Cargo.lock and every crate's Cargo.toml): the old code can't run \
         again under another name",
        in_lock.is_empty() && in_manifests.is_empty() && lock.contains("name = \"curves\""),
        &(in_lock, in_manifests),
    );
}

#[test]
fn none_of_squig_link_s_code() {
    let mut c = checks();
    let code = rust_files(&["src"]);
    let page = page_files();
    let words: Vec<String> = findings(&[code.clone(), page.clone()].concat(), |_, t| {
        squig_findings(t)
    });
    let includes = findings(&code, |f, t| {
        let crate_dir = crates()
            .into_iter()
            .map(|(_, d)| d)
            .find(|d| f.starts_with(d))
            .unwrap_or_default();
        outside_includes(t, f, &crate_dir)
    });
    let imports = findings(
        &page
            .iter()
            .filter(|p| p.starts_with(web().join("src")))
            .cloned()
            .collect::<Vec<_>>(),
        |f, t| page_imports_outside(t, f, &web()),
    );
    c.check(
        "own code: no file of rust\\*\\src, web\\src or the built page holds squig.link's code (its function and file names, \
         its folder app\\eq\\vendor) or includes a file from outside its own crate or page",
        words.is_empty() && includes.is_empty() && imports.is_empty() && code.iter().any(|f| f.ends_with("smooth.rs")),
        &(words, includes, imports),
    );
}

#[test]
fn every_file_written_through_base() {
    let mut c = checks();
    let files: Vec<PathBuf> = rust_files(&["src", "tests"])
        .into_iter()
        .filter(|f| !allowed(f, WRITES_ALLOWED))
        .collect();
    let found = findings(&files, |_, t| raw_writes(t));
    c.check(
        "files: every file the app writes goes through textfile's savers (whole, on the disk before its rename), but \
         the places listed with their reason",
        found.is_empty() && files.iter().any(|f| rel(f) == "rust/testkit/src/session.rs"),
        &found,
    );
}

#[test]
fn web_addresses_fetched_only_through_net() {
    let mut c = checks();
    let files: Vec<PathBuf> = rust_files(&["src"])
        .into_iter()
        .filter(|f| !allowed(f, HTTP_ALLOWED))
        .collect();
    let found = findings(&files, |_, t| http_clients(t));
    let in_manifests: Vec<String> = crates()
        .iter()
        .filter(|(name, _)| name != "net")
        .flat_map(|(name, dir)| {
            manifest_deps(&read(&dir.join("Cargo.toml")))
                .into_iter()
                .filter(|d| HTTP_CRATES.contains(&d.as_str()))
                .map(move |d| format!("{name}: {d}"))
        })
        .collect();
    c.check(
        "network: net is the only web client; no other crate fetches a web address or opens a socket",
        found.is_empty() && in_manifests.is_empty(),
        &(found, in_manifests),
    );
}

#[test]
fn registry_shell_and_programs_only_in_winsys() {
    let mut c = checks();
    let code = rust_files(&["src"]);
    let calls = findings(
        &code
            .iter()
            .filter(|f| !allowed(f, WINSYS_ALLOWED))
            .cloned()
            .collect::<Vec<_>>(),
        |_, t| winsys_calls(t),
    );
    let starts = findings(
        &code
            .iter()
            .filter(|f| !allowed(f, PROGRAMS_ALLOWED))
            .cloned()
            .collect::<Vec<_>>(),
        |_, t| program_starts(t),
    );
    let in_manifests: Vec<String> = crates()
        .iter()
        .filter(|(name, _)| name != "winsys")
        .flat_map(|(name, dir)| {
            let toml = read(&dir.join("Cargo.toml"));
            let mut bad: Vec<String> = manifest_deps(&toml)
                .into_iter()
                .filter(|d| WINSYS_CRATES.contains(&d.as_str()))
                .map(|d| format!("{name}: {d}"))
                .collect();
            if toml.contains("Win32_System_Registry") {
                bad.push(format!("{name}: the windows crate's registry part"));
            }
            bad
        })
        .collect();
    c.check(
        "windows: registry writes, opening a file, folder or web page with Windows, and starting programs happen in \
         winsys only (the runner may start its tools)",
        calls.is_empty() && starts.is_empty() && in_manifests.is_empty(),
        &(calls, starts, in_manifests),
    );
}

#[test]
fn known_folders_and_apo_s_key_only_in_winsys() {
    let mut c = checks();
    let files: Vec<PathBuf> = rust_files(&["src"])
        .into_iter()
        .filter(|f| !allowed(f, WINSYS_ALLOWED))
        .collect();
    let found = findings(&files, |_, t| known_folders_and_apo_key(t));
    c.check(
        "places: no module but winsys asks Windows for its known folders or reads Equalizer APO's registry key (the \
         places take the stand-in variables first)",
        found.is_empty(),
        &found,
    );
}

#[test]
fn no_test_changes_the_environment_or_the_current_folder() {
    let mut c = checks();
    let mut files = rust_files(&["tests"]);
    files.extend(files_under(
        &project().join("rust").join("testkit").join("src"),
        &["rs"],
        &[],
    ));
    let found = findings(&files, |_, t| env_or_cwd_changes(t));
    c.check(
        "tests: no test changes the process's variables or its current folder (tests run side by side in threads)",
        found.is_empty(),
        &found,
    );
}

#[test]
fn no_remote_content_in_the_page() {
    let mut c = checks();
    let page = page_files();
    let found = findings(&page, |_, t| remote_content(t));
    let conf = project().join("rust").join("app").join("tauri.conf.json");
    let csp = base::files::read_json(&conf).and_then(|v| {
        v.get("app")
            .and_then(|a| a.get("security"))
            .and_then(|s| s.get("csp"))
            .and_then(|c| c.as_str().map(str::to_owned))
    });
    if page.is_empty() && !conf.exists() {
        c.skipped(
            "the page (web\\) and the app's tauri.conf.json aren't built yet",
            &["page: no remote content"],
        );
        return;
    }
    let csp_wrong = csp
        .as_deref()
        .map(csp_problems)
        .unwrap_or_else(|| vec!["no content-security policy".to_owned()]);
    c.check(
        "page: no remote content (scripts, styles, pictures, fonts, frames, connections from a web address), and the \
         content-security policy allows none",
        found.is_empty() && (!conf.exists() || csp_wrong.is_empty()),
        &(found, csp_wrong),
    );
}

#[test]
fn the_app_s_texts_use_a_plain_apostrophe() {
    let mut c = checks();
    let mut files = rust_files(&["src"]);
    files.extend(files_under(
        &web().join("src"),
        &["svelte", "ts", "js", "json", "html"],
        &[],
    ));
    let found: Vec<String> = files
        .iter()
        .flat_map(|f| {
            typographic_apostrophes(&read(f))
                .into_iter()
                .map(move |n| format!("{}:{n}", rel(f)))
        })
        .collect();
    c.check("texts: no typographic apostrophe in the app's files (a plain one, as in every other message)", found.is_empty(), &found);
}

/// The project's own text files: the main folder's, and those of rust\, web\ and installer\ (not build output, not
/// node_modules, not test data: a test file may hold any bytes).
fn project_text_files() -> Vec<PathBuf> {
    let exts = [
        "rs", "toml", "md", "txt", "bat", "json", "py", "svelte", "ts", "js", "css", "html", "iss",
        "yml", "yaml", "lock",
    ];
    let skip = [
        "target",
        "node_modules",
        "dist",
        "fixtures",
        "inputs",
        ".git",
    ];
    let top = project();
    let mut out: Vec<PathBuf> = std::fs::read_dir(&top)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|e| exts.contains(&e.to_string_lossy().to_lowercase().as_str()))
        })
        .collect();
    for folder in ["rust", "web", "installer"] {
        out.extend(files_under(&top.join(folder), &exts, &skip));
    }
    out
}

#[test]
fn the_project_s_files_hold_no_control_characters() {
    let mut c = checks();
    let files = project_text_files();
    let mut bad = Vec::new();
    let mut invisible = Vec::new();
    for f in &files {
        let raw = std::fs::read(f).unwrap_or_default();
        if has_control_character(&raw) {
            bad.push(format!(
                "{}: a control character (a \\b or \\f written as one?)",
                rel(f)
            ));
        }
        if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("bat")) && bat_not_crlf(&raw) {
            bad.push(format!("{}: not CRLF", rel(f)));
        }
        for (line, what) in invisible_characters(&String::from_utf8_lossy(&raw)) {
            if !INVISIBLE_ALLOWED
                .iter()
                .any(|(p, l, _)| rel(f) == *p && line == *l)
            {
                invisible.push(format!("{}, line {line}: {what}", rel(f)));
            }
        }
    }
    c.check(
        "files: no control characters; the .bat files have CRLF line endings",
        bad.is_empty() && files.iter().any(|f| rel(f) == "rust/Cargo.toml"),
        &bad,
    );
    c.check(
        "files: no character that shows as nothing written as itself (a line or paragraph separator, a zero-width \
         space, a byte-order mark)",
        invisible.is_empty(),
        &invisible,
    );
    // (the deepest file of the build's output and of node_modules must fit under Windows' 260-character limit below
    // a main folder up to 80 characters long, as setup.bat's rule for the Python environment)
    let top = project();
    let places: Vec<PathBuf> = [
        top.join("rust").join("target"),
        top.join("web").join("node_modules"),
    ]
    .into_iter()
    .filter(|p| p.is_dir())
    .collect();
    let deepest = places
        .iter()
        .map(|p| deepest_below(&top, p))
        .max()
        .unwrap_or(0);
    let name = format!(
        "setup: the deepest package file ({deepest} characters below the main folder) fits below an 80-character main folder"
    );
    if places.is_empty() {
        c.skipped(
            "nothing is built here yet (no rust\\target, no web\\node_modules)",
            &[&name],
        );
    } else {
        c.check(&name, 81 + deepest <= 259, &deepest);
    }
}

#[test]
fn each_rule_catches_a_planted_case() {
    let mut c = checks();
    let crate_dir = Path::new(r"C:\p\rust\eqtext");
    let file = crate_dir.join("src").join("lib.rs");

    let lock = "[[package]]\nname = \"boa_engine\"\n\n[[package]]\nname = \"rquickjs-core\"\n\n[[package]]\nname = \"js-sys\"\n\n[[package]]\nname = \"v8\"\n";
    c.check(
        "rules: the JavaScript engine check finds one in a Cargo.lock (and not js-sys)",
        js_engines(lock) == ["boa_engine", "rquickjs-core", "v8"]
            && manifest_deps("[dependencies]\ndeno_core = \"1\"\n")
                .iter()
                .any(|d| js_engine_name(d)),
        &js_engines(lock),
    );

    let squig = "let rows = tsvParse(text);\nfn smooth_prep() {}\nconst F = include_str!(\"../../../app/eq/vendor/squiglink/equalizer.js\");\n// GraphTool's PANEL_GAIN_CAP\nlet x = \"app\\\\eq\\\\vendor\";";
    let fair = "squig.link's list\nlet peaking = 1; // a low shelf\nsmooth_level, scale_smoothing\nfunction loadCurves() {}\nconst SQUIGLINK_FILTERS = 20;";
    let words: Vec<String> = squig_findings(squig).into_iter().map(|(_, w)| w).collect();
    c.check(
        "rules: the squig.link check finds its function and file names and its folder, in any case and slash, and \
         leaves the app's own words alone",
        words == ["tsvparse", "smooth_prep", "equalizer.js", "eq/vendor", "vendor/squiglink", "panel_gain_cap", "eq/vendor"]
            && squig_findings(fair).is_empty(),
        &words,
    );

    let includes = "const A: &str = include_str!(\"../data/rigdata.json\");\nconst B: &[u8] = include_bytes!(\"../../curves/x.bin\");\n#[path = \"../../other/y.rs\"] mod y;\nconst C: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data/z.json\"));\nconst D: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../w.json\"));\ninclude!(concat!(env!(\"OUT_DIR\"), \"/gen.rs\"));\nconst E: &str = include_str!(MY_PATH);";
    let found: Vec<usize> = outside_includes(includes, &file, crate_dir)
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    c.check(
        "rules: the include check finds a file from outside the crate (a path up and out, #[path], the crate's folder \
         and up) and a path it can't check, and leaves the crate's own data and the build's output alone",
        found == [2, 3, 5, 7],
        &found,
    );

    let web_dir = Path::new(r"C:\p\web");
    let page = "import a from \"./lib/a\";\nimport b from '../../app/eq/vendor/x.js';\nconst c = await import(\"../../../outside.js\");\nimport \"./theme/base.css\";";
    let found: Vec<usize> =
        page_imports_outside(page, &web_dir.join("src").join("main.ts"), web_dir)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
    c.check(
        "rules: the page's import check finds a file from outside web\\",
        found == [2, 3],
        &found,
    );

    let writes = "std::fs::write(p, b);\nlet f = File::create(p)?;\nOpenOptions::new().append(true).open(p)?;\nfs::rename(a, b)?;\nfs::remove_dir_all(d)?;\nuse std::fs::{copy, read};\nf.set_len(0)?;\nlet r = std::fs::read(p)?;\nlet o = OpenOptions::new().read(true).open(p)?;\nfor e in fs::read_dir(d)? {}\n// fs::write in a comment\n";
    let kinds: Vec<String> = raw_writes(writes).into_iter().map(|(_, k)| k).collect();
    c.check(
        "files: the check finds each kind of write and none of the reads",
        kinds
            == [
                "fs::write(",
                "File::create(",
                ".append(true)",
                "fs::rename(",
                "fs::remove_dir_all(",
                "use std::fs:: of a write",
                ".set_len(",
            ],
        &kinds,
    );

    let http = "let r = ureq::get(url).call()?;\nlet s = TcpStream::connect(a)?;\nlet c = reqwest::Client::new();\nlet ok = \"a web address\";";
    let wins = "RegSetValueExW(key)\nwindows_registry::CURRENT_USER.create(\"x\")?;\nShellExecuteW(0, w!(\"open\"))\nopen::that(path)?;\nlet ok = read_value(\"x\");";
    let progs = "std::process::Command::new(\"cmd\").spawn()?;\nlet ok = \"Command\";";
    let folders = "SHGetKnownFolderPath(&FOLDERID_Documents, 0, None)\nlet k = r\"SOFTWARE\\EqualizerAPO\";\nlet ok = \"Equalizer APO\";";
    let env = "unsafe { std::env::set_var(\"A\", \"1\") };\nstd::env::set_current_dir(d)?;\nlet ok = std::env::var(\"A\");\nCommand::new(x).env(\"A\", \"1\");";
    c.check(
        "rules: the checks of one place each find a web client, a registry write, Windows' opening, a program started, \
         a known folder, APO's key and a test changing the process's variables, and leave reads alone",
        http_clients(http).len() == 3
            && winsys_calls(wins).len() == 4
            && program_starts(progs).len() == 2
            && known_folders_and_apo_key(folders).len() == 3
            && env_or_cwd_changes(env).len() == 2
            && manifest_deps("[dependencies]\nureq = \"3\"\n\n[target.'cfg(windows)'.dependencies.winreg]\nversion = \"1\"\n") == ["ureq", "winreg"],
        &(http_clients(http), winsys_calls(wins), program_starts(progs), known_folders_and_apo_key(folders), env_or_cwd_changes(env)),
    );

    let remote = "<script src=\"https://cdn.example/x.js\"></script>\n<link rel=\"stylesheet\" href=\"//fonts.example/f.css\">\n.a { background: url(https://example.invalid/p.png) }\nimport x from \"https://esm.example/x\";\nconst r = await fetch('https://example.invalid/');\nconst w = new WebSocket(\"wss://x\");";
    let fine = "<a href=\"https://sourceforge.net/projects/equalizerapo/\">Download</a>\n<img src=\"./sample.png\">\nconst text = \"measured from https://squig.link\";\nimport y from \"./y\";";
    let csp_bad = csp_problems(
        "default-src 'self'; img-src 'self' https://example.invalid; connect-src ipc: http://ipc.localhost *",
    );
    let csp_good = csp_problems(
        "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src ipc: http://ipc.localhost",
    );
    c.check(
        "rules: the page check finds remote scripts, styles, pictures, imports, fetches and sockets, and a policy that \
         allows a web address, and leaves links and the page's own files alone",
        remote_content(remote).len() == 6 && remote_content(fine).is_empty() && csp_bad.len() == 2 && csp_good.is_empty(),
        &(remote_content(remote), remote_content(fine), csp_bad),
    );

    c.check(
        "rules: the text checks find a typographic apostrophe, a control character, a .bat file without CRLF and an \
         invisible character written as itself",
        typographic_apostrophes("Couldn't\nCouldn\u{2019}t") == [2]
            && has_control_character(b"a\x08b")
            && !has_control_character(b"a\tb\r\n")
            && bat_not_crlf(b"@echo off\necho\r\n")
            && !bat_not_crlf(b"@echo off\r\n")
            && invisible_characters("a\nb\u{2028}c\n\u{FEFF}") == [(2, "a line separator"), (3, "a byte-order mark (at the start of a .bat file, cmd reads it as part of the first command)")],
        &invisible_characters("a\nb\u{2028}c\n\u{FEFF}"),
    );
}
