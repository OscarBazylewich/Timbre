//! An EQ file read to make a profile of it (switcher\eqfile.py). Profiles are Equalizer APO's own format: what
//! AutoEQ Local's "Equalizer APO" file, AutoEq's ParametricEQ.txt, squig.link's export and APO's Editor write
//! ("Preamp: -6.5 dB", "Filter 1: ON PK Fc 105 Hz Gain 3.2 dB Q 0.70", "GraphicEQ: 20 -1; 25 -0.5; …").
//!
//! A profile is a copy of the file, as it is. What it has is counted for the lists (filters on, pre-amp). Lines that
//! would break AutoEQ Studio's file are refused:
//! - "Device:" would take the profile off the device it's chosen for (and onto others);
//! - "Include:" and a convolution's file are found relative to the file they're in, and the copy is somewhere else
//!   (a convolution with a full path, "C:\…\x.wav", works anywhere and is kept).

use std::fmt;
use std::sync::LazyLock;

use base::words;
use regex::Regex;
use serde::Serialize;
use ts_rs::TS;

use crate::apoline;
use crate::py::{self, S, ci};

/// What a profile's EQ file holds, for its record.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct Summary {
    /// the Filter lines switched on
    pub filters: usize,
    /// in dB: its Preamp lines added up
    pub preamp: f64,
    /// it has a GraphicEQ line
    pub graphic: bool,
}

/// The file can't be a profile; the words say why, in plain words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotAnEqFile(pub String);

impl fmt::Display for NotAnEqFile {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for NotAnEqFile {}

static PREAMP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^{S}*([-+]?\d+(?:[.,]\d+)?){S}*{}", ci("dB"))).expect("a valid pattern"));
// (a convolution's file by a full path: a drive's "C:\" or a share's "\\")
static FULL_PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^{S}*(?:[A-Za-z]:\\|\\\\)")).expect("a valid pattern"));
static ON: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^{S}*{}", ci("ON"))).expect("a valid pattern"));

/// Whether a Filter line's rest starts with the word "ON" (in any case).
fn switched_on(rest: &str) -> bool {
    ON.find(rest).is_some_and(|m| !rest[m.end()..].chars().next().is_some_and(py::is_word))
}

/// What a profile's EQ file holds (see the module's words), or why it can't be a profile.
pub fn summary(text: &str) -> Result<Summary, NotAnEqFile> {
    let (mut filters, mut preamp, mut graphic, mut eq_lines) = (0, 0.0, false, 0);
    for (n, line) in py::splitlines(text).into_iter().enumerate() {
        let n = n + 1;
        let s = words::strip(line);
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        let Some((cmd, rest)) = apoline::command(s) else { continue };
        match cmd.as_str() {
            "device" => {
                return Err(NotAnEqFile(format!(
                    "Line {n} uses \"Device:\". Remove it; devices are assigned separately."
                )));
            }
            "include" => {
                return Err(NotAnEqFile(format!(
                    "Line {n} uses \"Include:\", which isn't supported. Import the referenced file directly."
                )));
            }
            "convolution" if !FULL_PATH.is_match(rest) => {
                return Err(NotAnEqFile(format!(
                    "Line {n} uses a relative convolution path. Use the full path (C:\\…) or remove the line."
                )));
            }
            "filter" => {
                eq_lines += 1;
                if switched_on(rest) {
                    filters += 1;
                }
            }
            "preamp" => {
                eq_lines += 1;
                if let Some(p) = PREAMP.captures(rest) {
                    preamp += py::float(&p[1].replace(',', ".")).unwrap_or(0.0);
                }
            }
            "graphiceq" => {
                eq_lines += 1;
                graphic = true;
            }
            "convolution" | "channel" | "copy" | "stage" | "delay" | "loadplugin" => eq_lines += 1,
            _ => {}
        }
    }
    if eq_lines == 0 {
        return Err(NotAnEqFile("No Equalizer APO filters, pre-amp, or GraphicEQ found".to_owned()));
    }
    Ok(Summary { filters, preamp: py::round(preamp, 2), graphic })
}

// words that only say where a file came from, taken off the end of a name made from it
static TAILS: LazyLock<Regex> = LazyLock::new(|| {
    let dashed = format!(r"{S}*[-–]{S}*(?:{}|{}.*|{}{}?)", ci("best fit"), ci("website autoeq"), ci("filter"), ci("s"));
    let words = ["equalizerapo", "parametriceq", "fixedbandeq", "graphiceq", "eq"].map(ci).join("|");
    let plain = format!(r"{S}*(?:{words}|{}{}?)", ci("filter"), ci("s"));
    // (Python's "$" also before a last "\n", which then stays in the name)
    Regex::new(&format!(r"(?:{dashed}|{plain})+(\n?)\z")).expect("a valid pattern")
});

/// Where a path's drive and root end (Python 3.14's os.path.splitroot on Windows, "/" as "\"): "\\server\share\",
/// "\\?\UNC\server\share\", "X:\" or "X:" ("X" one UTF-16 unit), or a lone "\".
fn root_end(p: &str) -> usize {
    let p = p.replace('/', "\\");
    if let Some(after) = p.strip_prefix('\\') {
        if !after.starts_with('\\') {
            return 1;
        }
        let start = if p.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("\\\\?\\UNC\\")) { 8 } else { 2 };
        let Some(server_end) = p[start..].find('\\').map(|i| start + i) else { return p.len() };
        let Some(share_end) = p[server_end + 1..].find('\\').map(|i| server_end + 1 + i) else { return p.len() };
        return share_end + 1;
    }
    let mut chars = p.chars();
    if let (Some(first), Some(':')) = (chars.next(), chars.next())
        && first.len_utf16() == 1
        && first != '\0'
    {
        let drive = first.len_utf8() + 1;
        return if p[drive..].starts_with('\\') { drive + 1 } else { drive };
    }
    0
}

/// A path's last part (Python's os.path.basename on Windows): after its drive and root, after the last "\" or "/".
fn basename(path: &str) -> &str {
    let rest = &path[root_end(path)..];
    &rest[rest.rfind(['\\', '/']).map_or(0, |i| i + 1)..]
}

/// A name without its extension (Python's os.path.splitext: from the last "." that isn't one of the dots it starts
/// with).
fn without_extension(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if name[..dot].chars().any(|c| c != '.') => &name[..dot],
        _ => name,
    }
}

/// A profile's name from its file: "Truthear GATe ... - Best fit - filters.txt" is "Truthear GATe ...", at most 80
/// characters.
pub fn name_from_file(path: &str) -> String {
    let stem = without_extension(basename(path));
    let cut = match TAILS.captures(stem) {
        Some(m) => format!("{}{}", &stem[..m.get(0).map_or(stem.len(), |all| all.start())], &m[1]),
        None => stem.to_owned(),
    };
    let name = cut.trim_matches([' ', '-', '–', '_']);
    words::cut(if name.is_empty() { stem } else { name }, 80).to_owned()
}
