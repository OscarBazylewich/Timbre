//! SciPy's least_squares as the app calls it (scipy\optimize\_lsq\least_squares.py, trf.py and common.py of SciPy
//! 1.18.1, the Python app's): method "trf" with bounds and x_scale, a linear loss, ftol = xtol = gtol = 1e-8 (the
//! fast method: 1e-4). Each value is worked out in SciPy's order with NumPy's arithmetic (numpy.rs). What it fits is
//! a `Fitter`: its residual, Jacobian and trust-region step (model.rs: the app's, from an SVD; fast.rs).
//!
//! Where SciPy raises ValueError or LinAlgError (bounds that leave no room, a start outside them, a residual or a
//! Jacobian that isn't finite, an SVD that doesn't converge, a step outside the trust region), the fit ends with
//! `Halt::Trouble`: the app passes such a start over.

use crate::numpy::{self, dot, max_abs, norm};

/// Why a fit has no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Halt {
    /// Numerical trouble (SciPy's ValueError or LinAlgError): the app passes the start over.
    Trouble,
    /// The run asked its fits to stop (read at every step).
    Stopped,
}

/// A fit's result: the parameters and the cost there (half the sum of the squared residual).
#[derive(Clone, Debug)]
pub(crate) struct Solution {
    pub x: Vec<f64>,
    pub cost: f64,
    /// How many residuals it took (the checks against Python's fits compare it).
    #[cfg(test)]
    pub nfev: usize,
}

/// What the trust-region method needs of a fit.
pub(crate) trait Fitter {
    /// The residual at x.
    fn residual(&mut self, x: &[f64]) -> Vec<f64>;
    /// The Jacobian at x, whose residual is f (the last one asked for): kept for the next steps; returns the
    /// gradient Jᵀf.
    fn linearize(&mut self, x: &[f64], f: &[f64]) -> Vec<f64>;
    /// This iteration's model of a step in the scaled space: J_h = J·diag(d), diag_h, g_h; ready for `solve`.
    fn prepare(&mut self, d: &[f64], diag_h: &[f64], g_h: &[f64], f: &[f64]) -> Result<(), Halt>;
    /// The step p_h within the radius delta (the Levenberg-Marquardt parameter alpha from the step before), and alpha.
    fn solve(&mut self, delta: f64, alpha: f64) -> Result<(Vec<f64>, f64), Halt>;
    /// 0.5 sᵀ(J_hᵀJ_h + diag_h)s + g_hᵀs (common.evaluate_quadratic).
    fn value(&self, s: &[f64]) -> f64;
    /// (a, b, c) of that quadratic along s0 + t·s; c is 0 without s0 (common.build_quadratic_1d).
    fn line(&self, s: &[f64], s0: Option<&[f64]>) -> (f64, f64, f64);
}

/// The least squares from x0 within lb and ub, scaled by x_scale: at most max_nfev residuals, ending when the cost
/// falls by less than tol of itself, the step is below tol of x, or the scaled gradient is below tol. `stop` is read
/// before every step.
#[allow(clippy::too_many_arguments)]
pub(crate) fn least_squares(
    fitter: &mut dyn Fitter,
    x0: &[f64],
    lb: &[f64],
    ub: &[f64],
    x_scale: &[f64],
    max_nfev: usize,
    tol: f64,
    stop: &dyn Fn() -> bool,
) -> Result<Solution, Halt> {
    if lb.iter().zip(ub).any(|(l, u)| l >= u) || !in_bounds(x0, lb, ub) {
        return Err(Halt::Trouble);
    }
    let x = make_strictly_feasible(x0, lb, ub, 1e-10);
    let f = fitter.residual(&x);
    if !f.iter().all(|v| v.is_finite()) {
        return Err(Halt::Trouble);
    }
    let g = fitter.linearize(&x, &f);
    trf_bounds(fitter, x, f, g, lb, ub, x_scale, max_nfev, tol, stop)
}

