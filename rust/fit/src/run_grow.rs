//! Best fit's growing run (pipeline._best_fit, engines._bestfit_grown and the run's part of _grow_run): one task per
//! boost limit × Q limit × penalty, grown on the run's threads, each count kept a result.
//!
//! With the audible pick a task stops at the first count that sounds the same as the target (its ear error within
//! Same sound below), and every other task stops at that count too: the tasks share the fewest filters any of them
//! reached the target with (a later count can't be simpler). A task that can't get there stops once more filters
//! stop helping: its lowest ear error not 0.02 dB lower over its last 6 counts, from 8 filters (simulated on the
//! method test's candidates: the same pick for all 15 pairs, about a fifth less work). With several threads which
//! counts are made depends on timing; with one, a run is repeatable (inventory 6, section 4).
//!
//! The progress counts the filters added of the most every task can still add: the total shrinks when a task reaches
//! the target with fewer filters, and a task that stops early counts its counts still to come as done, so the bar
//! reaches its end.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use base::pyjson::Value;
use curves::Filter;
use eqset::py;

use crate::data::{FitData, Penalties};
use crate::grow::{FitError, Method, Watch};
use crate::pool::grow_all;
use crate::response::eq_gain;
use crate::run::{Engine, Progress, RunCurves, RunError, RunResult, band_of, rate_of, section};
use crate::run_score::{ear_error, score};
use crate::task::{Task, tasks};

/// A task that can't reach the target stops once its lowest ear error hasn't come down by PLATEAU_DB over the last
/// PLATEAU_COUNTS counts, from PLATEAU_FROM filters.
pub const PLATEAU_COUNTS: usize = 6;
pub const PLATEAU_DB: f64 = 0.02;
pub const PLATEAU_FROM: usize = 8;
/// The shared "fewest filters that reached the target" before any task did.
const NO_BEST: usize = 1_000_000;

/// The growing run's results (Best fit's settings already kept within a device's), in the tasks' order, each task's
/// counts from fewest; when no task could place a filter, one result with none. `run_number`: in its tasks'
/// seeds (run.rs's run_numbered).
pub(crate) fn grown(
    cfg: &Value,
    curves: RunCurves,
    method: Method,
    threads: usize,
    stop: &AtomicBool,
    progress: &(dyn Fn(&Progress) + Sync),
    run_number: u64,
) -> Result<Vec<RunResult>, RunError> {
    let bf = section(cfg, "best_fit");
    let scoring = section(cfg, "scoring");
    let (band, fs) = (band_of(cfg), rate_of(cfg));
    let audible = scoring.get("pick").and_then(Value::as_str) == Some("audible");
    let stop_ear = audible.then(|| scoring.get("ear_db").and_then(py::as_f64).unwrap_or(0.25));
    let number = |key: &str, default: f64| bf.get(key).and_then(py::as_f64).unwrap_or(default);
    let penalties = Penalties { gain: number("gain_penalty", 5e-5), treble_guard: number("treble_guard", 0.02) };
    let data = FitData::new(curves.f, curves.meas, curves.target, band, fs, penalties);
    let mut tasks = tasks(bf);
    for task in &mut tasks {
        task.seed |= run_number << 32;
    }
    let shared = Shared {
        best_n: AtomicUsize::new(NO_BEST),
        steps: AtomicUsize::new(0),
        tasks: tasks.len(),
        top: tasks.first().and_then(|t| t.counts.iter().max().copied()).unwrap_or(0),
        said: Mutex::new(()),
        progress,
    };
    shared.say();
    let watch = |_| Growing { shared: &shared, data: &data, stop, stop_ear, lowest: Vec::new() };
    let by_task = match grow_all(&data, &tasks, method, threads, watch) {
        Ok(by_task) => by_task,
        Err(FitError::Stopped) => return Err(RunError::Canceled),
        Err(FitError::Failed(words)) => return Err(RunError::Failed(words)),
    };
    shared.say();
    let made = |task: &Task, n: usize, filters: Vec<Filter>| result_of(bf, task, n, filters, curves, band, fs);
    let mut out = Vec::new();
    for (task, by_count) in tasks.iter().zip(by_task) {
        for (n, filters) in by_count {
            out.push(made(task, n, filters)?);
        }
    }
    if out.is_empty() {
        // (no task could place a filter: an EQ with none, so there's still a result to show)
        let first = tasks.first().ok_or_else(|| RunError::Failed("list index out of range".to_owned()))?;
        out.push(made(first, 0, Vec::new())?);
    }
    Ok(out)
}

/// What a run's tasks share: the fewest filters any reached the target with, and the progress.
struct Shared<'a> {
    best_n: AtomicUsize,
    /// The fits made, and the fits that tasks which stopped early won't make.
    steps: AtomicUsize,
    tasks: usize,
    /// The most filters a task grows to.
    top: usize,
    /// (one progress line at a time, so the lines come in the order of their counts)
    said: Mutex<()>,
    progress: &'a (dyn Fn(&Progress) + Sync),
}

