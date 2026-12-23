//! THIRD-PARTY-LICENSES.txt, the licenses of the software from other people that is in Timbre: what the installer puts
//! beside the program, and GitHub shows.
//!
//! ```text
//! cargo run -p check --release -- licenses
//! ```
//!
//! It is made, never edited: the libraries and their licenses come from cargo metadata (what the app uses on Windows,
//! not what only its build or its tests use) and from the page's packages (PAGE), each license's text from the
//! library's own files, the same text once. What no package says is in OTHERS (code rewritten from another project, the
//! font, Rust's own library) and TEXTS_FROM (a library that is published without its license's text), with their texts
//! in check\licenses\. A library whose license's text isn't found stops it, so none is left out unseen.
//!
//! A test compares the file with what this makes, so a new or updated library asks for this command.

use std::collections::{BTreeMap, BTreeSet};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::cli;
use crate::procs::CREATE_NO_WINDOW;
use crate::run;

/// The file, in the project's folder and in the program's.
pub const FILE: &str = "THIRD-PARTY-LICENSES.txt";

/// The app's crate.
const APP: &str = "autoeq-studio";

/// Of a choice of licenses, the first of these that the library has a text for.
const PREFERRED: &[&str] = &[
    "MIT",
    "MIT-0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "0BSD",
    "CC0-1.0",
    "Unlicense",
    "Unicode-3.0",
    "Apache-2.0",
    "MPL-2.0",
];

/// What a license's text says, to know a file by its words, whatever its name: every one of these words, white space
/// aside. (MIT-0 is MIT's without its condition: `kinds`.)
const WORDS: &[(&str, &[&str])] = &[
    ("MIT", &["permission is hereby granted, free of charge, to any person obtaining a copy"]),
    ("BSD-2-Clause", &["redistribution and use in source and binary forms"]),
    ("BSD-3-Clause", &["redistribution and use in source and binary forms", "endorse or promote products"]),
    ("ISC", &["permission to use, copy, modify, and/or distribute this software", "appear in all copies"]),
    (
        "0BSD",
        &["permission to use, copy, modify, and/or distribute this software", "without fee is hereby granted. the"],
    ),
    ("Zlib", &["provided 'as-is', without any express or implied warranty", "altered from any source distribution"]),
    ("CC0-1.0", &["cc0 1.0 universal"]),
    ("Unlicense", &["this is free and unencumbered software released into the public domain"]),
    ("Unicode-3.0", &["unicode license v3"]),
    ("Apache-2.0", &["apache license", "version 2.0, january 2004"]),
    ("MPL-2.0", &["mozilla public license", "version 2.0", "1. definitions"]),
];

/// Libraries that are published without their license's text: where it is taken from.
const TEXTS_FROM: &[(&str, Text)] = &[
    // (the same project's, with its text)
    ("alloc-stdlib", Text::Crate("alloc-no-stdlib")),
    // (the MPL is one text for all)
    ("selectors", Text::Crate("cssparser")),
    // (from the projects' own pages on GitHub, 2026-12-23)
    ("dasp_sample", Text::Kept("dasp_sample.txt")),
    ("ts-rs", Text::Kept("ts-rs.txt")),
    ("ts-rs-macros", Text::Kept("ts-rs.txt")),
    ("webview2-com", Text::Kept("webview2-com.txt")),
    ("webview2-com-macros", Text::Kept("webview2-com.txt")),
    ("webview2-com-sys", Text::Kept("webview2-com.txt")),
];

/// The outside packages in the page as it is built (web\dist), with the crate that has a package's text when it has
/// none itself.
pub const PAGE: &[(&str, Option<&str>)] = &[
    ("svelte", None),
    ("clsx", None),
    ("@tauri-apps/api", None),
    ("@tauri-apps/plugin-dialog", Some("tauri-plugin-dialog")),
];

