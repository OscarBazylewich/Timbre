//! AutoEQ Studio's curves: measurement and target files read onto one frequency grid, levelled to 60 dB, averaged,
//! and the GraphicEQ text of a set of filters. BEHAVIOUR.md says what each step does; tests/fixtures holds the
//! app's own results that every step is checked against.
//!
//! Everything a page needs comes out as JSON through serde (a value that is not a finite number becomes null).

pub mod adjust;
mod char_tables;
pub mod filters;
pub mod grid;
pub mod level;
pub mod loudness;
mod loudness_tables;
pub mod number;
pub mod smooth;
pub mod text;

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

pub use adjust::TargetAdjust;
pub use filters::Filter;
pub use loudness::LoudnessTable;
pub use text::{count_points, read_curve_file, rows};

use filters::{filters_db, running_max};
use grid::{grid, resample};
use level::{average_channels, offset};
use number::to_fixed;
use smooth::{for_grid, Smoother};

/// How a curve's level is found: over the four octaves around a frequency ("Hz~", the app's), at the frequency
/// alone ("Hz"), or by its total loudness in phon ("dB").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Leveling {
    #[serde(rename = "Hz~")]
    HzRange,
    #[serde(rename = "Hz")]
    Hz,
    #[serde(rename = "dB")]
    Phon,
}

fn sixty() -> f64 {
    60.0
}

/// The curve settings as the app's settings hold them ("site"). Other keys there are left out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub scale_smoothing: f64,
    pub smooth_level: f64,
    pub normalization: Leveling,
    pub norm_hz: f64,
    /// The loudness in phon that the "dB" levelling brings a curve to.
    #[serde(default = "sixty")]
    pub norm_db: f64,
    #[serde(default)]
    pub phon_table: LoudnessTable,
    pub sample_rate: f64,
}

impl Default for Site {
    /// The app's values (only the sample rate can be changed in the app).
    fn default() -> Self {
        Site {
            scale_smoothing: 0.2,
            smooth_level: 3.0,
            normalization: Leveling::HzRange,
            norm_hz: 500.0,
            norm_db: 60.0,
            phon_table: LoudnessTable::Iso2023,
            sample_rate: 48000.0,
        }
    }
}

/// The curves a fit uses: the grid, the measurement and target in dB, each measurement file's channel, and the
/// offsets that levelled them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curves {
    pub f: Vec<f64>,
    pub meas: Vec<f64>,
    pub target: Vec<f64>,
    pub channels: Vec<Vec<f64>>,
    pub p_norm: f64,
    pub t_norm: f64,
    pub n_files: usize,
}

/// Why curves could not be made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CurveError {
    /// A file larger than text::MAX_FILE_BYTES.
    TooLarge { bytes: usize },
    /// No measurement files were given.
    NoMeasurements,
    /// A file without a single row of two numbers: `file` is its place among the measurements, or None for the
    /// target.
    NoRows { file: Option<usize> },
    /// The measurement has values that aren't finite numbers.
    InvalidMeasurement,
    /// The target has values that aren't finite numbers.
    InvalidTarget,
}

impl std::fmt::Display for CurveError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self {
            CurveError::TooLarge { bytes } => {
                return write!(
                    out,
                    "The file is larger than 20 MB ({} MB), so it isn't a curve file.",
                    bytes / 1_000_000
                )
            }
            CurveError::NoMeasurements => "No measurement files were given.",
            CurveError::NoRows { file: Some(_) } => "A measurement file has no frequency/dB pairs.",
            CurveError::NoRows { file: None } => "The target file has no frequency/dB pairs.",
            CurveError::InvalidMeasurement => {
                "Invalid measurement data. Check that the file contains valid frequency/dB pairs."
            }
            CurveError::InvalidTarget => "Invalid target data. Check that the file contains valid frequency/dB pairs.",
        };
        out.write_str(what)
    }
}

impl std::error::Error for CurveError {}

/// Each text's rows read onto the grid (an error names the first file without rows).
fn channels_of(texts: &[&str], target: bool) -> Result<Vec<Vec<f64>>, CurveError> {
    texts
        .iter()
        .enumerate()
        .map(|(i, t)| resample(grid(), &rows(t)).ok_or(CurveError::NoRows { file: (!target).then_some(i) }))
        .collect()
}

fn shifted(c: &[f64], by: f64) -> Vec<f64> {
    c.iter().map(|v| v + by).collect()
}

