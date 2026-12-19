//! What the rules look for, each as a function over a text (or bytes), so each can be shown to catch a planted case
//! (tests in workspace.rs). They read source text: a forbidden call written in a comment isn't counted (comment
//! lines are left out), a forbidden call hidden behind a macro or another name isn't seen; the reviews and the
//! guard's own records cover what text can't.

use std::path::{Component, Path, PathBuf};

/// The project's own folder (the one holding rust\ and web\).
pub fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Each crate's folder in rust\ (one with a Cargo.toml), by name. The rules crate names what it forbids: it is left
/// out of the scans of code.
pub fn crates() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(project().join("rust"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .filter(|(name, p)| p.join("Cargo.toml").is_file() && name != "rules")
        .collect();
    out.sort();
    out
}

/// Every file under `dir` whose extension is one of `exts` ("" for any), folders named in `skip` left out.
pub fn files_under(dir: &Path, exts: &[&str], skip: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if !skip.contains(&name.as_str()) {
                    todo.push(path);
                }
            } else if exts.contains(&"")
                || path
                    .extension()
                    .is_some_and(|e| exts.contains(&e.to_string_lossy().to_lowercase().as_str()))
            {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// A file's text (bytes that aren't UTF-8 shown as U+FFFD, so a file is never taken as empty).
pub fn read(path: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned()
}

/// The project-relative name of a file, with "/" (for messages and allowlists).
pub fn rel(path: &Path) -> String {
    let p = path.strip_prefix(project()).unwrap_or(path);
    p.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The lines of Rust or TypeScript code with their numbers, comment lines (//, ///, //!) left out.
pub fn code_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .map(|(n, l)| (n + 1, l))
        .filter(|(_, l)| !l.trim_start().starts_with("//"))
}

fn found_in(text: &str, words: &[&str], lower: bool) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (n, line) in code_lines(text) {
        let line = if lower {
            line.to_lowercase()
        } else {
            line.to_owned()
        };
        for w in words {
            if line.contains(w) {
                out.push((n, (*w).to_owned()));
            }
        }
    }
    out
}

// ---------------------------------------------------------------- no JavaScript engine, none of squig.link's code

/// The packages of a Cargo.lock that are JavaScript engines (boa*, rquickjs, quickjs*, deno*, v8, rusty_v8,
/// mini_racer, mozjs, duktape*): with one, the old code could run again under another name.
pub fn js_engines(lock: &str) -> Vec<String> {
    lock.lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("name = \"")
                .map(|n| n.trim_end_matches('"').to_lowercase())
        })
        .filter(|n| js_engine_name(n))
        .collect()
}

pub fn js_engine_name(n: &str) -> bool {
    let n = n.replace('-', "_");
    n == "boa"
        || n.starts_with("boa_")
        || n.starts_with("rquickjs")
        || n.starts_with("quickjs")
        || n == "deno"
        || n.starts_with("deno_")
        || n == "v8"
        || n == "rusty_v8"
        || n.starts_with("mini_racer")
        || n.starts_with("mozjs")
        || n.starts_with("duktape")
}

/// squig.link's own function and variable names (from app\eq\vendor\squiglink: equalizer.js, graphtool_parts.js), in
/// lower case, each found as a whole name in any case ("calc_gains", not "recalc_gains_now"). Only names no part of
/// this app needs: "peaking", "lowshelf", "squig.link" itself, the settings smooth_level and scale_smoothing, names
/// the page would give its own functions (loadCurves, previewCurve, countPoints, adjustTarget) and squig.link's
/// plainest ones (interp, apply, optimize, nextState, gainCache) are fair elsewhere.
pub const SQUIG_NAMES: &[&str] = &[
    // graphtool_parts.js
    "tsvparse",
    "f_values",
    "fr_to_ind",
    "avgcurves",
    "smooth_prep",
    "smooth_eval",
    "init_normalize",
    "find_offset",
    "getstep",
    "normof",
    "norm_sel",
    "norm_par",
    "setsiteconfig",
    "phonech",
    "phonechs",
    "graphiceqtext",
    "runautoeq",
    "iso223_params",
    "iso2023_params",
    "iso2003_params",
    "iso2023_free_field",
    "iso2003_free_field",
    "panel_gain_cap",
    "autoeqfrom",
    "autoeqto",
    "autoeqqfrom",
    "autoeqqto",
    "autoeqgainfrom",
    "autoeqgainto",
    // equalizer.js
    "alphamod",
    "calc_gains",
    "fr_phi",
    "filter_gains",
    "filters_gains",
    "fast_apply",
    "fast_distance",
    "calc_preamp",
    "calc_distance",
    "filters_to_coeffs",
    "as_graphic_eq",
    "search_candidates",
    "freq_unit",
    "testnewfilter",
];

