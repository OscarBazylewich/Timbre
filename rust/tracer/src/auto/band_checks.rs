//! The checks of the measurement's curve (read_once's part from the measurement's colour to trace_steps, and
//! trace_single's words) with their helpers: the parts out of the grid (out_parts), the sudden steps of the band's
//! height (height_steps, meet) and a part with no curve that is a straight line (straight_gap). The words are 1.7.17's.

use eqset::py::round_places;

use super::LOGT;
use super::band::{Band, Limits, Plot, band};
use super::band_colour::{Measurement, measurement_colour};
use super::band_cuts::{Lines, MAX_GAP};
use super::band_np::{percentile, polyfit, polyval};
use super::labels::{Axes, Check, Want};
use crate::core_axes::{fmt_hz, py_max, py_min, sentences};
use crate::picture::Rgb;

/// The curve must be on this much of the grid's width (with the parts out of the grid).
pub const MIN_TRACED: f64 = 0.97;
/// Of the grid's width: the curve must have values on this much of it, also where it goes out of the grid (approved
/// by the owner: real forms have 93 to 98 %, a curve to 7.6 kHz only passed before; see trace_curve).
pub const MIN_IN_GRID: f64 = 0.9;
/// trace_gaps: a part with no curve of up to GAP_STRAIGHT of the width is no gap when the picture has the curve there
/// (columns that band() left out; a part that the picture does not have stays a gap from MAX_GAP: the test of 1.2 % of
/// the curve not in the picture) and the curve goes on evenly across it (straight_gap: one parabola through GAP_SIDE
/// columns on each side, GAP_OFF dB). Measured on 1,500 look-alikes: GAP_OFF 0.25: 2 more read within 0.5 dB (7 and 13
/// columns where a channel was lost, 500 and 700 px); 0.4: 4 more; 0.6: one good picture 0.72 dB off; 1.0: 4 pictures
/// 1.38 to 2.13 dB off (a steep peak in the part). GAP_STRAIGHT 0.03: as 0.02. With no such test, MAX_GAP 0.015 or
/// 0.02: 3 and 5 pictures over 1 dB off. A straight line through the columns of each side in place of the parabola:
/// none more (the parts are where the curve bends).
pub const GAP_STRAIGHT: f64 = 0.02;
pub const GAP_SIDE: usize = 5;
pub const GAP_OFF: f64 = 0.25;
/// The difference between the two channels that 9 of 10 columns must stay under (trace_band).
pub const MAX_BAND_DB: f64 = 6.0;
/// height_steps: a short rise of the band's height, in line widths (real pictures: under 3), and in pixels: a letter
/// is higher than this, and a steep pair of thin lines (0.7 to 2.4 pixels) rises by less (on 1500 look-alikes 9 more
/// were read with none wrong; with 12, one came out 0.84 dB off).
pub const STEP_TEXT: f64 = 4.0;
pub const STEP_TEXT_PX: f64 = 8.0;
/// height_steps: a short rise of the band's height is no text when the height rises before it and falls after it by
/// STEP_HUMP of the rise's own step or more (a narrow peak of one channel); text is where the middle of the first or
/// the last line jumps LINE_JUMP line widths (and LINE_JUMP_PX pixels) in one column and is level in the next
/// LINE_LEVEL columns, also across the columns left out at a crossing (the legend's words touch a channel: the curve
/// 1.12 and 1.51 dB off for 5 to 8 points at 5 kHz, 500 px, and only the rise at 16 kHz refused those pictures).
/// Measured on 1,500 look-alikes: 9 more read within 0.5 dB, 2 that passed 0.71 and 0.85 dB off refused, none wrong;
/// LINE_JUMP 4: 14 good pictures refused; 8: both text pictures passed; STEP_HUMP with no LINE_JUMP: 2 wrong. Text as 4
/// lines for 2 to 4 columns, or 3 for 5: 27 to 102 good pictures refused.
pub const STEP_HUMP: f64 = 0.5;
pub const LINE_JUMP: f64 = 6.0;
pub const LINE_JUMP_PX: f64 = 6.0;
pub const LINE_LEVEL: usize = 3;
/// Two lines this far apart, in line widths, that become one line suddenly (height_steps).
pub const STEP_LINE: f64 = 2.5;

/// A part of the grid where the curve is out of the grid: its first column, its end column (not included), the edge
/// (-1: above the top, 1: below the bottom), and the first and the last column that touches that edge.
pub type OutPart = (usize, usize, i8, usize, usize);

