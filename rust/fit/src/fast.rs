//! The trial's faster method (rust-fit's "fast", .claude\notes\framework-2026-12-15\research.md, "The fit's best
//! method"), kept behind `Method::Fast`, which the app does not use (T5). The same residual and trust-region method
//! as the app's, worked out with less arithmetic, for peaking filters only:
//! - a peaking filter's gain is 10 log10(N/D), with N = (φ − φ0)² + u·φ(4 − φ) and D = (φ − φ0)² + v·φ(4 − φ),
//!   φ = 4 sin²(πf/fs), φ0 that at the filter's frequency, u = (αA)², v = (α/A)²; so the residual needs two
//!   logarithms a frequency (the products of N/D over the boosting filters and over the cutting ones), and the
//!   Jacobian comes from the formula's derivatives, kept in a short form (only what differs from row to row);
//! - each step from the Cholesky factors of B = J_hᵀJ_h + diag_h, not from an SVD.
//!
//! Measured in the trial (8 problems, 36 tasks, 1 to 16 filters: 4,608 EQs): 1.1 to 1.4 s on 32 threads, Python
//! 239 s; Rust's error minus Python's mean −0.010 dB, 100 EQs worse by more than 0.05 dB, 471 better. Built here
//! without AVX2 (a PC without it must run the app): about 1.3 to 1.5 times slower than the trial's measured build.

use std::f64::consts::{LN_10, PI};

use nalgebra::DMatrix;

use crate::data::FitData;
use crate::lsq::{Fitter, Halt};
use crate::numpy::sign;

/// A fit of `n` peaking filters by the fast method.
pub(crate) struct FastModel<'a> {
    data: &'a FitData,
    n: usize,
    mu: f64,
    /// φ(4 − φ) at each frequency.
    rr: Vec<f64>,
    lin: Option<Lin>,
    jtj: Option<DMatrix<f64>>,
    /// This iteration's B (n × n, symmetric) and g_h, and the step at alpha 0 (None inside: there is none) once
    /// worked out.
    b: DMatrix<f64>,
    g_h: Vec<f64>,
    zero: Option<Option<(Vec<f64>, f64)>>,
}

/// The Jacobian in its short form. `a` holds each column's error rows. A filter's rows of the fighting-filter penalty
/// are its error rows times `fac` (km·(the filter's sign − the sign of all filters' sum) at each frequency); the row
/// above the scored range is `guard`, and the gain penalty is one constant `kl` a filter. Two filters of one sign
/// have the same factor, so for them the error and penalty rows together are the rows of `sa` (a·√(1 + fac²)); two of
/// unlike signs have factors that are never both non-zero, unless the sum is exactly 0 somewhere or a gain is
/// exactly 0 (`plain` false: then the factors are multiplied out).
pub(crate) struct Lin {
    pub(crate) nb: usize,
    pub(crate) n: usize,
    pub(crate) kl: f64,
    pub(crate) a: Vec<f64>,
    pub(crate) sa: Vec<f64>,
    pub(crate) fac: Vec<f64>,
    pub(crate) own: Vec<f64>,
    pub(crate) plain: bool,
    pub(crate) guard: Vec<f64>,
}

