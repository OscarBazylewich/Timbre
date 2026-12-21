//! What every fit of a run works on (engines.bestfit_worker_init): the scored range's frequencies and those above it
//! up to 20 kHz, the measurement and the target in the scored range, the sample rate and the penalties.

use eqset::settings::Rules;

use crate::response::phi;

/// The penalties a run's fits share (the one for filters that fight is each task's own).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Penalties {
    /// best_fit.gain_penalty: a filter's gain costs this much (no needlessly large gains).
    pub gain: f64,
    /// best_fit.treble_guard: how much the EQ's average above the scored range counts (kept near 0 dB there).
    pub treble_guard: f64,
}

/// A run's curves as its fits see them.
#[derive(Clone, Debug)]
pub struct FitData {
    /// The frequencies of the scored range (Fit from to Fit up to): the error is worked out on these.
    pub fb: Vec<f64>,
    /// The frequencies above it, to the top of Fit up to's range (20 kHz): the guard's.
    pub fa: Vec<f64>,
    /// phi of fb, then of fa (every filter is worked out on both in one go).
    pub phi: Vec<f64>,
    /// The measurement and the target on fb.
    pub mb: Vec<f64>,
    pub tb: Vec<f64>,
    /// The measurement minus the target on fb: the error with no EQ.
    pub d0: Vec<f64>,
    /// The sample rate (Hz).
    pub fs: f64,
    pub penalties: Penalties,
}

/// Where the guard above the scored range ends: the top of Fit up to's range (engines.GUARD_TOP). The curves' grid has
/// one more point (about 20.2 kHz), past every file's data: guarded, a fit that had to boost the top edge spent a
/// filter cutting that one point back to 0 dB.
pub fn guard_top() -> f64 {
    Rules::this_pc().limit("scoring.band_hz.1").map_or(20000.0, |l| l.max.f64())
}

impl FitData {
    /// The data of curves on the frequencies `f` (the grid), scored from band[0] to band[1] Hz.
    pub fn new(f: &[f64], meas: &[f64], target: &[f64], band: [f64; 2], fs: f64, penalties: Penalties) -> FitData {
        let top = guard_top();
        let scored: Vec<usize> = (0..f.len()).filter(|&i| f[i] >= band[0] && f[i] <= band[1]).collect();
        let fb: Vec<f64> = scored.iter().map(|&i| f[i]).collect();
        let fa: Vec<f64> = f.iter().copied().filter(|&v| v > band[1] && v <= top).collect();
        let mb: Vec<f64> = scored.iter().map(|&i| meas[i]).collect();
        let tb: Vec<f64> = scored.iter().map(|&i| target[i]).collect();
        FitData {
            phi: fb.iter().chain(&fa).map(|&v| phi(v, fs)).collect(),
            d0: mb.iter().zip(&tb).map(|(m, t)| m - t).collect(),
            fb,
            fa,
            mb,
            tb,
            fs,
            penalties,
        }
    }

    /// How many frequencies the scored range holds.
    pub fn nb(&self) -> usize {
        self.fb.len()
    }

    /// How many frequencies are above it, to 20 kHz.
    pub fn na(&self) -> usize {
        self.fa.len()
    }
}
