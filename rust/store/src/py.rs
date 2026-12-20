//! Python's rules that 1.7.17's own files and names follow here (eqset::py has the rules of values: str(), truth,
//! float() of a text): Windows' path names as os.path splits them, the numbers of a hand-edited file, and the white
//! space of Python's regular expressions.

use base::pyjson::Value;
use base::words;
use eqset::py;

use crate::StoreError;

/// Python's white space (str.isspace, and `\s` in its regular expressions), as the inside of a regex class. Rust's
/// own `\s` leaves out U+001C to U+001F, which Python counts.
pub(crate) const SPACE_CLASS: &str =
    r"\t\n\x0B\x0C\r\x1C-\x1F \x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}";

/// A character Python's `\w` takes as part of a word next to `\b` (str.isalnum, or "_"): any letter or number.
pub(crate) const WORD_CLASS: &str = r"\p{L}\p{N}_";

/// What is left of a path once ntpath.splitroot's drive and root are taken off ("C:", "\\server\share\", "\").
fn after_root(p: &str) -> &str {
    let chars: Vec<(usize, char)> = p.char_indices().collect();
    let is_sep = |i: usize| chars.get(i).is_some_and(|&(_, c)| c == '\\' || c == '/');
    let at = |i: usize| chars.get(i).map_or(p.len(), |&(b, _)| b);
    if is_sep(0) {
        if !is_sep(1) {
            return &p[at(1)..];
        }
        let norm: Vec<char> = chars.iter().map(|&(_, c)| if c == '/' { '\\' } else { c }).collect();
        let head: String = norm.iter().take(8).collect::<String>().to_uppercase();
        let start = if head == "\\\\?\\UNC\\" { 8 } else { 2 };
        let find = |from: usize| (from..norm.len()).find(|&i| norm[i] == '\\');
        let Some(index) = find(start) else { return "" };
        let Some(index2) = find(index + 1) else { return "" };
        return &p[at(index2 + 1)..];
    }
    if chars.get(1).is_some_and(|&(_, c)| c == ':') {
        return if is_sep(2) { &p[at(3)..] } else { &p[at(2)..] };
    }
    p
}

/// ntpath.basename: what comes after the last "\" or "/" (and after a drive: "C:x.txt" is "x.txt").
pub(crate) fn basename(p: &str) -> &str {
    let rest = after_root(p);
    match rest.rfind(['\\', '/']) {
        Some(i) => &rest[i + 1..],
        None => rest,
    }
}

/// ntpath.splitext: (the name without its extension, the extension with its "."). Dots that start a file's name
/// begin no extension (".txt" has none).
pub(crate) fn splitext(p: &str) -> (&str, &str) {
    let name_start = p.rfind(['\\', '/']).map_or(0, |i| i + 1);
    match p.rfind('.') {
        Some(dot) if dot >= name_start && !p[name_start..dot].chars().all(|c| c == '.') => (&p[..dot], &p[dot..]),
        _ => (p, ""),
    }
}

/// Python's `str(v or "")[:n]`: a value's text when it is true (an empty or zero value gives ""), its first n
/// characters.
pub(crate) fn text_cut(v: Option<&Value>, n: usize) -> String {
    match v {
        Some(v) if py::truthy(v) => words::cut(&py::str_of(v), n).to_owned(),
        _ => String::new(),
    }
}

/// An integer as Python's float() takes it: past any float (only a hand-edited file holds one) it raised
/// OverflowError.
pub(crate) fn big_float(digits: &str) -> Result<f64, StoreError> {
    let x: f64 = digits.parse().unwrap_or(f64::INFINITY);
    if x.is_finite() { Ok(x) } else { Err(StoreError::TooLarge) }
}

/// history.py's _number: float(v) of an int or a float (never a bool), else None.
pub(crate) fn number(v: Option<&Value>) -> Result<Option<f64>, StoreError> {
    Ok(match v {
        Some(Value::Int(i)) => Some(*i as f64),
        Some(Value::BigInt(t)) => Some(big_float(t)?),
        Some(Value::Float(x)) => Some(*x),
        _ => None,
    })
}

