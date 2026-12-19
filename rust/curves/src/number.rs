//! Numbers the way the app has always treated them: read like a browser's parseFloat, written like its toFixed,
//! compared like its Math.max (a NaN wins), and averaged leaving out what isn't a number.

/// The smallest step between 1.0 and the next double: the floor of a pressure average.
pub const EPSILON: f64 = f64::EPSILON;

/// The larger of two numbers, NaN when either is NaN (unlike `f64::max`, which drops the NaN).
pub fn max_or_nan(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else if b > a {
        b
    } else if a == 0.0 && (a.is_sign_positive() || b.is_sign_positive()) {
        0.0
    } else {
        a
    }
}

/// The smaller of two numbers, NaN when either is NaN.
pub fn min_or_nan(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else if b < a {
        b
    } else if a == 0.0 && (a.is_sign_negative() || b.is_sign_negative()) {
        -0.0
    } else {
        a
    }
}

/// `x` held between `lo` and `hi` (NaN stays NaN).
pub fn hold(x: f64, lo: f64, hi: f64) -> f64 {
    max_or_nan(lo, min_or_nan(x, hi))
}

/// The mean of the values that are numbers (infinities included), or None when there are none.
pub fn mean_of_numbers(values: impl IntoIterator<Item = f64>) -> Option<f64> {
    let (mut sum, mut count) = (0.0, 0usize);
    for v in values {
        if !v.is_nan() {
            sum += v;
            count += 1;
        }
    }
    (count > 0).then(|| sum / count as f64)
}

/// The longest number at the start of `s`, read like parseFloat: an optional sign, then "Infinity", or digits with
/// an optional point and more digits (or a point and digits), then an optional exponent. NaN when there is none.
/// Leading white space is not skipped here: the row reader has already split it off.
pub fn parse_leading_number(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0;
    let negative = match b.first() {
        Some(b'-') => {
            i = 1;
            true
        }
        Some(b'+') => {
            i = 1;
            false
        }
        _ => false,
    };
    if b[i..].starts_with(b"Infinity") {
        return if negative { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let whole = digits(i);
    let mut end = i + whole;
    let mut fraction = 0;
    if b.get(end) == Some(&b'.') {
        fraction = digits(end + 1);
        if whole > 0 || fraction > 0 {
            end += 1 + fraction;
        }
    }
    if whole == 0 && fraction == 0 {
        return f64::NAN;
    }
    if matches!(b.get(end), Some(b'e') | Some(b'E')) {
        let mut j = end + 1;
        if matches!(b.get(j), Some(b'+') | Some(b'-')) {
            j += 1;
        }
        let exp = digits(j);
        if exp > 0 {
            end = j + exp;
        }
    }
    // (only ASCII digits, signs, a point and an exponent are in s[..end]: Rust reads them correctly rounded)
    s[..end].parse::<f64>().unwrap_or(f64::NAN)
}

/// `x` written with `places` decimals (at most 100) the way a browser's toFixed writes it: the exact binary value
/// rounded to the nearest, a tie away from zero; -0 and small negatives that round to 0 keep a "-" only when the
/// number itself is below zero.
pub fn to_fixed(x: f64, places: usize) -> String {
    let places = places.min(100);
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x.abs() >= 1e21 {
        return big_number(x);
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let a = x.abs();
    // At an exact tie Rust's own rounding makes the last digit even; a browser goes away from zero. A tie's exact
    // value has one decimal more than asked, so it is written with that one and rounded up as text.
    let body = if is_exact_tie(a, places) {
        round_last_five_up(format!("{:.*}", places + 1, a))
    } else {
        format!("{:.*}", places, a)
    };
    format!("{sign}{body}")
}

/// Whether `a` is exactly halfway between two numbers of `places` decimals: a = (2k+1) / (2 x 10^places) as a
/// binary number needs 5^places to divide 2k+1, so a x 2^(places+1) is then an odd whole number (and only then).
fn is_exact_tie(a: f64, places: usize) -> bool {
    let m = a * 2f64.powi(places as i32 + 1);
    m.is_finite() && m.fract() == 0.0 && m % 2.0 == 1.0
}

/// "2.5" to "3", "0.25" to "0.3", "9.95" to "10.0": the last digit (a 5) dropped and the rest rounded up.
fn round_last_five_up(s: String) -> String {
    let mut d = s.into_bytes();
    d.pop();
    if d.last() == Some(&b'.') {
        d.pop();
    }
    let mut i = d.len();
    loop {
        if i == 0 {
            d.insert(0, b'1');
            break;
        }
        i -= 1;
        match d[i] {
            b'.' => continue,
            b'9' => d[i] = b'0',
            c => {
                d[i] = c + 1;
                break;
            }
        }
    }
    String::from_utf8(d).unwrap_or_default()
}

/// A number of 1e21 or more, as a browser writes it ("1e+21", "1.5e+22").
fn big_number(x: f64) -> String {
    let s = format!("{:e}", x);
    match s.split_once('e') {
        Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
        _ => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_like_parse_float() {
        assert_eq!(parse_leading_number("12abc"), 12.0);
        assert_eq!(parse_leading_number("-.5"), -0.5);
        assert_eq!(parse_leading_number("1e3x"), 1000.0);
        assert_eq!(parse_leading_number("1e"), 1.0);
        assert_eq!(parse_leading_number("1.e+"), 1.0);
        assert_eq!(parse_leading_number("0x10"), 0.0);
        assert_eq!(parse_leading_number("-Infinityx"), f64::NEG_INFINITY);
        assert!(parse_leading_number(".").is_nan());
        assert!(parse_leading_number("").is_nan());
        assert!(parse_leading_number("+").is_nan());
        assert!(parse_leading_number("infinity").is_nan());
        assert!(parse_leading_number("-0").is_sign_negative());
        assert_eq!(parse_leading_number("1e400"), f64::INFINITY);
    }

    #[test]
    fn writes_like_to_fixed() {
        assert_eq!(to_fixed(0.25, 1), "0.3");
        assert_eq!(to_fixed(-0.25, 1), "-0.3");
        assert_eq!(to_fixed(0.35, 1), "0.3"); // 0.35 is a little below 0.35 in binary
        assert_eq!(to_fixed(2.5, 0), "3");
        assert_eq!(to_fixed(-0.04, 1), "-0.0");
        assert_eq!(to_fixed(-0.0, 1), "0.0");
        assert_eq!(to_fixed(1234.0, 0), "1234");
        assert_eq!(to_fixed(f64::NAN, 1), "NaN");
        assert_eq!(to_fixed(1e21, 1), "1e+21");
        // (every digit kept: the value is exactly ...0.25, halfway at one decimal, which the shortest form ...0.2,
        // the same number, wouldn't show)
        #[allow(clippy::excessive_precision)]
        let halfway = 950000000000000.25;
        assert_eq!(to_fixed(halfway, 1), "950000000000000.3");
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(99.5, 0), "100");
        assert_eq!(to_fixed(-9.75, 1), "-9.8");
        assert_eq!(to_fixed(1.0, 200).len(), 102);
    }

    #[test]
    fn nan_wins_max_and_min() {
        assert!(max_or_nan(f64::NAN, 1.0).is_nan());
        assert!(min_or_nan(1.0, f64::NAN).is_nan());
        assert_eq!(hold(5.0, 0.0, 1.0), 1.0);
        assert_eq!(mean_of_numbers([1.0, f64::NAN, 3.0]), Some(2.0));
        assert_eq!(mean_of_numbers([f64::NAN]), None);
    }
}
