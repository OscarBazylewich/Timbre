//! The app's method of Best fit (`Method::Best`): the fit-method study's winner, U-p4g2-1e4-all-r2
//! (reports\fit-methods-2026-12-20\README.md; the owner's decision of 2026-12-21), ported from the study's harness
//! (lab.rs at aa78935, the options exact=1 places=4 tol=1e-4 nfev=600 shelf=Both beam=1 round=2 exchange=2 hops=10
//! gridadd=2 seed=0). A task grows as 1.7.17 grows it (grow.rs): one filter at a time, every filter fitted again
//! after each, with the same filter types, limits, objective and counts. It differs in how the filters are found:
//! - exact slopes: derivatives from the filters' formulas and steps from Cholesky factors (exact.rs), each fit stopped
//!   at a relative change of 1e-4, 600 residuals at most;
//! - each new filter tried from up to 6 starts: the 4 largest places of the error averaged over a third of an octave
//!   (grow.rs's), then the 2 best filters of a grid (150 frequencies × 10 Q values, each at its best gain);
//! - a task with shelves starts its first fit both from 0 dB shelves and from shelves that cancel the error beyond
//!   their corners, the lower objective kept;
//! - after each count's fit, the 2 filters whose loss costs least (and near twins, and filters under 0.05 dB) taken
//!   out and put back where the error is largest, then 10 random jumps (seeded by the task and the count, so a run
//!   repeats exactly); each fitted again and kept when the objective falls;
//! - the saved filters (whole Hz, 0.1 dB, Q 0.01) moved a step at a time while the objective falls (the rounding
//!   finish).
//!
//! One change from the harness: the saving's rule that near twins become one filter (params.rs) holds after the
//! rounding finish too. The harness's finish can leave two filters as twins the saving would have merged (338 of the
//! study's 29,952 EQs, at 8 to 16 filters). Such an EQ is saved as the better (lower objective) of two without twins:
//! the twins merged and finished again, or the finish made again with no step into twins. Measured 2026-12-21 against
//! the harness's EQs (study.rs lists each): 0.00007 dB lower error on average, the worst 0.0096 dB higher, and the
//! study's measures as it found them. Either way alone did worse: merged, up to 0.015 dB of error and 0.12 dB of ear
//! error lost on the bench (two half-gain filters at one spot are not the shape of one whole-gain filter); kept apart,
//! up to 0.09 dB on the new devices.

use std::collections::BTreeMap;
use std::f64::consts::{LOG2_10, LOG10_2, PI};
use std::ops::Range;

use curves::Filter;

use crate::data::FitData;
use crate::exact::ExactModel;
use crate::grow::{ByCount, FitError, GROW_NFEV, Method, PLACE_TOP, Watch};
use crate::grow::{new_filter, places, smoothed, start_range, third_octave};
use crate::lsq::{Fitter, Halt, Solution, least_squares};
use crate::model::{self, Model};
use crate::params::{bounds, merge_twins, mergeable, params_to_filters, shelf_q};
use crate::response::{Kind, Response, phi};
use crate::task::Task;

/// The grid's frequencies, spread evenly in octaves over where a new filter may start, and its Q values a frequency.
const GRID_SIZE: usize = 150;
const GRID_QS: usize = 10;
/// The grid's best filters tried after the places, for each new filter.
const GRID_BEST: usize = 2;
/// The filters taken out and put back after each count (more when twins or filters under 0.05 dB are there), and
/// the places tried for each.
const EXCHANGES: usize = 2;
const EXCHANGE_PLACES: usize = 2;
/// The random jumps after each count, and the places a moved filter may land on.
const HOPS: usize = 10;
const HOP_PLACES: usize = 6;
/// The rounding finish's passes at most.
const ROUND_PASSES: usize = 200;

/// What the checks against the study's files read of a grown task (study.rs; the app reads none of it): each count's
/// objective as fitted, before the saving, and each count whose rounding finish left near twins that the saving
/// merges, with that finish's filters (the harness's EQ, which kept them).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Seen {
    pub(crate) costs: Vec<f64>,
    pub(crate) twin_finishes: BTreeMap<usize, Vec<Filter>>,
}

