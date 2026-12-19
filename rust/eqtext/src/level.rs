//! How loud an EQ plays next to no EQ: the one loudness measure of the app (`loudness`), which the on/off hotkey's
//! level matching (switcher\level.py) and Listen's Same level (ui\audio.py's levels) both use. Pink noise,
//! A-weighted: its power averaged over 241 frequencies from 20 Hz to 20 kHz, each frequency's A-weight its share.
//!
//! - `level`: from an EQ file as Equalizer APO plays it (apoline.rs): its pre-amps, its filters of every type, a
//!   graphic EQ's points (straight on a log scale between them, held past the ends). Only what plays on every
//!   channel and device counts (Channel: and Device: other than "all" are passed over). A convolution, a plug-in,
//!   Include … and a filter it can't make are left out of the sum, and the result says it isn't complete.
//! - `listen_levels`: from the app's own filters, as Listen draws and plays them (rust\curves's formulas).
//! - `LevelCache`: a profile's file measured again only when it changed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use base::words;
use serde::Serialize;
use ts_rs::TS;

use crate::apoline::{self, Parsed};
use crate::py;
use crate::text::EqFilter;

/// How many frequencies the measure uses.
pub const POINTS: usize = 241;

/// The sample rate an EQ file is measured at.
pub const FS: f64 = 48000.0;

/// 20 Hz to 20 kHz, 241 frequencies evenly spaced on a log scale.
pub fn grid() -> &'static [f64; POINTS] {
    static GRID: LazyLock<[f64; POINTS]> = LazyLock::new(|| {
        std::array::from_fn(|i| 20.0 * py::pow(1000.0, i as f64 / 240.0).expect("a power of 1000 below 1000"))
    });
    &GRID
}

/// The A-weighting curve's power at f (IEC 61672's R_A, squared): the measure's weight of that frequency.
fn a_weight(f: f64) -> f64 {
    let square = |x: f64| py::pow(x, 2.0).expect("a small number squared");
    let f2 = f * f;
    let k = 148_693_636.0; // (12194 Hz squared)
    let ra = k * f2 * f2 / ((f2 + square(20.6)) * ((f2 + square(107.7)) * (f2 + square(737.9))).sqrt() * (f2 + k));
    ra * ra
}

/// The A-weights of the grid's frequencies, and their sum.
fn a_weights() -> &'static ([f64; POINTS], f64) {
    static WEIGHTS: LazyLock<([f64; POINTS], f64)> = LazyLock::new(|| {
        let w: [f64; POINTS] = std::array::from_fn(|i| a_weight(grid()[i]));
        (w, py::sum(w))
    });
    &WEIGHTS
}

/// The grid's A-weights (the measure's weight of each frequency).
pub fn weights() -> &'static [f64; POINTS] {
    &a_weights().0
}

/// The measure itself: how loud pink noise plays through an EQ with these gains (in dB, one per frequency of the
/// grid), next to none, in dB.
pub fn loudness(gains: &[f64; POINTS]) -> f64 {
    let (weights, total) = a_weights();
    // (a power too large for a float is infinite, as NumPy gives it for Listen; the hotkey's gains never get there)
    let power = py::sum(weights.iter().zip(gains).map(|(w, g)| w * py::pow(10.0, g / 10.0).unwrap_or(f64::INFINITY)));
    10.0 * (power / total).log10()
}

/// An EQ file's loudness next to no EQ.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct Level {
    /// how much louder (+) or quieter (-) than no EQ, to 0.01 dB
    pub db: f64,
    /// its highest boost, to 0.01 dB
    pub peak: f64,
    /// false when it has parts this can't measure (left out of the sum)
    pub complete: bool,
}

/// Listen's levels of an EQ: its highest boost (0 or more) and its loudness, in dB.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct Levels {
    pub peak: f64,
    pub loud: f64,
}

/// Commands whose sound this can't measure: the measure says it isn't complete.
const UNMEASURED: &[&str] =
    &["convolution", "include", "copy", "delay", "stage", "if", "elseif", "else", "endif", "eval", "vstplugin"];

/// A GraphicEQ line's points [(Hz, dB)], in order of frequency.
fn graphic_points(rest: &str) -> Vec<(f64, f64)> {
    let mut points: Vec<(f64, f64)> = rest
        .replace(',', ".")
        .split(';')
        .filter_map(|part| match words::split_spaces(part).collect::<Vec<_>>()[..] {
            [f, g] => Some((apoline::number(f)?, apoline::number(g)?)).filter(|(f, _)| *f > 0.0),
            _ => None,
        })
        .collect();
    points.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    points
}

/// A graphic EQ's gain at f: straight between its points on a log-frequency scale, held past its ends.
fn graphic_db(points: &[(f64, f64)], f: f64) -> f64 {
    let (first, last) = (points[0], points[points.len() - 1]);
    if f <= first.0 {
        return first.1;
    }
    if f >= last.0 {
        return last.1;
    }
    for pair in points.windows(2) {
        let ((f0, g0), (f1, g1)) = (pair[0], pair[1]);
        if f0 <= f && f <= f1 {
            // (two points so close that their logarithms are equal: the first one's gain, as for two at the same
            // frequency; the Python app stopped with an error there)
            let t = if f1 == f0 { 0.0 } else { py::div(f.ln() - f0.ln(), f1.ln() - f0.ln()).unwrap_or(0.0) };
            return g0 + (g1 - g0) * t;
        }
    }
    0.0
}

