//! Best fit on fixed bands, a graphic EQ (engines.graphic_run and _graphic_fit): the bands stay where they are and
//! only their gains are fitted, within the sliders' range and each a multiple of their step. The fit is smooth first
//! (SciPy's least squares from 0 dB, its derivatives by finite differences), then every gain is set to the nearest step
//! and moved a step up or down while that lowers the error, so what you set on the sliders is exactly what was
//! scored. A band at or above 0.49 × the sample rate can't be made and is left out. An EQ app with several band
//! counts (FxSound) gets one result for each count, in rising order; the pick among them is every layout's.
//!
//! The fits run one after the other on the caller's thread: FxSound's 5 counts took 0.15 to 0.31 s together in
//! 1.7.17 (measured 2026-11-24). Cancel is read before each count and at each least-squares step.

use std::sync::atomic::{AtomicBool, Ordering};

use base::pyjson::Value;
use curves::Filter;
use eqset::layouts;
use eqset::py;
use eqset::settings::Rules;
use nalgebra::linalg::{QR, SVD};
use nalgebra::{DMatrix, DVector};

use crate::data::guard_top;
use crate::lsq::{Fitter, Halt, least_squares, solve_lsq_trust_region};
use crate::numpy::{dot, pairwise_sum};
use crate::response::{Kind, Response, phi};
use crate::run::{Engine, Progress, RunCurves, RunError, RunResult, band_of, rate_of, section};
use crate::run_score::score;

/// The fixed-band run's results: one, or one for each band count of an EQ app that has several.
pub(crate) fn bands_run(
    cfg: &Value,
    curves: RunCurves,
    stop: &AtomicBool,
    progress: &(dyn Fn(&Progress) + Sync),
) -> Result<Vec<RunResult>, RunError> {
    let bf = section(cfg, "best_fit");
    let layout = bf.get("layout").and_then(Value::as_str).unwrap_or("");
    let message = format!("Best fit: adjusting band gains ({})", layouts::name(layout));
    let no_bands =
        || RunError::Refused("Your bands: enter at least one frequency (Settings \u{203a} Limits)".to_owned());
    let offered = layouts::counts(layout);
    let sets: Vec<(Vec<f64>, Value)> = if offered.is_empty() {
        vec![band_set(bf, None).ok_or_else(no_bands)?]
    } else {
        offered.iter().map(|&n| band_set(bf, Some(n))).collect::<Option<_>>().ok_or_else(no_bands)?
    };
    let say = |done: usize| progress(&Progress { done, total: sets.len(), message: message.clone() });
    let mut out = Vec::new();
    for (i, (freqs, q)) in sets.iter().enumerate() {
        if stop.load(Ordering::SeqCst) {
            return Err(RunError::Canceled);
        }
        say(i);
        out.push(bands_fit(cfg, curves, freqs, q, stop)?);
    }
    say(sets.len());
    Ok(out)
}

/// A fixed-band layout's (centre frequencies, Q), of band count n for a layout with counts; the Q as the layout's table
/// writes it (an int or a float), your own bands' as a float.
fn band_set(bf: &Value, n: Option<usize>) -> Option<(Vec<f64>, Value)> {
    let layout = bf.get("layout").and_then(Value::as_str).unwrap_or("");
    let freqs = |xs: &[py::Num]| xs.iter().map(|x| x.f64()).collect::<Vec<f64>>();
    if let Some(n) = n
        && let Some((_, sets)) = layouts::tables().counts.iter().find(|(k, _)| k == layout)
    {
        let set = sets.iter().find(|s| s.count == n)?;
        return Some((freqs(&set.freqs), set.q.value()));
    }
    if let Some(f) = layouts::fixed(layout) {
        return Some((freqs(&f.freqs), f.q.value()));
    }
    let (own, q) = layouts::bands(bf, None)?;
    Some((own, Value::Float(q)))
}

