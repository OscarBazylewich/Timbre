//! The target line of the automatic read (trace_auto's target part): a second line in another colour than the
//! measurement (the gray target line, solid or dashed), followed with the Tracer's own follow() from seeds near the
//! middle of the grid, without the columns where the band hides it, its ends, the parts on a dB grid row and the parts
//! that jump off it; for a picture with only a target line (`alone`), the line with the most points, and whether a
//! second target line is apart from it. Then the checks of a target line that is the curve of the result
//! (line_alone) and the words that go with them. The words are 1.7.17's.

use std::collections::{BTreeMap, BTreeSet};

use super::band_checks::{MIN_IN_GRID, MIN_TRACED, out_parts};
use super::band_np::{median, polyfit};
use super::labels::Check;
use crate::core_axes::{Frame, INK, Tracer, fmt_hz, np_sum, py_max, py_min, sentences};
use crate::save::interp;

/// The ends of each part of the target line that find_target leaves out: this share of the grid's width, and at least
/// 3 columns (target_ends).
pub const TARGET_END: f64 = 0.003;
/// The same for a target line alone (no measurement): the parts of the line are apart by more than this share of the
/// grid's width (find_target's alone).
pub const ALONE_APART: f64 = 0.025;
/// A target line alone that goes out of the grid at an end: the columns of this share of the grid's width before the
/// end have no points (line_alone).
pub const EXIT_CUT: f64 = 0.01;
/// The longest part with no target line alone, of the grid's width (MAX_GAP for a measurement): a dashed line that a
/// JPEG cut next to a frequency grid line lost one dash there (a gap of 1 to 1.2 % of the width, 1000 px, JPEG 60).
pub const ALONE_GAP: f64 = 0.02;
/// A line alone is a target line only when its colour is gray: the difference of its colour's channels is under this
/// (gray target lines alone, 1000 to 2400 px, PNG and JPEG 85 to 60: 3 to 16, the real picture 8; a measurement in a
/// poor JPEG, 500 to 800 px, JPEG 20 to 50, read with no strong colour: 5 to 45; 3 of them, 40 to 45, passed all checks
/// as a target line: green 550 px, JPEG 40, 2.58 dB from the average of the channels).
pub const ALONE_GREY: f64 = 25.0;
/// find_target(), a picture with no measurement: the line's pixels may be tinted this much more than the tracer's GREY
/// (a dashed gray line on a dB grid line of a cream background, 1200 px, JPEG 50: its pixels' channels differ by 20,
/// the background's own tint, and follow() found no line; 10 and 20 find the same lines).
pub const ALONE_TINT: i64 = 10;
/// dB grid lines are gray when the difference of their colour's channels is under this, or under the background's less
/// 3 (rows_are_grey). On the website's cream page (21 levels) the second limit, 18, applies; on a white or a neutral
/// gray page, this one. 600 look-alikes with dB grid lines of 0 to 20 levels on a white, a gray and the cream page:
/// with 8, 175 pass, 49 of them more than 0.5 dB off; with 4, 8 more such results; with 12 or 16, 16 or 35 of them
/// fail, but 7 or 17 correct results fail too; no form on the cream page changes (known limit 26). The owner keeps the
/// value 8.
pub const ROW_GREY: f64 = 8.0;
/// A second line alone with this share of the points of the line with the most points, apart from it, and points in
/// this many tenths of the grid's width, is a second target line (second_line).
pub const SECOND_SHARE: f64 = 0.3;
pub const SECOND_TENTHS: usize = 7;

/// trace_kind: the kind of curve in the picture against the kind of the website's entry (auto_read's want).
pub const KIND_TARGET: &str = "The image has a target line and no measurement curve.";
pub const KIND_TARGET_BESIDE: &str =
    "The image has a target line and a measurement curve. The app traced only the target line.";
pub const KIND_NOT_TARGET: &str = "Hide the measurement curve on the graph to trace the target alone";
/// trace_single of a target line alone (find_target's "second").
pub const ONE_TARGET: &str = "The image has one target line.";
pub const MORE_TARGETS: &str = "Multiple target curves found. Show only one target on the graph.";

/// A followed line: its row at each column of the crop.
pub type Rows = BTreeMap<i64, f64>;

/// A line found by find_target: `ys` its points (the columns of `hidden` left out: where the band hides the line, 1.5
/// line widths beside those, the grid's faded ends, each part of 2 % of the width or more on a dB grid row, the ends of
/// each traced part, and each part of 2 % or more with no line), `colour` the median of its pixels, `strong` a strong
/// colour (a second measurement, not a target), `line` all of the line before columns were hidden, `fade` the columns
/// of each faded end, and for a line alone, `second`: a second target line is apart from it, or a long line with a hue
/// was followed (a pale measurement that measurement_colour did not find).
#[derive(Clone, Debug, PartialEq)]
pub struct TargetLine {
    pub ys: Rows,
    pub hidden: BTreeSet<i64>,
    pub colour: [u8; 3],
    pub strong: bool,
    pub line: Rows,
    pub fade: i64,
    pub second: bool,
}

/// Python's round() to a whole number (half to even).
fn round_int(v: f64) -> i64 {
    v.round_ties_even() as i64
}

/// Whether the pixel at column x, row y is drawn (its squared distance from the background over INK²).
fn drawn(t: &Tracer, dbg: &[u32], x: i64, y: i64) -> bool {
    dbg[y as usize * t.width + x as usize] > INK * INK
}

