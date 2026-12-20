//! The rules of Python (3.14, which 1.7.17 ran on) that the switcher's words and files depend on, where Rust's own
//! differ:
//! - str() and truth of a value from a settings file (a device's name that a hand edit made a number or a list);
//! - the words of an OSError, which 1.7.17 put inside its own ("Couldn't read the settings file ([Errno 13]
//!   Permission denied: 'C:\\…\\settings.json')"): Python's open() says its C library's errno words, its other file
//!   calls Windows' own words;
//! - os.path.join and os.path.abspath on Windows (an Include of config.txt joined to APO's folder; a profile's From).

use std::io;
use std::path::{Path, PathBuf};

use base::pyjson::{Value, float_repr};
use base::words;

// ---------------------------------------------------------------- values

/// Python's truth of a value (bool(x)): no value, false, 0, 0.0, "", [] and {} are false; NaN is true.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        // (an integer outside 64 bits is never 0)
        Value::BigInt(_) => true,
        Value::Float(x) => *x != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::List(l) => !l.is_empty(),
        Value::Dict(d) => !d.is_empty(),
    }
}

/// Python's str() of a value: text as it is, the others as Python writes them ("True", "5", "1.5", "nan",
/// "[1, 'a']", "{'a': None}").
pub fn py_str(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        other => py_repr(other),
    }
}

/// Python's repr() of a value.
fn py_repr(v: &Value) -> String {
    match v {
        Value::Null => "None".to_owned(),
        Value::Bool(b) => if *b { "True" } else { "False" }.to_owned(),
        Value::Int(i) => i.to_string(),
        Value::BigInt(t) => t.clone(),
        Value::Float(x) if x.is_nan() => "nan".to_owned(),
        Value::Float(x) if x.is_infinite() => if *x > 0.0 { "inf" } else { "-inf" }.to_owned(),
        Value::Float(x) => float_repr(*x),
        Value::Str(s) => repr(s),
        Value::List(items) => format!("[{}]", items.iter().map(py_repr).collect::<Vec<_>>().join(", ")),
        Value::Dict(d) => {
            let pairs: Vec<String> = d.iter().map(|(k, v)| format!("{}: {}", repr(k), py_repr(v))).collect();
            format!("{{{}}}", pairs.join(", "))
        }
    }
}

/// Whether Python prints a character as it is in a repr (str.isprintable): not a control or format character, not
/// a separator but the space, not one for private use. (Characters Unicode hasn't given a meaning yet count as
/// printable here; Python escapes them.)
fn printable(c: char) -> bool {
    let cp = c as u32;
    if cp < 0x20 || (0x7F..0xA0).contains(&cp) || words::is_format(c) {
        return false;
    }
    if c != ' ' && words::is_space(c) {
        return false;
    }
    !matches!(cp, 0xE000..=0xF8FF | 0xF_0000..=0xF_FFFD | 0x10_0000..=0x10_FFFD)
}

/// Python's repr() of a text: in single quotes (double ones when it holds a ' and no "), with \\, \n, \r, \t and the
/// characters that don't print escaped.
pub fn repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        let cp = c as u32;
        match c {
            _ if c == quote || c == '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if cp < 0x20 || cp == 0x7F => out.push_str(&format!("\\x{cp:02x}")),
            _ if cp < 0x7F || printable(c) => out.push(c),
            _ if cp <= 0xFF => out.push_str(&format!("\\x{cp:02x}")),
            _ if cp <= 0xFFFF => out.push_str(&format!("\\u{cp:04x}")),
            _ => out.push_str(&format!("\\U{cp:08x}")),
        }
    }
    out.push(quote);
    out
}

// ---------------------------------------------------------------- the words of an OSError

/// Which kind of call failed, as Python words its error: open() through the C library ("[Errno 13] Permission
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

/// An OSError's words as Python's str() said them, for an error of a call on `path`. An error that isn't Windows'
/// (words of the app, the test guard's) keeps its own words, as Python's OSError("…") did.
pub fn os_words(e: &io::Error, call: Call, path: &Path) -> String {
    let Some(code) = e.raw_os_error() else { return e.to_string() };
    let shown = repr(&path.to_string_lossy());
    match call {
        Call::Open => {
            let (n, words) = errno(code);
            format!("[Errno {n}] {words}: {shown}")
        }
        Call::Windows => {
            let text = e.to_string();
            let text = text.strip_suffix(&format!(" (os error {code})")).unwrap_or(&text);
            // (Python leaves out the message's last period and line end)
            let text = text.trim_end_matches(|c: char| c <= ' ' || c == '.');
            format!("[WinError {code}] {text}: {shown}")
        }
    }
}

