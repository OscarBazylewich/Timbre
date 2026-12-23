//! Tracing a curve (trace_core.Tracer's tracing part): a click on a curve takes the strongest drawn colour near it
//! and follows pixels of that colour column by column, both ways, into the selected curve; Trace automatically finds
//! a curve by itself (the most common strong colour spread across the graph, else the drawn line near the middle that
//! crosses the most of the graph) and traces it, then the next one into a new curve.
//!
//! How the follow works, column by column: it predicts the curve's row from its slope, takes the runs of matching
//! pixels near that row, and the line's middle weighted by how near each pixel's colour is to the curve's (so it can
//! fall between pixels). It steps over vertical grid lines, leaves out a run that is only a horizontal grid line,
//! and bridges gaps (longer ones when the line is dashed). A grey curve (most targets) takes only greyish pixels, and
//! none on the other curves traced. A trace that stops early is tried again as dashed, then with more colour
//! tolerance, each only while that setting isn't the user's.
//!
//! Everything is in picture pixels, x a column, y a row. JavaScript's rounding is kept (floor(v + 0.5)), and NumPy's
//! sums, so a trace matches 1.7.17's to the last bit.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::core_axes::{INK, Line, Tracer, distance, js_round, np_sum, py_max, py_min};
use crate::values::Setting;

/// A pixel whose channels differ by less than this is grey (measured on the sample graph as a JPEG of quality 50 and
/// 75: 99 % of the grey target's pixels under 14, 1 % of the orange and green lines' under 33). A curve's colour picked
/// from a JPEG may be tinted more: under GREY + 25 it is a grey curve, matched as plain grey.
pub const GREY: i64 = 20;
/// A pixel this colourful (its highest channel less its lowest) or more is a strong colour: Trace automatically looks
/// for curves among them, and a pick of one hue takes only them.
pub const STRONG: i64 = 70;
/// trace_at's words: a click outside the plot.
pub const CLICK_IN_GRAPH: &str = "Click a curve in the graph";
/// trace_at's words: nothing drawn within 4 px of the click.
pub const NO_CURVE_THERE: &str =
    "No curve found there. Scroll to zoom in on thin lines, then click directly on the curve.";
/// trace_at's words: a colour found, but no line of it to follow.
pub const CANT_FOLLOW: &str =
    "Couldn't follow the curve from there. Try clicking another spot on it, or increase Color tolerance.";
/// The tag's tooltip of Dashed or dotted line after a trace needed it.
pub const DASHED_NOTE: &str = "Dashed or dotted line: bridges gaps where tracing stopped";
/// auto_trace's words when every curve found is traced.
pub const NO_OTHER_CURVE: &str = "No other curve found. Click a curve to trace it manually.";
/// auto_trace's words when no curve is found at all.
pub const NO_CURVE_FOUND: &str = "No curve detected automatically. Click a curve to trace it manually.";

/// Trace automatically, in its search of any drawn line: a line in fewer of the graph's columns than this share is no
/// curve (a watermark's or a title's letters: 55 px of them came as a second curve).
const LEAST_COLUMNS: f64 = 0.10;
/// And so is one whose longest unbroken stretch from the start is under this share: it jumps from letter to letter.
/// (Both measured on 1500 drawn graphs, 5 clicks each: wrong traces 4625 -> 1643, true curves found 2126 -> 2339. A
/// dashed target of the sample graph is in 0.15 of the columns, its stretch 0.8.)
const LEAST_STRETCH: f64 = 0.25;

/// A followed curve: its row per column ({column: row}, columns in order).
pub type Followed = BTreeMap<i64, f64>;

/// Where Trace automatically starts: a column, a row, and the hue (one of 12) that the pick takes only, when the
/// start is a curve of a strong colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seed {
    pub x: i64,
    pub y: f64,
    pub hue: Option<i64>,
}

/// Each plot column's runs of pixels that match one colour (trace_core._matcher and _col_runs): rows `starts[i]` to
/// `ends[i]` of column x0 + i, both in order.
#[derive(Debug)]
pub struct ColumnRuns {
    x0: i64,
    starts: Vec<Vec<i64>>,
    ends: Vec<Vec<i64>>,
}

