//! The library is the app's own code: no file of the code it replaces is copied into it, built into it or read by
//! it, and none of that code's names appear in it. This test reads every file of the library and fails on any of
//! the words below; it also checks itself on a planted line, so it cannot pass by reading nothing.

use std::path::{Path, PathBuf};

/// The other code's place, its names, and every way to pull an outside file into a build.
const FORBIDDEN: &[&str] = &[
    "squig",
    "vendor",
    "graphtool",
    "equalizer.js",
    "cringraph",
    "listener800",
    "include_str!",
    "include_bytes!",
    "include!(",
    "#[path",
    "#![path",
    "boa_engine",
    "rquickjs",
    "quickjs",
    "deno_core",
    "mini_racer",
    "\"v8\"",
    "v8 =",
    "tsvparse",
    "f_values",
    "fr_to_ind",
    "avgcurves",
    "smooth_prep",
    "smooth_eval",
    "smooth_param",
    "init_normalize",
    "find_offset",
    "normof",
    "norm_par",
    "setsiteconfig",
    "adjusttarget",
    "loadcurves",
    "previewcurve",
    "countpoints",
    "graphiceqtext",
    "as_graphic_eq",
    "calc_gains",
    "calc_preamp",
    "filters_to_coeffs",
    "lowshelf",
    "highshelf",
    "peaking",
    "graphiceqrawfrequences",
    "graphiceqfrequences",
    "defaultsamplerate",
    "runautoeq",
];

/// The words of FORBIDDEN in a file's text (case left out), with their line numbers.
fn findings(text: &str) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let lower = line.to_lowercase();
        for &w in FORBIDDEN {
            if lower.contains(w) {
                out.push((n + 1, w));
            }
        }
    }
    out
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a folder of the library") {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn the_library_names_nothing_of_the_code_it_replaces() {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let this_file = here.join("tests").join("own_code.rs");
    let mut files = Vec::new();
    for d in ["src", "tests", "examples"] {
        if here.join(d).exists() {
            files_under(&here.join(d), &mut files);
        }
    }
    // (curves' own files only: the workspace's Cargo.lock lists every crate of the app, and the rules crate checks it
    // for JavaScript engines; the app's other crates may name squig.link's filter kinds and the word "vendor")
    for f in [here.join("Cargo.toml"), here.join("BEHAVIOUR.md")] {
        if f.exists() {
            files.push(f);
        }
    }
    assert!(
        files.iter().any(|f| f.ends_with("lib.rs"))
            && files.iter().any(|f| f.ends_with("curves.json")),
        "{files:?}"
    );
    let mut problems = Vec::new();
    for f in &files {
        if *f == this_file {
            continue; // (this file lists the words)
        }
        // (read as bytes: a file that isn't UTF-8 is still searched, not taken as empty)
        let text =
            String::from_utf8_lossy(&std::fs::read(f).expect("a file of the library")).into_owned();
        for (line, word) in findings(&text) {
            problems.push(format!("{}:{line}: {word}", f.display()));
        }
    }
    assert!(
        problems.is_empty(),
        "the library names the code it replaces:\n{}",
        problems.join("\n")
    );
    // (no build script, so nothing is fetched or generated from elsewhere while building)
    assert!(!here.join("build.rs").exists());
}

/// Every library the curves library uses: serde and what it needs, nothing else (no JavaScript engine that could run
/// the old code under another name).
const ALLOWED_PACKAGES: &[&str] = &[
    "proc-macro2",
    "quote",
    "serde",
    "serde_core",
    "serde_derive",
    "syn",
    "unicode-ident",
];

/// The names under curves' own [dependencies] (its Cargo.toml): the libraries the shipped library is built with. Its
/// [dev-dependencies] (serde_json, for reading the fixtures) build only its tests.
fn own_dependencies(cargo_toml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_deps = false;
    for line in cargo_toml.lines().map(str::trim) {
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
        } else if let Some((name, _)) = line
            .split_once('=')
            .filter(|_| in_deps && !line.starts_with('#'))
        {
            out.push(name.trim().trim_matches('"').to_owned());
        }
    }
    out
}

/// The packages the curves library needs, from Cargo.lock's dependency lists, walked from its own [dependencies].
/// Cargo.lock lists each package once with the features of the whole workspace (serde_json there lists indexmap once
/// any crate wants its key order kept): walking from curves' dev-dependencies would check other crates' choices.
fn curves_packages(lock: &str, start: &[String]) -> Vec<String> {
    let mut deps: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    let mut name = String::new();
    let mut in_list = false;
    for line in lock.lines() {
        let l = line.trim();
        if l == "[[package]]" {
            in_list = false;
            name.clear();
        } else if let Some(n) = l.strip_prefix("name = \"") {
            name = n.trim_end_matches('"').to_owned();
            deps.entry(name.clone()).or_default();
        } else if let Some(rest) = l.strip_prefix("dependencies = [") {
            // (Cargo writes one entry a line; an entry is "name", "name version" or "name version (source)")
            in_list = !rest.ends_with(']');
            for entry in rest.trim_end_matches(']').split(',') {
                let dep = entry
                    .trim()
                    .trim_matches('"')
                    .split(' ')
                    .next()
                    .unwrap_or("");
                if !dep.is_empty() {
                    deps.entry(name.clone()).or_default().push(dep.to_owned());
                }
            }
        } else if in_list {
            if l == "]" {
                in_list = false;
            } else {
                let dep = l
                    .trim_end_matches(',')
                    .trim_matches('"')
                    .split(' ')
                    .next()
                    .unwrap_or("");
                deps.entry(name.clone()).or_default().push(dep.to_owned());
            }
        }
    }
    let mut found = start.to_vec();
    let mut i = 0;
    while i < found.len() {
        for d in deps.get(&found[i]).cloned().unwrap_or_default() {
            if !found.contains(&d) {
                found.push(d);
            }
        }
        i += 1;
    }
    found.sort();
    found
}