/// Places where a thin line that is not the measurement and not a grid line crosses a column near the middle: [(x,
/// y)], the nearest to the middle first. `top`, `bot`: the band's edges at each column of the crop (NaN where none).
pub fn target_seeds(t: &Tracer, top: &[f64], bot: &[f64], lw: f64) -> Vec<(i64, f64)> {
    let (Some(dbg), Some(b)) = (&t.dbg, t.frame) else { return Vec::new() };
    let width = b.x1 - b.x0;
    let mid = (b.x0 + b.x1) >> 1;
    let step = 1.max(round_int(width as f64 / 100.0));
    let ticks: Vec<f64> = t.grid_x.iter().map(|g| g.p).collect();
    let rows: Vec<f64> = t.h_lines.iter().map(|l| l.pos).collect();
    let ylast = b.y1.min(t.height as i64 - 1);
    let mut out = Vec::new();
    for k in 0..80i64 {
        let x = mid + if k % 2 == 1 { 1 } else { -1 } * ((k + 1) / 2) * step;
        if x < b.x0 + 3 || x > b.x1 - 3 || ticks.iter().any(|&p| (x as f64 - p).abs() < 3.0) {
            continue;
        }
        if x < 0 || x as usize >= t.width {
            continue;
        }
        let mut y = b.y0.max(0);
        while y <= ylast {
            if !drawn(t, dbg, x, y) {
                y += 1;
                continue;
            }
            let a = y;
            while y < ylast && drawn(t, dbg, x, y + 1) {
                y += 1;
            }
            let e = y;
            y += 1;
            let mid_y = (a + e) as f64 / 2.0;
            let h = (e - a + 1) as f64;
            if !(1.0 <= h && h <= py_max(4.0, 4.0 * lw)) {
                continue;
            }
            let (tx, bx) = (top[x as usize], bot[x as usize]);
            if tx.is_finite() && tx - 2.0 <= mid_y && mid_y <= bx + 2.0 {
                continue; // (the measurement)
            }
            if rows.iter().any(|r| (mid_y - r).abs() <= 1.5) && e - a < 2 {
                continue; // (a dB grid line)
            }
            out.push((x, mid_y));
        }
    }
    out
}

/// The points (columns xs, rows ys, in sequence) of a smooth line, without the parts that jump off it: cut where two
/// points next to each other are more than 2 + 2 line widths + 0.3 of their distance apart in rows, or more than 2 % of
/// the width apart in columns; the longest part stays, then each other part (the longest first) whose end is near the
/// line of the 10 nearest points that stay (3 rows + a line width + 15 % of the distance), and that is near them (2 %
/// of the width) or long itself (3 % of the width: a short part far away, such as a label, is not the line). A long
/// part far away also comes out from under the band (top, bot: the band's edges at each column, NaN where there is
/// none): its end is 2 % of the width or less from the band, in rows and in columns (the line went under the band
/// between the two parts; text far from the band is not the line: measured on the look-alikes, the line's parts 0 to 8
/// rows from the band, gray text 65 rows).
pub fn smooth_parts(xs: &[i64], ys: &[f64], lw: f64, width: f64, top: &[f64], bot: &[f64]) -> (Vec<i64>, Vec<f64>) {
    if xs.len() < 3 {
        return (xs.to_vec(), ys.to_vec());
    }
    let room = py_max(8.0, 0.02 * width);
    let from_band = |x: i64, y: f64| {
        let lo = (x as f64 - room) as i64;
        let hi = (x as f64 + room) as i64 + 1;
        let cs = (lo.max(0)..hi.min(top.len() as i64)).filter(|&c| top[c as usize].is_finite());
        let d: Vec<f64> = cs.map(|c| py_max(0.0, py_max(top[c as usize] - y, y - bot[c as usize]))).collect();
        !d.is_empty() && d.iter().copied().fold(f64::INFINITY, f64::min) <= room
    };
    let n = xs.len();
    let mut cut = vec![0usize];
    for i in 1..n {
        let dx = (xs[i] - xs[i - 1]) as f64;
        if (ys[i] - ys[i - 1]).abs() > 2.0 + 2.0 * lw + 0.3 * dx || dx > room {
            cut.push(i);
        }
    }
    cut.push(n);
    let mut parts: Vec<(usize, usize)> = cut.windows(2).map(|w| (w[0], w[1])).collect();
    // (the longest first; a stable sort keeps the order of parts of one length)
    parts.sort_by_key(|&(a, b)| xs[a] - xs[b - 1]);
    let mut keep = vec![parts[0]];
    for &(a, b) in &parts[1..] {
        let ix: Vec<usize> = keep.iter().flat_map(|&(p, q)| p..q).collect();
        let kx: Vec<f64> = ix.iter().map(|&i| xs[i] as f64).collect();
        let ky: Vec<f64> = ix.iter().map(|&i| ys[i]).collect();
        let off = |e: usize| kx.iter().map(|&k| (k - xs[e] as f64).abs()).fold(f64::INFINITY, f64::min);
        // (the end next to the line)
        let end = if off(b - 1) < off(a) { b - 1 } else { a };
        let xe = xs[end] as f64;
        let mut order: Vec<usize> = (0..kx.len()).collect();
        order.sort_by(|&p, &q| (kx[p] - xe).abs().total_cmp(&(kx[q] - xe).abs()));
        order.truncate(10);
        let nx: Vec<f64> = order.iter().map(|&i| kx[i]).collect();
        let ny: Vec<f64> = order.iter().map(|&i| ky[i]).collect();
        let (lo, hi) = nx.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &v| (l.min(v), h.max(v)));
        let pred = if hi - lo > 0.0 {
            let k = polyfit(&nx, &ny, 1);
            k[0] * xe + k[1]
        } else {
            np_sum(&ny) / ny.len() as f64
        };
        let dist = nx.iter().map(|&k| (k - xe).abs()).fold(f64::INFINITY, f64::min);
        if (ys[end] - pred).abs() <= 3.0 + lw + 0.15 * dist
            && (dist <= room
                || ((xs[b - 1] - xs[a]) as f64 >= py_max(10.0, 0.03 * width) && from_band(xs[end], ys[end])))
        {
            keep.push((a, b));
        }
    }
    let mut ix: Vec<usize> = keep.iter().flat_map(|&(p, q)| p..q).collect();
    ix.sort_unstable();
    (ix.iter().map(|&i| xs[i]).collect(), ix.iter().map(|&i| ys[i]).collect())
}

