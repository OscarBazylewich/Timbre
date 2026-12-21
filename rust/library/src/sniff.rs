//! Whether a file holds a frequency response (library.py's sniff and sniff_text): at least 32 frequency/value rows
//! (0 to 50 kHz, ±250 dB), 90 % of them rising, covering 100 Hz to 8 kHz, in a file of 3 MB at most.

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use base::files;
use base::words::{self, SPACE_CLASS};
use eqtext::py::{float, splitlines};
use regex::Regex;
use store::inputs::MIN_POINTS;

/// A larger file isn't read: no curve file comes near it.
pub const MAX_BYTES: u64 = 3_000_000;

/// What a frequency-response file holds: its rows, its lowest and highest frequency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sniff {
    pub points: u64,
    pub fmin: f64,
    pub fmax: f64,
}

/// re.split(r"[\s,;]+", line): a row's parts between white space, commas and semicolons.
static PARTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("[{SPACE_CLASS},;]+")).expect("a row's parts"));

/// The frequency response a text holds, when it holds one: lines starting with "*", "#" or ";" are comments; a row is
/// a frequency above 0 and under 50 kHz and a value within ±250. The least number of rows is store's MIN_POINTS, the
/// number Add files gives in its refusal: the search never lists a file that Add files refuses.
pub fn sniff_text(text: &str) -> Option<Sniff> {
    let mut fs: Vec<f64> = Vec::new();
    for line in splitlines(text) {
        let line = words::strip(line);
        if line.is_empty() || line.starts_with(['*', '#', ';']) {
            continue;
        }
        let parts: Vec<&str> = PARTS.split(line).collect();
        if parts.len() < 2 {
            continue;
        }
        let (Some(f), Some(v)) = (float(parts[0]), float(parts[1])) else { continue };
        if !(0.0 < f && f < 50_000.0 && -250.0 < v && v < 250.0) {
            continue;
        }
        fs.push(f);
    }
    if fs.len() < MIN_POINTS {
        return None;
    }
    let rising = fs.windows(2).filter(|w| w[1] > w[0]).count();
    let fmin = fs.iter().copied().fold(f64::INFINITY, f64::min);
    let fmax = fs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if (rising as f64) < 0.9 * ((fs.len() - 1) as f64) || fmin > 100.0 || fmax < 8000.0 {
        return None;
    }
    Some(Sniff { points: fs.len() as u64, fmin, fmax })
}

/// The rows of a whole curve in a text, 0 when it isn't one: how databases' download tells a file it fetched (or
/// one fetched before) whole. A file that ends at 6 kHz isn't.
pub fn points(text: &str) -> usize {
    sniff_text(text).map_or(0, |s| s.points as usize)
}

/// The frequency response in a file: none for a file over MAX_BYTES, one that can't be read, or one with a NUL
/// character in its first 4,096 characters (not text). Decimal commas and semicolons read as Add files reads them.
pub fn sniff(path: &Path) -> Option<Sniff> {
    if fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    let text = files::decode(&fs::read(path).ok()?);
    if text.chars().take(4096).any(|c| c == '\0') {
        return None;
    }
    sniff_text(&files::normalize_fr(&text))
}
