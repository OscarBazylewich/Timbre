//! JSON exactly as the app's Python wrote and read it (json.dumps and json.loads), so 1.7.17 and this app read each
//! other's files, and ids made from JSON text stay the same (an entry id is sha1 of json.dumps(..., sort_keys=True)):
//! - writing: no indent (", " and ": " between items) or an indent of n spaces ("," then a new line), non-ASCII as
//!   \u escapes (ensure_ascii), keys sorted when asked, floats as Python's repr writes them (1e-05, 1e+16, 100.0),
//!   and the words NaN, Infinity and -Infinity, which Python writes and reads back;
//! - reading: what json.loads accepts and nothing else (NaN words, a key given twice keeps its first place and its
//!   last value, an integer of more than 4300 digits refused as Python refuses it).
//!
//! Two differences, both for files no program writes: a lone UTF-16 surrogate in a \u escape becomes U+FFFD (Rust
//! text can't hold one; Python keeps it), and nesting deeper than MAX_DEPTH is refused (Python's limit depends on
//! the stack it has left: between about 990 and 16,913 lists, measured with Python 3.14.7). The app treats both
//! refusals as a damaged file, as 1.7.17 treats a RecursionError.

use std::fmt;

use indexmap::IndexMap;
use serde::de::{self, DeserializeOwned, IntoDeserializer, Visitor};
use serde::ser::{self, Serialize};
use serde::{Deserialize, forward_to_deserialize_any};

/// A JSON object, its keys in the order they came (Python's dict).
pub type Dict = IndexMap<String, Value>;

/// A JSON value as Python holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    /// An integer outside i64, kept as its digits so it is written back unchanged.
    BigInt(String),
    Float(f64),
    Str(String),
    List(Vec<Value>),
    Dict(Dict),
}

/// The deepest nesting read (lists and objects inside each other). No file of the app comes near it; it keeps
/// every step that walks a value (writing, dropping, serde) far inside a thread's stack.
pub const MAX_DEPTH: usize = 512;

/// Python's limit on the digits of an integer read from text (sys.int_info.default_max_str_digits).
pub const MAX_INT_DIGITS: usize = 4300;

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    /// The number, for an integer or a float (a bool is no number here).
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::BigInt(t) => t.parse().ok(),
            Value::Float(x) => Some(*x),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&Vec<Value>> {
        match self {
            Value::List(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_dict(&self) -> Option<&Dict> {
        match self {
            Value::Dict(d) => Some(d),
            _ => None,
        }
    }

    /// An object's value for a key (None for a missing key or a value that isn't an object).
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_dict().and_then(|d| d.get(key))
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}

impl From<i64> for Value {
    fn from(i: i64) -> Value {
        Value::Int(i)
    }
}

impl From<i32> for Value {
    fn from(i: i32) -> Value {
        Value::Int(i.into())
    }
}

impl From<f64> for Value {
    fn from(x: f64) -> Value {
        Value::Float(x)
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::Str(s.to_owned())
    }
}

impl From<String> for Value {
    fn from(s: String) -> Value {
        Value::Str(s)
    }
}

impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Value {
        Value::List(v)
    }
}

impl From<Dict> for Value {
    fn from(d: Dict) -> Value {
        Value::Dict(d)
    }
}

/// Why a text isn't JSON Python would read, or a value can't become JSON: its words and, when reading, where.
#[derive(Clone, Debug, PartialEq)]
pub struct JsonError {
    pub words: String,
    /// The character position (bytes into the text) where reading stopped.
    pub at: usize,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at {})", self.words, self.at)
    }
}

impl std::error::Error for JsonError {}

impl ser::Error for JsonError {
    fn custom<T: fmt::Display>(msg: T) -> JsonError {
        JsonError {
            words: msg.to_string(),
            at: 0,
        }
    }
}

impl de::Error for JsonError {
    fn custom<T: fmt::Display>(msg: T) -> JsonError {
        JsonError {
            words: msg.to_string(),
            at: 0,
        }
    }
}

fn error(words: &str, at: usize) -> JsonError {
    JsonError {
        words: words.to_owned(),
        at,
    }
}

// ---------------------------------------------------------------- writing

/// How json.dumps was called: `indent` None (one line) or Some(n) spaces a level, `sort_keys`, `ensure_ascii`.
/// The separators are Python's defaults: ", " and ": " on one line, "," and ": " with an indent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub indent: Option<usize>,
    pub sort_keys: bool,
    pub ensure_ascii: bool,
}

impl Style {
    /// json.dumps(x): one line, \u escapes, keys in their order.
    pub const COMPACT: Style = Style {
        indent: None,
        sort_keys: false,
        ensure_ascii: true,
    };

