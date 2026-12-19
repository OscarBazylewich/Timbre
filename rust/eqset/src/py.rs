//! Python's rules for the values that settings hold (base's pyjson Values), so a setting is kept, compared, sorted
//! and written exactly as 1.7.17 did:
//! - `==` between numbers of any kind (1 == 1.0, True == 1, an int and a float compared exactly), lists and objects;
//! - truth (an empty list or text is false, NaN is true);
//! - order: max and min of two keep the first of equals, so `max(20.0, 20)` is the float 20.0; sorted(set(...));
//! - round() halving to the even number, round(x, 6), int(floor(x + 0.5));
//! - float() of a text (digits of any script, spaces of any kind around it, "1_000", "inf", "nan");
//! - str(), and format(x, "g"), which the app's words use for every number they show.

use std::cmp::Ordering;

use base::pyjson::{self, Value};
use base::words;
use serde::{Serialize, Serializer};

/// A number of the app's own tables (a limit, an EQ app's range), an int or a float as written there: Python keeps
/// 20 and 20.0 apart (one is written "20", the other "20.0").
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Num {
    Int(i64),
    Float(f64),
}

impl Num {
    pub fn f64(self) -> f64 {
        match self {
            Num::Int(i) => i as f64,
            Num::Float(x) => x,
        }
    }

    pub fn value(self) -> Value {
        match self {
            Num::Int(i) => Value::Int(i),
            Num::Float(x) => Value::Float(x),
        }
    }

    /// A number of a Value (an int or a float; not a bool).
    pub fn of(v: &Value) -> Option<Num> {
        match v {
            Value::Int(i) => Some(Num::Int(*i)),
            Value::Float(x) => Some(Num::Float(*x)),
            _ => None,
        }
    }
}

impl Serialize for Num {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Num::Int(i) => s.serialize_i64(*i),
            Num::Float(x) => s.serialize_f64(*x),
        }
    }
}

/// A value's number for Python's arithmetic and order: an int (a bool is 0 or 1) or a float. An integer past i128
/// is taken as its float (only a hand-edited file holds one).
#[derive(Clone, Copy, Debug)]
enum Number {
    Int(i128),
    Float(f64),
}

fn number(v: &Value) -> Option<Number> {
    match v {
        Value::Bool(b) => Some(Number::Int(i128::from(*b))),
        Value::Int(i) => Some(Number::Int(i128::from(*i))),
        Value::BigInt(t) => Some(match t.parse::<i128>() {
            Ok(i) => Number::Int(i),
            Err(_) => Number::Float(t.parse().unwrap_or(f64::NAN)),
        }),
        Value::Float(x) => Some(Number::Float(*x)),
        _ => None,
    }
}

/// An int against a float, exactly (Python never rounds the int to a float to compare them). None: NaN.
fn cmp_int_float(i: i128, f: f64) -> Option<Ordering> {
    if f.is_nan() {
        return None;
    }
    // (i128 holds up to 1.7e38: a float past it is past every i128)
    if f >= 1.7e38 {
        return Some(Ordering::Less);
    }
    if f <= -1.7e38 {
        return Some(Ordering::Greater);
    }
    let whole = f.trunc();
    Some(match i.cmp(&(whole as i128)) {
        Ordering::Equal => (f - whole).partial_cmp(&0.0).map_or(Ordering::Equal, Ordering::reverse),
        other => other,
    })
}

fn cmp_numbers(a: Number, b: Number) -> Option<Ordering> {
    match (a, b) {
        (Number::Int(x), Number::Int(y)) => Some(x.cmp(&y)),
        (Number::Float(x), Number::Float(y)) => x.partial_cmp(&y),
        (Number::Int(i), Number::Float(f)) => cmp_int_float(i, f),
        (Number::Float(f), Number::Int(i)) => cmp_int_float(i, f).map(Ordering::reverse),
    }
}

/// Python's `a == b`.
pub fn eq(a: &Value, b: &Value) -> bool {
    if let (Some(x), Some(y)) = (number(a), number(b)) {
        return cmp_numbers(x, y) == Some(Ordering::Equal);
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::List(x), Value::List(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| eq(p, q)),
        (Value::Dict(x), Value::Dict(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| eq(v, w)))
        }
        _ => false,
    }
}

