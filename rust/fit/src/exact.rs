//! The exact slopes of the app's method (`Method::Best`, from the fit-method study's harness, its exact.rs at
//! aa78935): fast.rs's residual, Jacobian and Cholesky steps for the app's three filter types, so a task with
//! shelves is fitted the same way.
//!
//! - Peaking filters: exactly fast.rs's arithmetic (a task of peaking filters gives FastModel's numbers bit for bit).
//! - Shelves: the power ratio N/D of the app's own response (response.rs: two quadratics in φ), and the derivatives of
//!   its six coefficients by forward-mode dual numbers through the Audio EQ Cookbook's formulas, so the slope of the
//!   dB at each frequency is (10/ln 10)·(N′/N − D′/D). A shelf's response keeps the sign of its gain at every
//!   frequency while its Q is at most 1/√2 (no overshoot), which the product of the boosting filters' ratios and of
//!   the cutting ones' needs (fast.rs); `ExactModel::shelves_fit` says false when a shelf's Q may pass it.

use std::f64::consts::{LN_10, PI};
use std::ops::{Add, Div, Mul, Sub};

use nalgebra::DMatrix;

use crate::data::FitData;
use crate::fast::{Lin, dot, solve_tr_chol};
use crate::lsq::{Fitter, Halt};
use crate::numpy::sign;
use crate::response::{Kind, Response};

/// A fit of filters of these types by the exact-derivative method.
pub(crate) struct ExactModel<'a> {
    data: &'a FitData,
    kinds: Vec<Kind>,
    mu: f64,
    rr: Vec<f64>,
    lin: Option<Lin>,
    jtj: Option<DMatrix<f64>>,
    b: DMatrix<f64>,
    g_h: Vec<f64>,
    zero: Option<Option<(Vec<f64>, f64)>>,
}

/// A number and its derivatives by the filter's three parameters (log10 frequency, gain, ln Q).
#[derive(Clone, Copy, Debug)]
struct D3 {
    v: f64,
    d: [f64; 3],
}

impl D3 {
    fn sqrt(self) -> D3 {
        let s = self.v.sqrt();
        D3 { v: s, d: self.d.map(|x| 0.5 * x / s) }
    }
}

impl Add for D3 {
    type Output = D3;
    fn add(self, o: D3) -> D3 {
        D3 { v: self.v + o.v, d: [self.d[0] + o.d[0], self.d[1] + o.d[1], self.d[2] + o.d[2]] }
    }
}

impl Sub for D3 {
    type Output = D3;
    fn sub(self, o: D3) -> D3 {
        D3 { v: self.v - o.v, d: [self.d[0] - o.d[0], self.d[1] - o.d[1], self.d[2] - o.d[2]] }
    }
}

impl Mul for D3 {
    type Output = D3;
    // (the product rule: a product's slope is a sum)
    #[allow(clippy::suspicious_arithmetic_impl)]
    fn mul(self, o: D3) -> D3 {
        D3 { v: self.v * o.v, d: [0, 1, 2].map(|t| self.d[t] * o.v + self.v * o.d[t]) }
    }
}

impl Div for D3 {
    type Output = D3;
    // (the quotient rule: a quotient's slope takes a difference and a product)
    #[allow(clippy::suspicious_arithmetic_impl)]
    fn div(self, o: D3) -> D3 {
        let q = self.v / o.v;
        D3 { v: q, d: [0, 1, 2].map(|t| (self.d[t] - q * o.d[t]) / o.v) }
    }
}

impl Add<f64> for D3 {
    type Output = D3;
    fn add(self, o: f64) -> D3 {
        D3 { v: self.v + o, d: self.d }
    }
}

impl Sub<f64> for D3 {
    type Output = D3;
    fn sub(self, o: f64) -> D3 {
        D3 { v: self.v - o, d: self.d }
    }
}