/// The parts of the grid where the curve is out of the grid (above its top or below its bottom): `inside`, the
/// columns with a curve; `touch`, -1 or 1 where the band touched the grid's top or bottom edge before band()'s cuts (0
/// where not, NaN where there is no band); `clip`, the edges where the website cut the curves (band()'s). An end part
/// (from the first column to the first traced one, or from the last traced one to the end) with a column that touches
/// an edge: the curve went out there, and the columns have no value (correct: they are not "not traced"). A part with
/// no curve between two traced parts, with such a column (the curve went out and came back: no value is correct there,
/// and the points would join the two sides with a straight line); at an edge in clip, also with such a column next to
/// the part when the part is 0.6 % of the width or wider (one channel went out of the grid there, and the band was the
/// other channel only: band() left out those columns, and the curve was 0.72 dB off at 4 points across them, 1000 px).
/// Returns (ends, middle).
pub fn out_parts(inside: &[bool], touch: &[f64], clip: &[i8]) -> (Vec<OutPart>, Vec<OutPart>) {
    let n = inside.len();
    let cols: Vec<usize> = (0..n).filter(|&x| inside[x]).collect();
    let (Some(&first), Some(&last)) = (cols.first(), cols.last()) else { return (Vec::new(), Vec::new()) };
    let touch: Vec<f64> = touch.iter().map(|&t| if t.is_nan() { 0.0 } else { t }).collect();
    let side = |a: usize, e: usize| {
        let t: Vec<usize> = (a..e.min(n)).filter(|&x| touch[x] != 0.0).collect();
        match (t.first(), t.last()) {
            (Some(&f), Some(&l)) => Some((if touch[f] > 0.0 { 1i8 } else { -1 }, f, l)),
            _ => None,
        }
    };
    let mut ends = Vec::new();
    for (a, e) in [(0, first), (last + 1, n)] {
        // (with the traced columns next to it: a steep line that goes out is left out a few columns before the edge)
        if let Some(s) = side(a.saturating_sub(1), n.min(e + 1))
            && e > a
        {
            ends.push((a, e, s.0, s.1, s.2));
        }
    }
    let mut middle = Vec::new();
    for w in cols.windows(2).filter(|w| w[1] - w[0] > 1) {
        let (a, e) = (w[0] + 1, w[1]);
        let s = side(a, e).or_else(|| {
            // (the traced columns next to it, at an edge where the website cut the curves; and only a gap of 0.6 % of
            // the width or more: a gap of a few columns is a straight line that is nearly correct, 0.17 to 0.27 dB at
            // 1 to 5 columns; the gaps that were wrong were 7 to 13 columns)
            side(a - 1, e + 1).filter(|s| clip.contains(&s.0) && (e - a) as f64 >= 0.006 * n as f64)
        });
        if let Some(s) = s {
            middle.push((a, e, s.0, s.1, s.2));
        }
    }
    (ends, middle)
}

/// What a sudden step of the band's height is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Text that touches the curve (a short rise of the band's height, or a line that jumps and is level).
    Text,
    /// A channel that is lost (two lines that become one line).
    Line,
}