/// Python's truth of a value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::BigInt(t) => !t.trim_start_matches('-').trim_start_matches('0').is_empty(),
        Value::Float(x) => *x != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::List(l) => !l.is_empty(),
        Value::Dict(d) => !d.is_empty(),
    }
}

/// Python's `a < b` for numbers and texts; None where Python raises TypeError (a text and a number, None, lists).
pub fn lt(a: &Value, b: &Value) -> Option<bool> {
    if let (Some(x), Some(y)) = (number(a), number(b)) {
        return Some(cmp_numbers(x, y) == Some(Ordering::Less));
    }
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => Some(x < y),
        _ => None,
    }
}

/// Python's `a >= b` for numbers and texts; None where Python raises TypeError.
pub fn ge(a: &Value, b: &Value) -> Option<bool> {
    if let (Some(x), Some(y)) = (number(a), number(b)) {
        return Some(matches!(cmp_numbers(x, y), Some(Ordering::Greater | Ordering::Equal)));
    }
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => Some(x >= y),
        _ => None,
    }
}

/// Python's `max(a, b)`: b only when it is greater, so of equals the first stays (`max(20.0, 20)` is 20.0).
pub fn max2(a: &Value, b: &Value) -> Value {
    if lt(a, b) == Some(true) { b.clone() } else { a.clone() }
}

/// Python's `min(a, b)`: b only when it is smaller.
pub fn min2(a: &Value, b: &Value) -> Value {
    if lt(b, a) == Some(true) { b.clone() } else { a.clone() }
}

/// Python's `min(xs)` (None for an empty list or values it can't order).
pub fn min_of(xs: &[Value]) -> Option<Value> {
    let mut best = xs.first()?;
    for x in &xs[1..] {
        match lt(x, best) {
            Some(true) => best = x,
            Some(false) => {}
            None => return None,
        }
    }
    Some(best.clone())
}

/// Python's `max(xs)`.
pub fn max_of(xs: &[Value]) -> Option<Value> {
    let mut best = xs.first()?;
    for x in &xs[1..] {
        match lt(best, x) {
            Some(true) => best = x,
            Some(false) => {}
            None => return None,
        }
    }
    Some(best.clone())
}

/// The order `sorted` puts values in: numbers by value, then NaN, then texts, then anything else. Where Python
/// can order the values (numbers without NaN, or texts) it is Python's; it is a whole order for any values, as Rust's
/// sort needs one (an order that isn't whole, NaN's, may make it panic).
fn order(a: &Value, b: &Value) -> Ordering {
    let class = |v: &Value| match number(v) {
        Some(Number::Float(x)) if x.is_nan() => 1,
        Some(_) => 0,
        None if matches!(v, Value::Str(_)) => 2,
        None => 3,
    };
    match (class(a), class(b)) {
        (0, 0) => number(a).zip(number(b)).and_then(|(x, y)| cmp_numbers(x, y)).unwrap_or(Ordering::Equal),
        (2, 2) => a.as_str().cmp(&b.as_str()),
        (x, y) => x.cmp(&y),
    }
}

/// Python's `sorted(xs)`, stable: equal values (1 and 1.0) keep their order.
pub fn sorted(mut xs: Vec<Value>) -> Vec<Value> {
    xs.sort_by(order);
    xs
}

/// Python's `sorted(set(xs))`: of equal values (1 and 1.0) the first one stays, then in order. NaN is never equal,
/// not even to itself, so each stays.
pub fn sorted_set(xs: Vec<Value>) -> Vec<Value> {
    let mut out = sorted(xs);
    // (the stable sort put equal values together, the first of them first)
    out.dedup_by(|later, kept| eq(later, kept));
    out
}

/// A float's value as a Python int (int(x) of a whole, finite x): an int, or its digits past i64.
pub fn int_value(x: f64) -> Value {
    if x.abs() < 9.2e18 { Value::Int(x as i64) } else { Value::BigInt(format!("{x:.0}")) }
}

