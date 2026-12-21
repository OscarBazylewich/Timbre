//! The lines in each column of the band (trace_auto's pale_lines, line_middles and average_rows): a line with little
//! of the curve's hue that joined the band, the middles of the first and the last line, and the curve itself, the
//! average of the two channels at each column.

use super::band_cuts::{Level, Lines};
use super::band_np::{Img, median_32, sum_f32};
use super::plot::runs;
use crate::core_axes::np_sum;

/// pale_lines(): a line of the band with under this share of the other line's hue, for PALE_LINE_COLS columns or
/// more, is no channel (measured, 1500 look-alikes: pieces of the target line had 0.26 to 0.31, a lighter channel 0.33
/// and more; 0.35 took a channel's part out of one picture, 2400 px, JPEG 70; single columns are a JPEG's specks).
pub const PALE_LINE: f64 = 0.32;
pub const PALE_LINE_COLS: usize = 3;

/// The rows over 0.5 of a column of the band's cover, and where they break (a gap of more than `gap` rows: the place
/// in `nz` of the last row before each).
pub(crate) fn solid_rows(col: &[f32], gap: f64) -> (Vec<usize>, Vec<usize>) {
    let nz: Vec<usize> = (0..col.len()).filter(|&y| col[y] > 0.5).collect();
    let brk: Vec<usize> = (1..nz.len()).filter(|&k| (nz[k] - nz[k - 1]) as f64 > gap).map(|k| k - 1).collect();
    (nz, brk)
}

/// The middle of rows s0..s1 of a column, weighted by the cover (NumPy's sums: the products in float64, the cover in
/// float32), from row y0 of the picture.
pub(crate) fn weighted_middle(col: &[f32], s0: usize, s1: usize, y0: f64) -> f64 {
    let s1 = s1.min(col.len());
    let w = &col[s0..s1];
    let prod: Vec<f64> = w.iter().zip(s0..s1).map(|(&v, r)| f64::from(v) * r as f64).collect();
    np_sum(&prod) / f64::from(sum_f32(w)) + y0
}

/// The columns where the band (its cover `c`; `hue`: how far each pixel is from a gray) is two lines or more and the
/// first or the last line has under `least` (PALE_LINE) of the other's hue (the median of each line's solid pixels
/// over the columns of the stretch with two lines): {column: 0 or 1 (the first or the last line is the pale one)}. A
/// JPEG gives the gray target line the curve's hue where the curve is near it, and that part of it joins the curve's
/// piece where the curve crosses it (600 px, JPEG 50: the target line under a narrow peak was a second line of the
/// band for 6 columns, and the peak was 1.3 dB lower at 4 points with all checks passed).
pub fn pale_lines(c: &Img, hue: &Img, nruns: &[usize], least: f64) -> Level {
    let mut out = Level::new();
    for (a, b) in runs(&nruns.iter().map(|&r| r >= 2).collect::<Vec<_>>()) {
        if b - a < PALE_LINE_COLS {
            continue;
        }
        let (mut h0, mut h1): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
        for x in a..b {
            let (nz, brk) = solid_rows(&c.column(x), 1.0);
            let (Some(&first), Some(&last)) = (brk.first(), brk.last()) else { continue };
            h0.extend(nz[..=first].iter().map(|&y| hue.at(x, y)));
            h1.extend(nz[last + 1..].iter().map(|&y| hue.at(x, y)));
        }
        if h0.is_empty() || h1.is_empty() {
            continue;
        }
        let m = (f64::from(median_32(&h0)), f64::from(median_32(&h1)));
        let (lo, hi) = if m.1 < m.0 { (m.1, m.0) } else { (m.0, m.1) };
        if lo < least * hi {
            for x in a..b {
                out.insert(x, usize::from(m.1 < m.0));
            }
        }
    }
    out
}

/// The middles of the first and the last line in each column (line_middles), with the breaks of 1.5 line widths or
/// less between runs of rows closed (a JPEG breaks a steep line into pieces; the middle of the first piece only was 19
/// rows off, 2234 px, JPEG 85), with their soft edges; the count of lines; and `steep`: the first or the last line more
/// than 2 line widths high and moving, two lines for 3 columns side by side or more, and neither line one of 1.5 line
/// widths or less on a dB grid row (`grid_rows`, the picture's rows). NaN, 0 and no where the column has no band.
#[derive(Clone, Debug, PartialEq)]
pub struct Middles {
    pub m1: Vec<f64>,
    pub m2: Vec<f64>,
    pub count: Vec<usize>,
    pub steep: Vec<bool>,
}

