//! The rules of Python (3.14.7, which 1.7.17 ran on) that reading the online lists depends on, so a site's own words
//! read here as they read there: what counts as true, str() and repr() of a value, the names of its types in an
//! error's words, letters and word characters (str.isalpha, str.isalnum, the \w and \b of its regular expressions),
//! white space (\s, str.isspace), re.IGNORECASE (for ASCII words in patterns, and for any text compared character by
//! character), and json.loads' error words.

use std::sync::LazyLock;

use base::pyjson::{self, Value};
use regex::{Captures, Regex};

/// Why a database's list couldn't be read: the words Sources shows as the tooltip of "failed to load".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListError(pub String);

impl ListError {
    /// An error with words of its own (the connection, the site's answer, the app's own checks): its words alone
    /// ("file is too large (over 20 MB)", "HTTP Error 404: Not Found").
    pub fn sentence(words: impl Into<String>) -> ListError {
        ListError(words.into())
    }

    /// A fault of the code meeting a site's answer of another form (Python's KeyError, TypeError …): its words are
    /// no sentence, so the name of its kind stays before them ("KeyError: 'tree'"), as a report of the fault needs.
    pub fn code(kind: &str, words: &str) -> ListError {
        ListError(if words.is_empty() { kind.to_owned() } else { format!("{kind}: {words}") })
    }
}

impl From<net::NetError> for ListError {
    fn from(e: net::NetError) -> ListError {
        if !e.words.is_empty() {
            return ListError(e.words);
        }
        // (a failure without words, which only a stand-in makes, gives the name of what failed, as Python gave its
        // error's type: all there is)
        let name = match e.kind {
            net::Kind::Offline => "Offline",
            net::Kind::NotWeb => "ValueError",
            net::Kind::Guard => "PermissionError",
            net::Kind::Status(_) => "HTTPError",
            net::Kind::Failed => "OSError",
        };
        ListError(name.to_owned())
    }
}

impl std::fmt::Display for ListError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Python's \s in a pattern of text (str.isspace): Unicode's white space and the separators \x1c to \x1f, which
/// Rust's \s leaves out.
pub(crate) const S: &str = r"[\s\x1C-\x1F]";

/// Whether Python counts a value as true: not None, False, 0, 0.0, "", [] or {}.
pub(crate) fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::BigInt(_) => true,
        Value::Float(x) => *x != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::List(l) => !l.is_empty(),
        Value::Dict(d) => !d.is_empty(),
    }
}

/// A value's text when it is a text (databases.py's _text, used where the app needs words).
pub(crate) fn text(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str)
}

/// The name of a value's type, as Python's error words give it.
pub(crate) fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Int(_) | Value::BigInt(_) => "int",
        Value::Float(_) => "float",
        Value::Str(_) => "str",
        Value::List(_) => "list",
        Value::Dict(_) => "dict",
    }
}

/// str() of a value: a text as it is, anything else as repr() writes it.
pub(crate) fn py_str(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        other => py_repr(other),
    }
}

/// repr() of a value (Python's own forms: None, True, 1.5, 'text', [1, 'a'], {'k': 2}).
pub(crate) fn py_repr(v: &Value) -> String {
    match v {
        Value::Null => "None".to_owned(),
        Value::Bool(b) => if *b { "True" } else { "False" }.to_owned(),
        Value::Int(i) => i.to_string(),
        Value::BigInt(t) => t.clone(),
        Value::Float(x) if x.is_nan() => "nan".to_owned(),
        Value::Float(x) if x.is_infinite() => if *x > 0.0 { "inf" } else { "-inf" }.to_owned(),
        Value::Float(x) => pyjson::float_repr(*x),
        Value::Str(s) => net::url::py_repr(s),
        Value::List(items) => format!("[{}]", items.iter().map(py_repr).collect::<Vec<_>>().join(", ")),
        Value::Dict(d) => format!(
            "{{{}}}",
            d.iter().map(|(k, v)| format!("{}: {}", net::url::py_repr(k), py_repr(v))).collect::<Vec<_>>().join(", ")
        ),
    }
}

