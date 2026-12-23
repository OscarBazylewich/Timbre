//! The project's rules, across the workspace and the page (scan\mod.rs says what each looks for). The last test
//! shows each rule catching a planted case, so none can pass by finding nothing.

mod scan;

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use scan::*;
use testkit::checks;

/// The places allowed to do what a rule keeps to one place, each with its reason.
const WRITES_ALLOWED: &[(&str, &str)] = &[
    (
        "rust/base/src/files.rs",
        "the writer itself: every save, copy, move and delete of the app, each guarded in tests",
    ),
    (
        "rust/winsys/src/instance/client.rs",
        "the one-copy channel: the words show and quit written to the running copy's pipe, no file",
    ),
    ("rust/winsys/tests/instance.rs", "the channel's checks open its pipe as a client does, no file"),
];
const HTTP_ALLOWED: &[(&str, &str)] = &[("rust/net/", "the one web client: web addresses only, time limits, offline")];
const WINSYS_ALLOWED: &[(&str, &str)] = &[("rust/winsys/", "Windows' own calls, each with a stand-in in tests")];
const PROGRAMS_ALLOWED: &[(&str, &str)] = &[
    ("rust/winsys/", "starting the Configurator, Benchmark and the restart, recorded in tests"),
    ("rust/check/", "the runner starts cargo, npm and the e2e tests"),
];
const FOLDER_VARIABLES_ALLOWED: &[(&str, &str)] = &[
    (
        "rust/base/src/places.rs",
        "the one place that turns the variables into folders, from a copy a test gives its stand-ins",
    ),
    ("rust/testkit/src/session.rs", "the test kit finds the real TEMP and home, to keep every test out of them"),
    ("rust/winsys/", "Windows' own folders, each with a stand-in in tests"),
    ("rust/net/src/proxy.rs", "reads the *_PROXY variables as urllib did, no folder"),
];
/// Who may set up the write guard: base (the guard itself) and the test kit; a program's start (a src\main.rs or
/// src\bin\ file, by the rule itself) and the guard's own tests may only call start().
const GUARD_SETUP_ALLOWED: &[(&str, &str)] = &[
    ("rust/base/src/", "the guard itself"),
    ("rust/testkit/src/", "the test kit sets the guard up in every test binary"),
];
const GUARD_START_ALLOWED: &[(&str, &str)] =
    &[("rust/testkit/tests/guard.rs", "the guard's own tests of a program's start, each in a process of its own")];

/// Files that may build in files from outside their crate: (file, the folder it takes them from, why). Data only
/// (include_bytes! and include_str!), never code.
const INCLUDES_ALLOWED: &[(&str, &str, &str)] = &[(
    "rust/winsys/src/tray/font.rs",
    "web/src/theme/fonts/",
    "the tray menu's Poppins: the page's own font files, built in, no second copy",
)];

/// Where the app's name up to 1.7.17 still stands, how often and why: a new place is counted here, or gets the new name.
const OLD_NAMES: &[(&str, usize, &str)] = &[
    ("README.md", 1, "what the app was called"),
    ("README.txt", 3, "what the app was called, and that its folders and its line keep the name"),
    ("installer/Timbre.iss", 2, "comments on what it installs over"),
    ("rust/app/src/names.rs", 2, "comments on the names that stay"),
    ("rust/backup/src/lib.rs", 1, "a backup's own id"),
    ("rust/base/src/places.rs", 3, "its folders"),
    ("rust/check/src/installer.rs", 3, "its program's and its icon's file names"),
    ("rust/check/src/installer/trial.rs", 1, "its line in Equalizer APO's config.txt"),
    ("rust/check/src/installer/trial/back.rs", 2, "what 1.7.17 logs, and its line"),
    ("rust/switcher/src/apo.rs", 4, "its folder, line and mark in Equalizer APO's config folder"),
    ("rust/switcher/src/compare.rs", 1, "a comment on what 1.7.17 did"),
    ("rust/switcher/src/rename.rs", 2, "comments on what 1.7.17 did"),
    ("rust/testkit/src/lib.rs", 12, "the recordings of 1.7.17, read under the new name"),
    ("rust/winsys/src/autostart.rs", 2, "the name of its Start with Windows value"),
    ("web/src/lib/help/help-data.json", 3, "Help says that its folders keep the name"),
];

/// Characters that show as nothing, known and left for their owner: (file, line, why).
const INVISIBLE_ALLOWED: &[(&str, usize, &str)] = &[];

fn allowed(path: &Path, list: &[(&str, &str)]) -> bool {
    let r = rel(path);
    list.iter().any(|(p, _)| if p.ends_with('/') { r.starts_with(p) } else { r == *p })
}

/// The .rs files of every crate's folders named (src, tests…).
fn rust_files(folders: &[&str]) -> Vec<PathBuf> {
    crates()
        .iter()
        .flat_map(|(_, dir)| folders.iter().flat_map(move |f| files_under(&dir.join(f), &["rs"], &[])))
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
    out.extend([web().join("index.html")].into_iter().filter(|p| p.is_file()));
    out
}

fn findings(files: &[PathBuf], scan: impl Fn(&Path, &str) -> Vec<(usize, String)>) -> Vec<String> {
    files.iter().flat_map(|f| scan(f, &read(f)).into_iter().map(move |(n, w)| format!("{}:{n}: {w}", rel(f)))).collect()
}

