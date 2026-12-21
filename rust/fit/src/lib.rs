//! AutoEQ Studio's Best fit (app\eq\engines.py's fitting part): an EQ grown one filter at a time, every filter
//! count fitted again as a whole. The app's method (`Method::Best`) is the fit-method study's winner (best.rs; its
//! EQs checked against the study's result files); 1.7.17's method (`Method::Scipy`) is kept to compare with, its EQs
//! the Python app's (checked against tests\fixtures\fit.json, recorded from python-final).
//!
//! - `response`: a filter's response as the fit and the scores work it out (the Audio EQ Cookbook's peak and
//!   shelves), and an EQ's on any frequencies (`eq_gain`).
//! - `params`: the fit's parameters (log10 frequency, gain, ln Q a filter): their bounds and scales, the shelves' Q
//!   range, and the parameters made into filters as the app keeps them (merged, rounded, the 0.1 dB floor).
//! - `task`: a run's tasks from Best fit's settings (each boost limit × Q limit × penalty, the widest first) and how
//!   many fits a run makes.
//! - `data`: what every fit of a run works on: the scored range's curves and the penalties.
//! - `grow`: one task grown, each new filter where the error is largest; the `Watch` a run follows it with.
//! - `best`: the app's method of growing a task (more starts, exchange moves, seeded random jumps, the rounding
//!   finish).
//! - `pool`: a run's tasks on threads; the first that fails stops the others.
//! - inside: `model` (what a fit makes small and its derivatives, as 1.7.17's), `lsq` (SciPy's least_squares as
//!   1.7.17 calls it), `fast` (the trial's faster method, behind `Method::Fast`, which the app doesn't use: the main
//!   session's T5), `exact` (the exact slopes of the app's method, shelves too), `numpy` (NumPy's arithmetic where
//!   the numbers depend on it).
//!
//! The run around it (the early stop and the shared count, progress, Cancel, scores, the pick, fixed bands) is
//! `run*`'s: it follows each task through `Watch`.

mod best;
mod data;
mod exact;
mod fast;
mod grow;
mod lsq;
mod model;
mod numpy;
mod params;
mod pool;
#[cfg(test)]
mod recorded;
mod response;
mod run;
mod run_bands;
mod run_check;
mod run_grow;
mod run_pick;
mod run_score;
#[cfg(test)]
mod study;
mod task;

pub use data::{FitData, Penalties, guard_top};
pub use grow::{ByCount, Every, FitError, GROW_NFEV, GROW_TRIES, Method, Watch, grow};
pub use params::{SHELF_Q, bounds, params_to_filters, shelf_q};
pub use pool::grow_all;
pub use response::{Kind, biquad, eq_gain, filter_db, phi};
pub use run::{Engine, Progress, Run, RunCurves, RunError, RunResult, run, threads, threads_of};
pub use run_check::{MAX_FITS, check_run};
pub use run_grow::{PLATEAU_COUNTS, PLATEAU_DB, PLATEAU_FROM};
pub use run_pick::{PickCase, pick};
pub use run_score::{Scores, band_problem, ear_error, ear_smooth, rms_error, score};
pub use task::{Shelves, Task, fight_penalties, fit_count, tasks};