impl<'a> FastModel<'a> {
    pub(crate) fn new(data: &'a FitData, n: usize, mu: f64) -> FastModel<'a> {
        FastModel {
            data,
            n,
            mu,
            rr: data.phi.iter().map(|p| p * (4.0 - p)).collect(),
            lin: None,
            jtj: None,
            b: DMatrix::zeros(0, 0),
            g_h: Vec::new(),
            zero: None,
        }
    }

    fn rows(&self) -> usize {
        2 * self.data.nb() + self.n + usize::from(self.data.na() > 0)
    }

    /// Each filter's power ratio N/D multiplied into `up` (a boosting filter) or `down` (a cutting one).
    fn multiply(&self, x: &[f64], up: &mut [f64], down: &mut [f64]) {
        for p in x.as_chunks::<3>().0 {
            let (fc, gain, q) = (10f64.powf(p[0]), p[1], p[2].exp());
            let w0 = 2.0 * PI * fc / self.data.fs;
            let a = 10f64.powf(gain / 40.0);
            let alpha = w0.sin() / (2.0 * q);
            let phi0 = 2.0 - 2.0 * w0.cos();
            let (u, v) = ((alpha * a).powi(2), (alpha / a).powi(2));
            let side = if gain >= 0.0 { &mut *up } else { &mut *down };
            for ((o, &phi), &r) in side.iter_mut().zip(&self.data.phi).zip(&self.rr) {
                let e2 = (phi - phi0) * (phi - phi0);
                *o *= (e2 + u * r) / (e2 + v * r);
            }
        }
    }
}

impl Fitter for FastModel<'_> {
    /// The app's residual from the products of the filters' power ratios.
    fn residual(&mut self, x: &[f64]) -> Vec<f64> {
        let (n, nb, w) = (self.n, self.data.nb(), self.data.phi.len());
        let mut f = vec![0.0; self.rows()];
        let (kl, km) = ((nb as f64 * self.data.penalties.gain).sqrt(), self.mu.sqrt());
        let (mut up, mut down) = (vec![1.0; w], vec![1.0; w]);
        self.multiply(x, &mut up, &mut down);
        for i in 0..n {
            f[nb + i] = kl * x[3 * i + 1];
        }
        let k = 10.0 / LN_10;
        let mut above = 0.0;
        for j in 0..w {
            let (lu, ld) = (k * up[j].ln(), k * down[j].ln());
            if j < nb {
                let total = lu + ld;
                f[j] = self.data.d0[j] + total;
                f[nb + n + j] = km * ((lu - ld) - total.abs());
            } else {
                above += lu + ld;
            }
        }
        if w > nb {
            f[2 * nb + n] = (nb as f64 * self.data.penalties.treble_guard).sqrt() * above / (w - nb) as f64;
        }
        f
    }

    fn linearize(&mut self, x: &[f64], f: &[f64]) -> Vec<f64> {
        let lin = self.compact(x, f);
        let g = lin.jtf(f);
        self.lin = Some(lin);
        self.jtj = None;
        g
    }

    fn prepare(&mut self, d: &[f64], diag_h: &[f64], g_h: &[f64], _f: &[f64]) -> Result<(), Halt> {
        let lin = self.lin.as_ref().ok_or(Halt::Trouble)?;
        let jtj = self.jtj.get_or_insert_with(|| lin.jtj());
        let n = d.len();
        let mut b = DMatrix::from_fn(n, n, |i, j| d[i] * d[j] * jtj[(i, j)]);
        for i in 0..n {
            b[(i, i)] += diag_h[i];
        }
        if !b.iter().all(|v| v.is_finite()) {
            return Err(Halt::Trouble);
        }
        self.b = b;
        self.g_h = g_h.to_vec();
        self.zero = None;
        Ok(())
    }

    fn solve(&mut self, delta: f64, alpha: f64) -> Result<(Vec<f64>, f64), Halt> {
        let n = self.g_h.len();
        // (B is symmetric: its column-major data reads as rows)
        Ok(solve_tr_chol(n, self.b.as_slice(), &self.g_h, delta, alpha, &mut self.zero))
    }

    fn value(&self, s: &[f64]) -> f64 {
        0.5 * self.quad(s, s) + dot(s, &self.g_h)
    }

    fn line(&self, s: &[f64], s0: Option<&[f64]>) -> (f64, f64, f64) {
        let (a, b) = (0.5 * self.quad(s, s), dot(&self.g_h, s));
        match s0 {
            Some(s0) => (a, b + self.quad(s0, s), 0.5 * self.quad(s0, s0) + dot(&self.g_h, s0)),
            None => (a, b, 0.0),
        }
    }
}