/// The columns of the target's points at the ends of each traced part (the parts apart by more than `apart` of the
/// width, 1 %): the first and last TARGET_END of the width, at least 3 columns (follow() goes on past where the line
/// goes under the band or ends, onto the band's soft pixels or a word: measured 3.3 dB off at one point, 500 px, JPEG
/// 50; 1.3 dB at 4 points, 1200 px, JPEG 30), and all the columns of a part shorter than 4 times that or 2 % of the
/// width. find_target leaves them out. With `apart` more than 1 % (a target line alone), also the first and the last
/// piece of the line when it is short and more than 1 % of the width from the rest (follow() went from the line's end
/// onto the dB label next to it: 2.22 dB at 9 points, a bass out of the grid, 1000 px, PNG). Returns them in order.
pub fn target_ends(ys: &Rows, width: f64, apart: f64) -> Vec<i64> {
    let kx: Vec<i64> = ys.keys().copied().collect();
    let trim = 3.max((TARGET_END * width).ceil() as i64);
    let is_short = |p: &[i64]| ((p[p.len() - 1] - p[0] + 1) as f64) < py_max((4 * trim) as f64, 0.02 * width);
    let split = |a: &[i64], by: f64| -> Vec<Vec<i64>> {
        let mut out: Vec<Vec<i64>> = Vec::new();
        for (i, &x) in a.iter().enumerate() {
            if i == 0 || (x - a[i - 1]) as f64 > by {
                out.push(Vec::new());
            }
            out.last_mut().expect("a part").push(x);
        }
        out
    };
    let parts = split(&kx, py_max(8.0, apart * width));
    let mut out = BTreeSet::new();
    for (i, part) in parts.iter().enumerate() {
        // (a short part is not the line: follow() went onto gray text near the band, 14 dB off at 1 point, 700 px)
        let short = is_short(part);
        let (first, last) = (part[0], part[part.len() - 1]);
        out.extend(part.iter().copied().filter(|&x| short || x - first < trim || last - x < trim));
        if apart > 0.01 && !short {
            let pieces = split(part, py_max(8.0, 0.01 * width));
            let mut ends = Vec::new();
            if i == 0 {
                ends.push(0);
            }
            if i == parts.len() - 1 {
                ends.push(pieces.len() - 1);
            }
            for k in ends {
                if pieces.len() > 1 && is_short(&pieces[k]) {
                    out.extend(pieces[k].iter().copied());
                }
            }
        }
    }
    out.into_iter().collect()
}

/// target_line()'s result; in a picture with no measurement, the result with the line's pixels tinted up to
/// ALONE_TINT more when that has more points by a tenth or more (or the only line).
pub fn find_target(t: &mut Tracer, top: &[f64], bot: &[f64], lw: f64, alone: bool) -> Option<TargetLine> {
    let tg = target_line(t, top, bot, lw, alone, 0);
    if alone && !top.iter().any(|v| v.is_finite()) {
        // (no measurement in the picture: no coloured curve's soft edge can pass for the gray line)
        let more = target_line(t, top, bot, lw, alone, ALONE_TINT);
        if let Some(m) = more
            && tg.as_ref().is_none_or(|g| m.ys.len() as f64 >= 1.1 * g.ys.len() as f64)
        {
            return Some(m);
        }
    }
    tg
}

/// The median of each channel of these pixels (np.median of uint8 numbers: float64).
fn median_colour(pixels: impl Iterator<Item = [u8; 3]>) -> [f64; 3] {
    let mut ch: [Vec<f64>; 3] = Default::default();
    for p in pixels {
        for i in 0..3 {
            ch[i].push(f64::from(p[i]));
        }
    }
    [median(&ch[0]), median(&ch[1]), median(&ch[2])]
}

/// The distance of two colours.
fn colour_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The median of each channel in float32, as np.median of float32 numbers (the mean of the two middle ones).
fn median_f32_colour(pixels: &[[u8; 3]]) -> [f32; 3] {
    let mut out = [0f32; 3];
    for (i, o) in out.iter_mut().enumerate() {
        let mut v: Vec<f32> = pixels.iter().map(|p| f32::from(p[i])).collect();
        *o = super::ndimage::median_f32(&mut v);
    }
    out
}

