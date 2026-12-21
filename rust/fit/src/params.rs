//! The fit's parameters: three a filter, log10 of its frequency, its gain in dB and ln of its Q, scaled 0.1, 1 and
//! 0.3 for the least squares (engines._bounds); the shelves' Q range (shelf_q); and the parameters made into filters
//! as the app keeps them (_params_to_filters).

use curves::Filter;
use eqset::py;

use crate::numpy;
use crate::response::Kind;
use crate::task::Task;

/// AutoEq's Q range for shelves: they overshoot outside it.
pub const SHELF_Q: (f64, f64) = (0.4, 0.7);
/// Each filter's parameters' scales (x_scale): log10 frequency, gain, ln Q.
const SCALE: [f64; 3] = [0.1, 1.0, 0.3];

/// A shelf's Q range for an app's Q range: AutoEq's within it; when they don't overlap, the app's Q nearest to
/// AutoEq's (and that Q times 1.001, so the fit has a range).
pub fn shelf_q(q_min: f64, q_max: f64) -> (f64, f64) {
    let (lo, hi) = (SHELF_Q.0.max(q_min), SHELF_Q.1.min(q_max));
    if lo >= hi {
        let lo = SHELF_Q.0.max(q_min).min(q_max);
        return (lo, lo * 1.001);
    }
    (lo, hi)
}

/// The parameters' lower and upper bounds and scales for filters of these types within a task's limits.
pub fn bounds(kinds: &[Kind], task: &Task) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let (mut lb, mut ub, mut scale) = (Vec::new(), Vec::new(), Vec::new());
    for &kind in kinds {
        let (freqs, (q_lo, q_hi)) = match kind {
            Kind::Peak => ([task.freq_low, task.freq_high], (task.q_min, task.q_max)),
            Kind::LowShelf => (task.shelves.low_freq, shelf_q(task.q_min, task.q_max)),
            Kind::HighShelf => (task.shelves.high_freq, shelf_q(task.q_min, task.q_max)),
        };
        lb.extend([freqs[0].log10(), task.gain_min, q_lo.ln()]);
        ub.extend([freqs[1].log10(), task.gain_max, q_hi.ln()]);
        scale.extend(SCALE);
    }
    (lb, ub, scale)
}

/// The fitted parameters as filters, as the app keeps them: by frequency; next to each other, two peaking filters
/// within 0.02 octave and 5 % in Q made one (the fit sometimes splits one filter in two) while their gains together
/// stay within both filters' gain limits (at a limit, two at one spot are how the fit got past it: kept as two);
/// frequency to whole Hz, gain to 0.1 dB, Q to 0.01 (rounded as Python does: a half to the even one); a filter under
/// 0.1 dB left out. Without bounds a merge has no limit.
pub fn params_to_filters(kinds: &[Kind], x: &[f64], lb: Option<&[f64]>, ub: Option<&[f64]>) -> Vec<Filter> {
    struct Raw {
        kind: Kind,
        fc: f64,
        gain: f64,
        q: f64,
        lo: f64,
        hi: f64,
    }
    let mut raw: Vec<Raw> = kinds
        .iter()
        .zip(x.as_chunks::<3>().0)
        .enumerate()
        .map(|(i, (&kind, p))| Raw {
            kind,
            fc: numpy::pow(10.0, p[0]),
            gain: p[1],
            q: p[2].exp(),
            lo: lb.map_or(f64::NEG_INFINITY, |b| b[3 * i + 1]),
            hi: ub.map_or(f64::INFINITY, |b| b[3 * i + 1]),
        })
        .collect();
    // (a stable sort, as Python's: filters at one frequency keep their order)
    raw.sort_by(|a, b| a.fc.partial_cmp(&b.fc).unwrap_or(std::cmp::Ordering::Equal));
    let mut merged: Vec<Raw> = Vec::new();
    for r in raw {
        if let Some(m) = merged.last_mut() {
            let sum = m.gain + r.gain;
            if twins((m.kind, m.fc, m.q), (r.kind, r.fc, r.q)) && r.lo.max(m.lo) <= sum && sum <= r.hi.min(m.hi) {
                m.gain = sum;
                (m.lo, m.hi) = (r.lo.max(m.lo), r.hi.min(m.hi));
                continue;
            }
        }
        merged.push(r);
    }
    merged
        .into_iter()
        .filter_map(|m| {
            let gain = py::round_places(m.gain, 1);
            (gain.abs() >= 0.1)
                .then(|| Filter::new(m.kind.code(), m.fc.round_ties_even(), gain, py::round_places(m.q, 2)))
        })
        .collect()
}

/// Two filters next to each other by frequency, (type, Hz, Q) each, that the saving makes one: both peaking, within
/// 0.02 octave and 5 % in Q.
fn twins(a: (Kind, f64, f64), b: (Kind, f64, f64)) -> bool {
    a.0 == Kind::Peak && b.0 == Kind::Peak && (b.1 / a.1).log2().abs() < 0.02 && (b.2 / a.2).ln().abs() < 0.05
}

/// Two saved filters that `merge_twins` would make one: near twins whose gains together stay within the task's
/// limits.
pub(crate) fn mergeable(a: &Filter, b: &Filter, task: &Task) -> bool {
    let kind = |f: &Filter| Kind::of(&f.kind).unwrap_or(Kind::Peak);
    let (lo, hi) = if a.freq <= b.freq { (a, b) } else { (b, a) };
    let sum = lo.gain + hi.gain;
    twins((kind(lo), lo.freq, lo.q), (kind(hi), hi.freq, hi.q)) && task.gain_min <= sum && sum <= task.gain_max
}

/// Saved filters (by frequency, on the saving's steps) with their near twins made one again as `params_to_filters`
/// makes them, within the task's gain limits: the gains added and rounded to 0.1 dB, a filter under 0.1 dB left out.
/// The others are kept as they are.
pub(crate) fn merge_twins(filters: Vec<Filter>, task: &Task) -> Vec<Filter> {
    let kind = |f: &Filter| Kind::of(&f.kind).unwrap_or(Kind::Peak);
    let mut out: Vec<(Filter, bool)> = Vec::new();
    for f in filters {
        if let Some((m, merged)) = out.last_mut() {
            let sum = m.gain + f.gain;
            if twins((kind(m), m.freq, m.q), (kind(&f), f.freq, f.q)) && task.gain_min <= sum && sum <= task.gain_max {
                m.gain = sum;
                *merged = true;
                continue;
            }
        }
        out.push((f, false));
    }
    out.into_iter()
        .filter_map(|(mut f, merged)| {
            if merged {
                f.gain = py::round_places(f.gain, 1);
            }
            (f.gain.abs() >= 0.1).then_some(f)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelf_q_overlaps_or_takes_the_apps_nearest() {
        assert_eq!(shelf_q(0.5, 6.0), (0.5, 0.7));
        assert_eq!(shelf_q(0.03, 27.0), (0.4, 0.7));
        assert_eq!(shelf_q(1.0, 6.0), (1.0, 1.0 * 1.001));
        assert_eq!(shelf_q(0.03, 0.3), (0.3, 0.3 * 1.001));
    }
}
