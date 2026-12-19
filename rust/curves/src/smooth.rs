//! The light smoothing used to find a curve's level: a cubic smoothing spline over ln(f), BEHAVIOUR.md section 7.
//!
//! Reinsch's method (C. H. Reinsch, "Smoothing by spline functions", 1967): with Q the second-difference matrix,
//! R the spline's tridiagonal matrix and D the point weights, (R + Q' D^2 Q) c = Q' y, and the curve is
//! y - D^2 Q c. The matrix has five bands, so it is factored as L D L' in one pass.

use std::sync::{Arc, Mutex};

/// The smoothings kept, each under its (level, scale) as bits.
type Kept = Vec<((u64, u64), Arc<Smoother>)>;

/// The smoothing over the grid for a level and scale, made once and kept (the few last ones used).
pub fn for_grid(level: f64, scale: f64) -> Arc<Smoother> {
    static KEPT: Mutex<Kept> = Mutex::new(Vec::new());
    let key = (level.to_bits(), scale.to_bits());
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, s)) = kept.iter().find(|(k, _)| *k == key) {
        return s.clone();
    }
    let s = Arc::new(Smoother::new(crate::grid::grid(), level, scale));
    if kept.len() >= 8 {
        kept.remove(0);
    }
    kept.push((key, s.clone()));
    s
}

/// The smoothing for one set of settings over the grid, factored once and used for every channel.
pub struct Smoother {
    /// Off: the curve stays as it is.
    off: bool,
    inv_h: Vec<f64>,
    weight_sq: Vec<f64>,
    /// L D L' of the five-band matrix: the diagonal and the two bands below it.
    diag: Vec<f64>,
    below1: Vec<f64>,
    below2: Vec<f64>,
}

impl Smoother {
    /// The smoothing over `freqs` for the app's smoothing level and scale (level 0: none).
    pub fn new(freqs: &[f64], level: f64, scale: f64) -> Smoother {
        let n = freqs.len();
        if level == 0.0 || n < 3 {
            return Smoother {
                off: true,
                inv_h: vec![],
                weight_sq: vec![],
                diag: vec![],
                below1: vec![],
                below2: vec![],
            };
        }
        let x: Vec<f64> = freqs.iter().map(|f| f.ln()).collect();
        let h: Vec<f64> = x.windows(2).map(|p| p[1] - p[0]).collect();
        let inv_h: Vec<f64> = h.iter().map(|v| 1.0 / v).collect();
        let strength = level * (0.1 * scale);
        let weight: Vec<f64> = (0..n).map(|i| strength * (1.0f64 / 80.0).powf((i as f64 / n as f64).powi(2))).collect();
        let weight_sq: Vec<f64> = weight.iter().map(|w| w * w).collect();
        let m = n - 2;
        // Q' row r has its three entries at the columns r, r+1, r+2
        let q_row = |r: usize| [inv_h[r], -(inv_h[r + 1] + inv_h[r]), inv_h[r + 1]];
        // A = R + (Q'D)(Q'D)': its diagonal and the two bands above it
        let mut band = [vec![0.0; m], vec![0.0; m], vec![0.0; m]];
        for r in 0..m {
            band[0][r] = (h[r] + h[r + 1]) / 3.0;
            if r + 1 < m {
                band[1][r] = h[r + 1] / 6.0;
            }
            let qr = q_row(r);
            for (k, b) in band.iter_mut().enumerate() {
                if r + k >= m {
                    continue;
                }
                let qs = q_row(r + k);
                // row r covers columns r..r+2, row r+k covers r+k..r+k+2: they share r+k..r+2
                let mut sum = 0.0;
                for c in (r + k)..=(r + 2) {
                    sum += qr[c - r] * weight[c] * qs[c - r - k] * weight[c];
                }
                b[r] += sum;
            }
        }
        // L D L': diag[j], below1[j] = L[j+1][j], below2[j] = L[j+2][j]
        let (mut diag, mut below1, mut below2) = (vec![0.0f64; m], vec![0.0f64; m], vec![0.0f64; m]);
        for j in 0..m {
            let mut dj = band[0][j];
            if j >= 1 {
                dj -= below1[j - 1].powi(2) * diag[j - 1];
            }
            if j >= 2 {
                dj -= below2[j - 2].powi(2) * diag[j - 2];
            }
            diag[j] = dj;
            if j + 1 < m {
                let mut a = band[1][j];
                if j >= 1 {
                    a -= below2[j - 1] * below1[j - 1] * diag[j - 1];
                }
                below1[j] = a / dj;
            }
            if j + 2 < m {
                below2[j] = band[2][j] / dj;
            }
        }
        Smoother { off: false, inv_h, weight_sq, diag, below1, below2 }
    }

    /// The smoothed curve. A curve of another length than the frequencies the smoothing was made for is given back
    /// as it is.
    pub fn apply(&self, y: &[f64]) -> Vec<f64> {
        if self.off || y.len() != self.inv_h.len() + 1 {
            return y.to_vec();
        }
        let m = self.diag.len();
        let ih = &self.inv_h;
        // b = Q'y
        let mut c: Vec<f64> =
            (0..m).map(|r| ih[r] * y[r] - (ih[r + 1] + ih[r]) * y[r + 1] + ih[r + 1] * y[r + 2]).collect();
        // L z = b, then D, then L' c = z
        for j in 0..m {
            if j >= 1 {
                c[j] -= self.below1[j - 1] * c[j - 1];
            }
            if j >= 2 {
                c[j] -= self.below2[j - 2] * c[j - 2];
            }
        }
        for j in 0..m {
            c[j] /= self.diag[j];
        }
        for j in (0..m).rev() {
            if j + 1 < m {
                c[j] -= self.below1[j] * c[j + 1];
            }
            if j + 2 < m {
                c[j] -= self.below2[j] * c[j + 2];
            }
        }
        // y - D^2 Q c, Q c taken column by column
        (0..y.len())
            .map(|i| {
                let mut qc = 0.0;
                if i < m {
                    qc += ih[i] * c[i];
                }
                if i >= 1 && i - 1 < m {
                    qc -= (ih[i] + ih[i - 1]) * c[i - 1];
                }
                if i >= 2 && i - 2 < m {
                    qc += ih[i - 1] * c[i - 2];
                }
                y[i] - self.weight_sq[i] * qc
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::grid;

    #[test]
    fn a_straight_line_in_log_frequency_stays_straight() {
        let g = grid();
        let y: Vec<f64> = g.iter().map(|f| 3.0 * f.ln() + 1.0).collect();
        let s = Smoother::new(g, 3.0, 0.2).apply(&y);
        assert!(y.iter().zip(&s).all(|(a, b)| (a - b).abs() < 1e-9));
    }

    #[test]
    fn a_spike_is_flattened_and_level_zero_keeps_it() {
        let g = grid();
        let mut y = vec![0.0; g.len()];
        y[200] = 10.0;
        let s = Smoother::new(g, 5.0, 1.0).apply(&y);
        assert!(s[200] < 10.0 && s[200] > 0.0 && s[201] > 0.0);
        assert_eq!(Smoother::new(g, 0.0, 1.0).apply(&y), y);
        assert_eq!(Smoother::new(g, 3.0, 0.2).apply(&[1.0; 10]), vec![1.0; 10]);
    }
}
