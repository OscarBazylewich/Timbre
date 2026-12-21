//! A run as Calculate makes it (pipeline.run_mode): the settings checked, then Best fit on fixed bands (run_bands) or
//! grown one filter at a time (run_grow), the results put in a repeatable order and numbered, and one picked
//! (run_pick). The progress goes to a function the caller gives; Cancel is a flag every fit reads at each of its
//! least-squares steps (Python ended its worker processes; threads can't be ended).

use std::cmp::Ordering;
use std::sync::atomic::AtomicBool;

use base::pyjson::{Dict, Value};
use curves::Filter;
use eqset::{layouts, py};

use crate::grow::Method;
use crate::run_check::check_run;
use crate::run_pick::{PickCase, pick};

/// The curves a run fits, as Calculate loads them: the grid, the measurement and the target (dB).
#[derive(Clone, Copy, Debug)]
pub struct RunCurves<'a> {
    pub f: &'a [f64],
    pub meas: &'a [f64],
    pub target: &'a [f64],
}

impl<'a> RunCurves<'a> {
    pub fn of(curves: &'a curves::Curves) -> RunCurves<'a> {
        RunCurves { f: &curves.f, meas: &curves.meas, target: &curves.target }
    }
}

/// Calculate's progress line: done of total, and the words ("Best fit (adding filters): 12/432").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub message: String,
}

/// Why a run has no results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// Cancel was pressed: the line says "Canceled".
    Canceled,
    /// Settings or curves the run can't use: the words of the box titled "Calculate".
    Refused(String),
    /// A fault of the code (a fit that panicked): its words, for that box and the log.
    Failed(String),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::Canceled => out.write_str("Canceled"),
            RunError::Refused(words) | RunError::Failed(words) => out.write_str(words),
        }
    }
}

impl std::error::Error for RunError {}

/// What made a result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Engine {
    /// Best fit grown one filter at a time.
    #[default]
    BestFit,
    /// Fixed bands: only their gains.
    Graphic,
}

impl Engine {
    /// The app's word for it ("bestfit", "graphic").
    pub fn word(self) -> &'static str {
        match self {
            Engine::BestFit => "bestfit",
            Engine::Graphic => "graphic",
        }
    }
}

/// One result of a run. The values that come from the settings are kept as the settings hold them (an int or a
/// float), so `summary` writes what 1.7.17 wrote.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunResult {
    /// Its place in the run's order.
    pub id: usize,
    pub engine: Engine,
    /// Its filter count (fixed bands: its band count).
    pub rows: usize,
    /// Filters from and to (Best fit's only).
    pub freq_low: Option<Value>,
    pub freq_high: Option<Value>,
    /// Gain from and the boost limit (fixed bands: the sliders' range).
    pub gain_min: Value,
    pub gain_max: Value,
    /// Q from and the Q limit (fixed bands: the bands' Q, both).
    pub q_min: Value,
    pub q_max: Value,
    pub layout: Value,
    /// The sliders' step, dB (fixed bands' only).
    pub step: Option<f64>,
    /// The shelves fitted (Best fit's only).
    pub low_shelf: Option<Value>,
    pub high_shelf: Option<Value>,
    /// The penalty for filters that fight (Best fit's only): it orders the results; 1.7.17's summary leaves it out.
    pub fight: Option<Value>,
    pub filters: Vec<Filter>,
    /// The measurement with the EQ on the grid (the pick compares results by it; not in the summary).
    pub eq: Vec<f64>,
    /// Minus the highest boost of the EQ, dB.
    pub preamp: f64,
    /// RMS error over the fit range, dB.
    pub rms: f64,
    /// How far it sounds from the target (dB), and where that is largest (Hz).
    pub ear: f64,
    pub ear_at: Option<f64>,
    pub n_filters: usize,
    pub max_q: Value,
    pub max_boost: f64,
}