impl ColumnRuns {
    /// The runs of column x that reach into rows lo..=hi, each to its full length.
    fn reaching(&self, x: i64, lo: i64, hi: i64) -> Vec<(i64, i64)> {
        let Some(i) = usize::try_from(x - self.x0).ok().filter(|&i| i < self.starts.len()) else { return Vec::new() };
        let (a, e) = (&self.starts[i], &self.ends[i]);
        // (NumPy's searchsorted: the first run that ends at lo or after, the first that starts after hi)
        let first = e.partition_point(|&end| end < lo);
        let past = a.partition_point(|&start| start <= hi);
        (first..past).map(|k| (a[k], e[k])).collect()
    }
}

/// The colour matches kept for the picture's frame (trace_core's `_match`), in Tracer::cache: one ColumnRuns per
/// colour, tolerance, tint and frame, worked out at its first use.
#[derive(Default)]
pub struct Matches {
    kept: HashMap<MatchKey, Arc<ColumnRuns>>,
}

/// A colour match's key: the colour, the tolerance squared (its bits), the tint and the frame (x0, x1, y0, y1).
type MatchKey = ([u8; 3], u64, i64, [i64; 4]);

impl Matches {
    /// How many colour matches are kept.
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
}

/// How colourful a colour is: its highest channel less its lowest.
pub fn chroma(c: [u8; 3]) -> i64 {
    i64::from(*c.iter().max().unwrap_or(&0)) - i64::from(*c.iter().min().unwrap_or(&0))
}

/// A colour's hue in twelve bins of 30° (0 to 11, round the circle): trace_core.hue_bin and hue_bins, which give the
/// same bins.
pub fn hue_bin(c: [u8; 3]) -> i64 {
    let (r, g, b) = (i64::from(c[0]), i64::from(c[1]), i64::from(c[2]));
    let angle = (3f64.sqrt() * (g - b) as f64).atan2((2 * r - g - b) as f64);
    (js_round(angle / (std::f64::consts::PI / 6.0)) as i64).rem_euclid(12)
}

/// A run without the grid line rows at its ends (a curve crossing or running along a grid line), while it is
/// thicker than the line.
pub fn trim(r: (i64, i64), t: i64, lines: &[Line]) -> (i64, i64) {
    let (mut a, mut b) = r;
    for l in lines {
        if b - a < t {
            break;
        }
        if l.a <= a && a <= l.b && l.b < b {
            a = l.b + 1;
        }
        if l.a <= b && b <= l.b && l.a > a {
            b = l.a - 1;
        }
    }
    (a, b)
}

/// Whether a run is no more than one of these grid lines (thinner than t).
pub fn on_grid_only(r: (i64, i64), t: f64, lines: &[Line]) -> bool {
    lines.iter().any(|l| r.0 >= l.a - 1 && r.1 <= l.b + 1 && ((r.1 - r.0 + 1) as f64) < t)
}

impl Tracer {
    /// The strongest drawn colour within 4 px of a click (None: nothing drawn there; the first strongest in reading
    /// order). hue: only strong pixels of that hue (Trace automatically: where its curve crosses another, the other's
    /// colour may be the stronger one there).
    pub fn pick_colour(&self, x: i64, y: i64, hue: Option<i64>) -> Option<[u8; 3]> {
        let (px, dbg) = (self.px.as_ref()?, self.dbg.as_ref()?);
        let (w, h) = (self.width as i64, self.height as i64);
        let (x0, x1, y0, y1) = ((x - 4).max(0), (x + 5).min(w), (y - 4).max(0), (y + 5).min(h));
        if x0 >= x1 || y0 >= y1 {
            return None;
        }
        let mut best: Option<(u32, usize, usize)> = None;
        for yy in y0 as usize..y1 as usize {
            for xx in x0 as usize..x1 as usize {
                let mut d = dbg[yy * self.width + xx];
                if let Some(hb) = hue {
                    let p = px.at(xx, yy);
                    if !(chroma(p) >= STRONG && hue_bin(p) == hb) {
                        d = 0;
                    }
                }
                if best.is_none_or(|b| d > b.0) {
                    best = Some((d, xx, yy));
                }
            }
        }
        let (d, bx, by) = best?;
        (d > INK * INK).then(|| px.at(bx, by))
    }