fn one_char_matches(re: &Regex, c: char) -> bool {
    let mut buf = [0u8; 4];
    re.is_match(c.encode_utf8(&mut buf))
}

/// str.isalpha for one character: a letter of any script (Unicode's L categories).
pub(crate) fn is_alpha(c: char) -> bool {
    static LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{L}$").expect("a valid pattern"));
    if c.is_ascii() { c.is_ascii_alphabetic() } else { one_char_matches(&LETTER, c) }
}

/// str.isalnum for one character: a letter or a number of any script.
pub(crate) fn is_alnum(c: char) -> bool {
    static ALNUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}]$").expect("a valid pattern"));
    if c.is_ascii() { c.is_ascii_alphanumeric() } else { one_char_matches(&ALNUM, c) }
}

/// A character of Python's \w: a letter, a number or "_" (a word goes on through it, so \b isn't there).
pub(crate) fn is_word(c: char) -> bool {
    c == '_' || is_alnum(c)
}

/// White space as str.isspace has it.
pub(crate) fn is_space(c: char) -> bool {
    base::words::is_space(c)
}

/// A pattern for these ASCII words as Python's re.IGNORECASE matches them: each letter in either case, an "i" also
/// as "İ" and "ı", an "s" as "ſ" and a "k" as the Kelvin sign; other characters as they are.
pub(crate) fn ci(words: &str) -> String {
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

/// Lower cases that Python's regular expressions count as one letter under re.IGNORECASE, being lower cases of the
/// same upper case (Python 3.14.7's re._casefix._EXTRA_CASES, each set once).
const ONE_LETTER: &[&[char]] = &[
    &['\u{69}', '\u{131}'],
    &['\u{73}', '\u{17F}'],
    &['\u{B5}', '\u{3BC}'],
    &['\u{345}', '\u{3B9}', '\u{1FBE}'],
    &['\u{390}', '\u{1FD3}'],
    &['\u{3B0}', '\u{1FE3}'],
    &['\u{3B2}', '\u{3D0}'],
    &['\u{3B5}', '\u{3F5}'],
    &['\u{3B8}', '\u{3D1}'],
    &['\u{3BA}', '\u{3F0}'],
    &['\u{3C0}', '\u{3D6}'],
    &['\u{3C1}', '\u{3F1}'],
    &['\u{3C2}', '\u{3C3}'],
    &['\u{3C6}', '\u{3D5}'],
    &['\u{432}', '\u{1C80}'],
    &['\u{434}', '\u{1C81}'],
    &['\u{43E}', '\u{1C82}'],
    &['\u{441}', '\u{1C83}'],
    &['\u{442}', '\u{1C84}', '\u{1C85}'],
    &['\u{44A}', '\u{1C86}'],
    &['\u{463}', '\u{1C87}'],
    &['\u{1C88}', '\u{A64B}'],
    &['\u{1E61}', '\u{1E9B}'],
    &['\u{FB05}', '\u{FB06}'],
];

/// One character's case as Python's regular expressions take it: the first character of str.lower()'s or
/// str.upper()'s ("İ" lowers to "i", "ß" uppers to "S").
fn re_case(c: char, case: fn(&str) -> String) -> char {
    let mut buf = [0u8; 4];
    case(c.encode_utf8(&mut buf)).chars().next().unwrap_or(c)
}

/// Whether the character `t` of a text matches the character `p` of a pattern under Python's re.IGNORECASE: a `p`
/// with no case only itself; else any character of the same lower case, or of a lower case Python counts as the same
/// letter ("ı" and "i", "ſ" and "s", "ς" and "σ").
pub(crate) fn same_ignoring_case(p: char, t: char) -> bool {
    if p == t {
        return true;
    }
    if p.is_ascii() && t.is_ascii() {
        return p.eq_ignore_ascii_case(&t);
    }
    let lo = re_case(p, base::words::lower);
    if lo == p && re_case(p, base::words::upper) == p {
        return false;
    }
    let lt = re_case(t, base::words::lower);
    lt == lo || ONE_LETTER.iter().any(|set| set.contains(&lo) && set.contains(&lt))
}

/// The text after `prefix` and the white space after it, when the text starts with `prefix` as re.IGNORECASE matches
/// it (`re.sub("^" + re.escape(prefix) + r"\s*", "", text, flags=re.I)`); None when it doesn't. Compared character by
/// character: a pattern made from a site's prefix of 200,000 characters passed the patterns' size limit.
pub(crate) fn after_prefix<'t>(text: &'t str, prefix: &str) -> Option<&'t str> {
    let mut rest = text.chars();
    for p in prefix.chars() {
        if !same_ignoring_case(p, rest.next()?) {
            return None;
        }
    }
    Some(rest.as_str().trim_start_matches(is_space))
}