/// The sliders' (lowest, highest, step): best_fit.bands', kept within a graphic EQ app's stated range and steps and
/// within the settings' own limits (layouts.sliders), the range as Python's max and min leave it (an int or a float).
fn sliders(bf: &Value) -> Option<(Value, Value, f64)> {
    let b = bf.get("bands")?;
    let float = |v: &Value| match v {
        Value::Str(s) => py::float_of(s),
        other => py::as_f64(other),
    };
    let own = layouts::sliders_of(bf.get("layout").and_then(Value::as_str).unwrap_or(""));
    let (app_lo, app_hi) = own
        .and_then(|s| s.gain)
        .map_or((Value::Float(f64::NEG_INFINITY), Value::Float(f64::INFINITY)), |(lo, hi)| (lo.value(), hi.value()));
    let rules = Rules::this_pc();
    let floor = rules.limit("best_fit.bands.gain_min").map_or(Value::Int(-16), |l| l.min.value());
    let ceiling = rules.limit("best_fit.bands.gain_max").map_or(Value::Int(35), |l| l.max.value());
    let lo = py::max2(&py::max2(&Value::Float(float(b.get("gain_min")?)?), &app_lo), &floor);
    let hi = py::min2(&py::min2(&Value::Float(float(b.get("gain_max")?)?), &app_hi), &ceiling);
    let step = match own.and_then(|s| s.step) {
        Some(step) => step.f64(),
        None => float(b.get("step")?)?,
    };
    Some((lo, hi, step))
}

/// The result of one set of fixed bands.
fn bands_fit(
    cfg: &Value,
    curves: RunCurves,
    freqs: &[f64],
    q: &Value,
    stop: &AtomicBool,
) -> Result<RunResult, RunError> {
    let bf = section(cfg, "best_fit");
    let (band, fs) = (band_of(cfg), rate_of(cfg));
    let freqs: Vec<f64> = freqs.iter().copied().filter(|&fc| fc < 0.49 * fs).collect();
    // (settings as with_auto leaves them always have bands: Python's KeyError said this)
    let (lo, hi, step) = sliders(bf).ok_or_else(|| RunError::Failed("'bands'".to_owned()))?;
    let (lo_db, hi_db) = (py::as_f64(&lo).unwrap_or(f64::NAN), py::as_f64(&hi).unwrap_or(f64::NAN));
    let bands = Bands::new(curves, band, fs, &freqs, py::as_f64(q).unwrap_or(f64::NAN));
    let n = freqs.len();
    let x = if n == 0 {
        Vec::new()
    } else {
        let (lb, ub) = (vec![lo_db; n], vec![hi_db; n]);
        // (what SciPy refuses before it fits, in its words)
        if lo_db >= hi_db {
            return Err(RunError::Refused("Each lower bound must be strictly less than each upper bound.".to_owned()));
        }
        let inside = lo_db <= 0.0 && 0.0 <= hi_db;
        if !inside {
            return Err(RunError::Refused("Initial guess is outside of provided bounds".to_owned()));
        }
        let mut gains =
            Gains { bands: &bands, lb: lb.clone(), ub: ub.clone(), last: None, jac: DMatrix::zeros(0, 0), step: None };
        let start = vec![0.0; n];
        if !bands.residual(&bands.rows(&start), &start).iter().all(|v| v.is_finite()) {
            return Err(RunError::Refused("Residuals are not finite in the initial point.".to_owned()));
        }
        let scale = vec![1.0; n];
        let stopped = || stop.load(Ordering::Relaxed);
        match least_squares(&mut gains, &start, &lb, &ub, &scale, 100 * n, 1e-8, &stopped) {
            Ok(solution) => solution.x,
            Err(Halt::Stopped) => return Err(RunError::Canceled),
            Err(Halt::Trouble) => return Err(RunError::Failed("SVD did not converge".to_owned())),
        }
    };
    let gains = stepped(&bands, &x, lo_db, hi_db, step);
    let q_db = py::as_f64(q).unwrap_or(f64::NAN);
    // (+ 0.0: no gain of -0.0)
    let filters: Vec<Filter> =
        freqs.iter().zip(&gains).map(|(&fc, &g)| Filter::new("PK", fc, py::round_places(g, 2) + 0.0, q_db)).collect();
    let s = score(&filters, curves, band, fs).map_err(RunError::Refused)?;
    Ok(RunResult {
        id: 0,
        engine: Engine::Graphic,
        rows: n,
        freq_low: None,
        freq_high: None,
        gain_min: lo,
        gain_max: hi,
        q_min: q.clone(),
        q_max: q.clone(),
        layout: bf.get("layout").cloned().unwrap_or_default(),
        step: Some(step),
        low_shelf: None,
        high_shelf: None,
        fight: None,
        n_filters: filters.len(),
        max_q: if filters.is_empty() { Value::Float(0.0) } else { q.clone() },
        filters,
        eq: s.eq,
        preamp: s.preamp,
        rms: s.rms,
        ear: s.ear,
        ear_at: s.ear_at,
        max_boost: s.max_boost,
    })
}