/// line_middles of the band's cover `c` (rows from y0 of the picture).
pub fn line_middles(c: &Img, lw: f64, y0: f64, grid_rows: &[f64]) -> Middles {
    let n = c.w;
    let (mut m1, mut m2) = (vec![f64::NAN; n], vec![f64::NAN; n]);
    let (mut count, mut steep) = (vec![0usize; n], vec![false; n]);
    let mut high = [vec![0f64; n], vec![0f64; n]];
    let mut on_row = vec![false; n];
    for x in 0..n {
        let col = c.column(x);
        let (nz, brk) = solid_rows(&col, 1.0 + 1.5 * lw);
        if nz.is_empty() {
            continue;
        }
        count[x] = brk.len() + 1;
        let ends = match (brk.first(), brk.last()) {
            (Some(&f), Some(&l)) => [(nz[0], nz[f]), (nz[l + 1], nz[nz.len() - 1])],
            _ => [(nz[0], nz[nz.len() - 1]), (nz[0], nz[nz.len() - 1])],
        };
        for (k, &(a, b)) in ends.iter().enumerate() {
            let (mut s0, mut s1) = (a.saturating_sub(2), b + 3);
            if let (Some(&f), Some(&l)) = (brk.first(), brk.last()) {
                // (the soft edges up to the other line only)
                if k == 0 {
                    s1 = s1.min(nz[f + 1]);
                } else {
                    s0 = s0.max(nz[l] + 1);
                }
            }
            let m = weighted_middle(&col, s0, s1, y0);
            if k == 0 {
                m1[x] = m;
            } else {
                m2[x] = m;
            }
            high[k][x] = (b - a + 1) as f64;
            // (a level line on a dB grid row: maybe the grid line itself, in a JPEG)
            if (b - a + 1) as f64 <= 1.5 * lw && grid_rows.iter().any(|r| (m - r).abs() <= lw) {
                on_row[x] = true;
            }
        }
    }
    // a steep line: more than 2 line widths high, and its middle moves (from the column before to the one after) by
    // 0.12 of its height less a line width, and 1 row, or more (a letter's stem is high but does not move); and two
    // lines in 3 columns side by side or more. (The legend's words in the band, run.py's group B, 600 look-alikes: 53
    // with ok=True above 0.5 dB with each two lines' middle, 42 with the band's edges only, 35 with this rule)
    for (k, m) in [&m1, &m2].into_iter().enumerate() {
        for x in 0..n {
            let mv = if x >= 1 && x + 1 < n { (m[x + 1] - m[x - 1]).abs() / 2.0 } else { 0.0 };
            let mv = if mv.is_nan() { 0.0 } else { mv };
            steep[x] |= high[k][x] > 2.0 * lw && mv >= 1f64.max(0.12 * (high[k][x] - lw));
        }
    }
    // (two lines for 3 columns side by side or more: a piece of a word is a line for 1 or 2)
    let mut near = vec![false; n];
    for (a, b) in runs(&count.iter().map(|&k| k >= 2).collect::<Vec<_>>()) {
        for v in &mut near[a..b] {
            *v = b - a >= 3;
        }
    }
    for x in 0..n {
        steep[x] = steep[x] && !on_row[x] && near[x];
    }
    Middles { m1, m2, count, steep }
}

/// The curve (the average of the two channels) at each column, in rows: where the band is two lines or more and one
/// of them is steep (`steep`: line_middles'; None: all columns), the middle of the first and the last line (c1, c2: a
/// steep line's rows in a column reach far up and down from where the line is, so the band's edge is not a good place
/// for it); else the middle of the band's edges (where both lines are level, the middles of the lines can be worse: a
/// dB grid line in the band, 700 px, JPEG 40, 2.77 to 2.87 dB at 19.6 kHz); where it is one line more than 3 line
/// widths high (two lines that cross at a steep part) for a short part (6 columns or 2 line widths, the more of the
/// two, or fewer, with two lines on both sides, their slopes 2 line widths or more apart on one side), a straight line
/// between the two sides (the middle of the edges there was 0.6 dB off the true average on the look-alike of a real
/// picture, 1396 px); with two lines on one side only, NaN (0.75 dB off next to a part that the text rule left out).
/// NaN where there is no band.
pub fn average_rows(l: &Lines, lw: f64, steep: Option<&[bool]>) -> Vec<f64> {
    let (top, bot, nruns, c1, c2) = (l.top, l.bot, l.runs, l.c1, l.c2);
    let n = top.len();
    let mut out: Vec<f64> =
        (0..n)
            .map(|x| {
                if nruns[x] >= 2 && steep.is_none_or(|s| s[x]) {
                    (c1[x] + c2[x]) / 2.0
                } else {
                    (top[x] + bot[x]) / 2.0
                }
            })
            .collect();
    // the two lines' slopes from column j to k differ by 2 line widths or more (they cross)
    let apart = |j: i64, k: i64| {
        0 <= j.min(k) && (j.max(k) as usize) < n && {
            let (j, k) = (j as usize, k as usize);
            nruns[j] >= 2 && nruns[k] >= 2 && ((c1[k] - c1[j]) - (c2[k] - c2[j])).abs() >= 2.0 * lw
        }
    };
    let one: Vec<bool> = (0..n).map(|x| nruns[x] == 1 && top[x].is_finite()).collect();
    for (a, b) in runs(&one) {
        let highest = (a..b)
            .map(|x| bot[x] - top[x])
            .fold(f64::NEG_INFINITY, |m, v| if m.is_nan() || v.is_nan() { f64::NAN } else { m.max(v) });
        let (ai, bi) = (a as i64, b as i64);
        if (b - a) as f64 > 6f64.max(2.0 * lw) || highest <= 3.0 * lw || !(apart(ai - 2, ai - 1) || apart(bi, bi + 1)) {
            continue;
        }
        if 0 < a && b < n && nruns[a - 1] >= 2 && nruns[b] >= 2 {
            let (from, to) = (out[a - 1], out[b]);
            for (k, x) in (a..b).enumerate() {
                out[x] = from + (to - from) * (k + 1) as f64 / (b - a + 1) as f64;
            }
        } else {
            for v in &mut out[a..b] {
                *v = f64::NAN;
            }
        }
    }
    out
}
