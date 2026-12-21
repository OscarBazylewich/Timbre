//! The registry as the app reads it, and its few writes (Start with Windows' Run value, EQ Switcher's taken off):
//! `Registry` is what the rest of the app asks; `Windows` is the real one, `StandIn` keeps keys in memory for tests.
//!
//! Values come as 1.7.17's Python got them from winreg (CPython's PC\winreg.c, Reg2Py), so every reading of the app's
//! goes on as before: a text (REG_SZ and REG_EXPAND_SZ, up to its first NUL, the variables in it left as they are), a
//! whole number (REG_DWORD, REG_QWORD), a list of texts (REG_MULTI_SZ) or bytes (any other kind; an empty one is
//! None). Where the app took str() of a value, or its truth, `Value::py_str` and `Value::truthy` say what Python did.
//!
//! The real registry is only written where nothing could reach the copy you run: never while the tests' guard is on,
//! never from a build made for working on the app (win::real_allowed); such a write is refused before Windows is asked.

use std::collections::BTreeMap;
use std::io;
use std::sync::Mutex;

use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

/// The two parts of the registry the app reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hive {
    LocalMachine,
    CurrentUser,
}

impl Hive {
    pub fn name(self) -> &'static str {
        match self {
            Hive::LocalMachine => "HKLM",
            Hive::CurrentUser => "HKCU",
        }
    }

    fn key(self) -> &'static Key {
        match self {
            Hive::LocalMachine => LOCAL_MACHINE,
            Hive::CurrentUser => CURRENT_USER,
        }
    }
}

/// The kinds of value Windows keeps (the ones the app tells apart).
pub const REG_NONE: u32 = 0;
pub const REG_SZ: u32 = 1;
pub const REG_EXPAND_SZ: u32 = 2;
pub const REG_BINARY: u32 = 3;
pub const REG_DWORD: u32 = 4;
pub const REG_MULTI_SZ: u32 = 7;
pub const REG_QWORD: u32 = 11;

/// A value as winreg gave it to 1.7.17.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// REG_SZ or REG_EXPAND_SZ (a str).
    Text(String),
    /// REG_DWORD or REG_QWORD (an int).
    Int(u64),
    /// REG_MULTI_SZ (a list of str).
    List(Vec<String>),
    /// Any other kind with data (bytes).
    Bytes(Vec<u8>),
    /// Any other kind without data (None).
    Nothing,
}

impl Value {
    /// The value winreg makes of a kind and its bytes (Reg2Py).
    pub fn from_raw(kind: u32, data: &[u8]) -> Value {
        let units = || data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<u16>>();
        match kind {
            REG_DWORD | REG_QWORD => {
                let width = if kind == REG_DWORD { 4 } else { 8 };
                let mut bytes = [0u8; 8];
                for (b, d) in bytes.iter_mut().zip(data.iter().take(width)) {
                    *b = *d;
                }
                Value::Int(u64::from_le_bytes(bytes))
            }
            REG_SZ | REG_EXPAND_SZ => {
                let u = units();
                let end = u.iter().position(|&c| c == 0).unwrap_or(u.len());
                Value::Text(String::from_utf16_lossy(&u[..end]))
            }
            REG_MULTI_SZ => {
                let mut u = units();
                // (one NUL at the end closes the last text; each other NUL ends one, an empty text too)
                if u.last() == Some(&0) {
                    u.pop();
                }
                if u.is_empty() {
                    return Value::List(Vec::new());
                }
                let mut parts: Vec<String> = u.split(|&c| c == 0).map(String::from_utf16_lossy).collect();
                if u.last() == Some(&0) {
                    parts.pop();
                }
                Value::List(parts)
            }
            _ if data.is_empty() => Value::Nothing,
            _ => Value::Bytes(data.to_vec()),
        }
    }

    /// The value as Python's str() wrote it ("5", "b'ab'", "['a', 'b']", "None").
    pub fn py_str(&self) -> String {
        match self {
            Value::Text(t) => t.clone(),
            Value::Int(n) => n.to_string(),
            Value::List(items) => {
                format!("[{}]", items.iter().map(|s| base::words::repr(s)).collect::<Vec<_>>().join(", "))
            }
            Value::Bytes(b) => bytes_repr(b),
            Value::Nothing => "None".to_owned(),
        }
    }