fn level_of(channels: &[Vec<f64>], site: &Site, smoother: &Smoother) -> f64 {
    let smoothed: Vec<Vec<f64>> = channels.iter().map(|c| smoother.apply(c)).collect();
    offset(&smoothed, site)
}

/// The measurement and target curves for a fit, from the files' texts (BEHAVIOUR.md section 9).
pub fn load_curves(
    site: &Site,
    adjust: &TargetAdjust,
    measurements: &[&str],
    target: &str,
) -> Result<Curves, CurveError> {
    let raw = channels_of(measurements, false)?;
    let t = channels_of(&[target], true)?.remove(0);
    if raw.is_empty() {
        return Err(CurveError::NoMeasurements);
    }
    let g = grid();
    let t = adjust.apply(g, &t, site.sample_rate);
    let smoother = for_grid(site.smooth_level, site.scale_smoothing);
    let p_norm = level_of(&raw, site, &smoother);
    let t_norm = level_of(std::slice::from_ref(&t), site, &smoother);
    let channels: Vec<Vec<f64>> = raw.iter().map(|c| shifted(c, p_norm)).collect();
    let meas = average_channels(&channels);
    let target = shifted(&t, t_norm);
    if meas.iter().any(|v| !v.is_finite()) {
        return Err(CurveError::InvalidMeasurement);
    }
    if target.iter().any(|v| !v.is_finite()) {
        return Err(CurveError::InvalidTarget);
    }
    Ok(Curves { f: g.to_vec(), meas, target, channels, p_norm, t_norm, n_files: raw.len() })
}

/// One device's curve for a preview: its files levelled and averaged, on the grid (values may be non-finite).
pub fn preview_curve(site: &Site, texts: &[&str]) -> Result<Vec<f64>, CurveError> {
    let raw = channels_of(texts, false)?;
    if raw.is_empty() {
        return Err(CurveError::NoMeasurements);
    }
    let smoother = for_grid(site.smooth_level, site.scale_smoothing);
    let n = level_of(&raw, site, &smoother);
    let channels: Vec<Vec<f64>> = raw.iter().map(|c| shifted(c, n)).collect();
    Ok(average_channels(&channels))
}

/// The fine frequencies a GraphicEQ's bands are averaged from: 20 x 1.0072^i up to 20 kHz.
fn graphic_fine() -> &'static [f64] {
    static FINE: OnceLock<Vec<f64>> = OnceLock::new();
    FINE.get_or_init(|| {
        let n = ((20000.0f64 / 20.0).ln() / 1.0072f64.ln()).ceil() as usize;
        (0..n).map(|i| 20.0 * 1.0072f64.powf(i as f64)).collect()
    })
}

/// A GraphicEQ's bands: floor(20 x 1.0563^i), each once, in order.
pub fn graphic_bands() -> &'static [f64] {
    static BANDS: OnceLock<Vec<f64>> = OnceLock::new();
    BANDS.get_or_init(|| {
        let n = ((20000.0f64 / 20.0).ln() / 1.0563f64.ln()).ceil() as usize;
        let mut b: Vec<f64> = (0..n).map(|i| (20.0 * 1.0563f64.powf(i as f64)).floor()).collect();
        b.sort_by(|a, c| a.total_cmp(c));
        b.dedup();
        b
    })
}

/// The filters as a GraphicEQ line for Wavelet ("GraphicEQ: 20 -1.2; 21 -1.2; ..."), BEHAVIOUR.md section 10.
pub fn graphic_eq_text(filters: &[Filter], rate: f64) -> String {
    let fine = graphic_fine();
    let fine_db = filters_db(fine, filters, rate);
    let bands = graphic_bands();
    let mut at = 0;
    let band_db: Vec<f64> = bands
        .iter()
        .enumerate()
        .map(|(j, &f)| {
            let to = if j + 1 < bands.len() { (f * bands[j + 1]).sqrt() } else { 20000.0 };
            let (mut sum, mut count) = (0.0, 0usize);
            while at < fine.len() && fine[at] < to {
                sum += fine_db[at];
                count += 1;
                at += 1;
            }
            sum / count as f64
        })
        .collect();
    let top = running_max(&band_db);
    let parts: Vec<String> =
        bands.iter().zip(&band_db).map(|(f, g)| format!("{} {}", to_fixed(*f, 0), to_fixed(g - top, 1))).collect();
    format!("GraphicEQ: {}", parts.join("; "))
}
