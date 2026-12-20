//! What the audio tests share: the recorded fixture, filters from it, and what a sound measures, made as the recorder
//! (rust\tools\record_audio_fixtures.py) measures Python's sound: the RMS level of each block and of each third-octave
//! band (a band-pass biquad of Q 4.32 run as SciPy's lfilter runs it).

#![allow(dead_code)]

use std::path::Path;

use audio::{Frames, Version};
use base::pyjson::Value;
use eqtext::EqFilter;

pub fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("audio.json"))
}

pub fn part(name: &str) -> &'static Value {
    fx().get(name).unwrap_or_else(|| panic!("the fixture has no {name}"))
}

pub fn list(v: &Value) -> &Vec<Value> {
    v.as_list().expect("a list in the fixture")
}

pub fn text(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

pub fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("the fixture has no {key} here"))
}

/// A recorded number (NaN and the infinities recorded as their words).
pub fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("NaN") => f64::NAN,
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => v.as_f64().expect("a number in the fixture"),
    }
}

pub fn numbers(v: &Value) -> Vec<f64> {
    list(v).iter().map(number).collect()
}

/// A filter as the app keeps it ({"type", "freq", "gain", "q", "enabled"?}).
pub fn filter(v: &Value) -> EqFilter {
    EqFilter {
        kind: text(field(v, "type")).to_owned(),
        freq: number(field(v, "freq")),
        gain: number(field(v, "gain")),
        q: number(field(v, "q")),
        enabled: v.get("enabled").and_then(Value::as_bool).unwrap_or(true),
    }
}

pub fn filters(v: &Value) -> Vec<EqFilter> {
    list(v).iter().map(filter).collect()
}

/// Versions from [[key, filters], …].
pub fn versions(v: &Value) -> Vec<Version> {
    list(v)
        .iter()
        .map(|pair| {
            let pair = list(pair);
            Version { key: text(&pair[0]).to_owned(), filters: filters(&pair[1]) }
        })
        .collect()
}

pub fn pk(freq: f64, gain: f64, q: f64) -> EqFilter {
    EqFilter { kind: "PK".to_owned(), freq, gain, q, enabled: true }
}

pub fn version(key: &str, filters: &[EqFilter]) -> Version {
    Version { key: key.to_owned(), filters: filters.to_vec() }
}

/// The RMS of these samples (0 for none).
pub fn rms(x: impl IntoIterator<Item = f64>) -> f64 {
    let (mut sum, mut n) = (0.0, 0usize);
    for v in x {
        sum += v * v;
        n += 1;
    }
    if n == 0 { 0.0 } else { (sum / n as f64).sqrt() }
}

/// test_audio.py's rms: a sound's level in dB.
pub fn rms_db(x: impl IntoIterator<Item = f64>) -> f64 {
    20.0 * (rms(x) + 1e-12).log10()
}

/// One ear of a sound, as numbers.
pub fn ear(y: &Frames, which: usize) -> Vec<f64> {
    y.iter().map(|f| f64::from(f[which])).collect()
}

/// The RMS of each block of a stereo sound: [left, right] each.
pub fn blocks(y: &Frames, block: usize) -> Vec<[f64; 2]> {
    if block == 0 {
        return Vec::new();
    }
    y.chunks(block).map(|b| [rms(b.iter().map(|f| f64::from(f[0]))), rms(b.iter().map(|f| f64::from(f[1])))]).collect()
}

/// The band-pass biquad at fc (the Audio EQ Cookbook's, 0 dB at its peak): ([b0, b1, b2], [1, a1, a2]).
pub fn band_filter(fc: f64, rate: f64, q: f64) -> ([f64; 3], [f64; 3]) {
    let w0 = 2.0 * std::f64::consts::PI * fc / rate;
    let alpha = w0.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    ([alpha / a0, 0.0, -alpha / a0], [1.0, -2.0 * w0.cos() / a0, (1.0 - alpha) / a0])
}

/// A second-order filter run as SciPy's lfilter runs it, from silence.
pub fn lfilter2(b: [f64; 3], a: [f64; 3], x: &[f64]) -> Vec<f64> {
    let (mut z0, mut z1) = (0.0, 0.0);
    x.iter()
        .map(|&v| {
            let y = z0 + b[0] * v;
            z0 = z1 + v * b[1] - y * a[1];
            z1 = v * b[2] - y * a[2];
            y
        })
        .collect()
}

/// The recorded bands' centres and Q.
pub fn band_centres() -> (Vec<f64>, f64) {
    (numbers(part("bands")), number(part("band q")))
}

/// The RMS level of one ear in each third-octave band.
pub fn bands(x: &[f64], rate: f64) -> Vec<f64> {
    let (centres, q) = band_centres();
    centres
        .iter()
        .map(|&fc| {
            let (b, a) = band_filter(fc, rate, q);
            rms(lfilter2(b, a, x))
        })
        .collect()
}

/// The largest difference between two levels in dB (both above `floor`, linear; below it, the absolute difference
/// counts, in dB of the floor).
pub fn worst_db(got: &[f64], want: &[f64], floor: f64) -> f64 {
    if got.len() != want.len() {
        return f64::INFINITY;
    }
    got.iter()
        .zip(want)
        .map(
            |(&g, &w)| {
                if g <= floor && w <= floor { 0.0 } else { (20.0 * (g.max(floor) / w.max(floor)).log10()).abs() }
            },
        )
        .fold(0.0, f64::max)
}