    /// The value's truth in Python: an empty text, list or bytes, 0 and None are false.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Text(t) => !t.is_empty(),
            Value::Int(n) => *n != 0,
            Value::List(items) => !items.is_empty(),
            Value::Bytes(b) => !b.is_empty(),
            Value::Nothing => false,
        }
    }

    /// The text of a REG_SZ or REG_EXPAND_SZ value (where 1.7.17 took only a str).
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(t) => Some(t),
            _ => None,
        }
    }

    /// The number of a REG_DWORD or REG_QWORD value (where 1.7.17 took only an int).
    pub fn int(&self) -> Option<u64> {
        match self {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }
}

/// Python's repr() of bytes: b'…' (b"…" when it holds a ' and no "), each byte that isn't printable ASCII as \xhh.
pub fn bytes_repr(b: &[u8]) -> String {
    let quote = if b.contains(&b'\'') && !b.contains(&b'"') { '"' } else { '\'' };
    let mut out = format!("b{quote}");
    for &c in b {
        match c {
            b'\\' => out.push_str("\\\\"),
            b'\t' => out.push_str("\\t"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            _ if c == quote as u8 => {
                out.push('\\');
                out.push(quote);
            }
            0x20..=0x7e => out.push(c as char),
            _ => out.push_str(&format!("\\x{c:02x}")),
        }
    }
    out.push(quote);
    out
}

/// Where the app reads the registry, and writes its few values.
pub trait Registry: Send + Sync {
    /// A value as winreg gives it; None when its key or the value isn't there (or can't be read).
    fn value(&self, hive: Hive, key: &str, name: &str) -> Option<Value>;
    /// The names of a key's subkeys, in Windows' order; None when the key can't be opened.
    fn subkeys(&self, hive: Hive, key: &str) -> Option<Vec<String>>;
    /// Whether the key can be opened for reading.
    fn has_key(&self, hive: Hive, key: &str) -> bool;
    /// A text value (REG_SZ) set in a key that is there.
    fn set_text(&self, hive: Hive, key: &str, name: &str, text: &str) -> io::Result<()>;
    /// A value deleted; one that isn't there is no error (1.7.17 let FileNotFoundError pass).
    fn delete_value(&self, hive: Hive, key: &str, name: &str) -> io::Result<()>;
}

/// The words of a registry error as Python's OSError said them ("[WinError 5] Access is denied"), or the error's own.
pub fn words(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(code) => base::words::win_error(code),
        None => e.to_string(),
    }
}

/// The registry of this PC.
pub struct Windows;

/// KEY_SET_VALUE: what 1.7.17 opened the Run key with to write it.
const KEY_SET_VALUE: u32 = 0x0002;
const ERROR_FILE_NOT_FOUND: i32 = 2;

fn io_of(e: windows_registry::Result<()>) -> io::Result<()> {
    e.map_err(|e| crate::win::io_error(&e))
}

impl Windows {
    fn writable(hive: Hive, key: &str, name: &str) -> io::Result<Key> {
        if !crate::win::real_allowed() {
            return Err(crate::win::refused(&format!("a registry write ({}\\{key}: {name})", hive.name())));
        }
        hive.key().options().access(KEY_SET_VALUE).open(key).map_err(|e| crate::win::io_error(&e))
    }
}

impl Registry for Windows {
    fn value(&self, hive: Hive, key: &str, name: &str) -> Option<Value> {
        let k = hive.key().open(key).ok()?;
        let v = k.get_value(name).ok()?;
        Some(Value::from_raw(u32::from(v.ty()), &v))
    }

    fn subkeys(&self, hive: Hive, key: &str) -> Option<Vec<String>> {
        let k = hive.key().open(key).ok()?;
        Some(k.keys().ok()?.collect())
    }

    fn has_key(&self, hive: Hive, key: &str) -> bool {
        hive.key().open(key).is_ok()
    }

    fn set_text(&self, hive: Hive, key: &str, name: &str, text: &str) -> io::Result<()> {
        io_of(Windows::writable(hive, key, name)?.set_string(name, text))
    }

    fn delete_value(&self, hive: Hive, key: &str, name: &str) -> io::Result<()> {
        match io_of(Windows::writable(hive, key, name)?.remove_value(name)) {
            Err(e) if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND) => Ok(()),
            other => other,
        }
    }
}

/// A registry in memory, for tests: keys and value names in any case (as Windows compares them), subkeys listed A to Z
/// as Windows keeps them. Each write is noted (`writes`); `fail_writes` makes every write fail with a Windows error.
#[derive(Default)]
pub struct StandIn {
    keys: Mutex<BTreeMap<String, StandInKey>>,
    writes: Mutex<Vec<String>>,
    fail: Mutex<Option<i32>>,
}

