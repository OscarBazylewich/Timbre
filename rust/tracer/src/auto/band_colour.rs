//! The colour of the measurement (trace_auto.measurement_colour): the hue with a strong colour in the most pixels of
//! the grid, when that is on half of its columns or more. Strong first; then, for a hue away from the background's,
//! paler limits (a JPEG's thin line), then the palest with a tint away from the background's tint, then auto_read's
//! own paler limit for one of its later reads.

use super::band::Plot;
use super::band_np::py_range;
use super::ndimage::{median_f64, percentile_f32};
use crate::core_axes::INK;
use crate::picture::Rgb;
use crate::trace::hue_bin;

/// A pixel has a strong colour when its channels differ by this much or more.
pub const STRONG_COLOUR: i64 = 50;
/// Then these limits, for a hue that is not the background's or one beside it (a white or gray background counts as
/// red there: a pale red or orange curve on it is not found): a JPEG's thin line (600 px, JPEG 50: a green curve had
/// 50 on 42 % of the columns, 36 on 83 %). Not for the background's hue: the dB grid lines of a cream background have
/// 36 on all columns. (A picture with a target line alone has another hue at 36 on 8 % of the columns at most, its
/// logo; at 30 on 80 %, 1396 px, JPEG 85.)
pub const PALE_COLOUR: [i64; 2] = [42, 36];
/// Then this limit for such a hue, in the pixels whose tint (the pixel less its own mean) is PALE_TINT levels or more
/// from the background's tint (a single pale curve, 500 to 600 px, JPEG 30 to 70: on 55 to 85 % of the columns; a
/// picture with a target line alone, 500 to 2234 px, JPEG 50 to 85: its JPEG marks are 26 levels from the
/// background's tint at most, on no column in 100).
pub const PALE_LAST: i64 = 24;
pub const PALE_TINT: f64 = 25.0;
/// auto_read's limit and tint for its read again of a picture read as a target line alone with a second line
/// (trace_single fails): a curve that a small JPEG made paler than PALE_LAST (600 px, JPEG 30, a green curve: read
/// with 18, 18; as the last limit of every picture's first read, the grid's lines were a measurement. A second step of
/// 14, 14 read one more picture 0.9 dB off, 500 px, JPEG 30: not kept).
pub const PALE_AGAIN: [(i64, f64); 1] = [(18, 18.0)];

/// The measurement's colour: its median (of the pixels of its hue that are furthest from the background, the top
/// 40 %), its share of the grid's columns, its hue (0 to 11) and `second`, the share of the columns of the strongest
/// other hue far from it (one more measurement).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurement {
    pub colour: [f64; 3],
    pub share: f64,
    pub hue: usize,
    pub second: f64,
}

