//! The parts of SciPy (ndimage) and NumPy that the automatic read uses, written anew so that each gives 1.7.17's
//! numbers (SciPy 1.18.1, NumPy 2.5.3): to the last bit where the order of the sums is known (the medians, the
//! filters, the cubic zoom and its spline filter, the percentile), within rounding where 1.7.17 calls LAPACK (the
//! straight-line fits). The checks hold each one against python-final's results on recorded inputs.
//!
//! Pictures here are rows top first, `w` values a row. NumPy compares a float32 array with a Python number in float32
//! (NumPy 2's rule for Python numbers), so such a limit is made float32 first (`f32_of`).

use std::sync::LazyLock;

use crate::core_axes::np_sum;

/// A Python number as NumPy 2 compares it with float32 numbers: made float32 first.
pub fn f32_of(x: f64) -> f32 {
    x as f32
}

// ---------------------------------------------------------------- medians and percentiles

/// NumPy's median of float32 numbers: the middle one, or the mean of the two middle ones as NumPy's mean of float32
/// makes it (their sum rounded to float32, then halved). The numbers are put in another order. NaN for none.
pub fn median_f32(v: &mut [f32]) -> f32 {
    let n = v.len();
    if n == 0 {
        return f32::NAN;
    }
    let (_, hi, _) = v.select_nth_unstable_by(n / 2, f32::total_cmp);
    let hi = *hi;
    if n % 2 == 1 {
        return hi;
    }
    let lo = v[..n / 2].iter().copied().fold(f32::NEG_INFINITY, f32::max);
    (lo + hi) / 2.0
}

/// NumPy's median of float64 numbers (the mean of the two middle ones in float64).
pub fn median_f64(v: &mut [f64]) -> f64 {
    let n = v.len();
    if n == 0 {
        return f64::NAN;
    }
    let (_, hi, _) = v.select_nth_unstable_by(n / 2, f64::total_cmp);
    let hi = *hi;
    if n % 2 == 1 {
        return hi;
    }
    let lo = v[..n / 2].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (lo + hi) / 2.0
}

/// np.median(a, axis=0) of a `w`-wide float32 picture's rows y0..y1: the median of each column.
pub fn median_of_columns(a: &[f32], w: usize, x0: usize, x1: usize, y0: usize, y1: usize) -> Vec<f32> {
    let mut col = Vec::with_capacity(y1.saturating_sub(y0));
    (x0..x1)
        .map(|x| {
            col.clear();
            col.extend((y0..y1).map(|y| a[y * w + x]));
            median_f32(&mut col)
        })
        .collect()
}

/// np.median(a, axis=1) of a `w`-wide float32 picture's part x0..x1, y0..y1: the median of each row.
pub fn median_of_rows(a: &[f32], w: usize, x0: usize, x1: usize, y0: usize, y1: usize) -> Vec<f32> {
    let mut row = Vec::with_capacity(x1.saturating_sub(x0));
    (y0..y1)
        .map(|y| {
            row.clear();
            row.extend_from_slice(&a[y * w + x0..y * w + x1]);
            median_f32(&mut row)
        })
        .collect()
}

/// np.percentile(a, q) of float32 numbers with q a Python number ("linear", NumPy's default), a float32 result as
/// NumPy 2 gives it: the place (n - 1) × (q / 100) between its two sorted neighbours in float64, then NumPy's _lerp
/// in float32 (its weight a Python number, so made float32; from the far neighbour past the middle). The numbers
/// are put in another order.
pub fn percentile_f32(v: &mut [f32], q: f64) -> f32 {
    let n = v.len();
    if n == 0 {
        return f32::NAN;
    }
    let at = (n - 1) as f64 * (q / 100.0);
    // (past either end both neighbours are that end's value: the result is that value)
    let (lo, hi) = if at >= (n - 1) as f64 {
        (n - 1, n - 1)
    } else if at < 0.0 {
        (0, 0)
    } else {
        (at.floor() as usize, at.floor() as usize + 1)
    };
    let gamma = at - at.floor();
    let (_, b, _) = v.select_nth_unstable_by(hi, f32::total_cmp);
    let b = *b;
    let a = if lo == hi { b } else { v[..hi].iter().copied().fold(f32::NEG_INFINITY, f32::max) };
    let diff = b - a;
    if gamma >= 0.5 { b - diff * ((1.0 - gamma) as f32) } else { a + diff * (gamma as f32) }
}

