//! The rules of Python (3.14, which 1.7.17 ran on) that the switcher's words and files depend on, where Rust's own
//! differ:
//! - str() and truth of a value from a settings file (a device's name that a hand edit made a number or a list);
//! - os.path.abspath on Windows (a profile's From), and how 1.7.17 compared two paths.
//!
//! The words of an OSError, which 1.7.17 put inside its own ("Couldn't read the settings file ([Errno 13] Permission
//! denied: 'C:\\…\\settings.json')"), repr() of a text, os.path.join (an Include of config.txt joined to APO's
//! folder) and os.path.basename are base's, here under the switcher's names: each rule lives in one place.

use std::path::{Path, PathBuf};

pub use base::ntpath::join as nt_join;
use base::pyjson::{Value, float_repr};
use base::words;
pub use base::words::{Call, os_words, repr, worded};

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

// ---------------------------------------------------------------- paths

/// Python's os.path.abspath on Windows: the path made whole from the current folder (Windows' GetFullPathNameW).
pub fn abspath(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// os.path.normcase(os.path.abspath(p)): how 1.7.17 compared two paths.
pub fn same_path(a: &Path, b: &Path) -> bool {
    words::normcase(&abspath(a).to_string_lossy()) == words::normcase(&abspath(b).to_string_lossy())
}

/// A path's last part as text (os.path.basename, as base has it: nothing for a path ending in "\", ".." for one
/// ending in "..").
pub fn basename(p: &Path) -> String {
    base::ntpath::basename(&p.to_string_lossy()).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_s_rules() {
        assert_eq!(repr("C:\\x\\it's"), "\"C:\\\\x\\\\it's\"");
        assert_eq!(repr("a\u{2028}b\u{a0}\u{e9}\u{1}"), "'a\\u2028b\\xa0\u{e9}\\x01'");
        // (Python 3.14 escapes a character Unicode hasn't given a meaning yet, in a device's name too)
        assert_eq!(repr("\u{378}"), "'\\u0378'");
        assert_eq!(py_str(&Value::List(vec![Value::from("A\u{378}")])), "['A\\u0378']");
        assert_eq!(py_str(&Value::Float(f64::NAN)), "nan");
        assert_eq!(nt_join("C:\\conf", "x.txt"), "C:\\conf\\x.txt");
        assert_eq!(nt_join("C:\\conf", "c:x.txt"), "c:\\conf\\x.txt");
        assert_eq!(nt_join("C:\\conf", "/x.txt"), "C:/x.txt");
        assert_eq!(nt_join("C:\\conf", "\\\\server\\share\\x.txt"), "\\\\server\\share\\x.txt");
        assert_eq!(nt_join("C:\\conf", "D:x.txt"), "D:x.txt");
    }

    #[test]
    fn basename_as_python_has_it() {
        // (os.path.basename of Python 3.14.7; Rust's file_name gives "x" for the first and nothing for the second)
        let got = ["C:\\conf\\x\\", "C:\\conf\\x\\..", "C:/conf/a.txt", "C:a.txt", "\\\\server\\share"]
            .map(|p| basename(Path::new(p)));
        assert_eq!(got, ["", "..", "a.txt", "a.txt", ""]);
    }
}
