//! The types the page gets from eq_analysis and eq_auto, as TypeScript (ts-rs: the page's types are made from them
//! when the studio crate exports its commands): each field as the page reads it, and an analysis the page sends back
//! read again as it was.

use autoset::{Analysis, AutoResult, BandWhy, Note, Plan};
use base::pyjson;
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
        (one_line(&BandWhy::decl(&cfg)), "\"default\" | \"agree\" | \"unstable\" | \"data\""),
        (one_line(&Analysis::decl(&cfg)), "n_files: number,"),
        (one_line(&Analysis::decl(&cfg)), "unstable_from: number | null,"),
        (one_line(&Analysis::decl(&cfg)), "band_why: BandWhy,"),
        (one_line(&Analysis::decl(&cfg)), "score_top?: number,"),
        (one_line(&Analysis::decl(&cfg)), "q_at: number | null,"),
        (one_line(&Analysis::decl(&cfg)), "key?: string,"),
        (one_line(&Note::decl(&cfg)), "{ path: string, text: string, }"),
        (one_line(&Plan::decl(&cfg)), "{ values: Record<string, unknown>, notes: Array<Note>, }"),
        (one_line(&AutoResult::decl(&cfg)), "values: Record<string, unknown>,"),
        (one_line(&AutoResult::decl(&cfg)), "manual: Array<string>,"),
        (one_line(&AutoResult::decl(&cfg)), "seconds: number, time: string, search: string, short: string,"),
        (one_line(&AutoResult::decl(&cfg)), "analysis: Analysis | null,"),
    ];
    let missing: Vec<String> =
        wanted.iter().filter(|(d, w)| !d.contains(w)).map(|(d, w)| format!("{w} in {d}")).collect();
    c.check(
        "page types: the analysis, a note, a plan and eq_auto's answer have the fields the page reads",
        missing.is_empty(),
        &missing,
    );
    let sent = r#"{"n_files": 2, "data_top": 19750, "unstable_from": 10093, "agree_to": 8000, "band_top": 10000,
        "band_why": "default", "score_top": 10000, "need_boost": 11.35, "boost_at": 4432, "need_cut": -2.69,
        "cut_at": 82, "features": 9, "q_need": 9.53, "q_at": 9527, "bass_step": -1.7, "treble_step": 0.0,
        "no_eq_rms": 4.009, "key": "ab12"}"#;
    let read: Result<Analysis, _> = pyjson::from_str(sent);
    let back = read.as_ref().map(|an| pyjson::dumps(&pyjson::to_value(an).expect("a value"), &pyjson::Style::COMPACT));
    let want = pyjson::dumps(&pyjson::loads(sent).expect("JSON"), &pyjson::Style::COMPACT);
    c.check(
        "an analysis the page sends back is read as it was sent, and written again the same, key order and numbers kept",
        back.as_ref().ok() == Some(&want),
        &(back, want),
    );
}