/// A task grown by the app's method: its counts' filters. Err only when the watch stopped it. `fitted` counts the
/// counts fitted, for the watch's end; `seen` gets what the checks against the study's files compare.
pub(crate) fn grow(
    data: &FitData,
    task: &Task,
    watch: &mut dyn Watch,
    fitted: &mut usize,
    seen: &mut Seen,
) -> Result<ByCount, FitError> {
    let mut out = ByCount::new();
    let Some(&top) = task.counts.iter().max() else { return Ok(out) };
    let g = Grower::new(data, task);
    let mut states = g.first_states();
    for n in 1..=top {
        if !watch.go_on(n) {
            break;
        }
        let count = Count::new(&g, n);
        let mut cands: Vec<Solution> = Vec::new();
        for state in &states {
            g.grow_state(state, &count, &*watch, &mut cands)?;
        }
        // (a stable sort: of equal objectives, the first start tried wins)
        cands.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        let Some(best) = cands.into_iter().next() else { break };
        let best = g.exchange(best, &count, &*watch)?;
        let best = g.hops(best, &count, &*watch)?;
        seen.costs.push(best.cost);
        states = vec![best.x];
        *fitted += 1;
        watch.fitted(n);
        if !task.counts.contains(&n) {
            continue;
        }
        let filters = params_to_filters(&count.kinds, &states[0], Some(&count.lb), Some(&count.ub));
        let (filters, twin_finish) = saved(data, task, &filters, &|| watch.stopped()).ok_or(FitError::Stopped)?;
        if let Some(plain) = twin_finish {
            seen.twin_finishes.insert(n, plain);
        }
        let go_on = watch.kept(n, &filters);
        out.insert(n, filters);
        if !go_on {
            break;
        }
    }
    Ok(out)
}

/// The fit of n peaking filters with the task's shelves: their types, and the parameters' bounds and scales.
struct Count {
    n: usize,
    kinds: Vec<Kind>,
    lb: Vec<f64>,
    ub: Vec<f64>,
    scale: Vec<f64>,
}

impl Count {
    fn new(g: &Grower, n: usize) -> Count {
        let kinds = g.kinds(n);
        let (lb, ub, scale) = bounds(&kinds, g.task);
        Count { n, kinds, lb, ub, scale }
    }
}

/// splitmix64: the random jumps' numbers.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// From 0 to 1, 1 left out.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    /// A normal deviate (Box-Muller).
    fn normal(&mut self) -> f64 {
        let (u, v) = (self.unit().max(1e-300), self.unit());
        (-2.0 * u.ln()).sqrt() * (2.0 * PI * v).cos()
    }
}

/// The parameters with peak k left out (the low shelf first, the peaks, the high shelf last).
fn without(x: &[f64], lows: usize, k: usize) -> Vec<f64> {
    let at = 3 * (lows + k);
    [&x[..at], &x[at + 3..]].concat()
}

/// The parameters with a new peak put after the others.
fn with_new(x: &[f64], lows: usize, n_before: usize, p: [f64; 3]) -> Vec<f64> {
    let at = 3 * (lows + n_before);
    [&x[..at], &p[..], &x[at..]].concat()
}

/// Each parameter within its bounds by 1e-9, as grow.rs starts its fits.
fn clip(x: &[f64], lb: &[f64], ub: &[f64]) -> Vec<f64> {
    (0..x.len()).map(|k| x[k].max(lb[k] + 1e-9).min(ub[k] - 1e-9)).collect()
}

/// The objective (half the sum of the squared residual, the app's) of filters of these types at x.
fn objective(data: &FitData, kinds: &[Kind], x: &[f64], mu: f64) -> f64 {
    let mut m = Model::new(data, kinds, mu);
    let f = m.residual(x);
    0.5 * f.iter().map(|v| v * v).sum::<f64>()
}

/// Two starts the same filter (within the margin a fit clips its start by).
fn same_start(a: &[f64; 3], b: &[f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-9)
}

/// The places' starts, then the grid's, less each grid start equal to one already in the list.
fn union(places: Vec<[f64; 3]>, grid: Vec<[f64; 3]>) -> Vec<[f64; 3]> {
    let mut out = places;
    for p in grid {
        if !out.iter().any(|o| same_start(o, &p)) {
            out.push(p);
        }
    }
    out
}

/// One task as it grows.
struct Grower<'a> {
    data: &'a FitData,
    task: &'a Task,
    lows: usize,
    highs: usize,
    /// Where a new filter may start, and the third of an octave the error is averaged over around each frequency.
    within: Vec<bool>,
    windows: Vec<(Range<usize>, f64)>,
    grid: Grid,
}