impl RunResult {
    /// The result as the page and History get it (pipeline.result_summary): its keys in that order, the filters as
    /// {type, freq, gain, q}.
    pub fn summary(&self) -> Value {
        let mut d = Dict::new();
        let mut put = |key: &str, v: Value| {
            d.insert(key.to_owned(), v);
        };
        put("id", whole(self.id));
        put("mode", Value::from("best_fit"));
        put("engine", Value::from(self.engine.word()));
        put("rows", whole(self.rows));
        if let Some(v) = &self.freq_low {
            put("freq_low", v.clone());
        }
        if let Some(v) = &self.freq_high {
            put("freq_high", v.clone());
        }
        put("gain_min", self.gain_min.clone());
        put("gain_max", self.gain_max.clone());
        put("q_min", self.q_min.clone());
        put("q_max", self.q_max.clone());
        put("layout", self.layout.clone());
        if let Some(step) = self.step {
            put("step", Value::Float(step));
        }
        if let Some(v) = &self.low_shelf {
            put("low_shelf", v.clone());
        }
        if let Some(v) = &self.high_shelf {
            put("high_shelf", v.clone());
        }
        let filters = self.filters.iter().map(|f| self.filter_value(f)).collect();
        put("filters", Value::List(filters));
        put("preamp", Value::Float(self.preamp));
        put("rms", Value::Float(self.rms));
        put("n_filters", whole(self.n_filters));
        put("max_q", self.max_q.clone());
        put("max_boost", Value::Float(self.max_boost));
        put("ear", Value::Float(self.ear));
        put("ear_at", self.ear_at.map_or(Value::Null, Value::Float));
        Value::Dict(d)
    }

    /// A filter as 1.7.17 kept it: a whole frequency as an int, the gain a float, the Q a float (fixed bands: the
    /// bands' Q as their table writes it).
    fn filter_value(&self, f: &Filter) -> Value {
        let mut d = Dict::new();
        d.insert("type".to_owned(), Value::from(f.kind.as_str()));
        let freq =
            if f.freq.is_finite() && f.freq.fract() == 0.0 { py::int_value(f.freq) } else { Value::Float(f.freq) };
        d.insert("freq".to_owned(), freq);
        d.insert("gain".to_owned(), Value::Float(f.gain));
        let q = match self.engine {
            Engine::Graphic if py::as_f64(&self.q_min) == Some(f.q) => self.q_min.clone(),
            _ => Value::Float(f.q),
        };
        d.insert("q".to_owned(), q);
        Value::Dict(d)
    }
}

fn whole(n: usize) -> Value {
    Value::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

/// A run's results in their order, the one Best result picked, the one with the lowest error, and the pick's case.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub results: Vec<RunResult>,
    pub pick: usize,
    pub best: usize,
    pub pick_case: Option<PickCase>,
}

/// One run of Best fit with these Make an EQ settings (as with_auto leaves them, with the automatic values put in)
/// on these curves, its fits on `threads` threads by `method` (the app's: Method::Best). `progress` is told how the
/// run goes (from the fits' threads too); `stop` set ends it within a least-squares step: Err(Canceled).
pub fn run(
    cfg: &Value,
    curves: RunCurves,
    method: Method,
    threads: usize,
    stop: &AtomicBool,
    progress: &(dyn Fn(&Progress) + Sync),
) -> Result<Run, RunError> {
    run_numbered(cfg, curves, method, threads, stop, progress, 0)
}

/// `run` with the run's number in its tasks' seeds (task t's: number × 2³² + t): the fit-method study's harness
/// numbered its runs so, and the checks against its files make them again. The app's runs are number 0.
pub(crate) fn run_numbered(
    cfg: &Value,
    curves: RunCurves,
    method: Method,
    threads: usize,
    stop: &AtomicBool,
    progress: &(dyn Fn(&Progress) + Sync),
    number: u64,
) -> Result<Run, RunError> {
    check_run(cfg, curves.f).map_err(RunError::Refused)?;
    let bf = section(cfg, "best_fit");
    let mut results = if layouts::is_fixed(bf.get("layout").and_then(Value::as_str).unwrap_or("")) {
        crate::run_bands::bands_run(cfg, curves, stop, progress)?
    } else {
        // (Best fit's settings kept within a device's limits: an EQ app with a set number of filters and ranges)
        let mut device = cfg.clone();
        py::set_path(&mut device, "best_fit", layouts::device_settings(bf));
        crate::run_grow::grown(&device, curves, method, threads, stop, progress, number)?
    };
    put_in_order(&mut results);
    if results.is_empty() {
        // (a growing run always has a result and fixed bands one per set: Python's min() said this)
        return Err(RunError::Failed("min() iterable argument is empty".to_owned()));
    }
    let (picked, best, case) = pick(&results, section(cfg, "scoring"), Some((curves.f, band_of(cfg))));
    Ok(Run { pick: results[picked].id, best: results[best].id, pick_case: case, results })
}