    /// json.dumps(x, indent=n).
    pub const fn indent(n: usize) -> Style {
        Style {
            indent: Some(n),
            sort_keys: false,
            ensure_ascii: true,
        }
    }
}

impl Default for Style {
    fn default() -> Style {
        Style::COMPACT
    }
}

/// The text json.dumps writes for a value.
pub fn dumps(value: &Value, style: &Style) -> String {
    let mut out = String::new();
    write_value(&mut out, value, style, 0);
    out
}

fn new_line(out: &mut String, style: &Style, level: usize) {
    if let Some(n) = style.indent {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', n * level));
    }
}

fn write_value(out: &mut String, value: &Value, style: &Style, level: usize) {
    let between = if style.indent.is_some() { "," } else { ", " };
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::BigInt(t) => out.push_str(t),
        Value::Float(x) => out.push_str(&float_json(*x)),
        Value::Str(s) => write_str(out, s, style.ensure_ascii),
        Value::List(items) if items.is_empty() => out.push_str("[]"),
        Value::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(between);
                }
                new_line(out, style, level + 1);
                write_value(out, item, style, level + 1);
            }
            new_line(out, style, level);
            out.push(']');
        }
        Value::Dict(d) if d.is_empty() => out.push_str("{}"),
        Value::Dict(d) => {
            let mut entries: Vec<(&String, &Value)> = d.iter().collect();
            if style.sort_keys {
                entries.sort_by(|a, b| a.0.cmp(b.0));
            }
            out.push('{');
            for (i, (k, v)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push_str(between);
                }
                new_line(out, style, level + 1);
                write_str(out, k, style.ensure_ascii);
                out.push_str(": ");
                write_value(out, v, style, level + 1);
            }
            new_line(out, style, level);
            out.push('}');
        }
    }
}

/// A float as json.dumps writes it: Python's repr, or the words NaN, Infinity, -Infinity.
pub fn float_json(x: f64) -> String {
    if x.is_nan() {
        "NaN".to_owned()
    } else if x.is_infinite() {
        if x > 0.0 {
            "Infinity".to_owned()
        } else {
            "-Infinity".to_owned()
        }
    } else {
        float_repr(x)
    }
}

/// Python's repr of a finite float: the shortest digits that read back as the same number (of two such texts
/// equally near the number, the one ending in an even digit), written plainly when its point falls within 16 digits
/// (100.0, 0.0001) and with an exponent of at least two digits otherwise (1e-05, 1e+16, 1.5e+300).
pub fn float_repr(x: f64) -> String {
    // Rust's {:e} gives the shortest digits ("1.2345e-5", "1e16", "-0e0"), but where two texts of that length are
    // equally near the number it takes the upper one: 9165660643460.0625 gave ...063 where Python writes ...062, so
    // History's fingerprint or autoset's analysis key over such a float changed. The number rounded exactly to that
    // many digits ({:.Ne}: halves to the even digit) is Python's text whenever it still reads back as the number.
    let shortest = format!("{x:e}");
    let length = shortest
        .split('e')
        .next()
        .map_or(1, |m| m.chars().filter(char::is_ascii_digit).count());
    let exact = format!("{x:.*e}", length.saturating_sub(1));
    let sci = if exact != shortest
        && exact
            .parse::<f64>()
            .is_ok_and(|e| e.to_bits() == x.to_bits())
    {
        exact
    } else {
        shortest
    };
    let (sign, rest) = match sci.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", sci.as_str()),
    };
    let (mantissa, exp) = rest.split_once('e').unwrap_or((rest, "0"));
    let mut digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    let exp: i32 = exp.parse().unwrap_or(0);
    let point = exp + 1; // (where the decimal point goes, counted from the first digit)
    let n = digits.len() as i32;
    if point <= -4 || point > 16 {
        let mut out = format!("{sign}{}", &digits[..1]);
        if n > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        let e = point - 1;
        out.push_str(&format!("e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs()));
        out
    } else if point <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat((-point) as usize))
    } else if point >= n {
        format!("{sign}{digits}{}.0", "0".repeat((point - n) as usize))
    } else {
        format!(
            "{sign}{}.{}",
            &digits[..point as usize],
            &digits[point as usize..]
        )
    }
}

fn write_str(out: &mut String, s: &str, ensure_ascii: bool) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            // (ensure_ascii escapes everything outside " " to "~", DEL included)
            c if ensure_ascii && (c as u32) > 0x7E => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---------------------------------------------------------------- reading

