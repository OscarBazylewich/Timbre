//! The app's own filter maths, as 1.7.17's engines.py works it out with NumPy: a filter's coefficients
//! (engines.biquad, the Audio EQ Cookbook's peak and shelves divided by a0) and what filters do to a curve in dB
//! (engines.eq_gain). The notes of Save filters and the convolution WAV use them. Each step is the same arithmetic in
//! the same order as NumPy's, with the C library's sin, cos, log10 and pow, which NumPy uses here too, so the numbers
//! come out the same (curves' own filter formulas are the GraphicEQ text's, which hold the values in other ranges).

use std::f64::consts::PI;
use std::sync::OnceLock;

use crate::{Filter, Kind};

/// The coefficients of one filter divided by a0: [a1, a2, b0, b1, b2].
pub fn biquad(kind: Kind, fc: f64, gain: f64, q: f64, fs: f64) -> [f64; 5] {
    let w0 = 2.0 * PI * fc / fs;
    let a = 10f64.powf(gain / 40.0);
    let alpha = w0.sin() / (2.0 * q);
    let cos = w0.cos();
    if kind == Kind::Pk {
        let a0 = 1.0 + alpha / a;
        return [
            -2.0 * cos / a0,
            (1.0 - alpha / a) / a0,
            (1.0 + alpha * a) / a0,
            -2.0 * cos / a0,
            (1.0 - alpha * a) / a0,
        ];
    }
    let am = 2.0 * a.sqrt() * alpha;
    if kind == Kind::Lsq {
        let a0 = (a + 1.0) + (a - 1.0) * cos + am;
        [
            -2.0 * ((a - 1.0) + (a + 1.0) * cos) / a0,
            ((a + 1.0) + (a - 1.0) * cos - am) / a0,
            a * ((a + 1.0) - (a - 1.0) * cos + am) / a0,
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos) / a0,
            a * ((a + 1.0) - (a - 1.0) * cos - am) / a0,
        ]
    } else {
        let a0 = (a + 1.0) - (a - 1.0) * cos + am;
        [
            2.0 * ((a - 1.0) - (a + 1.0) * cos) / a0,
            ((a + 1.0) - (a - 1.0) * cos - am) / a0,
            a * ((a + 1.0) + (a - 1.0) * cos + am) / a0,
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos) / a0,
            a * ((a + 1.0) + (a - 1.0) * cos - am) / a0,
        ]
    }
}

/// What the filters switched on do at each frequency, in dB, added up in their order. A filter whose frequency,
/// gain or Q is 0 does nothing.
pub fn eq_gain(freqs: &[f64], filters: &[Filter], fs: f64) -> Vec<f64> {
    let mut g = vec![0.0; freqs.len()];
    for f in filters.iter().filter(|f| f.enabled && f.freq != 0.0 && f.gain != 0.0 && f.q != 0.0) {
        let [a1, a2, b0, b1, b2] = biquad(f.kind, f.freq, f.gain, f.q, fs);
        // (NumPy squares a single number with the C library's pow, which can differ from x * x in the last bit)
        let top_sum = (b0 + b1 + b2).powf(2.0);
        let top_mid = b1 * (b0 + b2) + 4.0 * b0 * b2;
        let bottom_sum = (1.0 + a1 + a2).powf(2.0);
        let bottom_mid = a1 * (1.0 + a2) + 4.0 * a2;
        let b0b2 = b0 * b2;
        for (x, &hz) in g.iter_mut().zip(freqs) {
            let s = (PI * hz / fs).sin();
            let phi = 4.0 * (s * s);
            let top = top_sum + (b0b2 * phi - top_mid) * phi;
            let bottom = bottom_sum + (a2 * phi - bottom_mid) * phi;
            *x += 10.0 * (top / bottom).log10();
        }
    }
    g
}

/// The notes' 1,000 frequencies from 20 Hz to 20 kHz, evenly spaced on a log scale (NumPy's geomspace, its ends
/// exact).
pub fn note_grid() -> &'static [f64] {
    static GRID: OnceLock<Vec<f64>> = OnceLock::new();
    GRID.get_or_init(|| {
        let (start, stop) = (20f64.log10(), 20000f64.log10());
        let step = (stop - start) / 999.0;
        let mut grid: Vec<f64> = (0..1000).map(|i| 10f64.powf(f64::from(i) * step + start)).collect();
        grid[0] = 20.0;
        grid[999] = 20000.0;
        grid
    })
}