/// squig.link's file names and its folder's path, found anywhere in a line.
pub const SQUIG_PLACES: &[&str] = &[
    "equalizer.js",
    "graphtool_parts",
    "eq/vendor",
    "vendor/squiglink",
];

/// The lines of a file (any kind: Rust, the page, the built page) that hold squig.link's names or path (any case;
/// "\" and "\\" read as "/", as a path is written in Rust text).
pub fn squig_findings(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let l = line.to_lowercase().replace("\\\\", "/").replace('\\', "/");
        for name in l
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|t| SQUIG_NAMES.contains(t))
        {
            out.push((n + 1, name.to_owned()));
        }
        for w in SQUIG_PLACES {
            if l.contains(w) {
                out.push((n + 1, (*w).to_owned()));
            }
        }
    }
    out
}

/// The text of a Rust string literal at the start of `s` ("..." or r"..."/r#"..."#), or None.
fn literal(s: &str) -> Option<String> {
    let s = s.trim_start();
    if let Some(rest) = s.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => return Some(out),
                '\\' => match chars.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    other => out.push(other),
                },
                c => out.push(c),
            }
        }
        return None;
    }
    let rest = s.strip_prefix('r')?;
    let hashes = rest.chars().take_while(|&c| c == '#').count();
    let body = rest[hashes..].strip_prefix('"')?;
    let end = format!("\"{}", "#".repeat(hashes));
    body.find(&end).map(|i| body[..i].to_owned())
}

/// Includes of files outside the crate in Rust code (include_str!, include_bytes!, include!, #[path]): a crate
/// builds from its own files only. A path given as concat!(env!("CARGO_MANIFEST_DIR"), …) counts from the crate's
/// folder, one under env!("OUT_DIR") is the build's own output; any other can't be checked and is named.
pub fn outside_includes(text: &str, file: &Path, crate_dir: &Path) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let folder = file.parent().unwrap_or(crate_dir);
    for (n, line) in code_lines(text) {
        for mac in [
            "include_str!(",
            "include_bytes!(",
            "include!(",
            "#[path =",
            "#![path =",
        ] {
            let mut from = 0;
            while let Some(at) = line[from..].find(mac) {
                let arg = &line[from + at + mac.len()..];
                from += at + mac.len();
                let target = if let Some(p) = literal(arg) {
                    Some(normalize(&folder.join(p)))
                } else if let Some(rest) = arg
                    .trim_start()
                    .strip_prefix("concat!(env!(\"CARGO_MANIFEST_DIR\"),")
                {
                    literal(rest)
                        .map(|p| normalize(&crate_dir.join(p.trim_start_matches(['/', '\\']))))
                } else if arg.trim_start().starts_with("concat!(env!(\"OUT_DIR\")") {
                    continue;
                } else {
                    None
                };
                match target {
                    Some(t) if t.starts_with(normalize(crate_dir)) => {}
                    Some(t) => out.push((n, format!("{mac} {} is outside the crate", t.display()))),
                    None => out.push((n, format!("{mac} with a path that can't be checked"))),
                }
            }
        }
    }
    out
}

