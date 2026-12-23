//! THIRD-PARTY-LICENSES.txt (check\src\licenses.rs): the project's file is the one the command makes, and how the
//! command knows a license, takes one of several, and finds the libraries that are in the app.

use std::collections::BTreeSet;

use check::licenses::{self, FILE, PAGE, choices, kinds, libraries};
use testkit::{checks, project};

const UP_TO_DATE: &str = "licenses: THIRD-PARTY-LICENSES.txt is what the command makes now (after a library is added, updated or \
     removed: cargo run -p check --release -- licenses)";

#[test]
fn the_file_is_up_to_date() {
    let mut c = checks();
    if !project().join("web").join("node_modules").is_dir() {
        c.skipped("the page's packages aren't here (npm ci in web\\ gets them)", &[UP_TO_DATE]);
        return;
    }
    let said = licenses::up_to_date(&project());
    c.check(UP_TO_DATE, said.is_ok(), &said);
}

#[test]
fn every_part_has_its_license_and_its_text() {
    let mut c = checks();
    let text = std::fs::read_to_string(project().join(FILE)).unwrap_or_default();
    let (lists, texts) = text.split_once("\nLICENSE TEXTS\n").unwrap_or_default();
    let used: Vec<usize> = lists
        .lines()
        .filter(|l| l.starts_with("    ") && !l.starts_with("    http") && !l.contains("no license is stated"))
        .flat_map(|l| l.rsplit_once(" text").map_or("", |(_, n)| n.trim_start_matches('s')).split(','))
        .map(|n| n.trim().parse().unwrap_or(0))
        .collect();
    let there = texts.lines().filter(|l| l.strip_prefix("Text ").is_some_and(|n| n.parse::<usize>().is_ok())).count();
    let never: Vec<usize> = (1..=there).filter(|n| !used.contains(n)).collect();
    c.check(
        "licenses: each part names texts that are in the file, and each text is some part's",
        there > 50 && used.len() > 300 && used.iter().all(|n| (1..=there).contains(n)) && never.is_empty(),
        &(there, used.len(), &never),
    );
    let wanted = [
        "\nSciPy (",
        "\nNumPy (",
        "\nPython (",
        "\nQt (",
        "\nPoppins (",
        "\nAutoEq (",
        "\nInno Setup (",
        "\nWebView2's loader (",
        "\nRust's standard library (",
        "\ntauri 2.",
        "\nsymphonia 0.",
        "\nopusic-sys 0.",
        "\nsvelte 5.",
    ];
    let missing: Vec<&&str> = wanted.iter().filter(|w| !lists.contains(**w)).collect();
    c.check(
        "licenses: the main parts are listed, and libopus's and mimalloc's own texts, inside the libraries that hold \
         them, are there too",
        missing.is_empty()
            && texts.contains("(opus)")
            && texts.contains("Xiph.Org")
            && texts.contains("(c_src/mimalloc/")
            && texts.contains("Microsoft Corporation, Daan Leijen")
            && texts.contains("(licenses/xi-editor)")
            && texts.contains("Peter J. Verveer")
            && texts.contains("the Independent JPEG Group"),
        &missing,
    );
}

/// The packages that the page's own files import ("svelte/store" is svelte's, "@tauri-apps/api/core" @tauri-apps/api's).
fn imported() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut todo = vec![project().join("web").join("src")];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                todo.push(entry.path());
                continue;
            }
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            for line in text.lines().filter(|l| !l.trim_start().starts_with("import type")) {
                let from = [" from \"", "import \"", "import(\""].iter().find_map(|w| line.split_once(w));
                let Some(name) = from.and_then(|(_, r)| r.split('"').next()) else { continue };
                if !name.is_empty() && !name.starts_with(['.', '/', '$']) {
                    found.insert(
                        name.split('/').take(if name.starts_with('@') { 2 } else { 1 }).collect::<Vec<_>>().join("/"),
                    );
                }
            }
        }
    }
    found
}

#[test]
fn the_page_s_packages_are_known() {
    let mut c = checks();
    let raw = std::fs::read(project().join("web").join("package.json")).unwrap_or_default();
    let json: serde_json::Value = serde_json::from_slice(&raw).unwrap_or_default();
    let used: Vec<&String> = json["dependencies"].as_object().map(|o| o.keys().collect()).unwrap_or_default();
    let unknown: Vec<&&String> = used.iter().filter(|u| !PAGE.iter().any(|(name, _)| *name == u.as_str())).collect();
    c.check(
        "licenses: every package that web\\package.json says is in the page is in the file's list",
        !used.is_empty() && unknown.is_empty(),
        &(&used, &unknown),
    );
    let imported = imported();
    let unknown: Vec<&String> = imported.iter().filter(|i| !PAGE.iter().any(|(name, _)| name == i)).collect();
    c.check(
        "licenses: every package that a file of web\\src imports is in the file's list",
        imported.contains("svelte") && imported.contains("@tauri-apps/api") && unknown.is_empty(),
        &(&imported, &unknown),
    );
}

