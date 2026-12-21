//! The curves looked at once, after they load (autoset.analyse): how far the fit range can reasonably go, how much
//! boost and cut the correction needs, how many peaks and dips it has and how narrow they are, whether the bass or the
//! treble is off as a whole. The page gets it from eq_analysis after the curves (the graph doesn't wait for it) and
//! sends it back with eq_auto and run_start; its key says which curves and settings it was made from.

use base::pyjson::{self, Style, Value};
use eqset::py;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use ts_rs::TS;

use crate::numpy::{mean, moving_average, pairwise_sum, std_down};
use crate::peaks::{find_peaks, peak_widths};
use crate::plan::round_beyond;
use crate::{max_py, min_py};

/// The tops the fit range can take (Hz): Fit up to's choices.
pub const BAND_OPTS: [i64; 5] = [8000, 10000, 12000, 16000, 20000];

/// Why the fit range ends where it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BandWhy {
    /// 10 kHz: above it a measurement changes with how the IEM or headphone sits.
    Default,
    /// 4 files or more agree to 12 kHz or more.
    Agree,
    /// The files differ by over 2 dB above 5 kHz.
    Unstable,
    /// The files have no data near the top.
    Data,
}

/// What the EQ has to do, as the automatic settings see it (autoset.analyse's dict, its keys in its order).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Analysis {
    /// Measurement files (seatings, channels).
    pub n_files: usize,
    /// The highest frequency every file has data at (Hz).
    pub data_top: i64,
    /// Where the files start to differ by over 2 dB, from 5 kHz (Hz; none with one file, or when they agree).
    pub unstable_from: Option<i64>,
    /// The highest of Fit up to's choices the files agree to within 1.5 dB from 5 kHz (Hz).
    pub agree_to: Option<i64>,
    /// The automatic Fit up to (Hz), and why.
    pub band_top: i64,
    pub band_why: BandWhy,
    /// The top of the range actually scored: yours when you set Fit up to (or automatic settings are off). An
    /// analysis made by hand may leave it out: band_top then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub score_top: Option<i64>,
    /// The largest boost and cut the correction needs (dB, smoothed over 1/12 octave), and where (Hz).
    pub need_boost: f64,
    pub boost_at: i64,
    pub need_cut: f64,
    pub cut_at: i64,
    /// Peaks and dips of the correction at least 1 dB high.
    pub features: usize,
    /// The Q of the narrowest peak or dip 2 dB high or more (1 when none), and where (Hz).
    pub q_need: f64,
    pub q_at: Option<i64>,
    /// The bass (20 to 100 Hz) against the midrange (300 Hz to 1 kHz), and the top 40 % of the range against 1 to
    /// 3 kHz when the range reaches 12 kHz (dB, the target minus the measurement).
    pub bass_step: f64,
    pub treble_step: f64,
    /// The RMS error with no EQ over the scored range (dB).
    pub no_eq_rms: f64,
    /// The curves and settings it was made from (analysis_key), when the app made it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub key: Option<String>,
}

impl Analysis {
    /// The top of the range scored: score_top, or band_top for an analysis without it.
    pub fn span(&self) -> i64 {
        self.score_top.unwrap_or(self.band_top)
    }
}