/// A path with its "." and ".." taken out, as written (no file system asked).
pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Imports of files outside the page's folder in its code (import … from "../…", import("…"), require("…")): the
/// page builds from web\ only (squig.link's files sat in app\eq\vendor).
pub fn page_imports_outside(text: &str, file: &Path, web_dir: &Path) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let folder = file.parent().unwrap_or(web_dir);
    for (n, line) in code_lines(text) {
        for key in ["from ", "import(", "require(", "import "] {
            let mut from = 0;
            while let Some(at) = line[from..].find(key) {
                let rest = line[from + at + key.len()..].trim_start();
                from += at + key.len();
                let Some(q) = rest
                    .chars()
                    .next()
                    .filter(|c| matches!(c, '"' | '\'' | '`'))
                else {
                    continue;
                };
                let Some(end) = rest[1..].find(q) else {
                    continue;
                };
                let spec = &rest[1..1 + end];
                if spec.starts_with('.')
                    && !normalize(&folder.join(spec)).starts_with(normalize(web_dir))
                {
                    out.push((n, format!("{spec} is outside web\\")));
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------- the one place for each kind of action

/// Writes that don't go through base::files (std::fs's writes, File::create, OpenOptions that write or make or ask
/// Windows for write access, copies, renames, removes, marks and times, std::fs under another name, Windows' own file
/// calls, tokio's files): each would be a file not saved in one step, and a write the tests' guard never sees.
pub fn raw_writes(text: &str) -> Vec<(usize, String)> {
    const WORDS: &[&str] = &[
        "fs::write",
        "fs::copy",
        "fs::rename",
        "fs::remove_file",
        "fs::remove_dir",
        "fs::create_dir",
        "fs::hard_link",
        "fs::soft_link",
        "fs::set_permissions",
        "fs::set_times",
        "File::create",
        ".write(true)",
        ".append(true)",
        ".create(true)",
        ".create_new(true)",
        ".truncate(true)",
        ".access_mode(",
        ".set_len(",
        ".set_permissions(",
        ".set_times(",
        ".set_modified(",
        "symlink_file(",
        "symlink_dir(",
        "DirBuilder",
        "tokio::fs",
        "GENERIC_WRITE",
        "GENERIC_ALL",
        "FILE_WRITE_DATA",
        "FILE_APPEND_DATA",
        "WriteFile",
        "MoveFile",
        "CopyFile",
        "DeleteFile",
        "ReplaceFile",
        "RemoveDirectory",
        "CreateDirectory",
        "CreateHardLink",
        "CreateSymbolicLink",
        "SetFileAttributes",
        "SetFileTime",
        "SetFileInformationByHandle",
        "SetEndOfFile",
        "SHFileOperation",
        "IFileOperation",
        "windows::Storage",
    ];
    let mut out = found_in(text, WORDS, false);
    for (n, line) in code_lines(text) {
        let l = line.trim_start();
        if l.starts_with("use ")
            && l.contains("std::fs")
            && (l.contains(" as ") || l.contains("self as"))
        {
            out.push((n, "std::fs under another name".to_owned()));
        }
        if let Some(rest) = l.strip_prefix("use std::fs::") {
            let imported = [
                "write",
                "copy",
                "rename",
                "remove_file",
                "remove_dir",
                "remove_dir_all",
                "create_dir",
                "create_dir_all",
                "hard_link",
                "set_permissions",
                "soft_link",
                "*",
            ];
            if imported.iter().any(|w| {
                rest.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '*'))
                    .any(|p| p == *w)
            }) {
                out.push((n, "use std::fs:: of a write".to_owned()));
            }
        }
    }
    out.sort();
    out
}

/// HTTP clients, sockets and name look-ups other than net's (Rust's crates, Windows' own: WinHTTP, WinINet, Winsock,
/// the WinRT web client and sockets).
pub const HTTP_WORDS: &[&str] = &[
    "ureq::",
    "reqwest",
    "hyper::",
    "std::net::",
    "TcpStream",
    "TcpListener",
    "UdpSocket",
    "isahc",
    "attohttpc",
    "minreq",
    "surf::",
    "curl::",
    "socket2",
    "mio::net",
    "tokio::net",
    "async_std::net",
    "WinHttp",
    "InternetOpen",
    "InternetConnect",
    "HttpOpenRequest",
    "URLDownloadToFile",
    "URLOpenStream",
    "WSAStartup",
    "WSASocket",
    "getaddrinfo",
    "GetAddrInfo",
    "Web::Http",
    "Networking::Sockets",
    "StreamSocket",
    "DatagramSocket",
    "WebSocket",
    "BackgroundDownloader",
    "tauri_plugin_http",
    "tungstenite",
];
pub const HTTP_CRATES: &[&str] = &[
    "ureq",
    "reqwest",
    "hyper",
    "isahc",
    "attohttpc",
    "minreq",
    "surf",
    "curl",
    "socket2",
    "async-std",
    "websocket",
    "tauri-plugin-http",
    "tungstenite",
    "tokio-tungstenite",
];

pub fn http_clients(text: &str) -> Vec<(usize, String)> {
    found_in(text, HTTP_WORDS, false)
}

/// Registry writes, opening with Windows (a file, a folder, a web page) and starting programs: winsys's alone, so
/// each has its stand-in in tests and nothing a test runs reaches the registry or the desktop.
pub const WINSYS_WORDS: &[&str] = &[
    "RegSetValue",
    "RegSetKeyValue",
    "RegCreateKey",
    "RegDeleteKey",
    "RegDeleteValue",
    "RegDeleteTree",
    "RegCopyTree",
    "RegSaveKey",
    "RegRestoreKey",
    "RegLoadKey",
    "RegRenameKey",
    "windows_registry",
    "winreg::",
    "ShellExecute",
    "IShellDispatch",
    "SHOpenFolderAndSelectItems",
    "SHOpenWithDialog",
    "OpenAs_RunDLL",
    "Launcher::Launch",
    "LaunchUriAsync",
    "LaunchFileAsync",
    "LaunchFolderAsync",
    "LaunchFolderPathAsync",
    "IApplicationActivationManager",
    "open::that",
    "opener::",
    "webbrowser::",
    "CreateProcess",
    "WinExec",
    "tauri_plugin_shell",
    "tauri_plugin_opener",
];
/// Starting a program: winsys's (and the runner's: it runs cargo, npm and the e2e tests).
pub const PROGRAM_WORDS: &[&str] = &["Command::new(", "process::Command"];
pub const WINSYS_CRATES: &[&str] = &[
    "windows-registry",
    "winreg",
    "open",
    "opener",
    "webbrowser",
    "tauri-plugin-shell",
    "tauri-plugin-opener",
];

pub fn winsys_calls(text: &str) -> Vec<(usize, String)> {
    found_in(text, WINSYS_WORDS, false)
}

pub fn program_starts(text: &str) -> Vec<(usize, String)> {
    found_in(text, PROGRAM_WORDS, false)
}

/// Windows' known folders and Equalizer APO's registry key: asked only by winsys, with the stand-in variables first
/// in base::places, or a test would reach your real Documents or APO.
pub fn known_folders_and_apo_key(text: &str) -> Vec<(usize, String)> {
    let mut out = found_in(
        text,
        &[
            "SHGetKnownFolderPath",
            "SHGetFolderPath",
            "SHGetSpecialFolder",
            "FOLDERID_",
            "CSIDL_",
            "KnownFolders",
            "UserDataPaths",
            "Storage::ApplicationData",
            "GetUserProfileDirectory",
            "GetTempPath",
            "ExpandEnvironmentStrings",
            "dirs::",
            "directories::",
            "known_folders",
        ],
        false,
    );
    for (n, line) in code_lines(text) {
        if line
            .to_lowercase()
            .replace("\\\\", "/")
            .replace('\\', "/")
            .contains("software/equalizerapo")
        {
            out.push((n, "Equalizer APO's registry key".to_owned()));
        }
    }
    out
}

/// The variables that name your folders (and Windows'), as a process gets them.
pub const FOLDER_VARIABLES: &[&str] = &[
    "APPDATA",
    "LOCALAPPDATA",
    "USERPROFILE",
    "HOMEDRIVE",
    "HOMEPATH",
    "HOME",
    "TEMP",
    "TMP",
    "TMPDIR",
    "PROGRAMDATA",
    "ALLUSERSPROFILE",
    "PUBLIC",
    "ONEDRIVE",
    "ONEDRIVECONSUMER",
    "ONEDRIVECOMMERCIAL",
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "PROGRAMW6432",
    "SYSTEMROOT",
    "WINDIR",
];

/// The process's own folder variables read (APPDATA, USERPROFILE, TEMP …, all of them at once) and std's guesses of
/// the home and TEMP: only base::places turns them into folders, from a copy a test can give its stand-ins. In a
/// test the process keeps your real variables, so any other reader would reach your real folders.
pub fn folder_variables(text: &str) -> Vec<(usize, String)> {
    let mut out = found_in(
        text,
        &[
            "env::vars(",
            "env::vars_os(",
            "env::home_dir",
            "env::temp_dir",
        ],
        false,
    );
    for (n, line) in code_lines(text) {
        for call in ["var(", "var_os("] {
            let mut from = 0;
            while let Some(at) = line[from..].find(call) {
                from += at + call.len();
                if let Some(name) = literal(&line[from..])
                    && FOLDER_VARIABLES.contains(&name.to_uppercase().as_str())
                {
                    out.push((n, format!("the variable {name}")));
                }
            }
        }
    }
    out.sort();
    out
}

/// What sets the tests' write guard up or widens it (base::guard's start, install, allow, allowed_while, also
/// imported under their own names, and the guard under another name): (line, what). Only the test kit sets it up,
/// and a program's start turns it off; a test that did either could write anywhere.
pub fn guard_setups(text: &str) -> Vec<(usize, String)> {
    const CALLS: &[&str] = &["start", "install", "allow", "allowed_while"];
    let mut out = Vec::new();
    for (n, line) in code_lines(text) {
        let l = line.trim_start();
        if l.starts_with("use ") && l.contains("guard as ") {
            out.push((n, "the guard under another name".to_owned()));
        }
        for call in CALLS {
            if line.contains(&format!("guard::{call}(")) {
                out.push((n, (*call).to_owned()));
            }
        }
        if let Some(rest) = line.trim_start().strip_prefix("use base::guard::")
            && let Some(call) = CALLS.iter().find(|c| {
                rest.split(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '*'))
                    .any(|p| p == **c || p == "*")
            })
        {
            out.push((n, (*call).to_owned()));
        }
    }
    out
}

/// A test that changes the process's variables or current folder (tests run side by side in threads).
pub fn env_or_cwd_changes(text: &str) -> Vec<(usize, String)> {
    found_in(
        text,
        &["set_var(", "remove_var(", "set_current_dir("],
        false,
    )
}

/// The names of the crates a Cargo.toml depends on (every dependencies table, a target's too).
pub fn manifest_deps(toml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_deps = false;
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            let table = line.trim_matches(['[', ']']);
            in_deps = table.ends_with("dependencies");
            if let Some(name) = table.rsplit_once("dependencies.").map(|(_, n)| n) {
                out.push(name.trim().to_owned());
                in_deps = false;
            }
            continue;
        }
        if in_deps && let Some((name, _)) = line.split_once('=') {
            let name = name.trim().trim_matches('"');
            if !name.is_empty() && !name.starts_with('#') {
                out.push(name.to_owned());
            }
        }
    }
    out
}