/// Sudden steps of the band's height that are left after band(): [(column of the picture, kind)] (`x0`: the band's
/// first column). Text: a run of 2 to L columns (L: 1.2 % of the width) higher than the columns on both sides of it by
/// STEP_TEXT line widths or more, and STEP_TEXT_PX pixels or more (text that touches the curve; the curves of the real
/// pictures stay under 3 line widths). Line: where the band was two lines STEP_LINE line widths or more apart, one line
/// only from the next column or the one after it, for L columns or more, in the place of one of the two lines, and the
/// band's height falls (a channel that is lost; two lines that meet come nearer to each other first, two lines that
/// join at a steep part keep the height). Also text: see STEP_HUMP (the rise that is no text, the line that jumps).
pub fn height_steps(l: &Lines, lw: f64, x0: usize, limits: &Limits) -> Vec<(usize, Step)> {
    let (top, bot, runs, c1, c2) = (l.top, l.bot, l.runs, l.c1, l.c2);
    let h: Vec<f64> = (0..top.len()).map(|x| bot[x] - top[x]).collect();
    let n = h.len();
    let big = 3usize.max((0.012 * n as f64) as usize);
    let ok: Vec<bool> = h.iter().map(|v| v.is_finite()).collect();
    let mut out = Vec::new();
    for a in 1..n.saturating_sub(2) {
        if !(ok[a - 1] && ok[a]) {
            continue;
        }
        for k in 2..=big {
            let e = a + k;
            if e >= n || !(ok[e - 1] && ok[e]) {
                break;
            }
            let low = h[a..e].iter().copied().fold(f64::INFINITY, f64::min);
            if low - py_max(h[a - 1], h[e]) >= py_max(limits.step_text * lw, STEP_TEXT_PX) {
                // (a rise with a slope on both sides is the two lines' distance at a narrow peak of one of them, no
                // text: the band's height 37, 45, 54, 59, 60, 59, 54, 45, 35 rows at 16 kHz, 500 px)
                if a >= 2
                    && e + 1 < n
                    && ok[a - 2]
                    && ok[e + 1]
                    && h[a - 1] - h[a - 2] >= limits.step_hump * (h[a] - h[a - 1])
                    && h[e] - h[e + 1] >= limits.step_hump * (h[e - 1] - h[e])
                {
                    continue;
                }
                out.push((a + x0, Step::Text));
                break;
            }
        }
    }
    let jump = py_max(limits.line_jump * lw, LINE_JUMP_PX);
    for x in 1..n.saturating_sub(LINE_LEVEL) {
        if !(x..=x + LINE_LEVEL).all(|j| ok[j] && runs[j] >= 2) {
            continue;
        }
        // (the column before: also across the few columns that lost_channel left out at a crossing)
        let Some(p) = (x.saturating_sub(1 + LINE_LEVEL)..x).rev().find(|&j| ok[j]) else { continue };
        if runs[p] < 2 {
            continue;
        }
        for (c, other) in [(c1, c2), (c2, c1)] {
            let level = (x..x + LINE_LEVEL).map(|j| (c[j + 1] - c[j]).abs()).fold(f64::NEG_INFINITY, py_max);
            let found = if p == x - 1 {
                (c[x] - c[p]).abs() >= jump && level <= lw
            } else {
                py_min((c[x] - c1[p]).abs(), (c[x] - c2[p]).abs()) >= jump
                    && level <= 1.5 * lw
                    && py_min((other[x] - c1[p]).abs(), (other[x] - c2[p]).abs()) <= 1.5 * lw
            };
            if found {
                out.push((x + x0, Step::Text));
                break;
            }
        }
    }
    for x in 3..n.saturating_sub(big) {
        if !(x - 3..x).all(|j| ok[j] && runs[j] >= 2 && c2[j] - c1[j] >= limits.step_line * lw) {
            continue;
        }
        for s in [x, x + 1] {
            // (the band's height falls by half the distance between the lines, or more: where two lines join at a
            // steep part of the curve, it does not)
            if s + big <= n
                && (s..s + big).all(|j| ok[j] && runs[j] == 1)
                && h[s] <= h[x - 1] - 0.5 * (c2[x - 1] - c1[x - 1])
                && py_min((c1[s] - c1[x - 1]).abs(), (c1[s] - c2[x - 1]).abs()) <= lw
                && !(x..=s).any(|j| meet(l, lw, x, j))
            {
                out.push((s + x0, Step::Line));
                break;
            }
        }
    }
    out
}

/// For height_steps: the two lines of the band in the columns x - 2 and x - 1, each moved by its own slope there to
/// column s, are both in the rows of the one line at s (a line width more on each side): the two lines met (a steep
/// line that comes down to the other at its dip; a real picture of the website: two lines 5 line widths apart met in 2
/// columns at 11 kHz), and a channel is not lost.
pub fn meet(l: &Lines, lw: f64, x: usize, s: usize) -> bool {
    let (lo, hi) = (l.top[s] - lw, l.bot[s] + lw);
    [l.c1, l.c2].iter().all(|c| {
        let k = c[x - 1] - c[x - 2];
        let at = c[x - 1] + k * (s as f64 - x as f64 + 1.0);
        lo <= at && at <= hi
    })
}