/// A second line: followed with the Tracer's own follow() (as a dashed line: it continues where the measurement hides
/// it), with a colour tolerance under its distance from the grid's colour. See TargetLine for what it gives; None
/// with no line. A line whose colour is less than 25 levels from the background's colour is not used (JPEG marks).
/// `alone`: the target line as the curve of the result, in a picture with no measurement (top and bot all NaN) or, for
/// an entry of a target, beside the band of a measurement: the grid's faded ends and the parts on a dB grid row keep
/// their points (no band hides the line, so follow() has no reason to go onto a grid line; the look-alike's target
/// near the 60 dB grid line lost 11 % of the width there, and 6 % at the faded ends: on 84 %, 1000 px, PNG), except
/// the parts on a row when the dB grid lines are gray (rows_are_grey); a seed in the colour of the dB grid lines is
/// not used; the result is the line with the most points. `tint`: follow()'s, for the line's pixels. (Tracer::trace_at
/// is not usable here: it took the colour of the measurement near the target line.)
pub fn target_line(t: &mut Tracer, top: &[f64], bot: &[f64], lw: f64, alone: bool, tint: i64) -> Option<TargetLine> {
    let b = t.frame?;
    let width = b.x1 - b.x0;
    if t.grid_x.is_empty() || width < 10 {
        return None;
    }
    let px = t.px.clone()?;
    let (w, h) = (t.width, t.height);
    let wf = width as f64;
    let rows: Vec<f64> = t.h_lines.iter().map(|l| l.pos).collect();
    let ylo = b.y0.max(0) as usize;
    let yhi = (b.y1.max(0) as usize).min(h);
    // the grid's colour: the median at the frequency grid lines
    let gc = median_colour(t.grid_x.iter().flat_map(|g| {
        let x = round_int(g.p).clamp(0, w as i64 - 1) as usize;
        let px = &px;
        (ylo..yhi).map(move |y| px.at(x, y))
    }));
    // alone: also the dB grid lines' colour, the median at their rows (a website can draw them as wide, soft bands:
    // a look-alike's band was traced as the target, 20.8 dB off at all points with all checks passed)
    let (mut hc, mut grey_rows) = (None, false);
    if alone && !rows.is_empty() {
        let step = 1.max(width / 200) as usize;
        let xs: Vec<usize> = ((b.x0 + 3).max(0) as usize..(b.x1 - 2).max(0) as usize).step_by(step).collect();
        let on: Vec<usize> =
            rows.iter().map(|&r| round_int(r)).filter(|&r| 0 <= r && r < h as i64).map(|r| r as usize).collect();
        if !on.is_empty() && !xs.is_empty() {
            hc =
                Some(median_colour(on.iter().flat_map(|&r| xs.iter().map(move |&x| (x, r))).map(|(x, r)| px.at(x, r))));
        }
        grey_rows = rows_are_grey(t, &rows, &xs);
    }
    let bg32 = t.bg.map(f32::from);
    let mut tried: Vec<Rows> = Vec::new();
    let mut lines: Vec<TargetLine> = Vec::new();
    let mut cands: Vec<TargetLine> = Vec::new();
    let mut pale_line = false;
    let seeds: Vec<(i64, f64)> = target_seeds(t, top, bot, lw).into_iter().take(80).collect();
    for (x, y) in seeds {
        if tried.iter().any(|g| g.get(&x).is_some_and(|&gy| (gy - y).abs() <= 3.0)) {
            continue;
        }
        if tried.len() >= 8 {
            break;
        }
        let ya = 0.max((y - 2.0).floor() as i64) as usize;
        let yb = (((y + 2.0).ceil() as i64 + 1).max(0) as usize).min(h);
        if ya >= yb {
            continue;
        }
        // (the seed's colour: its pixel farthest from the background, the first of equals)
        let mut c = px.at(x as usize, ya);
        let mut far = -1i64;
        for yy in ya..yb {
            let p = px.at(x as usize, yy);
            let d: i64 = (0..3).map(|i| (i64::from(p[i]) - i64::from(t.bg[i])).pow(2)).sum();
            if d > far {
                (far, c) = (d, p);
            }
        }
        let cf = c.map(f64::from);
        let mut dg = colour_distance(cf, gc);
        if dg < 25.0 && !alone {
            continue; // (the grid's own colour: a piece of a grid line, or text in that colour)
        }
        // (alone: not the frequency grid lines' colour, which a gray target line in a JPEG can be within 25 levels of:
        // 14 to 25 levels at 2234 px, JPEG 85, and the line was not found; the seeds are not on those lines, and
        // follow() along one gives one column. The dB grid lines' colour instead: a seed on a dB band is not the line)
        if let Some(hc) = hc {
            let dh = colour_distance(cf, hc);
            if dh < 25.0 {
                continue;
            }
            dg = py_max(25.0, py_min(dg, dh));
        }
        let tol = py_max(20.0, py_min(t.v.tol as f64, 0.6 * dg));
        let Some(g) = t.follow(x, y.round_ties_even(), c, Some(true), Some(tol), tint) else { continue };
        if g.len() < 3 {
            continue;
        }
        tried.push(g.clone());
        let cols: Vec<i64> = g.keys().copied().collect();
        let gy: Vec<f64> = g.values().copied().collect();
        let n = cols.len();
        let inside = cols
            .iter()
            .zip(&gy)
            .filter(|&(&cx, &yy)| {
                let (tx, bx) = (top[cx as usize], bot[cx as usize]);
                tx.is_finite() && yy >= tx - 1.5 && yy <= bx + 1.5
            })
            .count();
        if !((cols[n - 1] - cols[0]) as f64 >= 0.85 * wf && n as f64 >= 0.35 * wf && inside as f64 / n as f64 <= 0.5) {
            continue;
        }
        // the line's colour: the median of its pixels (not the seed's pixel only)
        let yi: Vec<usize> = gy.iter().map(|&v| (v.round_ties_even() as i64).clamp(0, h as i64 - 1) as usize).collect();
        let pix: Vec<[u8; 3]> = cols.iter().zip(&yi).map(|(&cx, &yy)| px.at(cx as usize, yy)).collect();
        let colour = median_f32_colour(&pix);
        let off_bg: f32 = (0..3).map(|i| (colour[i] - bg32[i]).powi(2)).sum();
        if off_bg.sqrt() < 25.0 {
            continue; // (the background's colour: JPEG marks beside a grid line or the band, not a line)
        }
        let (cmax, cmin) =
            (colour.iter().copied().fold(f32::MIN, f32::max), colour.iter().copied().fold(f32::MAX, f32::min));
        let spread = f64::from(cmax - cmin);
        let strong = spread >= 50.0;
        if alone && spread >= ALONE_GREY {
            // (alone: a gray line only, not a measurement that a poor JPEG made pale. Such a line is a second curve of
            // the picture: with a target line beside it, the picture was read as a target line alone, 600 px, JPEG 30,
            // a green curve that measurement_colour did not find)
            pale_line = true;
            continue;
        }
        // the columns where the line is: its colour (the median) within follow()'s tolerance in the pixel or the one
        // above or below; then the parts of the line between its jumps: the longest one, and the ones that continue
        // it (follow() can go onto the labels' or the grid's soft pixels, or onto the measurement where the line is
        // under it; the line itself is smooth)
        // (in float32, as NumPy's: the tolerance too is taken as a float32)
        let tol32 = tol as f32;
        let good: Vec<bool> = cols
            .iter()
            .zip(&yi)
            .map(|(&cx, &yy)| {
                let best = [-1i64, 0, 1]
                    .iter()
                    .map(|&d| {
                        let r = (yy as i64 + d).clamp(0, h as i64 - 1) as usize;
                        let p = px.at(cx as usize, r);
                        let s: f32 = (0..3).map(|i| (f32::from(p[i]) - colour[i]).powi(2)).sum();
                        s.sqrt()
                    })
                    .fold(f32::INFINITY, f32::min);
                best <= tol32
            })
            .collect();
        // where the band hides the line (the line in the band, or between two columns on the two sides of it), and
        // across a long part with no line: no points there (points() would join the two sides straight)
        let m = py_max(1.5, lw);
        // (the band's faded ends hide the line too: there the band's first and last columns stand for it)
        let (mut bt, mut bb) = (top.to_vec(), bot.to_vec());
        let fin: Vec<usize> = (0..top.len()).filter(|&i| top[i].is_finite()).collect();
        let fade = 3.max((0.015 * wf) as i64);
        if let (Some(&f0), Some(&f1)) = (fin.first(), fin.last()) {
            for i in f0.saturating_sub(fade as usize)..f0 {
                (bt[i], bb[i]) = (top[f0], bot[f0]);
            }
            for i in f1 + 1..(f1 + 1 + fade as usize).min(top.len()) {
                (bt[i], bb[i]) = (top[f1], bot[f1]);
            }
        }
        let near = |cx: i64, yy: f64| {
            let (tx, bx) = (bt[cx as usize], bb[cx as usize]);
            tx.is_finite() && tx - m <= yy && yy <= bx + m
        };
        let in_band: Vec<bool> = cols.iter().zip(&gy).map(|(&cx, &yy)| near(cx, yy)).collect();
        let mut hidden: BTreeSet<i64> = (0..n).filter(|&i| good[i] && in_band[i]).map(|i| cols[i]).collect();
        let keep: Vec<usize> = (0..n).filter(|&i| good[i] && !in_band[i]).collect();
        let (vx, vy) = smooth_parts(
            &keep.iter().map(|&i| cols[i]).collect::<Vec<_>>(),
            &keep.iter().map(|&i| gy[i]).collect::<Vec<_>>(),
            lw,
            wf,
            &bt,
            &bb,
        );
        for i in 1..vx.len() {
            let (xa, ya, xb, yb) = (vx[i - 1], vy[i - 1], vx[i], vy[i]);
            for cx in xa + 1..xb {
                if near(cx, ya + (yb - ya) * (cx - xa) as f64 / (xb - xa) as f64) {
                    hidden.insert(cx);
                }
            }
        }
        // beside the hidden columns (where the line comes out from under the band, follow() can stay on the band's
        // soft pixels: measured 1.4 dB off at 2.4 line widths from the band) and at the grid's faded ends (the line is
        // faded there too: measured 1.2 dB off at 21 Hz): no points either
        let side = 2.max((1.5 * lw).ceil() as i64);
        let hx: Vec<i64> = hidden.iter().copied().collect();
        for &cx in &vx {
            let by_hidden = !hx.is_empty() && hx.iter().map(|&q| (q - cx).abs()).min().is_some_and(|d| d <= side);
            if by_hidden || !(alone || (b.x0 + fade <= cx && cx <= b.x1 - fade)) {
                hidden.insert(cx);
            }
        }
        // (all of the line, for line_alone's edges)
        let line: Rows = vx.iter().copied().zip(vy.iter().copied()).collect();
        let mut ys: Rows = line.iter().filter(|(cx, _)| !hidden.contains(cx)).map(|(&cx, &yy)| (cx, yy)).collect();
        if alone {
            // (no points on a label that the app read, and a line width around it: follow() went from the line's end
            // onto the label "40" next to it, 1.22 dB off at 3 points, 1000 px, PNG; the real picture's line starts on
            // its label "10")
            for wd in &t.label_words {
                let on: Vec<i64> = ys
                    .iter()
                    .filter(|&(&cx, &yy)| {
                        wd.x0 - lw <= cx as f64 && cx as f64 <= wd.x1 + lw && wd.y0 - lw <= yy && yy <= wd.y1 + lw
                    })
                    .map(|(&cx, _)| cx)
                    .collect();
                for cx in on {
                    ys.remove(&cx);
                    hidden.insert(cx);
                }
            }
        }
        // a part on a dB grid row for 2 % of the width or more is the grid's line, not the line: follow() can go onto
        // it, or onto its soft edge in a JPEG, where the band hides the target line (measured: a level target in the
        // band's edge, 800 px, JPEG 60: the whole target 2.4 px from a grid row, 3.5 dB off), or from a pale pixel of
        // text (orange channels, 1000 px: a grid line was a target). (alone: only when the dB grid lines are gray,
        // rows_are_grey: a part on a row can be the row. On gray dB grid lines a row was the line, 25 and 20 dB off at
        // all points with all checks passed, 800 and 1700 px; a pale line went onto the soft edge of a darker row for
        // half of the width, 5.1 dB off, 2600 px, JPEG 85)
        let long_gap = 12.max((0.02 * wf) as i64);
        let on: Vec<i64> = if !rows.is_empty() && (grey_rows || !alone) {
            let lim = py_max(1.0, 1.5 * lw);
            ys.iter()
                .filter(|&(_, &yy)| rows.iter().map(|r| (yy - r).abs()).fold(f64::INFINITY, f64::min) <= lim)
                .map(|(&cx, _)| cx)
                .collect()
        } else {
            Vec::new()
        };
        let mut start = 0;
        for i in 1..=on.len() {
            if i == on.len() || on[i] - on[i - 1] > 3 {
                if on[i - 1] - on[start] >= long_gap {
                    for cx in &on[start..i] {
                        ys.remove(cx);
                        hidden.insert(*cx);
                    }
                }
                start = i;
            }
        }
        // (alone: a dash that a JPEG lost next to a frequency grid line makes a gap of 1.5 to 2 % of the width, and the
        // dashes between two such gaps are one part of the line, not a short part)
        for cx in target_ends(&ys, wf, if alone { ALONE_APART } else { 0.01 }) {
            ys.remove(&cx);
            hidden.insert(cx);
        }
        // then each long part with no point (2 % of the width)
        let kx: Vec<i64> = ys.keys().copied().collect();
        for p in kx.windows(2) {
            if p[1] - p[0] > long_gap {
                hidden.extend(p[0] + 1..p[1]);
            }
        }
        let found = TargetLine {
            colour: colour.map(|v| v.round_ties_even() as u8),
            ys,
            hidden,
            strong,
            line,
            fade,
            second: false,
        };
        if strong || found.ys.len() as f64 >= 0.2 * wf {
            if !alone {
                return Some(found);
            }
            lines.push(found);
        } else if alone {
            cands.push(found);
        }
    }
    // (alone: the line with the most points, not the first one: the watermark's large gray text, in the gray of the
    // line and nearer the middle, was found first, 23.6 dB off, 1000 px, JPEG 85)
    let mut best_i = None;
    for (i, g) in lines.iter().enumerate() {
        if best_i.is_none_or(|j: usize| g.ys.len() > lines[j].ys.len()) {
            best_i = Some(i);
        }
    }
    let best_i = best_i?;
    let mut best = lines[best_i].clone();
    let others: Vec<&TargetLine> =
        lines.iter().enumerate().filter(|&(i, _)| i != best_i).map(|(_, g)| g).chain(cands.iter()).collect();
    best.second = pale_line || second_line(&best, &others, lw, b);
    Some(best)
}

