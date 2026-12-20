//! One task grown (engines._grow_run): within one boost limit and one Q limit, the EQ grown one filter at a time
//! from 1 to the most filters. Each new filter goes where the error, averaged over a third of an octave, is largest
//! within the filters' range (at most 16 kHz); the 2 largest places at least half an octave apart are tried, each
//! starting with the error's size there as its gain and the error's width as its Q; then every filter is fitted
//! again (bounded least squares, 600 steps at most) and the better of the places kept. Shelves start at 105 Hz and
//! 10 kHz, 0 dB, Q 0.7. Each count of the task is a result.
//!
//! The run around a task follows it through a `Watch`: it can end the task before a count (another task reached the
//! target with fewer filters), after a kept count (it sounds the same as the target, or more filters stopped
//! helping), and at any least-squares step (Cancel, or another task failed).

use std::collections::BTreeMap;

use curves::Filter;

use crate::data::FitData;
use crate::fast::FastModel;
use crate::lsq::{Fitter, Halt, least_squares};
use crate::model::{self, Model};
use crate::numpy::{self, sign};
use crate::params::{bounds, params_to_filters};
use crate::response::Kind;
use crate::task::Task;

/// The places tried for each new filter, the app's method's.
pub const GROW_TRIES: usize = 2;
/// The most residuals of one fit (it starts close: the filters before are fitted already).
pub const GROW_NFEV: usize = 600;
/// The new filter's place is at most this high (Hz).
const PLACE_TOP: f64 = 16000.0;

/// How a task's fits are worked out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Method {
    /// The Python app's method, ported: its EQs (the main session's T5).
    #[default]
    Scipy,
    /// The trial's faster method (rust-fit): derivatives from the filters' formula, each fit stopped at a relative
    /// change of 1e-4, 4 places tried; other EQs. On the bench's 4,608 peaking EQs (measured 2026-12-20 on 8 threads):
    /// 0.012 dB lower error than Python's on average, 108 worse by more than 0.05 dB, 512 better, in 5.5 s, where the
    /// app's method takes about 5 minutes. Peaking filters only: a task with shelves is fitted the app's way. The app
    /// doesn't use it (T5).
    Fast,
}

impl Method {
    fn tries(self) -> usize {
        match self {
            Method::Scipy => GROW_TRIES,
            Method::Fast => 4,
        }
    }

    fn tol(self) -> f64 {
        match self {
            Method::Scipy => 1e-8,
            Method::Fast => 1e-4,
        }
    }
}

/// A task's results: each count kept, with its filters as the app keeps them.
pub type ByCount = BTreeMap<usize, Vec<Filter>>;

/// Why a task or a run has no results.
#[derive(Clone, Debug, PartialEq)]
pub enum FitError {
    /// The run asked its fits to stop (Cancel), or another task failed.
    Stopped,
    /// A fit failed (a fault of the code): what it said.
    Failed(String),
}

impl std::fmt::Display for FitError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FitError::Stopped => out.write_str("stopped"),
            FitError::Failed(words) => out.write_str(words),
        }
    }
}

impl std::error::Error for FitError {}

/// What the run around a task asks of it as it grows (each call from the task's own thread). Every answer has a
/// default: a task left alone makes every count.
pub trait Watch {
    /// Whether every fit should stop now (Cancel, or another task failed): read before every least-squares step.
    fn stopped(&self) -> bool {
        false
    }
    /// Before the fit of n filters: false ends the task there.
    fn go_on(&mut self, _n: usize) -> bool {
        true
    }
    /// The fit of n filters is done (kept or not).
    fn fitted(&mut self, _n: usize) {}
    /// A count kept as a result, with its filters: false ends the task after it.
    fn kept(&mut self, _n: usize, _filters: &[Filter]) -> bool {
        true
    }
    /// The task's end, with the number of fits it made (also when it was stopped or failed).
    fn ended(&mut self, _fitted: usize) {}
}

/// A watch that lets a task make every count.
pub struct Every;

impl Watch for Every {}

/// The task grown: its counts' filters. Err only when the watch stopped it.
pub fn grow(data: &FitData, task: &Task, method: Method, watch: &mut dyn Watch) -> Result<ByCount, FitError> {
    let mut fitted = 0;
    let out = grow_counted(data, task, method, watch, &mut fitted);
    watch.ended(fitted);
    out
}