/// The curves analysed: the measurement (its channels) and the target on the grid, and the measurement files' texts
/// (for the top of their data). Err with Python's words where 1.7.17 stopped with an error: no files, a file whose
/// data reaches past any number (an infinite frequency), curves with no points.
pub fn analyse(cfg: &Value, curves: &curves::Curves, meas_texts: &[&str]) -> Result<Analysis, String> {
    let (f, meas, tgt) = (&curves.f, &curves.meas, &curves.target);
    let ch = &curves.channels;
    let lowest_top = meas_texts.iter().map(|t| file_top(t)).fold(None, |m: Option<f64>, x| {
        // (Python's min: a later value only when it is smaller)
        Some(m.map_or(x, |m| if x < m { x } else { m }))
    });
    let data_top = whole(lowest_top.ok_or("min() iterable argument is empty")?)?;

    // where the seatings or channels stop agreeing
    let (mut unstable_from, mut agree_to) = (None, None);
    if let Some(spread) = spread(curves) {
        unstable_from = (0..f.len()).find(|&i| f[i] >= 5000.0 && spread[i] > 2.0).map(|i| whole(f[i])).transpose()?;
        let agrees = |b: i64| (0..f.len()).filter(|&i| f[i] >= 5000.0 && f[i] <= b as f64).all(|i| spread[i] <= 1.5);
        agree_to = BAND_OPTS.iter().copied().filter(|&b| agrees(b)).max();
    }

    // the fit range
    let (mut top, mut why) = (10000, BandWhy::Default);
    if let Some(agree) = agree_to
        && ch.len() >= 4
        && agree >= 12000
    {
        (top, why) = (agree.min(16000), BandWhy::Agree);
    }
    if let Some(from) = unstable_from.filter(|&u| u != 0 && u < top) {
        top = BAND_OPTS.iter().copied().filter(|&b| b <= from).max().unwrap_or(8000);
        why = BandWhy::Unstable;
    }
    if (data_top as f64) < top as f64 * 0.98 {
        let fallback = 2000.max(data_top.div_euclid(1000) * 1000);
        top = BAND_OPTS.iter().copied().filter(|&b| (b as f64) <= data_top as f64 * 1.02).max().unwrap_or(fallback);
        why = BandWhy::Data;
    }
    let band_top = top;

    // the range actually scored: your own Fit up to when you set it (or automatic settings are off)
    let band = cfg.get("scoring").and_then(|s| s.get("band_hz")).and_then(Value::as_list);
    let band_at = |i: usize| band.and_then(|b| b.get(i)).and_then(py::as_f64).unwrap_or(f64::NAN);
    let lo = band_at(0);
    let scored = if own_top(cfg) {
        band_at(1)
    } else if band_top as f64 <= lo {
        // (your Fit from is above the automatic Fit up to: plan moves Fit up to up the same way)
        py::as_f64(&round_beyond("scoring.band_hz.1", &Value::Float(lo), true)).unwrap_or(f64::NAN)
    } else {
        band_top as f64
    };
    let score_top = truncated(scored)?;

    // the correction: target minus measurement over the scored range (all of it if that range has fewer than 3 points)
    let mut inside: Vec<usize> = (0..f.len()).filter(|&i| f[i] >= lo && f[i] <= scored).collect();
    if inside.len() < 3 {
        inside = (0..f.len()).collect();
    }
    let dev = correction(curves);
    let d: Vec<f64> = inside.iter().map(|&i| dev[i]).collect();
    let fb: Vec<f64> = inside.iter().map(|&i| f[i]).collect();
    if d.is_empty() {
        return Err("attempt to get argmax of an empty sequence".to_owned());
    }
    let (i_up, i_dn) = (argmax(&d), argmin(&d));
    let need_boost = py::round_places(max_py(0.0, d[i_up]), 2);
    let need_cut = py::round_places(min_py(0.0, d[i_dn]), 2);
    let mut features = 0;
    let mut qs: Vec<(f64, f64)> = Vec::new();
    for sign in [1.0, -1.0] {
        let x: Vec<f64> = d.iter().map(|v| sign * v).collect();
        let found = find_peaks(&x, 1.0);
        features += found.len();
        let big: Vec<usize> = found.iter().filter(|(_, p)| p.prominence >= 2.0).map(|(i, _)| *i).collect();
        for (w, &p) in peak_widths(&x, &big, 0.5).iter().zip(&big) {
            qs.push((octaves_to_q(w.width / 48.0), fb[p]));
        }
    }
    // (Python's max of (Q, Hz) pairs: the first of the largest Q, the higher frequency among equal Qs)
    let narrowest = qs.iter().copied().fold(None, |m: Option<(f64, f64)>, x| match m {
        Some(m) if !(x.0 > m.0 || (x.0 == m.0 && x.1 > m.1)) => Some(m),
        _ => Some(x),
    });
    let (q, q_at) = match narrowest {
        Some((q, at)) => (q, if at != 0.0 { Some(whole(at)?) } else { None }),
        None => (1.0, None),
    };

    // broad offsets: the bass (below about 100 Hz) and the treble (the top of the range) against the midrange
    let between = |a: f64, b: f64| {
        mean(&(0..f.len()).filter(|&i| f[i] >= a && f[i] <= b).map(|i| tgt[i] - meas[i]).collect::<Vec<f64>>())
    };
    let mids = between(300.0, 1000.0);
    let bass_step = py::round_places(between(20.0, 100.0) - mids, 2);
    let treble_step = if scored >= 12000.0 {
        py::round_places(between(scored * 0.6, scored) - between(1000.0, 3000.0), 2)
    } else {
        0.0
    };
    let squares: Vec<f64> = inside.iter().map(|&i| (meas[i] - tgt[i]) * (meas[i] - tgt[i])).collect();
    let no_eq_rms = py::round_places((pairwise_sum(&squares) / squares.len() as f64).sqrt(), 3);
    Ok(Analysis {
        n_files: ch.len(),
        data_top,
        unstable_from,
        agree_to,
        band_top,
        band_why: why,
        score_top: Some(score_top),
        need_boost,
        boost_at: whole(fb[i_up])?,
        need_cut,
        cut_at: whole(fb[i_dn])?,
        features,
        q_need: py::round_places(q, 2),
        q_at,
        bass_step,
        treble_step,
        no_eq_rms,
        key: None,
    })
}

