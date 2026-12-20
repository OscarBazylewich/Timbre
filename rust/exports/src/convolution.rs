//! The EQ as an impulse response (exports.impulse_response and wav_bytes): the filters played on one click, pre-amp
//! included, for convolution EQs (Viper4Android, JamesDSP, EasyEffects' Convolver, Roon, foobar2000, HQPlayer,
//! Equalizer APO's Convolution). Exactly the filters' sound, with no limit on their number, as long as the sound takes
//! to fall to -120 dB (65,536 samples at most, 1.4 s at 48 kHz). The filters run as SciPy's lfilter runs them.

use std::f64::consts::PI;

use eqset::py;

use crate::response::biquad;
use crate::{ExportError, Filter};

/// The first filter switched on and not at 0 dB that can't be made at this sample rate (at or above 0.49 × fs).
pub(crate) fn too_high(filters: &[Filter], fs: i64) -> Option<&Filter> {
    filters.iter().filter(|f| f.enabled && f.gain != 0.0).find(|f| f.freq >= 0.49 * fs as f64)
}

/// One filter run over a signal as SciPy's lfilter runs it (its direct form II transposed, step by step in its order;
/// it divides the coefficients by a0, which is 1 here).
fn lfilter([a1, a2, b0, b1, b2]: [f64; 5], x: &[f64]) -> Vec<f64> {
    let (mut z0, mut z1) = (0.0, 0.0);
    x.iter()
        .map(|&xn| {
            let y = z0 + b0 * xn;
            z0 = z1 + xn * b1 - y * a1;
            z1 = xn * b2 - y * a2;
            y
        })
        .collect()
}

/// Python's int.bit_length() of a place in the response.
fn bit_length(n: usize) -> u32 {
    usize::BITS - n.leading_zeros()
}

/// The filters switched on (and not at 0 dB) played on one click at `fs` Hz, the pre-amp included: None, said in
/// `notes`, when a filter is too high for `fs` or the result isn't a sound. It is cut to a power of two of at least
/// 4,096 samples past its last sample of 1e-6 or more (65,536 at most; 131,072 above 48 kHz); when it still rings
/// there, its last 1/16 fades out (cos²); one louder than full scale is lowered to it, and said.
pub fn impulse_response(
    filters: &[Filter],
    preamp: f64,
    fs: i64,
    notes: &mut Vec<String>,
) -> Result<Option<Vec<f64>>, ExportError> {
    if let Some(f) = too_high(filters, fs) {
        // (no setting changes the rate: 48000, eqset's FIXED)
        notes.push(format!("Skipped convolution file: filter at {} Hz is too high for {fs} Hz", py::fmt_g(f.freq)));
        return Ok(None);
    }
    let n = 1usize << (16 + usize::from(fs > 48000));
    let click = 10f64.powf(preamp / 20.0);
    if click.is_infinite() {
        // (Python's words when 10 ** x is too large for a float)
        return Err(ExportError::TooLarge("(34, 'Result too large')".to_owned()));
    }
    let mut h = vec![0.0; n];
    h[0] = click;
    for f in filters.iter().filter(|f| f.enabled && f.gain != 0.0) {
        h = lfilter(biquad(f.kind, f.freq, f.gain, f.q, fs as f64), &h);
    }
    if !h.iter().all(|x| x.is_finite()) {
        notes.push("Skipped convolution file: couldn't generate one from these filters".to_owned());
        return Ok(None);
    }
    let last = h.iter().rposition(|x| x.abs() >= 1e-6);
    let length = n.min(4096.max(1 << bit_length(last.unwrap_or(0))));
    h.truncate(length);
    if last.is_some_and(|l| l >= length - 1) {
        let k = length / 16;
        // (NumPy's linspace(0, pi / 2, k): i × step, its last exactly pi / 2)
        let step = (PI / 2.0) / (k - 1) as f64;
        for (i, x) in h[length - k..].iter_mut().enumerate() {
            let c = if i == k - 1 { PI / 2.0 } else { i as f64 * step }.cos();
            *x *= c * c;
        }
    }
    let peak = h.iter().map(|x| x.abs()).fold(f64::NEG_INFINITY, f64::max);
    if peak > 1.0 {
        // (can't happen with the EQ's own pre-amp, but a smaller one could clip)
        for x in &mut h {
            *x /= peak;
        }
        notes.push(format!(
            "Convolution file: lowered level by an extra {:.1} dB to prevent clipping",
            20.0 * peak.log10()
        ));
    }
    Ok(Some(h))
}

/// A WAV of the response: 32-bit float, stereo (both channels the same: the layout convolution EQs take most widely),
/// at `fs` Hz, with a "fact" chunk. Float, as 16 bits would round away the quiet, long tail of bass filters (0.2 dB
/// off at 20 Hz in a test of 1.7.17's).
pub fn wav_bytes(h: &[f64], fs: i64) -> Vec<u8> {
    let rate = fs as u32;
    let mut data = Vec::with_capacity(h.len() * 8);
    for &x in h {
        let sample = (x as f32).to_le_bytes();
        data.extend_from_slice(&sample);
        data.extend_from_slice(&sample);
    }
    // (IEEE float, 2 channels, the rate, bytes a second, 8 bytes a frame, 32 bits, no extra format bytes)
    let mut fmt = Vec::with_capacity(18);
    for part in [3u16.to_le_bytes(), 2u16.to_le_bytes()] {
        fmt.extend_from_slice(&part);
    }
    fmt.extend_from_slice(&rate.to_le_bytes());
    fmt.extend_from_slice(&rate.wrapping_mul(8).to_le_bytes());
    for part in [8u16, 32, 0] {
        fmt.extend_from_slice(&part.to_le_bytes());
    }
    let mut chunks = Vec::with_capacity(46 + data.len());
    chunks.extend_from_slice(b"fmt ");
    chunks.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
    chunks.extend_from_slice(&fmt);
    chunks.extend_from_slice(b"fact");
    chunks.extend_from_slice(&4u32.to_le_bytes());
    chunks.extend_from_slice(&(h.len() as u32).to_le_bytes());
    chunks.extend_from_slice(b"data");
    chunks.extend_from_slice(&(data.len() as u32).to_le_bytes());
    chunks.extend_from_slice(&data);
    let mut out = Vec::with_capacity(12 + chunks.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(4 + chunks.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(&chunks);
    out
}