impl FastModel<'_> {
    /// xᵀBy.
    fn quad(&self, x: &[f64], y: &[f64]) -> f64 {
        let n = x.len();
        let data = self.b.as_slice();
        (0..n).map(|j| y[j] * dot(&data[j * n..(j + 1) * n], x)).sum()
    }

    /// The Jacobian at x (whose residual is f) from the filter's formula, in its short form.
    fn compact(&self, x: &[f64], f: &[f64]) -> Lin {
        let (n, nb, w) = (self.n, self.data.nb(), self.data.phi.len());
        let (kl, km) = ((nb as f64 * self.data.penalties.gain).sqrt(), self.mu.sqrt());
        let ka = (nb as f64 * self.data.penalties.treble_guard).sqrt();
        // (the sum of the filters' gains is the error row less its constant part)
        let total: Vec<f64> = (0..nb).map(|j| sign(f[j] - self.data.d0[j])).collect();
        let k = 10.0 / LN_10;
        let (mut a, mut sa, mut fac, mut guard) =
            (vec![0.0; 3 * n * nb], vec![0.0; 3 * n * nb], vec![0.0; n * nb], vec![0.0; 3 * n]);
        let own: Vec<f64> = (0..n).map(|i| sign(x[3 * i + 1])).collect();
        let plain = total.iter().all(|&t| t != 0.0) && own.iter().all(|&o| o != 0.0);
        for i in 0..n {
            let (fc, gain, q) = (10f64.powf(x[3 * i]), x[3 * i + 1], x[3 * i + 2].exp());
            let w0 = 2.0 * PI * fc / self.data.fs;
            let amp = 10f64.powf(gain / 40.0);
            let alpha = w0.sin() / (2.0 * q);
            let phi0 = 2.0 - 2.0 * w0.cos();
            let (u, v) = ((alpha * amp).powi(2), (alpha / amp).powi(2));
            // (d/d(log10 fc): φ0 and α move; d/d(gain): u up, v down; d/d(ln Q): u and v both by −2)
            let dphi0 = 2.0 * w0.sin() * w0 * LN_10;
            let dalpha = w0.cos() / (2.0 * q) * w0 * LN_10;
            let (du, dv) = (2.0 * alpha * amp * amp * dalpha, 2.0 * alpha / (amp * amp) * dalpha);
            let slopes = |phi: f64, r: f64| {
                let e = phi - phi0;
                let (inv_n, inv_d) = (1.0 / (e * e + u * r), 1.0 / (e * e + v * r));
                let (rn, rd) = (r * inv_n, r * inv_d);
                [
                    k * (-2.0 * e * dphi0 * (inv_n - inv_d) + du * rn - dv * rd),
                    0.5 * (u * rn + v * rd),
                    k * 2.0 * (v * rd - u * rn),
                ]
            };
            let fi = &mut fac[i * nb..(i + 1) * nb];
            for j in 0..nb {
                let s = slopes(self.data.phi[j], self.rr[j]);
                fi[j] = km * (own[i] - total[j]);
                let both = (1.0 + fi[j] * fi[j]).sqrt();
                for (t, st) in s.iter().enumerate() {
                    a[(3 * i + t) * nb + j] = *st;
                    sa[(3 * i + t) * nb + j] = both * st;
                }
            }
            if w > nb {
                let mut above = [0.0f64; 3];
                for j in nb..w {
                    let s = slopes(self.data.phi[j], self.rr[j]);
                    for t in 0..3 {
                        above[t] += s[t];
                    }
                }
                for t in 0..3 {
                    guard[3 * i + t] = ka * above[t] / (w - nb) as f64;
                }
            }
        }
        Lin { nb, n, kl, a, sa, fac, own, plain, guard }
    }
}