/// The curve (`ys`: its row at each column, NaN with no curve) goes on evenly across the columns between a and e (the
/// last column before a part with no curve and the first one after it), and the straight line that the points have
/// there is the curve: one parabola fits the GAP_SIDE columns before the part and the GAP_SIDE columns after it within
/// GAP_OFF dB (px_db pixels for each dB; with None, one line width lw), and in the part it is that near to the straight
/// line from a to e.
pub fn straight_gap(ys: &[f64], a: usize, e: usize, lw: f64, px_db: Option<f64>) -> bool {
    let k = GAP_SIDE;
    if a + 1 < k || e + k > ys.len() {
        return false;
    }
    let xs: Vec<usize> = (a + 1 - k..=a).chain(e..e + k).collect();
    let y: Vec<f64> = xs.iter().map(|&x| ys[x]).collect();
    if !y.iter().all(|v| v.is_finite()) {
        return false;
    }
    let tol = match px_db {
        Some(p) if p != 0.0 => GAP_OFF * p,
        _ => lw,
    };
    let rel: Vec<f64> = xs.iter().map(|&x| x as f64 - a as f64).collect();
    let fit = polyfit(&rel, &y, 2);
    let miss = rel.iter().zip(&y).map(|(&r, &v)| (polyval(&fit, r) - v).abs()).fold(f64::NEG_INFINITY, f64::max);
    if miss > tol {
        return false;
    }
    let (ya, ye) = (ys[a], ys[e]);
    let off = (a + 1..e)
        .map(|g| {
            let g = g as f64 - a as f64;
            (polyval(&fit, g) - (ya + (ye - ya) * g / (e - a) as f64)).abs()
        })
        .fold(f64::NEG_INFINITY, f64::max);
    off <= tol
}

/// The pixels for each dB of the axes' dB axis (from the dB labels), or None with no dB axis.
pub fn px_db(axes: &Axes) -> Option<f64> {
    axes.db_at.map(|at| at.slope()).filter(|&s| s != 0.0).map(|s| 1.0 / s.abs())
}

/// The measurement in a picture read by the automatic read: its colour (measurement_colour, `pale`: auto_read's paler
/// limit for one of its later reads) and its band (None with no colour; `limits`: auto_read's read's).
pub fn measured(
    rgb: &Rgb,
    axes: &Axes,
    limits: &Limits,
    pale: Option<(i64, f64)>,
) -> (Option<Measurement>, Option<Band>) {
    let Some(grid) = axes.found.grid() else { return (None, None) };
    let plot = Plot::of(grid);
    let mc = measurement_colour(rgb, &plot, grid.bg, &grid.d, pale);
    let b = mc.and_then(|mc| band(rgb, &plot, grid.bg, mc.colour, px_db(axes), limits));
    (mc, b)
}

/// A band's array on the crop's columns (the crop from `cx0`, `width` columns), moved by `dy` rows (read_once's
/// crop_cols): NaN where the band has no column.
pub fn crop_cols(b: &Band, a: &[f64], cx0: usize, width: usize, dy: f64) -> Vec<f64> {
    let mut out = vec![f64::NAN; width];
    for (k, &v) in a.iter().enumerate() {
        let x = (k + b.x0) as i64 - cx0 as i64;
        if x >= 0 && (x as usize) < width {
            out[x as usize] = v + dy;
        }
    }
    out
}

/// The measurement's part of the automatic read on the crop: the curve "Average" (its row at each column of the crop,
/// NaN where none) in the measurement's colour, the checks trace_curve, trace_gaps, trace_band and trace_steps with
/// their words, `out_words` (the sentences of trace_curve about an end of the curve out of the grid, for 3 Save's note
/// too), and what the rest of the read needs: `got` (the share of the grid's columns with a value), `curve_ok`, the
/// parts out of the grid (out_parts: `ends`, `middle`, in the columns of the grid on the crop) and the band's edges
/// before its cuts on the crop's columns. Also the steps the checks took: the parts with no curve tested as a straight
/// line (`straight`: their last column before and first after, and the answer) and the band's sudden steps.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveRead {
    pub ys: Vec<f64>,
    pub colour: [u8; 3],
    pub checks: Vec<Check>,
    pub out_words: String,
    pub got: f64,
    pub curve_ok: bool,
    pub ends: Vec<OutPart>,
    pub middle: Vec<OutPart>,
    pub full_top: Vec<f64>,
    pub full_bot: Vec<f64>,
    pub straight: Vec<(usize, usize, bool)>,
    pub steps: Vec<(usize, Step)>,
}