    /// For colour c: each plot column's runs of matching pixels, from the cache or worked out once. tol2: the
    /// tolerance squared. A grey colour (under GREY + 25) is matched as plain grey, and only by greyish pixels (tint:
    /// how much more than GREY a pixel may be tinted: follow()'s).
    fn matcher(&mut self, c: [u8; 3], tol2: f64, tint: i64) -> Option<Arc<ColumnRuns>> {
        let frame = self.frame?;
        let key = (c, tol2.to_bits(), tint, [frame.x0, frame.x1, frame.y0, frame.y1]);
        if let Some(m) = self.cache.get::<Matches>().kept.get(&key) {
            return Some(m.clone());
        }
        let px = self.px.clone()?;
        let grey = chroma(c) < GREY + 25;
        let c2 = if grey {
            let sum: u32 = c.iter().map(|&v| u32::from(v)).sum();
            [(f64::from(sum) / 3.0).round_ties_even() as u8; 3]
        } else {
            c
        };
        let (w, h) = (self.width as i64, self.height as i64);
        let (xa, xb) = (frame.x0.max(0), (frame.x1 + 1).min(w));
        let (ya, yb) = (frame.y0.max(0), (frame.y1 + 1).min(h));
        let n = (xb - xa).max(0) as usize;
        let (mut starts, mut ends) = (vec![Vec::new(); n], vec![Vec::new(); n]);
        let mut open: Vec<Option<i64>> = vec![None; n];
        // (a frame beside the picture has no columns on it)
        for y in (ya..yb).filter(|_| n > 0) {
            let row = (y * w + xa) as usize * 3;
            for (i, p) in px.data[row..row + n * 3].as_chunks::<3>().0.iter().enumerate() {
                let ok = f64::from(distance(p, c2)) <= tol2 && (!grey || chroma(*p) < GREY + tint);
                match (ok, open[i]) {
                    (true, None) => open[i] = Some(y),
                    (false, Some(s)) => {
                        starts[i].push(s);
                        ends[i].push(y - 1);
                        open[i] = None;
                    }
                    _ => {}
                }
            }
        }
        for (i, s) in open.into_iter().enumerate() {
            if let Some(s) = s {
                starts[i].push(s);
                ends[i].push(yb - 1);
            }
        }
        let m = Arc::new(ColumnRuns { x0: xa, starts, ends });
        let kept = &mut self.cache.get::<Matches>().kept;
        // (a bound on what is kept, as 1.7.17's: the results don't depend on it)
        if kept.len() > 60 {
            kept.clear();
        }
        kept.insert(key, m.clone());
        Some(m)
    }

    /// Runs of pixels matching colour c in column x that reach into rows lo..hi (within the plot), each to its full
    /// length. tol2: the tolerance squared.
    pub fn runs(&mut self, x: i64, lo: f64, hi: f64, c: [u8; 3], tol2: f64, tint: i64) -> Vec<(i64, i64)> {
        let Some(frame) = self.frame else { return Vec::new() };
        let (lo, hi) = (frame.y0.max(lo.floor() as i64), frame.y1.min(hi.ceil() as i64));
        if lo > hi {
            return Vec::new();
        }
        self.matcher(c, tol2, tint).map_or_else(Vec::new, |m| m.reaching(x, lo, hi))
    }

    /// Whether a run has drawn pixels right above and below it (pixels of two other lines blending into each other
    /// there; a curve's own pixels are edged by the background).
    pub fn between_lines(&self, x: i64, r: (i64, i64)) -> bool {
        let Some(dbg) = &self.dbg else { return false };
        let (a, b) = (r.0 - 1, r.1 + 1);
        let at = |y: i64| dbg[y as usize * self.width + x as usize];
        a >= 0
            && b < self.height as i64
            && x >= 0
            && (x as usize) < self.width
            && at(a) > INK * INK
            && at(b) > INK * INK
    }