/// The value of a JSON text, as json.loads reads it.
pub fn loads(text: &str) -> Result<Value, JsonError> {
    if text.starts_with('\u{FEFF}') {
        return Err(error("Unexpected UTF-8 BOM (decode using utf-8-sig)", 0));
    }
    let mut p = Reader {
        s: text,
        b: text.as_bytes(),
        i: 0,
    };
    p.space();
    let v = p.value()?;
    p.space();
    if p.i != p.b.len() {
        return Err(error("Extra data", p.i));
    }
    Ok(v)
}

struct Reader<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
}

enum Open {
    List(Vec<Value>),
    /// An object, and the key whose value is being read.
    Dict(Dict, String),
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn word(&mut self, w: &str) -> bool {
        if self.b[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            true
        } else {
            false
        }
    }

    /// One whole value, lists and objects read with a stack of their own (no recursion, so no depth can overflow
    /// the thread's stack).
    fn value(&mut self) -> Result<Value, JsonError> {
        let mut open: Vec<Open> = Vec::new();
        loop {
            let mut v = match self.peek() {
                Some(c @ (b'[' | b'{')) => {
                    if open.len() + 1 > MAX_DEPTH {
                        return Err(error("Nested too deep", self.i));
                    }
                    self.i += 1;
                    self.space();
                    if c == b'[' && self.peek() == Some(b']') {
                        self.i += 1;
                        Value::List(Vec::new())
                    } else if c == b'{' && self.peek() == Some(b'}') {
                        self.i += 1;
                        Value::Dict(Dict::new())
                    } else {
                        open.push(if c == b'[' {
                            Open::List(Vec::new())
                        } else {
                            Open::Dict(Dict::new(), self.key()?)
                        });
                        continue;
                    }
                }
                _ => self.scalar()?,
            };
            // the value goes into the list or object around it; a closing bracket finishes that one in turn
            loop {
                match open.last_mut() {
                    None => return Ok(v),
                    Some(Open::List(items)) => {
                        items.push(v);
                        self.space();
                        match self.peek() {
                            Some(b',') => {
                                self.i += 1;
                                self.space();
                                if self.peek() == Some(b']') {
                                    return Err(error(
                                        "Illegal trailing comma before end of array",
                                        self.i,
                                    ));
                                }
                                break;
                            }
                            Some(b']') => {
                                self.i += 1;
                                let Some(Open::List(items)) = open.pop() else {
                                    unreachable!()
                                };
                                v = Value::List(items);
                            }
                            _ => return Err(error("Expecting ',' delimiter", self.i)),
                        }
                    }
                    Some(Open::Dict(d, key)) => {
                        d.insert(std::mem::take(key), v);
                        self.space();
                        match self.peek() {
                            Some(b',') => {
                                self.i += 1;
                                self.space();
                                if self.peek() == Some(b'}') {
                                    return Err(error(
                                        "Illegal trailing comma before end of object",
                                        self.i,
                                    ));
                                }
                                let next = self.key()?;
                                if let Some(Open::Dict(_, key)) = open.last_mut() {
                                    *key = next;
                                }
                                break;
                            }
                            Some(b'}') => {
                                self.i += 1;
                                let Some(Open::Dict(d, _)) = open.pop() else {
                                    unreachable!()
                                };
                                v = Value::Dict(d);
                            }
                            _ => return Err(error("Expecting ',' delimiter", self.i)),
                        }
                    }
                }
            }
        }
    }

    /// An object's key and its ':' (at the key's '"').
    fn key(&mut self) -> Result<String, JsonError> {
        if self.peek() != Some(b'"') {
            return Err(error(
                "Expecting property name enclosed in double quotes",
                self.i,
            ));
        }
        let k = self.string()?;
        self.space();
        if self.peek() != Some(b':') {
            return Err(error("Expecting ':' delimiter", self.i));
        }
        self.i += 1;
        self.space();
        Ok(k)
    }

    fn scalar(&mut self) -> Result<Value, JsonError> {
        let at = self.i;
        match self.peek() {
            Some(b'"') => return self.string().map(Value::Str),
            Some(b'n') if self.word("null") => return Ok(Value::Null),
            Some(b't') if self.word("true") => return Ok(Value::Bool(true)),
            Some(b'f') if self.word("false") => return Ok(Value::Bool(false)),
            Some(b'N') if self.word("NaN") => return Ok(Value::Float(f64::NAN)),
            Some(b'I') if self.word("Infinity") => return Ok(Value::Float(f64::INFINITY)),
            Some(b'-') if self.word("-Infinity") => return Ok(Value::Float(f64::NEG_INFINITY)),
            Some(b'-' | b'0'..=b'9') => {}
            _ => return Err(error("Expecting value", at)),
        }
        self.number(at)
    }

