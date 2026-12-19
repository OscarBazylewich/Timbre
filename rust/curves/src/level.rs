//! Averaging curves as sound pressure, and finding the offset that brings a curve to 60 dB: BEHAVIOUR.md section 8.

use crate::grid::index_above;
use crate::loudness::phon_offset;
use crate::number::{max_or_nan, mean_of_numbers, EPSILON};
use crate::{Leveling, Site};

fn to_pressure(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// The pressure average of the values that are numbers, in dB (not below 20 log10 of EPSILON); NaN for none.
pub fn pressure_mean_db(values: impl IntoIterator<Item = f64>) -> f64 {
    match mean_of_numbers(values.into_iter().map(to_pressure)) {
        Some(m) => 20.0 * max_or_nan(m, EPSILON).log10(),
        None => f64::NAN,
    }
}

/// The pressure average of several channels, point by point (one channel: that channel as it is). Channels of
/// different lengths are averaged over the length of the shortest.
pub fn average_channels(channels: &[Vec<f64>]) -> Vec<f64> {
    match channels {
        [] => vec![],
        [one] => one.clone(),
        _ => {
            let n = channels.iter().map(Vec::len).min().unwrap_or(0);
            (0..n).map(|i| pressure_mean_db(channels.iter().map(|c| c[i]))).collect()
        }
    }
}

/// The dB to add to a curve so that it sits at 60 dB around or at `norm_hz`, or ("dB") has the loudness `norm_db`
/// phon, from its smoothed channels (on the grid; points a shorter channel lacks are left out).
pub fn offset(smoothed: &[Vec<f64>], site: &Site) -> f64 {
    let hz = site.norm_hz;
    match site.normalization {
        Leveling::HzRange => {
            let (lo, hi) = (index_above(hz / 4.0), index_above(hz * 4.0));
            let part = |c: &Vec<f64>| c[lo.min(c.len())..(hi + 1).min(c.len())].to_vec();
            60.0 - pressure_mean_db(smoothed.iter().flat_map(part))
        }
        Leveling::Hz => {
            let i = index_above(hz);
            60.0 - pressure_mean_db(smoothed.iter().filter_map(|c| c.get(i).copied()))
        }
        Leveling::Phon => {
            let curve = if smoothed.len() == 1 { smoothed[0].clone() } else { average_channels(smoothed) };
            phon_offset(&curve, site.norm_db, site.phon_table)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_mean_of_equal_values_is_that_value() {
        assert!((pressure_mean_db([70.0, 70.0]) - 70.0).abs() < 1e-12);
        assert!(pressure_mean_db([f64::NAN]).is_nan());
        assert!((pressure_mean_db([f64::NAN, 50.0]) - 50.0).abs() < 1e-12);
    }

    #[test]
    fn a_flat_curve_is_moved_to_60_db() {
        let c = vec![vec![75.0; 480]];
        let by = |normalization| Site { normalization, ..Site::default() };
        assert!((offset(&c, &by(Leveling::HzRange)) + 15.0).abs() < 1e-12);
        assert!((offset(&c, &by(Leveling::Hz)) + 15.0).abs() < 1e-12);
    }

    #[test]
    fn channels_of_the_wrong_length_do_not_panic() {
        assert_eq!(average_channels(&[vec![1.0, 2.0], vec![1.0]]).len(), 1);
        let by = |normalization| Site { normalization, ..Site::default() };
        assert!(offset(&[vec![]], &by(Leveling::HzRange)).is_nan());
        assert!(offset(&[vec![1.0]], &by(Leveling::Hz)).is_nan());
        assert!(offset(&[], &by(Leveling::Phon)).is_nan());
    }
}
