//! A run's tasks (engines._bestfit_grown, fight_penalties, fit_count): one for each boost limit × Q limit × penalty
//! of Best fit's settings, the widest limits first, each growing an EQ through every filter count.

use base::pyjson::Value;
use eqset::py;

/// The shelves a task fits besides its peaking filters, and where their corners may go (Hz, from and to).
#[derive(Clone, Debug, PartialEq)]
pub struct Shelves {
    pub low: bool,
    pub high: bool,
    pub low_freq: [f64; 2],
    pub high_freq: [f64; 2],
}

/// One task: an EQ grown within one boost limit, one Q limit and one penalty for filters that fight.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    /// The filter counts kept as results, from fewest to most; the most is where the growing ends.
    pub counts: Vec<usize>,
    /// Filters from and to (Hz).
    pub freq_low: f64,
    pub freq_high: f64,
    /// The cut and boost limits (dB).
    pub gain_min: f64,
    pub gain_max: f64,
    pub q_min: f64,
    pub q_max: f64,
    pub shelves: Shelves,
    /// The penalty for filters that fight (boost on top of cut).
    pub fight: f64,
    /// Where the random moves of the app's method (`Method::Best`) start: a run's tasks are numbered by their place in
    /// its list, so a run repeats exactly.
    pub seed: u64,
}

/// The penalties for filters that fight that a run tries (best_fit.fight_penalty: a list, or one number in older
/// settings; anything else: 0.01).
pub fn fight_penalties(bf: &Value) -> Vec<f64> {
    match bf.get("fight_penalty") {
        Some(Value::List(items)) if !items.is_empty() => items.iter().filter_map(py::as_f64).collect(),
        Some(v) => vec![py::as_f64(v).unwrap_or(0.01)],
        None => vec![0.01],
    }
}

/// How many fits a run with these Best fit settings makes: one task per boost limit × Q limit × penalty, each
/// making every filter count (the app always grows its EQs; the build that fitted each count on its own is not
/// ported: the main session's T6).
pub fn fit_count(bf: &Value) -> usize {
    let len = |key: &str| bf.get(key).and_then(Value::as_list).map_or(0, Vec::len);
    len("gain_max") * len("q_max") * fight_penalties(bf).len()
}

/// The tasks of a run with these Best fit settings (as layouts.device_settings leaves them for the EQ app): the
/// widest limits first (they reach the target with the fewest filters, so the others can stop there sooner), then
/// each penalty in its order. A setting that isn't there or isn't a number is the default setting's.
pub fn tasks(bf: &Value) -> Vec<Task> {
    let defaults = eqset::settings::defaults().get("best_fit");
    let setting = |key: &str| bf.get(key).or_else(|| defaults.and_then(|d| d.get(key)));
    let default = |key: &str| defaults.and_then(|d| d.get(key));
    let number = |key: &str| setting(key).and_then(py::as_f64).or_else(|| default(key).and_then(py::as_f64));
    let pair = |key: &str| {
        let of = |v: Option<&Value>| match v.and_then(Value::as_list) {
            Some(v) if v.len() >= 2 => Some([py::as_f64(&v[0])?, py::as_f64(&v[1])?]),
            _ => None,
        };
        of(setting(key)).or_else(|| of(default(key))).unwrap_or([f64::NAN; 2])
    };
    let widest_first = |key: &str| {
        let mut values: Vec<f64> =
            bf.get(key).and_then(Value::as_list).map_or(Vec::new(), |v| v.iter().filter_map(py::as_f64).collect());
        // (a stable sort from the largest, as Python's sorted(reverse=True))
        values.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        values
    };
    let mut counts: Vec<usize> = bf
        .get("filter_counts")
        .and_then(Value::as_list)
        .map_or(Vec::new(), |v| v.iter().filter_map(Value::as_i64).filter_map(|n| usize::try_from(n).ok()).collect());
    counts.sort_unstable();
    counts.dedup();
    let range = pair("freq_range");
    let shelves = Shelves {
        low: bf.get("low_shelf").is_some_and(py::truthy),
        high: bf.get("high_shelf").is_some_and(py::truthy),
        low_freq: pair("low_shelf_freq"),
        high_freq: pair("high_shelf_freq"),
    };
    let (gain_min, q_min) = (number("gain_min").unwrap_or(f64::NAN), number("q_min").unwrap_or(f64::NAN));
    let mut out = Vec::new();
    for gain_max in widest_first("gain_max") {
        for q_max in widest_first("q_max") {
            for fight in fight_penalties(bf) {
                out.push(Task {
                    counts: counts.clone(),
                    freq_low: range[0],
                    freq_high: range[1],
                    gain_min,
                    gain_max,
                    q_min,
                    q_max,
                    shelves: shelves.clone(),
                    fight,
                    seed: out.len() as u64,
                });
            }
        }
    }
    out
}