/// trf.trf_bounds with a linear loss and the trust-region step from the fitter.
#[allow(clippy::too_many_arguments)]
fn trf_bounds(
    fitter: &mut dyn Fitter,
    mut x: Vec<f64>,
    mut f: Vec<f64>,
    mut g: Vec<f64>,
    lb: &[f64],
    ub: &[f64],
    scale: &[f64],
    max_nfev: usize,
    tol: f64,
    stop: &dyn Fn() -> bool,
) -> Result<Solution, Halt> {
    let n = x.len();
    let mut nfev = 1;
    let mut cost = 0.5 * dot(&f, &f);
    let scale_inv: Vec<f64> = scale.iter().map(|s| 1.0 / s).collect();
    let (mut v, dv) = cl_scaling_vector(&x, &g, lb, ub);
    for i in 0..n {
        if dv[i] != 0.0 {
            v[i] *= scale_inv[i];
        }
    }
    let mut delta = norm(&(0..n).map(|i| x[i] * scale_inv[i] / v[i].sqrt()).collect::<Vec<_>>());
    if delta == 0.0 {
        delta = 1.0;
    }
    let mut alpha = 0.0;
    loop {
        let (mut v, dv) = cl_scaling_vector(&x, &g, lb, ub);
        let g_norm = max_abs(&(0..n).map(|i| g[i] * v[i]).collect::<Vec<_>>());
        if g_norm < tol || nfev == max_nfev {
            break;
        }
        for i in 0..n {
            if dv[i] != 0.0 {
                v[i] *= scale_inv[i];
            }
        }
        let d: Vec<f64> = (0..n).map(|i| v[i].sqrt() * scale[i]).collect();
        let diag_h: Vec<f64> = (0..n).map(|i| g[i] * dv[i] * scale[i]).collect();
        let g_h: Vec<f64> = (0..n).map(|i| d[i] * g[i]).collect();
        fitter.prepare(&d, &diag_h, &g_h, &f)?;
        let theta = 0.995f64.max(1.0 - g_norm);
        let mut actual = -1.0;
        let mut ended = false;
        let mut tried = None;
        while actual <= 0.0 && nfev < max_nfev {
            if stop() {
                return Err(Halt::Stopped);
            }
            let (p_h, a) = fitter.solve(delta, alpha)?;
            alpha = a;
            let p: Vec<f64> = (0..n).map(|i| d[i] * p_h[i]).collect();
            let (step, step_h, predicted) = select_step(&x, &*fitter, p, p_h, &d, delta, lb, ub, theta, &g_h)?;
            let x_new = make_strictly_feasible(&(0..n).map(|i| x[i] + step[i]).collect::<Vec<_>>(), lb, ub, 0.0);
            let f_new = fitter.residual(&x_new);
            nfev += 1;
            let step_h_norm = norm(&step_h);
            if !f_new.iter().all(|v| v.is_finite()) {
                delta = 0.25 * step_h_norm;
                continue;
            }
            let cost_new = 0.5 * dot(&f_new, &f_new);
            actual = cost - cost_new;
            let (delta_new, ratio) =
                update_tr_radius(delta, actual, predicted, step_h_norm, step_h_norm > 0.95 * delta);
            let ftol_satisfied = actual < tol * cost && ratio > 0.25;
            let xtol_satisfied = norm(&step) < tol * (tol + norm(&x));
            tried = Some((x_new, f_new, cost_new));
            if ftol_satisfied || xtol_satisfied {
                ended = true;
                break;
            }
            alpha *= delta / delta_new;
            delta = delta_new;
        }
        if actual > 0.0
            && let Some((x_new, f_new, cost_new)) = tried
        {
            x = x_new;
            f = f_new;
            cost = cost_new;
            g = fitter.linearize(&x, &f);
        }
        if ended {
            break;
        }
    }
    Ok(Solution {
        x,
        cost,
        #[cfg(test)]
        nfev,
    })
}

