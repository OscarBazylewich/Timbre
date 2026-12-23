//! The rules of the settings boxes (app\ui\forms.py and eq_settings.py), Rust's so that each rule has one copy (the
//! main session's decision J5): the page keeps only how a box is typed in (keys, the wheel, never writing over what
//! you type) and calls these.
//!
//! A box shows and edits one setting (a dotted path: "best_fit.filter_counts", "scoring.band_hz.1"). Its kinds: a
//! number, a list of whole numbers ("4-10" or "4, 6, 8"), a list of numbers. A value is checked as it's typed against
//! the limits (Make an EQ's settings' and the other boxes': the filter editor, Listen's tone, the tracer) and a
//! from/to pair (a "from" below its "to"): a wrong one turns the box red with the reason, and isn't used (`typed`).
//! Leaving a box with a value past a limit moves it to the limit and says so: "Adjusted to X (allowed: …)" (`left`).
//! ↑ ↓ and the wheel step a number box, within its limits and its pair (`step`). The words around the boxes too: the
//! line under the Target row ("Adjusted: …"), a fixed-band app's note, the Settings row's fit range.
//!
//! Where Python stopped with an error, these answer as a box should (each case is in the fixtures' checks): "inf" in
//! a number box and "nan" or "inf" in a list of whole numbers raised OverflowError or ValueError inside the box's
//! handler (nothing was marked): here "Enter a number" and "Enter integers, …". "nan" in a list of numbers was taken
//! as a value (and the defaults came back at the next save): here "Enter numbers, …".

use base::pyjson::Value;
use base::words;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::py::{self, Num, fmt_g};
use crate::settings::{Limit, Pair};

/// What a list of whole numbers that can't be read says.
pub const INTEGERS_WORDS: &str = "Enter integers, e.g. 4-10 or 4, 6, 8";
/// What a list of numbers that can't be read says.
pub const NUMBERS_WORDS: &str = "Enter numbers, e.g. 4, 6, 8";
/// What a number box that can't be read says.
pub const NUMBER_WORDS: &str = "Enter a number";

/// The kinds of a settings box that is typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum BoxKind {
    Num,
    /// Whole numbers: "4-10" or "4, 6, 8".
    IntList,
    /// Numbers: "4, 6, 8".
    NumList,
}

/// The step of ↑ ↓ and of the wheel in each number box of Make an EQ's Settings (no − and +). Frequencies: 10 Hz near
/// the bass end, 500 Hz near the treble end; gains whole dB; Q 0.1.
pub const KEY_STEPS: &[(&str, Num)] = &[
    ("scoring.band_hz.0", Num::Int(10)),
    ("scoring.band_hz.1", Num::Int(500)),
    ("scoring.ear_db", Num::Float(0.05)),
    ("best_fit.bands.q", Num::Float(0.1)),
    ("best_fit.bands.gain_min", Num::Int(1)),
    ("best_fit.bands.gain_max", Num::Int(1)),
    ("best_fit.freq_range.0", Num::Int(10)),
    ("best_fit.freq_range.1", Num::Int(500)),
    ("best_fit.gain_min", Num::Int(1)),
    ("best_fit.q_min", Num::Float(0.1)),
    ("performance.cores", Num::Int(1)),
];

/// The steps of Adjust the target's Value boxes (their two small arrows, ↑ ↓ and the wheel): tilt 0.1 dB/oct, the
/// gains 0.5 dB.
pub const ADJUST_STEPS: &[(&str, Num)] = &[
    ("target_adjust.tilt", Num::Float(0.1)),
    ("target_adjust.bass_gain", Num::Float(0.5)),
    ("target_adjust.halftilt_gain", Num::Float(0.5)),
    ("target_adjust.ear_gain", Num::Float(0.5)),
    ("target_adjust.treble_gain", Num::Float(0.5)),
    ("target_adjust.air_gain", Num::Float(0.5)),
];

/// Listen's tone boxes: From at most To.
pub const TONE_PAIRS: &[Pair] = &[Pair { lo: "tone.from", hi: "tone.to", strict: false }];

// ---------------------------------------------------------------- values as text, and back

