//! Words as the app's Python counted, folded, sorted and joined them, so a name 1.7.17 accepted is never cut, and
//! lists come in the same order:
//! - lengths in code points, as Python's len() counts (a name of 80 characters at most); Rust's `len()` counts bytes
//!   and JavaScript counts most emoji as 2;
//! - white space as str.isspace, case as str.lower, str.upper and str.casefold (Python 3.14.7's Unicode 16, where
//!   Rust's own tables are newer: unicode.rs), and paths' case as os.path.normcase (Windows' own lower case);
//! - natural order (ui\search_combo.py's natural_key, and the switcher's device order);
//! - sentences and names joined (eq_page_result.sentences, trace_core.sentences, switcher\check.py's join,
//!   eq_page_parts.and_list and first_names);
//! - a text as Python's repr() writes it (in quotes, what doesn't print escaped: printable.rs, from Python 3.14.7);
//! - an OSError's words as Python's str() gave them, which 1.7.17 put inside its own ("Couldn't read the settings
//!   file ([Errno 13] Permission denied: 'C:\\…\\settings.json')");
//! - Python's white space and word characters as the inside of a regular expression's class.

use std::cmp::Ordering;
use std::io;
use std::path::Path;

use crate::printable::NOT_PRINTABLE;
use crate::unicode::{CASEFOLD, DIGIT, FORMAT, LOWER_KEPT, NORMCASE, SPACE, UPPER_KEPT};

fn in_ranges(c: char, table: &[(u32, u32)]) -> Option<(u32, u32)> {
    let cp = c as u32;
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < cp {
                Ordering::Less
            } else if lo > cp {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .ok()
        .map(|i| table[i])
}

/// White space as Python sees it (str.isspace, str.split, str.strip).
pub fn is_space(c: char) -> bool {
    in_ranges(c, SPACE).is_some()
}

/// A decimal digit of any script, as Python's regular expressions (\d) and float() take it.
pub fn is_digit(c: char) -> bool {
    in_ranges(c, DIGIT).is_some()
}

/// A digit's value, 0 to 9 (each range of the table holds whole runs of ten, 0 first).
pub fn digit_value(c: char) -> Option<u32> {
    in_ranges(c, DIGIT).map(|(lo, _)| (c as u32 - lo) % 10)
}

/// A format character (Unicode category Cf), such as a right-to-left override or a zero-width space.
pub fn is_format(c: char) -> bool {
    in_ranges(c, FORMAT).is_some()
}

/// Whether Python prints the character as it is (str.isprintable): not a control, format, private-use or unassigned
/// character, and not a separator but the space.
pub fn is_printable(c: char) -> bool {
    in_ranges(c, NOT_PRINTABLE).is_none()
}

/// Python's repr() of a text: in single quotes, or in double ones when it holds a ' and no "; a backslash and the quote
/// with a backslash before them; \t, \n and \r; every other character that doesn't print as \xhh, \uhhhh or
/// \Uhhhhhhhh (Python's words for a file name, its str() of a list or an object).
pub fn repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        let cp = c as u32;
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if c == quote => {
                out.push('\\');
                out.push(c);
            }
            _ if is_printable(c) => out.push(c),
            _ if cp <= 0xFF => out.push_str(&format!("\\x{cp:02x}")),
            _ if cp <= 0xFFFF => out.push_str(&format!("\\u{cp:04x}")),
            _ => out.push_str(&format!("\\U{cp:08x}")),
        }
    }
    out.push(quote);
    out
}

/// Which kind of call failed, as Python words its OSError: open() through the C library ("[Errno 13] Permission
/// denied: 'x'"), or one of Windows' own (os.stat, os.replace, os.makedirs, os.utime: "[WinError 5] Access is denied:
/// 'x'").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Open,
    Windows,
}

/// The C library's errno and its words for a Windows error (its _dosmaperr table, for the errors a file can give).
fn errno(code: i32) -> (i32, &'static str) {
    match code {
        2 | 3 | 15 | 18 | 53 | 67 | 161 | 206 => (2, "No such file or directory"),
        5 | 16 | 19..=36 | 65 | 82 | 83 | 108 | 132 | 158 | 167 => (13, "Permission denied"),
        80 | 183 => (17, "File exists"),
        112 => (28, "No space left on device"),
        _ => (22, "Invalid argument"),
    }
}