// ---------------------------------------------------------------- 1-D filters

/// SciPy's uniform_filter1d(a, size, axis=0, mode="nearest") of a float32 picture `w` wide: each value the mean of
/// `size` values down its column (the edge value repeated past the ends), as SciPy works it out: a running mean in
/// float64 (the first window summed, then each step adds the new value less the old one, divided by size), each
/// result rounded to float32.
pub fn uniform_down(a: &[f32], w: usize, h: usize, size: usize) -> Vec<f32> {
    let mut out = vec![0f32; a.len()];
    if w == 0 || h == 0 || size == 0 {
        return out;
    }
    let before = size / 2;
    let fs = size as f64;
    let mut ext = vec![0f64; h + size - 1];
    for x in 0..w {
        for (i, e) in ext.iter_mut().enumerate() {
            let y = (i as i64 - before as i64).clamp(0, h as i64 - 1) as usize;
            *e = f64::from(a[y * w + x]);
        }
        let mut tmp = 0.0;
        for &e in &ext[..size] {
            tmp += e;
        }
        out[x] = (tmp / fs) as f32;
        for y in 1..h {
            tmp += ext[y + size - 1] - ext[y - 1];
            out[y * w + x] = (tmp / fs) as f32;
        }
    }
    out
}

/// SciPy's median_filter(p, size, mode="nearest") of float32 numbers (size odd): the median of each window, the edge
/// value repeated past the ends.
pub fn median_filter(p: &[f32], size: usize) -> Vec<f32> {
    let n = p.len();
    let half = size / 2;
    let mut win = Vec::with_capacity(size);
    (0..n)
        .map(|i| {
            win.clear();
            win.extend((0..size).map(|j| p[(i as i64 + j as i64 - half as i64).clamp(0, n as i64 - 1) as usize]));
            let (_, m, _) = win.select_nth_unstable_by(half, f32::total_cmp);
            *m
        })
        .collect()
}

/// The values of a line of n values with `before` and `after` more by SciPy's "reflect" mode (d c b a | a b c d |
/// d c b a, and on in that pattern), as float64.
fn reflected(line: impl Fn(usize) -> f64, n: usize, before: usize, after: usize) -> Vec<f64> {
    let period = 2 * n as i64;
    (0..n + before + after)
        .map(|i| {
            let mut j = (i as i64 - before as i64).rem_euclid(period);
            if j >= n as i64 {
                j = period - 1 - j;
            }
            line(j as usize)
        })
        .collect()
}

/// The weights of SciPy's gaussian_filter1d for sigma 3 (truncate 4: 12 values each side), made as SciPy makes them:
/// exp(-0.5 / 9 × x²), divided by their sum (NumPy's).
pub fn gaussian_weights() -> &'static [f64; 25] {
    static WEIGHTS: LazyLock<[f64; 25]> = LazyLock::new(|| {
        let phi: Vec<f64> = (-12i32..=12).map(|x| (-0.5 / 9.0 * f64::from(x * x)).exp()).collect();
        let sum = np_sum(&phi);
        let mut out = [0f64; 25];
        for (o, p) in out.iter_mut().zip(phi.iter().rev()) {
            *o = p / sum;
        }
        out
    });
    &WEIGHTS
}

