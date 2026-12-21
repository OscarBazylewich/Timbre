//! How long a run takes (autoset.estimate, learn): the fitting work counted in single-task seconds (one task grown
//! to n filters on one core takes about grow_c × n³ s), turned into wall time with a factor per kind of work that
//! follows this PC's real run times. Many tasks at once slow each other down (shared cores and memory), and a little
//! more so the bigger the run (crowd_slowdown). The factors are kept in the cache folder's timing.json, in 1.7.17's
//! format ({"fit_k": 3.4, "grow_k": 1.5}), so either app reads what the other learned; after every run with over 1 s
//! of fitting work each moves 40 % of the way toward what the run took.

use std::io;
use std::path::{Path, PathBuf};

use base::files;
use base::pyjson::{Dict, Value};
use eqset::layouts;
use eqset::py;

use crate::{max_py, min_py};

/// The file in the cache folder.
pub const TIMING_FILE: &str = "timing.json";

/// The factors that turn fitting work into wall time: fixed bands' ("fit_k", the key 1.7.17's fits from random
/// starts used too) and growing runs' ("grow_k").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Factors {
    pub fit_k: f64,
    pub grow_k: f64,
}

/// What a run costs on one core, and the factors to start from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Costs {
    /// Seconds a growing run takes besides its fits.
    pub grow_fixed: f64,
    /// One task grown to n filters on one core takes about grow_c × n³ seconds.
    pub grow_c: f64,
    /// The filter count most growing runs stop at with the audible pick.
    pub grow_stop: usize,
    /// A run of fixed bands: these seconds, and these more for each band count of an EQ app with several.
    pub bands_fixed: f64,
    pub per_band_count: f64,
    /// The factors before timing.json has any.
    pub factors: Factors,
}

impl Costs {
    /// 1.7.17's (autoset.py): its fits in worker processes, measured on this PC. GROW_C from grow_timing.py
    /// (2026-10-13: 4 pairs, both penalties, 6 to 79 s to 32 filters, 37 on average); the fixed bands from FxSound's 5
    /// counts (0.15 to 0.31 s together, 2026-11-24); the factors from 8 Best fit runs of 6 s to 3.7 min.
    pub const PYTHON: Costs = Costs {
        grow_fixed: 1.2,
        grow_c: 0.00113,
        grow_stop: 16,
        bands_fixed: 0.6,
        per_band_count: 0.05,
        factors: Factors { fit_k: 3.4, grow_k: 1.5 },
    };

    /// The app's: Best fit's method (fit::Method::Best) on threads, measured on this PC by tests\costs.rs
    /// (2026-12-21, 2 threads, 3 repeats each, twice: once quiet, once beside other builds; the two within 1 to 8 %).
    /// One task grown to 32 filters took 4.4 to 10.4 s (repeats 1 to 11 % apart), so grow_c 2.06e-4 and 2.04e-4
    /// (1.7.17's fits took 5.5 times as long; the app's time to n filters grows as n^3.4 from 16 to 32, the rule's n³
    /// is kept);
    /// a run besides its fits 0.013 to 0.014 s; 10 bands 0.002 s, FxSound's 5 counts 0.019 s. grow_k: the 4 sample
    /// pairs' automatic runs took 0.09 to 1.26 times the work counted (1.85 to 26.6 s: a pair that reaches the target
    /// soon stops soon), their geometric mean 0.29 and 0.28. That factor is 2 threads': with the app's threads (31 on
    /// this PC) each does less and they crowd each other more, so it is likely larger there (not measured); learn
    /// moves it 40 % of the way to this PC's runs after each run. fit_k stays 1.7.17's: fixed bands count no fitting
    /// work, so it changes no estimate, and timing.json keeps both.
    pub const APP: Costs = Costs {
        grow_fixed: 0.014,
        grow_c: 2.06e-4,
        grow_stop: 16,
        bands_fixed: 0.002,
        per_band_count: 0.0035,
        factors: Factors { fit_k: 3.4, grow_k: 0.29 },
    };
}

/// Which factor a run's work takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Fit,
    Grow,
}

impl Key {
    fn of(self, f: &Factors) -> f64 {
        match self {
            Key::Fit => f.fit_k,
            Key::Grow => f.grow_k,
        }
    }

    fn set(self, f: &mut Factors, v: f64) {
        match self {
            Key::Fit => f.fit_k = v,
            Key::Grow => f.grow_k = v,
        }
    }
}

/// How much more a bigger run slows itself down (its fitting work in single-task seconds).
fn crowd_slowdown(fit: f64) -> f64 {
    1.0 + 0.1 * (max_py(fit, 1.4) / 1.4).ln()
}

/// How much longer a fit takes with this fighting-filter penalty than with 0.01 (1.7.17's method, measured: 0.003
/// 1.2×, 0.001 1.5×, 0 2.4×).
fn penalty_slowdown(fight: f64) -> f64 {
    min_py(2.5, (0.01 / max_py(fight, 1e-4)).powf(0.17))
}

