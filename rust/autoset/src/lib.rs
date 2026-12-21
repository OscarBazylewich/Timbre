//! AutoEQ Studio's automatic settings (app\eq\autoset.py): Make an EQ's settings fitted to the measurement and the
//! target, one search (Best fit grows its EQs, so trying every limit takes seconds and found the fewest filters for
//! every IEM tested), each value with its reason.
//!
//! - `analyse`: the curves looked at once, after they load: how far the fit range can reasonably go, how much boost
//!   and cut the correction needs, how many peaks and dips it has and how narrow they are, whether the bass is off as
//!   a whole; and the analysis's key (which curves and settings it was made from).
//! - `peaks`: SciPy's find_peaks (with a prominence) and peak_widths, ported to give SciPy's answers.
//! - `plan`: the values for Best fit from the analysis, with their notes; `apply` puts them into the settings, but
//!   those you set yourself (auto.manual), which keep their value through new measurements and targets until handed
//!   back (↺).
//! - `describe`: what a run tries, in words (Settings to try), and the time as it says it.
//! - `estimate`: the time a run takes, from measured costs and two factors in timing.json that follow this PC's real
//!   run times.
//! - `auto`: eq_auto's answer, all of the above for one set of settings.
//!
//! Every value made here stays within its setting's floor and ceiling (eqset's limits).

mod analyse;
mod auto;
mod describe;
mod estimate;
mod numpy;
pub mod peaks;
mod plan;

pub use analyse::{Analysis, BAND_OPTS, BandWhy, analyse, analysis_key, correction, file_top, spread};
pub use auto::{AutoResult, auto_result, auto_result_on};
pub use describe::{describe, describe_short, fmt_time, many};
pub use estimate::{Costs, Factors, TIMING_FILE, Timing};
pub use plan::{EAR_DB, FIGHTS, Note, Plan, Values, apply, plan};

/// Python's max(a, b) of two floats: b only when it is greater (so of equals, and against a NaN b, a stays).
pub(crate) fn max_py(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// Python's min(a, b) of two floats: b only when it is smaller.
pub(crate) fn min_py(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}