    /// The middle of a run, weighted by how near each pixel's colour is to the curve's (anti-aliased edges count
    /// part-way), with a pixel more at each end within the plot.
    pub fn centre(&self, x: i64, r: (i64, i64), c: [u8; 3]) -> f64 {
        let (Some(px), Some(frame)) = (&self.px, self.frame) else { return (r.0 + r.1) as f64 / 2.0 };
        if x < 0 || x as usize >= self.width {
            return (r.0 + r.1) as f64 / 2.0;
        }
        let dc = (distance(&self.bg, c).max(1) as f64).sqrt();
        let (lo, hi) = (frame.y0.max(r.0 - 1).max(0), frame.y1.min(r.1 + 1).min(self.height as i64 - 1));
        let k: Vec<f64> = (lo..=hi)
            .map(|y| {
                let v = 1.0 - f64::from(distance(&px.at(x as usize, y as usize), c)).sqrt() / dc;
                if v > 0.0 { v } else { 0.0 }
            })
            .collect();
        let w = np_sum(&k);
        if w != 0.0 {
            let weighted: Vec<f64> = (lo..=hi).zip(&k).map(|(y, k)| y as f64 * k).collect();
            np_sum(&weighted) / w
        } else {
            (r.0 + r.1) as f64 / 2.0
        }
    }