/// The results in a repeatable order (by filter count, Filters up to, Gain from, the boost limit, the Q limit and the
/// penalty), numbered in it: the threads finish in any order, and ids and ties must not change from run to run.
fn put_in_order(results: &mut [RunResult]) {
    // (Python's `r.get(k) or 0`: a key that isn't there counts as 0)
    let number = |v: Option<&Value>| v.and_then(py::as_f64).unwrap_or(0.0);
    let key = |r: &RunResult| {
        [
            r.rows as f64,
            number(r.freq_high.as_ref()),
            number(Some(&r.gain_min)),
            number(Some(&r.gain_max)),
            number(Some(&r.q_max)),
            number(r.fight.as_ref()),
        ]
    };
    results.sort_by(|a, b| {
        key(a)
            .iter()
            .zip(key(b))
            .map(|(x, y)| x.partial_cmp(&y).unwrap_or(Ordering::Equal))
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
    });
    for (i, r) in results.iter_mut().enumerate() {
        r.id = i;
    }
}

/// A section of the settings (the defaults' when it isn't there).
pub(crate) fn section<'a>(cfg: &'a Value, key: &str) -> &'a Value {
    match cfg.get(key) {
        Some(v @ Value::Dict(_)) => v,
        _ => eqset::settings::defaults().get(key).unwrap_or(&Value::Null),
    }
}

/// The fit range (scoring.band_hz), Hz.
pub(crate) fn band_of(cfg: &Value) -> [f64; 2] {
    let band = |v: &Value| match v.as_list().map(Vec::as_slice) {
        Some([lo, hi, ..]) => Some([py::as_f64(lo)?, py::as_f64(hi)?]),
        _ => None,
    };
    section(cfg, "scoring").get("band_hz").and_then(band).unwrap_or([20.0, 10000.0])
}

/// The sample rate the fits and the scores are worked out at (site.sample_rate), Hz.
pub(crate) fn rate_of(cfg: &Value) -> f64 {
    section(cfg, "site").get("sample_rate").and_then(py::as_f64).unwrap_or(48000.0)
}

/// The threads a run fits on (pipeline.workers): the CPU cores setting, or for 0 all of this PC's logical processors
/// but one; at most AUTOEQSTUDIO_MAX_WORKERS when it is set (the tests' cap, several runs side by side). Threads
/// share the curves, so 1.7.17's cap of free memory per worker process and Windows' 61 go (plan 6.2, I6 q9).
pub fn threads(cfg: &Value) -> usize {
    let cap = std::env::var("AUTOEQSTUDIO_MAX_WORKERS").ok();
    threads_of(cfg, eqset::settings::cpu_count(), cap.as_deref())
}

/// `threads` for a PC with this many logical processors and this value of AUTOEQSTUDIO_MAX_WORKERS.
pub fn threads_of(cfg: &Value, cpus: usize, cap: Option<&str>) -> usize {
    let cores = section(cfg, "performance").get("cores").and_then(py::as_f64).filter(|n| *n > 0.0);
    let mut n = cores.map_or(cpus.saturating_sub(1), |n| n as usize);
    // (a number of plain digits only, above 0, as Python's isdigit() and int() took it)
    if let Some(cap) = cap.filter(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_digit()))
        && let Some(cap) = cap.parse::<usize>().ok().filter(|c| *c > 0)
    {
        n = n.min(cap);
    }
    n.max(1)
}