/// `outside_includes` of a file under `project`, less the data INCLUDES_ALLOWED lets that file build in.
fn includes_outside(text: &str, file: &Path, crate_dir: &Path, project: &Path) -> Vec<(usize, String)> {
    let name = file.strip_prefix(project).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    let allowed = |found: &str| {
        INCLUDES_ALLOWED.iter().any(|(f, folder, _)| {
            *f == name
                && ["include_bytes!( ", "include_str!( "].iter().any(|mac| {
                    found
                        .strip_prefix(mac)
                        .and_then(|t| t.strip_suffix(" is outside the crate"))
                        .is_some_and(|t| Path::new(t).starts_with(normalize(&project.join(folder))))
                })
        })
    };
    outside_includes(text, file, crate_dir).into_iter().filter(|(_, found)| !allowed(found)).collect()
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
    let words: Vec<String> = findings(&[code.clone(), page.clone()].concat(), |_, t| squig_findings(t));
    let includes = findings(&code, |f, t| {
        let crate_dir = crates().into_iter().map(|(_, d)| d).find(|d| f.starts_with(d)).unwrap_or_default();
        includes_outside(t, f, &crate_dir, &project())
    });
    let imports =
        findings(&page.iter().filter(|p| p.starts_with(web().join("src"))).cloned().collect::<Vec<_>>(), |f, t| {
            page_imports_outside(t, f, &web())
        });
    c.check(
        "own code: no file of rust\\*\\src, web\\src or the built page holds squig.link's code (its function and file names, \
         its folder app\\eq\\vendor) or includes a file from outside its own crate or page (but the data INCLUDES_ALLOWED \
         lists)",
        words.is_empty() && includes.is_empty() && imports.is_empty() && code.iter().any(|f| f.ends_with("smooth.rs")),
        &(words, includes, imports),
    );
}

#[test]
fn every_file_written_through_base() {
    let mut c = checks();
    let files: Vec<PathBuf> =
        rust_files(&["src", "tests"]).into_iter().filter(|f| !allowed(f, WRITES_ALLOWED)).collect();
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
    let files: Vec<PathBuf> = rust_files(&["src"]).into_iter().filter(|f| !allowed(f, HTTP_ALLOWED)).collect();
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
    let calls = findings(&code.iter().filter(|f| !allowed(f, WINSYS_ALLOWED)).cloned().collect::<Vec<_>>(), |_, t| {
        winsys_calls(t)
    });
    let starts =
        findings(&code.iter().filter(|f| !allowed(f, PROGRAMS_ALLOWED)).cloned().collect::<Vec<_>>(), |_, t| {
            program_starts(t)
        });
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
    let files: Vec<PathBuf> = rust_files(&["src"]).into_iter().filter(|f| !allowed(f, WINSYS_ALLOWED)).collect();
    let found = findings(&files, |_, t| known_folders_and_apo_key(t));
    c.check(
        "places: no module but winsys asks Windows for its known folders or reads Equalizer APO's registry key (the \
         places take the stand-in variables first)",
        found.is_empty(),
        &found,
    );
}

#[test]
fn a_file_name_s_channel_is_read_in_one_place() {
    let mut c = checks();
    // (three copies of the pattern once: a change to one of them would have told a device's files apart in Find… and not
    // in the app)
    let pattern = "(L|R|Left|R[iİı]ght)";
    let copies = findings(&rust_files(&["src"]), |_, t| {
        t.lines().enumerate().filter(|(_, l)| l.contains(pattern)).map(|(i, l)| (i + 1, l.trim().to_owned())).collect()
    });
    c.check(
        "own code: the pattern of a channel at a file name's end is written once, in store (store::inputs::channel)",
        copies.len() == 1 && copies[0].starts_with("rust/store/src/inputs.rs:"),
        &copies,
    );
}

#[test]
fn folder_variables_read_only_by_places() {
    let mut c = checks();
    let files: Vec<PathBuf> =
        rust_files(&["src"]).into_iter().filter(|f| !allowed(f, FOLDER_VARIABLES_ALLOWED)).collect();
    let found = findings(&files, |_, t| folder_variables(t));
    c.check(
        "places: no module but base's places reads the process's folder variables (APPDATA, USERPROFILE, TEMP …) or \
         std's guesses of the home and TEMP (in a test they are your real folders)",
        found.is_empty() && files.iter().any(|f| rel(f) == "rust/base/src/files.rs"),
        &found,
    );
}

/// A program's start: a crate's src\main.rs or a file in its src\bin\.
fn a_program_s_start(path: &Path) -> bool {
    let r = rel(path);
    let parts: Vec<&str> = r.split('/').collect();
    matches!(parts.as_slice(), ["rust", _, "src", "main.rs"] | ["rust", _, "src", "bin", ..])
}

#[test]
fn the_write_guard_is_set_up_only_by_the_test_kit() {
    let mut c = checks();
    let files = rust_files(&["src", "tests"]);
    let found: Vec<String> = files
        .iter()
        .filter(|f| !allowed(f, GUARD_SETUP_ALLOWED))
        .flat_map(|f| {
            let starts_allowed = a_program_s_start(f) || allowed(f, GUARD_START_ALLOWED);
            guard_setups(&read(f))
                .into_iter()
                .filter(move |(_, call)| !(call == "start" && starts_allowed))
                .map(move |(n, call)| format!("{}:{n}: guard::{call}", rel(f)))
        })
        .collect();
    c.check(
        "guard: only the test kit sets the write guard up or widens it, and only a program's start turns it off (a \
         test that did either could write anywhere)",
        found.is_empty() && files.iter().any(|f| rel(f) == "rust/testkit/tests/guard.rs"),
        &found,
    );
}