/// True when the dB grid lines are drawn in a gray (they then look like a target line): their colour, the median of
/// the pixel farthest from the background's colour in the 3 rows of each dB grid line at the columns xs, is 25 levels
/// or more from the background's colour and has less colour than it, ROW_GREY (a thin line in a JPEG gets the colour
/// of the background around it: gray dB grid lines on the cream page of the look-alike were 0 to 21 levels between
/// their channels, the page 21, the website's usual dB grid lines 21 to 39, its soft bands 21 to 29).
pub fn rows_are_grey(t: &Tracer, rows: &[f64], xs: &[usize]) -> bool {
    let Some(px) = &t.px else { return false };
    let bg = t.bg.map(f32::from);
    let mut picks: Vec<[u8; 3]> = Vec::new();
    for &r in rows {
        let ri = round_int(r);
        if 1 <= ri && ri < t.height as i64 - 1 {
            for &x in xs {
                // (the first of the farthest in the 3 rows)
                let mut best = px.at(x, (ri - 1) as usize);
                let mut far = f32::NEG_INFINITY;
                for y in ri - 1..=ri + 1 {
                    let p = px.at(x, y as usize);
                    let d: f32 = (0..3).map(|i| (f32::from(p[i]) - bg[i]).powi(2)).sum();
                    if d > far {
                        (far, best) = (d, p);
                    }
                }
                picks.push(best);
            }
        }
    }
    if picks.is_empty() {
        return false;
    }
    let rc = median_f32_colour(&picks);
    let off: f32 = (0..3).map(|i| (rc[i] - bg[i]).powi(2)).sum();
    let spread = |c: [f32; 3]| c.iter().copied().fold(f32::MIN, f32::max) - c.iter().copied().fold(f32::MAX, f32::min);
    off.sqrt() >= 25.0 && f64::from(spread(rc)) < py_max(ROW_GREY, f64::from(spread(bg)) - 3.0)
}