    /// A number as Python's scanner reads one (ASCII digits only; "1." and "1e" end before the point or the e).
    fn number(&mut self, at: usize) -> Result<Value, JsonError> {
        let b = self.b;
        let digit = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_digit());
        let mut i = at;
        if b[i] == b'-' {
            i += 1;
        }
        match b.get(i) {
            Some(b'1'..=b'9') => {
                while digit(i) {
                    i += 1;
                }
            }
            Some(b'0') => i += 1,
            _ => return Err(error("Expecting value", at)),
        }
        let mut is_float = false;
        if b.get(i) == Some(&b'.') && digit(i + 1) {
            is_float = true;
            i += 2;
            while digit(i) {
                i += 1;
            }
        }
        // (an exponent only when a character follows the e; back to before it when no digit came)
        if i + 1 < b.len() && matches!(b[i], b'e' | b'E') {
            let e_start = i;
            i += 1;
            if matches!(b.get(i), Some(b'-' | b'+')) {
                i += 1;
            }
            while digit(i) {
                i += 1;
            }
            if b[i - 1].is_ascii_digit() {
                is_float = true;
            } else {
                i = e_start;
            }
        }
        let text = &self.s[at..i];
        self.i = i;
        if is_float {
            return Ok(Value::Float(text.parse().unwrap_or(f64::NAN)));
        }
        if text.trim_start_matches('-').len() > MAX_INT_DIGITS {
            return Err(error(
                "Exceeds the limit (4300 digits) for integer string conversion",
                at,
            ));
        }
        Ok(match text.parse::<i64>() {
            Ok(n) => Value::Int(n),
            Err(_) => Value::BigInt(text.to_owned()),
        })
    }

    fn hex4(&self, at: usize) -> Option<u32> {
        let t = self.b.get(at..at + 4)?;
        if !t.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        u32::from_str_radix(std::str::from_utf8(t).ok()?, 16).ok()
    }

    /// A string, at its opening '"'. Control characters inside are refused, as Python's strict reading does.
    fn string(&mut self) -> Result<String, JsonError> {
        let start = self.i;
        self.i += 1;
        let mut out = String::new();
        loop {
            let run = self.i;
            while let Some(c) = self.peek() {
                if c == b'"' || c == b'\\' || c < 0x20 {
                    break;
                }
                self.i += 1;
            }
            // (the run stops only at ASCII bytes, so it is whole characters)
            out.push_str(&self.s[run..self.i]);
            match self.peek() {
                None => return Err(error("Unterminated string starting at", start)),
                Some(b'"') => {
                    self.i += 1;
                    return Ok(out);
                }
                Some(b'\\') => {}
                Some(_) => return Err(error("Invalid control character at", self.i)),
            }
            let esc = self.i;
            let Some(kind) = self.b.get(self.i + 1).copied() else {
                return Err(error("Unterminated string starting at", start));
            };
            self.i += 2;
            match kind {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{8}'),
                b'f' => out.push('\u{c}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    let Some(unit) = self.hex4(self.i) else {
                        return Err(error("Invalid \\uXXXX escape", esc));
                    };
                    self.i += 4;
                    let mut code = unit;
                    let pair = self.b.get(self.i..self.i + 2) == Some(b"\\u");
                    if (0xD800..=0xDBFF).contains(&unit)
                        && pair
                        && let Some(low) = self
                            .hex4(self.i + 2)
                            .filter(|l| (0xDC00..=0xDFFF).contains(l))
                    {
                        code = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                        self.i += 6;
                    }
                    out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                }
                _ => return Err(error("Invalid \\escape", esc)),
            }
        }
    }
}

// ---------------------------------------------------------------- serde: typed values to and from Value

/// Any value serde can write, as a Value (floats keep NaN and the infinities, which serde_json can't hold).
pub fn to_value<T: Serialize + ?Sized>(t: &T) -> Result<Value, JsonError> {
    t.serialize(ToValue)
}

/// A typed value from a Value.
pub fn from_value<T: DeserializeOwned>(v: Value) -> Result<T, JsonError> {
    T::deserialize(v)
}

/// json.dumps of any value serde can write.
pub fn to_string<T: Serialize + ?Sized>(t: &T, style: &Style) -> Result<String, JsonError> {
    Ok(dumps(&to_value(t)?, style))
}

/// A typed value from JSON text, as json.loads reads it (NaN words included).
pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T, JsonError> {
    from_value(loads(text)?)
}

