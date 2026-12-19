//! The rules of Python (3.14, which 1.7.17 ran on) that reading EQ text depends on, so a file reads here exactly as
//! it did there:
//! - float(): Unicode digits and spaces read as ASCII ones, "_" between digits, "inf" and "nan" in any case;
//! - round(x, n) and format(x, "g"): the decimal nearest the number's exact value, a tie to the even digit;
//! - str.splitlines(): the ten line breaks Python knows, "\r\n" as one;
//! - sum() of floats: Neumaier's compensated sum (Python 3.12 and later);
//! - x ** y and math.sinh: the C library's own pow and sinh, and the ArithmeticError Python raised for a division by
//!   zero or a result too large (`Arith`), so each place that caught it still does;
//! - its regular expressions' classes: \s (`S`) and a letter under re.IGNORECASE (`ci`).

use std::fmt;

use base::words;

/// What Python raised as an ArithmeticError: the app's code caught it to say "a number too large or too small", or
/// to leave a filter out of the loudness measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arith {
    /// ZeroDivisionError: a division by zero, or zero to a negative power.
    ZeroDivision,
    /// OverflowError: a result too large for a float.
    Overflow,
}

impl fmt::Display for Arith {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Arith::ZeroDivision => "division by zero",
            Arith::Overflow => "result too large",
        })
    }
}

impl std::error::Error for Arith {}

/// a / b as Python divides floats: an error for a divisor of 0 (or -0), and silently inf or NaN otherwise.
pub fn div(a: f64, b: f64) -> Result<f64, Arith> {
    if b == 0.0 { Err(Arith::ZeroDivision) } else { Ok(a / b) }
}

fn odd_integer(y: f64) -> bool {
    y.abs() % 2.0 == 1.0
}

/// x ** y for floats, as Python works it out (floatobject.c's float_pow): its own answers for 0, 1, NaN and the
/// infinities, then the C library's pow, where a result too large is an error and one too small is 0 or subnormal.
// (never inlined: with y a constant 2 the compiler would make x ** 2 into x * x, which differs from the C library's
// pow in the last bit for some x, so a value read here would differ from 1.7.17's)
#[inline(never)]
pub fn pow(x: f64, y: f64) -> Result<f64, Arith> {
    if y == 0.0 {
        return Ok(1.0);
    }
    if x.is_nan() {
        return Ok(x);
    }
    if y.is_nan() {
        return Ok(if x == 1.0 { 1.0 } else { y });
    }
    if y.is_infinite() {
        let ax = x.abs();
        return Ok(if ax == 1.0 {
            1.0
        } else if (y > 0.0) == (ax > 1.0) {
            f64::INFINITY
        } else {
            0.0
        });
    }
    if x.is_infinite() {
        let odd = odd_integer(y);
        return Ok(if y > 0.0 {
            if odd { x } else { x.abs() }
        } else if odd {
            0.0f64.copysign(x)
        } else {
            0.0
        });
    }
    if x == 0.0 {
        if y < 0.0 {
            return Err(Arith::ZeroDivision);
        }
        return Ok(if odd_integer(y) { x } else { 0.0 });
    }
    let (x, negate) = if x < 0.0 {
        if y != y.floor() {
            // (Python gives a complex number here; no EQ maths raises a negative number to a fraction)
            return Ok(f64::NAN);
        }
        (-x, odd_integer(y))
    } else {
        (x, false)
    };
    if x == 1.0 {
        return Ok(if negate { -1.0 } else { 1.0 });
    }
    let r = x.powf(y);
    if r.is_infinite() {
        return Err(Arith::Overflow);
    }
    Ok(if negate { -r } else { r })
}

/// math.sinh: an error when the result is too large for a float.
pub fn sinh(x: f64) -> Result<f64, Arith> {
    let r = x.sinh();
    if r.is_infinite() && x.is_finite() { Err(Arith::Overflow) } else { Ok(r) }
}

/// float(text): None where Python raises ValueError. Unicode digits read as their ASCII ones and Unicode spaces as
/// spaces (any other character past ASCII stops it); "_" only between two digits; spaces around it, "inf",
/// "infinity" and "nan" in any case with a sign or not.
pub fn float(text: &str) -> Option<f64> {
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
    if ascii.contains('_') {
        let mut kept = String::with_capacity(ascii.len());
        let mut prev = '\0';
        for c in ascii.chars() {
            if c == '_' {
                if !prev.is_ascii_digit() {
                    return None;
                }
            } else {
                if prev == '_' && !c.is_ascii_digit() {
                    return None;
                }
                kept.push(c);
            }
            prev = c;
        }
        if prev == '_' {
            return None;
        }
        ascii = kept;
    }
    // (Python strips only ASCII's six spaces here: the others are spaces already, and \x1c to \x1f stop it)
    let trimmed = ascii.trim_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    trimmed.parse::<f64>().ok()
}

/// apoline.number: float(text) when it is a finite number.
pub fn number(text: &str) -> Option<f64> {
    float(text).filter(|v| v.is_finite())
}