/// Where a text is.
#[derive(Clone, Copy, Debug)]
enum Text {
    /// check\licenses\.
    Kept(&'static str),
    /// From the project's folder.
    Project(&'static str),
    /// Another library's own.
    Crate(&'static str),
    /// There is none.
    None,
}

/// What stands for the license of measurements whose site states none.
const NO_LICENSE: &str = "no license is stated (they are here only to try the app with)";

/// Source files that name another author at their top, where no license file of the library does.
const HEADERS: &[(&str, &str)] = &[
    ("chrono", "src/format/parse.rs"),
    ("color_quant", "src/lib.rs"),
    ("dtoa", "src/diyfp.rs"),
    ("image", "src/codecs/jpeg/transform.rs"),
    ("tao", "src/keyboard.rs"),
    ("tauri", "src/resources/mod.rs"),
    ("tauri-plugin-fs", "src/commands.rs"),
    ("urlpattern", "src/canonicalize_and_process.rs"),
];

/// What is in Timbre and in no package: (its name, what of it is there, its license, where it is from, its text).
const OTHERS: &[(&str, &str, &str, &str, Text)] = &[
    (
        "Rust's standard library",
        "in the program",
        "MIT",
        "https://github.com/rust-lang/rust",
        Text::Kept("rust-std.txt"),
    ),
    (
        "WebView2's loader",
        "in the program",
        "BSD-3-Clause",
        "https://www.nuget.org/packages/Microsoft.Web.WebView2",
        Text::Kept("webview2-loader.txt"),
    ),
    (
        "SciPy",
        "its least squares, its peak finding and some of its filters, written again in Rust",
        "BSD-3-Clause",
        "https://github.com/scipy/scipy",
        Text::Kept("scipy.txt"),
    ),
    (
        "NumPy",
        "some of its arithmetic, written again in Rust",
        "BSD-3-Clause",
        "https://github.com/numpy/numpy",
        Text::Kept("numpy.txt"),
    ),
    (
        "Python",
        "some of its library's rules for texts and web addresses, written again in Rust",
        "PSF-2.0",
        "https://github.com/python/cpython",
        Text::Kept("python.txt"),
    ),
    (
        "Qt",
        "how it draws and scales a picture and reads a hotkey's name, written again in Rust",
        "LGPL-3.0-only",
        "https://code.qt.io/cgit/qt/qtbase.git",
        Text::Kept("qt.txt"),
    ),
    (
        "Poppins",
        "the font",
        "OFL-1.1",
        "https://fonts.google.com/specimen/Poppins",
        Text::Project("web/src/theme/fonts/OFL.txt"),
    ),
    (
        "AutoEq",
        "measurements and targets in the samples",
        "MIT",
        "https://github.com/jaakkopasanen/AutoEq",
        Text::Project("samples/AutoEq LICENSE.txt"),
    ),
    (
        "listener800",
        "the 10 measurements of the Truthear GATe in the samples",
        NO_LICENSE,
        "https://listener800.github.io/5128iem.html",
        Text::None,
    ),
    (
        "Earphones Archive",
        "the measurements of the Apple EarPods in the samples",
        NO_LICENSE,
        "https://earphonesarchive.squig.link",
        Text::None,
    ),
    (
        "Gadgetry Tech",
        "the measurements of the Astro A20X in the samples",
        NO_LICENSE,
        "https://gadgetrytech.squig.link",
        Text::None,
    ),
    (
        "tslib",
        "a few small functions in the screens, inside @tauri-apps/api",
        "0BSD",
        "https://github.com/microsoft/tslib",
        Text::Kept("tslib.txt"),
    ),
    (
        "Inno Setup",
        "the installer and the uninstaller are made with it",
        "Inno Setup License",
        "https://jrsoftware.org/isinfo.php",
        Text::Kept("inno-setup.txt"),
    ),
];

/// Files in a library's folder that aren't in the app: its tests' pictures, and code for other systems.
const NOT_IN_THE_APP: &[&str] = &["tests/", "src/backend/xdg_desktop_portal/"];

/// What a license file without a license says (visibility's LICENSE, beside its real ones).
const NO_TEXT: &[&str] = &["", "No license."];

/// A library (or a part of one) with its license and its texts, each with where in the library it is ("" for the
/// library's own).
#[derive(Clone, Debug)]
struct Part {
    name: String,
    about: String,
    license: String,
    from: String,
    texts: Vec<(String, String)>,
}

/// A text without its layout, to know the same one again.
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The licenses that a text holds.
pub fn kinds(text: &str) -> BTreeSet<&'static str> {
    let low = plain(text).replace(['\u{2018}', '\u{2019}', '"'], "'");
    let mut found: BTreeSet<&str> =
        WORDS.iter().filter(|(_, words)| words.iter().all(|w| low.contains(w))).map(|(name, _)| *name).collect();
    if found.contains("BSD-3-Clause") {
        found.remove("BSD-2-Clause");
    }
    if found.contains("MIT") && !low.contains("permission notice") {
        found.remove("MIT");
        found.insert("MIT-0");
    }
    found
}

/// A license's expression (SPDX, and the older "MIT/Apache-2.0") as the licenses that all hold, each with its choice.
pub fn choices(expression: &str) -> Vec<Vec<String>> {
    let all = expression.replace(" / ", " OR ").replace('/', " OR ");
    all.split(" AND ")
        .map(|one| one.trim_matches(['(', ')', ' ']).split(" OR ").map(|l| l.trim().to_owned()).collect())
        .collect()
}

/// A library's licenses as Timbre takes them, and its texts that say so: of each choice the first of PREFERRED with a
/// text, and every text for something else in it (code from another project in a folder of its own, a notice). Err: the
/// choice that has no text.
pub fn taken(expression: &str, texts: &[(String, String)]) -> Result<(String, Vec<(String, String)>), String> {
    let held: Vec<BTreeSet<&str>> = texts.iter().map(|(_, t)| kinds(t)).collect();
    let all = choices(expression);
    // (only the library's own texts say what it itself is under)
    let own = |kind: &str| texts.iter().zip(&held).any(|((inside, _), h)| inside.is_empty() && h.contains(kind));
    let mut chosen = Vec::new();
    for choice in &all {
        let one =
            PREFERRED.iter().find(|p| choice.iter().any(|c| c == *p) && own(p)).ok_or_else(|| choice.join(" OR "))?;
        chosen.push(*one);
    }
    let offered = |kind: &str| all.iter().flatten().any(|c| c == kind);
    let kept = texts
        .iter()
        .zip(&held)
        .filter(|((inside, _), h)| {
            !inside.is_empty() || h.iter().any(|k| chosen.contains(k)) || !h.iter().any(|k| offered(k))
        })
        .map(|(t, _)| t.clone())
        .collect();
    Ok((chosen.join(" AND "), kept))
}

/// Whether a file's name says that it holds a license or a notice.
fn is_license(inside: &str) -> bool {
    let low = inside.to_lowercase();
    let name = low.rsplit('/').next().unwrap_or(&low);
    let code = [".rs", ".spdx", ".html", ".json", ".py"].iter().any(|e| name.ends_with(e));
    let named =
        ["license", "licence", "copying", "copyright", "notice", "unlicense"].iter().any(|n| name.starts_with(n));
    !code && (named || low.starts_with("licenses/")) && !NOT_IN_THE_APP.iter().any(|n| low.starts_with(n))
}

/// A text file, its lines without white space at their ends.
fn text_of(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes).replace('\u{feff}', "").replace("\r\n", "\n").replace('\u{c}', "");
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    Ok(lines.join("\n").trim_matches('\n').to_owned())
}

/// The licenses and notices in a library's folder: (where in it, the text), its own first.
fn texts_in(folder: &Path) -> Result<Vec<(String, String)>, String> {
    let mut found = Vec::new();
    let mut todo = vec![(String::new(), folder.to_path_buf())];
    while let Some((inside, dir)) = todo.pop() {
        let wrong = |e: std::io::Error| format!("{}: {e}", dir.display());
        for entry in std::fs::read_dir(&dir).map_err(wrong)? {
            let entry = entry.map_err(wrong)?;
            let to = format!("{inside}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                // (a package's own packages are packages of their own)
                if to != "node_modules" {
                    todo.push((format!("{to}/"), entry.path()));
                }
            } else if is_license(&to) {
                // (the files of a folder licenses\ are the library's own; those of a folder in it, another project's)
                let part = to.rsplit_once('/').map_or("", |(f, _)| if f == "licenses" { "" } else { f }).to_owned();
                found.push((part, to, text_of(&entry.path())?));
            }
        }
    }
    found.sort();
    Ok(found.into_iter().map(|(part, _, text)| (part, text)).filter(|(_, t)| !NO_TEXT.contains(&t.as_str())).collect())
}

/// The comments at the top of a source file, without their marks.
pub fn header(source: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut inside = false;
    for line in source.lines().map(str::trim_end) {
        let bare = line.trim_start();
        if inside {
            let (text, ends) = bare.split_once("*/").map_or((line, false), |(t, _)| (t, true));
            out.push(text.trim_start().strip_prefix("* ").unwrap_or(text));
            inside = !ends;
        } else if let Some(text) = bare.strip_prefix("/*") {
            inside = !text.contains("*/");
            out.push(text.split("*/").next().unwrap_or(""));
        } else if let Some(text) = bare.strip_prefix("//") {
            let text = text.strip_prefix(['!', '/']).unwrap_or(text);
            out.push(text.strip_prefix(' ').unwrap_or(text));
        } else if bare.is_empty() {
            out.push("");
        } else {
            break;
        }
    }
    out.join("\n").trim_matches('\n').to_owned()
}

/// What cargo answers in the project's rust folder.
fn cargo(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("cargo")
        .args(args)
        .current_dir(root.join("rust"))
        .env_remove("RUSTC_BOOTSTRAP")
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("cargo couldn't be run: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo {} failed: {}", args[0], String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout)
}

const WINDOWS: &str = "x86_64-pc-windows-msvc";

/// cargo's answer about the libraries of the whole workspace on Windows.
fn metadata(root: &Path) -> Result<Value, String> {
    let out = cargo(root, &["metadata", "--format-version", "1", "--locked", "--filter-platform", WINDOWS])?;
    serde_json::from_slice(&out).map_err(|e| format!("cargo metadata's answer: {e}"))
}

/// What the app alone is built with, as "name v1.2.3" (metadata also has what only other crates' features ask for).
fn of_the_app(root: &Path) -> Result<BTreeSet<String>, String> {
    let form = ["--prefix", "none", "--format", "{p}"];
    let out =
        cargo(root, &[&["tree", "--locked", "-p", APP, "-e", "normal", "--target", WINDOWS], &form[..]].concat())?;
    let first_two = |l: &str| l.split(' ').take(2).collect::<Vec<_>>().join(" ");
    Ok(String::from_utf8_lossy(&out).lines().filter(|l| !l.is_empty()).map(first_two).collect())
}

fn text_at<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn list<'a>(v: &'a Value, pointer: &str) -> &'a [Value] {
    v.pointer(pointer).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// The packages from outside this project that the app uses on Windows, from cargo metadata's answer: what it or a