// ---------------------------------------------------------------- the page

/// Remote content in the page (scripts, styles, pictures, fonts, frames, connections from a web address): the page
/// loads nothing from the internet. A web address you open in your browser (a link's text) is fine.
pub fn remote_content(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let remote = |v: &str| {
        let v = v.trim().trim_matches(['"', '\'', '`']).trim();
        v.starts_with("http:")
            || v.starts_with("https:")
            || v.starts_with("//")
            || v.starts_with("ws:")
            || v.starts_with("wss:")
    };
    for (n, line) in code_lines(text) {
        let l = line.to_lowercase();
        for w in [
            "xmlhttprequest",
            "new websocket(",
            "sendbeacon(",
            "new eventsource(",
        ] {
            if l.contains(w) {
                out.push((n, w.to_owned()));
            }
        }
        // ("from " only in an import or export line: words such as "measured from https://…" are a link's text)
        let module_line =
            l.trim_start().starts_with("import") || l.trim_start().starts_with("export");
        for key in ["url(", "@import ", "fetch(", "import(", "from "] {
            if key == "from " && !module_line {
                continue;
            }
            let mut from = 0;
            while let Some(at) = l[from..].find(key) {
                let rest = &l[from + at + key.len()..];
                from += at + key.len();
                let arg = rest.trim_start().trim_start_matches("url(");
                if remote(arg.split([')', ',', ';', ' ']).next().unwrap_or("")) {
                    out.push((n, format!("{key}… a web address")));
                }
            }
        }
        let mut from = 0;
        while let Some(at) = l[from..].find('<') {
            let tag_start = from + at + 1;
            let end = l[tag_start..].find('>').map_or(l.len(), |e| tag_start + e);
            let tag = &l[tag_start..end];
            from = end.min(l.len());
            let name = tag.split_whitespace().next().unwrap_or("");
            if [
                "script", "link", "img", "iframe", "video", "audio", "source", "object", "embed",
                "image",
            ]
            .contains(&name)
            {
                for attr in ["src=", "href=", "data=", "srcset="] {
                    if let Some(i) = tag.find(attr)
                        && remote(&tag[i + attr.len()..])
                    {
                        out.push((n, format!("<{name} {attr}… a web address")));
                    }
                }
            }
            if from >= l.len() {
                break;
            }
        }
    }
    out
}

