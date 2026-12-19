//! Python-style JSON beyond what the fixtures recorded: typed values through serde with NaN kept, the deepest
//! nesting read, a lone surrogate, integers past i64, and values from serde_json.

use base::pyjson::{self, MAX_DEPTH, Style, Value};
use serde::{Deserialize, Serialize};
use testkit::checks;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Best,
    Manual,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Entry {
    key: String,
    rms: f64,
    band: Option<(f64, f64)>,
    mode: Mode,
    filters: Vec<Filter>,
    count: u32,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Filter {
    #[serde(rename = "type")]
    kind: String,
    freq: f64,
    enabled: bool,
}

#[test]
fn typed_values_keep_nan_and_their_order() {
    let mut c = checks();
    let e = Entry {
        key: "ab12cd34".into(),
        rms: f64::NAN,
        band: None,
        mode: Mode::Manual,
        filters: vec![Filter {
            kind: "PK".into(),
            freq: 1000.0,
            enabled: true,
        }],
        count: 3,
    };
    let text = pyjson::to_string(&e, &Style::COMPACT).unwrap();
    let back: Entry = pyjson::from_str(&text).unwrap();
    c.check(
        "json: a typed value is written as Python wrote it (NaN as its word, keys in the struct's order) and read back",
        text == r#"{"key": "ab12cd34", "rms": NaN, "band": null, "mode": "manual", "filters": [{"type": "PK", "freq": 1000.0, "enabled": true}], "count": 3}"#
            && back.rms.is_nan()
            && back.filters == e.filters
            && back.mode == Mode::Manual,
        &text,
    );
    let band: Entry =
        pyjson::from_str(&text.replace("\"band\": null", "\"band\": [20.0, 20000]")).unwrap();
    c.check(
        "json: a pair and an integer read into floats",
        band.band == Some((20.0, 20000.0)),
        &band.band,
    );
}

#[test]
fn nesting_up_to_the_limit() {
    let mut c = checks();
    let nested = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    let deepest = pyjson::loads(&nested(MAX_DEPTH));
    let too_deep = pyjson::loads(&nested(MAX_DEPTH + 1));
    let written = deepest
        .as_ref()
        .map(|v| pyjson::dumps(v, &Style::COMPACT) == nested(MAX_DEPTH));
    c.check(
        "json: nesting up to the limit is read and written back; deeper is refused as a damaged file, without \
         running out of stack",
        written == Ok(true) && too_deep.is_err() && pyjson::loads(&nested(1_000_000)).is_err(),
        &(deepest.is_ok(), too_deep.is_ok()),
    );
}

#[test]
fn odd_numbers_and_escapes() {
    let mut c = checks();
    let big = "123456789012345678901234567890";
    let v = pyjson::loads(&format!(
        "[{big}, -9223372036854775808, 9223372036854775808]"
    ))
    .unwrap();
    c.check(
        "json: integers past i64 are kept as their digits and written back unchanged",
        pyjson::dumps(&v, &Style::COMPACT)
            == format!("[{big}, -9223372036854775808, 9223372036854775808]")
            && v.as_list().is_some_and(|l| l[1] == Value::Int(i64::MIN)),
        &v,
    );
    let lone = pyjson::loads("\"a\\ud83db\"");
    c.check(
        "json: a lone surrogate in a \\u escape reads as U+FFFD (Rust text can't hold one)",
        lone == Ok(Value::from("a\u{FFFD}b")),
        &lone,
    );
    let from_serde: Value =
        serde_json::from_str::<serde_json::Value>(r#"{"b": [1, 2.5, "é", null], "a": true}"#)
            .unwrap()
            .into();
    c.check(
        "json: a value from serde_json keeps its keys' order",
        pyjson::dumps(
            &from_serde,
            &Style {
                ensure_ascii: false,
                ..Style::COMPACT
            },
        ) == r#"{"b": [1, 2.5, "é", null], "a": true}"#,
        &from_serde,
    );
}