#[test]
fn no_test_changes_the_environment_or_the_current_folder() {
    let mut c = checks();
    let mut files = rust_files(&["tests"]);
    files.extend(files_under(&project().join("rust").join("testkit").join("src"), &["rs"], &[]));
    let found = findings(&files, |_, t| env_or_cwd_changes(t));
    c.check(
        "tests: no test changes the process's variables or its current folder (tests run side by side in threads)",
        found.is_empty(),
        &found,
    );
}

/// The page check's name, the same whether it runs or is skipped.
const NO_REMOTE_CONTENT: &str = "page: no remote content (scripts, styles, pictures, fonts, frames, connections from a \
                                 web address), and the content-security policy allows none";

#[test]
fn no_remote_content_in_the_page() {
    const NAME: &str = NO_REMOTE_CONTENT;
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
        c.skipped("the page (web\\) and the app's tauri.conf.json aren't built yet", &[NAME]);
        return;
    }
    let csp_wrong = csp.as_deref().map(csp_problems).unwrap_or_else(|| vec!["no content-security policy".to_owned()]);
    c.check(NAME, found.is_empty() && (!conf.exists() || csp_wrong.is_empty()), &(found, csp_wrong));
}

#[test]
fn the_page_check_is_logged_under_its_own_name() {
    let mut c = checks();
    let folder = testkit::session().folder("the page check's name");
    let (log, tmp) = (folder.join("log").join("log.jsonl"), folder.join("tmp"));
    base::files::make_folder(&tmp).unwrap();
    // (the page check alone, in a process of its own: this test binary again, its TEMP and check log here)
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["no_remote_content_in_the_page", "--exact", "--test-threads=1"])
        .env("AUTOEQSTUDIO_CHECK_LOG", &log)
        .env("TEMP", &tmp)
        .env("TMP", &tmp)
        .env_remove("AUTOEQSTUDIO_KEEP_TEST_FOLDER")
        .env_remove(base::guard::TEST_ROOTS_VAR)
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .unwrap();
    let logged: Vec<String> = base::files::read(&log)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| base::pyjson::loads(l).ok())
        .filter(|r| r.get("event").and_then(|e| e.as_str()) == Some("check"))
        .filter_map(|r| r.get("name").and_then(|n| n.as_str().map(str::to_owned)))
        .collect();
    c.check(
        "rules: the page check is logged under its full name whether it runs or is skipped (the page not built yet), \
         so the runner can tell the one from the other",
        logged == [NO_REMOTE_CONTENT],
        &(logged, String::from_utf8_lossy(&out.stdout).into_owned()),
    );
}

#[test]
fn the_app_s_texts_use_a_plain_apostrophe() {
    let mut c = checks();
    let mut files = rust_files(&["src"]);
    files.extend(files_under(&web().join("src"), &["svelte", "ts", "js", "json", "html"], &[]));
    let found: Vec<String> = files
        .iter()
        .flat_map(|f| typographic_apostrophes(&read(f)).into_iter().map(move |n| format!("{}:{n}", rel(f))))
        .collect();
    c.check(
        "texts: no typographic apostrophe in the app's files (a plain one, as in every other message)",
        found.is_empty(),
        &found,
    );
}

#[test]
fn the_app_s_old_name_stands_only_where_1_7_17_is_met() {
    let mut c = checks();
    let mut files = rust_files(&["src"]);
    files.extend(files_under(&web().join("src"), &["svelte", "ts", "js", "json", "html"], &[]));
    let more = ["web/index.html", "README.txt", "README.md", "samples/README.txt", "rust/app/tauri.conf.json"];
    files.extend(more.map(|f| project().join(f)));
    files.extend(files_under(&project().join("installer"), &["iss"], &[]));
    let mut wrong = Vec::new();
    for f in &files {
        let found = old_names(&read(f));
        let meant = OLD_NAMES.iter().find(|(p, ..)| rel(f) == *p).map_or(0, |(_, n, _)| *n);
        if found.len() != meant {
            wrong.push((rel(f), meant, found));
        }
    }
    let gone: Vec<_> = OLD_NAMES.iter().filter(|(p, ..)| !files.iter().any(|f| rel(f) == *p)).collect();
    c.check(
        "texts: the app is called Timbre everywhere (the page, the program, the installer, the readme files); its name up \
         to 1.7.17 stands only where OLD_NAMES says, as often as it says",
        wrong.is_empty() && gone.is_empty(),
        &(&wrong, &gone),
    );
}

/// The project's own text files: the main folder's, and those of rust\, web\ and installer\ (not build output, not
/// node_modules, not test data: a test file may hold any bytes).
fn project_text_files() -> Vec<PathBuf> {
    let exts = [
        "rs", "toml", "md", "txt", "bat", "json", "py", "svelte", "ts", "js", "css", "html", "iss", "yml", "yaml",
        "lock",
    ];
    let skip = ["target", "node_modules", "dist", "fixtures", "inputs", ".git"];
    let top = project();
    let mut out: Vec<PathBuf> = std::fs::read_dir(&top)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file() && p.extension().is_some_and(|e| exts.contains(&e.to_string_lossy().to_lowercase().as_str()))
        })
        .collect();
    for folder in ["rust", "web", "installer"] {
        out.extend(files_under(&top.join(folder), &exts, &skip));
    }
    out
}

