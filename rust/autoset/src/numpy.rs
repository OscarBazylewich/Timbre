//! NumPy 2.5's arithmetic where the analysis's numbers depend on it, so each value is worked out as Python does:
//! sums of a whole array are pairwise, 8 at a time (np.sum, np.mean); a sum down the channels (axis 0 of an array
//! of curves) adds one channel at a time (np.std(axis=0)). A moving average (np.convolve) adds in order here, where
//! NumPy hands each window to BLAS: those sums can differ in the last bits (about 1e-15 of the value), far under
//! anything the analysis rounds to.

/// np.sum of a contiguous array: NumPy's pairwise sum (8 running sums, then halves past 128 values).
pub(crate) fn pairwise_sum(a: &[f64]) -> f64 {
    let n = a.len();
    if n < 8 {
        // (NumPy starts from -0.0, so a sum of -0.0 stays -0.0)
        a.iter().fold(-0.0, |s, v| s + v)
    } else if n <= 128 {
        let mut r = [a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]];
        let whole = n - n % 8;
        let mut i = 8;
        while i < whole {
            for (k, part) in r.iter_mut().enumerate() {
                *part += a[i + k];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        for v in &a[whole..] {
            res += v;
        }
        res
    } else {
        let mut half = n / 2;
        half -= half % 8;
        pairwise_sum(&a[..half]) + pairwise_sum(&a[half..])
    }
}

/// np.mean of a contiguous array (NaN for an empty one, as NumPy's mean of nothing).
pub(crate) fn mean(a: &[f64]) -> f64 {
    pairwise_sum(a) / a.len() as f64
}

/// np.std(rows, axis=0): each column's standard deviation over the rows (ddof 0).
pub(crate) fn std_down(rows: &[Vec<f64>]) -> Vec<f64> {
    let n = rows.len() as f64;
    let width = rows.first().map_or(0, Vec::len);
    (0..width)
        .map(|j| {
            let mean = rows.iter().fold(0.0, |s, r| s + r[j]) / n;
            let squares = rows.iter().fold(0.0, |s, r| {
                let x = r[j] - mean;
                s + x * x
            });
            (squares / n).sqrt()
        })
        .collect()
}

/// A moving average over 2n + 1 points, the ends held (np.convolve(np.pad(y, n, mode="edge"), np.ones(2n + 1) /
/// (2n + 1), mode="valid")).
pub(crate) fn moving_average(y: &[f64], n: usize) -> Vec<f64> {
    let (Some(&first), Some(&last)) = (y.first(), y.last()) else {
        return Vec::new();
    };
    let w = 1.0 / (2 * n + 1) as f64;
    let padded: Vec<f64> =
        std::iter::repeat_n(first, n).chain(y.iter().copied()).chain(std::iter::repeat_n(last, n)).collect();
    padded.windows(2 * n + 1).map(|win| win.iter().fold(0.0, |s, v| s + v * w)).collect()
}
