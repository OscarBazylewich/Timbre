//! The app's own fit (engines._residual and _jacobian, with SciPy's exact trust-region solver): what a fit makes
//! small, its derivatives by finite differences, and each step from the SVD of the scaled Jacobian.
//!
//! The residual, one row each: the error on the scored range (measurement − target + the EQ); the gain penalty, one
//! for each filter; the penalty for filters that fight (the dB of EQ that sums to nothing where a boost and a cut lie
//! on top of each other); and, when the curves go on above the scored range, the guard: the EQ's average there.

use nalgebra::{DMatrix, DVector, linalg::QR, linalg::SVD};

use crate::data::FitData;
use crate::lsq::{Fitter, Halt, solve_lsq_trust_region};
use crate::numpy::{dot, mean, sign};
use crate::response::{Kind, Response};

/// One fit of filters of these types, with this penalty for filters that fight.
pub(crate) struct Model<'a> {
    data: &'a FitData,
    kinds: Vec<Kind>,
    mu: f64,
    /// The last residual's x and its filters' dB (the Jacobian is asked for at that x next).
    last: Option<(Vec<f64>, Vec<f64>)>,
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

impl<'a> Model<'a> {
    pub(crate) fn new(data: &'a FitData, kinds: &[Kind], mu: f64) -> Model<'a> {
        Model { data, kinds: kinds.to_vec(), mu, last: None, jac: DMatrix::zeros(0, 0), step: None }
    }

    /// Each filter's dB on the fit's frequencies (the scored range, then above it), filter after filter.
    fn gains(&self, x: &[f64]) -> Vec<f64> {
        let w = self.data.phi.len();
        let mut g = vec![0.0; self.kinds.len() * w];
        for ((kind, p), row) in self.kinds.iter().zip(x.as_chunks::<3>().0).zip(g.chunks_exact_mut(w)) {
            let r = Response::of_params(*kind, p, self.data.fs);
            for (o, &phi) in row.iter_mut().zip(&self.data.phi) {
                *o = r.db(phi);
            }
        }
        g
    }

    /// The residual at x from its filters' dB (engines._residual).
    fn residual_of(&self, x: &[f64], g: &[f64]) -> Vec<f64> {
        let (n, nb, w) = (self.kinds.len(), self.data.nb(), self.data.phi.len());
        let na = w - nb;
        let (total, sizes) = sums(g, n, w, nb);
        let mut f = Vec::with_capacity(2 * nb + n + usize::from(na > 0));
        f.extend((0..nb).map(|j| self.data.d0[j] + total[j]));
        let kl = (nb as f64 * self.data.penalties.gain).sqrt();
        f.extend((0..n).map(|i| kl * x[3 * i + 1]));
        let km = self.mu.sqrt();
        f.extend((0..nb).map(|j| km * (sizes[j] - total[j].abs())));
        if na > 0 {
            let above: Vec<f64> = (nb..w).map(|j| (0..n).fold(0.0, |s, i| s + g[i * w + j])).collect();
            f.push((nb as f64 * self.data.penalties.treble_guard).sqrt() * mean(&above));
        }
        f
    }

    /// The Jacobian at x from its filters' dB (engines._jacobian): one finite-difference step of each parameter
    /// (h = √ε·max(1, |x|), SciPy's "2-point" size), filter by filter, as only a filter's own parameters move it.
    fn jacobian(&self, x: &[f64], g: &[f64]) -> DMatrix<f64> {
        let (n, nb, w) = (self.kinds.len(), self.data.nb(), self.data.phi.len());
        let na = w - nb;
        let rows = 2 * nb + n + usize::from(na > 0);
        let mut jac = DMatrix::zeros(rows, 3 * n);
        let (total, _) = sums(g, n, w, nb);
        let km = self.mu.sqrt();
        let kl = (nb as f64 * self.data.penalties.gain).sqrt();
        let ka = (nb as f64 * self.data.penalties.treble_guard).sqrt();
        let mut d = vec![0.0; w];
        for i in 0..n {
            let base = &g[i * w..(i + 1) * w];
            for k in 0..3 {
                let mut p = [x[3 * i], x[3 * i + 1], x[3 * i + 2]];
                let h = f64::EPSILON.sqrt() * p[k].abs().max(1.0);
                p[k] += h;
                let r = Response::of_params(self.kinds[i], &p, self.data.fs);
                for j in 0..w {
                    d[j] = (r.db(self.data.phi[j]) - base[j]) / h;
                }
                let mut col = jac.column_mut(3 * i + k);
                for j in 0..nb {
                    col[j] = d[j];
                    col[nb + n + j] = km * (sign(base[j]) - sign(total[j])) * d[j];
                }
                if na > 0 {
                    col[rows - 1] = ka * mean(&d[nb..]);
                }
            }
            jac[(nb + i, 3 * i + 1)] = kl;
        }
        jac
    }

    fn step(&self) -> &Step {
        self.step.as_ref().expect("prepare comes before a step")
    }
}

/// Each frequency's sum of the filters' dB and of their sizes on the scored range, filter after filter (NumPy sums an
/// array's rows in order).
fn sums(g: &[f64], n: usize, w: usize, nb: usize) -> (Vec<f64>, Vec<f64>) {
    let total = (0..nb).map(|j| (0..n).fold(0.0, |s, i| s + g[i * w + j])).collect();
    let sizes = (0..nb).map(|j| (0..n).fold(0.0, |s, i| s + g[i * w + j].abs())).collect();
    (total, sizes)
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

/// s·diag, value by value.
fn scaled(s: &[f64], diag: &[f64]) -> Vec<f64> {
    s.iter().zip(diag).map(|(a, b)| a * b).collect()
}

impl Fitter for Model<'_> {
    fn residual(&mut self, x: &[f64]) -> Vec<f64> {
        let g = self.gains(x);
        let f = self.residual_of(x, &g);
        self.last = Some((x.to_vec(), g));
        f
    }

    fn linearize(&mut self, x: &[f64], f: &[f64]) -> Vec<f64> {
        let g = match self.last.take() {
            Some((at, g)) if at == x => g,
            _ => self.gains(x),
        };
        self.jac = self.jacobian(x, &g);
        self.last = Some((x.to_vec(), g));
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
        // (SciPy's svd checks for numbers that aren't finite: ValueError)
        if !aug.iter().all(|v| v.is_finite()) {
            return Err(Halt::Trouble);
        }
        // The SVD of the tall matrix through its QR, as LAPACK's gesdd does it: [J_h; diag] = QR, R = U S Vᵀ, so its
        // Uᵀ[f; 0] is R's Uᵀ times (Qᵀ[f; 0])'s first n rows.
        let qr = QR::new(aug);
        let mut qf = DVector::zeros(m + n);
        qf.rows_mut(0, m).copy_from_slice(f);
        qr.q_tr_mul(&mut qf);
        // (SVD did not converge: LinAlgError)
        let svd = SVD::try_new_unordered(qr.r(), true, true, f64::EPSILON, 500).ok_or(Halt::Trouble)?;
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
        let mut q = dot(&js, &js);
        q += dot(&scaled(s, &st.diag_h), s);
        let l = dot(s, &st.g_h);
        0.5 * q + l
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

/// The error on the scored range of filters of these types at x, with the fit's own arithmetic (the first rows of
/// its residual).
pub(crate) fn error(data: &FitData, kinds: &[Kind], x: &[f64]) -> Vec<f64> {
    let mut model = Model::new(data, kinds, 0.0);
    let mut f = model.residual(x);
    f.truncate(data.nb());
    f
}