/// The files that git has or would add (what .gitignore names is left out), "/" in their paths, and that are there.
fn files_of_git() -> Vec<String> {
    let mut git = std::process::Command::new("git");
    git.args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).current_dir(project());
    let out = git.output().expect("git lists the project's files");
    assert!(out.status.success(), "git ls-files: {}", String::from_utf8_lossy(&out.stderr));
    let all = String::from_utf8_lossy(&out.stdout).into_owned();
    all.split('\0').filter(|f| !f.is_empty() && project().join(f).is_file()).map(str::to_owned).collect()
}

/// What is of the Python app in these files: a .py file, a .bat file but "Make installer.bat", anything in its folders.
fn of_the_python_app(files: &[String]) -> Vec<&String> {
    let left = |f: &str| {
        let low = f.to_lowercase();
        low.ends_with(".py")
            || low.ends_with(".bat") && f != "Make installer.bat"
            || ["app/", "tests/", "spikes/", "rust/tools/"].iter().any(|d| low.starts_with(d))
    };
    files.iter().filter(|f| left(f)).collect()
}

/// The names of users' folders in the tests and the comments, all made up ("straßer" and "É" are tests of capitals).
const MADE_UP_USERS: &[&str] = &[
    "someone",
    "you",
    "me",
    "a",
    "x",
    "other",
    "owner",
    "tester",
    "ann",
    "ann b",
    "long",
    "long name",
    "longna~1",
    "straße",
    "é",
    "<name>",
];
/// The measurer's own folder, in the EarPods samples as their site has them (its files stay as they are).
const IN_A_SAMPLE: (&str, &str) = ("gre_n", "Apple EarPods");

/// A file's words in small letters, however it writes them: UTF-16, JSON's \u00df, an address's %5C.
fn plain_words(raw: &[u8]) -> String {
    let bytes: Vec<u8> = if raw.starts_with(&[0xff, 0xfe]) || raw.starts_with(&[0xfe, 0xff]) {
        let two = |p: &[u8; 2]| if raw[0] == 0xff { u16::from_le_bytes(*p) } else { u16::from_be_bytes(*p) };
        String::from_utf16_lossy(&raw.as_chunks::<2>().0.iter().map(two).collect::<Vec<_>>()).into_bytes()
    } else {
        raw.to_vec()
    };
    let text =
        String::from_utf8_lossy(&bytes).to_lowercase().replace("%5c", "\\").replace("%2f", "/").replace("%20", " ");
    let mut parts = text.split("\\u");
    let mut out = parts.next().unwrap_or("").to_owned();
    for part in parts {
        let code = part.get(..4).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32);
        match code {
            Some(c) => out.extend([&c.to_lowercase().to_string(), &part[4..]]),
            None => out.extend(["\\u", part]),
        }
    }
    out
}

/// The names of users' folders ("Users\NAME", the slashes as a file escapes them) in a text that aren't made up.
fn users_named(raw: &[u8]) -> Vec<String> {
    let text = plain_words(raw);
    let slash = ['\\', '/'];
    let mut found = Vec::new();
    for part in text.split("users").skip(1).filter(|p| p.starts_with(slash)) {
        let rest = part.trim_start_matches(slash);
        let ends = ['\\', '/', '"', '\'', '`', ')', '\n', '\r', '\t', ',', ';', ':'];
        let end = rest.find(ends).unwrap_or(rest.len());
        // (a name may have spaces: then a slash follows it, where a sentence goes on)
        let whole = rest[end..].starts_with(slash);
        let name = if whole { &rest[..end] } else { rest[..end].split(' ').next().unwrap_or("") };
        if !name.is_empty() && !name.starts_with(['$', '{']) && !MADE_UP_USERS.contains(&name) {
            found.push(name.to_owned());
        }
    }
    found
}