impl Shared<'_> {
    fn say(&self) {
        let _one = self.said.lock().unwrap_or_else(|e| e.into_inner());
        let total = self.tasks * self.top.min(self.best_n.load(Ordering::SeqCst));
        let done = self.steps.load(Ordering::SeqCst).min(total);
        (self.progress)(&Progress { done, total, message: format!("Best fit (adding filters): {done}/{total}") });
    }
}

/// One task's watch.
struct Growing<'a> {
    shared: &'a Shared<'a>,
    data: &'a FitData,
    stop: &'a AtomicBool,
    /// The audible pick's limit (Same sound below), dB; None for Lowest error, which grows every count.
    stop_ear: Option<f64>,
    /// The lowest ear error so far at each kept count.
    lowest: Vec<f64>,
}

impl Watch for Growing<'_> {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn go_on(&mut self, n: usize) -> bool {
        // (another task reached the target with fewer filters)
        self.shared.best_n.load(Ordering::SeqCst) >= n
    }

    fn fitted(&mut self, _n: usize) {
        self.shared.steps.fetch_add(1, Ordering::SeqCst);
        self.shared.say();
    }

    fn kept(&mut self, n: usize, filters: &[Filter]) -> bool {
        let Some(limit) = self.stop_ear else { return true };
        let ear = ear_while_growing(self.data, filters);
        if ear <= limit {
            self.shared.best_n.fetch_min(n, Ordering::SeqCst);
            return false;
        }
        let lowest = match self.lowest.last() {
            Some(&before) if before < ear => before,
            _ => ear,
        };
        self.lowest.push(lowest);
        let k = self.lowest.len();
        let stalled = k > PLATEAU_COUNTS && self.lowest[k - 1 - PLATEAU_COUNTS] - lowest < PLATEAU_DB;
        !(n >= PLATEAU_FROM && stalled)
    }

    fn ended(&mut self, fitted: usize) {
        let reach = self.shared.top.min(self.shared.best_n.load(Ordering::SeqCst));
        self.shared.steps.fetch_add(reach.saturating_sub(fitted), Ordering::SeqCst);
        self.shared.say();
    }
}

/// The ear error of a count's filters as score() will judge it: the filters as they'll be saved, on the scored range.
fn ear_while_growing(data: &FitData, filters: &[Filter]) -> f64 {
    let (Some(&first), Some(&last)) = (data.fb.first(), data.fb.last()) else { return f64::INFINITY };
    let g = eq_gain(&data.fb, filters, data.fs);
    let d: Vec<f64> = (0..data.nb()).map(|j| data.mb[j] + g[j] - data.tb[j]).collect();
    ear_error(&data.fb, &d, [first, last]).0
}

/// A task's count as a result, scored. Its limits as the settings hold them: a task's boost limit, Q limit and
/// penalty are the values of the settings' lists that it was made from.
fn result_of(
    bf: &Value,
    task: &Task,
    n: usize,
    filters: Vec<Filter>,
    curves: RunCurves,
    band: [f64; 2],
    fs: f64,
) -> Result<RunResult, RunError> {
    let s = score(&filters, curves, band, fs).map_err(RunError::Refused)?;
    let get = |key: &str| bf.get(key).cloned().unwrap_or_default();
    let range = |i: usize| bf.get("freq_range").and_then(Value::as_list).and_then(|r| r.get(i)).cloned();
    let of_list = |key: &str, x: f64| match bf.get(key) {
        Some(Value::List(items)) => items.iter().find(|v| py::as_f64(v) == Some(x)).cloned(),
        Some(v) if py::as_f64(v) == Some(x) => Some(v.clone()),
        _ => None,
    };
    Ok(RunResult {
        id: 0,
        engine: Engine::BestFit,
        rows: n,
        freq_low: range(0),
        freq_high: range(1),
        gain_min: get("gain_min"),
        gain_max: of_list("gain_max", task.gain_max).unwrap_or(Value::Float(task.gain_max)),
        q_min: get("q_min"),
        q_max: of_list("q_max", task.q_max).unwrap_or(Value::Float(task.q_max)),
        layout: bf.get("layout").cloned().unwrap_or_else(|| Value::from("any")),
        step: None,
        low_shelf: Some(bf.get("low_shelf").cloned().unwrap_or(Value::Bool(false))),
        high_shelf: Some(bf.get("high_shelf").cloned().unwrap_or(Value::Bool(false))),
        fight: Some(of_list("fight_penalty", task.fight).unwrap_or(Value::Float(task.fight))),
        n_filters: filters.len(),
        max_q: Value::Float(s.max_q),
        filters,
        eq: s.eq,
        preamp: s.preamp,
        rms: s.rms,
        ear: s.ear,
        ear_at: s.ear_at,
        max_boost: s.max_boost,
    })
}
