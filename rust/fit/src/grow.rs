//! One task grown (engines._grow_run): within one boost limit and one Q limit, the EQ grown one filter at a time
//! from 1 to the most filters. Each new filter goes where the error, averaged over a third of an octave, is largest
//! within the filters' range (at most 16 kHz); the 2 largest places at least half an octave apart are tried, each
//! starting with the error's size there as its gain and the error's width as its Q; then every filter is fitted
//! again (bounded least squares, 600 steps at most) and the better of the places kept. Shelves start at 105 Hz and
//! 10 kHz, 0 dB, Q 0.7. Each count of the task is a result. That is 1.7.17's method (`Method::Scipy`); the app's
//! (`Method::Best`) grows the same way with more starts and moves: best.rs.
//!
//! The run around a task follows it through a `Watch`: it can end the task before a count (another task reached the
//! target with fewer filters), after a kept count (it sounds the same as the target, or more filters stopped
//! helping), and at any least-squares step (Cancel, or another task failed).

use std::collections::BTreeMap;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use curves::Filter;

use crate::data::FitData;
use crate::fast::FastModel;
use crate::lsq::{Fitter, Halt, Solution, least_squares};
use crate::model::{self, Model};
use crate::numpy::{self, sign};
use crate::params::{bounds, params_to_filters};
use crate::response::Kind;
use crate::task::Task;

/// The places tried for each new filter, 1.7.17's method's.
pub const GROW_TRIES: usize = 2;
/// The most residuals of one fit (it starts close: the filters before are fitted already).
pub const GROW_NFEV: usize = 600;
/// The new filter's place is at most this high (Hz).
pub(crate) const PLACE_TOP: f64 = 16000.0;

/// How a task's fits are worked out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Method {
    /// The app's method (best.rs): the fit-method study's winner, U-p4g2-1e4-all-r2 (the owner's decision of
    /// 2026-12-21; reports\fit-methods-2026-12-20\README.md). Its EQs are the study harness's, but those its rounding
    /// finish left with near twins that the saving merges (best.rs).
    #[default]
    Best,
    /// The Python app 1.7.17's method, ported: its EQs (the main session's T5), kept to compare with.
    Scipy,
    /// The trial's faster method (rust-fit): derivatives from the filters' formula, each fit stopped at a relative
    /// change of 1e-4, 4 places tried; other EQs. On the bench's 4,608 peaking EQs (measured 2026-12-20 on 8 threads):
    /// 0.012 dB lower error than Python's on average, 108 worse by more than 0.05 dB, 512 better, in 5.5 s, where the
    /// app's method takes about 5 minutes. Peaking filters only: a task with shelves is fitted the app's way. The app
    /// doesn't use it (T5).
    Fast,
}

impl Method {
    pub(crate) fn tries(self) -> usize {
        match self {
            Method::Scipy => GROW_TRIES,
            Method::Fast | Method::Best => 4,
        }
    }