/// read_once's checks of the measurement's curve, from the axes the read found and the measurement's band. None when
/// the axes have no grid.
pub fn curve_read(axes: &Axes, mc: &Measurement, b: &Band, limits: &Limits) -> Option<CurveRead> {
    let grid = axes.found.grid()?;
    let (cx0, cy0, cx1, _) = axes.crop?;
    let (fa, fb) = (grid.fit.a, grid.fit.b);
    let pw = grid.x1 - grid.x0;
    let width = cx1 - cx0;
    // traced columns between the first and the last tick; and the columns where the curve is out of the grid
    let (tick0, tick1) = (fa + fb * LOGT[0] - cx0 as f64, fa + fb * LOGT[24] - cx0 as f64);
    let lo_c = (tick0.ceil() as i64).max(0) as usize;
    let hi_c = (width as i64).min(tick1.floor() as i64 + 1).max(lo_c as i64) as usize;
    let k10 = axes.k10;
    let hz_at = |c: usize| fmt_hz(20.0 * k10 * 10f64.powf(((c + lo_c + cx0) as f64 - fa) / fb));
    let out_of = |side: i8| if side < 0 { "above" } else { "below" };
    let crop = |a: &[f64], dy: f64| crop_cols(b, a, cx0, width, dy);
    let dy = -(cy0 as f64);
    let ys = crop(&b.mid, dy);
    let colour = mc.colour.map(|v| v.round_ties_even() as u8);
    let inside: Vec<bool> = ys[lo_c..hi_c].iter().map(|v| v.is_finite()).collect();
    let touch = crop(&b.touch.iter().map(|&t| f64::from(t)).collect::<Vec<_>>(), 0.0);
    let (ends, middle) = out_parts(&inside, &touch[lo_c..hi_c], &b.clip);
    let n_in = inside.len() as f64;
    let share_of = |cols: usize| if inside.is_empty() { 0.0 } else { cols as f64 / n_in };
    let got = share_of(inside.iter().filter(|&&v| v).count());
    // (the parts out of the grid in the middle too: there trace_gaps fails with its own reason, and the user reads it)
    let gone = share_of(ends.iter().chain(&middle).map(|q| q.1 - q.0).sum());
    // (and for MIN_IN_GRID: a wide part out of the grid in the middle made trace_curve fail first, and the status
    // line did not show the true reason, the reason of trace_gaps; trace_gaps always fails with such a part)
    let mid = share_of(middle.iter().map(|q| q.1 - q.0).sum());
    let pct = 100.min((got * 100.0) as i64);
    let curve_ok = got + gone >= MIN_TRACED && got + mid >= MIN_IN_GRID;
    let words: Vec<String> = ends
        .iter()
        .map(|&(a, e, side, e0, e1)| {
            if a == 0 {
                format!(
                    "From {} to {}, a channel curve goes {} the grid. Traced from {}.",
                    fmt_hz(axes.f1),
                    hz_at(e1),
                    out_of(side),
                    hz_at(e)
                )
            } else {
                format!("At {}, a channel curve goes {} the grid. Traced to {}.", hz_at(e0), out_of(side), hz_at(a - 1))
            }
        })
        .collect();
    let out_words = sentences(&words.iter().map(String::as_str).collect::<Vec<_>>());
    let mut checks = Vec::new();
    let said = if curve_ok {
        format!("The curve is on {pct} % of the width of the grid.")
    } else {
        format!("Curve covers only {pct}% of the grid width")
    };
    checks.push(Check { name: "trace_curve", ok: curve_ok, reason: sentences(&[&said, &out_words]) });
    let cols: Vec<usize> = (0..inside.len()).filter(|&x| inside[x]).collect();
    let curve = &ys[lo_c..hi_c];
    let px = px_db(axes);
    // (a band there before band()'s cuts)
    let drawn: Vec<bool> = crop(&b.full_top, dy)[lo_c..hi_c].iter().map(|v| v.is_finite()).collect();
    let mut gap = 0usize;
    let mut straight = Vec::new();
    for w in cols.windows(2) {
        let g = w[1] - w[0] - 1;
        if MAX_GAP * pw < g as f64 && g as f64 <= limits.gap_straight * pw && drawn[w[0] + 1..w[1]].iter().all(|&d| d) {
            let even = straight_gap(curve, w[0], w[1], b.lw, px);
            straight.push((w[0], w[1], even));
            if even {
                continue;
            }
        }
        gap = gap.max(g);
    }
    if let Some(&(a, e, side, _, _)) = middle.first() {
        checks.push(Check {
            name: "trace_gaps",
            ok: false,
            reason: format!(
                "Between {} and {}, a channel curve goes {} the grid and can't be traced",
                hz_at(a - 1),
                hz_at(e),
                out_of(side)
            ),
        });
    } else {
        let ok = gap as f64 <= MAX_GAP * pw;
        let reason = if ok {
            "All of the curve is traced.".to_owned()
        } else {
            format!("Missed a {gap}-pixel gap in the curve")
        };
        checks.push(Check { name: "trace_gaps", ok, reason });
    }
    // the difference between the channels at each column: where they are apart (two lines), the distance between the
    // middles of the two lines (the same for either channel the higher one: the edges of a lighter line are
    // thinner); where they touch (one line), the band's height over one line's width (lw: the 10th percentile of the
    // first line's width, from band)
    match axes.db_at {
        Some(at) => {
            let (top, bot, c1, c2) = (crop(&b.top, dy), crop(&b.bot, dy), crop(&b.c1, dy), crop(&b.c2, dy));
            let runs = crop(&b.runs.iter().map(|&r| r as f64).collect::<Vec<_>>(), 0.0);
            let apart: Vec<f64> = (0..width)
                .filter(|&x| top[x].is_finite())
                .map(|x| if runs[x] >= 2.0 { c2[x] - c1[x] } else { py_max(bot[x] - top[x] - b.lw, 0.0) })
                .collect();
            let e90 = round_places(percentile(&apart, 90.0) * at.slope().abs(), 1);
            let ok = e90 <= MAX_BAND_DB;
            let reason = if ok {
                format!("The difference between the left and right curves is {e90:.1} dB or less on most of the curve.")
            } else {
                format!("Left/right difference is {e90:.1} dB. The image may contain multiple measurements.")
            };
            checks.push(Check { name: "trace_band", ok, reason });
        }
        // (no words: with no dB axis, axes_db_labels failed before this check and gives the cause)
        None => checks.push(Check { name: "trace_band", ok: false, reason: String::new() }),
    }
    let steps = height_steps(&b.lines(), b.lw, b.x0, limits);
    match steps.first() {
        Some(&(x, _)) => {
            let at = fmt_hz(20.0 * k10 * 10f64.powf((x as f64 - fa) / fb));
            checks.push(Check {
                name: "trace_steps",
                ok: false,
                reason: format!(
                    "Sudden left/right jump at {at}. Colored text or a missed channel curve may cause this."
                ),
            });
        }
        None => checks.push(Check {
            name: "trace_steps",
            ok: true,
            reason: "The difference between the left and right curves has no sudden steps.".to_owned(),
        }),
    }
    Some(CurveRead {
        ys,
        colour,
        checks,
        out_words,
        got,
        curve_ok,
        ends,
        middle,
        full_top: crop(&b.full_top, dy),
        full_bot: crop(&b.full_bot, dy),
        straight,
        steps,
    })
}