/// library of it depends on (not for tests or a build; of a macro's own libraries nothing reaches the app).
pub fn libraries(answer: &Value) -> Result<Vec<&Value>, String> {
    let packages: BTreeMap<&str, &Value> = list(answer, "/packages").iter().map(|p| (text_at(p, "id"), p)).collect();
    let nodes: BTreeMap<&str, &Value> = list(answer, "/resolve/nodes").iter().map(|n| (text_at(n, "id"), n)).collect();
    let app = packages.iter().find(|(_, p)| text_at(p, "name") == APP).ok_or("cargo metadata names no app")?;
    let (mut seen, mut todo) = (BTreeSet::new(), vec![*app.0]);
    while let Some(id) = todo.pop() {
        if !seen.insert(id) {
            continue;
        }
        let of_a_macro = packages
            .get(id)
            .is_some_and(|p| list(p, "/targets").iter().any(|t| list(t, "/kind").iter().any(|k| k == "proc-macro")));
        for dep in nodes.get(id).map_or(&[][..], |n| list(n, "/deps")) {
            if !of_a_macro && list(dep, "/dep_kinds").iter().any(|k| k.get("kind").is_none_or(Value::is_null)) {
                todo.push(text_at(dep, "pkg"));
            }
        }
    }
    let outside =
        seen.iter().filter_map(|id| packages.get(id)).filter(|p| p.get("source").is_some_and(|s| !s.is_null()));
    let mut found: Vec<&Value> = outside.copied().collect();
    found.sort_by_key(|p| (text_at(p, "name").to_lowercase(), text_at(p, "version")));
    Ok(found)
}

