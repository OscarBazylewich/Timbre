//! The types Find… and This PC hand the page, as TypeScript (ts-rs: the page's types are made from them when the
//! studio crate exports its commands), and the JSON the same values go out and come in as: each field as the page
//! reads or sends it.

mod common;

use base::pyjson::{self, Style};
use common::{ask, data, find, view};
use find::{Choices, FileRow, Filters, FindAnswer, FindAsk, FoundRow, Line, Mark, Src, Tab, TabCount, Tag};
use library::{LibraryNews, LibraryStatus};
use store::Kind;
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
        (one_line(&FindAsk::decl(&cfg)), "kind: Kind, tab: Tab,"),
        (one_line(&FindAsk::decl(&cfg)), "busy: string | null,"),
        (one_line(&Filters::decl(&cfg)), "{ rig: string, form: string, site: string, sure: boolean, dl: boolean, }"),
        (one_line(&Tab::decl(&cfg)), "\"all\" | \"app\" | \"pc\" | \"db\""),
        (one_line(&Src::decl(&cfg)), "\"app\" | \"pc\" | \"db\""),
        (one_line(&FindAnswer::decl(&cfg)), "lines: Array<Line>, tabs: Array<TabCount>, rig: Choices,"),
        (one_line(&FindAnswer::decl(&cfg)), "status: string,"),
        (one_line(&Line::decl(&cfg)), "{ \"line\": \"row\", row: FoundRow, }"),
        (one_line(&Line::decl(&cfg)), "{ \"line\": \"note\", words: string, }"),
        (one_line(&Mark::decl(&cfg)), "{ \"mark\": \"trace\", words: string, tip: string, }"),
        (one_line(&FoundRow::decl(&cfg)), "preview: Button | null,"),
        (one_line(&FoundRow::decl(&cfg)), "files_shown: boolean | null,"),
        (one_line(&FileRow::decl(&cfg)), "included: boolean,"),
        (one_line(&TabCount::decl(&cfg)), "count: string,"),
        (one_line(&Choices::decl(&cfg)), "{ choices: Array<Choice>, chosen: number, }"),
        (one_line(&Tag::decl(&cfg)), "{ words: string, tip: string, }"),
        (one_line(&LibraryStatus::decl(&cfg)), "finished: number | null, error: string, count: number,"),
        (one_line(&LibraryNews::decl(&cfg)), "app_changes: number, changes: number,"),
    ];
    let missing: Vec<String> =
        wanted.iter().filter(|(d, w)| !d.contains(w)).map(|(d, w)| format!("{w} in {d}")).collect();
    c.check(
        "page types: Find…'s ask, its answer (lines, rows, marks, tabs, filters' lists) and This PC's state have the \
         fields the page reads and sends",
        missing.is_empty(),
        &missing,
    );
}

#[test]
fn the_json_the_page_gets_and_sends() {
    let mut c = checks();
    let d = data();
    let a = find().rows(&ask(Kind::Measurement, Tab::All, "linked"), &view(d, &d.inputs, false, false, false, true));
    let json = pyjson::to_string(&a, &Style::COMPACT).expect("the answer as JSON");
    c.check(
        "page types: Find…'s answer goes out with each line's kind, each row's mark by its kind, its tab by its name",
        json.contains(r#"{"line": "heading", "words": "#)
            && json.contains(r#""mark": {"mark": "trace", "words": "#)
            && json.contains(r#""tab": "all""#)
            && json.contains(r#""src": "db""#),
        &json.chars().take(400).collect::<String>(),
    );
    let sent = r#"{"kind": "target", "tab": "pc", "words": "gate", "any_kind": true,
        "filters": {"rig": "fits", "form": "", "site": "", "sure": true, "dl": false}}"#;
    let got: Result<FindAsk, _> = pyjson::from_str(sent);
    c.check(
        "page types: Find…'s ask comes in as the page sends it (files shown, previews and a Use downloading may be \
         left out)",
        got.as_ref().is_ok_and(|g| {
            g.kind == Kind::Target
                && g.tab == Tab::Pc
                && g.any_kind
                && g.filters.rig == "fits"
                && g.filters.sure
                && g.expanded.is_empty()
                && g.busy.is_none()
        }),
        &got,
    );
}
