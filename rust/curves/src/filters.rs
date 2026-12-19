//! Peak and shelf filters: their coefficients and what they do to a curve, in dB. BEHAVIOUR.md section 5.

use serde::{Deserialize, Serialize};

use crate::number::hold;

/// One filter as the app stores it: "PK" (peak), "LSQ" (low shelf) or "HSQ" (high shelf), its frequency in Hz,
/// its gain in dB and its Q.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    #[serde(rename = "type")]
    pub kind: String,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
}

impl Filter {
    pub fn new(kind: &str, freq: f64, gain: f64, q: f64) -> Self {
        Filter { kind: kind.to_owned(), freq, gain, q }
    }
}

/// A biquad's coefficients divided by a0: [a1, a2, b0, b1, b2] (a0 is then 1).
pub type Coefficients = [f64; 5];

/// The sample rate a filter is worked out at: 48 kHz when none (0 or not a number) is given.
pub fn rate_or_default(rate: f64) -> f64 {
    if rate == 0.0 || rate.is_nan() {
        48000.0
    } else {
        rate
    }
}

/// The filter's coefficients, from the Audio EQ Cookbook; None when it does nothing (a frequency, gain or Q of 0
/// or not a number, or another type).
pub fn coefficients(f: &Filter, rate: f64) -> Option<Coefficients> {
    let usable = |x: f64| x != 0.0 && !x.is_nan();
    if !(usable(f.freq) && usable(f.gain) && usable(f.q)) {
        return None;
    }
    let shelf = match f.kind.as_str() {
        "PK" => None,
        "LSQ" => Some(false),
        "HSQ" => Some(true),
        _ => return None,
    };
    let rel = hold(f.freq / rate_or_default(rate), 1e-6, 1.0);
    let q = hold(f.q, 1e-4, 1000.0);
    let gain = hold(f.gain, -40.0, 40.0);
    let w0 = 2.0 * std::f64::consts::PI * rel;
    let (sin, cos) = (w0.sin(), w0.cos());
    let amp = 10f64.powf(gain / 40.0);
    let alpha = sin / (2.0 * q);
    let [a0, a1, a2, b0, b1, b2] = match shelf {
        None => [1.0 + alpha / amp, -2.0 * cos, 1.0 - alpha / amp, 1.0 + alpha * amp, -2.0 * cos, 1.0 - alpha * amp],
        Some(high) => {
            let m = 2.0 * amp.sqrt() * alpha;
            let m = if m.is_nan() { 0.0 } else { m };
            // a high shelf is the low shelf with the cosine's sign turned round
            let c = if high { -cos } else { cos };
            let s = if high { -1.0 } else { 1.0 };
            [
                (amp + 1.0) + (amp - 1.0) * c + m,
                s * -2.0 * ((amp - 1.0) + (amp + 1.0) * c),
                (amp + 1.0) + (amp - 1.0) * c - m,
                amp * ((amp + 1.0) - (amp - 1.0) * c + m),
                s * 2.0 * amp * ((amp - 1.0) - (amp + 1.0) * c),
                amp * ((amp + 1.0) - (amp - 1.0) * c - m),
            ]
        }
    };
    Some([a1 / a0, a2 / a0, b0 / a0, b1 / a0, b2 / a0])
}

/// What filters with these coefficients do at each frequency, in dB (added up in order).
pub fn response_db(freqs: &[f64], coeffs: &[Coefficients], rate: f64) -> Vec<f64> {
    let rate = rate_or_default(rate);
    let mut out = vec![0.0; freqs.len()];
    for &[a1, a2, b0, b1, b2] in coeffs {
        let a0 = 1.0;
        for (g, &f) in out.iter_mut().zip(freqs) {
            let w = 2.0 * std::f64::consts::PI * f / rate;
            let p = 4.0 * (w / 2.0).sin().powi(2);
            let part = |c0: f64, c1: f64, c2: f64| {
                (c0 + c1 + c2).powi(2) + (c0 * c2 * p - (c1 * (c0 + c2) + 4.0 * c0 * c2)) * p
            };
            *g += 10.0 * part(b0, b1, b2).log10() - 10.0 * part(a0, a1, a2).log10();
        }
    }
    out
}

/// The filters' dB at each frequency.
pub fn filters_db(freqs: &[f64], filters: &[Filter], rate: f64) -> Vec<f64> {
    let coeffs: Vec<Coefficients> = filters.iter().filter_map(|f| coefficients(f, rate)).collect();
    response_db(freqs, &coeffs, rate)
}

/// The highest of the values, the way the GraphicEQ text finds it (a NaN takes over until a number follows it).
pub(crate) fn running_max(values: &[f64]) -> f64 {
    values.iter().fold(f64::NEG_INFINITY, |acc, &v| if acc > v { acc } else { v })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peak_peaks_at_its_frequency() {
        let db = filters_db(&[100.0, 1000.0, 10000.0], &[Filter::new("PK", 1000.0, 6.0, 1.0)], 48000.0);
        assert!((db[1] - 6.0).abs() < 1e-9, "{db:?}");
        assert!(db[0] < 0.5 && db[2] < 0.5);
    }

    #[test]
    fn shelves_lift_their_side() {
        let low = filters_db(&[20.0, 20000.0], &[Filter::new("LSQ", 200.0, 5.0, 0.7)], 48000.0);
        let high = filters_db(&[20.0, 20000.0], &[Filter::new("HSQ", 2000.0, 5.0, 0.7)], 48000.0);
        assert!((low[0] - 5.0).abs() < 0.05 && low[1].abs() < 0.05, "{low:?}");
        assert!(high[0].abs() < 0.05 && (high[1] - 5.0).abs() < 0.1, "{high:?}");
    }

    #[test]
    fn a_filter_of_zero_or_another_type_does_nothing() {
        assert!(coefficients(&Filter::new("PK", 1000.0, 0.0, 1.0), 48000.0).is_none());
        assert!(coefficients(&Filter::new("XX", 1000.0, 3.0, 1.0), 48000.0).is_none());
        assert!(coefficients(&Filter::new("PK", f64::NAN, 3.0, 1.0), 48000.0).is_none());
    }
}
