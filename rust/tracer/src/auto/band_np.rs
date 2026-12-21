//! The parts of NumPy and SciPy that the measurement's band uses (trace_auto.band and its rules), written so that
//! each gives 1.7.17's numbers (NumPy 2.5.3, SciPy 1.18.1): NumPy's sum of float32 numbers (pairwise, as for float64
//! in core_axes::np_sum), its median and percentile (NaN when a NaN is among the numbers), SciPy's label with the 8
//! neighbours and find_objects, binary_dilation, and polyfit of degree 2 with polyval (LAPACK's answer within
//! rounding). Pictures here are rows top first, `w` values a row.

use std::ops::Range;

use super::ndimage::{median_f32, median_f64};

/// A float32 picture (the band's cover of the curve's colour, how far each pixel is from a gray).
#[derive(Clone, Debug, PartialEq)]
pub struct Img {
    pub w: usize,
    pub h: usize,
    pub data: Vec<f32>,
}

impl Img {
    pub fn new(w: usize, h: usize) -> Img {
        Img { w, h, data: vec![0.0; w * h] }
    }

    pub fn at(&self, x: usize, y: usize) -> f32 {
        self.data[y * self.w + x]
    }

    pub fn set(&mut self, x: usize, y: usize, v: f32) {
        self.data[y * self.w + x] = v;
    }

    /// Column x, top first.
    pub fn column(&self, x: usize) -> Vec<f32> {
        (0..self.h).map(|y| self.data[y * self.w + x]).collect()
    }

    /// Where a value is over `limit` (compared as float32).
    pub fn over(&self, limit: f32) -> Mask {
        Mask { w: self.w, h: self.h, data: self.data.iter().map(|&v| v > limit).collect() }
    }
}

/// A picture of yes and no (the band's solid pixels).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub data: Vec<bool>,
}

impl Mask {
    pub fn new(w: usize, h: usize) -> Mask {
        Mask { w, h, data: vec![false; w * h] }
    }

    pub fn at(&self, x: usize, y: usize) -> bool {
        self.data[y * self.w + x]
    }

    pub fn set(&mut self, x: usize, y: usize, v: bool) {
        self.data[y * self.w + x] = v;
    }

    /// Column x, top first.
    pub fn column(&self, x: usize) -> Vec<bool> {
        (0..self.h).map(|y| self.data[y * self.w + x]).collect()
    }

    /// Whether column x has a yes.
    pub fn column_any(&self, x: usize) -> bool {
        (0..self.h).any(|y| self.data[y * self.w + x])
    }

    /// Whether row y has a yes.
    pub fn row_any(&self, y: usize) -> bool {
        self.data[y * self.w..(y + 1) * self.w].iter().any(|&v| v)
    }
}

/// Python's slice start:stop of a sequence of `len` items (step 1): a negative place counts from the end, and both
/// are cut to the sequence.
pub fn py_range(start: i64, stop: i64, len: usize) -> Range<usize> {
    let n = len as i64;
    let fix = |v: i64| (if v < 0 { v + n } else { v }).clamp(0, n) as usize;
    let (a, b) = (fix(start), fix(stop));
    a..b.max(a)
}

/// NumPy's sum of float32 numbers (np.add.reduce from 0): pairwise in blocks of 128, 8 running float32 sums in a
/// block.
pub fn sum_f32(a: &[f32]) -> f32 {
    0.0 + pairwise_f32(a)
}