/// A filter's gain at each frequency of the grid, as APO plays it; None when it can't be made, or its gain can't be
/// worked out at every frequency (a sum past 1e154 to square in APO's gainAt: the Python app stopped with an error).
fn gains_on_grid(b: &apoline::Line, fs: f64) -> Option<[f64; POINTS]> {
    let c = apoline::coefficients(b, fs).ok()??;
    let mut out = [0.0; POINTS];
    for (g, f) in out.iter_mut().zip(grid()) {
        *g = apoline::gain_db(&c, *f, fs).ok()?;
    }
    Some(out)
}

/// The EQ's loudness next to no EQ, from its file as APO plays it at sample rate fs (the module's words).
pub fn level(text: &str, fs: f64) -> Level {
    let mut gains = [0.0; POINTS];
    let mut complete = true;
    let (mut every_channel, mut every_device) = (true, true);
    for line in py::splitlines(text) {
        let s = words::strip(line);
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        let Some((cmd, rest)) = apoline::command(s) else { continue };
        let all = || matches!(words::lower(words::strip(rest)).as_str(), "all" | "");
        match cmd.as_str() {
            "channel" => every_channel = all(),
            "device" => every_device = all(),
            _ if !(every_channel && every_device) => {}
            "preamp" => {
                if let Some(v) = apoline::db_number(&rest.replace(',', ".")).and_then(apoline::number) {
                    gains.iter_mut().for_each(|g| *g += v);
                }
            }
            "filter" => match apoline::parse(rest) {
                Parsed::Biquad(b) if b.on => match gains_on_grid(&b, fs) {
                    Some(add) => gains.iter_mut().zip(add).for_each(|(g, a)| *g += a),
                    None => complete = false,
                },
                Parsed::Other(_) | Parsed::Bad(_) => complete = false,
                _ => {}
            },
            "graphiceq" => {
                let points = graphic_points(rest);
                if !points.is_empty() {
                    gains.iter_mut().zip(grid()).for_each(|(g, f)| *g += graphic_db(&points, *f));
                }
            }
            c if UNMEASURED.contains(&c) => complete = false,
            _ => {}
        }
    }
    // (each gain kept within ±300 dB: a file's Preamp of -5000 or 4000 dB made 10 ** (g / 10) overflow or the sum 0,
    // and the Devices screen and APO's file failed for that device)
    for g in &mut gains {
        *g = if g.is_finite() { g.clamp(-300.0, 300.0) } else { 0.0 };
    }
    let peak = gains.iter().fold(f64::NEG_INFINITY, |top, &g| if g > top { g } else { top });
    Level { db: py::round(loudness(&gains), 2), peak: py::round(peak, 2), complete }
}

/// Listen's levels of an EQ (its switched-on filters, drawn with the app's own formulas at the sound card's rate):
/// its highest boost (0 for none) for the room it needs not to clip, and its loudness, for Same level.
pub fn listen_levels(filters: &[EqFilter], rate: f64) -> Levels {
    let on: Vec<curves::Filter> = filters.iter().filter(|f| f.enabled).map(EqFilter::curve).collect();
    let mut gains = [0.0; POINTS];
    if !on.is_empty() {
        gains.copy_from_slice(&curves::filters::filters_db(grid(), &on, rate));
    }
    // (NumPy's max: a NaN wins, and then there is no boost)
    let top =
        gains.iter().fold(f64::NEG_INFINITY, |top, &g| if g.is_nan() || top.is_nan() { f64::NAN } else { top.max(g) });
    Levels { peak: if top > 0.0 { top } else { 0.0 }, loud: loudness(&gains) }
}

/// When a file was last changed, and its size.
type Stamp = (SystemTime, u64);

/// The level of each profile's file, measured again only when the file's time or size changed: APO's file is
/// written at every change of any device, and each one asks for its profiles' levels (switcher\core.py's _level_of).
#[derive(Default)]
pub struct LevelCache {
    seen: Mutex<HashMap<PathBuf, (Stamp, Level)>>,
}

impl LevelCache {
    pub fn new() -> LevelCache {
        LevelCache::default()
    }

    /// The level of a profile's file, or None when it can't be read.
    pub fn level_of(&self, path: &Path) -> Option<Level> {
        let meta = std::fs::metadata(path).ok()?;
        let stamp = (meta.modified().ok()?, meta.len());
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((was, measured)) = seen.get(path)
            && *was == stamp
        {
            return Some(*measured);
        }
        let measured = level(&base::files::read(path).ok()?, FS);
        seen.insert(path.to_path_buf(), (stamp, measured));
        Some(measured)
    }
}