impl<'a> Grower<'a> {
    fn new(data: &'a FitData, task: &'a Task) -> Grower<'a> {
        Grower {
            data,
            task,
            lows: usize::from(task.shelves.low),
            highs: usize::from(task.shelves.high),
            within: start_range(&data.fb, task),
            windows: third_octave(&data.fb),
            grid: Grid::new(data, task),
        }
    }

    /// The types of n peaking filters with the task's shelves: the low shelf first, the high one last.
    fn kinds(&self, n: usize) -> Vec<Kind> {
        [vec![Kind::LowShelf; self.lows], vec![Kind::Peak; n], vec![Kind::HighShelf; self.highs]].concat()
    }

    /// One fit from x0 (clipped into the bounds): None when it ran into numerical trouble. The exact slopes need every
    /// shelf's Q at most 1/√2: with a higher Q limit, a task with shelves is fitted by the app's finite differences.
    fn fit(&self, count: &Count, x0: &[f64], watch: &dyn Watch) -> Result<Option<Solution>, FitError> {
        let (lb, ub) = (&count.lb, &count.ub);
        let x0 = clip(x0, lb, ub);
        let mut fitter: Box<dyn Fitter> = if ExactModel::shelves_fit(&count.kinds, ub) {
            Box::new(ExactModel::new(self.data, &count.kinds, self.task.fight))
        } else {
            Box::new(Model::new(self.data, &count.kinds, self.task.fight))
        };
        let stop = || watch.stopped();
        let tol = Method::Best.tol();
        match least_squares(&mut *fitter, &x0, lb, ub, &count.scale, GROW_NFEV, tol, &stop) {
            Ok(s) if s.cost.is_finite() => Ok(Some(s)),
            Ok(_) | Err(Halt::Trouble) => Ok(None),
            Err(Halt::Stopped) => Err(FitError::Stopped),
        }
    }

    /// The error on the scored range of a state's filters (n_before peaks).
    fn error(&self, x: &[f64], n_before: usize) -> Vec<f64> {
        if x.is_empty() { self.data.d0.clone() } else { model::error(self.data, &self.kinds(n_before), x) }
    }

    /// The new peaks tried after a state of n_before peaks ([log10 Hz, dB, ln Q] each): `tries` places of the
    /// smoothed error, then the grid's best.
    fn new_peaks(&self, x: &[f64], n_before: usize, tries: usize) -> Vec<[f64; 3]> {
        let err = self.error(x, n_before);
        let sm = smoothed(&self.windows, &err);
        let at_places: Vec<[f64; 3]> = places(&self.data.fb, &sm, &self.within, tries)
            .into_iter()
            .map(|i| {
                let (fc, g, q) = new_filter(&self.data.fb, &sm, i, self.task);
                [fc, g, q]
            })
            .collect();
        union(at_places, self.grid.best(&err, self.task, GRID_BEST))
    }

    /// The shelves' starting parameters: 1.7.17's (105 Hz and 10 kHz, Q 0.7) at these gains.
    fn shelves_at(&self, low_db: f64, high_db: f64) -> Vec<f64> {
        let mut x = Vec::new();
        if self.lows > 0 {
            x.extend([105f64.log10(), low_db, 0.7f64.ln()]);
        }
        if self.highs > 0 {
            x.extend([10000f64.log10(), high_db, 0.7f64.ln()]);
        }
        x
    }

    /// The shelves' gains that would cancel the error beyond their corners (low: up to 105 Hz; high: the octave below
    /// 10 kHz, the top of the scored range), within the limits.
    fn shelf_levels(&self) -> (f64, f64) {
        let fb = &self.data.fb;
        let mean = |keep: &dyn Fn(f64) -> bool| {
            let v: Vec<f64> = (0..fb.len()).filter(|&j| keep(fb[j])).map(|j| self.data.d0[j]).collect();
            if v.is_empty() { 0.0 } else { -v.iter().sum::<f64>() / v.len() as f64 }
        };
        let (lo, hi) = (self.task.gain_min, self.task.gain_max);
        (mean(&|f| f <= 105.0).clamp(lo, hi), mean(&|f| (5000.0..=10000.0).contains(&f)).clamp(lo, hi))
    }

    /// What a task's first fit starts from: no filter without shelves; with shelves, both 0 dB shelves (1.7.17's
    /// start) and shelves that cancel the error beyond their corners.
    fn first_states(&self) -> Vec<Vec<f64>> {
        if self.lows + self.highs == 0 {
            return vec![Vec::new()];
        }
        let (l, h) = self.shelf_levels();
        vec![self.shelves_at(0.0, 0.0), self.shelves_at(l, h)]
    }

    /// The fits of one count from one state: each new peak tried, fitted.
    fn grow_state(
        &self,
        state: &[f64],
        count: &Count,
        watch: &dyn Watch,
        out: &mut Vec<Solution>,
    ) -> Result<(), FitError> {
        let n = count.n;
        for p in self.new_peaks(state, n - 1, Method::Best.tries()) {
            if let Some(s) = self.fit(count, &with_new(state, self.lows, n - 1, p), watch)? {
                out.push(s);
            }
        }
        Ok(())
    }

    /// The exchange moves on a count's winner: the filters whose loss costs least, and one of each pair of near twins
    /// and each filter under 0.05 dB (the saving would merge or drop them), each taken out and put back where the
    /// error is largest, fitted again and kept when the objective falls.
    fn exchange(&self, best: Solution, count: &Count, watch: &dyn Watch) -> Result<Solution, FitError> {
        let n = count.n;
        if n < 2 {
            return Ok(best);
        }
        let minus = self.kinds(n - 1);
        let mut removal: Vec<(f64, usize)> = (0..n)
            .map(|k| (objective(self.data, &minus, &without(&best.x, self.lows, k), self.task.fight), k))
            .collect();
        removal.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut freed: Vec<usize> = removal.iter().take(EXCHANGES).map(|r| r.1).collect();
        let peak = |k: usize| &best.x[3 * (self.lows + k)..3 * (self.lows + k) + 3];
        // (near twins as the saving sees them: one spot within 0.02 octave, a like Q)
        let twins = |a: &[f64], b: &[f64]| ((b[0] - a[0]) * LOG2_10).abs() < 0.02 && (b[2] - a[2]).abs() < 0.05;
        for a in 0..n {
            if peak(a)[1].abs() < 0.05 && !freed.contains(&a) {
                freed.push(a);
            }
            for b in a + 1..n {
                if twins(peak(a), peak(b)) && !freed.contains(&b) {
                    freed.push(b);
                }
            }
        }
        let mut out = best.clone();
        for k in freed {
            let mut rest = without(&best.x, self.lows, k);
            // (a freed twin's gain goes to the filter it sat on, as the saving merges them)
            for j in 0..n - 1 {
                let o = if j < k { j } else { j + 1 };
                if twins(peak(k), peak(o)) {
                    let at = 3 * (self.lows + j) + 1;
                    rest[at] = (rest[at] + peak(k)[1]).clamp(count.lb[at], count.ub[at]);
                    break;
                }
            }
            for p in self.new_peaks(&rest, n - 1, EXCHANGE_PLACES) {
                if let Some(s) = self.fit(count, &with_new(&rest, self.lows, n - 1, p), watch)?
                    && s.cost < out.cost
                {
                    out = s;
                }
            }
        }
        Ok(out)
    }

    /// The random jumps from a count's winner: half of them move one filter to one of the places, the others shake
    /// two filters (about a fifth of an octave, 1 dB and a quarter in ln Q); each fitted again and kept when the
    /// objective falls. The numbers come from the task's seed and the count.
    fn hops(&self, best: Solution, count: &Count, watch: &dyn Watch) -> Result<Solution, FitError> {
        let n = count.n;
        let mut rng = Rng(self.task.seed ^ (n as u64).wrapping_mul(0xD1B5_4A32_D192_ED03));
        let mut out = best;
        for _ in 0..HOPS {
            let x0 = if rng.unit() < 0.5 {
                let k = rng.below(n);
                let rest = without(&out.x, self.lows, k);
                let tried = self.new_peaks(&rest, n - 1, HOP_PLACES);
                if tried.is_empty() {
                    continue;
                }
                let at = rng.below(tried.len());
                with_new(&rest, self.lows, n - 1, tried[at])
            } else {
                let mut x = out.x.clone();
                let first = rng.below(n);
                let second = if n > 1 { (first + 1 + rng.below(n - 1)) % n } else { first };
                for k in if first == second { vec![first] } else { vec![first, second] } {
                    let at = 3 * (self.lows + k);
                    x[at] += 0.2 * LOG10_2 * rng.normal();
                    x[at + 1] += rng.normal();
                    x[at + 2] += 0.25 * rng.normal();
                }
                x
            };
            if let Some(s) = self.fit(count, &x0, watch)?
                && s.cost < out.cost
            {
                out = s;
            }
        }
        Ok(out)
    }
}