/// A number as a box shows it: 0.5, 16000, 0.00005 (never 5e-05). The filter editor shows its numbers the same way.
pub fn number_text(v: &Value) -> String {
    match v {
        Value::Float(x) => {
            let g = fmt_g(*x);
            if g.contains('e') { format!("{x:.10}").trim_end_matches('0').trim_end_matches('.').to_owned() } else { g }
        }
        other => py::str_of(other),
    }
}

/// A list as its box shows it: "4-10" for three or more whole numbers in a row, else "4, 6, 8"; "" for no list.
pub fn fmt_list(v: &Value) -> String {
    let Value::List(items) = v else {
        return String::new();
    };
    if items.is_empty() {
        return String::new();
    }
    let ints: Option<Vec<i128>> = items
        .iter()
        .map(|x| match x {
            Value::Int(i) => Some(i128::from(*i)),
            Value::BigInt(t) => t.parse().ok(),
            _ => None,
        })
        .collect();
    if let Some(ints) = ints
        && ints.len() > 2
        && ints.windows(2).all(|w| w[1] == w[0] + 1)
    {
        return format!("{}-{}", py::str_of(&items[0]), py::str_of(&items[items.len() - 1]));
    }
    items.iter().map(number_text).collect::<Vec<_>>().join(", ")
}

/// A whole number's text (a sign, then digits of any script), as Python's int() reads it; None past i128.
fn int_of(text: &str) -> Option<i128> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut n: i128 = 0;
    for c in digits.chars() {
        n = n.checked_mul(10)?.checked_add(i128::from(words::digit_value(c)?))?;
    }
    Some(if negative { -n } else { n })
}

fn int_value(i: i128) -> Value {
    i64::try_from(i).map_or_else(|_| Value::BigInt(i.to_string()), Value::Int)
}

/// "4-10" as its two ends, when the whole part is one ("-3--1" too).
fn range_of(part: &str) -> Option<(&str, &str)> {
    let digits_from = |s: &str, from: usize| -> usize {
        s[from..].char_indices().find(|&(_, c)| !words::is_digit(c)).map_or(s.len(), |(i, _)| from + i)
    };
    let start = usize::from(part.starts_with('-'));
    let end = digits_from(part, start);
    if end == start || !part[end..].starts_with('-') {
        return None;
    }
    let second = end + 1;
    let digits = second + usize::from(part[second..].starts_with('-'));
    let last = digits_from(part, digits);
    (last > digits && last == part.len()).then(|| (&part[..end], &part[second..]))
}

/// A list's text read as its box reads it ("4-10" and "4, 6, 8", parts apart by commas, semicolons or spaces):
/// sorted, each value once; `integers`: whole numbers only, a range at most 61 values ("1-61"). None when it isn't
/// such a list.
pub fn parse_list(text: &str, integers: bool) -> Option<Vec<Value>> {
    let mut out = Vec::new();
    for part in text.split(|c: char| c == ',' || c == ';' || words::is_space(c)).filter(|p| !p.is_empty()) {
        if integers && let Some((a, b)) = range_of(part) {
            let (a, b) = (int_of(a)?, int_of(b)?);
            if b < a || b - a > 60 {
                return None;
            }
            out.extend((a..=b).map(int_value));
            continue;
        }
        let v = py::float_of(part)?;
        if integers {
            // (Python raised on "nan" and "inf" here)
            if !v.is_finite() || v.fract() != 0.0 {
                return None;
            }
            out.push(py::int_value(v));
        } else {
            out.push(Value::Float(v));
        }
    }
    (!out.is_empty()).then(|| py::sorted_set(out))
}

/// A box's text read as its kind (forms.Field.read): its value, or the words of why it isn't one.
pub fn read_box(kind: BoxKind, text: &str) -> Result<Value, String> {
    let t = words::strip(text);
    match kind {
        BoxKind::IntList => parse_list(t, true).map(Value::List).ok_or_else(|| INTEGERS_WORDS.to_owned()),
        BoxKind::NumList => match parse_list(t, false) {
            Some(values) if !values.iter().any(|v| matches!(v, Value::Float(x) if x.is_nan())) => {
                Ok(Value::List(values))
            }
            _ => Err(NUMBERS_WORDS.to_owned()),
        },
        BoxKind::Num => match py::float_of(&t.replace(',', ".")) {
            Some(x) if x.is_finite() => Ok(py::whole(Value::Float(x))),
            _ => Err(NUMBER_WORDS.to_owned()),
        },
    }
}