/// SciPy's gaussian_filter(a, 3) of a float32 picture (mode "reflect"): down the columns, then along the rows, each
/// pass's results rounded to float32; each value the middle one weighted, plus each pair at the same distance added
/// first and then weighted (SciPy's sum for a symmetric filter), in float64.
pub fn gaussian_3(a: &[f32], w: usize, h: usize) -> Vec<f32> {
    let fw = gaussian_weights();
    let r = fw.len() / 2;
    let mut down = vec![0f32; a.len()];
    for x in 0..w {
        let ext = reflected(|y| f64::from(a[y * w + x]), h, r, r);
        for y in 0..h {
            let c = y + r;
            let mut t = ext[c] * fw[r];
            for j in 1..=r {
                t += (ext[c - j] + ext[c + j]) * fw[r - j];
            }
            down[y * w + x] = t as f32;
        }
    }
    let mut out = vec![0f32; a.len()];
    for y in 0..h {
        let ext = reflected(|x| f64::from(down[y * w + x]), w, r, r);
        for x in 0..w {
            let c = x + r;
            let mut t = ext[c] * fw[r];
            for j in 1..=r {
                t += (ext[c - j] + ext[c + j]) * fw[r - j];
            }
            out[y * w + x] = t as f32;
        }
    }
    out
}

// ---------------------------------------------------------------- the cubic zoom

/// SciPy's pole of the cubic B-spline (sqrt(3) - 2), its own literal (the nearest float64 to it).
#[allow(clippy::excessive_precision)]
const POLE: f64 = -0.267_949_192_431_122_706_472_553_658_494_127_633;

/// SciPy's spline filter of order 3 on one line (in place, n > 1), with its mirror boundary (the one ndimage.zoom's
/// mode "constant" uses).
fn spline_line(c: &mut [f64]) {
    let n = c.len();
    let z = POLE;
    let gain = (1.0 - z) * (1.0 - 1.0 / z);
    for v in c.iter_mut() {
        *v *= gain;
    }
    // the causal start for a mirrored line
    let mut z_i = z;
    let z_n_1 = z.powf((n - 1) as f64);
    c[0] += z_n_1 * c[n - 1];
    for i in 1..n - 1 {
        c[0] += z_i * (c[i] + z_n_1 * c[n - 1 - i]);
        z_i *= z;
    }
    c[0] /= 1.0 - z_n_1 * z_n_1;
    for i in 1..n {
        c[i] += z * c[i - 1];
    }
    c[n - 1] = (z * c[n - 2] + c[n - 1]) * z / (z * z - 1.0);
    for i in (0..n - 1).rev() {
        c[i] = z * (c[i + 1] - c[i]);
    }
}

/// SciPy's spline_filter(a, 3, output=float64, mode="constant") of a float32 picture: each column filtered, then each
/// row.
pub fn spline_filter(a: &[f32], w: usize, h: usize) -> Vec<f64> {
    let mut c: Vec<f64> = a.iter().map(|&v| f64::from(v)).collect();
    if h > 1 {
        let mut line = vec![0f64; h];
        for x in 0..w {
            for y in 0..h {
                line[y] = c[y * w + x];
            }
            spline_line(&mut line);
            for y in 0..h {
                c[y * w + x] = line[y];
            }
        }
    }
    if w > 1 {
        for row in c.chunks_mut(w) {
            spline_line(row);
        }
    }
    c
}