/// The grid of new filters (Vairetti 2018's start, the study's research): frequencies spread evenly in octaves over
/// where a new filter may start, × Q values over the task's range, each filter's dB at 1 dB of gain on the scored
/// range.
struct Grid {
    /// log10 Hz and ln Q of each.
    filters: Vec<[f64; 2]>,
    shapes: Vec<Vec<f64>>,
    /// Each shape's sum of squares.
    norms: Vec<f64>,
}

impl Grid {
    fn new(data: &FitData, task: &Task) -> Grid {
        let mut filters = Vec::new();
        let mut shapes = Vec::new();
        // (no frequency in the scored range: no grid, as 1.7.17's method finds no place there)
        let (Some(&first), Some(&last)) = (data.fb.first(), data.fb.last()) else {
            return Grid { filters, shapes, norms: Vec::new() };
        };
        let lo = task.freq_low.max(first);
        let hi = task.freq_high.min(PLACE_TOP).min(last);
        let (lo, hi) = if lo < hi { (lo, hi) } else { (first, last) };
        for i in 0..GRID_SIZE {
            let fc = (lo.log10() + (hi.log10() - lo.log10()) * i as f64 / (GRID_SIZE - 1) as f64).min(hi.log10());
            for k in 0..GRID_QS {
                let lq = task.q_min.ln() + (task.q_max.ln() - task.q_min.ln()) * k as f64 / (GRID_QS - 1) as f64;
                let r = Response::of_params(Kind::Peak, &[fc, 1.0, lq], data.fs);
                shapes.push(data.fb.iter().map(|&f| r.db(phi(f, data.fs))).collect::<Vec<f64>>());
                filters.push([fc, lq]);
            }
        }
        let norms = shapes.iter().map(|s| s.iter().map(|v| v * v).sum::<f64>()).collect();
        Grid { filters, shapes, norms }
    }

