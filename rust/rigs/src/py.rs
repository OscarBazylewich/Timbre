//! The rules of Python (3.14, which 1.7.17 ran on) and NumPy that rigs depends on, so a name, a path or a curve gives
//! here what it gave there:
//! - its regular expressions' classes, \s and \w, and ntpath's splitting of Windows paths (basename, dirname,
//!   normpath, splitext): base's (words and ntpath), here under rigs' names;
//! - NumPy's interp and its sum of an array (pairwise, in 8 running sums);
//! - format(x, ".3f"), round(x) of a float, and the text json.dumps writes for a key that isn't a text.

#[cfg(test)]
use base::ntpath::splitroot;
pub(crate) use base::ntpath::{basename, dirname, normpath};
use base::pyjson::Value;
pub(crate) use base::words::{SPACE_CLASS as SPACE, WORD_CLASS as WORD};

/// os.path.splitext(p)[0]: the name without its extension.
pub(crate) fn splitext_root(p: &str) -> &str {
    base::ntpath::splitext(p).0
}

/// numpy.interp(x, xp, fp): fp's value at x on the straight lines between the points (xp rising); the first value
/// left of the first point, the last right of the last; NaN at NaN. As NumPy works it out (its slope, and the other
/// end tried when that gives NaN), so the numbers are the same to the last bit. Points beyond the shorter of xp and
/// fp are left out (NumPy refused arrays of two lengths).
pub(crate) fn interp(x: f64, xp: &[f64], fp: &[f64]) -> f64 {
    let n = xp.len().min(fp.len());
    if n == 0 || x.is_nan() {
        return f64::NAN;
    }
    if x > xp[n - 1] {
        return fp[n - 1];
    }
    if x < xp[0] {
        return fp[0];
    }
    // (the last point at or below x)
    let j = xp[..n].partition_point(|&v| v <= x) - 1;
    if j == n - 1 || xp[j] == x {
        return fp[j];
    }
    let slope = (fp[j + 1] - fp[j]) / (xp[j + 1] - xp[j]);
    let mut y = slope * (x - xp[j]) + fp[j];
    if y.is_nan() {
        y = slope * (x - xp[j + 1]) + fp[j + 1];
        if y.is_nan() && fp[j] == fp[j + 1] {
            y = fp[j];
        }
    }
    y
}

/// NumPy's sum of a 1-D array of floats: under 8 values one after the other; up to 128 in 8 running sums joined in
/// pairs, the rest one by one; more in two halves (a multiple of 8 in the first), each summed so.
pub(crate) fn np_sum(a: &[f64]) -> f64 {
    let n = a.len();
    if n < 8 {
        return a.iter().fold(-0.0, |sum, x| sum + x);
    }
    if n <= 128 {
        let mut r = [0.0; 8];
        r.copy_from_slice(&a[..8]);
        let mut i = 8;
        while i < n - n % 8 {
            for (k, rk) in r.iter_mut().enumerate() {
                *rk += a[i + k];
            }
            i += 8;
        }
        let mut sum = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        for x in &a[i..] {
            sum += x;
        }
        return sum;
    }
    let mut half = n / 2;
    half -= half % 8;
    np_sum(&a[..half]) + np_sum(&a[half..])
}

/// format(x, ".3f"): three decimals, the decimal nearest the number's exact value (a tie to the even digit); "nan",
/// "inf" and "-inf" as Python writes them.
pub(crate) fn fixed3(x: f64) -> String {
    if x.is_nan() { "nan".to_owned() } else { format!("{x:.3}") }
}

/// round(x) of a number, as Python's whole number: a float's half to the even one (93.5 is 94, 92.5 is 92); 0 for
/// what isn't a number (1.7.17 stopped with an error there).
pub(crate) fn round_whole(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::BigInt(t) => t.clone(),
        Value::Bool(b) => i64::from(*b).to_string(),
        Value::Float(x) if x.is_finite() => {
            let r = x.round_ties_even();
            if r == 0.0 { "0".to_owned() } else { format!("{r:.0}") }
        }
        _ => "0".to_owned(),
    }
}