impl Lin {
    /// Jᵀf.
    pub(crate) fn jtf(&self, f: &[f64]) -> Vec<f64> {
        let (nb, n) = (self.nb, self.n);
        let (err, pen) = (&f[..nb], &f[nb + n..2 * nb + n]);
        let above = if f.len() > 2 * nb + n { f[2 * nb + n] } else { 0.0 };
        let mut out = vec![0.0; 3 * n];
        let mut h = vec![0.0; nb];
        for i in 0..n {
            let fi = &self.fac[i * nb..(i + 1) * nb];
            for j in 0..nb {
                h[j] = err[j] + fi[j] * pen[j];
            }
            for c in 3 * i..3 * i + 3 {
                out[c] = dot(&self.a[c * nb..(c + 1) * nb], &h) + self.guard[c] * above;
            }
            out[3 * i + 1] += self.kl * f[nb + i];
        }
        out
    }

    /// JᵀJ.
    pub(crate) fn jtj(&self) -> DMatrix<f64> {
        let (nb, n) = (self.nb, self.n);
        let mut out = DMatrix::zeros(3 * n, 3 * n);
        let mut t = vec![0.0; nb];
        for k in 0..n {
            for i in 0..=k {
                let same = self.own[i] == self.own[k] && self.own[i] != 0.0;
                for cb in 3 * k..3 * k + 3 {
                    let right: &[f64] = if same {
                        &self.sa[cb * nb..(cb + 1) * nb]
                    } else if self.plain {
                        &self.a[cb * nb..(cb + 1) * nb]
                    } else {
                        let (fi, fk) = (&self.fac[i * nb..(i + 1) * nb], &self.fac[k * nb..(k + 1) * nb]);
                        let col = &self.a[cb * nb..(cb + 1) * nb];
                        for j in 0..nb {
                            t[j] = (1.0 + fi[j] * fk[j]) * col[j];
                        }
                        &t
                    };
                    let left = if same { &self.sa } else { &self.a };
                    for ca in 3 * i..3 * i + 3 {
                        let v = dot(&left[ca * nb..(ca + 1) * nb], right) + self.guard[ca] * self.guard[cb];
                        out[(ca, cb)] = v;
                        out[(cb, ca)] = v;
                    }
                }
            }
            out[(3 * k + 1, 3 * k + 1)] += self.kl * self.kl;
        }
        out
    }
}

/// A dot product with 16 running sums (four SIMD registers, so that one sum's addition does not wait for the one
/// before).
pub(crate) fn dot(a: &[f64], b: &[f64]) -> f64 {
    let ((ca, ra), (cb, rb)) = (a.as_chunks::<16>(), b.as_chunks::<16>());
    let tail: f64 = ra.iter().zip(rb).map(|(x, y)| x * y).sum();
    let mut acc = [0.0f64; 16];
    for (x, y) in ca.iter().zip(cb) {
        for k in 0..16 {
            acc[k] += x[k] * y[k];
        }
    }
    acc.iter().sum::<f64>() + tail
}

fn norm(v: &[f64]) -> f64 {
    v.iter().map(|a| a * a).sum::<f64>().sqrt()
}

/// The lower Cholesky factor of the n × n matrix b + alpha·I, in `l` (by rows); false when it is not positive.
fn cholesky(b: &[f64], alpha: f64, n: usize, l: &mut [f64]) -> bool {
    for i in 0..n {
        for j in 0..=i {
            let v = b[i * n + j] + if i == j { alpha } else { 0.0 } - dot(&l[i * n..i * n + j], &l[j * n..j * n + j]);
            if i == j {
                if v.is_nan() || v <= 0.0 {
                    return false;
                }
                l[i * n + i] = v.sqrt();
            } else {
                l[i * n + j] = v / l[j * n + j];
            }
        }
    }
    true
}

/// y with L·y = v, in place.
fn forward(l: &[f64], n: usize, v: &mut [f64]) {
    for i in 0..n {
        v[i] = (v[i] - dot(&l[i * n..i * n + i], &v[..i])) / l[i * n + i];
    }
}