/// Windows' words for an error code as Python's OSError said them: "[WinError 5] Access is denied" (Python leaves out
/// the message's last period and line end).
pub fn win_error(code: i32) -> String {
    let text = io::Error::from_raw_os_error(code).to_string();
    let text = text.strip_suffix(&format!(" (os error {code})")).unwrap_or(&text);
    format!("[WinError {code}] {}", text.trim_end_matches(|c: char| c <= ' ' || c == '.'))
}

/// An OSError's words as Python's str() said them, for an error of a call on `path`. An error that isn't Windows'
/// (words of the app, the test guard's, base's own refusal of a read-only file) keeps its own words, as Python's
/// OSError("…") did.
pub fn os_words(e: &io::Error, call: Call, path: &Path) -> String {
    let Some(code) = e.raw_os_error() else { return e.to_string() };
    let shown = repr(&path.to_string_lossy());
    match call {
        Call::Open => {
            let (n, words) = errno(code);
            format!("[Errno {n}] {words}: {shown}")
        }
        Call::Windows => format!("{}: {shown}", win_error(code)),
    }
}

/// The error with Python's words (os_words), its kind kept.
pub fn worded(call: Call, path: &Path) -> impl FnOnce(io::Error) -> io::Error + '_ {
    move |e| if e.raw_os_error().is_none() { e } else { io::Error::new(e.kind(), os_words(&e, call, path)) }
}

/// The error of a rename (os.replace) with Python's words, both files named, its kind kept: "[WinError 5] Access is
/// denied: 'a' -> 'b'".
pub fn replace_worded<'a>(src: &'a Path, dst: &'a Path) -> impl FnOnce(io::Error) -> io::Error + 'a {
    move |e| match e.raw_os_error() {
        None => e,
        Some(_) => {
            let one = os_words(&e, Call::Windows, src);
            io::Error::new(e.kind(), format!("{one} -> {}", repr(&dst.to_string_lossy())))
        }
    }
}

/// The error of a call that names no file (the clipboard's) with Python's words, its kind kept: "[WinError 5] Access
/// is denied".
pub fn win_worded(e: io::Error) -> io::Error {
    match e.raw_os_error() {
        None => e,
        Some(code) => io::Error::new(e.kind(), win_error(code)),
    }
}

/// Python's white space (str.isspace, and \s in its regular expressions) as the inside of a regular expression's class
/// ("[…]"): the regex crate's own \s leaves out U+001C to U+001F, which Python counts.
pub const SPACE_CLASS: &str =
    r"\t\n\x0B\x0C\r\x1C-\x1F \x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}";

/// Python's \w as the inside of a class (str.isalnum, or "_"): any letter or number (the regex crate's own \w takes
/// combining marks too). A word's edge (\b) is written as a character that isn't one of these, or the text's start or
/// end.
pub const WORD_CLASS: &str = r"\p{L}\p{N}_";

/// How many characters Python counts in a text (code points).
pub fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// The text's first `n` characters (code points), as Python's `s[:n]`.
pub fn cut(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((at, _)) => &s[..at],
        None => s,
    }
}

/// Python's str.lower(), a capital sigma that ends a word ("ΑΣ") made "ς" as Python makes it.
pub fn lower(s: &str) -> String {
    // (the sigma's form depends on the letters around it: Rust's str::to_lowercase applies the same rule; every
    // other character's lower case is its own, so the whole text's lower case says what each sigma became)
    let whole = if s.contains('Σ') { s.to_lowercase() } else { String::new() };
    let mut lowered = whole.chars();
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let mine = c.to_lowercase();
        let sigma = if c == 'Σ' {
            lowered.next()
        } else {
            for _ in 0..mine.len() {
                lowered.next();
            }
            None
        };
        if LOWER_KEPT.binary_search(&(c as u32)).is_ok() {
            out.push(c);
        } else if let Some(sigma) = sigma {
            out.push(sigma);
        } else {
            out.extend(mine);
        }
    }
    out
}