/// The colour of the measurement in the grid of `plot` (its columns and rows cut to whole pixels as Python's int()
/// does): `bg` the colour inside the grid, `d` each pixel's distance from it (find_plot's, the picture's width a row),
/// `pale` auto_read's paler limit and tint for one of its later reads. None when no hue is on half of the grid's
/// columns.
pub fn measurement_colour(
    rgb: &Rgb,
    plot: &Plot,
    bg: [f64; 3],
    d: &[f32],
    pale: Option<(i64, f64)>,
) -> Option<Measurement> {
    let (x0, x1) = (plot.x0 as i64 + 2, plot.x1 as i64 - 1);
    let (y0, y1) = (plot.y0 as i64 + 2, plot.y1 as i64 - 1);
    if x1 - x0 < 8 || y1 - y0 < 8 {
        return None;
    }
    let (cols, rows) = (py_range(x0, x1, rgb.width), py_range(y0, y1, rgb.height));
    let (pw, ph) = (cols.len(), rows.len());
    let wide = (x1 - x0) as f64;
    let bg32 = bg.map(|v| v as f32);
    let bg_mean = ((0f32 + bg32[0]) + bg32[1] + bg32[2]) / 3.0;
    let bg_tint = bg32.map(|v| f64::from(v - bg_mean));
    let bg_hue = hue_bin(bg.map(|v| v as u8)) as usize;
    // each pixel's chroma, hue, distance from the background and tint away from the background's tint
    let n = pw * ph;
    let (mut chroma, mut hb, mut dist, mut tint) = (vec![0i64; n], vec![0usize; n], vec![0f32; n], vec![0f64; n]);
    for (r, y) in rows.clone().enumerate() {
        for (c, x) in cols.clone().enumerate() {
            let p = rgb.at(x, y);
            let i = r * pw + c;
            let (hi, lo) = (*p.iter().max().unwrap_or(&0), *p.iter().min().unwrap_or(&0));
            chroma[i] = i64::from(hi) - i64::from(lo);
            hb[i] = hue_bin(p) as usize;
            dist[i] = d[y * rgb.width + x];
            let mean = (f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2])) / 3.0;
            let t: f64 = (0..3).map(|k| (f64::from(p[k]) - mean - bg_tint[k]).powi(2)).sum();
            tint[i] = t.sqrt();
        }
    }
    let mut stages: Vec<(i64, bool, f64)> = vec![(STRONG_COLOUR, false, 0.0)];
    stages.extend(PALE_COLOUR.iter().map(|&v| (v, true, 0.0)));
    stages.push((PALE_LAST, true, PALE_TINT));
    stages.extend(pale.map(|(v, t)| (v, true, t)));
    let near_hue = |k: usize, h: usize| k == h || k == (h + 1) % 12 || k == (h + 11) % 12;
    let columns_with = |m: &dyn Fn(usize) -> bool| (0..pw).filter(|&c| (0..ph).any(|r| m(r * pw + c))).count();
    for (least, others, apart) in stages {
        let strong: Vec<bool> =
            (0..n).map(|i| chroma[i] >= least && dist[i] >= INK as f32 && tint[i] >= apart).collect();
        let mut every = [0i64; 12];
        for i in (0..n).filter(|&i| strong[i]) {
            every[hb[i]] += 1;
        }
        let mut own = every;
        if others {
            for k in [bg_hue + 11, bg_hue, bg_hue + 1] {
                own[k % 12] = -1;
            }
        }
        // (the first hue with the most, as NumPy's argmax)
        let h = (0..12).fold(0, |best, k| if own[k] > own[best] { k } else { best });
        // (a hue with the two beside it: two near colours, and a JPEG moves a thin line's hue across a bin's edge)
        let m = |i: usize| strong[i] && near_hue(hb[i], h);
        let share = columns_with(&m) as f64 / wide;
        if strong.iter().filter(|&&s| s).count() < 20 || share < 0.5 {
            continue;
        }
        // a second measurement: the strongest hue that shares no bin with the first hue's group, and its own group
        let far = |k: usize| ((k + 12 - h) % 12).min((h + 12 - k) % 12);
        let rest: Vec<usize> = (0..12).filter(|&k| far(k) >= 3).collect();
        // (the first of the most, as Python's max; also a hue of the background's: a second measurement can have it)
        let h2 = rest.iter().copied().fold(rest[0], |best, k| if every[k] > every[best] { k } else { best });
        let group: Vec<usize> = [(h2 + 11) % 12, h2, (h2 + 1) % 12].into_iter().filter(|&k| far(k) >= 2).collect();
        let second = columns_with(&|i: usize| strong[i] && group.contains(&hb[i])) as f64 / wide;
        // the colour: the median of the pixels of the hue's group that are furthest from the background
        let picked: Vec<usize> = (0..n).filter(|&i| m(i)).collect();
        let mut dd: Vec<f32> = picked.iter().map(|&i| dist[i]).collect();
        let cut = percentile_f32(&mut dd, 60.0);
        let far_pixels: Vec<[u8; 3]> = picked
            .iter()
            .filter(|&&i| dist[i] >= cut)
            .map(|&i| rgb.at(cols.start + i % pw, rows.start + i / pw))
            .collect();
        let colour = [0, 1, 2].map(|k| {
            let mut v: Vec<f64> = far_pixels.iter().map(|p| f64::from(p[k])).collect();
            median_f64(&mut v)
        });
        return Some(Measurement { colour, share, hue: h, second });
    }
    None
}