    /// The curve of colour c through column x0, row y0, followed both ways (None: no line of that colour there).
    /// dashed, tol: in place of the boxes' values (tol: Color tolerance, squared for the match). tint: for a grey
    /// curve in a picture with no coloured curve, how much more than GREY its pixels may be tinted (a JPEG tints a
    /// grey line on a cream background's grid line by the background's own tint).
    pub fn follow(
        &mut self,
        x0: i64,
        y0: f64,
        c: [u8; 3],
        dashed: Option<bool>,
        tol: Option<f64>,
        tint: i64,
    ) -> Option<Followed> {
        let dashed = dashed.unwrap_or(self.v.dashed);
        // (Python's x ** 2: the C library's pow, also for a tolerance with a fraction)
        let tol2 = tol.unwrap_or(self.v.tol as f64).powf(std::hint::black_box(2.0));
        let b = self.frame?;
        let m = self.matcher(c, tol2, tint)?;
        let this = &*self;
        let box_h = (b.y1 - b.y0) as f64;
        let runs = |x: i64, lo: f64, hi: f64| {
            let (lo, hi) = (b.y0.max(lo.floor() as i64), b.y1.min(hi.ceil() as i64));
            if lo > hi { Vec::new() } else { m.reaching(x, lo, hi) }
        };
        let mut start: Vec<(i64, i64)> =
            runs(x0, y0 - 6.0, y0 + 6.0).into_iter().filter(|r| ((r.1 - r.0) as f64) < box_h * 0.5).collect();
        if start.is_empty() {
            return None;
        }
        let off = |r: &(i64, i64)| ((r.0 + r.1) as f64 / 2.0 - y0).abs();
        start.sort_by(|p, q| off(p).total_cmp(&off(q)));
        // (the line's thickness)
        let t = (start[0].1 - start[0].0 + 1).clamp(1, 12);
        let mut got = Followed::new();
        got.insert(x0, this.centre(x0, start[0], c));
        let width = b.x1 - b.x0;
        let max_gap = if dashed {
            40.max((width as f64 * 0.06).round_ties_even() as i64)
        } else {
            12.max((width as f64 * 0.025).round_ties_even() as i64)
        };
        // the grid lines drawn in the curve's own colour: only a run on one of them can be just the grid line (a curve
        // lying on a pale grid line of another colour was skipped there: a cut in the trace); in the grid lines' own
        // colour, a run that is only a grid line is never the curve (in a dashed curve's gaps the trace otherwise slid
        // along the grid line)
        let step = (width >> 6).max(1);
        let same: Vec<Line> = match &this.px {
            Some(px) => this
                .h_lines
                .iter()
                .filter(|l| {
                    let row = js_round(l.pos) as usize;
                    let hits = (b.x0..=b.x1)
                        .step_by(step as usize)
                        .filter(|&gx| gx >= 0 && (gx as usize) < px.width && row < px.height)
                        .filter(|&gx| f64::from(distance(&px.at(gx as usize, row), c)) <= tol2)
                        .count();
                    hits > 40
                })
                .copied()
                .collect(),
            None => Vec::new(),
        };
        let grid_same = !same.is_empty();
        let mut on_v = vec![false; this.width + 2];
        for l in &this.v_lines {
            let (from, to) = ((l.a - 1).max(0) as usize, ((l.b + 2).max(0) as usize).min(on_v.len()));
            for slot in on_v.iter_mut().take(to).skip(from) {
                *slot = true;
            }
        }
        // the other curves traced: a run on one of them is that curve's, not this one's. Where a dashed grey target
        // crossed or neared them, their softened or smeared edges passed for grey and the trace went off along them;
        // now it's a gap there, bridged (only for a grey curve: coloured ones are kept apart by their colours, and the
        // right channel running beside the left was cut where they touched)
        let others: Vec<&[f64]> = if chroma(c) < GREY + 25 {
            this.curves
                .iter()
                .enumerate()
                .filter(|(i, o)| *i != this.cur && o.has_data())
                .map(|(_, o)| &o.ys[..])
                .collect()
        } else {
            Vec::new()
        };
        let mine_at = |x: i64, r: (i64, i64)| {
            !others
                .iter()
                .any(|o| o.get(x as usize).is_some_and(|&v| (r.0 - t - 1) as f64 <= v && v <= (r.1 + t + 1) as f64))
        };
        let (keep, gain) = if dashed { (0.8, 0.2) } else { (0.6, 0.4) };
        for direction in [-1i64, 1] {
            let (mut y_prev, mut x_prev, mut slope, mut gap) = (got[&x0], x0, 0.0f64, 0i64);
            let mut x = x0 + direction;
            while b.x0 <= x && x <= b.x1 {
                let pred = y_prev + slope * (x - x_prev) as f64;
                // (a dashed curve's long gaps: it may bend a lot before the next dash, so the window grows with the gap)
                let gap_room = if dashed {
                    gap.min(12) as f64 + py_min(30.0, (gap * gap) as f64 * 0.015)
                } else {
                    (gap * 2) as f64
                };
                let win = (4 + t * 2) as f64 + gap_room + slope.abs() * if dashed { 3.0 } else { 2.0 };
                // (a vertical grid line: stepped over; a curve crossing it can cut it in two)
                if on_v.get(x as usize) == Some(&true) {
                    gap += 1;
                    x += direction;
                    continue;
                }
                let cand = runs(x, pred - win, pred + win);
                // (one not found as a grid line)
                if cand.iter().any(|r| (r.1 - r.0) as f64 > box_h * 0.5) {
                    gap += 1;
                    x += direction;
                    continue;
                }
                let (mut best, mut bd) = (None, f64::INFINITY);
                for &r0 in &cand {
                    if !others.is_empty() && !mine_at(x, r0) {
                        continue;
                    }
                    // (just the grid line: the curve is elsewhere)
                    if (t > 2 || grid_same) && on_grid_only(r0, if grid_same { f64::INFINITY } else { t as f64 }, &same)
                    {
                        continue;
                    }
                    // (a blend of two other lines that touch: it can look like this curve's colour)
                    if t >= 2 && r0.1 == r0.0 && this.between_lines(x, r0) {
                        continue;
                    }
                    let r = trim(r0, t, &same);
                    let d = if pred < r.0 as f64 {
                        r.0 as f64 - pred
                    } else if pred > r.1 as f64 {
                        pred - r.1 as f64
                    } else {
                        0.0
                    };
                    if d < bd {
                        (bd, best) = (d, Some(r));
                    }
                }
                let Some(r) = best.filter(|_| bd <= win) else {
                    gap += 1;
                    if gap > max_gap {
                        break;
                    }
                    x += direction;
                    continue;
                };
                let y = this.centre(x, r, c);
                slope = py_max(-8.0, py_min(8.0, keep * slope + gain * (y - y_prev) / (x - x_prev) as f64));
                got.insert(x, y);
                (y_prev, x_prev, gap) = (y, x, 0);
                x += direction;
            }
        }
        Some(got)
    }