fn folder_of(package: &Value) -> PathBuf {
    Path::new(text_at(package, "manifest_path")).parent().map(Path::to_path_buf).unwrap_or_default()
}

/// Every part of Timbre from other people: what no package says, the page's packages, the app's libraries.
fn parts(root: &Path) -> Result<[Vec<Part>; 3], String> {
    let answer = metadata(root)?;
    let mut packages = libraries(&answer)?;
    let used = of_the_app(root)?;
    packages.retain(|p| used.contains(&format!("{} v{}", text_at(p, "name"), text_at(p, "version"))));
    let of_crate = |name: &str| -> Result<Vec<(String, String)>, String> {
        let package = packages.iter().find(|p| text_at(p, "name") == name);
        texts_in(&folder_of(package.ok_or_else(|| format!("{name}, whose license's text is used, isn't in the app"))?))
    };
    let read = |from: &Text| -> Result<Vec<(String, String)>, String> {
        let one = |path: PathBuf| Ok(vec![(String::new(), text_of(&path)?)]);
        match from {
            Text::Kept(name) => one(root.join("rust").join("check").join("licenses").join(name)),
            Text::Project(path) => one(root.join(path)),
            Text::Crate(name) => of_crate(name),
            Text::None => Ok(Vec::new()),
        }
    };
    let part = |name: String, expression: &str, from: String, texts: &[(String, String)]| -> Result<Part, String> {
        let (license, texts) =
            taken(expression, texts).map_err(|l| format!("{name}: the text of its license ({l}) wasn't found"))?;
        Ok(Part { name, about: String::new(), license, from, texts })
    };
    let mut others = Vec::new();
    for (name, about, license, from, text) in OTHERS {
        let (name, about) = ((*name).to_owned(), (*about).to_owned());
        others.push(Part { name, about, license: (*license).to_owned(), from: (*from).to_owned(), texts: read(text)? });
    }
    let mut page = Vec::new();
    for (name, from) in PAGE {
        let folder = root.join("web").join("node_modules").join(name);
        let raw = std::fs::read(folder.join("package.json"))
            .map_err(|e| format!("{}: {e} (npm ci in web\\ gets it)", folder.display()))?;
        let json: Value = serde_json::from_slice(&raw).map_err(|e| format!("{name}'s package.json: {e}"))?;
        let texts = from.map_or_else(|| texts_in(&folder), of_crate)?;
        let version = text_at(&json, "version");
        page.push(part(
            format!("{name} {version}"),
            text_at(&json, "license"),
            format!("https://www.npmjs.com/package/{name}/v/{version}"),
            &texts,
        )?);
    }
    let mut libraries = Vec::new();
    for package in &packages {
        let (name, version) = (text_at(package, "name"), text_at(package, "version"));
        let mut texts = texts_in(&folder_of(package))?;
        if let Some((_, from)) = TEXTS_FROM.iter().find(|(n, _)| *n == name) {
            texts.extend(read(from)?);
        }
        for (_, file) in HEADERS.iter().filter(|(n, _)| *n == name) {
            let said = header(&text_of(&folder_of(package).join(file))?);
            if !said.to_lowercase().contains("copyright") {
                return Err(format!("{name} {version}: {file} names no author any more (HEADERS in licenses.rs)"));
            }
            texts.push(((*file).to_owned(), said));
        }
        libraries.push(part(
            format!("{name} {version}"),
            text_at(package, "license"),
            format!("https://crates.io/crates/{name}/{version}"),
            &texts,
        )?);
    }
    Ok([others, page, libraries])
}