impl Mul<D3> for f64 {
    type Output = D3;
    fn mul(self, o: D3) -> D3 {
        D3 { v: self * o.v, d: o.d.map(|x| self * x) }
    }
}

/// A shelf's six response coefficients (response.rs's n0, n1, n2, m0, m1, m2) with their derivatives.
fn shelf_coefficients(kind: Kind, p: &[f64], fs: f64) -> [D3; 6] {
    let fc = 10f64.powf(p[0]);
    let w0 = (2.0 * PI / fs) * D3 { v: fc, d: [fc * LN_10, 0.0, 0.0] };
    let av = 10f64.powf(p[1] / 40.0);
    let a = D3 { v: av, d: [0.0, av * LN_10 / 40.0, 0.0] };
    let qv = p[2].exp();
    let q = D3 { v: qv, d: [0.0, 0.0, qv] };
    let (sin, cos) = (w0.v.sin(), w0.v.cos());
    let s = D3 { v: sin, d: w0.d.map(|x| x * cos) };
    let c = D3 { v: cos, d: w0.d.map(|x| -x * sin) };
    let alpha = s / (2.0 * q);
    let am = 2.0 * a.sqrt() * alpha;
    let (ap, an) = (a + 1.0, a - 1.0);
    let (a1, a2, b0, b1, b2) = match kind {
        Kind::LowShelf => {
            let a0 = ap + an * c + am;
            (
                -2.0 * (an + ap * c) / a0,
                (ap + an * c - am) / a0,
                a * (ap - an * c + am) / a0,
                2.0 * a * (an - ap * c) / a0,
                a * (ap - an * c - am) / a0,
            )
        }
        Kind::HighShelf => {
            let a0 = ap - an * c + am;
            (
                2.0 * (an - ap * c) / a0,
                (ap - an * c - am) / a0,
                a * (ap + an * c + am) / a0,
                -2.0 * a * (an + ap * c) / a0,
                a * (ap + an * c - am) / a0,
            )
        }
        Kind::Peak => unreachable!("peaking filters take fast.rs's form"),
    };
    let sum_b = b0 + b1 + b2;
    let sum_a = a1 + a2 + 1.0;
    [sum_b * sum_b, b0 * b2, b1 * (b0 + b2) + 4.0 * (b0 * b2), sum_a * sum_a, a2, a1 * (a2 + 1.0) + 4.0 * a2]
}

