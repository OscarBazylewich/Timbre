//! What each EQ app does with the filters (exports.APPS, for_app, note_change): the ranges it takes (a value past one
//! is set to its nearest end) and the precision its file holds, and the notes that say how much that changes the EQ.
//! The EQ methods give whole Hz, 0.1 dB and Q to 0.01, which every file holds exactly but Rockbox's Q (tenths).
//! Sources (1.7.17's): Rockbox's source code (apps/menus/eq_menu.h), Voicemeeter Potato's manual (peaks -36 to +18 dB),
//! autoeq.app's limits for Poweramp (Q 0.1 to 12) and USB Audio Player PRO (the ToneBoosters EQ's ranges).

use eqset::py;

use crate::Filter;
use crate::response::{eq_gain, note_grid};

/// How many decimals an app's file keeps of a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Digits {
    Places(usize),
    /// The settings' export.q_decimals (3).
    QDecimals,
    /// As it is.
    All,
}

/// An EQ app's rules: its name in the notes, the range of frequency, gain and Q it takes (none: any), and the
/// decimals its file keeps of each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct App {
    pub key: &'static str,
    pub name: &'static str,
    pub freq: Option<(f64, f64)>,
    pub gain: Option<(f64, f64)>,
    pub q: Option<(f64, f64)>,
    pub digits: [Digits; 3],
}

use Digits::{All, Places, QDecimals};

pub const APO: App = App {
    key: "apo",
    name: "Equalizer APO file",
    freq: None,
    gain: None,
    q: None,
    digits: [Places(2), Places(1), QDecimals],
};
pub const SOUNDSOURCE: App = App { key: "soundsource", name: "SoundSource", ..APO };
pub const POWERAMP: App = App {
    key: "poweramp",
    name: "Poweramp",
    freq: None,
    gain: Some((-15.0, 15.0)),
    q: Some((0.1, 12.0)),
    digits: [Places(0), Places(3), Places(6)],
};
pub const UAPP: App = App {
    key: "uapp",
    name: "USB Audio Player PRO",
    freq: Some((16.0, 20000.0)),
    gain: Some((-20.0, 20.0)),
    q: Some((0.1, 10.0)),
    digits: [All, All, All],
};
pub const VOICEMEETER: App = App {
    key: "voicemeeter",
    name: "Voicemeeter",
    freq: None,
    gain: Some((-36.0, 18.0)),
    q: None,
    digits: [Places(2), Places(2), Places(2)],
};
pub const ROCKBOX: App = App {
    key: "rockbox",
    name: "Rockbox",
    freq: Some((20.0, 22040.0)),
    gain: Some((-24.0, 24.0)),
    q: Some((0.1, 6.4)),
    digits: [Places(0), Places(1), Places(1)],
};

/// Every EQ app with rules, in 1.7.17's order.
pub const APPS: [App; 6] = [APO, SOUNDSOURCE, POWERAMP, UAPP, VOICEMEETER, ROCKBOX];

/// The three parts of a filter an app limits, in the order the notes name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Freq,
    Gain,
    Q,
}

impl Part {
    const ALL: [Part; 3] = [Part::Freq, Part::Gain, Part::Q];

    /// "freq", "gain" or "q", as 1.7.17's for_app names them.
    pub fn key(self) -> &'static str {
        match self {
            Part::Freq => "freq",
            Part::Gain => "gain",
            Part::Q => "q",
        }
    }

    /// Its word in a note and its unit.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Part::Freq => ("frequency", " Hz"),
            Part::Gain => ("gain", " dB"),
            Part::Q => ("Q", ""),
        }
    }

    fn of(self, f: &Filter) -> f64 {
        match self {
            Part::Freq => f.freq,
            Part::Gain => f.gain,
            Part::Q => f.q,
        }
    }

    fn set(self, f: &mut Filter, v: f64) {
        match self {
            Part::Freq => f.freq = v,
            Part::Gain => f.gain = v,
            Part::Q => f.q = v,
        }
    }

    fn range(self, app: &App) -> Option<(f64, f64)> {
        match self {
            Part::Freq => app.freq,
            Part::Gain => app.gain,
            Part::Q => app.q,
        }
    }
}

/// Python's min(a, b) and max(a, b) of two numbers: the first unless the second is smaller (larger).
pub(crate) fn py_min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