#[test]
fn a_license_is_known_by_its_words() {
    let mut c = checks();
    let of = |text: &str| kinds(text).into_iter().collect::<Vec<_>>();
    let mit = "Permission is hereby granted, free of charge,\n to any person obtaining a copy of this software";
    let bsd = "Redistribution and use in source and binary forms, with or without";
    let seen = [
        of(&format!("{mit}. The above copyright notice and this permission notice shall be included")),
        of(mit),
        of(bsd),
        of(&format!("{bsd} … may be used to endorse or promote products derived")),
        of("Apache License\n   Version 2.0, January 2004"),
        of("Copyright (c) somebody"),
    ];
    c.check(
        "licenses: a text is known by its words, whatever its layout; MIT without its condition is MIT-0, and a notice \
         alone is no license",
        seen == [vec!["MIT"], vec!["MIT-0"], vec!["BSD-2-Clause"], vec!["BSD-3-Clause"], vec!["Apache-2.0"], vec![]],
        &seen,
    );
    let split =
        [choices("MIT/Apache-2.0"), choices("(MIT OR Apache-2.0) AND Unicode-3.0"), choices("BSD-3-Clause AND MIT")];
    let want: [Vec<Vec<&str>>; 3] = [
        vec![vec!["MIT", "Apache-2.0"]],
        vec![vec!["MIT", "Apache-2.0"], vec!["Unicode-3.0"]],
        vec![vec!["BSD-3-Clause"], vec!["MIT"]],
    ];
    c.check(
        "licenses: a library's licenses are read as those that all hold, each with its choice",
        split == want,
        &split,
    );
}

#[test]
fn a_library_s_licenses_and_their_texts() {
    let mut c = checks();
    let mit = "Permission is hereby granted, free of charge, to any person obtaining a copy; this permission notice";
    let apache = "Apache License Version 2.0, January 2004";
    let mpl = "Mozilla Public License Version 2.0 1. Definitions";
    let texts = |of: &[&str]| of.iter().map(|t| (String::new(), (*t).to_owned())).collect::<Vec<_>>();
    let taken = |license: &str, of: &[&str]| {
        licenses::taken(license, &texts(of)).map(|(l, t)| (l, t.into_iter().map(|(_, t)| t).collect::<Vec<_>>()))
    };
    let both = taken("MIT OR Apache-2.0", &[apache, mit]);
    let only = taken("MIT OR Apache-2.0", &[apache]);
    let more = taken("MIT", &[mit, mpl, "Copyright notice of a part"]);
    let none = taken("MIT AND MPL-2.0", &[mit]);
    let nested = [(String::new(), mit.to_owned()), ("licenses/other".to_owned(), apache.to_owned())];
    let other_s = licenses::taken("Apache-2.0", &nested).map(|(l, t)| (l, t.len()));
    let nested = licenses::taken("MIT OR Apache-2.0", &nested).map(|(l, t)| (l, t.len()));
    c.check(
        "licenses: the text of another project's code in a library stays, though the library itself offers that license, and is no text of the library's own license",
        nested == Ok(("MIT".into(), 2)) && other_s == Err("Apache-2.0".into()),
        &(&nested, &other_s),
    );
    let tops = [
        "// Copyright A\n// B\n\nuse x; // no",
        "/*\n * Copyright A\n * B\n */\nfn x() {}",
        "//! Copyright A\n//! B\nx",
    ];
    let tops = tops.map(licenses::header);
    c.check(
        "licenses: a source file's top comments are read without their marks, however they are written",
        tops.iter().all(|t| t == "Copyright A\nB"),
        &tops,
    );
    c.check(
        "licenses: of a choice MIT is taken, or the one that has its text; a text for something else in the library stays; \
         a license without its text stops the command and is named",
        both == Ok(("MIT".into(), vec![mit.into()]))
            && only == Ok(("Apache-2.0".into(), vec![apache.into()]))
            && more == Ok(("MIT".into(), vec![mit.into(), mpl.into(), "Copyright notice of a part".into()]))
            && none == Err("MPL-2.0".into()),
        &(&both, &only, &more, &none),
    );
}

#[test]
fn only_the_libraries_in_the_app_are_listed() {
    let mut c = checks();
    let package = |name: &str, kind: &str, outside: bool| {
        serde_json::json!({"id": name, "name": name, "version": "1.0.0", "targets": [{"kind": [kind]}],
            "source": if outside { Some("registry") } else { None }})
    };
    let dep = |name: &str, kind: Option<&str>| serde_json::json!({"pkg": name, "dep_kinds": [{"kind": kind}]});
    let answer = serde_json::json!({
        "packages": [package("autoeq-studio", "bin", false), package("ours", "lib", false), package("used", "lib", true),
            package("a-macro", "proc-macro", true), package("the-macro-s", "lib", true), package("tests", "lib", true),
            package("builds", "lib", true), package("beside", "lib", true)],
        "resolve": {"nodes": [
            {"id": "autoeq-studio", "deps": [dep("ours", None), dep("tests", Some("dev")), dep("builds", Some("build"))]},
            {"id": "ours", "deps": [dep("used", None), dep("a-macro", None)]},
            {"id": "a-macro", "deps": [dep("the-macro-s", None)]},
        ]},
    });
    let found =
        libraries(&answer).map(|l| l.iter().map(|p| p["name"].as_str().unwrap_or("").to_owned()).collect::<Vec<_>>());
    c.check(
        "licenses: the libraries of the app and of its own crates are listed, not those of its tests or its build, nor a \
         macro's own",
        found == Ok(vec!["a-macro".to_owned(), "used".to_owned()]),
        &found,
    );
}