/// What a box shows for a value: a list as `fmt_list`, a number as `number_text`, nothing for none.
pub fn shown(kind: BoxKind, v: &Value) -> String {
    match (kind, v) {
        (BoxKind::IntList | BoxKind::NumList, v) => fmt_list(v),
        (BoxKind::Num, Value::Null) => String::new(),
        (BoxKind::Num, v) => number_text(v),
    }
}

/// A drop-down's words for one of its values (eq_settings._opts): 0.707, 1, 48000.
pub fn choice_label(v: &Value) -> String {
    match v {
        Value::Float(x) => fmt_g(*x),
        other => py::str_of(other),
    }
}

// ---------------------------------------------------------------- limits

/// The limits the boxes check (forms.Limits): every number box's limit and the from/to pairs of these boxes.
#[derive(Clone, Copy, Debug)]
pub struct Limits<'a> {
    pub table: &'a [(&'static str, Limit)],
    pub pairs: &'a [Pair],
}

/// What is wrong with a value: past a limit or not whole ("range"), or past its pair's other value ("pair").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ProblemKind {
    Range,
    Pair,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Problem {
    pub kind: ProblemKind,
    pub words: String,
}

impl Problem {
    fn range(words: String) -> Problem {
        Problem { kind: ProblemKind::Range, words }
    }
}

/// A list's values with any lists in it opened ([[1, 2], [3]] is 1, 2, 3).
fn flattened(items: &[Value]) -> Vec<Value> {
    if matches!(items.first(), Some(Value::List(_))) {
        items
            .iter()
            .flat_map(|x| match x {
                Value::List(inner) => inner.clone(),
                other => vec![other.clone()],
            })
            .collect()
    } else {
        items.to_vec()
    }
}

/// The smallest of a list's values, or the value; None for no value or an empty list.
fn lowest(v: Option<&Value>) -> Option<Value> {
    match v? {
        Value::List(items) => py::min_of(&flattened(items)),
        other => Some(other.clone()),
    }
}

fn highest(v: &Value) -> Option<Value> {
    match v {
        Value::List(items) => py::max_of(&flattened(items)),
        other => Some(other.clone()),
    }
}