    /// The `tries` best new filters for this error (each with its best gain within the limits, ranked by how much it
    /// lowers the squared error), each more than half an octave from the ones before.
    fn best(&self, err: &[f64], task: &Task, tries: usize) -> Vec<[f64; 3]> {
        let mut scored: Vec<(f64, [f64; 3])> = self
            .shapes
            .iter()
            .zip(&self.norms)
            .zip(&self.filters)
            .map(|((s, &nn), p)| {
                let es: f64 = s.iter().zip(err).map(|(a, b)| a * b).sum();
                let g = (-es / nn).clamp(task.gain_min, task.gain_max);
                (-(2.0 * g * es + g * g * nn), [p[0], g, p[1]])
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out: Vec<[f64; 3]> = Vec::new();
        for (_, p) in scored {
            if out.len() >= tries {
                break;
            }
            if out.iter().all(|o| ((p[0] - o[0]) * LOG2_10).abs() > 0.5) {
                out.push(p);
            }
        }
        out
    }
}

/// Filters as the app saves them: the rounding finish; when it leaves near twins that the saving merges, the better
/// (lower objective) of two EQs without them: those twins merged and finished again, and the finish made again
/// without a step into twins. With them, in that case, the finish that left the twins. None when `stop` said so.
fn saved(
    data: &FitData,
    task: &Task,
    filters: &[Filter],
    stop: &dyn Fn() -> bool,
) -> Option<(Vec<Filter>, Option<Vec<Filter>>)> {
    let (plain, _) = round_finish(data, task, filters, false, stop)?;
    if merge_twins(plain.clone(), task).len() == plain.len() {
        return Some((plain, None));
    }
    let merged = twin_free(data, task, merge_twins(plain.clone(), task), stop)?;
    let kept_apart = twin_free(data, task, filters.to_vec(), stop)?;
    Some((if kept_apart.1 < merged.1 { kept_apart.0 } else { merged.0 }, Some(plain)))
}

/// The rounding finish with no step into near twins that the saving merges; twins that were there merged as the
/// saving merges them and the finish run again (each time with fewer filters). The filters and their objective.
fn twin_free(data: &FitData, task: &Task, filters: Vec<Filter>, stop: &dyn Fn() -> bool) -> Option<(Vec<Filter>, f64)> {
    let mut out = round_finish(data, task, &filters, true, stop)?;
    loop {
        let merged = merge_twins(out.0.clone(), task);
        if merged.len() == out.0.len() {
            return Some(out);
        }
        out = round_finish(data, task, &merged, true, stop)?;
    }
}

/// Whether filter f, put in the place of the filters `skip`, would be a near twin that the saving merges with
/// another of `cur`.
fn twin_of(f: &Filter, skip: &[usize], cur: &[Filter], task: &Task) -> bool {
    cur.iter().enumerate().any(|(j, o)| !skip.contains(&j) && mergeable(f, o, task))
}

/// The objective of filters' dB rows from their running sums (each frequency's total and sum of sizes) with these
/// rows changed (`changes`: a filter and its new row), the gains' squares summed `g2`: one pass over the frequencies.
#[allow(clippy::too_many_arguments)]
fn sums_cost(
    data: &FitData,
    kl2: f64,
    km2: f64,
    ka: f64,
    total: &[f64],
    sizes: &[f64],
    rows: &[Vec<f64>],
    changes: &[(usize, &[f64])],
    g2: f64,
) -> f64 {
    let (nb, w) = (data.nb(), data.phi.len());
    let mut c = kl2 * g2;
    let mut above = 0.0;
    for j in 0..w {
        let (mut t, mut s) = (total[j], sizes[j]);
        for (i, r) in changes {
            t += r[j] - rows[*i][j];
            s += r[j].abs() - rows[*i][j].abs();
        }
        if j < nb {
            let e = data.d0[j] + t;
            c += e * e + km2 * (s - t.abs()).powi(2);
        } else {
            above += t;
        }
    }
    if w > nb {
        let a = ka * above / (w - nb) as f64;
        c += a * a;
    }
    0.5 * c
}

/// The rounding finish: the saved filters (by frequency, whole Hz, 0.1 dB, Q 0.01) moved a step at a time (1 Hz,
/// 0.1 dB, Q 0.01; two neighbours' gains in opposite steps) while the objective falls, each value on the saving's
/// steps and within the task's limits, every gain at least 0.1 dB, and with `no_twins` no step making two filters
/// near twins that the saving merges; at most 200 passes. The objective comes from each frequency's running sums, so
/// a try costs one pass over the frequencies. The filters kept by frequency, as the saving keeps them, and their
/// objective. `stop` is read before each pass (None: stopped), as a fit reads it before each step.
pub(crate) fn round_finish(
    data: &FitData,
    task: &Task,
    filters: &[Filter],
    no_twins: bool,
    stop: &dyn Fn() -> bool,
) -> Option<(Vec<Filter>, f64)> {
    let n = filters.len();
    let (nb, w) = (data.nb(), data.phi.len());
    let kl2 = nb as f64 * data.penalties.gain;
    let km2 = task.fight;
    let ka = (nb as f64 * data.penalties.treble_guard).sqrt();
    let kinds: Vec<Kind> = filters.iter().map(|f| Kind::of(&f.kind).unwrap_or(Kind::Peak)).collect();
    let sq = shelf_q(task.q_min, task.q_max);
    let limits: Vec<([f64; 2], [f64; 2])> = kinds
        .iter()
        .map(|k| match k {
            Kind::Peak => ([task.freq_low, task.freq_high], [task.q_min, task.q_max]),
            Kind::LowShelf => (task.shelves.low_freq, [sq.0, sq.1]),
            Kind::HighShelf => (task.shelves.high_freq, [sq.0, sq.1]),
        })
        .collect();
    let row = |kind: Kind, f: &Filter| -> Vec<f64> {
        let r = Response::of_params(kind, &[f.freq.log10(), f.gain, f.q.ln()], data.fs);
        data.phi.iter().map(|&p| r.db(p)).collect()
    };
    let ok = |i: usize, f: &Filter| {
        let (fr, qr) = limits[i];
        f.freq >= fr[0] - 1e-9
            && f.freq <= fr[1] + 1e-9
            && f.q >= qr[0] - 1e-9
            && f.q <= qr[1] + 1e-9
            && f.gain >= task.gain_min - 1e-9
            && f.gain <= task.gain_max + 1e-9
            && f.gain.abs() >= 0.1 - 1e-9
    };
    let r1 = |v: f64| (v * 10.0).round() / 10.0;
    let r2 = |v: f64| (v * 100.0).round() / 100.0;
    let mut cur: Vec<Filter> = filters.to_vec();
    let mut rows: Vec<Vec<f64>> = cur.iter().zip(&kinds).map(|(f, k)| row(*k, f)).collect();
    let (mut total, mut sizes) = (vec![0.0; w], vec![0.0; w]);
    for r in &rows {
        for j in 0..w {
            total[j] += r[j];
            sizes[j] += r[j].abs();
        }
    }
    let mut g2: f64 = cur.iter().map(|f| f.gain * f.gain).sum();
    let mut best = sums_cost(data, kl2, km2, ka, &total, &sizes, &rows, &[], g2);
    // (a kept move: the sums take the new rows' place)
    let take = |rows: &mut Vec<Vec<f64>>, total: &mut Vec<f64>, sizes: &mut Vec<f64>, i: usize, new: Vec<f64>| {
        for j in 0..w {
            total[j] += new[j] - rows[i][j];
            sizes[j] += new[j].abs() - rows[i][j].abs();
        }
        rows[i] = new;
    };
    for _ in 0..ROUND_PASSES {
        if stop() {
            return None;
        }
        let mut better = false;
        for i in 0..n {
            for (what, step) in [(0, 1.0), (0, -1.0), (1, 0.1), (1, -0.1), (2, 0.01), (2, -0.01)] {
                let mut f = cur[i].clone();
                match what {
                    0 => f.freq += step,
                    1 => f.gain = r1(f.gain + step),
                    _ => f.q = r2(f.q + step),
                }
                if !ok(i, &f) || (no_twins && twin_of(&f, &[i], &cur, task)) {
                    continue;
                }
                let new_row = row(kinds[i], &f);
                let g2n = g2 - cur[i].gain * cur[i].gain + f.gain * f.gain;
                let c = sums_cost(data, kl2, km2, ka, &total, &sizes, &rows, &[(i, &new_row)], g2n);
                if c < best - 1e-12 * best.abs() {
                    best = c;
                    g2 = g2n;
                    take(&mut rows, &mut total, &mut sizes, i, new_row);
                    cur[i] = f;
                    better = true;
                }
            }
        }
        // (two neighbours by frequency: one gain a step up, the other a step down)
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| cur[a].freq.total_cmp(&cur[b].freq));
        for pair in order.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            for step in [0.1, -0.1] {
                let (mut fa, mut fb) = (cur[a].clone(), cur[b].clone());
                fa.gain = r1(fa.gain + step);
                fb.gain = r1(fb.gain - step);
                let twins = || {
                    mergeable(&fa, &fb, task) || twin_of(&fa, &[a, b], &cur, task) || twin_of(&fb, &[a, b], &cur, task)
                };
                if !ok(a, &fa) || !ok(b, &fb) || (no_twins && twins()) {
                    continue;
                }
                let (ra, rb) = (row(kinds[a], &fa), row(kinds[b], &fb));
                let g2n = g2 - cur[a].gain.powi(2) - cur[b].gain.powi(2) + fa.gain.powi(2) + fb.gain.powi(2);
                let c = sums_cost(data, kl2, km2, ka, &total, &sizes, &rows, &[(a, &ra), (b, &rb)], g2n);
                if c < best - 1e-12 * best.abs() {
                    best = c;
                    g2 = g2n;
                    take(&mut rows, &mut total, &mut sizes, a, ra);
                    take(&mut rows, &mut total, &mut sizes, b, rb);
                    cur[a] = fa;
                    cur[b] = fb;
                    better = true;
                }
            }
        }
        if !better {
            break;
        }
    }
    cur.sort_by(|a, b| a.freq.total_cmp(&b.freq));
    Some((cur, best))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Penalties;
    use crate::grow::Every;
    use crate::response::filter_db;
    use crate::task::Shelves;