    /// A click on a curve (column x, row y): followed and put into the selected curve (hue: Trace automatically's
    /// colour, see pick_colour). A trace that stops early is tried again as dashed, then with Color tolerance × 1.4,
    /// each only while that setting isn't the user's; a better try sets it (with its note). Returns the status line's
    /// message.
    pub fn trace_at(&mut self, x: f64, y: f64, hue: Option<i64>) -> String {
        let (x, y) = (js_round(x) as i64, js_round(y) as i64);
        let Some(b) = self.frame.filter(|_| self.has_image() && self.cur < self.curves.len()) else {
            return CLICK_IN_GRAPH.to_owned();
        };
        if x < b.x0 || x > b.x1 || y < b.y0 - 6 || y > b.y1 + 6 {
            return CLICK_IN_GRAPH.to_owned();
        }
        let Some(c) = self.pick_colour(x, y, hue) else { return NO_CURVE_THERE.to_owned() };
        // start from the nearest pixel of that colour: a click on a dash's pale end or in a gap between dashes has none
        // in its own column
        // (squared as a float: a whole number's square overflows past about 3e9)
        let tol2 = (self.v.tol as f64) * (self.v.tol as f64);
        let (mut sd, mut sx, mut sy) = (f64::INFINITY, x, y);
        if let Some(px) = &self.px {
            for dy in -4..=4i64 {
                for dx in -4..=4i64 {
                    let (xx, yy) = (x + dx, y + dy);
                    if xx < b.x0 || xx > b.x1 || yy < b.y0 || yy > b.y1 || xx < 0 || yy < 0 {
                        continue;
                    }
                    if xx as usize >= px.width || yy as usize >= px.height {
                        continue;
                    }
                    if f64::from(distance(&px.at(xx as usize, yy as usize), c)) > tol2 {
                        continue;
                    }
                    if ((dx * dx + dy * dy) as f64) < sd {
                        (sd, sx, sy) = ((dx * dx + dy * dy) as f64, xx, yy);
                    }
                }
            }
        }
        let y0 = sy.max(b.y0).min(b.y1) as f64;
        let mut got = self.follow(sx, y0, c, None, None, 0);
        let span = |g: &Option<Followed>| {
            g.as_ref().and_then(|g| Some(g.last_key_value()?.0 - g.first_key_value()?.0)).unwrap_or(0) as f64
        };
        let full = (b.x1 - b.x0) as f64 * 0.6;
        let mut retried = "";
        if self.ta.enabled && got.is_some() && span(&got) < full {
            // (a trace that stops early: tried again as dashed, then with more colour tolerance)
            let dashed_now = self.v.dashed;
            let mut tries: Vec<(bool, Option<i64>, &str)> = Vec::new();
            if !dashed_now && !self.is_your_value(Setting::Dashed) {
                tries.push((true, None, "dashed"));
            }
            if !self.is_your_value(Setting::Tol) {
                let tol = 128.min((js_round(self.v.tol as f64 * 1.4 / 5.0) as i64).saturating_mul(5));
                tries.push((dashed_now || !self.is_your_value(Setting::Dashed), Some(tol), "tol"));
            }
            for (dashed, tol, why) in tries {
                let g = self.follow(sx, y0, c, Some(dashed), tol.map(|t| t as f64), 0);
                if g.is_some() && span(&g) > span(&got) * 1.3 {
                    (got, retried) = (g, why);
                    if dashed && !dashed_now {
                        self.v.dashed = true;
                        self.ta.dashed_found = true;
                        self.ta.notes.dashed = Some(DASHED_NOTE.to_owned());
                    }
                    if let Some(tol) = tol {
                        self.v.tol = tol;
                        self.ta.auto.tol = Some(tol);
                        self.ta.notes.tol = Some(format!(
                            "Color tolerance {tol}: increased because the curve's color varies more than expected"
                        ));
                    }
                    if span(&got) >= full {
                        break;
                    }
                }
            }
        }
        let Some(got) = got.filter(|g| g.len() >= 3) else { return CANT_FOLLOW.to_owned() };
        self.push_undo();
        self.user_edit(None);
        let cur = self.cur;
        let ys = &mut self.curves[cur].ys;
        for (&gx, &gy) in &got {
            if let Some(slot) = ys.get_mut(gx as usize) {
                *slot = gy;
            }
        }
        self.curves[cur].colour = Some(c);
        let span = (got.last_key_value().map_or(0, |k| *k.0) - got.first_key_value().map_or(0, |k| *k.0)) as f64;
        let short = span < (b.x1 - b.x0) as f64 * 0.6 && !self.v.dashed;
        format!(
            "Traced {} px{}.{}",
            got.len(),
            match retried {
                "dashed" => " (dashed line)",
                "tol" => " (higher color tolerance)",
                _ => "",
            },
            if short {
                " Stopped early: for dashed or dotted lines, enable \u{201c}Dashed or dotted line\u{201d} and click again; otherwise click the untraced section."
            } else {
                " Click another section to extend, or use Draw / Erase for touch-ups."
            }
        )
    }