impl Limits<'_> {
    pub fn of(&self, key: &str) -> Option<&Limit> {
        self.table.iter().find(|(k, _)| *k == key).map(|(_, l)| l)
    }

    /// A setting's limits in words: "20 to 20000 Hz", "each value 1 to 32"; "" for a box with none.
    pub fn text(&self, key: &str) -> String {
        let Some(lim) = self.of(key) else {
            return String::new();
        };
        let unit = lim.unit.map(|u| format!(" {u}")).unwrap_or_default();
        let s = format!("{} to {}{unit}", number_text(&lim.min.value()), number_text(&lim.max.value()));
        if lim.list { format!("each value {s}") } else { s }
    }

    /// A box's tooltip line of its limits: "Allowed: 20 to 20000 Hz" (none for a box without limits).
    pub fn allowed(&self, key: &str) -> Option<String> {
        let t = self.text(key);
        (!t.is_empty()).then(|| format!("Allowed: {t}"))
    }

    /// What is wrong with a value of this box, given the other values (`values`: the settings the page holds, by
    /// path), or None.
    pub fn check(&self, key: &str, v: &Value, values: &Value) -> Option<Problem> {
        let lim = self.of(key)?;
        let flat: Vec<Value> = match v {
            Value::List(items) => flattened(items).into_iter().filter(|x| !x.is_null()).collect(),
            Value::Null => Vec::new(),
            other => vec![other.clone()],
        };
        let (min, max) = (lim.min.value(), lim.max.value());
        // (a value Python can't compare with a number raised there: here it is past the limits)
        if flat.iter().any(|x| py::lt(x, &min) != Some(false) || py::lt(&max, x) != Some(false)) {
            return Some(Problem::range(format!("Allowed: {}", self.text(key))));
        }
        let whole = |x: &Value| match x {
            Value::Float(f) => f.fract() == 0.0,
            _ => true,
        };
        if lim.int && !flat.iter().all(whole) {
            return Some(Problem::range(format!("Integers only: {}", self.text(key))));
        }
        for pair in self.pairs.iter().filter(|p| p.lo == key || p.hi == key) {
            let (a, b) = if key == pair.lo {
                (highest(v), lowest(py::get_path(values, pair.hi)))
            } else {
                (py::get_path(values, pair.lo).cloned(), lowest(Some(v)))
            };
            let (Some(a), Some(b)) = (a, b) else { continue };
            if a.is_null() || b.is_null() || !(py::lt(&b, &a) == Some(true) || (pair.strict && py::eq(&a, &b))) {
                continue;
            }
            let unit = lim.unit.map(|u| format!(" {u}")).unwrap_or_default();
            let words = if key == pair.lo {
                format!("Must be {} {}{unit}", if pair.strict { "less than" } else { "at most" }, number_text(&b))
            } else {
                format!("Must be {} {}{unit}", if pair.strict { "more than" } else { "at least" }, number_text(&a))
            };
            return Some(Problem { kind: ProblemKind::Pair, words });
        }
        None
    }

    /// A value within the box's limits: each of a list's values, the list sorted and each value once; a whole number
    /// rounded (an exact half to the even one, as Python's round).
    pub fn clamp(&self, key: &str, v: &Value) -> Value {
        let Some(lim) = self.of(key) else {
            return v.clone();
        };
        let one = |x: &Value| {
            let y = py::min2(&py::max2(x, &lim.min.value()), &lim.max.value());
            if !lim.int {
                return y;
            }
            match y {
                Value::Float(f) if f.is_finite() => py::int_value(f.round_ties_even()),
                Value::Bool(b) => Value::Int(i64::from(b)),
                other => other,
            }
        };
        match v {
            Value::Null => Value::Null,
            Value::List(items) if matches!(items.first(), Some(Value::List(_))) => Value::List(
                items
                    .iter()
                    .map(|row| match row {
                        Value::List(r) => Value::List(py::sorted(r.iter().map(one).collect())),
                        other => other.clone(),
                    })
                    .collect(),
            ),
            Value::List(items) => Value::List(py::sorted_set(items.iter().map(one).collect())),
            other => one(other),
        }
    }
}

// ---------------------------------------------------------------- what a box does

/// What a box does as you type in it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Typed {
    /// The box goes red with these words (its tooltip; said at Enter and as you leave it); nothing is used.
    Bad { words: String },
    /// The value is used, the box's red mark gone.
    Use {
        #[ts(type = "unknown")]
        value: Value,
    },
}

/// A box's text checked as you type (forms.Field._typed).
pub fn typed(limits: &Limits, path: &str, kind: BoxKind, text: &str, values: &Value) -> Typed {
    match read_box(kind, text) {
        Err(words) => Typed::Bad { words },
        Ok(v) => match limits.check(path, &v, values) {
            Some(problem) => Typed::Bad { words: problem.words },
            None => Typed::Use { value: v },
        },
    }
}

/// What a box does as you leave it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
pub struct Left {
    /// A value to use: one past a limit, moved to the limit.
    #[ts(type = "unknown")]
    pub value: Option<Value>,
    /// What the box shows now (shown as `shown` writes it; unless you still type in it, the page's rule): the value
    /// used, or the one in use when you emptied the box.
    #[ts(type = "unknown")]
    pub show: Option<Value>,
    /// Words for the message line: "Adjusted to X (allowed: …)".
    pub say: Option<String>,
}

/// Leaving a box (forms.Field._edit_finished): a value past a limit moves to the limit (said); an emptied box shows
/// the value in use; anything else stays as it is.
pub fn left(limits: &Limits, path: &str, kind: BoxKind, text: &str, values: &Value) -> Left {
    let read = read_box(kind, text);
    if let Ok(v) = &read
        && limits.check(path, v, values).is_some_and(|p| p.kind == ProblemKind::Range)
    {
        let c = limits.clamp(path, v);
        if limits.check(path, &c, values).is_none() {
            let words = if matches!(c, Value::List(_)) { fmt_list(&c) } else { number_text(&c) };
            return Left {
                value: Some(c.clone()),
                show: Some(c),
                say: Some(format!("Adjusted to {words} (allowed: {})", limits.text(path))),
            };
        }
    }
    if read.is_err() && words::strip(text).is_empty() {
        return Left { show: Some(py::get_path(values, path).cloned().unwrap_or_default()), ..Left::default() };
    }
    Left::default()
}

