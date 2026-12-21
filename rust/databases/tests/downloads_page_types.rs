//! The types the page gets from the downloads, as TypeScript (ts-rs: the page's types are made from them when the
//! studio crate exports its commands), and the JSON the same values go out as: each field as 1.7.17's answers had it.

use base::pyjson::{self, Style};
use databases::{EntryInfo, ListOnly};
use testkit::checks;
use ts_rs::{Config, TS};

/// A declaration on one line, its doc comments left out.
fn one_line(decl: &str) -> String {
    let lines: Vec<&str> =
        decl.lines().map(str::trim).filter(|l| !l.starts_with("/**") && !l.starts_with('*')).collect();
    lines.join(" ")
}

#[test]
fn the_page_s_types() {
    let mut c = checks();
    let cfg = Config::new().with_large_int("number");
    let list_only = one_line(&ListOnly::decl(&cfg));
    let entry = one_line(&EntryInfo::decl(&cfg));
    let wanted = [
        (&list_only, "{ id: string, message: string, }"),
        (&entry, "{ id: string, kind: string, name: string, sub: string, tag: string, site: string, site_url: string,"),
        (&entry, "link: string | null, site_page: boolean, }"),
    ];
    let missing: Vec<String> =
        wanted.iter().filter(|(d, w)| !d.contains(w)).map(|(d, w)| format!("{w} in {d}")).collect();
    c.check(
        "page types: Use's and Preview's answer for an entry the app can't download, and the entry the wait for a \
         graph screenshot shows, have the fields the page reads",
        missing.is_empty(),
        &missing,
    );
    let answer = ListOnly { id: "f38d3ba34282".into(), message: "Fake site blocks direct downloads.".into() };
    let info = EntryInfo {
        id: "f38d3ba34282".into(),
        kind: "measurement".into(),
        name: "Truthear Gate".into(),
        sub: "Truthear".into(),
        tag: "Fake".into(),
        site: "Fake site".into(),
        site_url: "https://fake.squig.link/".into(),
        link: None,
        site_page: false,
    };
    let (a, e) = (json(&answer), json(&info));
    c.check(
        "page types: the list-only answer and the wait's entry go out as 1.7.17's answers had them (no link: null)",
        a == r#"{"id": "f38d3ba34282", "message": "Fake site blocks direct downloads."}"#
            && e == r#"{"id": "f38d3ba34282", "kind": "measurement", "name": "Truthear Gate", "sub": "Truthear", "tag": "Fake", "site": "Fake site", "site_url": "https://fake.squig.link/", "link": null, "site_page": false}"#,
        &(a, e),
    );
}

/// A value's JSON as the page gets it.
fn json<T: serde::Serialize>(value: &T) -> String {
    pyjson::dumps(&pyjson::to_value(value).unwrap(), &Style::COMPACT)
}