/// True when one of the other lines that find_target followed (alone) is a second target line: SECOND_SHARE of the
/// points of the best line or more, points in SECOND_TENTHS of the tenths of the grid's width or more (not the
/// watermark or a word), and apart from the best line (less than half of its points within 2 line widths and 2 rows
/// of the best line's row at that column, between its columns a straight line). Two targets on one graph: the line
/// with the most points was the result, 16 dB off at all points with all checks passed (a scan: 113 of 157 results
/// more than 1 dB off).
pub fn second_line(best: &TargetLine, others: &[&TargetLine], lw: f64, frame: Frame) -> bool {
    let x0 = frame.x0;
    let width = 1.max(frame.x1 - frame.x0) as f64;
    let lx: Vec<f64> = best.line.keys().map(|&x| x as f64).collect();
    let ly: Vec<f64> = best.line.values().copied().collect();
    for g in others {
        if (g.ys.len() as f64) < SECOND_SHARE * best.ys.len() as f64 {
            continue;
        }
        let tenths: BTreeSet<i64> =
            g.ys.keys().map(|&x| 9.min(0.max((10.0 * (x - x0) as f64 / width).trunc() as i64))).collect();
        if tenths.len() < SECOND_TENTHS {
            continue;
        }
        // (the best line's row at each of its columns, and between them: a second follow() of the same line has other
        // columns; a thin line, 1000 px, was a second target line with half of its columns shared)
        let near = g.ys.iter().filter(|&(&x, &y)| (y - interp(x as f64, &lx, &ly)).abs() <= 2.0 * lw + 2.0).count();
        if (near as f64) < 0.5 * g.ys.len() as f64 {
            return true;
        }
    }
    false
}