pub(crate) fn py_max(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// The filters as the app gets them: each value within its range and at its file's precision (`q_decimals` for the
/// files that keep export.q_decimals). Also the values that were past a range, in the order freq, gain, Q.
pub fn for_app(app: &App, filters: &[Filter], q_decimals: usize) -> (Vec<Filter>, Vec<Part>) {
    let mut past = [false; 3];
    let out = filters
        .iter()
        .map(|f| {
            let mut g = *f;
            for (i, (which, digits)) in Part::ALL.into_iter().zip(app.digits).enumerate() {
                let mut v = which.of(f);
                if let Some((lo, hi)) = which.range(app)
                    && !(lo <= v && v <= hi)
                {
                    v = py_min(py_max(v, lo), hi);
                    past[i] = true;
                }
                let d = match digits {
                    Places(n) => Some(n),
                    QDecimals => Some(q_decimals),
                    All => None,
                };
                // (+ 0.0 turns a -0.0 that rounding left into 0.0, so no "-0.0" is written)
                let mut x = d.map_or(v, |d| py::round_places(v, d) + 0.0);
                // (a Q under half a step isn't 0: an app can't make that)
                if let (Part::Q, Some(d)) = (which, d)
                    && x < 10f64.powf(-(d as f64))
                {
                    x = 10f64.powf(-(d as f64));
                }
                which.set(&mut g, x);
            }
            g
        })
        .collect();
    (out, Part::ALL.into_iter().zip(past).filter(|(_, p)| *p).map(|(w, _)| w).collect())
}

/// A frequency for a note: "63 Hz", "7.6 kHz".
fn fmt_hz(hz: f64) -> String {
    if hz < 1000.0 { format!("{hz:.0} Hz") } else { format!("{:.1} kHz", hz / 1000.0) }
}

/// NumPy's argmax: the first largest value's place (a NaN counts as the largest).
fn argmax(d: &[f64]) -> usize {
    let mut best = 0;
    for (i, &v) in d.iter().enumerate() {
        if d[best].is_nan() {
            break;
        }
        if v.is_nan() || v > d[best] {
            best = i;
        }
    }
    best
}

/// NumPy's max (a NaN wins).
fn np_max(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::NEG_INFINITY, |a, b| if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) })
}

/// Says in `notes` how much the app's ranges and precision change the EQ when it is 0.1 dB or more, and when they
/// make it clip with this pre-amp. Worked out at 48 kHz on the notes' grid, 20 Hz to 20 kHz, whatever the sample
/// rate. `filters` are those given to the app, `applied` the same after `for_app`.
pub fn note_change(
    app: &App,
    filters: &[Filter],
    applied: &[Filter],
    past: &[Part],
    preamp: f64,
    notes: &mut Vec<String>,
) {
    let f = note_grid();
    let on: Vec<Filter> = filters.iter().filter(|x| x.enabled).copied().collect();
    let applied_on: Vec<Filter> = applied.iter().filter(|x| x.enabled).copied().collect();
    let new = eq_gain(f, &applied_on, 48000.0);
    let old = eq_gain(f, &on, 48000.0);
    let d: Vec<f64> = new.iter().zip(&old).map(|(n, o)| (n - o).abs()).collect();
    let i = argmax(&d);
    if d[i] >= 0.1 {
        let limits: Vec<String> = past
            .iter()
            .map(|which| {
                let (word, unit) = which.words();
                let (lo, hi) = which.range(app).unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
                // (a gain range has a negative minimum: " to ", so that no minus sign is adjacent to a dash)
                let dash = if *which == Part::Gain { " to " } else { "\u{2013}" };
                format!("{word} is limited to {}{dash}{}{unit}", py::fmt_g(lo), py::fmt_g(hi))
            })
            .collect();
        let why = if app.key == "rockbox" && past.is_empty() {
            "Q rounds to 0.1 steps".to_owned()
        } else if limits.is_empty() {
            "file format rounds filter values".to_owned()
        } else {
            limits.join(", ")
        };
        notes.push(format!(
            "{}: {why}. This changes the EQ by up to {:.1} dB (at around {}).",
            app.name,
            d[i],
            fmt_hz(f[i])
        ));
    }
    // (only what the app's limits add: a pre-amp chosen too small by hand is the filter editor's to show)
    let old_top = np_max(&old) + preamp;
    let clip = np_max(&new) + preamp - if old_top > 0.0 { old_top } else { 0.0 };
    if clip > 0.05 {
        notes.push(format!(
            "{}: format limits cause up to {clip:.1} dB of clipping. Lower the pre-amp by {clip:.1} dB.",
            app.name
        ));
    }
}
