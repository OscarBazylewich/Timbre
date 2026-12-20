//! NumPy's arithmetic where a fit's numbers depend on it (NumPy 2.5.3 on Windows, which the Python app runs on), so
//! the port works each value out as Python does:
//! - a power of one number is the C library's pow, also for the exponents 0.5 and 2 (Rust's compiler puts sqrt and
//!   x·x there, which differ from pow in the last bit about once in 2,000: measured 2026-12-20); a power of a whole
//!   array by 0.5 or 2 is NumPy's own shortcut to sqrt and x·x, so plain Rust matches those;
//! - sums are pairwise, 8 at a time (np.sum, np.mean);
//! - sign is np.sign.
//!
//! exp, log, log10, log2, sin, cos and pow of Rust and NumPy agreed bit for bit on 225,000 values (2026-12-20). What
//! BLAS and LAPACK add up (dot products, matrix products, the SVD) runs in an order of their own that depends on the
//! CPU: `dot` adds in order, so a fit can end a little apart from Python's.

use std::hint::black_box;

/// base ** exp of one number, as Python and NumPy work it out: the C library's pow.
pub(crate) fn pow(base: f64, exp: f64) -> f64 {
    // (black_box hides the constants from the compiler, which would put sqrt, x·x or exp2 in pow's place)
    black_box(base).powf(black_box(exp))
}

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

/// np.mean of a contiguous array.
pub(crate) fn mean(a: &[f64]) -> f64 {
    pairwise_sum(a) / a.len() as f64
}

/// x.dot(y), added in order.
pub(crate) fn dot(x: &[f64], y: &[f64]) -> f64 {
    x.iter().zip(y).fold(0.0, |s, (a, b)| s + a * b)
}

/// np.linalg.norm(x).
pub(crate) fn norm(x: &[f64]) -> f64 {
    dot(x, x).sqrt()
}

/// np.linalg.norm(x, np.inf): the largest size, NaN when one is NaN.
pub(crate) fn max_abs(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |m: f64, v| if m.is_nan() || v.is_nan() { f64::NAN } else { m.max(v.abs()) })
}

/// np.sign.
pub(crate) fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else if x == 0.0 {
        0.0
    } else {
        f64::NAN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairwise_sums_add_in_numpys_order() {
        // (1e16 swallows a 1 added to it alone, so the order shows: in order the sum stays 1e16)
        let mut a = vec![1.0; 20];
        a[0] = 1e16;
        let eight = ((1e16 + 1.0 + 2.0) + (2.0 + 2.0)) + ((2.0 + 2.0) + (2.0 + 2.0));
        let numpy = eight + 1.0 + 1.0 + 1.0 + 1.0;
        assert_eq!(pairwise_sum(&a), numpy);
        assert_ne!(numpy, a.iter().fold(0.0, |s, v| s + v));
        assert_eq!(pairwise_sum(&[1.0, 2.0, 3.0]), 6.0);
        assert_eq!(pairwise_sum(&[]).to_bits(), (-0.0f64).to_bits());
        let long: Vec<f64> = (0..300).map(|i| i as f64 * 0.1).collect();
        assert_eq!(pairwise_sum(&long), pairwise_sum(&long[..144]) + pairwise_sum(&long[144..]));
    }

    unsafe extern "C" {
        /// The C library's own pow (Python's and NumPy's).
        #[link_name = "pow"]
        fn c_pow(x: f64, y: f64) -> f64;
    }

    #[test]
    fn pow_is_the_c_librarys_for_half_and_two() {
        // (among these values the C library's pow differs from sqrt and from x·x about once in 2,000, so the check
        // fails if the compiler swaps them in)
        let xs = (0..20_000).map(|i| 0.37 + i as f64 * 0.0123);
        let differs = xs.filter(|&x| {
            // SAFETY: pow reads two numbers and returns one.
            let (half, two) = unsafe { (c_pow(black_box(x), black_box(0.5)), c_pow(black_box(x), black_box(2.0))) };
            assert_eq!((pow(x, 0.5).to_bits(), pow(x, 2.0).to_bits()), (half.to_bits(), two.to_bits()), "{x}");
            half != x.sqrt() || two != x * x
        });
        assert!(differs.count() > 0, "no value where pow differs from sqrt or x·x: the check proves nothing");
    }

    #[test]
    fn sign_and_largest_size_as_numpy() {
        assert_eq!([sign(-3.0), sign(0.0), sign(2.0)], [-1.0, 0.0, 1.0]);
        assert!(sign(f64::NAN).is_nan());
        assert_eq!(max_abs(&[1.0, -3.0, 2.0]), 3.0);
        assert!(max_abs(&[1.0, f64::NAN, 2.0]).is_nan());
    }
}