/// trf.select_step: the best of the trust-region step held back from the bounds, its reflection off the first bound
/// it meets, and the Cauchy step (along the gradient): (the step, the step in the scaled space, the predicted
/// reduction of the cost).
#[allow(clippy::too_many_arguments)]
fn select_step(
    x: &[f64],
    q: &dyn Fitter,
    mut p: Vec<f64>,
    mut p_h: Vec<f64>,
    d: &[f64],
    delta: f64,
    lb: &[f64],
    ub: &[f64],
    theta: f64,
    g_h: &[f64],
) -> Result<(Vec<f64>, Vec<f64>, f64), Halt> {
    let n = x.len();
    let plus = |a: &[f64], b: &[f64]| -> Vec<f64> { (0..n).map(|i| a[i] + b[i]).collect() };
    if in_bounds(&plus(x, &p), lb, ub) {
        let p_value = q.value(&p_h);
        return Ok((p, p_h, -p_value));
    }
    let (p_stride, hits) = step_size_to_bound(x, &p, lb, ub);
    let mut r_h: Vec<f64> = (0..n).map(|i| if hits[i] != 0.0 { -p_h[i] } else { p_h[i] }).collect();
    let mut r: Vec<f64> = (0..n).map(|i| d[i] * r_h[i]).collect();
    p.iter_mut().for_each(|v| *v *= p_stride);
    p_h.iter_mut().for_each(|v| *v *= p_stride);
    let x_on_bound = plus(x, &p);
    let (_, to_tr) = intersect_trust_region(&p_h, &r_h, delta)?;
    let (to_bound, _) = step_size_to_bound(&x_on_bound, &r, lb, ub);
    let r_stride = to_bound.min(to_tr);
    let (r_stride_l, r_stride_u) = if r_stride > 0.0 {
        ((1.0 - theta) * p_stride / r_stride, if r_stride == to_bound { theta * to_bound } else { to_tr })
    } else {
        (0.0, -1.0)
    };
    let r_value = if r_stride_l <= r_stride_u {
        let (a, b, c) = q.line(&r_h, Some(&p_h));
        let (stride, value) = minimize_quadratic_1d(a, b, r_stride_l, r_stride_u, c);
        for i in 0..n {
            r_h[i] *= stride;
            r_h[i] += p_h[i];
            r[i] = r_h[i] * d[i];
        }
        value
    } else {
        f64::INFINITY
    };
    p.iter_mut().for_each(|v| *v *= theta);
    p_h.iter_mut().for_each(|v| *v *= theta);
    let p_value = q.value(&p_h);
    let mut ag_h: Vec<f64> = g_h.iter().map(|v| -v).collect();
    let mut ag: Vec<f64> = (0..n).map(|i| d[i] * ag_h[i]).collect();
    let to_tr = delta / norm(&ag_h);
    let (to_bound, _) = step_size_to_bound(x, &ag, lb, ub);
    let ag_stride = if to_bound < to_tr { theta * to_bound } else { to_tr };
    let (a, b, _) = q.line(&ag_h, None);
    let (ag_stride, ag_value) = minimize_quadratic_1d(a, b, 0.0, ag_stride, 0.0);
    ag_h.iter_mut().for_each(|v| *v *= ag_stride);
    ag.iter_mut().for_each(|v| *v *= ag_stride);
    if p_value < r_value && p_value < ag_value {
        Ok((p, p_h, -p_value))
    } else if r_value < p_value && r_value < ag_value {
        Ok((r, r_h, -r_value))
    } else {
        Ok((ag, ag_h, -ag_value))
    }
}

/// common.solve_lsq_trust_region: the step within the radius from the SVD's parts (s from largest to smallest, Uᵀf
/// and V), by J. J. Moré's iteration on alpha (at most 10, to within 1 % of the radius). m: the Jacobian's rows.
pub(crate) fn solve_lsq_trust_region(
    n: usize,
    m: usize,
    uf: &[f64],
    s: &[f64],
    v: &nalgebra::DMatrix<f64>,
    delta: f64,
    initial_alpha: f64,
) -> (Vec<f64>, f64) {
    let suf: Vec<f64> = (0..n).map(|i| s[i] * uf[i]).collect();
    let phi_and_derivative = |alpha: f64| {
        let denom: Vec<f64> = s.iter().map(|si| si * si + alpha).collect();
        let p_norm = norm(&(0..n).map(|i| suf[i] / denom[i]).collect::<Vec<_>>());
        let phi = p_norm - delta;
        let parts: Vec<f64> = (0..n).map(|i| suf[i] * suf[i] / numpy::pow(denom[i], 3.0)).collect();
        (phi, -numpy::pairwise_sum(&parts) / p_norm)
    };
    // (V's rows times w: p = -V·w)
    let times_v = |w: &[f64]| -> Vec<f64> { (0..n).map(|i| -(0..n).fold(0.0, |t, k| t + v[(i, k)] * w[k])).collect() };
    let full_rank = m >= n && s[n - 1] > f64::EPSILON * m as f64 * s[0];
    if full_rank {
        let p = times_v(&(0..n).map(|i| uf[i] / s[i]).collect::<Vec<_>>());
        if norm(&p) <= delta {
            return (p, 0.0);
        }
    }
    let mut alpha_upper = norm(&suf) / delta;
    let mut alpha_lower = if full_rank {
        let (phi, phi_prime) = phi_and_derivative(0.0);
        -phi / phi_prime
    } else {
        0.0
    };
    let restart = |lower: f64, upper: f64| (0.001 * upper).max(numpy::pow(lower * upper, 0.5));
    let mut alpha = if !full_rank && initial_alpha == 0.0 { restart(alpha_lower, alpha_upper) } else { initial_alpha };
    for _ in 0..10 {
        if alpha < alpha_lower || alpha > alpha_upper {
            alpha = restart(alpha_lower, alpha_upper);
        }
        let (phi, phi_prime) = phi_and_derivative(alpha);
        if phi < 0.0 {
            alpha_upper = alpha;
        }
        let ratio = phi / phi_prime;
        alpha_lower = alpha_lower.max(alpha - ratio);
        alpha -= (phi + delta) * ratio / delta;
        if phi.abs() < 0.01 * delta {
            break;
        }
    }
    let mut p = times_v(&(0..n).map(|i| suf[i] / (s[i] * s[i] + alpha)).collect::<Vec<_>>());
    let k = delta / norm(&p);
    p.iter_mut().for_each(|v| *v *= k);
    (p, alpha)
}