/// (fixed seconds, fitting work, its factor) of a run of these settings on this many threads (_work_of_run). A
/// growing run's tasks (one per boost limit × Q limit × penalty) run all at once while there are threads for them.
fn work_of_run(cfg: &Value, threads: usize, costs: &Costs) -> (f64, f64, Key) {
    let none = Value::Null;
    let bf = cfg.get("best_fit").unwrap_or(&none);
    let layout = bf.get("layout").and_then(Value::as_str).unwrap_or("");
    if layouts::is_fixed(layout) {
        // (one fit of the gains, and one more for each band count of an EQ app with several)
        let counts = layouts::counts(layout).len() as f64;
        return (costs.bands_fixed + costs.per_band_count * counts, 0.0, Key::Fit);
    }
    let bf = layouts::device_settings(bf);
    let truth = |key: &str| usize::from(bf.get(key).is_some_and(py::truthy));
    let most = bf.get("filter_counts").and_then(Value::as_list).and_then(|l| py::max_of(l));
    let top = most.and_then(|m| py::as_f64(&m)).unwrap_or(0.0) as usize + truth("low_shelf") + truth("high_shelf");
    let audible = cfg.get("scoring").and_then(|s| s.get("pick")).and_then(Value::as_str) == Some("audible");
    let stop = if audible { top.min(costs.grow_stop) } else { top };
    let fights = fit::fight_penalties(&bf);
    let len = |key: &str| bf.get(key).and_then(Value::as_list).map_or(0, Vec::len);
    let tasks = len("gain_max") * len("q_max") * fights.len();
    let slower = fights.iter().map(|&x| penalty_slowdown(x)).sum::<f64>() / fights.len() as f64;
    let rounds = tasks.div_ceil(threads.max(1)) as f64;
    (costs.grow_fixed, rounds * costs.grow_c * (stop * stop * stop) as f64 * slower, Key::Grow)
}

/// The time estimate and its learning, kept in a timing.json.
#[derive(Clone, Debug)]
pub struct Timing {
    path: PathBuf,
    costs: Costs,
}

impl Timing {
    /// The app's: timing.json in the cache folder, the app's costs.
    pub fn in_folder(cache: &Path) -> Timing {
        Timing { path: cache.join(TIMING_FILE), costs: Costs::APP }
    }

    /// A timing.json at this place, with these costs (the tests' 1.7.17 costs).
    pub fn new(path: PathBuf, costs: Costs) -> Timing {
        Timing { path, costs }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn costs(&self) -> &Costs {
        &self.costs
    }

    /// The factors: timing.json's, each one it has as a number (true and false count as 1 and 0, as in Python); the
    /// costs' own for the others, and for a file that is missing or damaged. (An old "fit" value, from slower fits,
    /// is not read: "fit_k" is.)
    pub fn factors(&self) -> Factors {
        let mut k = self.costs.factors;
        if let Some(Value::Dict(saved)) = files::read_json(&self.path) {
            for key in [Key::Fit, Key::Grow] {
                if let Some(v) = saved.get(key_name(key)).and_then(number) {
                    key.set(&mut k, v);
                }
            }
        }
        k
    }

    /// Rough seconds for a run of these settings on this PC, with the threads the settings give it.
    pub fn estimate(&self, cfg: &Value) -> f64 {
        self.estimate_on(cfg, fit::threads(cfg))
    }

    /// `estimate` with this many threads.
    pub fn estimate_on(&self, cfg: &Value, threads: usize) -> f64 {
        let (fixed, fit, key) = work_of_run(cfg, threads, &self.costs);
        fixed + key.of(&self.factors()) * crowd_slowdown(fit) * fit
    }

    /// After a run that took `seconds` (its fits, from the run's start to its end): the factor moves 40 % of the way
    /// toward what this PC took, for a run with over 1 s of fitting work (a short run is mostly its start; fixed
    /// bands have none). A timing.json that can't be saved is simply not kept: the error is for the log.
    pub fn learn(&self, cfg: &Value, seconds: f64) -> io::Result<()> {
        self.learn_on(cfg, fit::threads(cfg), seconds)
    }

    /// `learn` for a run on this many threads.
    pub fn learn_on(&self, cfg: &Value, threads: usize, seconds: f64) -> io::Result<()> {
        let (fixed, fit, key) = work_of_run(cfg, threads, &self.costs);
        if fit <= 1.0 {
            return Ok(());
        }
        let mut k = self.factors();
        let took = min_py(max_py((seconds - fixed) / (crowd_slowdown(fit) * fit), 0.3), 60.0);
        let moved = 0.6 * key.of(&k) + 0.4 * took;
        key.set(&mut k, moved);
        let mut out = Dict::new();
        for key in [Key::Fit, Key::Grow] {
            out.insert(key_name(key).to_owned(), Value::Float(py::round_places(key.of(&k), 3)));
        }
        files::write_json(&self.path, &Value::Dict(out), None)
    }
}

fn key_name(key: Key) -> &'static str {
    match key {
        Key::Fit => "fit_k",
        Key::Grow => "grow_k",
    }
}

/// A factor's value as 1.7.17 took it: an int, a float or a bool (Python's bool is an int).
fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::Int(i) => Some(*i as f64),
        Value::BigInt(t) => t.parse().ok(),
        Value::Float(x) => Some(*x),
        _ => None,
    }
}