/// The width in rows of a thin line with no band beside it (a picture with only a target line: band() gives the width
/// of a measurement's line): the median height of the run of drawn pixels at each seed of target_seeds, or 2 with no
/// seed.
pub fn line_width(t: &Tracer, seeds: &[(i64, f64)]) -> f64 {
    let Some(dbg) = &t.dbg else { return 2.0 };
    let h = t.height as i64;
    let mut hs = Vec::new();
    for &(x, y) in seeds {
        if x < 0 || x as usize >= t.width {
            continue;
        }
        let (mut a, mut e) = (round_int(y), round_int(y));
        if !(0 <= a && a < h) || !drawn(t, dbg, x, a) {
            continue;
        }
        while a > 0 && drawn(t, dbg, x, a - 1) {
            a -= 1;
        }
        while e < h - 1 && drawn(t, dbg, x, e + 1) {
            e += 1;
        }
        hs.push((e - a + 1) as f64);
    }
    if hs.is_empty() { 2.0 } else { median(&hs) }
}

/// What line_alone gives: the checks trace_curve and trace_gaps of a target line alone, the words of its ends out of
/// the grid (`out_words`, for 3 Save's note too) and the columns with no points (`drop`).
#[derive(Clone, Debug, PartialEq)]
pub struct Alone {
    pub checks: Vec<Check>,
    pub out_words: String,
    pub drop: BTreeSet<i64>,
}

/// The grid as line_alone sees it: the rows of the dB grid lines, the grid's top and bottom rows, its columns lo_c to
/// hi_c (of the crop) and its width `pw`, and the words of a column (from lo_c) and of an edge (-1 above, 1 below).
pub struct AloneGrid<'a> {
    pub rows: Vec<f64>,
    pub y0: f64,
    pub y1: f64,
    pub lo_c: i64,
    pub hi_c: i64,
    pub pw: f64,
    pub f1: f64,
    pub hz_at: &'a dyn Fn(usize) -> String,
}

/// "above" or "below" the grid.
pub fn out_of(side: i8) -> &'static str {
    if side < 0 { "above" } else { "below" }
}