/// The smooth fit's gains on the sliders' steps: each to the nearest step within the range, then up to 50 rounds of a
/// step up or down on each band while that lowers the error.
fn stepped(bands: &Bands, x: &[f64], lo: f64, hi: f64, step: f64) -> Vec<f64> {
    let (step_lo, step_hi) = ((lo / step - 1e-9).ceil() * step, (hi / step + 1e-9).floor() * step);
    // (Python's min and max: the first of equals; np.clip: NaN stays NaN)
    let py_max = |a: f64, b: f64| if b > a { b } else { a };
    let py_min = |a: f64, b: f64| if b < a { b } else { a };
    let clip = |v: f64| if v.is_nan() { v } else { v.max(step_lo).min(step_hi) };
    let mut gains: Vec<f64> = x.iter().map(|v| clip((v / step).round_ties_even() * step)).collect();
    let mut rows = bands.rows(&gains);
    let mut best = bands.cost(&rows, &gains);
    for _ in 0..50 {
        let mut better = false;
        for i in 0..gains.len() {
            for d in [step, -step] {
                let mut trial = gains.clone();
                trial[i] = py_min(py_max(trial[i] + d, step_lo), step_hi);
                let kept = std::mem::replace(&mut rows[i], bands.row(i, trial[i]));
                let c = bands.cost(&rows, &trial);
                if c < best - 1e-12 {
                    (gains, best, better) = (trial, c, true);
                } else {
                    rows[i] = kept;
                }
            }
        }
        if !better {
            break;
        }
    }
    gains
}

/// One set of bands on the curves: what the fit makes small. The residual, one row each: the EQ minus what the target
/// needs on the fit range; above it (to 20 kHz) the EQ itself, weighted, so it stays near 0 dB where the measurement
/// isn't trusted; and each gain, weighted as Best fit's gain penalty, so a band that does nothing stays at 0 dB.
struct Bands {
    /// phi of the fit range's frequencies, then of those above it.
    phi: Vec<f64>,
    nb: usize,
    /// The target minus the measurement on the fit range.
    need: Vec<f64>,
    fc: Vec<f64>,
    q: f64,
    fs: f64,
    lam: f64,
    guard: f64,
}

impl Bands {
    fn new(curves: RunCurves, band: [f64; 2], fs: f64, freqs: &[f64], q: f64) -> Bands {
        let f = curves.f;
        let scored: Vec<usize> = (0..f.len()).filter(|&i| f[i] >= band[0] && f[i] <= band[1]).collect();
        let top = guard_top();
        let above: Vec<f64> = f.iter().copied().filter(|&v| v > band[1] && v <= top).collect();
        let nb = scored.len();
        Bands {
            phi: scored.iter().map(|&i| f[i]).chain(above.iter().copied()).map(|v| phi(v, fs)).collect(),
            nb,
            need: scored.iter().map(|&i| curves.target[i] - curves.meas[i]).collect(),
            fc: freqs.to_vec(),
            q,
            fs,
            lam: (nb as f64 * 5e-5).sqrt(),
            // (tried on the sample, scored to 10 kHz: 0.1, 0.2 and 0.3 gave 10 bands 0.93, 0.94 and 0.94 dB, 31 bands
            // 0.25, 0.31 and 0.40 dB, with at most +7.0, +5.7 and +4.4 dB above the range; none: +12 dB at 16 kHz)
            guard: 0.2 * (nb as f64 / above.len().max(1) as f64).sqrt(),
        }
    }

    /// Band k's dB at each of the fit's frequencies with this gain (NumPy's arrays: a square is x·x).
    fn row(&self, k: usize, gain: f64) -> Vec<f64> {
        let r = Response::in_array(Kind::Peak, self.fc[k], gain, self.q, self.fs);
        self.phi.iter().map(|&p| r.db(p)).collect()
    }

    fn rows(&self, gains: &[f64]) -> Vec<Vec<f64>> {
        gains.iter().enumerate().map(|(k, &g)| self.row(k, g)).collect()
    }