/// int(math.floor(v + 0.5)): whole numbers that round halves up (settings' own rounding, unlike round()). None for a
/// value that isn't a finite number.
pub fn floor_half_up(v: &Value) -> Option<Value> {
    let x = as_f64(v)?;
    let y = (x + 0.5).floor();
    y.is_finite().then(|| int_value(y))
}

/// A number's value as a float (Python's float(v) of an int, a bool or a float).
pub fn as_f64(v: &Value) -> Option<f64> {
    match number(v)? {
        Number::Int(i) => Some(i as f64),
        Number::Float(x) => Some(x),
    }
}

/// Whether Python's settings take it as a number (settings._is_number: an int or a float, not a bool, finite). An
/// integer past a float's range is not one here; Python raises OverflowError on it (math.isfinite), which stopped
/// the load of such a settings file.
pub fn is_number(v: &Value) -> bool {
    match v {
        Value::Int(_) => true,
        Value::BigInt(t) => t.parse::<f64>().is_ok_and(f64::is_finite),
        Value::Float(x) => x.is_finite(),
        _ => false,
    }
}

/// Python's round(x, places) of a float: the nearest number with that many decimals, an exact half to the even one.
pub fn round_places(x: f64, places: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    format!("{x:.places$}").parse().unwrap_or(x)
}

/// v + n × step as Python adds them: an int stays an int when the step is one; else a float.
pub fn add_steps(v: &Value, n: i64, step: Num) -> Option<Value> {
    match (v, step) {
        (Value::Int(i), Num::Int(s)) => n.checked_mul(s).and_then(|d| i.checked_add(d)).map(Value::Int),
        _ => Some(Value::Float(as_f64(v)? + n as f64 * step.f64())),
    }
}

/// A number as a float when it has a fraction, else as an int (forms._whole: a box's 5.0 is 5).
pub fn whole(v: Value) -> Value {
    match v {
        Value::Float(x) if x.is_finite() && x.fract() == 0.0 => int_value(x),
        other => other,
    }
}

// ---------------------------------------------------------------- float() of a text

/// Python's float() of a text: white space of any kind around it, digits of any script, "_" between digits,
/// "inf", "infinity" and "nan" in any case; a number too large is infinite. None where Python raises ValueError.
pub fn float_of(text: &str) -> Option<f64> {
    // (float() first makes every digit and space ASCII; any other character past ASCII stops it)
    let mut ascii = String::with_capacity(text.len());
    for c in text.chars() {
        if (c as u32) < 127 {
            ascii.push(c);
        } else if words::is_space(c) {
            ascii.push(' ');
        } else {
            ascii.push(char::from_digit(words::digit_value(c)?, 10)?);
        }
    }
    let s = ascii.trim_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let plain: String = if s.contains('_') {
        let b = s.as_bytes();
        for (i, &c) in b.iter().enumerate() {
            let digit = |j: usize| b.get(j).is_some_and(u8::is_ascii_digit);
            if c == b'_' && !(i > 0 && digit(i - 1) && digit(i + 1)) {
                return None;
            }
        }
        s.chars().filter(|&c| c != '_').collect()
    } else {
        s.to_owned()
    };
    plain.parse::<f64>().ok()
}

// ---------------------------------------------------------------- words

/// Python's format(x, "g"): 6 significant digits, no zeros after the last digit, an exponent when the point is far
/// ("5e-05", "1.23457e+08"), "nan" and "inf" (a NaN's sign is never written).
pub fn fmt_g(x: f64) -> String {
    format_g(x, false)
}

/// Python's format(x, "+g"): as fmt_g, with "+" before a number that isn't negative.
pub fn fmt_g_signed(x: f64) -> String {
    format_g(x, true)
}