/// What a number box does at ↑ ↓ or the wheel.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Stepped {
    /// Nothing changes: the step would pass a limit or the value's pair.
    Nothing,
    /// The box held a text that isn't a number: it shows the value in use again, its red mark gone.
    ShowInUse {
        #[ts(type = "unknown")]
        value: Value,
    },
    /// The box shows this text, and the value is used.
    Use {
        text: String,
        #[ts(type = "unknown")]
        value: Value,
    },
}

/// A number box's value `n` steps up (or down), kept within its limits and its pair; a text that isn't a number
/// steps from the value in use (forms.Field.step_by).
pub fn step(limits: &Limits, path: &str, text: &str, n: i64, step: Num, values: &Value) -> Stepped {
    let in_use = py::get_path(values, path).cloned();
    let (v, bad) = match read_box(BoxKind::Num, text) {
        Ok(v) => (v, false),
        Err(_) => (in_use.clone().filter(py::truthy).unwrap_or(Value::Int(0)), true),
    };
    let moved = py::add_steps(&v, n, step).map(|m| match m {
        Value::Float(x) => py::whole(Value::Float(py::round_places(x, 6))),
        other => other,
    });
    match moved.map(|m| limits.clamp(path, &m)) {
        Some(c) if !py::eq(&c, &v) && limits.check(path, &c, values).is_none() => {
            Stepped::Use { text: number_text(&c), value: c }
        }
        _ if bad => Stepped::ShowInUse { value: in_use.unwrap_or_default() },
        _ => Stepped::Nothing,
    }
}

// ---------------------------------------------------------------- the words around the boxes

/// The gray line under the Target row: "Adjusted: tilt −1 dB/oct, bass +4 dB" (the adjustments that aren't 0, each
/// with its sign, − and +); "" when nothing is adjusted (eq_settings' refresh).
pub fn adjusted_line(cfg: &Value) -> String {
    let adjust = py::get_path(cfg, "target_adjust");
    let given = |key: &str| adjust.and_then(|a| a.get(key)).filter(|v| py::truthy(v));
    let signed = |v: &Value| py::fmt_g_signed(py::as_f64(v).unwrap_or(0.0)).replace('-', "\u{2212}");
    let mut parts: Vec<String> = given("tilt").map(|t| format!("tilt {} dB/oct", signed(t))).into_iter().collect();
    for (key, name) in
        [("bass", "bass"), ("halftilt", "half-tilt"), ("ear", "ear gain"), ("treble", "treble"), ("air", "air")]
    {
        if let Some(gain) = given(&format!("{key}_gain")) {
            parts.push(format!("{name} {} dB", signed(gain)));
        }
    }
    if parts.is_empty() { String::new() } else { format!("Adjusted: {}", parts.join(", ")) }
}

/// Settings' note for a layout with fixed bands: "<layout>: Best fit adjusts band gains only. Edit range and step
/// under Limits." (your own bands: "Edit bands, range and step"); "" for any other layout.
pub fn fixed_note(cfg: &Value) -> String {
    let key = py::get_path(cfg, "best_fit.layout").and_then(Value::as_str).unwrap_or_default();
    if !crate::layouts::keys().iter().any(|k| k == key) || !crate::layouts::is_fixed(key) {
        return String::new();
    }
    let what = if key == crate::layouts::OWN_BANDS { "bands, range and step" } else { "range and step" };
    format!("{}: Best fit adjusts band gains only. Edit {what} under Limits.", crate::layouts::name(key))
}

/// The Settings row's summary while it is closed: "Fit range 20 Hz–10 kHz".
pub fn fit_range_line(cfg: &Value) -> String {
    let hz = |v: f64| if v >= 1000.0 { format!("{} kHz", fmt_g(v / 1000.0)) } else { format!("{} Hz", fmt_g(v)) };
    let end = |i: usize| py::get_path(cfg, &format!("scoring.band_hz.{i}")).and_then(py::as_f64).unwrap_or(0.0);
    format!("Fit range {}\u{2013}{}", hz(end(0)), hz(end(1)))
}
