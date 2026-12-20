//! Python's own rules that the settings' values and words rely on (py.rs), against what the Python the app ran on
//! gives (tests/fixtures/eqset.json's "python"): format(x, "g") and "+g", float() of a text, round(x, 6), str() and
//! ==. The fixtures hold exact halves too (999999.5 and 123456.5 at 6 digits, 0.0078125 at 6 places), where a
//! rounding that isn't to the even digit shows. And str() and repr() of texts with characters that don't print
//! (eqset.json's "repr").

use std::path::Path;

use base::pyjson::{self, Style, Value};
use eqset::py;
use testkit::checks;

fn part(name: &str) -> &'static [Value] {
    let fx = testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("eqset.json"));
    fx.get("python").and_then(|p| p.get(name)).and_then(Value::as_list).unwrap_or_else(|| panic!("no python.{name}"))
}

fn cells(case: &Value) -> &[Value] {
    case.as_list().expect("a case")
}

fn text(v: &Value) -> &str {
    v.as_str().expect("a text")
}

fn value(t: &Value) -> Value {
    pyjson::loads(text(t)).expect("JSON")
}

#[test]
fn numbers_written_as_python_s_format_g() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in part("format_g") {
        let case = cells(case);
        let x = py::as_f64(&value(&case[0])).expect("a number");
        let got = (py::fmt_g(x), py::fmt_g_signed(x));
        if got.0 != text(&case[1]) || got.1 != text(&case[2]) {
            wrong.push(format!("{}: {got:?}", text(&case[0])));
        }
    }
    c.check(
        "python: numbers written as format(x, \"g\") and \"+g\" write them (6 digits, an exact half to the even one, \
         the exponent's form, nan and inf)",
        wrong.is_empty() && part("format_g").len() > 150,
        &wrong,
    );
}

#[test]
fn texts_read_as_python_s_float() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in part("float_of") {
        let case = cells(case);
        let want = value(&case[1]);
        let got = py::float_of(text(&case[0]));
        let same = match (&want, got) {
            (Value::Float(w), Some(g)) => w.to_bits() == g.to_bits() || (w.is_nan() && g.is_nan()),
            (Value::Dict(_), None) => true,
            _ => false,
        };
        if !same {
            wrong.push(format!("{:?}: {got:?}", text(&case[0])));
        }
    }
    c.check(
        "python: texts read as float() reads them (spaces and digits of any script, \"_\" between digits, inf and nan \
         in any case, a number too large infinite)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn numbers_rounded_and_written_as_python_does() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in part("round6") {
        let case = cells(case);
        let (x, want) = (py::as_f64(&value(&case[0])).unwrap(), py::as_f64(&value(&case[1])).unwrap());
        let got = py::round_places(x, 6);
        if got.to_bits() != want.to_bits() {
            wrong.push(format!("{}: {got}", text(&case[0])));
        }
    }
    c.check("python: round(x, 6), an exact half to the even one", wrong.is_empty(), &wrong);
    let mut wrong = Vec::new();
    for case in part("str") {
        let case = cells(case);
        let got = py::str_of(&value(&case[0]));
        if got != text(&case[1]) {
            wrong.push(format!("{}: {got}", text(&case[0])));
        }
    }
    c.check("python: str() of values (lists and objects with their reprs)", wrong.is_empty(), &wrong);
    let mut wrong = Vec::new();
    for case in part("eq") {
        let case = cells(case);
        let got = py::eq(&value(&case[0]), &value(&case[1]));
        if Some(got) != case[2].as_bool() {
            wrong.push(pyjson::dumps(&Value::List(case.to_vec()), &Style::COMPACT));
        }
    }
    c.check(
        "python: == between values (1 and 1.0, True and 1, an int and a float exactly, objects in any order, NaN never)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn texts_that_dont_print_escaped_as_python_escapes_them() {
    let mut c = checks();
    let fx = testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("eqset.json"));
    let cases = fx.get("repr").and_then(Value::as_list).expect("the fixture's repr");
    let (mut wrong, mut lone) = (Vec::new(), Vec::new());
    for case in cases {
        let case = cells(case);
        let v = value(&case[0]);
        let ours = (py::str_of(&v), py::repr(&v));
        match case[3].as_list() {
            None => {
                if case[1].as_str().is_some_and(|s| s != ours.0) || text(&case[2]) != ours.1 {
                    wrong.push(format!("{}: {ours:?}", text(&case[0])));
                }
            }
            // (a lone surrogate: base's JSON reader makes it U+FFFD, a Rust text can't hold one; Python escapes it)
            Some(as_read) => {
                let python_s_own = text(&case[2]) != text(&as_read[1]);
                if text(&as_read[0]) != ours.0 || text(&as_read[1]) != ours.1 || !python_s_own {
                    lone.push(format!("{}: {ours:?}", text(&case[0])));
                }
            }
        }
    }
    c.check(
        "python: str() and repr() of texts with characters that don't print (control, format, private-use and \
         unassigned characters, separators but the space) escape them as Python 3.14 does (\\x85, \\u200b, \
         \\U000e0001), in the quotes Python picks, alone and inside lists and objects",
        wrong.is_empty() && cases.len() > 60,
        &wrong,
    );
    c.check(
        "python: a lone surrogate, which a Rust text can't hold, is read as U+FFFD and shown as Python shows U+FFFD \
         (Python's own escape, \\ud800, can't be kept)",
        lone.is_empty() && cases.iter().filter(|c| !cells(c)[3].is_null()).count() >= 8,
        &lone,
    );
}