impl Serialize for Value {
    fn serialize<S: ser::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Value::Null => s.serialize_unit(),
            Value::Bool(b) => s.serialize_bool(*b),
            Value::Int(i) => s.serialize_i64(*i),
            Value::BigInt(t) => match t.parse::<i128>() {
                Ok(n) => s.serialize_i128(n),
                Err(_) => s.serialize_f64(t.parse().unwrap_or(f64::NAN)),
            },
            Value::Float(x) => s.serialize_f64(*x),
            Value::Str(t) => s.serialize_str(t),
            Value::List(items) => items.serialize(s),
            Value::Dict(d) => {
                use ser::SerializeMap;
                let mut m = s.serialize_map(Some(d.len()))?;
                for (k, v) in d {
                    m.serialize_entry(k, v)?;
                }
                m.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: de::Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Value;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("any JSON value")
            }
            fn visit_unit<E>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_none<E>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_some<D2: de::Deserializer<'de>>(self, d: D2) -> Result<Value, D2::Error> {
                Value::deserialize(d)
            }
            fn visit_bool<E>(self, b: bool) -> Result<Value, E> {
                Ok(Value::Bool(b))
            }
            fn visit_i64<E>(self, i: i64) -> Result<Value, E> {
                Ok(Value::Int(i))
            }
            fn visit_u64<E>(self, u: u64) -> Result<Value, E> {
                Ok(i64::try_from(u)
                    .map(Value::Int)
                    .unwrap_or_else(|_| Value::BigInt(u.to_string())))
            }
            fn visit_i128<E>(self, i: i128) -> Result<Value, E> {
                Ok(i64::try_from(i)
                    .map(Value::Int)
                    .unwrap_or_else(|_| Value::BigInt(i.to_string())))
            }
            fn visit_u128<E>(self, u: u128) -> Result<Value, E> {
                Ok(i64::try_from(u)
                    .map(Value::Int)
                    .unwrap_or_else(|_| Value::BigInt(u.to_string())))
            }
            fn visit_f64<E>(self, x: f64) -> Result<Value, E> {
                Ok(Value::Float(x))
            }
            fn visit_str<E>(self, s: &str) -> Result<Value, E> {
                Ok(Value::Str(s.to_owned()))
            }
            fn visit_string<E>(self, s: String) -> Result<Value, E> {
                Ok(Value::Str(s))
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
                let mut items = Vec::new();
                while let Some(v) = seq.next_element()? {
                    items.push(v);
                }
                Ok(Value::List(items))
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
                let mut d = Dict::new();
                while let Some((k, v)) = map.next_entry::<String, Value>()? {
                    d.insert(k, v);
                }
                Ok(Value::Dict(d))
            }
        }
        d.deserialize_any(V)
    }
}

impl From<serde_json::Value> for Value {
    fn from(v: serde_json::Value) -> Value {
        match v {
            serde_json::Value::Null => Value::Null,
            serde_json::Value::Bool(b) => Value::Bool(b),
            serde_json::Value::Number(n) => match (n.as_i64(), n.as_u64()) {
                (Some(i), _) => Value::Int(i),
                (None, Some(u)) => Value::BigInt(u.to_string()),
                _ => Value::Float(n.as_f64().unwrap_or(f64::NAN)),
            },
            serde_json::Value::String(s) => Value::Str(s),
            serde_json::Value::Array(a) => Value::List(a.into_iter().map(Value::from).collect()),
            serde_json::Value::Object(o) => {
                Value::Dict(o.into_iter().map(|(k, v)| (k, Value::from(v))).collect())
            }
        }
    }
}

/// The serializer behind to_value.
struct ToValue;