/// For each output index along an axis of n input values and `out` output values (SciPy's zoom, not grid mode): the
/// first of the four input values it reads (mirrored at the ends) and their cubic B-spline weights; None where the
/// place falls past the last input value (mode "constant": 0 there; a rounding of the place can put the last output
/// row there, which SciPy leaves black).
#[allow(clippy::type_complexity)]
fn cubic_axis(n: usize, out: usize) -> Vec<Option<([usize; 4], [f64; 4])>> {
    let zoom = if out > 1 { (n as f64 - 1.0) / (out as f64 - 1.0) } else { 1.0 };
    (0..out)
        .map(|o| {
            let cc = o as f64 * zoom;
            if cc > n as f64 - 1.0 {
                return None;
            }
            let start = cc.floor() as i64 - 1;
            let mut idx = [0usize; 4];
            for (h, slot) in idx.iter_mut().enumerate() {
                let mut i = start + h as i64;
                let len = n as i64;
                if len <= 1 {
                    i = 0;
                } else {
                    let s2 = 2 * len - 2;
                    if i < 0 {
                        i = s2 * (-i / s2) + i;
                        i = if i <= 1 - len { i + s2 } else { -i };
                    } else if i >= len {
                        i -= s2 * (i / s2);
                        if i >= len {
                            i = s2 - i;
                        }
                    }
                }
                *slot = i as usize;
            }
            let x = cc - cc.floor();
            let z = 1.0 - x;
            let mut wts = [0f64; 4];
            wts[1] = (x * x * (x - 2.0) * 3.0 + 4.0) / 6.0;
            wts[2] = (z * z * (z - 2.0) * 3.0 + 4.0) / 6.0;
            let t = 1.0 - x;
            wts[0] = t * t * t / 6.0;
            wts[3] = 1.0;
            for i in 0..3 {
                wts[3] -= wts[i];
            }
            Some((idx, wts))
        })
        .collect()
}

/// SciPy's ndimage.zoom(a, k, order=3) of a float32 picture (mode "constant", the spline filter first): each side
/// round(side × k), a tie to the even number; k = 1 gives the picture back as it is, as SciPy does. Returns the
/// float32 picture and its width and height.
pub fn zoom_cubic(a: &[f32], w: usize, h: usize, k: f64) -> (Vec<f32>, usize, usize) {
    let (ow, oh) = ((w as f64 * k).round_ties_even() as usize, (h as f64 * k).round_ties_even() as usize);
    if k == 1.0 {
        return (a.to_vec(), w, h);
    }
    let c = spline_filter(a, w, h);
    let xs = cubic_axis(w, ow);
    let ys = cubic_axis(h, oh);
    let mut out = vec![0f32; ow * oh];
    for (oy, ya) in ys.iter().enumerate() {
        let Some((yi, wy)) = ya else { continue };
        for (ox, xa) in xs.iter().enumerate() {
            let Some((xi, wx)) = xa else { continue };
            let mut t = 0.0;
            for fy in 0..4 {
                let row = &c[yi[fy] * w..yi[fy] * w + w];
                for fx in 0..4 {
                    t += row[xi[fx]] * wy[fy] * wx[fx];
                }
            }
            out[oy * ow + ox] = t as f32;
        }
    }
    (out, ow, oh)
}

// ---------------------------------------------------------------- straight lines

/// The straight line y = a + b × x through points (x, y), each weighted by w (NumPy's polyfit with w: the squares of
/// w weight the squared misses), by least squares about the weighted mean (LAPACK's answer within rounding). Returns
/// (a, b), or None when every x is the same.
pub fn line_fit(xs: &[f64], ys: &[f64], ws: Option<&[f64]>) -> Option<(f64, f64)> {
    let weight = |i: usize| ws.map_or(1.0, |w| w[i] * w[i]);
    let (mut sw, mut sx, mut sy) = (0.0, 0.0, 0.0);
    for i in 0..xs.len() {
        let wi = weight(i);
        sw += wi;
        sx += wi * xs[i];
        sy += wi * ys[i];
    }
    if sw <= 0.0 {
        return None;
    }
    let (mx, my) = (sx / sw, sy / sw);
    let (mut sxx, mut sxy) = (0.0, 0.0);
    for i in 0..xs.len() {
        let wi = weight(i);
        let dx = xs[i] - mx;
        sxx += wi * dx * dx;
        sxy += wi * dx * (ys[i] - my);
    }
    if sxx == 0.0 {
        return None;
    }
    let b = sxy / sxx;
    Some((my - b * mx, b))
}