/// The correction the EQ has to make: the target minus the measurement, smoothed over 1/12 octave (dB, on the grid).
pub fn correction(curves: &curves::Curves) -> Vec<f64> {
    let d: Vec<f64> = curves.target.iter().zip(&curves.meas).map(|(t, m)| t - m).collect();
    smooth(&d, 1.0 / 12.0)
}

/// How much the measurement files differ (dB, on the grid): each levelled to the first over 300 Hz to 3 kHz, their
/// standard deviation smoothed over 1/3 octave. None with one file.
pub fn spread(curves: &curves::Curves) -> Option<Vec<f64>> {
    let (f, ch) = (&curves.f, &curves.channels);
    if ch.len() < 2 {
        return None;
    }
    let mid: Vec<usize> = (0..f.len()).filter(|&i| f[i] >= 300.0 && f[i] <= 3000.0).collect();
    let mid_mean = |c: &[f64]| mean(&mid.iter().map(|&i| c[i]).collect::<Vec<f64>>());
    let first = mid_mean(&ch[0]);
    let levelled: Vec<Vec<f64>> = ch
        .iter()
        .map(|c| {
            let by = mid_mean(c) - first;
            c.iter().map(|v| v - by).collect()
        })
        .collect();
    Some(smooth(&std_down(&levelled), 1.0 / 3.0))
}

/// np.argmax: the first largest (the first NaN when there is one).
fn argmax(x: &[f64]) -> usize {
    let mut best = 0;
    for (i, v) in x.iter().enumerate() {
        if v.is_nan() {
            return i;
        }
        if *v > x[best] {
            best = i;
        }
    }
    best
}

/// np.argmin: the first smallest (the first NaN when there is one).
fn argmin(x: &[f64]) -> usize {
    let mut best = 0;
    for (i, v) in x.iter().enumerate() {
        if v.is_nan() {
            return i;
        }
        if *v < x[best] {
            best = i;
        }
    }
    best
}

/// Python's round(x) to a whole number (a half to the even one); Python's words for a value that has none.
pub(crate) fn whole(x: f64) -> Result<i64, String> {
    if x.is_nan() {
        Err("cannot convert float NaN to integer".to_owned())
    } else if x.is_infinite() {
        Err("cannot convert float infinity to integer".to_owned())
    } else {
        Ok(x.round_ties_even() as i64)
    }
}

/// Python's int(x): the whole part.
fn truncated(x: f64) -> Result<i64, String> {
    whole(x.trunc())
}

/// A moving average over a width in octaves on the curves' 1/48-octave grid (autoset._smooth).
pub(crate) fn smooth(y: &[f64], octaves: f64) -> Vec<f64> {
    let n = ((48.0 * octaves / 2.0).round_ties_even() as usize).max(1);
    moving_average(y, n)
}

/// The Q of a peak this many octaves wide (at least 1/1000 octave).
pub(crate) fn octaves_to_q(n: f64) -> f64 {
    let n = max_py(n, 1e-3);
    let p = std::hint::black_box(2f64).powf(std::hint::black_box(n));
    p.sqrt() / (p - 1.0)
}