    const FS: f64 = 48000.0;

    /// 48 frequencies an octave from 20 Hz to 20 kHz.
    fn grid() -> Vec<f64> {
        (0..480).map(|i| 20.0 * 2f64.powf(i as f64 / 48.0)).filter(|&v| v <= 20000.0).collect()
    }

    fn data_of(meas: &[f64]) -> FitData {
        let f = grid();
        FitData::new(&f, meas, &vec![0.0; f.len()], [20.0, 10000.0], FS, Penalties { gain: 5e-5, treble_guard: 0.02 })
    }

    /// A bump at 150 Hz, a dip at 3 kHz, a narrow bump at 8 kHz.
    fn data() -> FitData {
        let bump = |v: f64, at: f64, db: f64, wide: f64| db * (-((v / at).log2() / wide).powi(2)).exp();
        let meas: Vec<f64> = grid()
            .iter()
            .map(|&v| bump(v, 150.0, 6.0, 0.5) + bump(v, 3000.0, -5.0, 0.3) + bump(v, 8000.0, 4.0, 0.15))
            .collect();
        data_of(&meas)
    }

    fn task(top: usize, low_shelf: bool, seed: u64) -> Task {
        Task {
            counts: (1..=top).collect(),
            freq_low: 20.0,
            freq_high: 16000.0,
            gain_min: -7.0,
            gain_max: 10.0,
            q_min: 0.5,
            q_max: 5.0,
            shelves: Shelves { low: low_shelf, high: false, low_freq: [20.0, 400.0], high_freq: [1000.0, 16000.0] },
            fight: 0.003,
            seed,
        }
    }