#[test]
fn no_file_names_a_real_user_s_folder() {
    let mut c = checks();
    let mut bad = Vec::new();
    let mut read = 0;
    // (this file has the check's own examples)
    for f in files_of_git().into_iter().filter(|f| f != "rust/rules/tests/workspace.rs") {
        let raw = std::fs::read(project().join(&f)).unwrap_or_default();
        let in_a_sample = plain_words(&raw).contains(&IN_A_SAMPLE.1.to_lowercase());
        read += 1;
        let named = users_named(&raw).into_iter().filter(|name| !(in_a_sample && name == IN_A_SAMPLE.0));
        bad.extend(named.map(|name| format!("{f}: Users\\{name}")));
    }
    bad.sort();
    bad.dedup();
    c.check(
        "privacy: no file of the project, its recorded test data too, names the Windows folder of a real user (only the \
         made-up names in MADE_UP_USERS, and a sample's own)",
        read > 1500 && bad.is_empty(),
        &(read, &bad),
    );
    let utf16: Vec<u8> = "\u{feff}C:\\Users\\Real\\x".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let planted = [
        users_named(br#"{"at": "C:\\Users\\Real\\AppData"}"#),
        users_named(br"C:\Users\REALPC~1\x C:/Users/Someone/y"),
        users_named(br"C:\Users\Ann Real\x and C:\Users\Long John\x"),
        users_named(br"C:\Users\\Stra\u00dfer\x"),
        users_named(b"file:///C%3A%5CUsers%5CReal%5Cx"),
        users_named(&utf16),
        users_named(b"the users of C:\\Users, C:\\Users\\someone and others"),
    ];
    let want: [&[&str]; 7] =
        [&["real"], &["realpc~1"], &["ann real", "long john"], &["straßer"], &["real"], &["real"], &[]];
    c.check(
        "privacy: a real user's folder is found however it is written: escaped, short, with a space, in an address, in \
         UTF-16",
        planted.iter().zip(want).all(|(p, w)| p == w),
        &planted,
    );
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
            bad.push(format!("{}: a control character (a \\b or \\f written as one?)", rel(f)));
        }
        if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("bat")) && bat_not_crlf(&raw) {
            bad.push(format!("{}: not CRLF", rel(f)));
        }
        for (line, what) in invisible_characters(&String::from_utf8_lossy(&raw)) {
            if !INVISIBLE_ALLOWED.iter().any(|(p, l, _)| rel(f) == *p && line == *l) {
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
    let of_git = files_of_git();
    let python = of_the_python_app(&of_git);
    c.check(
        "files: nothing of the Python app is left (no .py file, no .bat but \"Make installer.bat\", none of its folders)",
        python.is_empty() && of_git.iter().any(|f| f == "rust/Cargo.toml"),
        &python,
    );
    // (the deepest file of the build's output and of node_modules must fit under Windows' 260-character limit below
    // a main folder up to 80 characters long)
    let top = project();
    let places: Vec<PathBuf> = [top.join("rust").join("target"), top.join("web").join("node_modules")]
        .into_iter()
        .filter(|p| p.is_dir())
        .collect();
    let deepest = places.iter().map(|p| deepest_below(&top, p)).max().unwrap_or(0);
    let name = format!(
        "setup: the deepest package file ({deepest} characters below the main folder) fits below an 80-character main folder"
    );
    if places.is_empty() {
        c.skipped("nothing is built here yet (no rust\\target, no web\\node_modules)", &[&name]);
    } else {
        c.check(&name, 81 + deepest <= 259, &deepest);
    }
}

#[test]
fn each_rule_catches_a_planted_case() {
    let mut c = checks();
    let crate_dir = Path::new(r"C:\p\rust\eqtext");
    let planted =
        ["Make installer.bat", "rust/rigs/data/x.py", "web/x.BAT", "app/start.txt", "web/tests/a.ts", "rust/app/b.rs"]
            .map(str::to_owned);
    c.check(
        "rules: a .py or .bat file in any folder, and a file in one of the Python app's folders, is found",
        of_the_python_app(&planted) == ["rust/rigs/data/x.py", "web/x.BAT", "app/start.txt"],
        &of_the_python_app(&planted),
    );
    let file = crate_dir.join("src").join("lib.rs");

    let lock = "[[package]]\nname = \"boa_engine\"\n\n[[package]]\nname = \"rquickjs-core\"\n\n[[package]]\nname = \"js-sys\"\n\n[[package]]\nname = \"v8\"\n";
    c.check(
        "rules: the JavaScript engine check finds one in a Cargo.lock (and not js-sys)",
        js_engines(lock) == ["boa_engine", "rquickjs-core", "v8"]
            && manifest_deps("[dependencies]\ndeno_core = \"1\"\n").iter().any(|d| js_engine_name(d)),
        &js_engines(lock),
    );
    c.check(
        "rules: the old name is found in a text, over the end of a line too, and AutoEQ and AutoEQ Local aren't",
        old_names("x\nin AutoEQ Studio.\n// AutoEQ\n// Studio\nAutoEQ Local, AutoEQ\nautoeq studio\nautoeq-studio.exe\n/AutoEQ-Studio/\n\"AutoEQ \\\n  Studio\"")
            .iter()
            .map(|f| f.0)
            .collect::<Vec<_>>()
            == [2, 3, 6, 8, 9],
        &old_names("x"),
    );
    let engines = [
        "quick-js",
        "libquickjs-sys",
        "libquickjs-ng-sys",
        "hirofa_quickjs_sys",
        "ducc",
        "ducc-sys",
        "rusty_jsc",
        "rusty_jsc_sys",
        "javascriptcore-rs",
        "javascriptcore-rs-sys",
        "chakracore",
        "chakracore-sys",
        "Boa_GC",
        "mozjs_sys",
        "duktape-sys",
        "rusty_v8",
    ];
    let fair = ["js-sys", "wasm-bindgen", "quickcheck", "duct", "boards", "serde_v8x", "javascript-lexer"];
    // (the Linux web view's own JavaScriptCore is the page's engine there; the same packages used by a crate of the
    // app's, or another engine, are found)
    let web_view = "[[package]]\nname = \"wry\"\ndependencies = [\n \"javascriptcore-rs\",\n \"webkit2gtk\",\n]\n\n\
        [[package]]\nname = \"webkit2gtk\"\ndependencies = [\n \"javascriptcore-rs 2.1.0 (registry+https://github.com/rust-lang/crates.io-index)\",\n \"webkit2gtk-sys\",\n]\n\n\
        [[package]]\nname = \"webkit2gtk-sys\"\ndependencies = [\"javascriptcore-rs-sys\"]\n\n\
        [[package]]\nname = \"javascriptcore-rs\"\ndependencies = [\n \"javascriptcore-rs-sys\",\n]\n\n\
        [[package]]\nname = \"javascriptcore-rs-sys\"\n";
    let used = format!(
        "{web_view}\n[[package]]\nname = \"studio\"\ndependencies = [\n \"javascriptcore-rs\",\n \"rusty_jsc\",\n]\n\n\
         [[package]]\nname = \"rusty_jsc\"\n"
    );
    c.check(
        "rules: the JavaScript engine check knows QuickJS's, Duktape's (ducc), JavaScriptCore's and ChakraCore's \
         packages too, and the Linux web view's own JavaScriptCore isn't counted",
        engines.iter().all(|n| js_engine_name(n))
            && !fair.iter().any(|n| js_engine_name(n))
            && js_engines(web_view).is_empty()
            && js_engines(&used) == ["javascriptcore-rs", "rusty_jsc"],
        &(
            engines.iter().filter(|n| !js_engine_name(n)).collect::<Vec<_>>(),
            fair.iter().filter(|n| js_engine_name(n)).collect::<Vec<_>>(),
            js_engines(web_view),
            js_engines(&used),
        ),
    );

    // (each planted line with what the check must find in it: names from both of squig.link's files, a copy of its
    // filter code among them)
    let squig: &[(&str, &[&str])] = &[
        ("let rows = tsvParse(text);", &["tsvparse"]),
        ("fn smooth_prep() {}", &["smooth_prep"]),
        (
            "const F = include_str!(\"../../../app/eq/vendor/squiglink/equalizer.js\");",
            &["equalizer.js", "eq/vendor", "vendor/squiglink"],
        ),
        ("// GraphTool's PANEL_GAIN_CAP", &["panel_gain_cap"]),
        ("let x = \"app\\\\eq\\\\vendor\";", &["eq/vendor"]),
        ("function avgCurves(curves) {", &["avgcurves"]),
        ("let filters_to_coeffs = function(filters) {", &["filters_to_coeffs"]),
        ("let calc_gains = function(freqs, coeffs, sampleRate) {", &["calc_gains"]),
        ("let calc_preamp = function(fr1, fr2) {", &["calc_preamp"]),
        ("function graphicEQText(filters) {", &["graphiceqtext"]),
        ("function find_offset(fr, c) {", &["find_offset"]),
        ("let search_candidates = function(fr, frTarget, threshold) {", &["search_candidates"]),
        ("x += getStep(x); if (c.length !== f_values.length) {}", &["getstep", "f_values"]),
        (
            "fast_apply(a); fast_distance(b); filter_gains(c); filters_gains(d);",
            &["fast_apply", "fast_distance", "filter_gains", "filters_gains"],
        ),
        (
            "as_graphic_eq(e); calc_distance(f); FREQ_UNIT; phoneCH; alphamod",
            &["as_graphic_eq", "calc_distance", "freq_unit", "phonech", "alphamod"],
        ),
    ];
    let planted: Vec<&str> = squig.iter().map(|(line, _)| *line).collect();
    let wanted: Vec<(usize, String)> = squig
        .iter()
        .enumerate()
        .flat_map(|(i, (_, words))| words.iter().map(move |w| (i + 1, (*w).to_owned())))
        .collect();
    let found = squig_findings(&planted.join("\n"));
    let fair = "squig.link's list\nlet peaking = 1; // a low shelf\nsmooth_level, scale_smoothing\nfunction loadCurves() {}\nconst SQUIGLINK_FILTERS = 20;\nfn recalc_gains_now() {}\nlet diff_values = 1;\nfn get_step() {}\nlet gain_cache = 2;";
    c.check(
        "rules: the squig.link check finds its function and file names and its folder, in any case and slash, and \
         leaves the app's own words alone",
        found == wanted && squig_findings(fair).is_empty(),
        &(found, squig_findings(fair)),
    );

    let includes = "const A: &str = include_str!(\"../data/rigdata.json\");\nconst B: &[u8] = include_bytes!(\"../../curves/x.bin\");\n#[path = \"../../other/y.rs\"] mod y;\nconst C: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data/z.json\"));\nconst D: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../w.json\"));\ninclude!(concat!(env!(\"OUT_DIR\"), \"/gen.rs\"));\nconst E: &str = include_str!(MY_PATH);";
    let found: Vec<usize> = outside_includes(includes, &file, crate_dir).into_iter().map(|(n, _)| n).collect();
    c.check(
        "rules: the include check finds a file from outside the crate (a path up and out, #[path], the crate's folder \
         and up) and a path it can't check, and leaves the crate's own data and the build's output alone",
        found == [2, 3, 5, 7],
        &found,
    );

    // (the font file's includes, as winsys's are, then the same lines in another file of the crate)
    let root = Path::new(r"C:\p");
    let winsys = root.join("rust").join("winsys");
    let fonts = "const A: &[u8] = include_bytes!(\"../../../../web/src/theme/fonts/Poppins-Regular.woff2\");\nconst B: &str = include_str!(\"../../../../web/src/theme/fonts/OFL.txt\");\nconst C: &[u8] = include_bytes!(\"../../../../web/src/theme/base.css\");\ninclude!(\"../../../../web/src/theme/fonts/x.rs\");\nconst D: &[u8] = include_bytes!(\"../../../../web/src/theme/fonts/../../main.ts\");";
    let font_file = winsys.join("src").join("tray").join("font.rs");
    let found_there: Vec<usize> =
        includes_outside(fonts, &font_file, &winsys, root).into_iter().map(|(n, _)| n).collect();
    let menu_file = winsys.join("src").join("tray").join("menu.rs");
    let found_elsewhere: Vec<usize> =
        includes_outside(fonts, &menu_file, &winsys, root).into_iter().map(|(n, _)| n).collect();
    c.check(
        "rules: the include check lets only winsys's tray font file build in data from the page's fonts folder; the \
         same include in another file, a file of another folder, or code from there is still found",
        found_there == [3, 4, 5] && found_elsewhere == [1, 2, 3, 4, 5],
        &(found_there, found_elsewhere),
    );

    let web_dir = Path::new(r"C:\p\web");
    let page = "import a from \"./lib/a\";\nimport b from '../../app/eq/vendor/x.js';\nconst c = await import(\"../../../outside.js\");\nimport \"./theme/base.css\";";
    let found: Vec<usize> =
        page_imports_outside(page, &web_dir.join("src").join("main.ts"), web_dir).into_iter().map(|(n, _)| n).collect();
    c.check("rules: the page's import check finds a file from outside web\\", found == [2, 3], &found);

    let writes: &[(&str, &[&str])] = &[
        ("std::fs::write(p, b);", &["fs::write"]),
        ("let f = File::create(p)?;", &["File::create"]),
        ("OpenOptions::new().append(true).open(p)?;", &[".append(true)"]),
        ("fs::rename(a, b)?;", &["fs::rename"]),
        ("fs::remove_dir_all(d)?;", &["fs::remove_dir"]),
        ("use std::fs::{copy, read};", &["use std::fs:: of a write"]),
        ("f.set_len(0)?;", &[".set_len("]),
        ("OpenOptions::new().read(true).access_mode(GENERIC_WRITE.0).open(p)?;", &[".access_mode(", "GENERIC_WRITE"]),
        ("use std::fs as f;", &["std::fs under another name"]),
        ("let w = std::fs::write; w(p, b)?;", &["fs::write"]),
        ("use std::fs::remove_dir_all;", &["fs::remove_dir", "use std::fs:: of a write"]),
        ("unsafe { MoveFileExW(a, b, MOVEFILE_REPLACE_EXISTING) }?;", &["MoveFile"]),
        ("let r = std::fs::read(p)?;", &[]),
        ("let o = OpenOptions::new().read(true).open(p)?;", &[]),
        ("for e in fs::read_dir(d)? {}", &[]),
        ("let m = std::fs::metadata(p)?;", &[]),
        ("// fs::write in a comment", &[]),
    ];
    let planted: Vec<&str> = writes.iter().map(|(line, _)| *line).collect();
    let wanted: Vec<(usize, String)> = writes
        .iter()
        .enumerate()
        .flat_map(|(i, (_, kinds))| kinds.iter().map(move |k| (i + 1, (*k).to_owned())))
        .collect();
    let found = raw_writes(&planted.join("\n"));
    c.check("files: the check finds each kind of write and none of the reads", found == wanted, &found);

    // (use lines in the forms rustfmt and people write them: grouped, nested, over several lines, renamed, after pub
    // or "::", with comments inside; the reads and the plain module left alone)
    let uses = "use std::{fs::copy, io};\n\
        use std::fs::{\n    read,\n    rename,\n    write as save,\n};\n\
        use std::{\n    fs::{self as disk},\n    io::Write,\n};\n\
        pub use ::std::fs::remove_file;\n\
        use std::fs::File as F;\n\
        use std::fs::{ // the reads\n    read_dir, /* and */ copy,\n};\n\
        use std::{fs as f2, path};\n\
        use tokio::{fs, io};\n\
        use windows::{Storage::FileSystem::GetFileAttributesW, Win32::Foundation::HANDLE};\n\
        use std::fs::{read_to_string, metadata};\n\
        use std::{fs, io::Read};\n\
        let s = \"use std::fs::{copy}\";\n\
        let t = \"a \\\n    b\"; let r = r#\"use std::fs::{copy};\"#; let q = '\"'; fn f<'a>(x: &'a str) {}\n\
        use std::fs::hard_link;";
    let of_a_write = "use std::fs:: of a write";
    let renamed = "std::fs under another name";
    let wanted: Vec<(usize, String)> = [
        (1, "fs::copy"),
        (1, of_a_write),
        (4, of_a_write),
        (5, of_a_write),
        (8, renamed),
        (11, "fs::remove_file"),
        (11, of_a_write),
        (12, renamed),
        (14, of_a_write),
        (16, renamed),
        (17, "tokio::fs"),
        (18, "windows::Storage"),
        (24, "fs::hard_link"),
        (24, of_a_write),
    ]
    .iter()
    .map(|(n, w)| (*n, (*w).to_owned()))
    .collect();
    c.check(
        "files: the check reads every form of use line (grouped, nested, over several lines, renamed, after pub or \
         \"::\", comments inside) and finds each write it brings in, but none in a string",
        raw_writes(uses) == wanted,
        &raw_writes(uses),
    );

    // (the lines each check must find; the last line of each is a read or a word that is fine)
    let lines = |found: Vec<(usize, String)>| {
        let mut l: Vec<usize> = found.into_iter().map(|(n, _)| n).collect();
        l.sort();
        l.dedup();
        l
    };
    let http = "let r = ureq::get(url).call()?;\nlet s = TcpStream::connect(a)?;\nlet c = reqwest::Client::new();\nlet c = windows::Web::Http::HttpClient::new()?;\nlet s = windows::Networking::Sockets::StreamSocket::new()?;\nlet ok = \"a web address\";";
    let wins = "RegSetValueExW(key)\nwindows_registry::CURRENT_USER.create(\"x\")?;\nShellExecuteW(0, w!(\"open\"))\nopen::that(path)?;\nLauncher::LaunchUriAsync(&uri)?.get()?;\nSHOpenFolderAndSelectItems(pidl, None, 0)?;\nlet ok = read_value(\"x\");";
    let progs = "std::process::Command::new(\"cmd\").spawn()?;\nlet ok = \"Command\";";
    let folders = "SHGetKnownFolderPath(&FOLDERID_Documents, 0, None)\nlet k = r\"SOFTWARE\\EqualizerAPO\";\nSHGetFolderPathW(None, CSIDL_APPDATA as i32, None, 0, &mut buf)\nlet ok = \"Equalizer APO\";";
    let env = "unsafe { std::env::set_var(\"A\", \"1\") };\nstd::env::set_current_dir(d)?;\nlet ok = std::env::var(\"A\");\nCommand::new(x).env(\"A\", \"1\");\n\
        use std::env::{set_var as put, var};\nuse std::{env::remove_var};\nuse std::env::{\n    set_current_dir,\n};\n\
        use std::env::{var_os, args};";
    c.check(
        "rules: the checks of one place each find a web client, a registry write, Windows' opening, a program started, \
         a known folder, APO's key and a test changing the process's variables, and leave reads alone",
        lines(http_clients(http)) == [1, 2, 3, 4, 5]
            && lines(winsys_calls(wins)) == [1, 2, 3, 4, 5, 6]
            && lines(program_starts(progs)) == [1]
            && lines(known_folders_and_apo_key(folders)) == [1, 2, 3]
            && lines(env_or_cwd_changes(env)) == [1, 2, 5, 6, 8]
            && manifest_deps(
                "[dependencies]\nureq = \"3\"\n\n[target.'cfg(windows)'.dependencies.winreg]\nversion = \"1\"\n",
            ) == ["ureq", "winreg"],
        &(
            http_clients(http),
            winsys_calls(wins),
            program_starts(progs),
            known_folders_and_apo_key(folders),
            env_or_cwd_changes(env),
        ),
    );

    let variables = "let a = std::env::var(\"APPDATA\")?;\nlet h = std::env::var_os(\"USERPROFILE\");\nlet d = std::env::home_dir();\nlet t = env::temp_dir();\nfor (k, v) in std::env::vars() {}\nlet l = var(\"localappdata\");\nlet ok = std::env::var(\"AUTOEQSTUDIO_TIME_FACTOR\");\nlet ok = env.get(\"APPDATA\");";
    c.check(
        "rules: the folder variable check finds APPDATA, USERPROFILE and the others read from the process (any case), \
         every variable read at once, and std's home and TEMP, and leaves other variables and a copy's alone",
        lines(folder_variables(variables)) == [1, 2, 3, 4, 5, 6],
        &folder_variables(variables),
    );

    let guard = "base::guard::start();\nguard::allow(Path::new(\"C:\\\\\"));\nuse base::guard::{install, long_form};\nguard::allowed_while(p, || ());\nguard::install(&[p]);\nlet ok = guard::long_form(p);\nlet ok = guard::is_on();\nuse base::guard::{blocked, long_path};\nuse base::guard as g;";
    c.check(
        "rules: the guard check finds the guard started, set up or widened, also under an imported name, and leaves the \
         guard's other functions alone",
        lines(guard_setups(guard)) == [1, 2, 3, 4, 5, 9],
        &guard_setups(guard),
    );
    let guard_uses = "use base::{files, guard::allow};\n\
        use base::guard::{\n    install,\n    long_form,\n};\n\
        use base::guard::{allow as permit, blocked};\n\
        use base::{guard::{self as g2}};\n\
        use base::guard::*;\n\
        use base::{guard as g3, files};\n\
        use base::{files, guard};\n\
        use base::guard::{\n    long_path, // allow, in a comment\n};";
    let wanted: Vec<(usize, String)> = [
        (1, "allow"),
        (3, "install"),
        (6, "allow"),
        (7, "the guard under another name"),
        (8, "*"),
        (9, "the guard under another name"),
    ]
    .iter()
    .map(|(n, w)| (*n, (*w).to_owned()))
    .collect();
    c.check(
        "rules: the guard check reads every form of use line (grouped, nested, over several lines, renamed, a glob) \
         and finds each setup it brings in",
        guard_setups(guard_uses) == wanted,
        &guard_setups(guard_uses),
    );

    let remote = "<script src=\"https://cdn.example/x.js\"></script>\n<link rel=\"stylesheet\" href=\"//fonts.example/f.css\">\n.a { background: url(https://example.invalid/p.png) }\nimport x from \"https://esm.example/x\";\nconst r = await fetch('https://example.invalid/');\nconst w = new WebSocket(\"wss://x\");";
    let fine = "<a href=\"https://sourceforge.net/projects/equalizerapo/\">Download</a>\n<img src=\"./sample.png\">\nconst text = \"measured from https://squig.link\";\nimport y from \"./y\";";
    let csp_bad = csp_problems(
        "default-src 'self'; img-src 'self' https://example.invalid cdn.example.com example.org:443; connect-src ipc: \
         http://ipc.localhost *; font-src https:; report-uri /csp",
    );
    let csp_good = csp_problems(
        "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src ipc: http://ipc.localhost; sandbox allow-scripts",
    );
    c.check(
        "rules: the page check finds remote scripts, styles, pictures, imports, fetches and sockets, and a policy that \
         allows a web address, and leaves links and the page's own files alone",
        remote_content(remote).len() == 6
            && remote_content(fine).is_empty()
            && csp_bad.len() == 6
            && csp_good.is_empty(),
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
            && invisible_characters("a\nb\u{2028}c\n\u{FEFF}")
                == [
                    (2, "a line separator"),
                    (3, "a byte-order mark (at the start of a .bat file, cmd reads it as part of the first command)"),
                ],
        &invisible_characters("a\nb\u{2028}c\n\u{FEFF}"),
    );
}
