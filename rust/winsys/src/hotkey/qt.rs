//! Qt's key text, both ways: settings.json keeps each hotkey as Qt's QKeySequence wrote it in its PortableText
//! ("Ctrl+Alt+E", "Meta+Shift+9", "Media Next", "Ctrl+Alt+,"), so the new app reads 1.7.17's keys and writes them as
//! 1.7.17 would. The rules here are what Qt 6.11.2 (PySide6, 1.7.17's) did with each text of
//! rust\tools\record_winsys_fixtures.py and of the probes behind it (the fixture's "hotkeys"):
//!
//! - A text holds up to 4 keys, each after a "," (a "," right after another, or at the very end, is a key: "Ctrl+,").
//!   The app uses the first.
//! - A key is its modifiers ("Ctrl+", "Shift+", "Alt+", "Meta+", "Num+", in any case, spaces inside and around them
//!   left out: "Ctrl + Alt + E" is Ctrl+Alt+E), then one key: a single character (made a capital), "F1" to "F35", or
//!   one of Qt's key names (names.rs, its aliases too, in any case, spaces at either end left out; a key of spaces
//!   only is Space). A
//!   "+" is a key only as the last thing. Anything else is no key Qt knows, which it writes as "".
//! - Written back: "Meta+", "Ctrl+", "Alt+", "Shift+", "Num+" in that order, then the key; keys joined with ", ".
//!
//! What follows Qt's own code here is under Qt's license, the LGPL 3 (THIRD-PARTY-LICENSES.txt), not under Timbre's.

use super::names::{ALIASES, NAMES};

pub const SHIFT: u32 = 0x0200_0000;
pub const CTRL: u32 = 0x0400_0000;
pub const ALT: u32 = 0x0800_0000;
/// The Windows key (Qt's Meta).
pub const META: u32 = 0x1000_0000;
/// A key of the number pad.
pub const KEYPAD: u32 = 0x2000_0000;

pub const KEY_SPACE: u32 = 0x20;
pub const KEY_ESCAPE: u32 = 0x0100_0000;
pub const KEY_F1: u32 = 0x0100_0030;
pub const KEY_F35: u32 = KEY_F1 + 34;
/// What Qt makes of a key it doesn't know.
pub const KEY_UNKNOWN: u32 = 0x01ff_ffff;

/// The most keys a text holds (Qt's QKeySequence).
const MOST_KEYS: usize = 4;

/// One key with its modifiers, as Qt keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    pub key: u32,
    pub mods: u32,
}

impl Combo {
    pub const UNKNOWN: Combo = Combo { key: KEY_UNKNOWN, mods: 0 };
}

/// The keys of a text, as Qt's QKeySequence(text) reads them (none for an empty text).
pub fn keys(text: &str) -> Vec<Combo> {
    let mut rest: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    while !rest.is_empty() && out.len() < MOST_KEYS {
        let mut cut = rest.iter().position(|&c| c == ',');
        let mut skip = 0;
        if let Some(p) = cut {
            if p == rest.len() - 1 {
                cut = None;
            } else {
                let mut p = p;
                if rest[p + 1] == ',' {
                    p += 1;
                }
                if rest.get(p + 1) == Some(&' ') {
                    skip = 1;
                    p += 1;
                }
                cut = Some(p);
            }
        }
        let (part, next) = match cut {
            Some(p) => (rest[..p - skip].iter().collect::<String>(), rest[p + 1..].to_vec()),
            None => (rest.iter().collect::<String>(), Vec::new()),
        };
        out.push(key_of(&part));
        rest = next;
    }
    out
}

/// One key of a text (QKeySequencePrivate::decodeString's outcome).
fn key_of(part: &str) -> Combo {
    let text = base::words::lower(part);
    let mut mods = 0;
    let mut rest = text.as_str();
    // (each "+" after the first character ends a modifier, while what comes before it is one)
    while let Some(plus) = rest.char_indices().skip(1).find(|&(_, c)| c == '+').map(|(i, _)| i) {
        let candidate: String = rest[..=plus].chars().filter(|&c| c != ' ').collect();
        let m = match candidate.as_str() {
            "ctrl+" => CTRL,
            "shift+" => SHIFT,
            "alt+" => ALT,
            "meta+" => META,
            "num+" => KEYPAD,
            _ => break,
        };
        mods |= m;
        rest = &rest[plus + 1..];
    }
    if rest.is_empty() {
        return Combo::UNKNOWN;
    }
    let key = rest.trim_matches(' ');
    if rest.contains('+') && key != "+" {
        return Combo::UNKNOWN;
    }
    let key = if key.is_empty() { " " } else { key };
    let code = if key.encode_utf16().count() == 1 {
        key.chars().next().map(|c| capital(c) as u32)
    } else if let Some(n) = key.strip_prefix('f').and_then(qt_int).filter(|n| (1..=35).contains(n)) {
        Some(KEY_F1 + n as u32 - 1)
    } else {
        NAMES.iter().chain(ALIASES).find(|(_, name)| name.to_lowercase() == key).map(|(code, _)| *code)
    };
    match code {
        Some(key) => Combo { key, mods },
        None => Combo::UNKNOWN,
    }
}

/// A character as Qt's QChar::toUpper makes it: its capital when that is one character, else itself ("ß" stays).
fn capital(c: char) -> char {
    let mut up = c.to_uppercase();
    match (up.next(), up.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

/// QString::toInt: a whole number in ASCII digits, with an optional sign, ASCII white space at either end allowed.
fn qt_int(s: &str) -> Option<i64> {
    let s = s.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r'));
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i32>().ok().map(i64::from)
}

/// One key as Qt writes it in its PortableText ("" for a key it doesn't know).
pub fn text_of(combo: Combo) -> String {
    if combo.key == KEY_UNKNOWN {
        return String::new();
    }
    let mut parts: Vec<String> = [(META, "Meta"), (CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (KEYPAD, "Num")]
        .iter()
        .filter(|(m, _)| combo.mods & m != 0)
        .map(|(_, name)| (*name).to_owned())
        .collect();
    parts.push(key_name(combo.key));
    parts.join("+")
}

/// A key's own part of the text: the character for a key of one (a capital), "F<n>", or Qt's name.
pub fn key_name(key: u32) -> String {
    if key < KEY_ESCAPE && key != KEY_SPACE {
        return char::from_u32(key).map(|c| capital(c).to_string()).unwrap_or_default();
    }
    if (KEY_F1..=KEY_F35).contains(&key) {
        return format!("F{}", key - KEY_F1 + 1);
    }
    NAMES.iter().find(|(code, _)| *code == key).map(|(_, name)| (*name).to_owned()).unwrap_or_default()
}

/// The keys as Qt writes them (QKeySequence::toString with PortableText).
pub fn text_of_keys(keys: &[Combo]) -> String {
    keys.iter().map(|&k| text_of(k)).collect::<Vec<_>>().join(", ")
}

/// A text as Qt reads and writes it back: how the settings' key shows in Settings.
pub fn normal(text: &str) -> String {
    text_of_keys(&keys(text))
}