/// The checks of a target line that is the curve of the result (find_target's tg; lw: its width). trace_curve: the
/// share of the grid's width with the line, MIN_TRACED and MIN_IN_GRID as for a measurement. The gaps of a dashed line
/// (ALONE_GAP or less) and the ends that find_target trims (target_ends, near the grid's edges) count as line; a part
/// at an end where the line goes out of the grid at its top or bottom (out_parts: the line touches the top or bottom dB
/// grid line where nothing is drawn past it, else the grid's first or last row) has no value, as for a measurement,
/// and the columns of EXIT_CUT before it have no points (drop). trace_gaps: the longest part with no line, ALONE_GAP; a
/// part out of the grid in the middle fails it.
pub fn line_alone(tg: &TargetLine, lw: f64, g: &AloneGrid) -> Alone {
    let (lo_c, hi_c, pw) = (g.lo_c, g.hi_c, g.pw);
    let n = 0.max(hi_c - lo_c) as usize;
    let mut cols: Vec<usize> = tg.ys.keys().filter(|&&x| lo_c <= x && x < hi_c).map(|&x| (x - lo_c) as usize).collect();
    let mut inside = vec![false; n];
    for &c in &cols {
        inside[c] = true;
    }
    for p in cols.windows(2) {
        // (the gaps of a dashed line)
        if (p[1] - p[0] - 1) as f64 <= ALONE_GAP * pw {
            for v in &mut inside[p[0]..p[1]] {
                *v = true;
            }
        }
    }
    // where the line touches the grid's top or bottom edge (the dB grid line where nothing is drawn past it)
    let mut touch = vec![f64::NAN; n];
    let lx: Vec<(i64, f64)> = tg.line.iter().filter(|&(&x, _)| lo_c <= x && x < hi_c).map(|(&x, &y)| (x, y)).collect();
    if !lx.is_empty() {
        let mut rows = g.rows.clone();
        rows.sort_by(f64::total_cmp);
        let (mut top_e, mut bot_e) = (g.y0, g.y1);
        if rows.len() >= 2 {
            let lmin = lx.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
            let lmax = lx.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max);
            if lmin >= rows[0] - 2.0 {
                top_e = rows[0];
            }
            if lmax <= rows[rows.len() - 1] + 2.0 {
                bot_e = rows[rows.len() - 1];
            }
        }
        for &(x, y) in &lx {
            touch[(x - lo_c) as usize] = if y - lw / 2.0 <= top_e + 1.5 {
                -1.0
            } else if y + lw / 2.0 >= bot_e - 1.5 {
                1.0
            } else {
                0.0
            };
        }
    }
    if let (Some(&first), Some(&last)) = (cols.first(), cols.last()) {
        // (the faded ends)
        let room = tg.fade + 3.max((TARGET_END * pw).ceil() as i64) + 2;
        if first as i64 <= room {
            for v in &mut inside[..first] {
                *v = true;
            }
        }
        if (n - 1 - last) as i64 <= room {
            for v in &mut inside[last..] {
                *v = true;
            }
        }
    }
    let (ends, middle) = out_parts(&inside, &touch, &[]);
    // the columns next to an end out of the grid (EXIT_CUT of the width): no points there (the line steep to the edge,
    // and follow() went onto gray text there: 2.70 dB at 3 points, out at the top at 14.8 kHz, 1000 px, PNG)
    let cut = 3.max((EXIT_CUT * pw).ceil() as i64) as usize;
    let mut drop = BTreeSet::new();
    for &(a, e, ..) in &ends {
        for &c in &cols {
            let hit = if a == 0 { c >= e && c < e + cut } else { c < a && c + cut >= a };
            if hit {
                drop.insert(c as i64 + lo_c);
            }
        }
    }
    cols.retain(|&c| !drop.contains(&(c as i64 + lo_c)));
    let share = |k: usize| if n == 0 { 0.0 } else { k as f64 / n as f64 };
    let got = share(inside.iter().filter(|&&v| v).count());
    let gone = share(ends.iter().chain(&middle).map(|q| q.1 - q.0).sum());
    let mid = share(middle.iter().map(|q| q.1 - q.0).sum());
    let pct = 100.min((got * 100.0) as i64);
    let curve_ok = got + gone >= MIN_TRACED && got + mid >= MIN_IN_GRID;
    let hz_at = g.hz_at;
    let words: Vec<String> = ends
        .iter()
        .map(|&(a, e, side, e0, e1)| {
            if a == 0 {
                let first = cols.iter().copied().find(|&c| c >= e).unwrap_or(e);
                format!(
                    "From {} to {}, the target curve goes {} the grid. Traced from {}.",
                    fmt_hz(g.f1),
                    hz_at(e1),
                    out_of(side),
                    hz_at(first)
                )
            } else {
                let last = cols.iter().copied().rfind(|&c| c < a).unwrap_or(a - 1);
                format!("At {}, the target curve goes {} the grid. Traced to {}.", hz_at(e0), out_of(side), hz_at(last))
            }
        })
        .collect();
    let words = sentences(&words.iter().map(String::as_str).collect::<Vec<_>>());
    let said = if curve_ok {
        format!("The target line is on {pct} % of the width of the grid.")
    } else {
        format!("Target curve covers only {pct}% of the grid width")
    };
    let mut checks = vec![Check { name: "trace_curve", ok: curve_ok, reason: sentences(&[&said, &words]) }];
    let on: Vec<usize> = (0..n).filter(|&i| inside[i]).collect();
    let gap = on.windows(2).map(|p| p[1] - p[0]).max().map_or(0, |d| d - 1);
    if let Some(&(a, e, side, ..)) = middle.first() {
        checks.push(Check {
            name: "trace_gaps",
            ok: false,
            reason: format!(
                "Between {} and {}, the target curve goes {} the grid and can't be traced",
                hz_at(a - 1),
                hz_at(e),
                out_of(side)
            ),
        });
    } else {
        let fine = gap as f64 <= ALONE_GAP * pw;
        // ("{n}-pixel": an adjective, the same form for one pixel)
        let reason = if fine {
            "All of the target line is traced.".to_owned()
        } else {
            format!("Missed a {gap}-pixel gap in the target curve")
        };
        checks.push(Check { name: "trace_gaps", ok: fine, reason });
    }
    Alone { checks, out_words: words, drop }
}

/// 3 Save's sentence for a target line alone with no end out of the grid: the first and the last traced frequency of
/// its points pts [(Hz, dB)], when one of them is not at its end of the frequency axis f1 to f2 (in the words of
/// fmt_hz); else "". (The line has no points under a label or where the website fades it, and the app makes no values
/// there. The real picture: 24.1 Hz to 18.5 kHz; its line shows from 20 Hz to 20 kHz.)
pub fn traced_range_words(pts: &[(f64, f64)], f1: f64, f2: f64) -> String {
    match (pts.first(), pts.last()) {
        (Some(&(a, _)), Some(&(b, _))) if fmt_hz(a) != fmt_hz(f1) || fmt_hz(b) != fmt_hz(f2) => {
            format!("Target traced from {} to {}", fmt_hz(a), fmt_hz(b))
        }
        _ => String::new(),
    }
}
