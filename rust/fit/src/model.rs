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
    pub(crate) fn gains(&self, x: &[f64]) -> Vec<f64> {
        let w = self.data.phi.len();
        let mut g = vec![0.0; self.kinds.len() * w];
        // (no frequency to fit: chunks of 0 would panic)
        if w == 0 {
            return g;
        }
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
    pub(crate) fn jacobian(&self, x: &[f64], g: &[f64]) -> DMatrix<f64> {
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

/// The most sweeps the SVD may take; past them it hasn't converged (LAPACK has a limit of its own).
const SVD_SWEEPS: usize = 500;

/// An SVD's singular values (in no order), U and Vᵀ.
type SvdParts = (DVector<f64>, DMatrix<f64>, DMatrix<f64>);

/// R's SVD. Trouble when it doesn't converge within `sweeps` (LAPACK's "SVD did not converge", NumPy's LinAlgError,
/// which the app passes over) or gives a number that isn't finite.
fn svd_of(r: DMatrix<f64>, sweeps: usize) -> Result<SvdParts, Halt> {
    let svd = SVD::try_new_unordered(r, true, true, f64::EPSILON, sweeps).ok_or(Halt::Trouble)?;
    let (Some(u), Some(v_t)) = (svd.u, svd.v_t) else { return Err(Halt::Trouble) };
    if !svd.singular_values.iter().all(|v| v.is_finite()) {
        return Err(Halt::Trouble);
    }
    Ok((svd.singular_values, u, v_t))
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
        // A trap where Python's steps can't be followed: a task's first fit starts its shelves at 0 dB, so their corner
        // and Q columns are exactly 0. With a low shelf, LAPACK leaves its Q a singular value of about 1e-16 instead of
        // 0 (the same with 3 math-library kernels), and SciPy's first step then goes nearly all its length along it;
        // nalgebra leaves far less (1e-38 on the bench), which the step never reaches. Most such fits still end
        // alike; on the bench, problem 6's task 38 doesn't (0.08 to 0.18 dB worse at 1 to 4 filters; measured
        // 2026-12-20). Only a port of LAPACK's own SVD would follow it.
        let qr = QR::new(aug);
        let mut qf = DVector::zeros(m + n);
        qf.rows_mut(0, m).copy_from_slice(f);
        qr.q_tr_mul(&mut qf);
        let (values, u, v_t) = svd_of(qr.r(), SVD_SWEEPS)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_svd_that_does_not_converge_is_numerical_trouble() {
        // (BE-FIT-08: "SVD did not converge" is numerical trouble, a start the app passes over, as grow passes over a
        // Halt::Trouble: no_room_is_passed_over. nalgebra gives up after its sweeps: allowed 1, a matrix that needs
        // more ends there)
        let r = DMatrix::from_row_slice(3, 3, &[4.0, 1.0, 2.0, 0.0, 3.0, 1.0, 0.0, 0.0, 2.0]);
        assert_eq!(svd_of(r.clone(), 1).err(), Some(Halt::Trouble));
        let (s, _, _) = svd_of(r, SVD_SWEEPS).expect("the SVD within its sweeps");
        assert!(s.iter().all(|v| *v > 0.0), "{s}");
    }
}