struct SeqOut(Vec<Value>);
struct VariantSeqOut(&'static str, Vec<Value>);
struct MapOut(Dict, Option<String>);
struct VariantMapOut(&'static str, Dict);

fn variant(name: &'static str, v: Value) -> Value {
    let mut d = Dict::new();
    d.insert(name.to_owned(), v);
    Value::Dict(d)
}

impl ser::Serializer for ToValue {
    type Ok = Value;
    type Error = JsonError;
    type SerializeSeq = SeqOut;
    type SerializeTuple = SeqOut;
    type SerializeTupleStruct = SeqOut;
    type SerializeTupleVariant = VariantSeqOut;
    type SerializeMap = MapOut;
    type SerializeStruct = MapOut;
    type SerializeStructVariant = VariantMapOut;

    fn serialize_bool(self, v: bool) -> Result<Value, JsonError> {
        Ok(Value::Bool(v))
    }
    fn serialize_i8(self, v: i8) -> Result<Value, JsonError> {
        Ok(Value::Int(v.into()))
    }
    fn serialize_i16(self, v: i16) -> Result<Value, JsonError> {
        Ok(Value::Int(v.into()))
    }
    fn serialize_i32(self, v: i32) -> Result<Value, JsonError> {
        Ok(Value::Int(v.into()))
    }
    fn serialize_i64(self, v: i64) -> Result<Value, JsonError> {
        Ok(Value::Int(v))
    }
    fn serialize_i128(self, v: i128) -> Result<Value, JsonError> {
        Ok(i64::try_from(v)
            .map(Value::Int)
            .unwrap_or_else(|_| Value::BigInt(v.to_string())))
    }
    fn serialize_u8(self, v: u8) -> Result<Value, JsonError> {
        Ok(Value::Int(v.into()))
    }
    fn serialize_u16(self, v: u16) -> Result<Value, JsonError> {
        Ok(Value::Int(v.into()))
    }
    fn serialize_u32(self, v: u32) -> Result<Value, JsonError> {
        Ok(Value::Int(v.into()))
    }
    fn serialize_u64(self, v: u64) -> Result<Value, JsonError> {
        Ok(i64::try_from(v)
            .map(Value::Int)
            .unwrap_or_else(|_| Value::BigInt(v.to_string())))
    }
    fn serialize_u128(self, v: u128) -> Result<Value, JsonError> {
        Ok(i64::try_from(v)
            .map(Value::Int)
            .unwrap_or_else(|_| Value::BigInt(v.to_string())))
    }
    fn serialize_f32(self, v: f32) -> Result<Value, JsonError> {
        Ok(Value::Float(v.into()))
    }
    fn serialize_f64(self, v: f64) -> Result<Value, JsonError> {
        Ok(Value::Float(v))
    }
    fn serialize_char(self, v: char) -> Result<Value, JsonError> {
        Ok(Value::Str(v.to_string()))
    }
    fn serialize_str(self, v: &str) -> Result<Value, JsonError> {
        Ok(Value::Str(v.to_owned()))
    }
    fn serialize_bytes(self, v: &[u8]) -> Result<Value, JsonError> {
        Ok(Value::List(
            v.iter().map(|b| Value::Int((*b).into())).collect(),
        ))
    }
    fn serialize_none(self) -> Result<Value, JsonError> {
        Ok(Value::Null)
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Result<Value, JsonError> {
        v.serialize(self)
    }
    fn serialize_unit(self) -> Result<Value, JsonError> {
        Ok(Value::Null)
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<Value, JsonError> {
        Ok(Value::Null)
    }
    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
    ) -> Result<Value, JsonError> {
        Ok(Value::Str(name.to_owned()))
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        v: &T,
    ) -> Result<Value, JsonError> {
        v.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        v: &T,
    ) -> Result<Value, JsonError> {
        Ok(variant(name, v.serialize(ToValue)?))
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<SeqOut, JsonError> {
        Ok(SeqOut(Vec::with_capacity(len.unwrap_or(0))))
    }
    fn serialize_tuple(self, len: usize) -> Result<SeqOut, JsonError> {
        Ok(SeqOut(Vec::with_capacity(len)))
    }
    fn serialize_tuple_struct(self, _: &'static str, len: usize) -> Result<SeqOut, JsonError> {
        Ok(SeqOut(Vec::with_capacity(len)))
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        len: usize,
    ) -> Result<VariantSeqOut, JsonError> {
        Ok(VariantSeqOut(name, Vec::with_capacity(len)))
    }
    fn serialize_map(self, _: Option<usize>) -> Result<MapOut, JsonError> {
        Ok(MapOut(Dict::new(), None))
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<MapOut, JsonError> {
        Ok(MapOut(Dict::new(), None))
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        _: usize,
    ) -> Result<VariantMapOut, JsonError> {
        Ok(VariantMapOut(name, Dict::new()))
    }
}

impl ser::SerializeSeq for SeqOut {
    type Ok = Value;
    type Error = JsonError;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), JsonError> {
        self.0.push(v.serialize(ToValue)?);
        Ok(())
    }
    fn end(self) -> Result<Value, JsonError> {
        Ok(Value::List(self.0))
    }
}

impl ser::SerializeTuple for SeqOut {
    type Ok = Value;
    type Error = JsonError;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), JsonError> {
        ser::SerializeSeq::serialize_element(self, v)
    }
    fn end(self) -> Result<Value, JsonError> {
        ser::SerializeSeq::end(self)
    }
}

impl ser::SerializeTupleStruct for SeqOut {
    type Ok = Value;
    type Error = JsonError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), JsonError> {
        ser::SerializeSeq::serialize_element(self, v)
    }
    fn end(self) -> Result<Value, JsonError> {
        ser::SerializeSeq::end(self)
    }
}

impl ser::SerializeTupleVariant for VariantSeqOut {
    type Ok = Value;
    type Error = JsonError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), JsonError> {
        self.1.push(v.serialize(ToValue)?);
        Ok(())
    }
    fn end(self) -> Result<Value, JsonError> {
        Ok(variant(self.0, Value::List(self.1)))
    }
}

impl ser::SerializeMap for MapOut {
    type Ok = Value;
    type Error = JsonError;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, k: &T) -> Result<(), JsonError> {
        self.1 = Some(k.serialize(KeyOut)?);
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), JsonError> {
        let k = self
            .1
            .take()
            .ok_or_else(|| error("a value without its key", 0))?;
        self.0.insert(k, v.serialize(ToValue)?);
        Ok(())
    }
    fn end(self) -> Result<Value, JsonError> {
        Ok(Value::Dict(self.0))
    }
}