/// common.update_tr_radius: (the new radius, the ratio of the actual reduction to the predicted one).
fn update_tr_radius(delta: f64, actual: f64, predicted: f64, step_norm: f64, bound_hit: bool) -> (f64, f64) {
    let ratio = if predicted > 0.0 {
        actual / predicted
    } else if predicted == actual && actual == 0.0 {
        1.0
    } else {
        0.0
    };
    if ratio < 0.25 {
        (0.25 * step_norm, ratio)
    } else if ratio > 0.75 && bound_hit {
        (delta * 2.0, ratio)
    } else {
        (delta, ratio)
    }
}

/// common.intersect_trust_region: where the line x + s·t crosses the radius (the negative and the positive t).
fn intersect_trust_region(x: &[f64], s: &[f64], delta: f64) -> Result<(f64, f64), Halt> {
    let a = dot(s, s);
    if a == 0.0 {
        return Err(Halt::Trouble);
    }
    let b = dot(x, s);
    let c = dot(x, x) - numpy::pow(delta, 2.0);
    if c > 0.0 {
        return Err(Halt::Trouble);
    }
    let d = (b * b - a * c).sqrt();
    let q = -(b + d.copysign(b));
    let (t1, t2) = (q / a, c / q);
    Ok(if t1 < t2 { (t1, t2) } else { (t2, t1) })
}

/// common.minimize_quadratic_1d: the lowest of a·t² + b·t + c within lb and ub (the first of equals, as np.argmin).
pub(crate) fn minimize_quadratic_1d(a: f64, b: f64, lb: f64, ub: f64, c: f64) -> (f64, f64) {
    let mut t = vec![lb, ub];
    if a != 0.0 {
        let extremum = -0.5 * b / a;
        if lb < extremum && extremum < ub {
            t.push(extremum);
        }
    }
    let y: Vec<f64> = t.iter().map(|&t| t * (a * t + b) + c).collect();
    // (np.argmin: the first NaN, else the first smallest)
    let mut best = 0;
    for i in 1..y.len() {
        if y[best].is_nan() {
            break;
        }
        if y[i].is_nan() || y[i] < y[best] {
            best = i;
        }
    }
    (t[best], y[best])
}

/// common.in_bounds.
fn in_bounds(x: &[f64], lb: &[f64], ub: &[f64]) -> bool {
    x.iter().zip(lb.iter().zip(ub)).all(|(v, (l, u))| v >= l && v <= u)
}

/// common.step_size_to_bound: the smallest t that puts x + s·t on a bound, and which parameters it puts there (-1 a
/// lower bound, 1 an upper one, 0 none).
fn step_size_to_bound(x: &[f64], s: &[f64], lb: &[f64], ub: &[f64]) -> (f64, Vec<f64>) {
    let steps: Vec<f64> = (0..x.len())
        .map(|i| if s[i] == 0.0 { f64::INFINITY } else { ((lb[i] - x[i]) / s[i]).max((ub[i] - x[i]) / s[i]) })
        .collect();
    let min = steps.iter().copied().fold(f64::INFINITY, f64::min);
    let hits = steps.iter().zip(s).map(|(&t, &si)| if t == min { numpy::sign(si) } else { 0.0 }).collect();
    (min, hits)
}