    /// The residual from the bands' rows: the EQ is their sum, band after band.
    fn residual(&self, rows: &[Vec<f64>], gains: &[f64]) -> Vec<f64> {
        let mut eq = rows.first().cloned().unwrap_or_else(|| vec![0.0; self.phi.len()]);
        for row in rows.iter().skip(1) {
            eq.iter_mut().zip(row).for_each(|(e, v)| *e += v);
        }
        let mut out = Vec::with_capacity(eq.len() + gains.len());
        out.extend((0..self.nb).map(|j| eq[j] - self.need[j]));
        out.extend(eq[self.nb..].iter().map(|e| self.guard * e));
        out.extend(gains.iter().map(|g| self.lam * g));
        out
    }

    /// The sum of the squared residual.
    fn cost(&self, rows: &[Vec<f64>], gains: &[f64]) -> f64 {
        let squares: Vec<f64> = self.residual(rows, gains).iter().map(|r| r * r).collect();
        pairwise_sum(&squares)
    }
}

/// SciPy's finite-difference steps ("2-point"), each held inside the bounds: √ε·max(1, |x|) with x's sign (+ for 0),
/// turned round when it would leave the range and the other way fits, else the whole way to the farther bound.
fn steps(x: &[f64], lb: &[f64], ub: &[f64]) -> Vec<f64> {
    let rstep = f64::EPSILON.sqrt();
    (0..x.len())
        .map(|i| {
            let sign = if x[i] >= 0.0 { 1.0 } else { -1.0 };
            let h = rstep * sign * x[i].abs().max(1.0);
            let (lower, upper) = (x[i] - lb[i], ub[i] - x[i]);
            let fitting = h.abs() <= lower.max(upper);
            let violated = x[i] + h < lb[i] || x[i] + h > ub[i];
            if !fitting {
                if upper >= lower { upper } else { -lower }
            } else if violated {
                -h
            } else {
                h
            }
        })
        .collect()
}

/// The most sweeps the SVD may take; past them it hasn't converged.
const SVD_SWEEPS: usize = 500;

/// The gains' fit for SciPy's trust-region method, as the app's other fits (model.rs) but with SciPy's own
/// derivatives by finite differences, which the app's call leaves it to work out.
struct Gains<'a> {
    bands: &'a Bands,
    lb: Vec<f64>,
    ub: Vec<f64>,
    /// The last residual's gains and the bands' rows there (the Jacobian is asked for at those gains next).
    last: Option<(Vec<f64>, Vec<Vec<f64>>)>,
    jac: DMatrix<f64>,
    step: Option<Step>,
}

/// One iteration's model: J·diag(d), diag_h and g_h, and the SVD of [J·diag(d); diag(√diag_h)]: s from largest to
/// smallest, Uᵀ[f; 0] and V.
struct Step {
    j_h: DMatrix<f64>,
    diag_h: Vec<f64>,
    g_h: Vec<f64>,
    s: Vec<f64>,
    uf: Vec<f64>,
    v: DMatrix<f64>,
}

impl Gains<'_> {
    fn step(&self) -> &Step {
        self.step.as_ref().expect("prepare comes before a step")
    }
}

/// J·s, each row's products added in order.
fn times(j: &DMatrix<f64>, s: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; j.nrows()];
    for (c, &sc) in s.iter().enumerate() {
        for (o, a) in out.iter_mut().zip(j.column(c).iter()) {
            *o += a * sc;
        }
    }
    out
}

fn scaled(s: &[f64], diag: &[f64]) -> Vec<f64> {
    s.iter().zip(diag).map(|(a, b)| a * b).collect()
}

