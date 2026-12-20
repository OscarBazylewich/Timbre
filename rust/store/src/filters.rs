//! A filter as the page sends it or a file keeps it, checked (exports.clean_filters and _clean_filter): its type
//! (PK, LSQ or HSQ; none given is PK), on or off (only `false` turns it off), and its frequency, gain and Q as numbers
//! within the filter editor's limits (eqset's UI_LIMITS "edit.freq", "edit.gain", "edit.q": a Q of 0 or 0 Hz would
//! break an EQ app). A number stays as it came (105 is kept as 105, 105.0 as 105.0); a text or true / false becomes a
//! float, as Python's float() reads it. A refusal names the filter: "Filter 2: Q (0) must be between 0.03 and 27".

use base::pyjson::{Dict, Value};
use eqset::py;
use eqset::settings::{Limit, UI_LIMITS};

use crate::StoreError;

/// The filter types of the app's EQs.
pub const TYPES: [&str; 3] = ["PK", "LSQ", "HSQ"];

fn limit(path: &str) -> &'static Limit {
    UI_LIMITS.iter().find(|(p, _)| *p == path).map(|(_, l)| l).expect("the filter editor's limits")
}

/// One filter checked (_clean_filter): {type, enabled, freq, gain, q}, or the words of what is wrong (without the
/// filter's number: clean_filters puts it before).
pub fn clean_filter(f: &Dict) -> Result<Dict, StoreError> {
    let kind = f.get("type").filter(|t| py::truthy(t)).cloned().unwrap_or_else(|| Value::from("PK"));
    if !matches!(&kind, Value::Str(s) if TYPES.contains(&s.as_str())) {
        return Err(StoreError::words(format!(
            "unknown type \u{201c}{}\u{201d} (use PK, LSQ, or HSQ)",
            py::str_of(&kind)
        )));
    }
    let mut g = Dict::new();
    g.insert("type".to_owned(), kind);
    g.insert("enabled".to_owned(), Value::Bool(f.get("enabled") != Some(&Value::Bool(false))));
    for (key, what) in [("freq", "frequency"), ("gain", "gain"), ("q", "Q")] {
        let v = match f.get(key) {
            Some(v @ (Value::Int(_) | Value::BigInt(_) | Value::Float(_))) => v.clone(),
            Some(Value::Bool(b)) => Value::Float(if *b { 1.0 } else { 0.0 }),
            Some(Value::Str(s)) => Value::Float(py::float_of(s).unwrap_or(f64::NAN)),
            _ => Value::Float(f64::NAN),
        };
        let x = match &v {
            Value::Int(i) => *i as f64,
            // (math.isfinite of an integer no float holds raised OverflowError, past every caller's ValueError)
            Value::BigInt(t) => crate::py::big_float(t)?,
            Value::Float(x) => *x,
            _ => unreachable!("a number"),
        };
        if !x.is_finite() {
            return Err(StoreError::words(format!("{what} must be a number")));
        }
        let lim = limit(&format!("edit.{key}"));
        if !(lim.min.f64() <= x && x <= lim.max.f64()) {
            let unit = lim.unit.map(|u| format!(" {u}")).unwrap_or_default();
            return Err(StoreError::words(format!(
                "{what} ({}) must be between {} and {}{unit}",
                plain_number(&v),
                py::fmt_g(lim.min.f64()),
                py::fmt_g(lim.max.f64())
            )));
        }
        g.insert(key.to_owned(), v);
    }
    Ok(g)
}

/// Filters checked (clean_filters): "Filters are missing" when they aren't a list, "Filter N is invalid" for one that
/// isn't an object, "Filter N: <what>" for a value that can't be used.
pub fn clean_filters(filters: Option<&Value>) -> Result<Vec<Value>, StoreError> {
    let Some(Value::List(list)) = filters else {
        return Err(StoreError::words("Filters are missing"));
    };
    let mut out = Vec::with_capacity(list.len());
    for (i, f) in list.iter().enumerate() {
        let Value::Dict(f) = f else {
            return Err(StoreError::words(format!("Filter {} is invalid", i + 1)));
        };
        match clean_filter(f) {
            Ok(g) => out.push(Value::Dict(g)),
            Err(StoreError::Words(w)) => return Err(StoreError::words(format!("Filter {}: {w}", i + 1))),
            Err(other) => return Err(other),
        }
    }
    Ok(out)
}

/// A number written out for a message (exports._plain), never with an exponent while it fits on a line: a typed
/// number (15 digits or fewer) digit for digit, a longer one (the result of a sum) with 6 as "{:g}" gives them; an
/// integer as it is below 1e21. Outside 1e-9 to 1e21 the exponent form stays (1e-320 written out is 320 zeros).
pub fn plain_number(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::BigInt(t) => {
            // (below 1e21 exactly: 21 digits at most)
            if t.trim_start_matches('-').len() <= 21 {
                t.clone()
            } else {
                py::float_str(t.parse().unwrap_or(f64::INFINITY))
            }
        }
        Value::Float(x) => {
            let x = *x;
            if x != 0.0 && !(1e-9 <= x.abs() && x.abs() < 1e21) {
                return py::float_str(x);
            }
            let repr = py::float_str(x);
            let text = if digit_count(&repr) > 15 { py::fmt_g(x) } else { repr };
            let fixed = written_out(&text);
            if fixed.contains('.') { fixed.trim_end_matches('0').trim_end_matches('.').to_owned() } else { fixed }
        }
        other => py::str_of(other),
    }
}

/// How many digits Python's Decimal keeps of a number's text ("0.0012" has 2, "100.0" has 4, "0.0" has 1).
fn digit_count(text: &str) -> usize {
    let mantissa = text.split(['e', 'E']).next().unwrap_or("");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    digits.trim_start_matches('0').len().max(1)
}

/// format(Decimal(text), "f"): a number's text ("1.5e-07", "1e+16", "123.0") written out with no exponent, its
/// digits as they are (the zeros after the point kept).
fn written_out(text: &str) -> String {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", text),
    };
    let (mantissa, exp) = match rest.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i64>().unwrap_or(0)),
        None => (rest, 0),
    };
    let (whole, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{frac}");
    // (the digits times ten to this power)
    let power = exp - frac.len() as i64;
    let body = if power >= 0 {
        format!("{digits}{}", "0".repeat(power as usize))
    } else {
        let point = digits.len() as i64 + power;
        if point > 0 {
            format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
        } else {
            format!("0.{}{digits}", "0".repeat((-point) as usize))
        }
    };
    // (no zeros before the first digit but one before the point, as Decimal writes "0.5" and "100")
    let (int_part, frac_part) = body.split_once('.').map_or((body.as_str(), None), |(a, b)| (a, Some(b)));
    let int_part = match int_part.trim_start_matches('0') {
        "" => "0",
        t => t,
    };
    match frac_part {
        Some(f) => format!("{sign}{int_part}.{f}"),
        None => format!("{sign}{int_part}"),
    }
}