    fn peak(freq: f64, gain: f64, q: f64) -> Filter {
        Filter::new("PK", freq, gain, q)
    }

    /// The objective of filters as saved (their own types and values).
    fn objective_of(data: &FitData, filters: &[Filter], mu: f64) -> f64 {
        let kinds: Vec<Kind> = filters.iter().map(|f| Kind::of(&f.kind).unwrap_or(Kind::Peak)).collect();
        let x: Vec<f64> = filters.iter().flat_map(|f| [f.freq.log10(), f.gain, f.q.ln()]).collect();
        objective(data, &kinds, &x, mu)
    }

    fn twins_left(filters: &[Filter], task: &Task) -> bool {
        merge_twins(filters.to_vec(), task).len() != filters.len()
    }

    #[test]
    fn the_random_jumps_numbers_are_splitmix64s() {
        // (the reference splitmix64.c's first values from the seed 1234567, as widely quoted; worked out again in
        // Python, 2026-12-21)
        let mut r = Rng(1234567);
        assert_eq!([r.next(), r.next(), r.next()], [6457827717110365317, 3203168211198807973, 9817491932198370423]);
        let mut r = Rng(7);
        let units: Vec<f64> = (0..1000).map(|_| r.unit()).collect();
        assert!(units.iter().all(|u| (0.0..1.0).contains(u)));
        assert!((0..1000).all(|_| r.below(3) < 3));
    }

    #[test]
    fn the_union_keeps_the_places_first_and_leaves_out_equal_grid_starts() {
        let (a, b, c) = ([2.0, 3.0, 0.1], [3.5, -4.0, 1.2], [3.9, 2.0, -0.3]);
        let near_b = [b[0] + 1e-12, b[1], b[2] - 1e-12];
        assert_eq!(union(vec![a, b], vec![near_b, c]), vec![a, b, c]);
        // (a start a hair further off is another start)
        let off_b = [b[0], b[1] + 1e-6, b[2]];
        assert_eq!(union(vec![a, b], vec![off_b]), vec![a, b, off_b]);
    }

    #[test]
    fn each_new_filter_starts_at_the_places_then_the_grids_best() {
        let d = data();
        for shelf in [false, true] {
            let t = task(4, shelf, 0);
            let g = Grower::new(&d, &t);
            let state = g.shelves_at(0.0, 0.0);
            let err = g.error(&state, 0);
            let sm = smoothed(&g.windows, &err);
            let at_places: Vec<[f64; 3]> = places(&d.fb, &sm, &g.within, 4)
                .into_iter()
                .map(|i| {
                    let (fc, gain, q) = new_filter(&d.fb, &sm, i, &t);
                    [fc, gain, q]
                })
                .collect();
            let grid = g.grid.best(&err, &t, GRID_BEST);
            assert_eq!(g.new_peaks(&state, 0, 4), union(at_places.clone(), grid.clone()), "shelf {shelf}");
            assert_eq!((at_places.len(), grid.len()), (4, 2), "shelf {shelf}");
            // (the grid's best: half an octave apart, each at its best gain within the limits)
            assert!(((grid[0][0] - grid[1][0]) * LOG2_10).abs() > 0.5);
            assert!(grid.iter().all(|p| (t.gain_min..=t.gain_max).contains(&p[1]) && p[1] != 0.0));
        }
    }

