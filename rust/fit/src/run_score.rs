//! A result's scores (engines.score_result, rms_error, ear_error, ear_smooth) and the check of a fit range
//! (band_problem), each value worked out in NumPy's order, as the Python app does.

use curves::Filter;
use eqset::py::fmt_g;

use crate::numpy;
use crate::response::eq_gain;
use crate::run::RunCurves;

/// Why a fit range can't be used, in the words Calculate and the graph's note show (it needs 2 points of the curves),
/// or None. A range that touches no part of the curves has no curve data; one inside them that holds no point or 1
/// point (19,900 to 19,950 Hz lies between two points) is too narrow.
pub fn band_problem(freqs: &[f64], band: [f64; 2]) -> Option<String> {
    if freqs.iter().filter(|&&f| f >= band[0] && f <= band[1]).count() >= 2 {
        return None;
    }
    let (lo, hi) = (fmt_g(band[0]), fmt_g(band[1]));
    let min = freqs.iter().copied().fold(f64::INFINITY, f64::min);
    let max = freqs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Some(if freqs.is_empty() || band[1] < min || band[0] > max {
        format!(
            "Frequency range ({lo}\u{2013}{hi} Hz) has no curve data (curves cover 20 Hz\u{2013}20 kHz). Adjust the range."
        )
    } else {
        format!(
            "Frequency range ({lo}\u{2013}{hi} Hz) is too narrow and needs at least 2 curve points. Widen the range."
        )
    })
}

/// The RMS difference of a curve and the target over the fit range, dB. Err: band_problem's words, for a range with
/// fewer than 2 points.
pub fn rms_error(freqs: &[f64], eq: &[f64], target: &[f64], band: [f64; 2]) -> Result<f64, String> {
    let squares: Vec<f64> = (0..freqs.len())
        .filter(|&i| freqs[i] >= band[0] && freqs[i] <= band[1])
        .map(|i| {
            let d = eq[i] - target[i];
            d * d
        })
        .collect();
    if squares.len() < 2 {
        return Err(band_problem(freqs, band).unwrap_or_default());
    }
    Ok(numpy::mean(&squares).sqrt())
}

/// d averaged over 1 ERB around each frequency (Glasberg and Moore: the ear's frequency resolution), so a broad
/// difference counts in full and a narrow wiggle, which the ear blends with its neighbours, mostly doesn't. f rises.
pub fn ear_smooth(f: &[f64], d: &[f64]) -> Vec<f64> {
    let mut sums = Vec::with_capacity(d.len() + 1);
    sums.push(0.0);
    if let Some(&first) = d.first() {
        sums.push(first);
        for v in &d[1..] {
            sums.push(sums[sums.len() - 1] + v);
        }
    }
    f.iter()
        .map(|&fi| {
            let erb = 24.7 * (4.37 * fi / 1000.0 + 1.0);
            // (np.searchsorted: the first frequency at or above f − ERB/2, the first above f + ERB/2)
            let lo = f.partition_point(|&x| x < fi - erb / 2.0);
            let hi = f.partition_point(|&x| x <= fi + erb / 2.0);
            (sums[hi] - sums[lo]) / hi.saturating_sub(lo).max(1) as f64
        })
        .collect()
}

/// How far apart two curves sound, from their difference d (dB): over the fit range only, its average taken off
/// (that is volume, not tone: the pre-amp changes it anyway), smoothed to the ear's resolution; the largest of it and
/// the frequency where it is (no point in the range: 0 and none).
pub fn ear_error(f: &[f64], d: &[f64], band: [f64; 2]) -> (f64, Option<f64>) {
    let inside: Vec<usize> = (0..f.len()).filter(|&i| f[i] >= band[0] && f[i] <= band[1]).collect();
    if inside.is_empty() {
        return (0.0, None);
    }
    let fi: Vec<f64> = inside.iter().map(|&i| f[i]).collect();
    let di: Vec<f64> = inside.iter().map(|&i| d[i]).collect();
    let mean = numpy::mean(&di);
    let level: Vec<f64> = di.iter().map(|v| v - mean).collect();
    let s: Vec<f64> = ear_smooth(&fi, &level).iter().map(|v| v.abs()).collect();
    let i = argmax(&s);
    (s[i], Some(fi[i]))
}