/// The error with Python's words (os_words), its kind kept.
pub fn worded(call: Call, path: &Path) -> impl FnOnce(io::Error) -> io::Error + '_ {
    move |e| if e.raw_os_error().is_none() { e } else { io::Error::new(e.kind(), os_words(&e, call, path)) }
}

// ---------------------------------------------------------------- paths

/// Python 3.14's os.path.splitroot on Windows: (drive or share, root, the rest). "/" counts as "\" but is kept;
/// "X:" is a drive when its first character is one UTF-16 unit, as Python's own C code reads it.
fn splitroot(p: &str) -> (&str, &str, &str) {
    let norm = p.replace('/', "\\");
    if let Some(after) = norm.strip_prefix('\\') {
        if !after.starts_with('\\') {
            return ("", &p[..1], &p[1..]);
        }
        let start = if norm.get(..8).is_some_and(|s| words::upper(s) == "\\\\?\\UNC\\") { 8 } else { 2 };
        let Some(first) = norm[start..].find('\\').map(|i| start + i) else { return (p, "", "") };
        let Some(second) = norm[first + 1..].find('\\').map(|i| first + 1 + i) else { return (p, "", "") };
        return (&p[..second], &p[second..second + 1], &p[second + 1..]);
    }
    let mut chars = p.chars();
    if let (Some(first), Some(':')) = (chars.next(), chars.next())
        && first.len_utf16() == 1
    {
        let drive = first.len_utf8() + 1;
        return match &norm[drive..].starts_with('\\') {
            true => (&p[..drive], &p[drive..drive + 1], &p[drive + 1..]),
            false => (&p[..drive], "", &p[drive..]),
        };
    }
    ("", "", p)
}

/// Python's os.path.join(a, b) on Windows: b alone when it has a root of its own, b on a's drive when it has a root
/// but no drive, b alone on another drive, else b after a with one "\" between.
pub fn nt_join(a: &str, b: &str) -> String {
    let (mut drive, mut root, mut rest) = {
        let (d, r, p) = splitroot(a);
        (d.to_owned(), r.to_owned(), p.to_owned())
    };
    let (b_drive, b_root, b_rest) = splitroot(b);
    if !b_root.is_empty() {
        if !b_drive.is_empty() || drive.is_empty() {
            drive = b_drive.to_owned();
        }
        root = b_root.to_owned();
        rest = b_rest.to_owned();
    } else if !b_drive.is_empty() && b_drive != drive && words::lower(b_drive) != words::lower(&drive) {
        drive = b_drive.to_owned();
        root = String::new();
        rest = b_rest.to_owned();
    } else {
        if !b_drive.is_empty() {
            drive = b_drive.to_owned();
        }
        if rest.chars().next_back().is_some_and(|c| c != '\\' && c != '/') {
            rest.push('\\');
        }
        rest.push_str(b_rest);
    }
    if !rest.is_empty() && root.is_empty() && drive.chars().next_back().is_some_and(|c| !":\\/".contains(c)) {
        return format!("{drive}\\{rest}");
    }
    format!("{drive}{root}{rest}")
}

/// Python's os.path.abspath on Windows: the path made whole from the current folder (Windows' GetFullPathNameW).
pub fn abspath(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// os.path.normcase(os.path.abspath(p)): how 1.7.17 compared two paths.
pub fn same_path(a: &Path, b: &Path) -> bool {
    words::normcase(&abspath(a).to_string_lossy()) == words::normcase(&abspath(b).to_string_lossy())
}

/// A path's last part (os.path.basename), as text.
pub fn basename(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_s_rules() {
        assert_eq!(repr("C:\\x\\it's"), "\"C:\\\\x\\\\it's\"");
        assert_eq!(repr("a\u{2028}b\u{a0}\u{e9}\u{1}"), "'a\\u2028b\\xa0\u{e9}\\x01'");
        assert_eq!(py_str(&Value::Float(f64::NAN)), "nan");
        assert_eq!(nt_join("C:\\conf", "x.txt"), "C:\\conf\\x.txt");
        assert_eq!(nt_join("C:\\conf", "c:x.txt"), "c:\\conf\\x.txt");
        assert_eq!(nt_join("C:\\conf", "/x.txt"), "C:/x.txt");
        assert_eq!(nt_join("C:\\conf", "\\\\server\\share\\x.txt"), "\\\\server\\share\\x.txt");
        assert_eq!(nt_join("C:\\conf", "D:x.txt"), "D:x.txt");
    }
}