/// The first match of `re` from `from` whose start follows no word character (Python's \b before a pattern that
/// starts with a word character): a match right after a letter is passed over, and the search goes on from its next
/// character.
pub(crate) fn captures_at_word<'t>(re: &Regex, text: &'t str, from: usize) -> Option<Captures<'t>> {
    let mut at = from;
    while at <= text.len() {
        let caps = re.captures_at(text, at)?;
        let start = caps.get(0).map_or(at, |m| m.start());
        if !text[..start].chars().next_back().is_some_and(is_word) {
            return Some(caps);
        }
        at = start + text[start..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// Lists and objects nested deeper than this in a site's JSON are read as null: no part of a list comes from that
/// deep (a target group's words are 3 levels down, a phone book's 6), and base's reader stops at 512 levels where
/// Python read about 16,000 (a config nested 16,000 deep still kept its target groups in 1.7.17).
const DEEPEST: usize = 256;

/// json.loads, with Python's error words: "Expecting value: line 1 column 1 (char 0)". A text nested deeper than
/// DEEPEST is read with those parts null, when they are JSON; when they aren't, the error is Python's RecursionError,
/// in its words before 3.12 (3.14's give the stack it used, which differs from one PC to another).
pub fn json_loads(text: &str) -> Result<Value, ListError> {
    match pyjson::loads(text) {
        Ok(v) => Ok(v),
        Err(e) if e.words == "Nested too deep" => match collapse_deep(text) {
            Some(shallow) => pyjson::loads(&shallow).map_err(|e| python_words(&shallow, &e)),
            None => {
                let kind = if text.as_bytes().get(e.at) == Some(&b'{') { "object" } else { "array" };
                Err(ListError::code(
                    "RecursionError",
                    &format!("maximum recursion depth exceeded while decoding a JSON {kind} from a unicode string"),
                ))
            }
        },
        Err(e) => Err(python_words(text, &e)),
    }
}

/// A JSON error in Python's words, with its line, column and character.
fn python_words(text: &str, e: &pyjson::JsonError) -> ListError {
    // (Python places a trailing comma's error at the comma and a bad \u escape's at its "u"; base's reader at the
    // bracket after the comma and at the backslash)
    let at = if e.words.starts_with("Illegal trailing comma") {
        text.get(..e.at).map_or(e.at, |b| b.trim_end_matches([' ', '\t', '\n', '\r']).len().saturating_sub(1))
    } else if e.words == "Invalid \\uXXXX escape" {
        e.at + 1
    } else {
        e.at
    };
    let before = text.get(..at).unwrap_or(text);
    let pos = before.chars().count();
    let line = before.matches('\n').count() + 1;
    let column = match before.rfind('\n') {
        Some(nl) => before[nl..].chars().count(),
        None => pos + 1,
    };
    ListError::sentence(format!("{}: line {line} column {column} (char {pos})", e.words))
}

/// The end of the JSON string that starts at `i` (its quote), checked as json.loads checks one: escapes \" \\ \/ \b
/// \f \n \r \t and \uXXXX, no control characters.
fn string_end(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    loop {
        match *b.get(j)? {
            b'"' => return Some(j + 1),
            b'\\' => match *b.get(j + 1)? {
                b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => j += 2,
                b'u' if b.get(j + 2..j + 6).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) => j += 6,
                _ => return None,
            },
            c if c < 0x20 => return None,
            _ => j += 1,
        }
    }
}

/// The end of the number or word (true, false, null, NaN, Infinity, -Infinity) that starts at `i`, as json.loads
/// reads one.
fn scalar_end(b: &[u8], i: usize) -> Option<usize> {
    for word in [&b"true"[..], b"false", b"null", b"NaN", b"Infinity", b"-Infinity"] {
        if b[i..].starts_with(word) {
            return Some(i + word.len());
        }
    }
    let digits = |mut j: usize| {
        let from = j;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        (j > from).then_some(j)
    };
    let mut j = i;
    if b.get(j) == Some(&b'-') {
        j += 1;
    }
    j = match b.get(j)? {
        b'0' => j + 1,
        b'1'..=b'9' => digits(j)?,
        _ => return None,
    };
    if b.get(j) == Some(&b'.')
        && let Some(k) = digits(j + 1)
    {
        j = k;
    }
    if matches!(b.get(j), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(b.get(j + 1), Some(b'+' | b'-')));
        if let Some(k) = digits(j + 1 + sign) {
            j = k;
        }
    }
    Some(j)
}