fn format_g(x: f64, plus: bool) -> String {
    let sign = if x.is_sign_negative() && !x.is_nan() {
        "-"
    } else if plus {
        "+"
    } else {
        ""
    };
    let a = x.abs();
    if a.is_nan() {
        return format!("{sign}nan");
    }
    if a.is_infinite() {
        return format!("{sign}inf");
    }
    if a == 0.0 {
        return format!("{sign}0");
    }
    // (one rounding to 6 significant digits, halves to even as Python's; the point then placed)
    let e = format!("{a:.5e}");
    let (mantissa, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    if (-4..6).contains(&exp) {
        let point = exp + 1;
        let fixed = if point <= 0 {
            format!("0.{}{digits}", "0".repeat((-point) as usize))
        } else {
            format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
        };
        format!("{sign}{}", fixed.trim_end_matches('0').trim_end_matches('.'))
    } else {
        let rest = digits[1..].trim_end_matches('0');
        let dot = if rest.is_empty() { String::new() } else { format!(".{rest}") };
        format!("{sign}{}{dot}e{}{:02}", &digits[..1], if exp < 0 { '-' } else { '+' }, exp.abs())
    }
}

/// Python's repr of a float: "nan", "inf", "-inf", else the shortest text that reads back as it (pyjson's).
pub fn float_str(x: f64) -> String {
    if x.is_nan() {
        "nan".to_owned()
    } else if x.is_infinite() {
        if x > 0.0 { "inf".to_owned() } else { "-inf".to_owned() }
    } else {
        pyjson::float_repr(x)
    }
}

/// Python's repr of a text, with its quotes (control characters escaped; other characters as they are).
fn repr_str(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::from(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7F => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python's repr of a value.
pub fn repr(v: &Value) -> String {
    match v {
        Value::Str(s) => repr_str(s),
        other => str_of(other),
    }
}

/// Python's str() of a value.
pub fn str_of(v: &Value) -> String {
    match v {
        Value::Null => "None".to_owned(),
        Value::Bool(b) => if *b { "True" } else { "False" }.to_owned(),
        Value::Int(i) => i.to_string(),
        Value::BigInt(t) => t.clone(),
        Value::Float(x) => float_str(*x),
        Value::Str(s) => s.clone(),
        Value::List(items) => format!("[{}]", items.iter().map(repr).collect::<Vec<_>>().join(", ")),
        Value::Dict(d) => {
            let items: Vec<String> = d.iter().map(|(k, x)| format!("{}: {}", repr_str(k), repr(x))).collect();
            format!("{{{}}}", items.join(", "))
        }
    }
}

// ---------------------------------------------------------------- dotted paths

/// The value at a dotted path ("scoring.band_hz.1": the second item of a list), or None when it isn't there or is
/// null (settings.get_path).
pub fn get_path<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    let mut at = v;
    for key in path.split('.') {
        at = match at {
            Value::List(items) => items.get(index(key, items.len())?)?,
            Value::Dict(d) => d.get(key)?,
            _ => return None,
        };
        if at.is_null() {
            return None;
        }
    }
    Some(at)
}

/// A list's place from a path's key: Python's int(key), a negative one counted from the end.
fn index(key: &str, len: usize) -> Option<usize> {
    let i: i64 = key.parse().ok()?;
    let at = if i < 0 { len as i64 + i } else { i };
    usize::try_from(at).ok().filter(|&a| a < len)
}

/// The value put at a dotted path (settings.set_path): the last key is set or added; a missing part on the way
/// changes nothing (Python raised there, and every caller lets that go). Whether it was put.
pub fn set_path(v: &mut Value, path: &str, value: Value) -> bool {
    let keys: Vec<&str> = path.split('.').collect();
    let (last, way) = keys.split_last().expect("a path has a key");
    let mut at = v;
    for key in way {
        at = match at {
            Value::List(items) => {
                let len = items.len();
                match index(key, len) {
                    Some(i) => &mut items[i],
                    None => return false,
                }
            }
            Value::Dict(d) => match d.get_mut(*key) {
                Some(next) => next,
                None => return false,
            },
            _ => return false,
        };
    }
    match at {
        Value::List(items) => match index(last, items.len()) {
            Some(i) => {
                items[i] = value;
                true
            }
            None => false,
        },
        Value::Dict(d) => {
            d.insert((*last).to_owned(), value);
            true
        }
        _ => false,
    }
}

/// A key taken out of an object, the others keeping their order (Python's dict.pop).
pub fn pop(v: &mut Value, key: &str) {
    if let Value::Dict(d) = v {
        d.shift_remove(key);
    }
}