impl ser::SerializeStruct for MapOut {
    type Ok = Value;
    type Error = JsonError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        k: &'static str,
        v: &T,
    ) -> Result<(), JsonError> {
        self.0.insert(k.to_owned(), v.serialize(ToValue)?);
        Ok(())
    }
    fn end(self) -> Result<Value, JsonError> {
        Ok(Value::Dict(self.0))
    }
}

impl ser::SerializeStructVariant for VariantMapOut {
    type Ok = Value;
    type Error = JsonError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        k: &'static str,
        v: &T,
    ) -> Result<(), JsonError> {
        self.1.insert(k.to_owned(), v.serialize(ToValue)?);
        Ok(())
    }
    fn end(self) -> Result<Value, JsonError> {
        Ok(variant(self.0, Value::Dict(self.1)))
    }
}

/// A map's key as text, as json.dumps makes keys: text as it is, numbers and the words true, false, null.
struct KeyOut;

fn key_refused() -> JsonError {
    error("keys must be text, numbers, true, false or null", 0)
}

impl ser::Serializer for KeyOut {
    type Ok = String;
    type Error = JsonError;
    type SerializeSeq = ser::Impossible<String, JsonError>;
    type SerializeTuple = ser::Impossible<String, JsonError>;
    type SerializeTupleStruct = ser::Impossible<String, JsonError>;
    type SerializeTupleVariant = ser::Impossible<String, JsonError>;
    type SerializeMap = ser::Impossible<String, JsonError>;
    type SerializeStruct = ser::Impossible<String, JsonError>;
    type SerializeStructVariant = ser::Impossible<String, JsonError>;