/// round(x, places): the decimal of `places` digits nearest x's exact value (a tie to the even digit), as a float.
pub fn round(x: f64, places: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    format!("{x:.places$}").parse().unwrap_or(x)
}

/// format(x, "g"): 6 significant digits, trailing zeros left out; written with an exponent ("1e+06", "1e-05") when
/// it is below -4 or from 6 on.
pub fn format_g(x: f64) -> String {
    if x.is_nan() {
        return "nan".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    let sci = format!("{x:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let (sign, mantissa) = match mantissa.strip_prefix('-') {
        Some(m) => ("-", m),
        None => ("", mantissa),
    };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    if (-4..6).contains(&exp) {
        let fixed = if exp >= 0 {
            let (whole, fraction) = digits.split_at(exp as usize + 1);
            format!("{whole}.{fraction}")
        } else {
            format!("0.{}{digits}", "0".repeat((-exp - 1) as usize))
        };
        format!("{sign}{}", fixed.trim_end_matches('0').trim_end_matches('.'))
    } else {
        let (first, rest) = digits.split_at(1);
        let rest = rest.trim_end_matches('0');
        let point = if rest.is_empty() { String::new() } else { format!(".{rest}") };
        format!("{sign}{first}{point}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
    }
}

/// str.splitlines(): the lines between \n, \r, \r\n, \x0b, \x0c, \x1c, \x1d, \x1e, \x85, \u2028 and \u2029 (no empty
/// line after a last line break).
pub fn splitlines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            out.push(&text[start..at]);
            start = at + c.len_utf8();
            if c == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
                chars.next();
                start += 1;
            }
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// sum() of floats as Python 3.12 and later add them: Neumaier's compensated sum, its correction added at the end
/// when it is a finite number.
pub fn sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut values = values.into_iter();
    let Some(first) = values.next() else { return 0.0 };
    let (mut total, mut lost) = (0.0 + first, 0.0);
    for x in values {
        let t = total + x;
        lost += if total.abs() >= x.abs() { (total - t) + x } else { (x - t) + total };
        total = t;
    }
    if lost != 0.0 && lost.is_finite() {
        total += lost;
    }
    total
}

/// Python's \s in a pattern of text: Unicode's white space and the separators \x1c to \x1f (what str.isspace says).
pub const S: &str = r"[\s\x1C-\x1F]";

/// A pattern for these words as Python's re.IGNORECASE matches them: each letter in either case, an "i" also as the
/// Turkish "İ" and "ı", an "s" as the long "ſ" and a "k" as the Kelvin sign (Python matches a character whose lower
/// case is the letter, or one of its own list of small letters that share a capital); other characters as they are.
pub fn ci(words: &str) -> String {
    words
        .chars()
        .map(|c| match c.to_ascii_lowercase() {
            'i' => r"[Ii\x{130}\x{131}]".to_owned(),
            's' => r"[Ss\x{17F}]".to_owned(),
            'k' => r"[Kk\x{212A}]".to_owned(),
            l if l.is_ascii_lowercase() => format!("[{}{l}]", l.to_ascii_uppercase()),
            _ => regex::escape(&c.to_string()),
        })
        .collect()
}

/// A letter as Python's [A-Za-z] matches it under re.IGNORECASE ("İ", "ı", "ſ" and the Kelvin sign too).
pub const LETTER_CI: &str = r"[A-Za-z\x{130}\x{131}\x{17F}\x{212A}]";

/// Whether a character is one of Python's \w (str.isalnum, or "_"): a word goes on through it, so "ON" followed by it
/// isn't the word "ON". Letters and numbers by Unicode's categories, as the regex library knows them.
pub fn is_word(c: char) -> bool {
    use std::sync::LazyLock;
    static WORD: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^[\p{L}\p{N}_]$").expect("a valid pattern"));
    let mut buf = [0u8; 4];
    WORD.is_match(c.encode_utf8(&mut buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_python_reads_and_writes_them() {
        assert_eq!(float("\u{661}\u{660}\u{660}"), Some(100.0));
        assert_eq!(float("1_000"), Some(1000.0));
        assert_eq!(float("_1"), None);
        assert_eq!(float(" 1e5\t"), Some(1e5));
        assert_eq!(number("1e400"), None);
        assert_eq!(round(0.125, 2), 0.12);
        assert_eq!(round(2.675, 2), 2.67);
        assert_eq!(format_g(1e-5), "1e-05");
        assert_eq!(format_g(45000.0), "45000");
        assert_eq!(format_g(-0.0), "-0");
        assert_eq!(splitlines("a\r\nb\x1fc\x1cd\n"), ["a", "b\x1fc", "d"]);
        assert_eq!(sum([1e100, 1.0, -1e100]), 1.0);
        assert_eq!(pow(10.0, 400.0), Err(Arith::Overflow));
        assert_eq!(pow(0.0, -1.0), Err(Arith::ZeroDivision));
        assert_eq!(div(1.0, -0.0), Err(Arith::ZeroDivision));
    }
}