/// common.make_strictly_feasible: x moved inside its bounds, at least rstep (relative) from each; rstep 0: the next
/// number past the bound.
fn make_strictly_feasible(x: &[f64], lb: &[f64], ub: &[f64], rstep: f64) -> Vec<f64> {
    let mut out = x.to_vec();
    for i in 0..x.len() {
        // (find_active_constraints: an upper bound found active wins)
        let (lower, upper) = if rstep == 0.0 {
            (x[i] <= lb[i], x[i] >= ub[i])
        } else {
            let (lower_dist, upper_dist) = (x[i] - lb[i], ub[i] - x[i]);
            let lower_threshold = rstep * lb[i].abs().max(1.0);
            let upper_threshold = rstep * ub[i].abs().max(1.0);
            (
                lb[i].is_finite() && lower_dist <= upper_dist.min(lower_threshold),
                ub[i].is_finite() && upper_dist <= lower_dist.min(upper_threshold),
            )
        };
        if upper {
            out[i] = if rstep == 0.0 { next_after(ub[i], lb[i]) } else { ub[i] - rstep * ub[i].abs().max(1.0) };
        } else if lower {
            out[i] = if rstep == 0.0 { next_after(lb[i], ub[i]) } else { lb[i] + rstep * lb[i].abs().max(1.0) };
        }
        if out[i] < lb[i] || out[i] > ub[i] {
            out[i] = 0.5 * (lb[i] + ub[i]);
        }
    }
    out
}

/// np.nextafter(x, to): the next number from x toward `to`.
fn next_after(x: f64, to: f64) -> f64 {
    if x.is_nan() || to.is_nan() {
        return f64::NAN;
    }
    if x == to {
        return to;
    }
    if x == 0.0 {
        return if to > 0.0 { f64::from_bits(1) } else { -f64::from_bits(1) };
    }
    let bits = x.to_bits();
    f64::from_bits(if (x < to) == (x > 0.0) { bits + 1 } else { bits - 1 })
}

/// common.CL_scaling_vector: Coleman and Li's v (the distance to the bound the gradient points away from) and its
/// derivative dv.
fn cl_scaling_vector(x: &[f64], g: &[f64], lb: &[f64], ub: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let (mut v, mut dv) = (vec![1.0; x.len()], vec![0.0; x.len()]);
    for i in 0..x.len() {
        if g[i] < 0.0 && ub[i].is_finite() {
            (v[i], dv[i]) = (ub[i] - x[i], -1.0);
        }
        if g[i] > 0.0 && lb[i].is_finite() {
            (v[i], dv[i]) = (x[i] - lb[i], 1.0);
        }
    }
    (v, dv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_on_a_bound_moves_just_inside() {
        let (lb, ub) = ([0.0, 0.0, 0.0], [1.0, 1.0, 1e-12]);
        let x = make_strictly_feasible(&[0.0, 1.0, 0.0], &lb, &ub, 1e-10);
        assert_eq!(x[..2], [1e-10, 1.0 - 1e-10]);
        // (a range narrower than the step: its middle)
        assert_eq!(x[2], 0.5e-12);
        let x = make_strictly_feasible(&[0.0, 1.0, 0.5], &[0.0, 0.0, 0.0], &[1.0, 1.0, 1.0], 0.0);
        assert_eq!(x, [f64::from_bits(1), next_after(1.0, 0.0), 0.5]);
        assert!(x[1] < 1.0);
    }

    #[test]
    fn the_lowest_of_a_quadratic_within_bounds() {
        assert_eq!(minimize_quadratic_1d(1.0, -2.0, 0.0, 3.0, 0.0), (1.0, -1.0));
        assert_eq!(minimize_quadratic_1d(1.0, -2.0, 2.0, 3.0, 0.5), (2.0, 0.5));
        assert_eq!(minimize_quadratic_1d(0.0, 1.0, -1.0, 1.0, 0.0), (-1.0, -1.0));
    }

    #[test]
    fn steps_to_the_bounds() {
        let (t, hits) = step_size_to_bound(&[0.5, 0.5], &[1.0, -0.25], &[0.0, 0.0], &[1.0, 1.0]);
        assert_eq!((t, hits), (0.5, vec![1.0, 0.0]));
        assert_eq!(intersect_trust_region(&[0.0, 0.0], &[1.0, 0.0], 2.0), Ok((-2.0, 2.0)));
        assert_eq!(intersect_trust_region(&[3.0, 0.0], &[1.0, 0.0], 2.0), Err(Halt::Trouble));
        assert_eq!(intersect_trust_region(&[0.0, 0.0], &[0.0, 0.0], 2.0), Err(Halt::Trouble));
    }
}
