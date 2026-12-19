//! A curve file from its bytes to (frequency, dB) rows: BEHAVIOUR.md sections 1 to 3.

use crate::char_tables::{CP1252_80_9F, PY_DIGIT, PY_SPACE};
use crate::number::parse_leading_number;
use crate::CurveError;

/// The largest file read as a curve (the app's limit: the largest real ones are under 1 MB).
pub const MAX_FILE_BYTES: usize = 20_000_000;

fn in_ranges(c: char, table: &[(u32, u32)]) -> bool {
    let cp = c as u32;
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < cp {
                std::cmp::Ordering::Less
            } else if lo > cp {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// White space as the app's Python sees it (str.isspace).
fn py_space(c: char) -> bool {
    in_ranges(c, PY_SPACE)
}

/// A digit as the app's Python sees it (any Unicode decimal digit).
fn py_digit(c: char) -> bool {
    in_ranges(c, PY_DIGIT)
}

/// White space as the row reader sees it (a browser's: the space separators, the line breaks, U+FEFF).
fn row_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{B}' | '\u{C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

/// The text of a curve file's bytes, with decimal commas made points (sections 1 and 2). Refused when larger than
/// MAX_FILE_BYTES.
pub fn read_curve_file(bytes: &[u8]) -> Result<String, CurveError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(CurveError::TooLarge { bytes: bytes.len() });
    }
    Ok(fix_decimal_commas(&decode(bytes)))
}

/// Bytes to text: UTF-16 with or without its mark, UTF-8 with or without its mark, else Windows-1252.
pub fn decode(raw: &[u8]) -> String {
    match raw {
        [0xFF, 0xFE, rest @ ..] => return utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => return utf16(rest, false),
        _ => {}
    }
    let head = &raw[..raw.len().min(512)];
    let zeros = |bytes: &mut dyn Iterator<Item = &u8>| bytes.filter(|&&b| b == 0).count();
    if head.len() >= 8 && zeros(&mut head.iter()) > head.len() / 4 {
        let at_odd = zeros(&mut head.iter().skip(1).step_by(2));
        let at_even = zeros(&mut head.iter().step_by(2));
        return utf16(raw, at_odd >= at_even);
    }
    let body = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw);
    match std::str::from_utf8(body) {
        Ok(s) => s.to_owned(),
        Err(_) => raw.iter().map(|&b| windows_1252(b)).collect(),
    }
}

fn windows_1252(b: u8) -> char {
    match b {
        0x80..=0x9F => char::from_u32(CP1252_80_9F[(b - 0x80) as usize]).unwrap_or('\u{FFFD}'),
        _ => b as char,
    }
}

fn utf16(bytes: &[u8], little: bool) -> String {
    let unit = |pair: [u8; 2]| if little { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) };
    let units = bytes.as_chunks::<2>().0.iter().map(|&pair| unit(pair));
    let mut out: String = char::decode_utf16(units).map(|r| r.unwrap_or('\u{FFFD}')).collect();
    // an odd last byte is one more broken character, unless it follows an unpaired first half of a pair: the two
    // are one broken character then (as Python reads them)
    let last_unit = bytes.len().checked_sub(3).map(|i| unit([bytes[i], bytes[i + 1]]));
    if bytes.len() % 2 == 1 && !last_unit.is_some_and(|u| (0xD800..=0xDBFF).contains(&u)) {
        out.push('\u{FFFD}');
    }
    out
}

/// Characters of a line read from the front, one at a time.
struct Cursor<'a>(std::iter::Peekable<std::str::Chars<'a>>);

impl Cursor<'_> {
    fn new(line: &str) -> Cursor<'_> {
        Cursor(line.chars().peekable())
    }
    fn peek(&mut self) -> Option<char> {
        self.0.peek().copied()
    }
    /// Steps over the characters that `keep` accepts; returns them as (how many, whether a tab or space was one).
    fn skip(&mut self, keep: fn(char) -> bool) -> (usize, bool) {
        let (mut n, mut tab_or_space) = (0, false);
        while let Some(c) = self.0.next_if(|&c| keep(c)) {
            n += 1;
            tab_or_space |= c == '\t' || c == ' ';
        }
        (n, tab_or_space)
    }
    fn sign(&mut self) {
        self.0.next_if(|&c| c == '+' || c == '-');
    }
    fn next_is(&mut self, c: char) -> bool {
        self.0.next_if_eq(&c).is_some()
    }
}