fn pairwise_f32(a: &[f32]) -> f32 {
    let n = a.len();
    if n < 8 {
        let mut res = 0f32;
        for &x in a {
            res += x;
        }
        res
    } else if n <= 128 {
        let mut r: [f32; 8] = a[..8].try_into().expect("8 numbers");
        let mut i = 8;
        while i < n - n % 8 {
            for (j, rj) in r.iter_mut().enumerate() {
                *rj += a[i + j];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        for &x in &a[i..] {
            res += x;
        }
        res
    } else {
        let mut n2 = n / 2;
        n2 -= n2 % 8;
        pairwise_f32(&a[..n2]) + pairwise_f32(&a[n2..])
    }
}

/// np.median of float64 numbers: NaN for none or when a NaN is among them.
pub fn median(v: &[f64]) -> f64 {
    if v.iter().any(|x| x.is_nan()) {
        return f64::NAN;
    }
    median_f64(&mut v.to_vec())
}

/// np.median of float32 numbers (the mean of the two middle ones in float32): NaN for none or with a NaN.
pub fn median_32(v: &[f32]) -> f32 {
    if v.iter().any(|x| x.is_nan()) {
        return f32::NAN;
    }
    median_f32(&mut v.to_vec())
}

/// np.percentile(v, q) of float64 numbers ("linear"): the place (n - 1) × q / 100 between its two sorted neighbours,
/// NumPy's _lerp (from the far neighbour past the middle). NaN for none or with a NaN.
pub fn percentile(v: &[f64], q: f64) -> f64 {
    let n = v.len();
    if n == 0 || v.iter().any(|x| x.is_nan()) {
        return f64::NAN;
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let at = (n - 1) as f64 * (q / 100.0);
    let lo = (at.floor() as usize).min(n - 1);
    let hi = (lo + 1).min(n - 1);
    let gamma = at - at.floor();
    let (a, b) = (s[lo], s[hi]);
    let diff = b - a;
    if gamma >= 0.5 { b - diff * (1.0 - gamma) } else { a + diff * gamma }
}

/// The mean of yes (1) and no (0): NaN for none, as np.mean of an empty list.
pub fn share(v: &[bool]) -> f64 {
    v.iter().filter(|&&b| b).count() as f64 / v.len() as f64
}

/// SciPy's label with the 8 neighbours (a 3 x 3 structure of ones): each piece of touching yes pixels numbered from 1
/// in the order of its first pixel row by row (SciPy keeps the smaller of two joined numbers and then counts them in
/// order). Returns the numbers (0: no piece) and the count.
pub fn label(m: &Mask) -> (Vec<u32>, usize) {
    let (w, h) = (m.w, m.h);
    let mut lab = vec![0u32; w * h];
    let mut parent: Vec<u32> = vec![0];
    fn root(parent: &mut [u32], mut a: u32) -> u32 {
        while parent[a as usize] != a {
            let up = parent[parent[a as usize] as usize];
            parent[a as usize] = up;
            a = up;
        }
        a
    }
    for y in 0..h {
        for x in 0..w {
            if !m.data[y * w + x] {
                continue;
            }
            let mut best = 0u32;
            let mut seen = [0u32; 4];
            let mut k = 0;
            // (the neighbours already numbered: left, and the three above)
            let mut look = |yy: usize, xx: usize| {
                let l = lab[yy * w + xx];
                if l != 0 {
                    seen[k] = l;
                    k += 1;
                }
            };
            if x > 0 {
                look(y, x - 1);
            }
            if y > 0 {
                if x > 0 {
                    look(y - 1, x - 1);
                }
                look(y - 1, x);
                if x + 1 < w {
                    look(y - 1, x + 1);
                }
            }
            for &l in &seen[..k] {
                let r = root(&mut parent, l);
                if best == 0 || r < best {
                    best = r;
                }
            }
            if best == 0 {
                best = parent.len() as u32;
                parent.push(best);
            } else {
                for &l in &seen[..k] {
                    let r = root(&mut parent, l);
                    if r != best {
                        parent[r as usize] = best;
                    }
                }
            }
            lab[y * w + x] = best;
        }
    }
    // the final numbers: each root in the order it was made (its first pixel row by row)
    let mut number = vec![0u32; parent.len()];
    let mut n = 0u32;
    for l in 1..parent.len() as u32 {
        let r = root(&mut parent, l);
        if r == l {
            n += 1;
            number[l as usize] = n;
        }
    }
    for l in 1..parent.len() as u32 {
        let r = root(&mut parent, l);
        number[l as usize] = number[r as usize];
    }
    for v in &mut lab {
        *v = number[*v as usize];
    }
    (lab, n as usize)
}

/// A piece's box (SciPy's find_objects): its first and after-last row and column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub r0: usize,
    pub r1: usize,
    pub c0: usize,
    pub c1: usize,
}

impl Bounds {
    pub fn cols(&self) -> usize {
        self.c1 - self.c0
    }

    pub fn rows(&self) -> usize {
        self.r1 - self.r0
    }
}

/// Each piece's box, for the numbers of `label` (piece i has number i + 1).
pub fn find_objects(lab: &[u32], w: usize, n: usize) -> Vec<Bounds> {
    let mut b = vec![Bounds { r0: usize::MAX, r1: 0, c0: usize::MAX, c1: 0 }; n];
    for (i, &l) in lab.iter().enumerate() {
        if l == 0 {
            continue;
        }
        let (y, x) = (i / w, i % w);
        let q = &mut b[l as usize - 1];
        q.r0 = q.r0.min(y);
        q.r1 = q.r1.max(y + 1);
        q.c0 = q.c0.min(x);
        q.c1 = q.c1.max(x + 1);
    }
    b
}

/// SciPy's binary_dilation with a structure of ones `2 ry + 1` rows by `2 rx + 1` columns: a pixel is yes when a
/// pixel within that many rows and columns of it is (nothing past the picture's edge).
pub fn dilate(m: &Mask, ry: usize, rx: usize) -> Mask {
    let (w, h) = (m.w, m.h);
    // a line's yes within r of each place, from the count of yes before each place
    let spread = |line: &[bool], r: usize| -> Vec<bool> {
        let mut count = vec![0usize; line.len() + 1];
        for (k, &v) in line.iter().enumerate() {
            count[k + 1] = count[k] + usize::from(v);
        }
        (0..line.len()).map(|k| count[(k + r + 1).min(line.len())] > count[k.saturating_sub(r)]).collect()
    };
    // first along the rows, then down the columns
    let across: Vec<bool> = m.data.chunks(w.max(1)).flat_map(|row| spread(row, rx)).collect();
    let mut out = Mask::new(w, h);
    for x in 0..w {
        let col: Vec<bool> = (0..h).map(|y| across[y * w + x]).collect();
        for (y, v) in spread(&col, ry).into_iter().enumerate() {
            out.data[y * w + x] = v;
        }
    }
    out
}

/// np.polyfit(x, y, deg) (deg + 1 coefficients, the highest power first): the columns of powers scaled to length 1, as
/// NumPy does, then least squares by Householder steps (LAPACK's SVD gives the same within rounding).
pub fn polyfit(x: &[f64], y: &[f64], deg: usize) -> Vec<f64> {
    let (m, k) = (x.len(), deg + 1);
    let mut a: Vec<Vec<f64>> = (0..k).map(|j| x.iter().map(|&v| v.powi((deg - j) as i32)).collect()).collect();
    let scale: Vec<f64> = a.iter().map(|col| col.iter().map(|v| v * v).sum::<f64>().sqrt()).collect();
    for (col, s) in a.iter_mut().zip(&scale) {
        for v in col.iter_mut() {
            *v /= s;
        }
    }
    let mut b = y.to_vec();
    for j in 0..k.min(m) {
        let norm = a[j][j..].iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm == 0.0 {
            continue;
        }
        let alpha = if a[j][j] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = a[j][j..].to_vec();
        v[0] -= alpha;
        let vv: f64 = v.iter().map(|t| t * t).sum();
        if vv == 0.0 {
            continue;
        }
        for col in a.iter_mut().skip(j) {
            let d: f64 = v.iter().zip(&col[j..]).map(|(p, q)| p * q).sum::<f64>() * 2.0 / vv;
            for (t, p) in col[j..].iter_mut().zip(&v) {
                *t -= d * p;
            }
        }
        let d: f64 = v.iter().zip(&b[j..]).map(|(p, q)| p * q).sum::<f64>() * 2.0 / vv;
        for (t, p) in b[j..].iter_mut().zip(&v) {
            *t -= d * p;
        }
    }
    let mut c = vec![0f64; k];
    for j in (0..k.min(m)).rev() {
        let mut s = b[j];
        for i in j + 1..k {
            s -= a[i][j] * c[i];
        }
        c[j] = s / a[j][j];
    }
    c.iter().zip(&scale).map(|(v, s)| v / s).collect()
}

/// np.polyval: the polynomial with these coefficients (the highest power first) at x, by Horner's steps.
pub fn polyval(p: &[f64], x: f64) -> f64 {
    let mut y = 0.0;
    for &c in p {
        y = y * x + c;
    }
    y
}
