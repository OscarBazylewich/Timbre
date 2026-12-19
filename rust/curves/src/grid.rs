//! The frequency grid every curve is read onto, and reading a file's rows onto it: BEHAVIOUR.md section 4.

use std::sync::OnceLock;

/// The grid: 20 Hz, then each point the last times 2^(1/48), until one reaches 20 kHz (480 points).
pub fn grid() -> &'static [f64] {
    static GRID: OnceLock<Vec<f64>> = OnceLock::new();
    GRID.get_or_init(|| {
        let step = 2f64.powf(1.0 / 48.0);
        let mut f = vec![20.0];
        while *f.last().unwrap() < 20000.0 {
            let next = f.last().unwrap() * step;
            f.push(next);
        }
        f
    })
}

/// The first grid point above `hz`, looked for among all points but the last (the last point when none is).
pub fn index_above(hz: f64) -> usize {
    let g = grid();
    let search = &g[..g.len() - 1];
    // (a NaN is above nothing: the search then ends at the last point, as an ordered search does; so NaN must count as
    // not greater, which only the negated comparison says)
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    let not_above = |&f: &f64| !(f > hz);
    search.partition_point(not_above)
}

/// A file's rows read onto `freqs` with a cursor that only moves forward (rows in file order). None: no rows.
pub fn resample(freqs: &[f64], rows: &[(f64, f64)]) -> Option<Vec<f64>> {
    let last = rows.len().checked_sub(1)?;
    let mut at = 0;
    let out = freqs
        .iter()
        .map(|&f| loop {
            if at >= last {
                break rows[last].1;
            }
            let ((f0, v0), (f1, v1)) = (rows[at], rows[at + 1]);
            if at == 0 && f < f0 {
                break v0;
            }
            if f >= f0 && f < f1 {
                break v0 + (v1 - v0) * (f - f0) / (f1 - f0);
            }
            at += 1;
        })
        .collect();
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_has_480_points_to_just_above_20_khz() {
        let g = grid();
        assert_eq!(g.len(), 480);
        assert_eq!(g[0], 20.0);
        assert!(g[478] < 20000.0 && g[479] >= 20000.0);
    }

    #[test]
    fn resampling_holds_the_ends_and_draws_lines_between() {
        let r = resample(&[10.0, 20.0, 25.0, 40.0], &[(20.0, 1.0), (30.0, 3.0)]).unwrap();
        assert_eq!(r, vec![1.0, 1.0, 2.0, 3.0]);
        assert_eq!(resample(&[1.0, 2.0], &[(5.0, 7.0)]).unwrap(), vec![7.0, 7.0]);
        assert!(resample(&[1.0], &[]).is_none());
    }
}