/// What a content-security policy allows from outside this app: every source but the page's own ('self' and the
/// other quoted words), data: and blob:, and Tauri's own channel and files (ipc:, http://ipc.localhost, asset:,
/// tauri:). A bare host ("cdn.example.com", "example.org:443"), a scheme ("https:"), a wildcard or a report address
/// counts.
pub fn csp_problems(csp: &str) -> Vec<String> {
    let mut out = Vec::new();
    for directive in csp.split(';') {
        let mut parts = directive.split_whitespace();
        let Some(name) = parts.next() else { continue };
        // (these take words, not sources)
        if matches!(
            name.to_lowercase().as_str(),
            "sandbox" | "trusted-types" | "require-trusted-types-for"
        ) {
            continue;
        }
        for source in parts {
            let s = source.to_lowercase();
            let ours = s.starts_with('\'')
                || matches!(
                    s.as_str(),
                    "http://ipc.localhost" | "ipc:" | "data:" | "blob:" | "asset:" | "tauri:"
                );
            if !ours {
                out.push(format!("{name} {source}"));
            }
        }
    }
    out
}

// ---------------------------------------------------------------- text rules

/// Lines with the typographic apostrophe (U+2019): the app's texts write a plain one (Couldn't, isn't), so the same
/// word looks the same in every message.
pub fn typographic_apostrophes(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| l.contains('\u{2019}'))
        .map(|(n, _)| n + 1)
        .collect()
}