/// Python's os.path.normcase on Windows: "/" made "\" and Windows' own lower case (older than str.lower's: "İ", "ẞ"
/// and Georgian capitals stay as they are, and a sigma is always "σ"). How the app compares paths, names a test
/// copy's channel and keeps This PC's ids.
pub fn normcase(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c == '/' {
                return '\\';
            }
            let cp = c as u32;
            NORMCASE
                .binary_search_by(|&(first, last, _, _)| {
                    if last < cp {
                        Ordering::Less
                    } else if first > cp {
                        Ordering::Greater
                    } else {
                        Ordering::Equal
                    }
                })
                .ok()
                .map(|i| NORMCASE[i])
                .filter(|&(first, _, step, _)| (cp - first).is_multiple_of(step))
                .and_then(|(_, _, _, add)| char::from_u32(cp.wrapping_add_signed(add)))
                .unwrap_or(c)
        })
        .collect()
}

/// Python's str.upper().
pub fn upper(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if UPPER_KEPT.binary_search(&(c as u32)).is_ok() {
            out.push(c);
        } else {
            out.extend(c.to_uppercase());
        }
    }
    out
}

/// Python's str.casefold(): case removed for comparing ("ß" and "ss" alike).
pub fn casefold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match CASEFOLD.binary_search_by_key(&(c as u32), |&(cp, _)| cp) {
            Ok(i) => out.push_str(CASEFOLD[i].1),
            Err(_) => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// Python's str.strip() with no argument: white space off both ends.
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// Python's str.split() with no argument: the words between runs of white space.
pub fn split_spaces(s: &str) -> impl Iterator<Item = &str> {
    s.split(is_space).filter(|w| !w.is_empty())
}

/// `" ".join(s.split())`: runs of white space made one space, none at the ends.
pub fn collapse_spaces(s: &str) -> String {
    split_spaces(s).collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
    Number(f64),
}

/// A sort key that puts names A to Z with numbers in number order ("IEM 2" before "IEM 10"), capitals and small
/// letters together, runs of spaces as one. Two names with equal keys keep their order in a stable sort, as in
/// Python's sorted().
#[derive(Clone, Debug, PartialEq)]
pub struct NaturalKey(Vec<Part>);

impl NaturalKey {
    /// ui\search_combo.py's natural_key: decimals too (0.42 before 0.5, 0.707 before 0.8).
    pub fn new(s: &str) -> NaturalKey {
        NaturalKey::split(s, true)
    }

    /// The switcher's device order (core.Switcher.device_sort_key's name part): whole numbers only.
    pub fn whole_numbers(s: &str) -> NaturalKey {
        NaturalKey::split(s, false)
    }

    fn split(s: &str, decimals: bool) -> NaturalKey {
        let text: Vec<char> = collapse_spaces(&casefold(s)).chars().collect();
        let mut parts = Vec::new();
        let mut plain = String::new();
        let mut i = 0;
        while i < text.len() {
            if !is_digit(text[i]) {
                plain.push(text[i]);
                i += 1;
                continue;
            }
            let mut end = i;
            while end < text.len() && is_digit(text[end]) {
                end += 1;
            }
            if decimals && end + 1 < text.len() && text[end] == '.' && is_digit(text[end + 1]) {
                end += 1;
                while end < text.len() && is_digit(text[end]) {
                    end += 1;
                }
            }
            parts.push(Part::Text(std::mem::take(&mut plain)));
            parts.push(Part::Number(number_of(&text[i..end])));
            i = end;
        }
        parts.push(Part::Text(plain));
        NaturalKey(parts)
    }
}

/// The value of a run of digits (any script) with an optional decimal point, as Python's float() reads it.
fn number_of(run: &[char]) -> f64 {
    let ascii: String = run
        .iter()
        .map(|&c| if c == '.' { '.' } else { char::from_digit(digit_value(c).unwrap_or(0), 10).unwrap_or('0') })
        .collect();
    ascii.parse().unwrap_or(f64::INFINITY)
}

impl Eq for NaturalKey {}

impl PartialOrd for NaturalKey {
    fn partial_cmp(&self, other: &NaturalKey) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for NaturalKey {
    fn cmp(&self, other: &NaturalKey) -> Ordering {
        for (a, b) in self.0.iter().zip(&other.0) {
            let order = match (a, b) {
                (Part::Text(a), Part::Text(b)) => a.cmp(b),
                (Part::Number(a), Part::Number(b)) => a.total_cmp(b),
                // (the parts alternate text and number from the same start, so they always pair up alike)
                (Part::Text(_), Part::Number(_)) => Ordering::Less,
                (Part::Number(_), Part::Text(_)) => Ordering::Greater,
            };
            if order != Ordering::Equal {
                return order;
            }
        }
        self.0.len().cmp(&other.0.len())
    }
}

fn ends_a_sentence(part: &str, ends: &[char]) -> bool {
    part.chars().next_back().is_some_and(|c| ends.contains(&c))
}

fn joined(parts: &[&str], ends: &[char]) -> String {
    let last = parts.len().saturating_sub(1);
    let pieces: Vec<String> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| if i == last || ends_a_sentence(p, ends) { (*p).to_owned() } else { format!("{p}.") })
        .collect();
    pieces.join(" ")
}

/// Sentences joined with one space (eq_page_result.sentences). Many of the app's texts have no period at their end
/// (the owner's words, kept as typed): such a part gets one when another sentence follows, so two sentences never
/// run together; the last part stays as it is. Empty parts are left out.
pub fn sentences(parts: &[&str]) -> String {
    let kept: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    joined(&kept, &['.', '!', '?'])
}

/// The tracer's messages joined (trace_core.sentences): as `sentences`, and "…" ends a sentence too.
pub fn tracer_sentences(parts: &[&str]) -> String {
    let kept: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    joined(&kept, &['.', '!', '?', '…'])
}

/// The APO check's sentences as one text (switcher\check.py's join): as `sentences`, but no part is left out.
pub fn join_lines(lines: &[&str]) -> String {
    joined(lines, &['.', '!', '?'])
}

/// Names in a sentence: "A", "A and B", "A, B, and C".
pub fn and_list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [a, b] => format!("{a} and {b}"),
        [first @ .., last] => format!("{}, and {last}", first.join(", ")),
    }
}

