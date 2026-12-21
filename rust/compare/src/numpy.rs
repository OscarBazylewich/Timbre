//! NumPy's arithmetic where the ranking's numbers depend on it, so each value comes out as Python worked it out:
//! np.mean of one curve's values adds them pairwise, 8 at a time (np.sum's order); np.mean and np.median across
//! curves (axis 0) work column by column, adding the rows one after the other.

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

/// np.mean of a contiguous array (NaN for none).
pub(crate) fn mean(a: &[f64]) -> f64 {
    pairwise_sum(a) / a.len() as f64
}

/// np.mean(rows, axis=0): each column's values added row after row, then divided by the number of rows.
pub(crate) fn mean_rows(rows: &[&[f64]]) -> Vec<f64> {
    let Some(first) = rows.first() else { return Vec::new() };
    let mut out = first.to_vec();
    for row in &rows[1..] {
        for (o, v) in out.iter_mut().zip(row.iter()) {
            *o += v;
        }
    }
    let n = rows.len() as f64;
    out.iter().map(|v| v / n).collect()
}

/// np.median(rows, axis=0): each column's middle value, or the mean of its two middle ones; NaN in a column that has
/// one.
pub(crate) fn median_rows(rows: &[&[f64]]) -> Vec<f64> {
    let width = rows.iter().map(|r| r.len()).min().unwrap_or(0);
    let mut column = Vec::with_capacity(rows.len());
    (0..width)
        .map(|j| {
            column.clear();
            column.extend(rows.iter().map(|r| r[j]));
            if column.iter().any(|v| v.is_nan()) {
                return f64::NAN;
            }
            column.sort_by(f64::total_cmp);
            let n = column.len();
            if n % 2 == 1 { column[n / 2] } else { (column[n / 2 - 1] + column[n / 2]) / 2.0 }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_and_middles_as_numpy_has_them() {
        let a: Vec<f64> = (0..300).map(|i| f64::from(i) * 0.1).collect();
        // (pairwise: the halves of 144 and 156, each in 8 running sums; equal to the plain sum on these values)
        assert!((pairwise_sum(&a) - 4485.0).abs() < 1e-9);
        assert_eq!(mean(&[1.0, 2.0, 3.0]), 2.0);
        assert_eq!(mean_rows(&[&[1.0, 2.0], &[3.0, 6.0]]), vec![2.0, 4.0]);
        assert_eq!(median_rows(&[&[1.0, 9.0], &[3.0, 2.0], &[2.0, 5.0]]), vec![2.0, 5.0]);
        assert_eq!(median_rows(&[&[1.0], &[4.0]]), vec![2.5]);
        assert!(median_rows(&[&[1.0], &[f64::NAN], &[0.0]])[0].is_nan());
    }
}