/// The file's text for the project at `root`.
pub fn made(root: &Path) -> Result<String, String> {
    let groups = parts(root)?;
    // (each different text once, in the order of its first use, with who uses it)
    let mut numbers: BTreeMap<String, usize> = BTreeMap::new();
    let mut texts: Vec<(&str, Vec<String>)> = Vec::new();
    let mut lists = Vec::new();
    for group in &groups {
        let mut lines = Vec::new();
        for p in group {
            let mut used = BTreeSet::new();
            for (inside, text) in &p.texts {
                let n = *numbers.entry(plain(text)).or_insert_with(|| {
                    texts.push((text, Vec::new()));
                    texts.len()
                });
                let user = if inside.is_empty() { p.name.clone() } else { format!("{} ({inside})", p.name) };
                let users = &mut texts[n - 1].1;
                if !users.contains(&user) {
                    users.push(user);
                }
                used.insert(n);
            }
            let about = if p.about.is_empty() { String::new() } else { format!(" ({})", p.about) };
            let used: Vec<String> = used.iter().map(usize::to_string).collect();
            let texts = match used.len() {
                0 => String::new(),
                1 => format!(", text {}", used[0]),
                _ => format!(", texts {}", used.join(", ")),
            };
            lines.push(format!("{}{about}\n    {}{texts}\n    {}", p.name, p.license, p.from));
        }
        lists.push(lines.join("\n"));
    }
    let line = "=".repeat(80);
    let [others, page, libraries] = &lists[..] else { return Err("three lists".to_owned()) };
    let mut out = format!(
        "THIRD-PARTY LICENSES\n\
         ====================\n\n\
         Timbre has its own license (MIT). This file is about the software and the data from other people that\n\
         Timbre contains: the license of each part, where the part is from, and the text of each license.\n\n\
         - If a part has more than one license to select from, this file shows the license that Timbre uses.\n\
         - Timbre contains the libraries as they are published, with no changes. The address of a library has its\n  \
           source code. This includes the libraries with the Mozilla Public License (MPL-2.0).\n\
         - A number after \"text\" is the number of a license text in the last section.\n\n\n\
         PARTS THAT ARE NOT LIBRARIES\n\
         ----------------------------\n\n{others}\n\n\n\
         LIBRARIES OF THE SCREENS\n\
         ------------------------\n\n{page}\n\n\n\
         LIBRARIES OF THE PROGRAM\n\
         ------------------------\n\n{libraries}\n\n\n\
         LICENSE TEXTS\n\
         -------------\n"
    );
    for (n, (text, users)) in texts.iter().enumerate() {
        out.push_str(&format!("\n{line}\nText {}\n{}\n{line}\n\n{text}\n", n + 1, wrapped("For: ", users)));
    }
    Ok(out)
}