    #[test]
    fn a_task_repeats_exactly_and_its_seed_moves_its_random_jumps() {
        let d = data();
        let grown = |seed: u64| {
            let (mut fitted, mut seen) = (0, Seen::default());
            let by_count = grow(&d, &task(6, true, seed), &mut Every, &mut fitted, &mut seen).expect("the fits");
            (by_count, seen.costs, fitted)
        };
        let (first, again, other) = (grown(5), grown(5), grown(6));
        assert_eq!(first, again);
        assert_eq!((first.0.len(), first.2), (6, 6));
        // (another seed: other jumps, so some count's fit ends elsewhere)
        assert_ne!(first.1, other.1);
        // (on 1 thread or 3, each task with its own seed: the same EQs)
        let tasks: Vec<Task> = (0..4).map(|i| task(5, i % 2 == 0, i)).collect();
        let on = |threads| crate::pool::grow_all(&d, &tasks, Method::Best, threads, |_| Every).expect("the fits");
        assert_eq!(on(1), on(3));
    }

    #[test]
    fn the_rounding_finish_keeps_the_savings_steps_and_limits_and_lowers_the_objective() {
        let d = data();
        let t = task(3, false, 0);
        let start = vec![peak(150.0, -5.0, 1.0), peak(3000.0, 4.0, 2.0), peak(8000.0, -3.0, 3.0)];
        let (done, cost) = round_finish(&d, &t, &start, false, &|| false).expect("not stopped");
        assert_eq!(done.len(), 3);
        for f in &done {
            assert!(
                f.freq.fract() == 0.0
                    && (f.gain * 10.0).fract().abs() < 1e-9
                    && (f.q * 100.0 - (f.q * 100.0).round()).abs() < 1e-9,
                "{f:?}"
            );
            assert!(
                (t.gain_min..=t.gain_max).contains(&f.gain)
                    && f.gain.abs() >= 0.1
                    && (t.q_min..=t.q_max).contains(&f.q),
                "{f:?}"
            );
        }
        assert!(done.windows(2).all(|w| w[0].freq <= w[1].freq));
        assert!(objective_of(&d, &done, t.fight) < objective_of(&d, &start, t.fight));
        assert!((cost - objective_of(&d, &done, t.fight)).abs() < 1e-9 * cost);
        // (Cancel: a finish asked to stop gives nothing)
        assert_eq!(round_finish(&d, &t, &start, false, &|| true), None);
    }

    #[test]
    fn no_near_twins_the_saving_merges_after_the_finish() {
        // (an error that is two +5 dB filters at 3 kHz, Q 3: one +10 dB filter is another shape, so with no penalty
        // for gains or for filters that fight, the plain finish moves the two Qs into twins the saving merges)
        let f = grid();
        let bell = filter_db(Kind::Peak, &f, 3000.0, 5.0, 3.0, FS);
        let meas: Vec<f64> = bell.iter().map(|v| -2.0 * v).collect();
        let d = FitData::new(
            &f,
            &meas,
            &vec![0.0; f.len()],
            [20.0, 10000.0],
            FS,
            Penalties { gain: 0.0, treble_guard: 0.02 },
        );
        let t = Task { fight: 0.0, ..task(2, false, 0) };
        let start = vec![peak(3000.0, 5.0, 3.0), peak(3000.0, 5.0, 3.16)];
        assert!(!twins_left(&start, &t));
        let (plain, _) = round_finish(&d, &t, &start, false, &|| false).expect("not stopped");
        assert!(twins_left(&plain, &t), "{plain:?}");
        // (kept apart: no step into twins, so the Qs stay more than 5 % apart)
        let (apart, apart_cost) = round_finish(&d, &t, &start, true, &|| false).expect("not stopped");
        assert!(apart.len() == 2 && !twins_left(&apart, &t), "{apart:?}");
        assert!((apart[0].q.max(apart[1].q) / apart[0].q.min(apart[1].q)).ln() >= 0.05, "{apart:?}");
        assert!(objective_of(&d, &apart, t.fight) < objective_of(&d, &start, t.fight));
        // (saved: the better of the twins merged and finished again, and the finish kept apart)
        let (merged, merged_cost) = twin_free(&d, &t, merge_twins(plain.clone(), &t), &|| false).expect("not stopped");
        assert!(merged.len() == 1 && !twins_left(&merged, &t), "{merged:?}");
        let kept = saved(&d, &t, &start, &|| false).expect("not stopped");
        // (and the finish that left the twins, for the checks against the study's files)
        assert_eq!(kept, (if apart_cost < merged_cost { apart } else { merged }, Some(plain)));
        // (twins that rounding itself made: merged as the saving merges them, then finished again)
        let rounded = vec![peak(3000.0, 5.0, 3.0), peak(3003.0, 5.0, 3.05)];
        assert!(twins_left(&rounded, &t));
        let (again, _) = twin_free(&d, &t, rounded.clone(), &|| false).expect("not stopped");
        assert!(again.len() == 1 && !twins_left(&again, &t), "{again:?}");
        assert!(!twins_left(&saved(&d, &t, &rounded, &|| false).expect("not stopped").0, &t));
    }
}