/// Whether the scored range ends at your own Fit up to: you set it, or automatic settings are off.
fn own_top(cfg: &Value) -> bool {
    let auto = cfg.get("auto");
    let enabled = auto.and_then(|a| a.get("enabled")).is_none_or(py::truthy);
    let manual = auto.and_then(|a| a.get("manual")).and_then(Value::as_list);
    !enabled || manual.is_some_and(|m| m.iter().any(|p| p.as_str() == Some("scoring.band_hz.1")))
}

/// The highest frequency with data in a measurement file's text (autoset._file_top): the first number of each line
/// that has a second one, found as Python's regular expression
/// `^\s*([0-9]+(?:\.[0-9]+)?(?:[eE][+-]?\d+)?)[\s,;]+[-+0-9.]` (multi-line) finds it; 20 kHz when there is none.
pub fn file_top(text: &str) -> f64 {
    let chars: Vec<char> = text.chars().collect();
    let mut top = 0.0;
    let mut from = 0;
    loop {
        // (a match starts at the text's start or just after a line end, at or after where the last one ended)
        let start = if from == 0 {
            0
        } else {
            match chars.get(from - 1..).and_then(|rest| rest.iter().position(|&c| c == '\n')) {
                Some(p) => from + p,
                None => break,
            }
        };
        match number_at(&chars, start) {
            Ok((value, end)) => {
                if value > top {
                    top = value;
                }
                from = end;
            }
            // (every line start before where the spaces end has the same spaces to that point, so it fails the same
            // way: the search goes on after it. Going on from the next line instead read a run of blank lines again
            // from each of its lines, a time that grew as the square of the run, as 1.7.17's expression does)
            Err(spaces_end) => from = spaces_end + 1,
        }
    }
    if top == 0.0 { 20000.0 } else { top }
}

/// The match of _file_top's expression at a line's start: the number's value and where the match ends; Err with where
/// the spaces it starts with end when there is none.
fn number_at(c: &[char], start: usize) -> Result<(f64, usize), usize> {
    let mut i = start;
    while i < c.len() && base::words::is_space(c[i]) {
        i += 1;
    }
    let from = i;
    let ascii_digits = |i: &mut usize| {
        let s = *i;
        while *i < c.len() && c[*i].is_ascii_digit() {
            *i += 1;
        }
        *i > s
    };
    if !ascii_digits(&mut i) {
        return Err(from);
    }
    if i + 1 < c.len() && c[i] == '.' && c[i + 1].is_ascii_digit() {
        i += 1;
        ascii_digits(&mut i);
    }
    if i < c.len() && (c[i] == 'e' || c[i] == 'E') {
        let mut j = i + 1;
        if j < c.len() && (c[j] == '+' || c[j] == '-') {
            j += 1;
        }
        let digits = j;
        while j < c.len() && base::words::is_digit(c[j]) {
            j += 1;
        }
        if j > digits {
            i = j;
        }
    }
    let number: String = c[from..i].iter().collect();
    let gap = i;
    while i < c.len() && (base::words::is_space(c[i]) || c[i] == ',' || c[i] == ';') {
        i += 1;
    }
    if i == gap || i >= c.len() || !matches!(c[i], '-' | '+' | '0'..='9' | '.') {
        return Err(from);
    }
    Ok((py::float_of(&number).ok_or(from)?, i + 1))
}

/// What analyse depends on, as one key (autoset.analysis_key): sha1 of the curves' texts, the settings that shape
/// them, and the scored range where it counts (its start; its end when you set it or automatic settings are off),
/// as 1.7.17 makes it.
pub fn analysis_key(cfg: &Value, meas_texts: &[&str], target_text: &str) -> String {
    let auto = cfg.get("auto");
    let enabled = auto.and_then(|a| a.get("enabled")).is_none_or(py::truthy);
    let band = cfg.get("scoring").and_then(|s| s.get("band_hz")).and_then(Value::as_list);
    let at = |i: usize| band.and_then(|b| b.get(i)).cloned().unwrap_or_default();
    let blob = Value::List(vec![
        Value::List(meas_texts.iter().map(|&t| Value::from(t)).collect()),
        Value::from(target_text),
        cfg.get("site").cloned().unwrap_or_default(),
        cfg.get("target_adjust").cloned().unwrap_or_default(),
        at(0),
        if own_top(cfg) { at(1) } else { Value::Null },
        Value::Bool(enabled),
    ]);
    let text = pyjson::dumps(&blob, &Style { indent: None, sort_keys: true, ensure_ascii: true });
    Sha1::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}