/// y with Lᵀ·y = v, in place.
fn backward(l: &[f64], n: usize, v: &mut [f64]) {
    for i in (0..n).rev() {
        let mut t = v[i];
        for k in i + 1..n {
            t -= l[k * n + i] * v[k];
        }
        v[i] = t / l[i * n + i];
    }
}

/// The trust-region step from Cholesky factors: the same step and the same iteration on alpha as the SVD's, with no
/// SVD. `zero` keeps the step at alpha 0 (None inside: none exists) from one call to the next with the same B.
pub(crate) fn solve_tr_chol(
    n: usize,
    b: &[f64],
    gh: &[f64],
    delta: f64,
    initial_alpha: f64,
    zero: &mut Option<Option<(Vec<f64>, f64)>>,
) -> (Vec<f64>, f64) {
    let mut l = vec![0.0; n * n];
    // (p(alpha) = −(B + alpha·I)⁻¹g, and ‖p‖ − delta with its derivative)
    let step = |alpha: f64, l: &mut [f64]| -> Option<(Vec<f64>, f64, f64)> {
        if !cholesky(b, alpha, n, l) {
            return None;
        }
        let mut p: Vec<f64> = gh.iter().map(|v| -v).collect();
        forward(l, n, &mut p);
        backward(l, n, &mut p);
        let mut q = p.clone();
        forward(l, n, &mut q);
        let pn = norm(&p);
        Some((p, pn - delta, -dot(&q, &q) / pn))
    };
    let at_zero = zero.get_or_insert_with(|| {
        let top = (0..n).map(|i| b[i * n + i]).fold(0.0, f64::max);
        // (a factor with a tiny pivot is no better than none: the step is noise)
        step(0.0, &mut l)
            .filter(|(p, ..)| {
                p.iter().all(|v| v.is_finite())
                    && (0..n).all(|i| l[i * n + i] * l[i * n + i] > top * f64::EPSILON * n as f64)
            })
            .map(|(p, f, fp)| {
                let pn = f + delta;
                (p, -fp * pn)
            })
    });
    // (the step, and qᵀq: the derivative is −qᵀq / ‖p‖)
    let full_rank = at_zero.is_some();
    if let Some((p, _)) = at_zero.as_ref()
        && norm(p) <= delta
    {
        return (p.clone(), 0.0);
    }
    let mut upper = norm(gh) / delta;
    let mut lower = at_zero.as_ref().map_or(0.0, |(p, qq)| {
        let pn = norm(p);
        (pn - delta) * pn / qq
    });
    let mut alpha =
        if !full_rank && initial_alpha == 0.0 { (0.001 * upper).max((lower * upper).sqrt()) } else { initial_alpha };
    for _ in 0..10 {
        if alpha < lower || alpha > upper {
            alpha = (0.001 * upper).max((lower * upper).sqrt());
        }
        let Some((mut p, f, fp)) = step(alpha, &mut l) else {
            lower = alpha.max(lower);
            alpha = if alpha > 0.0 { alpha * 10.0 } else { 0.001 * upper };
            continue;
        };
        if f.abs() < 0.01 * delta {
            // (SciPy takes one more Newton step on alpha here; this step is within 1 % of the radius already)
            let k = delta / norm(&p);
            p.iter_mut().for_each(|a| *a *= k);
            return (p, alpha);
        }
        if f < 0.0 {
            upper = alpha;
        }
        let ratio = f / fp;
        lower = lower.max(alpha - ratio);
        alpha -= (f + delta) * ratio / delta;
    }
    let mut alpha = alpha.max(0.0);
    let mut p = loop {
        if let Some((p, ..)) = step(alpha, &mut l) {
            break p;
        }
        alpha = if alpha > 0.0 { alpha * 10.0 } else { 0.001 * upper };
    };
    let k = delta / norm(&p);
    p.iter_mut().for_each(|a| *a *= k);
    (p, alpha)
}