    fn serialize_bool(self, v: bool) -> Result<String, JsonError> {
        Ok(if v { "true" } else { "false" }.to_owned())
    }
    fn serialize_i8(self, v: i8) -> Result<String, JsonError> {
        Ok(v.to_string())
    }
    fn serialize_i16(self, v: i16) -> Result<String, JsonError> {
        Ok(v.to_string())
    }
    fn serialize_i32(self, v: i32) -> Result<String, JsonError> {
        Ok(v.to_string())
    }
    fn serialize_i64(self, v: i64) -> Result<String, JsonError> {
        Ok(v.to_string())
    }
    fn serialize_u8(self, v: u8) -> Result<String, JsonError> {
        Ok(v.to_string())
    }
    fn serialize_u16(self, v: u16) -> Result<String, JsonError> {
        Ok(v.to_string())
    }
    fn serialize_u32(self, v: u32) -> Result<String, JsonError> {
        Ok(v.to_string())
    }
    fn serialize_u64(self, v: u64) -> Result<String, JsonError> {
        Ok(v.to_string())
    }
    fn serialize_f32(self, v: f32) -> Result<String, JsonError> {
        Ok(float_json(v.into()))
    }
    fn serialize_f64(self, v: f64) -> Result<String, JsonError> {
        Ok(float_json(v))
    }
    fn serialize_char(self, v: char) -> Result<String, JsonError> {
        Ok(v.to_string())
    }
    fn serialize_str(self, v: &str) -> Result<String, JsonError> {
        Ok(v.to_owned())
    }
    fn serialize_bytes(self, _: &[u8]) -> Result<String, JsonError> {
        Err(key_refused())
    }
    fn serialize_none(self) -> Result<String, JsonError> {
        Ok("null".to_owned())
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Result<String, JsonError> {
        v.serialize(self)
    }
    fn serialize_unit(self) -> Result<String, JsonError> {
        Ok("null".to_owned())
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<String, JsonError> {
        Ok("null".to_owned())
    }
    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
    ) -> Result<String, JsonError> {
        Ok(name.to_owned())
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        v: &T,
    ) -> Result<String, JsonError> {
        v.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<String, JsonError> {
        Err(key_refused())
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, JsonError> {
        Err(key_refused())
    }
    fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, JsonError> {
        Err(key_refused())
    }
    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, JsonError> {
        Err(key_refused())
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, JsonError> {
        Err(key_refused())
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, JsonError> {
        Err(key_refused())
    }
    fn serialize_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStruct, JsonError> {
        Err(key_refused())
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, JsonError> {
        Err(key_refused())
    }
}

/// A Value read as a typed value (from_value).
impl<'de> de::Deserializer<'de> for Value {
    type Error = JsonError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, JsonError> {
        match self {
            Value::Null => visitor.visit_unit(),
            Value::Bool(b) => visitor.visit_bool(b),
            Value::Int(i) => visitor.visit_i64(i),
            Value::BigInt(t) => match (t.parse::<u64>(), t.parse::<i128>()) {
                (Ok(u), _) => visitor.visit_u64(u),
                (_, Ok(i)) => visitor.visit_i128(i),
                _ => visitor.visit_f64(t.parse().unwrap_or(f64::NAN)),
            },
            Value::Float(x) => visitor.visit_f64(x),
            Value::Str(s) => visitor.visit_string(s),
            Value::List(items) => visitor.visit_seq(SeqIn(items.into_iter())),
            Value::Dict(d) => visitor.visit_map(MapIn(d.into_iter(), None)),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, JsonError> {
        match self {
            Value::Null => visitor.visit_none(),
            other => visitor.visit_some(other),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, JsonError> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, JsonError> {
        match self {
            Value::Str(name) => visitor.visit_enum(EnumIn(name, None)),
            Value::Dict(d) if d.len() == 1 => {
                let (name, value) = d.into_iter().next().unwrap_or_default();
                visitor.visit_enum(EnumIn(name, Some(value)))
            }
            _ => Err(error("an enum is a text or an object with one key", 0)),
        }
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit unit_struct seq tuple
        tuple_struct map struct identifier ignored_any
    }
}

struct SeqIn(std::vec::IntoIter<Value>);

impl<'de> de::SeqAccess<'de> for SeqIn {
    type Error = JsonError;
    fn next_element_seed<T: de::DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, JsonError> {
        self.0.next().map(|v| seed.deserialize(v)).transpose()
    }
    fn size_hint(&self) -> Option<usize> {
        Some(self.0.len())
    }
}

struct MapIn(indexmap::map::IntoIter<String, Value>, Option<Value>);

impl<'de> de::MapAccess<'de> for MapIn {
    type Error = JsonError;
    fn next_key_seed<K: de::DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, JsonError> {
        match self.0.next() {
            Some((k, v)) => {
                self.1 = Some(v);
                seed.deserialize(k.into_deserializer()).map(Some)
            }
            None => Ok(None),
        }
    }
    fn next_value_seed<V: de::DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> Result<V::Value, JsonError> {
        seed.deserialize(self.1.take().unwrap_or_default())
    }
}

struct EnumIn(String, Option<Value>);

impl<'de> de::EnumAccess<'de> for EnumIn {
    type Error = JsonError;
    type Variant = VariantIn;
    fn variant_seed<V: de::DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> Result<(V::Value, VariantIn), JsonError> {
        let name: de::value::StringDeserializer<JsonError> = self.0.into_deserializer();
        Ok((seed.deserialize(name)?, VariantIn(self.1)))
    }
}

struct VariantIn(Option<Value>);

impl<'de> de::VariantAccess<'de> for VariantIn {
    type Error = JsonError;
    fn unit_variant(self) -> Result<(), JsonError> {
        match self.0 {
            None | Some(Value::Null) => Ok(()),
            Some(_) => Err(error("a variant without a value was given one", 0)),
        }
    }
    fn newtype_variant_seed<T: de::DeserializeSeed<'de>>(
        self,
        seed: T,
    ) -> Result<T::Value, JsonError> {
        seed.deserialize(self.0.unwrap_or_default())
    }
    fn tuple_variant<V: Visitor<'de>>(self, _: usize, visitor: V) -> Result<V::Value, JsonError> {
        de::Deserializer::deserialize_any(self.0.unwrap_or_default(), visitor)
    }
    fn struct_variant<V: Visitor<'de>>(
        self,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, JsonError> {
        de::Deserializer::deserialize_any(self.0.unwrap_or_default(), visitor)
    }
}