impl<'a> ExactModel<'a> {
    pub(crate) fn new(data: &'a FitData, kinds: &[Kind], mu: f64) -> ExactModel<'a> {
        ExactModel {
            data,
            kinds: kinds.to_vec(),
            mu,
            rr: data.phi.iter().map(|p| p * (4.0 - p)).collect(),
            lin: None,
            jtj: None,
            b: DMatrix::zeros(0, 0),
            g_h: Vec::new(),
            zero: None,
        }
    }

    /// Whether every shelf's Q stays at most 1/√2 within these upper bounds (the sign rule in this file's head).
    pub(crate) fn shelves_fit(kinds: &[Kind], ub: &[f64]) -> bool {
        kinds.iter().enumerate().all(|(i, k)| *k == Kind::Peak || ub[3 * i + 2] <= (0.5f64.sqrt()).ln() + 1e-12)
    }

    fn rows(&self) -> usize {
        2 * self.data.nb() + self.kinds.len() + usize::from(self.data.na() > 0)
    }

    /// Each filter's power ratio N/D multiplied into `up` (a boosting filter) or `down` (a cutting one).
    fn multiply(&self, x: &[f64], up: &mut [f64], down: &mut [f64]) {
        for (kind, p) in self.kinds.iter().zip(x.as_chunks::<3>().0) {
            let side = if p[1] >= 0.0 { &mut *up } else { &mut *down };
            if *kind == Kind::Peak {
                let (fc, gain, q) = (10f64.powf(p[0]), p[1], p[2].exp());
                let w0 = 2.0 * PI * fc / self.data.fs;
                let a = 10f64.powf(gain / 40.0);
                let alpha = w0.sin() / (2.0 * q);
                let phi0 = 2.0 - 2.0 * w0.cos();
                let (u, v) = ((alpha * a).powi(2), (alpha / a).powi(2));
                for ((o, &phi), &r) in side.iter_mut().zip(&self.data.phi).zip(&self.rr) {
                    let e2 = (phi - phi0) * (phi - phi0);
                    *o *= (e2 + u * r) / (e2 + v * r);
                }
            } else {
                let r = Response::of_params(*kind, p, self.data.fs);
                for (o, &phi) in side.iter_mut().zip(&self.data.phi) {
                    *o *= r.ratio(phi);
                }
            }
        }
    }

    /// xᵀBy.
    fn quad(&self, x: &[f64], y: &[f64]) -> f64 {
        let n = x.len();
        let data = self.b.as_slice();
        (0..n).map(|j| y[j] * dot(&data[j * n..(j + 1) * n], x)).sum()
    }

    /// The Jacobian at x (whose residual is f) from the filters' formulas, in fast.rs's short form.
    fn compact(&self, x: &[f64], f: &[f64]) -> Lin {
        let (n, nb, w) = (self.kinds.len(), self.data.nb(), self.data.phi.len());
        let (kl, km) = ((nb as f64 * self.data.penalties.gain).sqrt(), self.mu.sqrt());
        let ka = (nb as f64 * self.data.penalties.treble_guard).sqrt();
        let total: Vec<f64> = (0..nb).map(|j| sign(f[j] - self.data.d0[j])).collect();
        let k = 10.0 / LN_10;
        let (mut a, mut sa, mut fac, mut guard) =
            (vec![0.0; 3 * n * nb], vec![0.0; 3 * n * nb], vec![0.0; n * nb], vec![0.0; 3 * n]);
        let own: Vec<f64> = (0..n).map(|i| sign(x[3 * i + 1])).collect();
        let plain = total.iter().all(|&t| t != 0.0) && own.iter().all(|&o| o != 0.0);
        for i in 0..n {
            let p = &x[3 * i..3 * i + 3];
            let slopes: Box<dyn Fn(f64, f64) -> [f64; 3]> = if self.kinds[i] == Kind::Peak {
                let (fc, gain, q) = (10f64.powf(p[0]), p[1], p[2].exp());
                let w0 = 2.0 * PI * fc / self.data.fs;
                let amp = 10f64.powf(gain / 40.0);
                let alpha = w0.sin() / (2.0 * q);
                let phi0 = 2.0 - 2.0 * w0.cos();
                let (u, v) = ((alpha * amp).powi(2), (alpha / amp).powi(2));
                let dphi0 = 2.0 * w0.sin() * w0 * LN_10;
                let dalpha = w0.cos() / (2.0 * q) * w0 * LN_10;
                let (du, dv) = (2.0 * alpha * amp * amp * dalpha, 2.0 * alpha / (amp * amp) * dalpha);
                Box::new(move |phi: f64, r: f64| {
                    let e = phi - phi0;
                    let (inv_n, inv_d) = (1.0 / (e * e + u * r), 1.0 / (e * e + v * r));
                    let (rn, rd) = (r * inv_n, r * inv_d);
                    [
                        k * (-2.0 * e * dphi0 * (inv_n - inv_d) + du * rn - dv * rd),
                        0.5 * (u * rn + v * rd),
                        k * 2.0 * (v * rd - u * rn),
                    ]
                })
            } else {
                let [n0, n1, n2, m0, m1, m2] = shelf_coefficients(self.kinds[i], p, self.data.fs);
                Box::new(move |phi: f64, _r: f64| {
                    let num = n0.v + (n1.v * phi - n2.v) * phi;
                    let den = m0.v + (m1.v * phi - m2.v) * phi;
                    [0, 1, 2].map(|t| {
                        let dn = n0.d[t] + (n1.d[t] * phi - n2.d[t]) * phi;
                        let dd = m0.d[t] + (m1.d[t] * phi - m2.d[t]) * phi;
                        k * (dn / num - dd / den)
                    })
                })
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

    /// The dB slopes of one filter at the fit's frequencies (for the derivative check).
    #[cfg(test)]
    fn slopes_of(&self, kind: Kind, p: &[f64]) -> Vec<[f64; 3]> {
        let probe = ExactModel::new(self.data, &[kind], 0.0);
        let x = p.to_vec();
        let f = vec![0.0; probe.rows()];
        let lin = probe.compact(&x, &f);
        let nb = self.data.nb();
        (0..nb).map(|j| [lin.a[j], lin.a[nb + j], lin.a[2 * nb + j]]).collect()
    }
}

impl Fitter for ExactModel<'_> {
    fn residual(&mut self, x: &[f64]) -> Vec<f64> {
        let (n, nb, w) = (self.kinds.len(), self.data.nb(), self.data.phi.len());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Penalties;

    fn data() -> FitData {
        let f: Vec<f64> = (0..480).map(|i| 20.0 * 2f64.powf(i as f64 / 48.0)).filter(|&v| v <= 20000.0).collect();
        let meas: Vec<f64> = f.iter().map(|v| (v / 1000.0).ln().sin()).collect();
        FitData::new(
            &f,
            &meas,
            &vec![0.0; f.len()],
            [20.0, 10000.0],
            48000.0,
            Penalties { gain: 5e-5, treble_guard: 0.02 },
        )
    }

    #[test]
    fn shelf_slopes_match_central_differences() {
        // (each slope against the app's own response differenced: central differences at h and h/2 with Richardson's
        // step, accurate to about 1e-7 here; a corner low in frequency loses digits in b0 + b1 + b2 either way)
        let d = data();
        let m = ExactModel::new(&d, &[], 0.0);
        let mut worst = (0.0f64, String::new());
        for kind in [Kind::LowShelf, Kind::HighShelf] {
            for p in [
                [105f64.log10(), 3.0, 0.7f64.ln()],
                [60f64.log10(), -4.5, 0.5f64.ln()],
                [3000f64.log10(), 7.0, 0.6f64.ln()],
            ] {
                let got = m.slopes_of(kind, &p);
                for t in 0..3 {
                    let central = |h: f64, j: usize| {
                        let (mut lo, mut hi) = (p, p);
                        lo[t] -= h;
                        hi[t] += h;
                        let (rl, rh) = (Response::of_params(kind, &lo, d.fs), Response::of_params(kind, &hi, d.fs));
                        (rh.db(d.phi[j]) - rl.db(d.phi[j])) / (2.0 * h)
                    };
                    for (j, g) in got.iter().enumerate() {
                        let fd = (4.0 * central(5e-5, j) - central(1e-4, j)) / 3.0;
                        let e = (g[t] - fd).abs() / (1.0 + fd.abs());
                        if e > worst.0 {
                            worst = (
                                e,
                                format!(
                                    "{kind:?} {p:?}, parameter {t}, {} Hz: {} against {fd}",
                                    d.fb.get(j).copied().unwrap_or(0.0),
                                    g[t]
                                ),
                            );
                        }
                    }
                }
            }
        }
        assert!(worst.0 < 1e-6, "worst relative difference {:e}: {}", worst.0, worst.1);
    }

    #[test]
    fn a_shelf_at_0_db_has_no_slope_in_frequency_or_q() {
        let d = data();
        let m = ExactModel::new(&d, &[], 0.0);
        for kind in [Kind::LowShelf, Kind::HighShelf] {
            let s = m.slopes_of(kind, &[105f64.log10(), 0.0, 0.7f64.ln()]);
            assert!(s.iter().all(|v| v[0] == 0.0 && v[2] == 0.0 && v[1] != 0.0), "{kind:?}");
        }
    }
}