impl Fitter for Gains<'_> {
    fn residual(&mut self, x: &[f64]) -> Vec<f64> {
        let rows = self.bands.rows(x);
        let f = self.bands.residual(&rows, x);
        self.last = Some((x.to_vec(), rows));
        f
    }

    fn linearize(&mut self, x: &[f64], f: &[f64]) -> Vec<f64> {
        let rows = match self.last.take() {
            Some((at, rows)) if at == x => rows,
            _ => self.bands.rows(x),
        };
        let h = steps(x, &self.lb, &self.ub);
        let mut jac = DMatrix::zeros(f.len(), x.len());
        let (mut x1, mut trial) = (x.to_vec(), rows.clone());
        // (only band i moves with gain i: its row worked out again, the others kept)
        for i in 0..x.len() {
            x1[i] = x[i] + h[i];
            let dx = x1[i] - x[i];
            trial[i] = self.bands.row(i, x1[i]);
            let f1 = self.bands.residual(&trial, &x1);
            for (r, (a, b)) in f1.iter().zip(f).enumerate() {
                jac[(r, i)] = (a - b) / dx;
            }
            trial[i].clone_from(&rows[i]);
            x1[i] = x[i];
        }
        self.jac = jac;
        self.last = Some((x.to_vec(), rows));
        (0..self.jac.ncols()).map(|c| dot(self.jac.column(c).as_slice(), f)).collect()
    }

    fn prepare(&mut self, d: &[f64], diag_h: &[f64], g_h: &[f64], f: &[f64]) -> Result<(), Halt> {
        let (m, n) = self.jac.shape();
        let mut j_h = self.jac.clone();
        for (c, dc) in d.iter().enumerate() {
            j_h.column_mut(c).iter_mut().for_each(|v| *v *= dc);
        }
        let mut aug = DMatrix::zeros(m + n, n);
        aug.view_mut((0, 0), (m, n)).copy_from(&j_h);
        for i in 0..n {
            aug[(m + i, i)] = diag_h[i].sqrt();
        }
        if !aug.iter().all(|v| v.is_finite()) {
            return Err(Halt::Trouble);
        }
        // (the SVD of the tall matrix through its QR, as LAPACK's gesdd does it: [J_h; diag] = QR, R = U S Vᵀ)
        let qr = QR::new(aug);
        let mut qf = DVector::zeros(m + n);
        qf.rows_mut(0, m).copy_from_slice(f);
        qr.q_tr_mul(&mut qf);
        let svd = SVD::try_new_unordered(qr.r(), true, true, f64::EPSILON, SVD_SWEEPS).ok_or(Halt::Trouble)?;
        let (Some(u), Some(v_t)) = (svd.u, svd.v_t) else { return Err(Halt::Trouble) };
        let values = svd.singular_values;
        if !values.iter().all(|v| v.is_finite()) {
            return Err(Halt::Trouble);
        }
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| values[b].total_cmp(&values[a]));
        let uf = order.iter().map(|&k| (0..n).fold(0.0, |t, i| t + u[(i, k)] * qf[i])).collect();
        self.step = Some(Step {
            j_h,
            diag_h: diag_h.to_vec(),
            g_h: g_h.to_vec(),
            s: order.iter().map(|&k| values[k]).collect(),
            uf,
            v: DMatrix::from_fn(n, n, |i, j| v_t[(order[j], i)]),
        });
        Ok(())
    }

    fn solve(&mut self, delta: f64, alpha: f64) -> Result<(Vec<f64>, f64), Halt> {
        let (m, n) = self.jac.shape();
        let st = self.step();
        Ok(solve_lsq_trust_region(n, m, &st.uf, &st.s, &st.v, delta, alpha))
    }

    fn value(&self, s: &[f64]) -> f64 {
        let st = self.step();
        let js = times(&st.j_h, s);
        let q = dot(&js, &js) + dot(&scaled(s, &st.diag_h), s);
        0.5 * q + dot(s, &st.g_h)
    }

    fn line(&self, s: &[f64], s0: Option<&[f64]>) -> (f64, f64, f64) {
        let st = self.step();
        let v = times(&st.j_h, s);
        let mut a = dot(&v, &v);
        a += dot(&scaled(s, &st.diag_h), s);
        a *= 0.5;
        let mut b = dot(&st.g_h, s);
        let Some(s0) = s0 else { return (a, b, 0.0) };
        let u = times(&st.j_h, s0);
        b += dot(&u, &v);
        let mut c = 0.5 * dot(&u, &u) + dot(&st.g_h, s0);
        let s0_diag = scaled(s0, &st.diag_h);
        b += dot(&s0_diag, s);
        c += 0.5 * dot(&s0_diag, s0);
        (a, b, c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finite_difference_steps_stay_inside_the_bounds() {
        let e = f64::EPSILON.sqrt();
        // (inside: √ε·max(1, |x|) with x's sign; at the top bound: turned round; a range too narrow: to the far bound)
        let got = steps(&[0.0, -3.0, 12.0, 0.5], &[-12.0, -12.0, -12.0, 0.5], &[12.0, 12.0, 12.0, 0.5 + 1e-9]);
        assert_eq!(got[..3], [e, -3.0 * e, -12.0 * e]);
        assert_eq!(got[3], (0.5 + 1e-9) - 0.5);
    }
}
