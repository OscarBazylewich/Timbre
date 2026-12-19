//! The settings boxes' rules (tests\ui\test_forms.py's checks of the rules, ported; the main session's J5: the rules
//! are Rust's, and the page keeps the keys, the wheel and the focus): lists read and shown back as AutoEQ Local read
//! and showed them, the limits as AutoEQ Local's limits.js, and a number box's steps within its limits and its pair.
//! test_forms.py's checks of the look, the names a screen reader says, the tags and the focus are the page's.

use base::pyjson::{self, Value};
use eqset::forms::{self, BoxKind, Limits, ProblemKind, Stepped, Typed};
use eqset::py::Num;
use eqset::settings::{LIMIT_PAIRS, Limit, Pair, Rules};
use testkit::checks;

fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

#[test]
fn lists_read_and_shown_back() {
    let mut c = checks();
    let got = (
        forms::parse_list("4-7", true),
        forms::parse_list("6, 4 4", true),
        forms::parse_list("1-99", true),
        forms::parse_list("2.5, x", false),
        forms::fmt_list(&v("[4, 5, 6, 7]")),
        forms::fmt_list(&v("[2, 3.5]")),
        forms::number_text(&Value::Float(5e-05)),
    );
    let ints = |xs: &[i64]| Some(xs.iter().map(|&i| Value::Int(i)).collect::<Vec<_>>());
    c.check(
        "settings boxes: lists read as AutoEQ Local reads them (\"4-10\", \"4, 6, 8\"), and shown back",
        got.0 == ints(&[4, 5, 6, 7])
            && got.1 == ints(&[4, 6])
            && got.2.is_none()
            && got.3.is_none()
            && got.4 == "4-7"
            && got.5 == "2, 3.5"
            && got.6 == "0.00005",
        &got,
    );
}

#[test]
fn limits() {
    let mut c = checks();
    let hz = Limit { min: Num::Int(20), max: Num::Int(20000), unit: Some("Hz"), int: false, list: false };
    let table = [
        ("a.0", hz),
        ("a.1", hz),
        ("n", Limit { min: Num::Int(1), max: Num::Int(32), unit: None, int: true, list: true }),
    ];
    let pairs = [Pair { lo: "a.0", hi: "a.1", strict: true }];
    let l = Limits { table: &table, pairs: &pairs };
    // (the values in use: "a.0" 100, "a.1" 1000)
    let get = v(r#"{"a": [100, 1000]}"#);
    let kind = |key: &str, x: &str| l.check(key, &v(x), &get).map(|p| p.kind);
    let got = (
        kind("a.0", "10"),
        kind("n", "[1.5]"),
        kind("a.0", "1000"),
        kind("a.1", "100"),
        kind("a.0", "500"),
        l.clamp("n", &v("[0, 40, 5]")),
        l.clamp("a.0", &v("5")),
    );
    c.check(
        "settings boxes: limits as AutoEQ Local's limits.js (range, whole numbers, a pair's order, clamping)",
        got.0 == Some(ProblemKind::Range)
            && got.1 == Some(ProblemKind::Range)
            && got.2 == Some(ProblemKind::Pair)
            && got.3 == Some(ProblemKind::Pair)
            && got.4.is_none()
            && got.5 == v("[1, 5, 32]")
            && got.6 == Value::Int(20),
        &got,
    );
}

/// Make an EQ's limits and pairs, and two settings the page holds: Filter counts to try 4, 5, 6 and Q from 0.5 with
/// its "to" values 1 and 2 (test_forms.py's _Boxes).
fn boxes(q_min: f64) -> (Vec<(&'static str, Limit)>, Value) {
    let values = v(&format!(r#"{{"best_fit": {{"filter_counts": [4, 5, 6], "q_min": {q_min}, "q_max": [1, 2]}}}}"#));
    (Rules::this_pc().box_limits(), values)
}

const Q: &str = "best_fit.q_min";
const Q_STEP: Num = Num::Float(0.1);

#[test]
fn a_step_moves_by_its_step() {
    let mut c = checks();
    let (table, values) = boxes(0.5);
    let l = Limits { table: &table, pairs: LIMIT_PAIRS };
    let mut shown = "0.5".to_owned();
    let mut seen = Vec::new();
    for n in [1, 1, -1] {
        if let Stepped::Use { text, value } = forms::step(&l, Q, &shown, n, Q_STEP, &values) {
            seen.push((text.clone(), value));
            shown = text;
        }
    }
    c.check(
        "settings boxes: a step moves a number box by its step, up and down (Q from: 0.5, 0.6, 0.7, then 0.6)",
        seen == [
            ("0.6".to_owned(), Value::Float(0.6)),
            ("0.7".to_owned(), Value::Float(0.7)),
            ("0.6".to_owned(), Value::Float(0.6)),
        ],
        &seen,
    );
}

#[test]
fn a_step_stays_within_its_limits_and_its_pair() {
    let mut c = checks();
    // (Q from 0.03 to 27, and below the lowest "to" value, here 1: a step that would pass one of them changes nothing)
    let mut got = Vec::new();
    for (start, n) in [(0.9, 1), (0.03, -1)] {
        let (table, values) = boxes(start);
        let l = Limits { table: &table, pairs: LIMIT_PAIRS };
        got.push(forms::step(&l, Q, &forms::number_text(&Value::Float(start)), n, Q_STEP, &values));
    }
    c.check(
        "settings boxes: ↑ in a \u{201c}from\u{201d} box one step under its lowest \u{201c}to\u{201d} value, and ↓ in a \
         box at its lowest limit, leave the number as it is",
        got == [Stepped::Nothing, Stepped::Nothing],
        &got,
    );
}

#[test]
fn a_step_on_a_bad_text_at_a_limit_shows_the_value_in_use() {
    let mut c = checks();
    // ("abc" in a box whose setting is at its limit stayed after ↓, with its bad mark)
    let (table, values) = boxes(0.03);
    let l = Limits { table: &table, pairs: LIMIT_PAIRS };
    let bad_before = matches!(forms::typed(&l, Q, BoxKind::Num, "abc", &values), Typed::Bad { .. });
    let stepped = forms::step(&l, Q, "abc", -1, Q_STEP, &values);
    let shown = match &stepped {
        Stepped::ShowInUse { value } => forms::shown(BoxKind::Num, value),
        _ => String::new(),
    };
    c.check(
        "settings boxes: ↓ in a box with a bad text (abc) whose value is at its limit shows the value in use, its bad \
         mark gone",
        bad_before && stepped == Stepped::ShowInUse { value: Value::Float(0.03) } && shown == "0.03",
        &(bad_before, stepped, shown),
    );
}

#[test]
fn nan_among_numbers_is_refused() {
    let mut c = checks();
    // (Python took "nan" in a list of numbers as a value; Rust's sort needs a whole order, which NaN isn't)
    let got = [
        forms::read_box(BoxKind::NumList, "nan, 1, 0, nan, 0.5"),
        forms::read_box(BoxKind::NumList, "3, inf, 1"),
        forms::read_box(BoxKind::IntList, "4-6, nan"),
    ];
    let listed = forms::parse_list("1, nan, 0, nan", false).map(|l| l.len());
    c.check(
        "settings boxes: \"nan\" among the numbers of a list is refused with the box's words; \"inf\" stays a number \
         past the limits",
        got[0] == Err(forms::NUMBERS_WORDS.to_owned())
            && got[1] == Ok(v("[1.0, 3.0, Infinity]"))
            && got[2] == Err(forms::INTEGERS_WORDS.to_owned())
            && listed == Some(4),
        &(got, listed),
    );
}