fn grow_counted(
    data: &FitData,
    task: &Task,
    method: Method,
    watch: &mut dyn Watch,
    fitted: &mut usize,
) -> Result<ByCount, FitError> {
    let fb = &data.fb;
    let mut out = ByCount::new();
    let Some(&top) = task.counts.iter().max() else { return Ok(out) };
    let lows = usize::from(task.shelves.low);
    let highs = usize::from(task.shelves.high);
    // (the shelves' parameters as they start; then as each fit leaves them)
    let mut low: Vec<f64> = if task.shelves.low { vec![105f64.log10(), 0.0, 0.7f64.ln()] } else { Vec::new() };
    let mut high: Vec<f64> = if task.shelves.high { vec![10000f64.log10(), 0.0, 0.7f64.ln()] } else { Vec::new() };
    let mut peaks: Vec<f64> = Vec::new();
    let within = start_range(fb, task);
    let windows = third_octave(fb);
    let method = if lows + highs > 0 { Method::Scipy } else { method };
    for n in 1..=top {
        if !watch.go_on(n) {
            break;
        }
        let kinds = kinds(lows, n, highs);
        let (lb, ub, scale) = bounds(&kinds, task);
        let before: Vec<f64> = [&low[..], &peaks, &high].concat();
        let err = if before.is_empty() {
            data.d0.clone()
        } else {
            model::error(data, &kinds_before(lows, n, highs), &before)
        };
        let sm = smoothed(&windows, &err);
        let mut best: Option<crate::lsq::Solution> = None;
        for i in places(fb, &sm, &within, method.tries()) {
            let (fc, gain, q) = new_filter(fb, &sm, i, task);
            let start: Vec<f64> = [&low[..], &peaks, &[fc, gain, q], &high].concat();
            let x0: Vec<f64> = (0..start.len()).map(|k| start[k].max(lb[k] + 1e-9).min(ub[k] - 1e-9)).collect();
            let mut fitter: Box<dyn Fitter> = match method {
                Method::Scipy => Box::new(Model::new(data, &kinds, task.fight)),
                Method::Fast => Box::new(FastModel::new(data, n, task.fight)),
            };
            let stop = || watch.stopped();
            match least_squares(&mut *fitter, &x0, &lb, &ub, &scale, GROW_NFEV, method.tol(), &stop) {
                Ok(s) => {
                    if s.cost.is_finite() && best.as_ref().is_none_or(|b| s.cost < b.cost) {
                        best = Some(s);
                    }
                }
                // (numerical trouble at this place: the other place still counts)
                Err(Halt::Trouble) => {}
                Err(Halt::Stopped) => return Err(FitError::Stopped),
            }
        }
        let Some(best) = best else { break };
        low = best.x[..3 * lows].to_vec();
        peaks = best.x[3 * lows..3 * (lows + n)].to_vec();
        high = best.x[3 * (lows + n)..].to_vec();
        *fitted += 1;
        watch.fitted(n);
        if !task.counts.contains(&n) {
            continue;
        }
        let filters = params_to_filters(&kinds, &best.x, Some(&lb), Some(&ub));
        let go_on = watch.kept(n, &filters);
        out.insert(n, filters);
        if !go_on {
            break;
        }
    }
    Ok(out)
}

/// The types of a fit of n peaking filters with these shelves: the low shelf first, the high one last.
fn kinds(lows: usize, n: usize, highs: usize) -> Vec<Kind> {
    [vec![Kind::LowShelf; lows], vec![Kind::Peak; n], vec![Kind::HighShelf; highs]].concat()
}

/// The types of the filters before the n-th peaking filter.
fn kinds_before(lows: usize, n: usize, highs: usize) -> Vec<Kind> {
    kinds(lows, n - 1, highs)
}

/// Where a new filter may start: the scored range's frequencies within Filters from–to and at most 16 kHz; all of
/// them when none is.
fn start_range(fb: &[f64], task: &Task) -> Vec<bool> {
    let within: Vec<bool> = fb.iter().map(|&f| f >= task.freq_low && f <= task.freq_high.min(PLACE_TOP)).collect();
    if within.contains(&true) { within } else { vec![true; fb.len()] }
}

/// For each frequency of the scored range, the frequencies within a sixth of an octave of it, and 1 / their number
/// (engines._third_octave: each row of the matrix that averages over a third of an octave). The frequencies rise, so
/// each row's are the ones next to it.
fn third_octave(fb: &[f64]) -> Vec<(std::ops::Range<usize>, f64)> {
    let near = |i: usize, j: usize| (fb[j] / fb[i]).log2().abs() <= 1.0 / 6.0;
    (0..fb.len())
        .map(|i| {
            let (mut a, mut c) = (i, i + 1);
            while a > 0 && near(i, a - 1) {
                a -= 1;
            }
            while c < fb.len() && near(i, c) {
                c += 1;
            }
            (a..c, 1.0 / (c - a) as f64)
        })
        .collect()
}

/// The error averaged over a third of an octave around each frequency (third_octave's matrix times the error).
fn smoothed(windows: &[(std::ops::Range<usize>, f64)], err: &[f64]) -> Vec<f64> {
    windows.iter().map(|(range, w)| err[range.clone()].iter().fold(0.0, |s, e| s + w * e)).collect()
}