/// Python's int() of a finite float: cut toward zero, an integer of any size (int(1e300) has 301 digits).
pub(crate) fn int_of(x: f64) -> Value {
    let whole = x.trunc();
    // (an i64 holds every whole float below 2^63; the larger ones are written out digit for digit: Rust prints a
    // float's exact value when asked for no decimals)
    const I64_END: f64 = 9_223_372_036_854_775_808.0;
    if whole.abs() < I64_END { Value::Int(whole as i64) } else { Value::BigInt(format!("{whole:.0}")) }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use base::pyjson::Value;
    use regex::Regex;
    use testkit::checks;

    use super::{SPACE_CLASS, WORD_CLASS};

    fn python() -> &'static Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("store.json");
        testkit::fixture(&path).get("python").expect("the fixture's python part")
    }

    /// Each character (a surrogate is no Rust character) with whether Python's recorded ranges hold it.
    fn sweep(ranges: &Value, mut each: impl FnMut(char, bool)) {
        let runs: Vec<(u32, u32)> = ranges
            .as_list()
            .expect("ranges")
            .iter()
            .map(|r| {
                let r = r.as_list().expect("a range");
                (r[0].as_i64().expect("a code") as u32, r[1].as_i64().expect("a code") as u32)
            })
            .collect();
        let mut at = 0;
        for code in 0..=0x10FFFFu32 {
            while at < runs.len() && runs[at].1 < code {
                at += 1;
            }
            if let Some(ch) = char::from_u32(code) {
                each(ch, at < runs.len() && runs[at].0 <= code);
            }
        }
    }

    #[test]
    fn python_s_classes_over_every_character() {
        let mut c = checks();
        let one = |class: &str| Regex::new(&format!("^[{class}]$")).expect("a class");
        let (space, word) = (one(SPACE_CLASS), one(WORD_CLASS));
        let mut buf = [0u8; 4];
        let (mut spaces, mut words) = (Vec::new(), Vec::new());
        sweep(python().get("space").expect("space"), |ch, python| {
            if space.is_match(ch.encode_utf8(&mut buf)) != python {
                spaces.push(ch as u32);
            }
        });
        sweep(python().get("word").expect("word"), |ch, python| {
            if word.is_match(ch.encode_utf8(&mut buf)) != python {
                words.push(ch as u32);
            }
        });
        c.check(
            "python: the name patterns' white space and word characters are Python's \\s and \\w, character for \
             character",
            spaces.is_empty() && words.is_empty(),
            &(spaces, words.len(), words.iter().take(20).collect::<Vec<_>>()),
        );
        // (each letter of the patterns under ignore-case: Rust's own case folding, and "i" also as "İ" and "ı")
        let letter =
            |l: char| Regex::new(&format!("(?i)^{}$", if l == 'i' { "[iİı]".to_owned() } else { l.to_string() }));
        let any = Regex::new("(?i)^[a-zİı]$").expect("the letters");
        let past_ascii: Vec<char> = (128..=0x10FFFFu32)
            .filter_map(char::from_u32)
            .filter(|ch| any.is_match(ch.encode_utf8(&mut buf)))
            .collect();
        let mut wrong = Vec::new();
        for (l, extra) in python().get("letters").and_then(Value::as_dict).expect("the letters") {
            let l = l.chars().next().expect("a letter");
            let pattern = letter(l).expect("a letter's pattern");
            let extra: Vec<u32> =
                extra.as_list().expect("codes").iter().map(|v| v.as_i64().expect("a code") as u32).collect();
            for &ch in
                past_ascii.iter().chain(extra.iter().filter_map(|&c| char::from_u32(c)).collect::<Vec<_>>().iter())
            {
                if pattern.is_match(ch.encode_utf8(&mut buf)) != extra.contains(&(ch as u32)) {
                    wrong.push(format!("{l} {:#x}", ch as u32));
                }
            }
        }
        c.check(
            "python: each letter of the name patterns matches past ASCII what Python's re.IGNORECASE matches",
            wrong.is_empty(),
            &wrong,
        );
    }
}