/// The end of the JSON value that starts at `i`, its grammar checked as json.loads checks it, at any depth (its own
/// stack, no recursion); None when it isn't one.
fn value_end(b: &[u8], i: usize) -> Option<usize> {
    #[derive(Clone, Copy)]
    enum Want {
        Value,
        ValueOrClose,
        Key,
        KeyOrClose,
        CommaOrClose,
    }
    let space = |mut j: usize| {
        while matches!(b.get(j), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            j += 1;
        }
        j
    };
    let mut open: Vec<u8> = Vec::new();
    let mut want = Want::Value;
    let mut j = i;
    loop {
        if !matches!(want, Want::Value) || !open.is_empty() {
            j = space(j);
        }
        let c = *b.get(j)?;
        match want {
            Want::Value | Want::ValueOrClose => {
                if matches!(want, Want::ValueOrClose) && c == b']' {
                    open.pop();
                    j += 1;
                } else if c == b'[' {
                    open.push(b'[');
                    j += 1;
                    want = Want::ValueOrClose;
                    continue;
                } else if c == b'{' {
                    open.push(b'{');
                    j += 1;
                    want = Want::KeyOrClose;
                    continue;
                } else if c == b'"' {
                    j = string_end(b, j)?;
                } else {
                    j = scalar_end(b, j)?;
                }
            }
            Want::Key | Want::KeyOrClose => {
                if matches!(want, Want::KeyOrClose) && c == b'}' {
                    open.pop();
                    j += 1;
                } else if c == b'"' {
                    j = space(string_end(b, j)?);
                    if b.get(j) != Some(&b':') {
                        return None;
                    }
                    j += 1;
                    want = Want::Value;
                    continue;
                } else {
                    return None;
                }
            }
            Want::CommaOrClose => match (c, open.last()) {
                (b',', Some(b'[')) => {
                    j += 1;
                    want = Want::Value;
                    continue;
                }
                (b',', Some(_)) => {
                    j += 1;
                    want = Want::Key;
                    continue;
                }
                (b']', Some(b'[')) | (b'}', Some(b'{')) => {
                    open.pop();
                    j += 1;
                }
                _ => return None,
            },
        }
        // (a value just ended)
        if open.is_empty() {
            return Some(j);
        }
        want = Want::CommaOrClose;
    }
}

/// The JSON text with each list or object deeper than DEEPEST written as null, when each is JSON; None when one
/// isn't.
fn collapse_deep(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    let mut i = 0;
    let mut copied = 0;
    while i < b.len() {
        match b[i] {
            b'"' => i = string_end(b, i).unwrap_or(b.len()),
            b'[' | b'{' if depth == DEEPEST => {
                let end = value_end(b, i)?;
                out.push_str(&text[copied..i]);
                out.push_str("null");
                copied = end;
                i = end;
            }
            b'[' | b'{' => {
                depth += 1;
                i += 1;
            }
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            _ => i += 1,
        }
    }
    out.push_str(&text[copied..]);
    Some(out)
}

/// A whole number written in digits of any script (int() of a regular expression's \d+).
pub(crate) fn digits_value(digits: &str) -> u128 {
    digits
        .chars()
        .fold(0u128, |n, c| n.saturating_mul(10).saturating_add(u128::from(base::words::digit_value(c).unwrap_or(0))))
}