    /// A place to start Trace automatically: the most common strong colour spread across the graph (not one already
    /// traced, nor a hue beside one), else the drawn line near the middle that crosses the most of the graph (the
    /// thickest one was often a watermark's or a title's letters). skip: the curve being traced into, which doesn't
    /// count as traced (None: every curve counts, as when a new one is to be added).
    pub fn auto_seed(&mut self, skip: Option<usize>) -> Option<Seed> {
        let b = self.frame?;
        let (px, dbg) = (self.px.clone()?, self.dbg.clone()?);
        let (w, h) = (self.width as i64, self.height as i64);
        let mid = (b.x0 + b.x1) >> 1;
        let others: Vec<(Vec<f64>, Option<[u8; 3]>)> = self
            .curves
            .iter()
            .enumerate()
            .filter(|(i, c)| Some(*i) != skip && c.has_data())
            .map(|(_, c)| (c.ys.clone(), c.colour))
            .collect();
        let taken =
            |x: i64, y: f64| others.iter().any(|(ys, _)| ys.get(x as usize).is_some_and(|&v| (v - y).abs() < 6.0));
        let taken_hue: Vec<i64> = others.iter().filter_map(|(_, c)| c.map(hue_bin)).collect();
        let width = b.x1 - b.x0;
        // (every second pixel of the plot, rows outer: NumPy's order)
        let (ya, yb, xa, xb) = (b.y0.max(0), (b.y1 + 1).min(h), b.x0.max(0), (b.x1 + 1).min(w));
        let mut strong: Vec<(i64, i64, i64)> = Vec::new();
        for y in (ya..yb).step_by(2) {
            for x in (xa..xb).step_by(2) {
                let p = px.at(x as usize, y as usize);
                if chroma(p) >= STRONG && dbg[y as usize * self.width + x as usize] >= INK * INK {
                    strong.push((x, y, hue_bin(p)));
                }
            }
        }
        if !strong.is_empty() {
            // (a curve already traced: its hue and the ones beside it, as a JPEG shifts a line's hue a little; and its
            // pixels: a stretch of it seen as another hue was taken for a new curve and traced again)
            let near_taken: HashSet<i64> =
                taken_hue.iter().flat_map(|hb| [-1, 0, 1].map(|d| (hb + d).rem_euclid(12))).collect();
            let free: Vec<bool> = strong.iter().map(|&(x, y, _)| !taken(x, y as f64)).collect();
            let mut best: Option<(usize, Vec<usize>, i64)> = None;
            for hb in 0..12 {
                let sel: Vec<usize> = (0..strong.len()).filter(|&k| strong[k].2 == hb && free[k]).collect();
                if sel.is_empty() || near_taken.contains(&hb) {
                    continue;
                }
                let cols = sel.iter().map(|&k| strong[k].0 >> 3).collect::<HashSet<_>>().len();
                // (a curve's colour spreads across the graph: a logo or a label in a strong colour doesn't)
                if (cols * 8) as f64 > width as f64 * 0.3 && best.as_ref().is_none_or(|b| sel.len() > b.0) {
                    best = Some((sel.len(), sel[..sel.len().min(400)].to_vec(), hb));
                }
            }
            if let Some((n, firsts, hb)) = best
                && n as f64 > width as f64 * 0.3
            {
                let mut pts: Vec<(i64, i64)> = firsts.iter().map(|&k| (strong[k].0, strong[k].1)).collect();
                pts.sort_by_key(|p| (p.0 - mid).abs());
                return Some(Seed { x: pts[0].0, y: pts[0].1 as f64, hue: Some(hb) });
            }
        }
        // no curve in a strong colour: drawn runs near the middle, each followed; the one that crosses the most of the
        // graph wins
        let box_h = (b.y1 - b.y0) as f64;
        let mut cand: Vec<(i64, f64, i64)> = Vec::new();
        let step = 1.max(js_round(width as f64 / 80.0) as i64);
        for k in 0..60i64 {
            let x = mid + if k % 2 == 1 { 1 } else { -1 } * ((k + 1) / 2) * step;
            if x < b.x0 || x > b.x1 || x < 0 || x >= w {
                continue;
            }
            let drawn = |y: i64| dbg[y as usize * self.width + x as usize] > INK * INK;
            let mut y = ya;
            while y < yb {
                if !drawn(y) {
                    y += 1;
                    continue;
                }
                let a = y;
                while y + 1 < yb && drawn(y + 1) {
                    y += 1;
                }
                let e = y;
                y += 1;
                let ln = e - a + 1;
                let mid_row = (a + e) as f64 / 2.0;
                if 2 <= ln
                    && (ln as f64) < box_h * 0.5
                    && !self.h_lines.iter().any(|l| a >= l.a - 1 && e <= l.b + 1)
                    && !taken(x, mid_row)
                {
                    cand.push((x, mid_row, ln));
                }
            }
        }
        cand.sort_by_key(|s| -s.2);
        // (seen: lines already followed; a run on one is the same line again)
        let (mut best, mut tries, mut seen): (Option<(Seed, i64, i64)>, usize, Vec<Followed>) = (None, 0, Vec::new());
        for (sx, sy, len) in cand {
            if tries >= 40 {
                break;
            }
            if seen.iter().any(|g| g.get(&sx).is_some_and(|gy| (gy - sy).abs() <= len as f64 / 2.0 + 3.0)) {
                continue;
            }
            let Some(c) = self.pick_colour(sx, js_round(sy) as i64, None) else { continue };
            let Some(g) = self.follow(sx, sy, c, Some(true), None, 0).filter(|g| g.len() >= 3) else { continue };
            // its width: only the unbroken stretch from the seed (a trace that jumped from a title's letters onto a
            // curve of a similar colour isn't the title's)
            let xs: Vec<i64> = g.keys().copied().collect();
            let span = match xs.iter().position(|&k| k == sx) {
                Some(at) => {
                    let joined =
                        |i: usize, j: usize| (g[&xs[j]] - g[&xs[i]]).abs() <= 12.0 + (xs[j] - xs[i]).abs() as f64;
                    let (mut lo, mut hi) = (at, at);
                    while lo > 0 && joined(lo, lo - 1) {
                        lo -= 1;
                    }
                    while hi + 1 < xs.len() && joined(hi, hi + 1) {
                        hi += 1;
                    }
                    xs[hi] - xs[lo]
                }
                None => 0,
            };
            if (g.len() as f64) < width as f64 * LEAST_COLUMNS || (span as f64) < width as f64 * LEAST_STRETCH {
                seen.push(g);
                continue;
            }
            // (only lines wide enough count: letters took all 40 tries before the curve's turn)
            tries += 1;
            // (not another curve again)
            let mine = g.iter().filter(|&(&gx, &gy)| !taken(gx, gy)).count() as f64 / g.len() as f64;
            // (as wide as the best so far: the stronger colour wins, not a pale halo of it or a grid line's grey)
            let ink = distance(&c, self.bg) as i64;
            seen.push(g);
            if mine > 0.5
                && best.as_ref().is_none_or(|(_, bspan, bink)| {
                    span as f64 > *bspan as f64 * 1.1 || (span as f64 > *bspan as f64 * 0.9 && ink > *bink)
                })
            {
                best = Some((Seed { x: sx, y: sy, hue: None }, span, ink));
            }
        }
        best.map(|b| b.0)
    }

    /// Trace automatically: a curve found and followed; again for the next one, in a new curve (6 at most). Returns
    /// the status line's message.
    pub fn auto_trace(&mut self) -> String {
        if !self.has_image() {
            return String::new();
        }
        let more = self.curves.get(self.cur).is_some_and(|c| c.has_data());
        if more && self.curves.len() >= crate::core_axes::MAX_CURVES {
            return format!(
                "Auto-trace limit reached ({} curves). Use Add a curve to trace more.",
                crate::core_axes::MAX_CURVES
            );
        }
        let Some(s) = self.auto_seed(if more { None } else { Some(self.cur) }) else {
            return if self.curves.iter().any(|c| c.has_data()) { NO_OTHER_CURVE } else { NO_CURVE_FOUND }.to_owned();
        };
        if more {
            self.add_curve();
        }
        self.trace_at(s.x as f64, s.y, s.hue)
    }
}