#[test]
fn curves_uses_only_serde_and_what_it_needs() {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let lock = std::fs::read_to_string(here.join("..").join("Cargo.lock")).expect("Cargo.lock");
    let own =
        own_dependencies(&std::fs::read_to_string(here.join("Cargo.toml")).expect("Cargo.toml"));
    let names = curves_packages(&lock, &own);
    assert!(
        own == ["serde"] && names.contains(&"serde_derive".to_owned()),
        "{own:?} {names:?}"
    );
    let other: Vec<&String> = names
        .iter()
        .filter(|n| !ALLOWED_PACKAGES.contains(&n.as_str()))
        .collect();
    assert!(
        other.is_empty(),
        "libraries curves uses that weren't checked: {other:?}"
    );
}

#[test]
fn the_walk_follows_curves_only_and_finds_a_planted_library() {
    let toml = "[package]\nname = \"curves\"\n\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }\n\n\
        [dev-dependencies]\n# (a comment)\nserde_json = { version = \"1\" }\n";
    let own = own_dependencies(toml);
    assert_eq!(own, ["serde"]);
    let lock = "version = 4\n\n[[package]]\nname = \"curves\"\nversion = \"0.1.0\"\ndependencies = [\n \"serde\",\n \"serde_json\",\n]\n\n\
        [[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
        dependencies = [\n \"serde_derive 1.0.0\",\n]\n\n[[package]]\nname = \"serde_derive\"\nversion = \"1.0.0\"\n\n\
        [[package]]\nname = \"serde_json\"\nversion = \"1.0.0\"\ndependencies = [\n \"indexmap\",\n]\n\n\
        [[package]]\nname = \"indexmap\"\nversion = \"2.0.0\"\n\n[[package]]\nname = \"studio\"\nversion = \"0.1.0\"\n\
        dependencies = [\n \"curves\",\n \"tauri\",\n]\n\n[[package]]\nname = \"tauri\"\nversion = \"2.0.0\"\ndependencies = [\"wry\"]\n";
    // another crate of the workspace (studio), what only it uses (tauri), and what the tests' serde_json takes with
    // the workspace's features (indexmap) are not the library's business
    assert_eq!(curves_packages(lock, &own), ["serde", "serde_derive"]);
    // a library that the curves library itself starts to use is found
    let planted = own_dependencies(&toml.replace(
        "[dev-dependencies]",
        "boa_engine = \"0.20\"\n\n[dev-dependencies]",
    ));
    assert!(curves_packages(lock, &planted).contains(&"boa_engine".to_owned()));
    // and so is one that a library of curves starts to use, written with a version and a source
    let deeper = lock.replace(" \"serde_derive 1.0.0\",\n]",
        " \"serde_derive 1.0.0\",\n \"rquickjs 0.9.0 (registry+https://github.com/rust-lang/crates.io-index)\",\n]");
    assert!(curves_packages(&deeper, &own).contains(&"rquickjs".to_owned()));
}

#[test]
fn the_check_finds_a_planted_name() {
    assert_eq!(
        findings("ok\nlet x = include_str!(\"../../app/eq/vendor/squiglink/equalizer.js\");"),
        vec![
            (2, "squig"),
            (2, "vendor"),
            (2, "equalizer.js"),
            (2, "include_str!")
        ]
    );
    assert_eq!(
        findings("fn smooth_prep() {}\nTsvParse"),
        vec![(1, "smooth_prep"), (2, "tsvparse")]
    );
    assert!(findings("fn read_rows() {} // a low shelf").is_empty());
    assert_eq!(
        findings("#[path = \"../x.rs\"] mod x;\ninclude!(\"y.rs\");"),
        vec![(1, "#[path"), (2, "include!(")]
    );
    assert_eq!(findings("boa_engine = \"0.20\""), vec![(1, "boa_engine")]);
}

/// The one exception the user allowed (2026-12-18): the loudness levelling's tables, numbers copied from the old
/// engine (src/loudness_tables.rs, written by rust/tools/make_loudness_tables.py). The file may hold numbers and
/// the four table names only: no code.
#[test]
fn the_copied_loudness_tables_are_numbers_only() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("loudness_tables.rs");
    let text = std::fs::read_to_string(path).expect("loudness_tables.rs");
    let mut tables = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with("//") || matches!(l, "[" | "]," | "];") {
            continue;
        }
        if let Some(rest) = l.strip_prefix("pub const ") {
            // exactly "NAME: [f64; N] = [" or "NAME: [[f64; N]; 4] = [", nothing else on the line
            let (name, ty) = rest.split_once(": ").unwrap_or(("", ""));
            let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
            let ok_type = ty
                .strip_prefix("[f64; ")
                .and_then(|t| t.strip_suffix("] = ["))
                .is_some_and(digits)
                || ty
                    .strip_prefix("[[f64; ")
                    .and_then(|t| t.strip_suffix("]; 4] = ["))
                    .is_some_and(digits);
            assert!(
                ok_type
                    && name
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'),
                "line {}: {l}",
                n + 1
            );
            tables.push(name.to_owned());
            continue;
        }
        assert!(
            l.chars().all(|c| c.is_ascii_digit() || " ,.-e".contains(c)),
            "line {} isn't numbers: {l}",
            n + 1
        );
    }
    assert_eq!(
        tables,
        ["ISO_2023", "FREE_FIELD_2023", "ISO_2003", "FREE_FIELD_2003"]
    );
}
