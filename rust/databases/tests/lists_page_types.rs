//! The types the page gets from the lists, as TypeScript (ts-rs: the page's types are made from them when the
//! studio crate exports its commands), and the JSON the same values go out as: each field as the page reads it.

use base::pyjson::{self, Style};
use databases::{AddedName, DirectoryItem, ListsNews, ListsStatus, SiteStatus};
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
    let wanted = [
        (one_line(&SiteStatus::decl(&cfg)), "name: string,"),
        (one_line(&SiteStatus::decl(&cfg)), "count: number,"),
        (one_line(&SiteStatus::decl(&cfg)), "error: string | null,"),
        (one_line(&SiteStatus::decl(&cfg)), "updated: number | null,"),
        (one_line(&SiteStatus::decl(&cfg)), "list_only: boolean,"),
        (one_line(&ListsStatus::decl(&cfg)), "sites: Array<SiteStatus>,"),
        (one_line(&ListsStatus::decl(&cfg)), "changes: number,"),
        (one_line(&ListsNews::decl(&cfg)), "{ loading: boolean, count: number, changes: number, }"),
        (one_line(&DirectoryItem::decl(&cfg)), "{ name: string, type: string, group: string, url: string, }"),
        (one_line(&AddedName::decl(&cfg)), "{ name: string, group: string, }"),
    ];
    let missing: Vec<String> =
        wanted.iter().filter(|(d, w)| !d.contains(w)).map(|(d, w)| format!("{w} in {d}")).collect();
    c.check(
        "page types: the lists' state, a database's line, the lists' news, squig.link's entries and the names of added \
         databases have the fields the page reads",
        missing.is_empty(),
        &missing,
    );
    let item =
        DirectoryItem { name: "A".into(), kind: "IEMs".into(), group: "iem".into(), url: "https://a.test/".into() };
    let json = pyjson::dumps(&pyjson::to_value(&item).unwrap(), &Style::COMPACT);
    c.check(
        "page types: squig.link's entry goes out with its kind as \"type\", as 1.7.17's answer had it",
        json == r#"{"name": "A", "type": "IEMs", "group": "iem", "url": "https://a.test/"}"#,
        &json,
    );
}