/// A data line: optional white space and sign, then a digit, or a point and a digit.
fn is_data_line(line: &str) -> bool {
    let mut c = Cursor::new(line);
    c.skip(py_space);
    c.sign();
    match c.peek() {
        Some(d) if py_digit(d) => true,
        Some('.') => {
            c.0.next();
            c.peek().is_some_and(py_digit)
        }
        _ => false,
    }
}

/// A line like "20,5;85,3", "20,5<tab>85,3" or "20,5 85,3": a number with a decimal comma, then a semicolon, tab or
/// space (white space around it allowed), then the start of a number.
fn has_decimal_comma(line: &str) -> bool {
    let mut c = Cursor::new(line);
    c.skip(py_space);
    c.sign();
    if c.skip(py_digit).0 == 0 || !c.next_is(',') || c.skip(py_digit).0 == 0 {
        return false;
    }
    let (_, gap_has_tab_or_space) = c.skip(py_space);
    if c.next_is(';') {
        c.skip(py_space);
    } else if !gap_has_tab_or_space {
        return false;
    }
    c.sign();
    c.peek().is_some_and(py_digit)
}

/// A data line with its decimal commas made points (when `comma`) and its semicolons made tabs.
fn fix_line(line: &str, comma: bool, out: &mut String) {
    let mut prev: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let made = match c {
            ',' if comma && prev.is_some_and(py_digit) && chars.peek().is_some_and(|&n| py_digit(n)) => '.',
            ';' => '\t',
            _ => c,
        };
        out.push(made);
        prev = Some(c);
    }
}

/// Decimal commas made points and semicolons made tabs on the data lines, when the file uses them (section 2).
pub fn fix_decimal_commas(text: &str) -> String {
    let text: String = text.chars().filter(|&c| c != '\0').collect();
    let (mut data, mut comma_lines, mut semicolons) = (0usize, 0usize, false);
    for line in text.split('\n').filter(|l| is_data_line(l)) {
        data += 1;
        comma_lines += has_decimal_comma(line) as usize;
        semicolons |= line.contains(';');
    }
    if data == 0 {
        return text;
    }
    let comma = comma_lines as f64 >= data as f64 / 2.0;
    if !comma && !semicolons {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if is_data_line(line) {
            fix_line(line, comma, &mut out);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// The (frequency, dB) rows of a curve's text, in file order (section 3).
pub fn rows(text: &str) -> Vec<(f64, f64)> {
    let is_sep = |c: char| row_space(c) || c == ',';
    let mut out = Vec::new();
    for line in text.split(['\r', '\n']) {
        let line = line.trim_matches(row_space);
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        // the fields: the part before the first separator (empty when the line starts with a comma), then each
        // run of other characters
        let mut fields = line.split(is_sep);
        let first = fields.next().unwrap_or("");
        let second = fields.find(|f| !f.is_empty()).unwrap_or("");
        let (f, v) = (parse_leading_number(first), parse_leading_number(second));
        if !f.is_nan() && !v.is_nan() {
            out.push((f, v));
        }
    }
    out
}

/// How many different frequencies above 0 Hz a curve's text has.
pub fn count_points(text: &str) -> usize {
    let mut freqs: Vec<u64> = rows(text).into_iter().filter(|&(f, _)| f > 0.0).map(|(f, _)| f.to_bits()).collect();
    freqs.sort_unstable();
    freqs.dedup();
    freqs.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_skip_what_is_not_two_numbers() {
        let r = rows("Frequency,dB\n* comment\n20,85.5\n 30\t86 junk\n,40,1\n50\n\r60;61\n1e3x 2");
        assert_eq!(r, vec![(20.0, 85.5), (30.0, 86.0), (1000.0, 2.0)]);
    }

    #[test]
    fn decimal_commas_become_points() {
        assert_eq!(fix_decimal_commas("Hz;dB\n20,5;85,3\n21,5;86\n"), "Hz;dB\n20.5\t85.3\n21.5\t86\n");
        assert_eq!(fix_decimal_commas("20,85\n21,86"), "20,85\n21,86");
        assert_eq!(fix_decimal_commas("a\0b"), "ab");
    }

    #[test]
    fn decodes_the_app_s_encodings() {
        assert_eq!(decode(b"\xEF\xBB\xBF20 1"), "20 1");
        assert_eq!(decode(b"\xFF\xFE2\x000\x00"), "20");
        assert_eq!(decode(b"2\x000\x00 \x001\x00"), "20 1");
        assert_eq!(decode(b"caf\xE9 \x81"), "caf\u{E9} \u{FFFD}");
    }

    #[test]
    fn counts_different_frequencies_above_zero() {
        assert_eq!(count_points("0 1\n20 1\n20 2\n30 1\n-5 1"), 2);
    }
}
