//! Best result (engines.pick): the lowest error, or (the app's own choice, "Fewest filters for the same sound") the
//! simplest result that sounds the same as the target within Same sound below; when none gets that close, the
//! simplest that sounds the same as the result that sounds closest.

use base::pyjson::Value;
use eqset::py;

use crate::run::RunResult;
use crate::run_score::ear_error;

/// How the audible pick was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickCase {
    /// It sounds the same as the target.
    Target,
    /// None did: it sounds the same as the closest one ("Couldn't match target: closest is …").
    Best,
}

impl PickCase {
    /// The app's word for it ("target", "best").
    pub fn word(self) -> &'static str {
        match self {
            PickCase::Target => "target",
            PickCase::Best => "best",
        }
    }
}

/// The places among `results` of the one picked and of the one with the lowest error, and the audible pick's case
/// (None for Lowest error). `curves`: the grid and the fit range; without them, or a result without its EQ'd curve,
/// the lowest error is picked. "Simplest": the scoring.priority keys in their order (fewest filters, lowest max Q,
/// smallest max boost), then the lowest error, then the narrowest limits.
pub fn pick(
    results: &[RunResult],
    scoring: &Value,
    curves: Option<(&[f64], [f64; 2])>,
) -> (usize, usize, Option<PickCase>) {
    let best = first_least(0..results.len(), |&i| vec![results[i].rms]).unwrap_or(0);
    let audible = scoring.get("pick").and_then(Value::as_str).unwrap_or("audible") != "lowest";
    let Some((f, band)) = curves.filter(|(f, _)| audible && results.iter().all(|r| r.eq.len() == f.len())) else {
        return (best, best, None);
    };
    let default = ["n_filters", "max_q", "max_boost"];
    let priority: Vec<&str> = match scoring.get("priority").and_then(Value::as_list) {
        Some(keys) => keys.iter().filter_map(Value::as_str).collect(),
        None => default.to_vec(),
    };
    // (Python's `r.get(k) or 0`)
    let number = |v: Option<&Value>| v.and_then(py::as_f64).unwrap_or(0.0);
    let simpler = |&i: &usize| {
        let r = &results[i];
        let mut key = Vec::new();
        for k in &priority {
            match *k {
                "n_filters" => key.extend([r.n_filters as f64, r.rows as f64]),
                "max_q" => key.push(number(Some(&r.max_q))),
                "max_boost" => key.push(r.max_boost),
                _ => {}
            }
        }
        key.extend([
            r.rms,
            number(Some(&r.gain_max)),
            number(Some(&r.q_max)),
            number(r.freq_high.as_ref()),
            -number(Some(&r.gain_min)),
        ]);
        key
    };
    let limit = scoring.get("ear_db").and_then(py::as_f64).unwrap_or(0.25);
    let reach: Vec<usize> = (0..results.len()).filter(|&i| results[i].ear <= limit).collect();
    if let Some(chosen) = first_least(reach.into_iter(), simpler) {
        return (chosen, best, Some(PickCase::Target));
    }
    // (out of reach: each result against the closest one's sound, not the target's)
    let near = first_least(0..results.len(), |&i| vec![results[i].ear]).unwrap_or(0);
    let alike: Vec<usize> = (0..results.len())
        .filter(|&i| {
            let d: Vec<f64> = results[i].eq.iter().zip(&results[near].eq).map(|(a, b)| a - b).collect();
            ear_error(f, &d, band).0 <= limit
        })
        .collect();
    let chosen = first_least(alike.into_iter(), simpler).unwrap_or(near);
    (chosen, best, Some(PickCase::Best))
}

/// Python's min(items, key=key): the first item whose key no later key is less than, keys compared as Python
/// compares tuples (the first pair that isn't equal decides; NaN is never less, nor more).
fn first_least<T>(items: impl Iterator<Item = T>, key: impl Fn(&T) -> Vec<f64>) -> Option<T> {
    let mut least: Option<(T, Vec<f64>)> = None;
    for item in items {
        let k = key(&item);
        let replace = match &least {
            None => true,
            Some((_, kept)) => less(&k, kept),
        };
        if replace {
            least = Some((item, k));
        }
    }
    least.map(|(item, _)| item)
}

fn less(a: &[f64], b: &[f64]) -> bool {
    for (x, y) in a.iter().zip(b) {
        if x != y {
            return x < y;
        }
    }
    a.len() < b.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_compared_as_python_compares_tuples() {
        assert!(less(&[1.0, 5.0], &[1.0, 6.0]));
        assert!(!less(&[1.0, 6.0], &[1.0, 6.0]));
        assert!(!less(&[f64::NAN, 0.0], &[1.0, 9.0]) && !less(&[1.0, 9.0], &[f64::NAN, 0.0]));
        assert_eq!(first_least([3.0, 1.0, 1.0, 2.0].iter().enumerate(), |(_, v)| vec![**v]).map(|(i, _)| i), Some(1));
    }
}