/// np.argmax: the first largest value, or the first NaN.
fn argmax(s: &[f64]) -> usize {
    let mut best = 0;
    for i in 1..s.len() {
        if s[best].is_nan() {
            break;
        }
        if s[i].is_nan() || s[i] > s[best] {
            best = i;
        }
    }
    best
}

/// A result's scores (engines.score_result).
#[derive(Clone, Debug, PartialEq)]
pub struct Scores {
    /// The measurement with the EQ, on the grid.
    pub eq: Vec<f64>,
    pub preamp: f64,
    pub rms: f64,
    pub ear: f64,
    pub ear_at: Option<f64>,
    pub max_q: f64,
    pub max_boost: f64,
}

/// The scores of filters (switched-off ones left out by the caller) on the curves at the sample rate fs: the EQ'd
/// measurement, the pre-amp (minus the EQ's highest boost; 0 with no filters), the RMS error and the ear error over
/// the fit range, the largest Q (0 with no filters) and the largest boost (at least 0). Err: band_problem's words.
pub fn score(filters: &[Filter], curves: RunCurves, band: [f64; 2], fs: f64) -> Result<Scores, String> {
    let g = eq_gain(curves.f, filters, fs);
    let eq: Vec<f64> = curves.meas.iter().zip(&g).map(|(m, g)| m + g).collect();
    let preamp = if filters.is_empty() { 0.0 } else { -largest(&g) };
    let rms = rms_error(curves.f, &eq, curves.target, band)?;
    let off: Vec<f64> = eq.iter().zip(curves.target).map(|(e, t)| e - t).collect();
    let (ear, ear_at) = ear_error(curves.f, &off, band);
    // (Python's max keeps the first of equals and takes a value only when it is larger)
    let first_max =
        |start: f64, values: &mut dyn Iterator<Item = f64>| values.fold(start, |m, v| if v > m { v } else { m });
    let max_q = match filters.split_first() {
        Some((first, rest)) => first_max(first.q, &mut rest.iter().map(|f| f.q)),
        None => 0.0,
    };
    let max_boost = first_max(0.0, &mut filters.iter().map(|f| f.gain));
    Ok(Scores { eq, preamp, rms, ear, ear_at, max_q, max_boost })
}

/// np.max: the largest value, NaN when one is NaN.
fn largest(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::NEG_INFINITY, |m, v| if m.is_nan() || v.is_nan() { f64::NAN } else { m.max(v) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ears_resolution_around_each_frequency() {
        // (at 1 kHz an ERB is 132.639 Hz: 940 and 1060 Hz are within half of it, 930 and 1070 Hz aren't)
        let f = [930.0, 940.0, 1000.0, 1060.0, 1070.0];
        let s = ear_smooth(&f, &[100.0, 1.0, 2.0, 3.0, 100.0]);
        assert_eq!(s[2], 2.0);
        assert_eq!(ear_smooth(&[], &[]), Vec::<f64>::new());
        assert_eq!(argmax(&[1.0, 3.0, 3.0, f64::NAN, 5.0]), 3);
        assert_eq!(argmax(&[1.0, 3.0, 3.0]), 1);
    }

    #[test]
    fn no_point_in_the_range_is_no_error() {
        assert_eq!(ear_error(&[100.0, 200.0], &[1.0, 2.0], [300.0, 400.0]), (0.0, None));
        assert_eq!(
            rms_error(&[100.0, 200.0], &[1.0, 2.0], &[0.0, 0.0], [150.0, 400.0]).map_err(|e| e.len() > 20),
            Err(true)
        );
    }
}