/// Devices in a few words: all of them when there are `shown` or fewer (as `and_list`), else the first `shown`
/// names and "1 more device" / "N more devices" ("A and 2 more devices", "A, B, C, and 9 more devices").
pub fn first_names(names: &[&str], shown: usize) -> String {
    if names.len() <= shown {
        return and_list(names);
    }
    let more = names.len() - shown;
    let rest = format!("{more} more device{}", if more == 1 { "" } else { "s" });
    let mut listed: Vec<&str> = names[..shown].to_vec();
    listed.push(&rest);
    and_list(&listed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_oserror_s_words_as_python_said_them() {
        let path = Path::new("C:\\x\\it's \u{378}.txt");
        let shown = r#""C:\\x\\it's \u0378.txt""#;
        let denied = || io::Error::from_raw_os_error(5);
        assert_eq!(os_words(&denied(), Call::Open, path), format!("[Errno 13] Permission denied: {shown}"));
        assert_eq!(os_words(&denied(), Call::Windows, path), format!("[WinError 5] Access is denied: {shown}"));
        assert_eq!(
            os_words(&io::Error::from_raw_os_error(183), Call::Open, path),
            format!("[Errno 17] File exists: {shown}")
        );
        // (words of the app's own, or of the guard, stay as they are)
        let own = io::Error::other("test guard: a write outside the test folders");
        assert_eq!(os_words(&own, Call::Windows, path), "test guard: a write outside the test folders");
        assert_eq!(worded(Call::Open, path)(denied()).kind(), io::ErrorKind::PermissionDenied);
        let renamed = replace_worded(Path::new("C:\\a.part"), Path::new("C:\\a.zip"))(denied());
        assert_eq!(renamed.to_string(), "[WinError 5] Access is denied: 'C:\\\\a.part' -> 'C:\\\\a.zip'");
        let no_file = win_worded(denied());
        assert_eq!(
            (no_file.kind(), no_file.to_string()),
            (denied().kind(), "[WinError 5] Access is denied".to_owned())
        );
        assert_eq!(
            win_error(10061),
            "[WinError 10061] No connection could be made because the target machine actively refused it"
        );
    }
}