#[derive(Default)]
struct StandInKey {
    /// The key's own name as it was made (its case kept).
    name: String,
    values: Vec<(String, u32, Vec<u8>)>,
}

fn path_of(hive: Hive, key: &str) -> String {
    let key = key.trim_matches('\\');
    if key.is_empty() { hive.name().to_owned() } else { format!("{}\\{key}", hive.name()) }
}

fn low(s: &str) -> String {
    base::words::lower(s)
}

/// UTF-16 bytes of a text with its ending NUL, as Windows keeps a REG_SZ.
pub fn sz_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect()
}

impl StandIn {
    pub fn new() -> StandIn {
        StandIn::default()
    }

    /// The key made (with the keys above it), if it isn't there.
    pub fn make_key(&self, hive: Hive, key: &str) {
        let mut keys = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        let full = path_of(hive, key);
        let mut at = String::new();
        for part in full.split('\\') {
            if !at.is_empty() {
                at.push('\\');
            }
            at.push_str(part);
            keys.entry(low(&at)).or_insert_with(|| StandInKey { name: part.to_owned(), values: Vec::new() });
        }
    }

    /// A value put in place as Windows would hold it: its kind and its bytes (the key made if missing).
    pub fn put(&self, hive: Hive, key: &str, name: &str, kind: u32, data: &[u8]) {
        self.make_key(hive, key);
        let mut keys = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        let k = keys.entry(low(&path_of(hive, key))).or_default();
        k.values.retain(|(n, _, _)| low(n) != low(name));
        k.values.push((name.to_owned(), kind, data.to_vec()));
    }

    pub fn put_text(&self, hive: Hive, key: &str, name: &str, text: &str) {
        self.put(hive, key, name, REG_SZ, &sz_bytes(text));
    }

    pub fn put_dword(&self, hive: Hive, key: &str, name: &str, n: u32) {
        self.put(hive, key, name, REG_DWORD, &n.to_le_bytes());
    }

    /// Every later write fails with this Windows error (5: access denied), as a locked-down registry would.
    pub fn fail_writes(&self, code: Option<i32>) {
        *self.fail.lock().unwrap_or_else(|e| e.into_inner()) = code;
    }

    /// The writes made so far: "set HKCU\…: name = text" or "delete HKCU\…: name".
    pub fn writes(&self) -> Vec<String> {
        self.writes.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn note(&self, what: String) -> io::Result<()> {
        if let Some(code) = *self.fail.lock().unwrap_or_else(|e| e.into_inner()) {
            return Err(io::Error::from_raw_os_error(code));
        }
        self.writes.lock().unwrap_or_else(|e| e.into_inner()).push(what);
        Ok(())
    }
}

impl Registry for StandIn {
    fn value(&self, hive: Hive, key: &str, name: &str) -> Option<Value> {
        let keys = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        let k = keys.get(&low(&path_of(hive, key)))?;
        let (_, kind, data) = k.values.iter().find(|(n, _, _)| low(n) == low(name))?;
        Some(Value::from_raw(*kind, data))
    }

    fn subkeys(&self, hive: Hive, key: &str) -> Option<Vec<String>> {
        let keys = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        let parent = low(&path_of(hive, key));
        keys.get(&parent)?;
        let prefix = format!("{parent}\\");
        Some(
            keys.iter()
                .filter(|(path, _)| path.strip_prefix(&prefix).is_some_and(|rest| !rest.contains('\\')))
                .map(|(_, k)| k.name.clone())
                .collect(),
        )
    }

    fn has_key(&self, hive: Hive, key: &str) -> bool {
        self.keys.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&low(&path_of(hive, key)))
    }

    fn set_text(&self, hive: Hive, key: &str, name: &str, text: &str) -> io::Result<()> {
        if !self.has_key(hive, key) {
            return Err(io::Error::from_raw_os_error(ERROR_FILE_NOT_FOUND));
        }
        self.note(format!("set {}: {name} = {text}", path_of(hive, key)))?;
        self.put_text(hive, key, name, text);
        Ok(())
    }

    fn delete_value(&self, hive: Hive, key: &str, name: &str) -> io::Result<()> {
        if !self.has_key(hive, key) {
            return Err(io::Error::from_raw_os_error(ERROR_FILE_NOT_FOUND));
        }
        self.note(format!("delete {}: {name}", path_of(hive, key)))?;
        let mut keys = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = keys.get_mut(&low(&path_of(hive, key))) {
            k.values.retain(|(n, _, _)| low(n) != low(name));
        }
        Ok(())
    }
}
