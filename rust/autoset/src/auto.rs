//! What eq_auto answers (autoset.auto_result): the automatic values for exactly these settings, their notes, which of
//! them are yours, and what a run of the settings as they come out will try and how long it takes. With no analysis
//! (no curves yet) or automatic settings off, Settings to try still describes a run of the settings as they are.

use base::pyjson::Value;
use eqset::py;
use serde::Serialize;
use ts_rs::TS;

use crate::analyse::Analysis;
use crate::describe::{describe, describe_short, fmt_time};
use crate::estimate::Timing;
use crate::plan::{Note, Values, apply, manual_of, plan};

/// eq_auto's answer, its keys in /api/auto's order.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct AutoResult {
    /// Automatic settings on (auto.enabled).
    pub enabled: bool,
    #[ts(type = "Record<string, unknown>")]
    pub values: Values,
    pub notes: Vec<Note>,
    /// The automatic settings among the values that you set yourself: they keep your value.
    pub manual: Vec<String>,
    /// The time estimate (s, one decimal) and as Settings to try says it ("~3.3 min").
    pub seconds: f64,
    pub time: String,
    /// What the run will try: the whole text (the tooltip) and the short line.
    pub search: String,
    pub short: String,
    /// The analysis it was made from, as it came.
    pub analysis: Option<Analysis>,
}

/// eq_auto's answer for these settings (as with_auto leaves them) and the page's analysis of the curves, the time
/// from `timing` on the threads the settings give a run.
pub fn auto_result(cfg: &Value, an: Option<&Analysis>, timing: &Timing) -> AutoResult {
    auto_result_on(cfg, an, timing, fit::threads(cfg))
}

/// `auto_result` for a run on this many threads.
pub fn auto_result_on(cfg: &Value, an: Option<&Analysis>, timing: &Timing, threads: usize) -> AutoResult {
    let enabled = cfg.get("auto").and_then(|a| a.get("enabled")).is_some_and(py::truthy);
    let mut eff = cfg.clone();
    let (mut values, mut notes, mut manual) = (Values::default(), Vec::new(), Vec::new());
    if let Some(an) = an
        && enabled
    {
        let p = plan(cfg, an);
        apply(&mut eff, &p.values);
        let yours = manual_of(cfg);
        manual = p.values.keys().filter(|k| yours.contains(k)).cloned().collect();
        (values, notes) = (p.values, p.notes);
    }
    let s = timing.estimate_on(&eff, threads);
    AutoResult {
        enabled,
        values,
        notes,
        manual,
        seconds: py::round_places(s, 1),
        time: fmt_time(s),
        search: describe(&eff),
        short: describe_short(&eff),
        analysis: an.cloned(),
    }
}
