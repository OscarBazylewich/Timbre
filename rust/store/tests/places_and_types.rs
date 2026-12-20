//! Where the store keeps its files (1.7.17's places: History, the EQs to compare and the record of sources in
//! data\eq, your targets and measurements in your files' folder), and the types the page gets from it, as TypeScript
//! (ts-rs: the page's types are made from them when the studio crate exports its commands) and as JSON.

use std::sync::Arc;

use base::clock::SystemClock;
use base::pyjson::{self, Style};
use store::Store;
use store::inputs::{Added, InputsState, Kind, MeasurementRow};
use testkit::{checks, session};
use ts_rs::{Config, TS};

#[test]
fn the_files_where_1_7_17_keeps_them() {
    let mut c = checks();
    let places = session().places();
    let store = Store::new(&places, Arc::new(SystemClock));
    let wanted = [
        (store.history.path().to_path_buf(), places.data.join("eq").join("history.json")),
        (store.listening.path().to_path_buf(), places.data.join("eq").join("listen.json")),
        (store.sources.path().to_path_buf(), places.data.join("eq").join("sources.json")),
        (store.inputs.folder(Kind::Target).to_path_buf(), places.root.join("Targets")),
        (store.inputs.folder(Kind::Measurement).to_path_buf(), places.root.join("Measurements")),
    ];
    let wrong: Vec<_> = wanted.iter().filter(|(got, want)| got != want).collect();
    c.check(
        "store: History, the EQs to compare and the record of sources in data\\eq, your targets and measurements in \
         your files' folder, as 1.7.17 keeps them",
        wrong.is_empty(),
        &wrong,
    );
}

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
    let decls = [
        one_line(&Kind::decl(&cfg)),
        one_line(&InputsState::decl(&cfg)),
        one_line(&MeasurementRow::decl(&cfg)),
        one_line(&Added::decl(&cfg)),
    ];
    let wanted = [
        "type Kind = \"target\" | \"measurement\";",
        "{ targets: Array<string>, active_target: string, measurements: Array<MeasurementRow>, device: string, }",
        "{ name: string, included: boolean, }",
        "{ names: Array<string>, created: Array<string>, }",
    ];
    let missing: Vec<String> =
        decls.iter().zip(wanted).filter(|(d, w)| !d.contains(w)).map(|(d, w)| format!("{w} in {d}")).collect();
    c.check(
        "page types: a file's kind, the lists of targets and measurements and an add's names have the fields the page \
         reads",
        missing.is_empty(),
        &missing,
    );
    let state = InputsState {
        targets: vec!["T.csv".to_owned()],
        active_target: "T.csv".to_owned(),
        measurements: vec![MeasurementRow { name: "GATe L1.txt".to_owned(), included: false }],
        device: String::new(),
    };
    let json = pyjson::dumps(&pyjson::to_value(&state).unwrap(), &Style::COMPACT);
    c.check(
        "page types: the lists go out as 1.7.17's inputs went (its keys in their order)",
        json == r#"{"targets": ["T.csv"], "active_target": "T.csv", "measurements": [{"name": "GATe L1.txt", "included": false}], "device": ""}"#
            && pyjson::dumps(&pyjson::to_value(&Kind::Measurement).unwrap(), &Style::COMPACT) == "\"measurement\"",
        &json,
    );
}
