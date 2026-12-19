//! The types the page gets from these functions, as TypeScript (ts-rs: the page's types are made from them when the
//! studio crate exports its commands), and the JSON the same values go out as: each field as the page reads it.

use base::pyjson::{self, Style, Value};
use eqset::eq_apps::{AppRow, Kind};
use eqset::forms::{BoxKind, Left, Problem, ProblemKind, Stepped, Typed};
use eqset::layouts::LayoutRow;
use eqset::settings::{Limit, Pair};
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
        (one_line(&BoxKind::decl(&cfg)), "type BoxKind = \"num\" | \"intlist\" | \"numlist\";"),
        (one_line(&Typed::decl(&cfg)), "{ \"do\": \"bad\", words: string, } | { \"do\": \"use\", value: unknown, }"),
        (one_line(&Left::decl(&cfg)), "value: unknown,"),
        (one_line(&Left::decl(&cfg)), "show: unknown,"),
        (one_line(&Left::decl(&cfg)), "say: string | null,"),
        (
            one_line(&Stepped::decl(&cfg)),
            "{ \"do\": \"nothing\" } | { \"do\": \"show_in_use\", value: unknown, } | { \"do\": \"use\", text: string, \
             value: unknown, }",
        ),
        (one_line(&Problem::decl(&cfg)), "{ kind: ProblemKind, words: string, }"),
        (one_line(&ProblemKind::decl(&cfg)), "\"range\" | \"pair\""),
        (
            one_line(&Limit::decl(&cfg)),
            "{ min: number, max: number, unit: string | null, int: boolean, list: boolean, }",
        ),
        (one_line(&Pair::decl(&cfg)), "{ lo: string, hi: string, strict: boolean, }"),
        (one_line(&Kind::decl(&cfg)), "\"parametric\" | \"graphic\" | \"curve\""),
        (one_line(&AppRow::decl(&cfg)), "spec?: string,"),
        (one_line(&AppRow::decl(&cfg)), "bands_gain: [number, number] | null,"),
        (one_line(&AppRow::decl(&cfg)), "bands_step: number | null,"),
        (
            one_line(&LayoutRow::decl(&cfg)),
            "{ key: string, name: string, group: string, summary: string, fixed: boolean, shelves: boolean, }",
        ),
    ];
    let missing: Vec<String> =
        wanted.iter().filter(|(d, w)| !d.contains(w)).map(|(d, w)| format!("{w} in {d}")).collect();
    c.check(
        "page types: the boxes' answers, a problem, a limit, a pair and the EQ apps' and layouts' rows have the fields the \
         page reads",
        missing.is_empty(),
        &missing,
    );
    let json = |v: &dyn erased::Out| pyjson::dumps(&v.out(), &Style::COMPACT);
    let got = [
        json(&Typed::Use { value: Value::Int(5) }),
        json(&Stepped::Nothing),
        json(&Stepped::Use { text: "0.6".to_owned(), value: Value::Float(0.6) }),
        json(&Left { value: None, show: Some(Value::Int(500)), say: None }),
        json(&BoxKind::IntList),
    ];
    c.check(
        "page types: the same values go out as JSON of those types",
        got == [
            r#"{"do": "use", "value": 5}"#,
            r#"{"do": "nothing"}"#,
            r#"{"do": "use", "text": "0.6", "value": 0.6}"#,
            r#"{"value": null, "show": 500, "say": null}"#,
            r#""intlist""#,
        ],
        &got,
    );
}

/// Any of the types above as JSON (pyjson's, as the page gets it through serde).
mod erased {
    use base::pyjson::{self, Value};
    use serde::Serialize;

    pub trait Out {
        fn out(&self) -> Value;
    }

    impl<T: Serialize> Out for T {
        fn out(&self) -> Value {
            pyjson::to_value(self).expect("JSON")
        }
    }
}
