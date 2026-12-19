//! The loudness (phon) levelling: the offset that gives a curve a set total loudness, from the ISO 226 equal-
//! loudness parameters and a free-field correction (BEHAVIOUR.md section 8). The app itself always levels by the
//! four octaves around 500 Hz; this mode is for settings that ask for it ("dB").

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::grid::grid;
use crate::loudness_tables::{FREE_FIELD_2003, FREE_FIELD_2023, ISO_2003, ISO_2023};

/// The tables, for checking them against the engine they were copied from.
pub mod tables {
    pub use crate::loudness_tables::{FREE_FIELD_2003, FREE_FIELD_2023, ISO_2003, ISO_2023};
}

/// Which ISO 226 version the loudness is worked out with. Read from settings, any name but "ISO 226:2003" means
/// the 2023 version (as the app reads it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum LoudnessTable {
    #[default]
    #[serde(rename = "ISO 226:2023")]
    Iso2023,
    #[serde(rename = "ISO 226:2003")]
    Iso2003,
}

impl<'de> Deserialize<'de> for LoudnessTable {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        Ok(if name == "ISO 226:2003" { LoudnessTable::Iso2003 } else { LoudnessTable::Iso2023 })
    }
}

/// What one grid frequency adds to the loudness: its exponent a, the threshold term k, its weight c (shared out
/// over the grid) and the free-field correction there.
struct Point {
    a: f64,
    k: f64,
    c: f64,
    free_field: f64,
}

/// The most Newton steps tried; a curve that hasn't settled by then has no loudness level (NaN).
const MOST_STEPS: usize = 1000;

fn points_for(freqs: &[f64], table: LoudnessTable) -> Vec<Point> {
    let (iso, ff) = match table {
        LoudnessTable::Iso2023 => (&ISO_2023, &FREE_FIELD_2023[..]),
        LoudnessTable::Iso2003 => (&ISO_2003, &FREE_FIELD_2003[..]),
    };
    let [hz, a_f, l_u, t_f] = iso;
    let n = freqs.len() as f64;
    // the parameter table's cursor moves on by one row whenever a frequency reaches that row's frequency
    let mut row = 0usize;
    freqs
        .iter()
        .map(|&f| {
            if row < hz.len() && f >= hz[row] {
                row += 1;
            }
            let (lo, hi) = (row.saturating_sub(1), row.min(hz.len() - 1));
            let at = |col: &[f64]| {
                if lo == hi {
                    col[lo]
                } else {
                    let (x0, x1) = (hz[lo].ln(), hz[hi].ln());
                    let part = (f.ln() - x0) / (x1 - x0);
                    col[lo] + part * (col[hi] - col[lo])
                }
            };
            let a = at(a_f);
            let m = a * (4f64.log10() - 10.0 + at(l_u) / 10.0);
            let k = 0.005076 / 10f64.powf(m) - 10f64.powf(a * at(t_f) / 10.0);
            let c = 10f64.powf(9.4 + 4.0 * m) / n;
            // the correction table has one value per 1/48 octave from 19.4806 Hz
            let step = (0.5 + 48.0 * (f / 19.4806).log2()).floor();
            let idx = if step.is_nan() { 0 } else { step.clamp(0.0, (ff.len() - 1) as f64) as usize };
            Point { a, k, c, free_field: ff[idx] }
        })
        .collect()
}

fn grid_points(table: LoudnessTable) -> &'static [Point] {
    static P2023: OnceLock<Vec<Point>> = OnceLock::new();
    static P2003: OnceLock<Vec<Point>> = OnceLock::new();
    let cell = match table {
        LoudnessTable::Iso2023 => &P2023,
        LoudnessTable::Iso2003 => &P2003,
    };
    cell.get_or_init(|| points_for(grid(), table))
}

/// The dB to add to a curve on the grid so that its total loudness is `phon` (Newton's method, stopping once a
/// step is 0.01 dB or less). NaN when it has none.
pub fn phon_offset(curve: &[f64], phon: f64, table: LoudnessTable) -> f64 {
    let points = grid_points(table);
    if curve.len() != points.len() {
        return f64::NAN;
    }
    let tenth_ln10 = std::f64::consts::LN_10 / 10.0;
    // the loudness sum at an offset, and the Newton step towards the wanted loudness
    let step_at = |offset: f64| {
        let (mut sum, mut slope) = (0.0, 0.0);
        for (p, &db) in points.iter().zip(curve) {
            let intensity = (tenth_ln10 * (db + offset - p.free_field)).exp();
            let inner = p.k + intensity.powf(p.a);
            let mut d = tenth_ln10 * intensity;
            d *= p.a * intensity.powf(p.a - 1.0);
            sum += p.c * inner.powf(4.0);
            d *= p.c * 4.0 * inner.powf(3.0);
            slope += d;
        }
        (sum.ln() - phon * tenth_ln10) * (sum / slope)
    };
    let mut offset = 0.0;
    for _ in 0..MOST_STEPS {
        let dx = step_at(offset);
        offset -= dx;
        // (NaN must count as not greater: a step that is no number ends the search, with the offset NaN by then)
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        if !(dx.abs() > 0.01) {
            return offset;
        }
    }
    f64::NAN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_louder_curve_needs_less_offset() {
        let quiet = vec![60.0; grid().len()];
        let loud = vec![80.0; grid().len()];
        let (q, l) =
            (phon_offset(&quiet, 60.0, LoudnessTable::Iso2023), phon_offset(&loud, 60.0, LoudnessTable::Iso2023));
        assert!(q.is_finite() && l.is_finite() && (q - l - 20.0).abs() < 0.05, "{q} {l}");
    }

    #[test]
    fn nonsense_settles_to_nan_not_a_hang() {
        let nan = vec![f64::NAN; grid().len()];
        assert!(phon_offset(&nan, 60.0, LoudnessTable::Iso2003).is_nan());
        assert!(phon_offset(&[1.0, 2.0], 60.0, LoudnessTable::Iso2023).is_nan());
        let _ = phon_offset(&vec![1e308; grid().len()], f64::INFINITY, LoudnessTable::Iso2023);
    }
}