    pub(crate) fn tol(self) -> f64 {
        match self {
            Method::Scipy => 1e-8,
            Method::Fast | Method::Best => 1e-4,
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
    /// Whether every fit should stop now (Cancel, or another task failed): read before the task begins and before
    /// every least-squares step.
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
    /// The task's end, with the number of fits it made (also when it was stopped or failed: a task that panics, a
    /// fault of the code, ends here before its panic goes on).
    fn ended(&mut self, _fitted: usize) {}
}

/// A watch that lets a task make every count.
pub struct Every;

impl Watch for Every {}

/// The task grown: its counts' filters. Err only when the watch stopped it.
pub fn grow(data: &FitData, task: &Task, method: Method, watch: &mut dyn Watch) -> Result<ByCount, FitError> {
    let mut fitted = 0;
    let out = catch_unwind(AssertUnwindSafe(|| grow_counted(data, task, method, watch, &mut fitted)));
    watch.ended(fitted);
    out.unwrap_or_else(|panic| resume_unwind(panic))
}

fn grow_counted(
    data: &FitData,
    task: &Task,
    method: Method,
    watch: &mut dyn Watch,
    fitted: &mut usize,
) -> Result<ByCount, FitError> {
    // (a task that Cancel finds not started yet: the app's method would set up its grid and its starts, about 8 ms a
    // task, before its first fit reads the flag; with many tasks on one thread that passed 100 ms)
    if watch.stopped() {
        return Err(FitError::Stopped);
    }
    if method == Method::Best {
        return crate::best::grow(data, task, watch, fitted, &mut crate::best::Seen::default());
    }
    let mut out = ByCount::new();
    let Some(&top) = task.counts.iter().max() else { return Ok(out) };
    let mut growing = Growing::new(data, task, method);
    for n in 1..=top {
        if !watch.go_on(n) {
            break;
        }
        let count = growing.count(n);
        let mut best: Option<Solution> = None;
        for x0 in growing.starts(&count) {
            match growing.fit(&count, &x0, &|| watch.stopped()) {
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
        growing.take(&count, &best.x);
        *fitted += 1;
        watch.fitted(n);
        if !task.counts.contains(&n) {
            continue;
        }
        let filters = params_to_filters(&count.kinds, &best.x, Some(&count.lb), Some(&count.ub));
        let go_on = watch.kept(n, &filters);
        out.insert(n, filters);
        if !go_on {
            break;
        }
    }
    Ok(out)
}

/// The fit of n peaking filters: their types with the task's shelves (the low shelf first, the high one last), and
/// the parameters' bounds and scales.
pub(crate) struct Count {
    pub n: usize,
    pub kinds: Vec<Kind>,
    pub lb: Vec<f64>,
    pub ub: Vec<f64>,
    pub scale: Vec<f64>,
}

/// A task as it grows by 1.7.17's method or the fast one: what each of its fits starts from.
pub(crate) struct Growing<'a> {
    data: &'a FitData,
    task: &'a Task,
    method: Method,
    lows: usize,
    highs: usize,
    /// Where a new filter may start, and the third of an octave the error is averaged over around each frequency.
    within: Vec<bool>,
    windows: Vec<(Range<usize>, f64)>,
    /// The shelves' and the peaking filters' parameters as the last fit left them.
    low: Vec<f64>,
    peaks: Vec<f64>,
    high: Vec<f64>,
}

impl<'a> Growing<'a> {
    /// The task before its first fit: no peaking filter yet, the shelves at their starts.
    pub(crate) fn new(data: &'a FitData, task: &'a Task, method: Method) -> Growing<'a> {
        let (lows, highs) = (usize::from(task.shelves.low), usize::from(task.shelves.high));
        Growing {
            data,
            task,
            method: if lows + highs > 0 { Method::Scipy } else { method },
            lows,
            highs,
            within: start_range(&data.fb, task),
            windows: third_octave(&data.fb),
            low: if task.shelves.low { vec![105f64.log10(), 0.0, 0.7f64.ln()] } else { Vec::new() },
            peaks: Vec::new(),
            high: if task.shelves.high { vec![10000f64.log10(), 0.0, 0.7f64.ln()] } else { Vec::new() },
        }
    }

    /// The fit of n peaking filters with the task's shelves.
    pub(crate) fn count(&self, n: usize) -> Count {
        let kinds = self.kinds(n);
        let (lb, ub, scale) = bounds(&kinds, self.task);
        Count { n, kinds, lb, ub, scale }
    }

    fn kinds(&self, n: usize) -> Vec<Kind> {
        [vec![Kind::LowShelf; self.lows], vec![Kind::Peak; n], vec![Kind::HighShelf; self.highs]].concat()
    }

    /// The count's starts, one for each place tried: the filters as the fit before left them and the new one at its
    /// place, each parameter within its bounds by 1e-9.
    pub(crate) fn starts(&self, count: &Count) -> Vec<Vec<f64>> {
        let fb = &self.data.fb;
        let before: Vec<f64> = [&self.low[..], &self.peaks, &self.high].concat();
        let err = if before.is_empty() {
            self.data.d0.clone()
        } else {
            model::error(self.data, &self.kinds(count.n - 1), &before)
        };
        let sm = smoothed(&self.windows, &err);
        places(fb, &sm, &self.within, self.method.tries())
            .into_iter()
            .map(|i| {
                let (fc, gain, q) = new_filter(fb, &sm, i, self.task);
                let start: Vec<f64> = [&self.low[..], &self.peaks, &[fc, gain, q], &self.high].concat();
                (0..start.len()).map(|k| start[k].max(count.lb[k] + 1e-9).min(count.ub[k] - 1e-9)).collect()
            })
            .collect()
    }

    /// One fit of the count from x0 (GROW_NFEV residuals at most), `stop` read before every least-squares step.
    pub(crate) fn fit(&self, count: &Count, x0: &[f64], stop: &dyn Fn() -> bool) -> Result<Solution, Halt> {
        let mut fitter: Box<dyn Fitter> = match self.method {
            // (the app's method never grows here: best.rs)
            Method::Scipy | Method::Best => Box::new(Model::new(self.data, &count.kinds, self.task.fight)),
            Method::Fast => Box::new(FastModel::new(self.data, count.n, self.task.fight)),
        };
        least_squares(&mut *fitter, x0, &count.lb, &count.ub, &count.scale, GROW_NFEV, self.method.tol(), stop)
    }

    /// The count's fit kept: what the next count starts from.
    pub(crate) fn take(&mut self, count: &Count, x: &[f64]) {
        let (lows, n) = (self.lows, count.n);
        self.low = x[..3 * lows].to_vec();
        self.peaks = x[3 * lows..3 * (lows + n)].to_vec();
        self.high = x[3 * (lows + n)..].to_vec();
    }
}

/// Where a new filter may start: the scored range's frequencies within Filters from–to and at most 16 kHz; all of
/// them when none is.
pub(crate) fn start_range(fb: &[f64], task: &Task) -> Vec<bool> {
    let within: Vec<bool> = fb.iter().map(|&f| f >= task.freq_low && f <= task.freq_high.min(PLACE_TOP)).collect();
    if within.contains(&true) { within } else { vec![true; fb.len()] }
}

/// For each frequency of the scored range, the frequencies within a sixth of an octave of it, and 1 / their number
/// (engines._third_octave: each row of the matrix that averages over a third of an octave). The frequencies rise, so
/// each row's are the ones next to it.
pub(crate) fn third_octave(fb: &[f64]) -> Vec<(Range<usize>, f64)> {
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
pub(crate) fn smoothed(windows: &[(Range<usize>, f64)], err: &[f64]) -> Vec<f64> {
    windows.iter().map(|(range, w)| err[range.clone()].iter().fold(0.0, |s, e| s + w * e)).collect()
}

/// Where the new filter is tried: the frequencies where the smoothed error is largest within the filters' range,
/// each more than half an octave from the ones before, at most `tries` of them.
pub(crate) fn places(fb: &[f64], sm: &[f64], within: &[bool], tries: usize) -> Vec<usize> {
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
pub(crate) fn new_filter(fb: &[f64], sm: &[f64], i: usize, task: &Task) -> (f64, f64, f64) {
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
            seed: 0,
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