/// trace_single: one measurement when the second hue is on under half of the grid's columns (`second`), no line in a
/// strong colour was found beside the curve (`strong_line`: the target line's search found one, a measurement), and the
/// band's pieces apart from it are on under 0.2 of the columns (`apart`).
pub fn single_check(second: f64, strong_line: bool, apart: f64) -> Check {
    let ok = second < 0.5 && !strong_line && apart < 0.2;
    let reason = if ok {
        "The image has one measurement."
    } else {
        "Multiple measurements detected; traced the most prominent one"
    };
    Check { name: "trace_single", ok, reason: reason.to_owned() }
}

/// trace_curve's words when the picture has no measurement curve (read_once: no band, or no column in it): none of a
/// strong colour; with a gray line found, the user is told to show the measurement on the graph.
pub const NO_STRONG_CURVE: &str = "No colored measurement curve found";
pub const ONLY_GREY_LINE: &str = "If only a target is shown, enable the measurement on the graph";
/// The same for an entry of a target with no line and no measurement.
pub const NO_TARGET_LINE: &str = "No target curve found";

/// trace_curve when the picture has no measurement curve and its line alone is not the result: for an entry of a
/// target NO_TARGET_LINE; else NO_STRONG_CURVE, with ONLY_GREY_LINE when a gray line was found (`grey_line`).
pub fn no_curve_check(want: Want, grey_line: bool) -> Check {
    let reason = if want == Want::Target {
        NO_TARGET_LINE.to_owned()
    } else {
        sentences(&[NO_STRONG_CURVE, if grey_line { ONLY_GREY_LINE } else { "" }])
    };
    Check { name: "trace_curve", ok: false, reason }
}