/// x * 100 as Python multiplies a value by an integer: an int stays an int; a float is a float.
pub(crate) fn times_100(v: &Value) -> Value {
    match v {
        Value::Int(i) => i.checked_mul(100).map_or(Value::Float(*i as f64 * 100.0), Value::Int),
        Value::Bool(b) => Value::Int(i64::from(*b) * 100),
        Value::Float(x) => Value::Float(x * 100.0),
        other => other.clone(),
    }
}

/// The text json.dumps writes for a dictionary's key: a text as it is; None, True and False as null, true and
/// false; a number as Python writes it.
pub(crate) fn json_key(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        Value::Null => "null".to_owned(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_owned(),
        other => eqset::py::str_of(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_split_as_ntpath_splits_them() {
        assert_eq!(splitroot("C:\\x\\y"), ("C:", "\\", "x\\y"));
        assert_eq!(splitroot("C:x"), ("C:", "", "x"));
        assert_eq!(splitroot("\\\\server\\share\\x"), ("\\\\server\\share", "\\", "x"));
        assert_eq!(splitroot("\\\\server"), ("\\\\server", "", ""));
        assert_eq!(splitroot("\\x"), ("", "\\", "x"));
        assert_eq!(basename("C:x.txt"), "x.txt");
        assert_eq!(basename("C:\\a\\b.txt"), "b.txt");
        assert_eq!(basename("a/b/"), "");
        assert_eq!(dirname("C:\\a\\\\b.txt"), "C:\\a");
        assert_eq!(dirname("C:\\b.txt"), "C:\\");
        assert_eq!(dirname("b.txt"), "");
        assert_eq!(normpath("C:/a/./b/../c/"), "C:\\a\\c");
        assert_eq!(normpath("\\..\\a"), "\\a");
        assert_eq!(normpath("../a"), "..\\a");
        assert_eq!(normpath(""), ".");
        assert_eq!(splitext_root("a.b.txt"), "a.b");
        assert_eq!(splitext_root(".txt"), ".txt");
        assert_eq!(splitext_root("..dots.txt"), "..dots");
        assert_eq!(splitext_root("dir.x\\name"), "dir.x\\name");
    }

    #[test]
    fn numpy_s_interp_and_sum() {
        let (xp, fp) = ([1.0, 2.0, 2.0, 3.0], [10.0, 20.0, 30.0, 40.0]);
        assert_eq!(interp(0.0, &xp, &fp), 10.0);
        assert_eq!(interp(2.0, &xp, &fp), 30.0);
        assert_eq!(interp(2.5, &xp, &fp), 35.0);
        assert_eq!(interp(1.5, &xp, &fp), 15.0);
        assert_eq!(interp(9.0, &xp, &fp), 40.0);
        assert!(interp(f64::NAN, &xp, &fp).is_nan());
        assert_eq!(interp(f64::INFINITY, &[1.0, f64::INFINITY], &[1.0, 2.0]), 2.0);
        // (at a point itself its value, though the line to the next is infinitely steep)
        assert_eq!(interp(1.0, &[1.0, 2.0], &[1.0, f64::INFINITY]), 1.0);
        assert_eq!(np_sum(&[1.0; 200]), 200.0);
        assert_eq!(np_sum(&[]).to_bits(), (-0.0f64).to_bits());
        assert_eq!(fixed3(0.0625), "0.062");
        assert_eq!(fixed3(-0.0), "-0.000");
        assert_eq!(fixed3(f64::NEG_INFINITY), "-inf");
        assert_eq!(round_whole(&Value::Float(92.5)), "92");
        // (Python: round(0.925 * 100) is 92 and round(0.935 * 100) is 94: each product is a half exactly)
        assert_eq!(round_whole(&times_100(&Value::Float(0.925))), "92");
        assert_eq!(round_whole(&times_100(&Value::Float(0.935))), "94");
        assert_eq!(round_whole(&Value::Float(-0.4)), "0");
    }
}