/// Names with commas in lines of up to 100 characters.
fn wrapped(before: &str, names: &[String]) -> String {
    let mut lines = vec![before.to_owned()];
    for (i, name) in names.iter().enumerate() {
        let name = if i + 1 < names.len() { format!("{name}, ") } else { name.clone() };
        let last = lines.last().map_or(0, |l| l.chars().count());
        if last > before.len() && last + name.trim_end().chars().count() > 100 {
            lines.push(" ".repeat(before.len()));
        }
        if let Some(l) = lines.last_mut() {
            l.push_str(&name);
        }
    }
    lines.iter().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n")
}

/// Err, in words, when the project's file isn't the one that `made` makes.
pub fn up_to_date(root: &Path) -> Result<(), String> {
    let there = std::fs::read(root.join(FILE)).unwrap_or_default();
    if there == made(root)?.as_bytes() {
        return Ok(());
    }
    Err(format!("{FILE} is not up to date. Make it with: cargo run -p check --release -- licenses"))
}

/// The command's whole run from its arguments (after "licenses"): the exit code.
pub fn main_with(args: &[String]) -> i32 {
    match args {
        [] => {}
        [one] if one == "--help" || one == "-h" => {
            println!("{}", cli::LICENSES_USAGE);
            return 0;
        }
        [other, ..] => {
            eprintln!("check licenses: no such option: {other}");
            return 2;
        }
    }
    let root = run::own_project();
    let done = made(&root).and_then(|text| {
        base::files::write_atomic(&root.join(FILE), text.as_bytes()).map_err(|e| format!("{FILE}: {e}"))
    });
    match done {
        Ok(()) => {
            println!("Result: {}", root.join(FILE).display());
            0
        }
        Err(e) => {
            println!("{e}");
            1
        }
    }
}