/// A control character (a \b or \f a shell wrote as one): any byte below 32 but tab, line feed and carriage return.
pub fn has_control_character(raw: &[u8]) -> bool {
    raw.iter().any(|&b| b < 32 && !matches!(b, 9 | 10 | 13))
}

/// A .bat file whose line ends aren't all CRLF (Windows' cmd misreads them otherwise).
pub fn bat_not_crlf(raw: &[u8]) -> bool {
    let lf = raw.iter().filter(|&&b| b == b'\n').count();
    let crlf = raw.windows(2).filter(|w| w == b"\r\n").count();
    lf != crlf
}

/// Characters that show as nothing, written as themselves (an edit once turned the escape for U+2028 into the line
/// separator itself; seen only by eye): (line, what).
pub fn invisible_characters(text: &str) -> Vec<(usize, &'static str)> {
    let kinds = [
        ('\u{2028}', "a line separator"),
        ('\u{2029}', "a paragraph separator"),
        ('\u{200B}', "a zero-width space"),
        (
            '\u{FEFF}',
            "a byte-order mark (at the start of a .bat file, cmd reads it as part of the first command)",
        ),
    ];
    let mut out = Vec::new();
    for (n, line) in text.split('\n').enumerate() {
        for (ch, what) in kinds {
            if line.contains(ch) {
                out.push((n + 1, what));
            }
        }
    }
    out
}

/// The length in characters of the deepest file under `dir`, counted from `top` ("rust\target\…").
pub fn deepest_below(top: &Path, dir: &Path) -> usize {
    let mut deepest = 0;
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                todo.push(path);
            } else {
                let rel = path.strip_prefix(top).unwrap_or(&path);
                deepest = deepest.max(rel.to_string_lossy().chars().count());
            }
        }
    }
    deepest
}