/// Where the new filter is tried: the frequencies where the smoothed error is largest within the filters' range,
/// each more than half an octave from the ones before, at most `tries` of them.
fn places(fb: &[f64], sm: &[f64], within: &[bool], tries: usize) -> Vec<usize> {
    let size = |i: usize| if within[i] { sm[i].abs() } else { 0.0 };
    let mut order: Vec<usize> = (0..fb.len()).collect();
    order.sort_by(|&a, &b| size(b).partial_cmp(&size(a)).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<usize> = Vec::new();
    for i in order {
        if out.len() >= tries {
            break;
        }
        if within[i] && out.iter().all(|&j| (fb[i] / fb[j]).log2().abs() > 0.5) {
            out.push(i);
        }
    }
    out
}

/// The new filter at the frequency fb[i] (its parameters: log10 Hz, dB, ln Q): the smoothed error's size there as
/// its gain (turned round), and as wide as the error stays above half of it on that side of 0 dB (at least a fifth
/// of an octave), within the task's limits.
fn new_filter(fb: &[f64], sm: &[f64], i: usize, task: &Task) -> (f64, f64, f64) {
    let half = |j: usize| sm[j].abs() > sm[i].abs() / 2.0 && sign(sm[j]) == sign(sm[i]);
    let (mut a, mut c) = (i, i);
    while a > 0 && half(a - 1) {
        a -= 1;
    }
    while c + 1 < fb.len() && half(c + 1) {
        c += 1;
    }
    let bw = numpy::pow(2.0, 0.2f64.max((fb[c] / fb[a]).log2()));
    let q = task.q_max.min(task.q_min.max(bw.sqrt() / (bw - 1.0)));
    let gain = task.gain_max.min(task.gain_min.max(-sm[i]));
    (fb[i].log10(), gain, q.ln())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 41 frequencies an octave: a sixth of an octave is 6.8 of them, half an octave 20.5.
    fn grid() -> Vec<f64> {
        (0..97).map(|i| 20.0 * 2f64.powf(i as f64 / 41.0)).collect()
    }

    #[test]
    fn a_third_of_an_octave_around_each_frequency() {
        let windows = third_octave(&grid());
        assert_eq!(windows[0], (0..7, 1.0 / 7.0));
        assert_eq!(windows[40], (34..47, 1.0 / 13.0));
        let sm = smoothed(&windows, &[2.0; 97]);
        assert!(sm.iter().all(|v| (v - 2.0).abs() < 1e-12), "{sm:?}");
    }

    #[test]
    fn places_half_an_octave_apart_within_the_range() {
        let fb = grid();
        let mut sm = vec![0.0; 97];
        (sm[10], sm[12], sm[60], sm[90]) = (-5.0, 4.0, 3.0, 9.0);
        let within: Vec<bool> = (0..97).map(|i| i < 80).collect();
        // (90 is out of range; 12 is within half an octave of 10; 31 is the first past it from both)
        assert_eq!(places(&fb, &sm, &within, 2), vec![10, 60]);
        assert_eq!(places(&fb, &sm, &within, 4), vec![10, 60, 31]);
    }

    fn task(freq_low: f64, freq_high: f64) -> Task {
        Task {
            counts: vec![1],
            freq_low,
            freq_high,
            gain_min: -12.0,
            gain_max: 12.0,
            q_min: 0.5,
            q_max: 5.0,
            shelves: crate::task::Shelves {
                low: false,
                high: false,
                low_freq: [20.0, 400.0],
                high_freq: [1000.0, 16000.0],
            },
            fight: 0.01,
        }
    }

    #[test]
    fn a_new_filter_starts_at_16_khz_at_most() {
        // (Filters from–to reaches 20 kHz and the error is largest at 18 kHz: the new filter starts where the error is
        // largest up to 16 kHz. A range wholly above 16 kHz leaves every frequency open, as the app's does)
        let fb: Vec<f64> = (0..28).map(|i| 4000.0 * 2f64.powf(i as f64 / 12.0)).collect();
        assert_eq!((fb[24], fb[26].round()), (16000.0, 17959.0));
        let within = start_range(&fb, &task(20.0, 20000.0));
        assert_eq!(within, (0..28).map(|i| i <= 24).collect::<Vec<_>>());
        let mut sm = vec![0.0; 28];
        (sm[10], sm[24], sm[26]) = (3.0, -5.0, 9.0);
        assert_eq!(places(&fb, &sm, &within, 2), vec![24, 10]);
        assert_eq!(start_range(&fb, &task(17000.0, 20000.0)), vec![true; 28]);
    }
}
