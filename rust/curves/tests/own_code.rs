//! The library is the app's own code: no file of the code it replaces is copied into it, built into it or read by
//! it, and none of that code's names appear in it. This test reads every file of the library and fails on any of
//! the words below; it also checks itself on a planted line, so it cannot pass by reading nothing.

use std::path::{Path, PathBuf};

/// The other code's place, its names, and every way to pull an outside file into a build.
const FORBIDDEN: &[&str] = &[
    "squig", "vendor", "graphtool", "equalizer.js", "cringraph", "listener800", "include_str!", "include_bytes!",
    "include!(", "#[path", "#![path", "boa_engine", "rquickjs", "quickjs", "deno_core", "mini_racer", "\"v8\"", "v8 =",
    "tsvparse", "f_values", "fr_to_ind", "avgcurves", "smooth_prep", "smooth_eval", "smooth_param", "init_normalize",
    "find_offset", "normof", "norm_par", "setsiteconfig", "adjusttarget", "loadcurves", "previewcurve", "countpoints",
    "graphiceqtext", "as_graphic_eq", "calc_gains", "calc_preamp", "filters_to_coeffs", "lowshelf", "highshelf",
    "peaking", "graphiceqrawfrequences", "graphiceqfrequences", "defaultsamplerate", "runautoeq",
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
    for f in [here.join("Cargo.toml"), here.join("BEHAVIOUR.md"), here.join("..").join("Cargo.toml"), here.join("..").join("Cargo.lock")] {
        if f.exists() {
            files.push(f);
        }
    }
    assert!(files.iter().any(|f| f.ends_with("lib.rs")) && files.iter().any(|f| f.ends_with("curves.json")), "{files:?}");
    let mut problems = Vec::new();
    for f in &files {
        if *f == this_file {
            continue; // (this file lists the words)
        }
        // (read as bytes: a file that isn't UTF-8 is still searched, not taken as empty)
        let text = String::from_utf8_lossy(&std::fs::read(f).expect("a file of the library")).into_owned();
        for (line, word) in findings(&text) {
            problems.push(format!("{}:{line}: {word}", f.display()));
        }
    }
    assert!(problems.is_empty(), "the library names the code it replaces:\n{}", problems.join("\n"));
    // (no build script, so nothing is fetched or generated from elsewhere while building)
    assert!(!here.join("build.rs").exists());
}

/// Every library curves uses: serde and serde_json and what they need, nothing else (no JavaScript engine that
/// could run the old code under another name).
const ALLOWED_PACKAGES: &[&str] = &["curves", "itoa", "memchr", "proc-macro2", "quote", "serde", "serde_core", "serde_derive",
    "serde_json", "syn", "unicode-ident", "zmij", "ryu"];

/// The packages curves needs, from Cargo.lock's dependency lists, walked from curves. The workspace's other crates
/// and what only they use are left out: this checks the curves library, not the whole app (the whole Cargo.lock is
/// still searched for the forbidden words above, JavaScript engines among them).
fn curves_packages(lock: &str) -> Vec<String> {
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
                let dep = entry.trim().trim_matches('"').split(' ').next().unwrap_or("");
                if !dep.is_empty() {
                    deps.entry(name.clone()).or_default().push(dep.to_owned());
                }
            }
        } else if in_list {
            if l == "]" {
                in_list = false;
            } else {
                let dep = l.trim_end_matches(',').trim_matches('"').split(' ').next().unwrap_or("");
                deps.entry(name.clone()).or_default().push(dep.to_owned());
            }
        }
    }
    let mut found = vec!["curves".to_owned()];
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
    let lock = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("Cargo.lock")).expect("Cargo.lock");
    let names = curves_packages(&lock);
    assert!(names.contains(&"serde".to_owned()) && names.contains(&"serde_json".to_owned()), "{names:?}");
    let other: Vec<&String> = names.iter().filter(|n| !ALLOWED_PACKAGES.contains(&n.as_str())).collect();
    assert!(other.is_empty(), "libraries curves uses that weren't checked: {other:?}");
}

#[test]
fn the_walk_follows_curves_only_and_finds_a_planted_library() {
    let lock = "version = 4\n\n[[package]]\nname = \"curves\"\nversion = \"0.1.0\"\ndependencies = [\n \"serde\",\n \"serde_json\",\n]\n\n\
        [[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
        dependencies = [\n \"serde_derive 1.0.0\",\n]\n\n[[package]]\nname = \"serde_derive\"\nversion = \"1.0.0\"\n\n\
        [[package]]\nname = \"serde_json\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"studio\"\nversion = \"0.1.0\"\n\
        dependencies = [\n \"curves\",\n \"tauri\",\n]\n\n[[package]]\nname = \"tauri\"\nversion = \"2.0.0\"\ndependencies = [\"wry\"]\n";
    // another crate of the workspace (studio) and what only it uses (tauri) are not curves' business
    assert_eq!(curves_packages(lock), ["curves", "serde", "serde_derive", "serde_json"]);
    // a library that curves itself starts to use is found, written with a version and a source
    let planted = lock.replace(" \"serde_json\",\n]",
        " \"serde_json\",\n \"boa_engine 0.20.0 (registry+https://github.com/rust-lang/crates.io-index)\",\n]");
    assert!(curves_packages(&planted).contains(&"boa_engine".to_owned()));
    // and so is one that a library of curves starts to use
    let deeper = lock.replace("[[package]]\nname = \"serde_json\"\nversion = \"1.0.0\"\n",
        "[[package]]\nname = \"serde_json\"\nversion = \"1.0.0\"\ndependencies = [\"rquickjs\"]\n");
    assert!(curves_packages(&deeper).contains(&"rquickjs".to_owned()));
}

#[test]
fn the_check_finds_a_planted_name() {
    assert_eq!(findings("ok\nlet x = include_str!(\"../../app/eq/vendor/squiglink/equalizer.js\");"),
               vec![(2, "squig"), (2, "vendor"), (2, "equalizer.js"), (2, "include_str!")]);
    assert_eq!(findings("fn smooth_prep() {}\nTsvParse"), vec![(1, "smooth_prep"), (2, "tsvparse")]);
    assert!(findings("fn read_rows() {} // a low shelf").is_empty());
    assert_eq!(findings("#[path = \"../x.rs\"] mod x;\ninclude!(\"y.rs\");"), vec![(1, "#[path"), (2, "include!(")]);
    assert_eq!(findings("boa_engine = \"0.20\""), vec![(1, "boa_engine")]);
}

/// The one exception the user allowed (2026-12-18): the loudness levelling's tables, numbers copied from the old
/// engine (src/loudness_tables.rs, written by rust/tools/make_loudness_tables.py). The file may hold numbers and
/// the four table names only: no code.
#[test]
fn the_copied_loudness_tables_are_numbers_only() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("loudness_tables.rs");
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
            let ok_type = ty.strip_prefix("[f64; ").and_then(|t| t.strip_suffix("] = [")).is_some_and(digits)
                || ty.strip_prefix("[[f64; ").and_then(|t| t.strip_suffix("]; 4] = [")).is_some_and(digits);
            assert!(ok_type && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'), "line {}: {l}", n + 1);
            tables.push(name.to_owned());
            continue;
        }
        assert!(l.chars().all(|c| c.is_ascii_digit() || " ,.-e".contains(c)), "line {} isn't numbers: {l}", n + 1);
    }
    assert_eq!(tables, ["ISO_2023", "FREE_FIELD_2023", "ISO_2003", "FREE_FIELD_2003"]);
}
