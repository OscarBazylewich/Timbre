//! The band's rules that keep or leave out rows and columns (trace_auto's band parts): the rows of each column that
//! continue the band (_continued, with comes_in and edge_slope), and the columns band() leaves out: a channel lost on
//! a stretch (lost_channel), text that touches the curve at a steep part (flat_beside_steep, line_edge), the faded
//! ends (faded_ends), a part of 1 or 2 columns between gaps (short_parts), a steep line that goes out of the grid
//! (steep_exit); and where the website stops drawing a curve (grid_edges).
//!
//! The band's arrays run over its columns (NaN where there is no curve); rows are the picture's.

use std::collections::BTreeMap;

use super::band::Limits;
use super::band_np::{Mask, median, polyfit};
use super::plot::runs;
use crate::core_axes::{py_max, py_min};

/// Of the grid's width: the longest part with no curve (trace_gaps; lost_channel closes shorter gaps).
pub const MAX_GAP: f64 = 0.01;
/// Two lines of the band this far apart, in dB, that become one line: lost_channel leaves those columns out (nearer
/// lines: the error of the middle is under half of that); with no dB axis, LOST_APART of the grid's width (about 0.8
/// dB on a website's usual 40 dB axis). And at least 1.5 line widths (two lines, not one line's edge).
pub const LOST_DB: f64 = 1.0;
pub const LOST_APART: f64 = 0.008;
/// lost_channel_run: a line of the band is level when its middle moves this many rows or less from one column to the
/// next (over up to LEVEL_BACK columns), and the other line moves this much more.
pub const LEVEL_MOVE: f64 = 0.5;
pub const LEVEL_BACK: usize = 12;
/// (and a line that was there for under NEAR_PIECE_PX columns and is lost for this many times as many is no
/// channel, level or not: a piece of a grid line or of the target line. Measured on 1500 look-alikes: 3 gave one curve
/// 1.16 dB off with all checks passed, 10 read 2 fewer than 5)
pub const LONG_LOST: usize = 5;
/// A near piece of the band's colour that band() keeps is at least this many pixels wide (band's NEAR_PIECE_PX).
pub const NEAR_PIECE_PX: usize = 20;
/// flat_beside_steep(): where the band has under TEXT_RUNS lines, the flat edge is text only when it is flat for
/// TEXT_FLAT columns (a JPEG makes a steep line's edge level for 3 columns, and a channel at its dip beside a steep one
/// is level for 3 to 4: on 1500 look-alikes 20 more were read with none wrong; with TEXT_FLAT for all columns, a
/// letter's edge of 4 columns on the steep peaks was not found, 0.8 dB off, 1396 px).
pub const TEXT_FLAT: usize = 5;

/// Lines of the band that were no channel: {column: 0 or 1 (the first or the last line)}.
pub type Level = BTreeMap<usize, usize>;

/// The band's lines at each column: its top and bottom edge, the count of lines (runs of rows), and the middles of
/// the first and the last line (c1 = c2 with one line).
#[derive(Clone, Copy, Debug)]
pub struct Lines<'a> {
    pub top: &'a [f64],
    pub bot: &'a [f64],
    pub runs: &'a [usize],
    pub c1: &'a [f64],
    pub c2: &'a [f64],
}

/// The band's lines that flat_beside_steep looks at (band()'s runs, first, c1, c2): the count of lines, the bottom
/// edge of the first line and the middles of the first and the last.
#[derive(Clone, Copy, Debug)]
pub struct BandLines<'a> {
    pub runs: &'a [usize],
    pub first: &'a [f64],
    pub c1: &'a [f64],
    pub c2: &'a [f64],
}

/// A column kept by _continued: (column, first row kept, last row kept, top of the run that holds the first, bottom
/// of the run that holds the last).
pub type Kept = (i64, i64, i64, i64, i64);

/// A run that does not continue the band, column by column: [(column, start, end)], and whether it is done (kept).
type Track = (Vec<(i64, i64, i64)>, bool);

/// The solid rows of each column that continue the band (_continued): a run of rows stays when it overlaps the rows
/// of the band in the last `memory` columns before it (moved by the band's slope, plus 2 rows and half the slope), and
/// only its part within them; at the first column, and after a column with no run that continues, all runs stay. A
/// run that does not continue the band but continues itself (in each next column) for `long` columns is a line too
/// (the other channel, after a faded end or a break): it stays from its first column. Done from the left and from the
/// right: a row stays when it stays both ways. Text that touches the curve starts a new run in a column beside the
/// band, or makes a run longer than the band's rows, for a letter's width only: it goes. Each edge of the band that
/// moves steadily (edge_slope) also stays with its own slope: where one channel is steep and the other is not, the
/// slope of the edge that moved less cut the steep channel off (a real screen copy: a channel lost on 6 and 14
/// columns at 12 to 19 kHz). A run that comes into the grid at its top or bottom edge (`edges`: those rows of solid;
/// None: the first and last row) and moves away from it is a line too (comes_in).
pub fn continued(solid: &Mask, memory: usize, long: usize, edges: Option<(f64, f64)>) -> Mask {
    let (w, h) = (solid.w, solid.h);
    let edges = edges.unwrap_or((0.0, h as f64 - 1.0));
    let columns: Vec<Vec<(usize, usize)>> = (0..w).map(|x| runs(&solid.column(x))).collect();
    let mut both = Mask { w, h, data: vec![true; w * h] };
    for way in [1i64, -1] {
        let mut ok = Mask::new(w, h);
        let mut last: Vec<Kept> = Vec::new();
        // (runs that do not continue the band, each [(column, start, end)] in sequence, and whether it is done)
        let mut tracks: Vec<Track> = Vec::new();
        let order: Vec<usize> = if way == 1 { (0..w).collect() } else { (0..w).rev().collect() };
        for x in order {
            let xi = x as i64;
            let rs: Vec<(i64, i64)> = columns[x].iter().map(|&(a, b)| (a as i64, b as i64)).collect();
            tracks.retain(|(tr, _)| tr.last().is_some_and(|c| c.0 == xi - way));
            if rs.is_empty() {
                continue;
            }
            last.retain(|q| (xi - q.0).abs() <= memory as i64);
            let s = if last.len() >= 2 {
                // the slope (rows for each column to the right): of the edge that moved less (a line that goes or
                // comes back moves the other edge)
                let ((xa, aa, ba, _, _), (xb, ab, bb, _, _)) = (last[last.len() - 2], last[last.len() - 1]);
                let (st, sb) = ((ab - aa) as f64 / (xb - xa) as f64, (bb - ba) as f64 / (xb - xa) as f64);
                if sb.abs() < st.abs() { sb } else { st }
            } else {
                0.0
            };
            let g = 2.0 + 0.5 * s.abs();
            let mut keep: Vec<(i64, i64)> = Vec::new();
            if !last.is_empty() {
                // (the rows that the middle moves from one column to the next, on this way)
                let step = s * way as f64;
                let mut lo = last.iter().map(|q| q.1 as f64 + s * (xi - q.0) as f64).fold(f64::INFINITY, py_min)
                    + py_min(0.0, step)
                    - g;
                let mut hi = last.iter().map(|q| q.2 as f64 + s * (xi - q.0) as f64).fold(f64::NEG_INFINITY, py_max)
                    + py_max(0.0, step)
                    + g;
                for (k, sign) in [(3usize, -1), (4, 1)] {
                    if let Some(e) = edge_slope(&last, k, xi) {
                        if sign < 0 {
                            lo = py_min(lo, e.0 - e.1);
                        } else {
                            hi = py_max(hi, e.0 + e.1);
                        }
                    }
                }
                keep = rs
                    .iter()
                    .filter(|&&(a, b)| (b - 1) as f64 >= lo && a as f64 <= hi)
                    .map(|&(a, b)| (a.max(lo.ceil() as i64), (b - 1).min(hi.floor() as i64) + 1))
                    .filter(|&(a, b)| b > a)
                    .collect();
            }
            if keep.is_empty() {
                keep = rs.clone();
            }
            for &(a, b) in &keep {
                for y in a..b {
                    ok.set(x, y as usize, true);
                }
            }
            // the runs (or parts) left out: each continues a track of the column before, or starts one
            for &(a, b) in &rs {
                let part: Vec<(i64, i64)> = if !keep.iter().any(|&(ka, kb)| ka < b && a < kb) {
                    vec![(a, b)]
                } else {
                    [(a, keep[0].0), (keep[keep.len() - 1].1, b)]
                        .into_iter()
                        .filter(|&(p, q)| q - p > 0 && a <= p && q <= b)
                        .collect()
                };
                for (p, q) in part {
                    // (a track continues where the whole run touches its rows, not only the part left out: where
                    // edge_slope keeps a part of a run, the part left out of a steep line was beside the track, and
                    // the track of that line ended; a real picture, a JPEG, lost 6 columns at 17.7 to 18.8 kHz)
                    let found = tracks.iter().position(|(tr, done)| {
                        let c = tr[tr.len() - 1];
                        !done && c.0 == xi - way && c.1 - 1 <= b && a <= c.2 + 1 && tr.len() < long
                    });
                    match found {
                        None => tracks.push((vec![(xi, p, q)], false)),
                        Some(t) => {
                            tracks[t].0.push((xi, p, q));
                            let tr = &tracks[t].0;
                            if tr.len() >= long || comes_in(tr, edges) {
                                for &(tx, tp, tq) in tr {
                                    for y in tp..tq {
                                        ok.set(tx as usize, y as usize, true);
                                    }
                                }
                                keep.push((p, q));
                                tracks[t].1 = true;
                            }
                        }
                    }
                }
            }
            keep.sort();
            tracks.retain(|(tr, done)| tr.len() < long && !done);
            let (t0, t1) = (keep[0].0, keep[keep.len() - 1].1 - 1);
            let top_run = rs.iter().find(|&&(a, b)| a <= t0 && t0 < b).map_or(t0, |r| r.0);
            let bot_run = rs.iter().find(|&&(a, b)| a <= t1 && t1 < b).map_or(t1, |r| r.1 - 1);
            last.push((xi, t0, t1, top_run, bot_run));
        }
        for (b, o) in both.data.iter_mut().zip(&ok.data) {
            *b &= *o;
        }
    }
    both
}

/// For continued: a track [(column, first row, end row)] of 3 or more columns whose first run touches the top or
/// bottom edge row (`edges`: (top, bottom), 2.5 rows or nearer, or past it) and whose middle moves away from that edge
/// by 1 row or more for each column (a line that comes into the grid there; a piece of a grid line in the curve's
/// colour is level). The track can start one column before that run: the tip of a steep line in a JPEG was 3.4 rows
/// from the edge in its first column and at the edge in the next 6 (the line went from the band, no line touched the
/// edge, and the result passed all checks 5.7 dB off at 5 points, 2400 px, JPEG 85). (2.5 rows: the edge is a dB grid
/// line's fitted row, between pixels; a tip 2.05 rows from it was not seen, 6.3 dB off at 5 points with all checks
/// passed, 2400 px, JPEG 70.)
pub fn comes_in(track: &[(i64, i64, i64)], edges: (f64, f64)) -> bool {
    for tr in [track, track.get(1..).unwrap_or(&[])] {
        if tr.len() < 3 {
            return false;
        }
        let ((_, a, b), (_, p, q)) = (tr[0], tr[tr.len() - 1]);
        let mv = ((p + q) - (a + b)) as f64 / 2.0 / (tr.len() - 1) as f64;
        if (a as f64 <= edges.0 + 2.5 && mv >= 1.0) || ((b - 1) as f64 >= edges.1 - 2.5 && mv <= -1.0) {
            return true;
        }
    }
    false
}

/// For continued: the place of an edge of the band at column x, and its margin, when that edge moves steadily: in the
/// last 3 columns (side by side) of `last` (k 3: the top of the run of solid rows that holds the band's top row; k 4:
/// the bottom of the run that holds its bottom row), two moves in the same direction, the second at most 2 times the
/// first and 2 rows (a sudden jump is text, or a line that comes back). Returns (row, margin) with the margin 2 rows and
/// half the slope, or None.
pub fn edge_slope(last: &[Kept], k: usize, x: i64) -> Option<(f64, f64)> {
    if last.len() < 3 {
        return None;
    }
    let [a, b, c] = [last[last.len() - 3], last[last.len() - 2], last[last.len() - 1]];
    if (c.0 - a.0).abs() != 2 || (x - c.0).abs() != 1 {
        return None;
    }
    let pick = |q: Kept| if k == 3 { q.3 } else { q.4 } as f64;
    let m1 = (pick(b) - pick(a)) / (b.0 - a.0) as f64;
    let m2 = (pick(c) - pick(b)) / (c.0 - b.0) as f64;
    if m1 * m2 <= 0.0 || m2.abs() > 2.0 * m1.abs() + 2.0 {
        return None;
    }
    Some((pick(c) + m2 * (x - c.0) as f64, 2.0 + 0.5 * m2.abs()))
}

/// The columns where the band lost one of its two channels (a JPEG break at a steep part): lost_channel_run on each
/// part of the columns with a curve, the parts cut at the gaps longer than MAX_GAP of the width (a shorter gap is
/// closed: a channel lost after a short gap, or after the columns that the text rule left out, is found). band() leaves
/// these columns out: a gap is better than the middle of one channel. `level`: lost_channel_run's.
pub fn lost_channel(
    l: &Lines,
    lw: f64,
    px_db: Option<f64>,
    mut level: Option<&mut Level>,
    limits: &Limits,
) -> Vec<bool> {
    let n = l.runs.len();
    let fin = |x: usize| l.c1[x].is_finite() && l.top[x].is_finite() && l.bot[x].is_finite();
    let mut out = vec![false; n];
    let idx: Vec<usize> = (0..n).filter(|&x| fin(x)).collect();
    let limit = 3usize.max((MAX_GAP * n as f64) as usize) + 1;
    let mut cuts = vec![0];
    cuts.extend((1..idx.len()).filter(|&k| idx[k] - idx[k - 1] > limit));
    cuts.push(idx.len());
    for w in cuts.windows(2) {
        let part = &idx[w[0]..w[1]];
        if part.len() >= 4 {
            let pick = |a: &[f64]| part.iter().map(|&x| a[x]).collect::<Vec<f64>>();
            let (top, bot, c1, c2) = (pick(l.top), pick(l.bot), pick(l.c1), pick(l.c2));
            let nr: Vec<usize> = part.iter().map(|&x| l.runs[x]).collect();
            let sub = Lines { top: &top, bot: &bot, runs: &nr, c1: &c1, c2: &c2 };
            let got = lost_channel_run(&sub, lw, px_db, Some(n), Some(part), level.as_deref_mut(), limits);
            for (k, &g) in got.iter().enumerate() {
                if g {
                    out[part[k]] = true;
                }
            }
        }
    }
    out
}

/// lost_channel on one part with no long gap (`cols`: the columns of the part in the band; `full`: the band's width):
/// the band was two lines apart for 3 columns (1.5 line widths, and LOST_DB with px_db pixels for each dB, else
/// LOST_APART of the width, or more: nearer lines give a small error), and in the next column the two lines are not
/// there (one line, or two runs of one line nearer than 0.6 times as far apart), with the band's middle not in the
/// middle of the two lines (two lines that join at a steep part make one high run with its middle between them) and
/// the band only as high as one line; from there until the two lines are there again (in 3 columns, two runs 1.5 line
/// widths or 0.6 times as far apart: a text or a junk run can start it, with lines that are nearer after it), or to the
/// end of the part. Done from the left and from the right. Returns where over the part.
/// `level`: a line that is lost for more columns than it was there (4 or more), and that was level while the other
/// one moved (LEVEL_MOVE), or that was there for 3 columns to under NEAR_PIECE_PX and is lost for LONG_LOST times as
/// many, was no channel: its columns go to `level`, and nothing is left out for it (band() takes that line out of the
/// band).
pub fn lost_channel_run(
    l: &Lines,
    lw: f64,
    px_db: Option<f64>,
    full: Option<usize>,
    cols: Option<&[usize]>,
    mut level: Option<&mut Level>,
    limits: &Limits,
) -> Vec<bool> {
    let n = l.runs.len();
    let own: Vec<usize> = (0..n).collect();
    let cols = cols.unwrap_or(&own);
    let col = |j: usize| cols[j] as f64;
    let (top, bot, c1, c2, nruns) = (l.top, l.bot, l.c1, l.c2, l.runs);
    let fin: Vec<bool> = (0..n).map(|x| c1[x].is_finite() && top[x].is_finite() && bot[x].is_finite()).collect();
    let least = py_max(
        1.5 * lw,
        match px_db {
            Some(p) if p != 0.0 => LOST_DB * p,
            _ => LOST_APART * full.filter(|&f| f != 0).unwrap_or(n) as f64,
        },
    );
    let two: Vec<bool> = (0..n).map(|x| fin[x] && nruns[x] >= 2 && c2[x] - c1[x] >= least).collect();
    let apart_at = |x: usize| c2[x] - c1[x];
    let mut out = vec![false; n];
    for way in [1i64, -1] {
        let order: Vec<usize> = if way == 1 { (0..n).collect() } else { (0..n).rev().collect() };
        let mut i = 3;
        while i < n {
            let x = order[i];
            // (the 3 columns before, on this way)
            let p = [order[i - 3], order[i - 2], order[i - 1]];
            if !(fin[x] && p.iter().all(|&q| two[q])) {
                i += 1;
                continue;
            }
            let sep = median(&p.map(apart_at));
            let one_line = median(&p.map(|q| bot[q] - top[q])) - sep; // (the height of one of the two lines)
            // (two lines again: two runs 0.6 times as far apart, or 1.5 line widths and one line's height: a JPEG
            // splits one steep line into two runs nearer than its height)
            let apart = py_min(0.6 * sep, py_max(1.5 * lw, one_line));
            let back = |j: usize| j < n && fin[order[j]] && nruns[order[j]] >= 2 && apart_at(order[j]) >= apart;
            // the middle of the two lines at x: the median of the 3 columns' middles, each moved by the slope, the
            // median of the slopes of the 4 edges (a junk run in one column moves one edge only)
            let slope = median(&[top, bot, c1, c2].map(|a| a[p[2]] - a[p[0]])) / (col(p[2]) - col(p[0]));
            let middle = median(&p.map(|q| (c1[q] + c2[q]) / 2.0 + slope * (col(x) - col(q))));
            if back(i)
                || ((top[x] + bot[x]) / 2.0 - middle).abs() < 0.3 * sep
                || bot[x] - top[x] >= one_line + 0.5 * sep
            {
                i += 1;
                continue;
            }
            // (the two lines were closing by LOST_CLOSING line widths or more for each column, and at x they are one
            // line's height apart or nearer by that rate: they meet there, no channel is lost. The middle's slope
            // does not say where they meet when one line is level and the other steep: 7 columns of a crossing left
            // out, 600 px, PNG, in 6 look-alikes. Lines that close by 1.2 line widths for each column: a channel
            // lost, 1.25 dB off with all checks passed without this limit, 500 px, JPEG 30)
            let closing = (apart_at(p[0]) - apart_at(p[2])) / (col(p[2]) - col(p[0])).abs();
            if closing >= limits.lost_closing * lw
                && apart_at(p[2]) - closing * (col(x) - col(p[2])).abs() <= py_max(1.5 * lw, one_line)
            {
                i += 1;
                continue;
            }
            let mut e = i;
            // (until 3 columns with both lines: a fading line comes and goes)
            while e < n && fin[order[e]] && !(back(e) && back(e + 1) && back(e + 2)) {
                e += 1;
            }
            // not a channel: the line that is not there any more was level while the other one moved, and it is lost
            // for more columns than it was there (a dB grid line in the curve's hue or the top of the legend's
            // letters, beside a single curve for 14 and 6 columns: the curve was left out from there to the end of
            // the part, 126 of 600 columns, JPEG 85, and 230 of 1400, PNG)
            let mut k = i - 1;
            while k > 0 && two[order[k - 1]] && (col(order[k - 1]) - col(order[k])).abs() == 1.0 {
                k -= 1;
            }
            let long_lost = 3 <= i - k && i - k < NEAR_PIECE_PX && e - i >= LONG_LOST * (i - k);
            if let Some(level) = level.as_deref_mut()
                && ((4 <= i - k && i - k < e - i) || long_lost)
            {
                let q: Vec<usize> = (k.max(i.saturating_sub(LEVEL_BACK))..i).map(|j| order[j]).collect();
                let steps: Vec<f64> = (0..q.len()).map(|j| j as f64).collect();
                // (rows for each column on this way: the fitted slope, and for the line that may be level also the
                // median of its steps, the nearer to 0 of the two: a JPEG moves a level line's middle up and down by
                // 2 rows, and a letter's first columns are not level)
                let lines = [c1, c2];
                let fit = lines.map(|a| polyfit(&steps, &q.iter().map(|&j| a[j]).collect::<Vec<f64>>(), 1)[0]);
                let qe = q[q.len() - 1];
                let gone = if (top[x] - top[qe]).abs() > (bot[x] - bot[qe]).abs() { 0 } else { 1 };
                let diffs: Vec<f64> = q.windows(2).map(|w| lines[gone][w[1]] - lines[gone][w[0]]).collect();
                let flat = py_min(fit[gone].abs(), median(&diffs).abs());
                let at = lines[1 - gone][qe] + fit[1 - gone]; // (where the line that stays is at x)
                if ((flat <= LEVEL_MOVE && fit[1 - gone].abs() - flat >= LEVEL_MOVE && i - k >= 4) || long_lost)
                    && top[x] - lw <= at
                    && at <= bot[x] + lw
                {
                    // (and the columns before, where that line is nearer to the other one than `two` asks for: the
                    // band's height had a step there, and trace_steps failed)
                    let row = median(&q.iter().map(|&j| lines[gone][j]).collect::<Vec<f64>>());
                    while k > 0
                        && nruns[order[k - 1]] >= 2
                        && (col(order[k - 1]) - col(order[k])).abs() == 1.0
                        && (lines[gone][order[k - 1]] - row).abs() <= py_max(2.0, lw)
                    {
                        k -= 1;
                    }
                    for j in k..i {
                        level.insert(cols[order[j]], gone);
                    }
                    i += 1;
                    continue;
                }
            }
            for j in i..e {
                out[order[j]] = true;
            }
            i = e + 1;
        }
    }
    out
}

/// The columns where one edge of the band is flat (it moves 1 row or less in 3 columns) and the other moves 2 line
/// widths or more for each column (in the 9 columns around them), and the band is TEXT_RUNS lines or more there or the
/// edge is flat for TEXT_FLAT columns: the flat edge is a line of text (the legend's words are level) that touches the
/// curve at a steep part; the two channels of a measurement are almost parallel, so both of their edges move. With 3
/// columns on each side (where the text's end touches the line). band() leaves these columns out. (The slope of 9
/// columns: a JPEG break can make an edge flat for 3 columns where the curve moves 1.2 line widths for each column.)
/// With `line` (band()'s lines): not where the flat edge is a channel at its peak or dip (line_edge). `text_runs`: in
/// place of TEXT_RUNS (auto_read's looser read).
pub fn flat_beside_steep(top: &[f64], bot: &[f64], lw: f64, line: Option<&BandLines>, text_runs: usize) -> Vec<bool> {
    let n = top.len();
    let mut out = vec![false; n];
    let ptp = |a: &[f64]| {
        a.iter().copied().fold(f64::NEG_INFINITY, |m, v| if v.is_nan() || m.is_nan() { f64::NAN } else { m.max(v) })
            - a.iter().copied().fold(f64::INFINITY, |m, v| if v.is_nan() || m.is_nan() { f64::NAN } else { m.min(v) })
    };
    for x in 4..n.saturating_sub(4) {
        let (t, b) = (&top[x - 1..x + 2], &bot[x - 1..x + 2]);
        if !(t.iter().all(|v| v.is_finite()) && b.iter().all(|v| v.is_finite())) {
            continue;
        }
        // (NaN: not compared)
        let (kt, kb) = ((top[x + 4] - top[x - 4]).abs() / 8.0, (bot[x + 4] - bot[x - 4]).abs() / 8.0);
        let mut flat_top = ptp(t) <= 1.0 && kb >= 2.0 * lw;
        let mut flat_bot = ptp(b) <= 1.0 && kt >= 2.0 * lw;
        if let Some(line) = line
            && line.runs[x - 1..x + 2].iter().copied().max().unwrap_or(0) < text_runs
        {
            let h = TEXT_FLAT / 2;
            flat_top = flat_top && ptp(&top[x - h..x + h + 1]) <= 1.0; // (NaN: not flat)
            flat_bot = flat_bot && ptp(&bot[x - h..x + h + 1]) <= 1.0;
        }
        if let Some(line) = line
            && ((flat_top && line_edge(x, top, line, lw, true)) || (flat_bot && line_edge(x, bot, line, lw, false)))
        {
            continue;
        }
        if flat_top || flat_bot {
            for o in &mut out[x.saturating_sub(3)..(x + 4).min(n)] {
                *o = true;
            }
        }
    }
    out
}

/// For flat_beside_steep: the flat edge at column x is a line of its own (a channel at its peak or dip, apart from
/// the steep channel), not text: in the 3 columns around x the band has two or more lines, and the line at that edge
/// is 0.75 to 2 line widths high (the strokes of the legend's letters are thinner than the curve's line, a letter's
/// stem is higher); from x - K to x + K (K: 4 columns, or a line width if more) the move of that edge from one column
/// to the next changes by less than a line width (a peak's edge bends smoothly; at the end of a word the edge jumps
/// back to the curve). (A real screen copy: a dip of one channel where the other channel fell was cut as text, 14
/// columns.)
pub fn line_edge(x: usize, edge: &[f64], line: &BandLines, lw: f64, at_top: bool) -> bool {
    let k = 4usize.max(lw.ceil() as usize);
    if x < k || x + k + 1 > edge.len() {
        return false;
    }
    let (a, b) = (x - k, x + k + 1);
    if !edge[a..b].iter().all(|v| v.is_finite()) || line.runs[x - 1..x + 2].iter().any(|&r| r < 2) {
        return false;
    }
    let high: Vec<f64> =
        (x - 1..x + 2).map(|j| if at_top { line.first[j] - edge[j] } else { 2.0 * (edge[j] - line.c2[j]) }).collect();
    let low =
        high.iter().copied().fold(f64::INFINITY, |m, v| if v.is_nan() || m.is_nan() { f64::NAN } else { m.min(v) });
    // (np.diff twice: the difference of the differences)
    let bend = (a..b - 2)
        .map(|j| ((edge[j + 2] - edge[j + 1]) - (edge[j + 1] - edge[j])).abs())
        .fold(f64::NEG_INFINITY, f64::max);
    bend < 1.5 * lw && 0.75 * lw <= low && low <= 2.0 * lw
}

/// The columns at the faded ends of the band that are one line: where the two channels are apart and one is faded
/// more than the other, the band there is one line. Where the band just inside the end zone (`zone` of the width:
/// ENDS_ZONE, 3 %) is two lines apart (2 line widths; with px_db pixels for each dB, LOST_DB as lost_channel if that is
/// nearer, and at least 1.5 line widths), from the end to the first column with both lines (their middles at least
/// half as far apart as there). With the band's bottom edge (`with_bot`), of those columns only the ones from where a
/// line is lost to the end: two channels that come together in the end zone are one line too, with no line lost (5 of
/// 525 PNG look-alikes failed with a correct curve on 96 % of the width). A line is lost at a column where the two
/// lines of the column before are not there (one line, or two runs under 0.6 times as far apart), and the band is
/// lower than in the 3 columns before by half their distance or more, and 1 row (two lines that come together, or join
/// at a steep part, keep the band's height). band() leaves these columns out.
pub fn faded_ends(l: &Lines, lw: f64, px_db: Option<f64>, with_bot: bool, zone: f64) -> Vec<bool> {
    let (top, bot, nruns, c1, c2) = (l.top, l.bot, l.runs, l.c1, l.c2);
    let n = top.len();
    let mut out = vec![false; n];
    let n_end = 3usize.max((zone * n as f64) as usize);
    let finite: Vec<usize> = (0..n).filter(|&x| top[x].is_finite()).collect();
    for direction in [1, -1] {
        let idx: Vec<usize> = if direction == 1 { finite.clone() } else { finite.iter().rev().copied().collect() };
        let refs: Vec<usize> = idx.iter().skip(n_end).take(10).copied().collect();
        if refs.len() < 4 || median(&refs.iter().map(|&x| nruns[x] as f64).collect::<Vec<_>>()) < 2.0 {
            continue;
        }
        let sep = median(&refs.iter().map(|&x| c2[x] - c1[x]).collect::<Vec<_>>());
        let least = match px_db {
            Some(p) if p != 0.0 => py_min(2.0 * lw, py_max(1.5 * lw, LOST_DB * p)),
            _ => 2.0 * lw,
        };
        if sep < least {
            continue;
        }
        let mut gone: Vec<usize> = Vec::new();
        for &x in idx.iter().take(n_end) {
            if nruns[x] >= 2 && c2[x] - c1[x] >= 0.5 * sep {
                break;
            }
            gone.push(x);
        }
        if with_bot && !gone.is_empty() {
            // (of the columns before, towards the end)
            let (mut apart, mut high) = (sep, vec![median(&refs.iter().map(|&x| bot[x] - top[x]).collect::<Vec<_>>())]);
            let mut lost = None;
            let inner: Vec<usize> =
                idx[gone.len().min(idx.len())..n_end.min(idx.len())].iter().rev().copied().collect();
            for (k, &x) in inner.iter().chain(gone.iter().rev()).enumerate() {
                let hgt = bot[x] - top[x];
                let now = if nruns[x] >= 2 { c2[x] - c1[x] } else { 0.0 };
                let last3 = &high[high.len().saturating_sub(3)..];
                let before = last3[1..].iter().copied().fold(last3[0], py_max);
                if apart > 0.0 && now < 0.6 * apart && before - hgt >= py_max(1.0, 0.5 * apart) {
                    lost = Some(k);
                    break;
                }
                apart = now;
                high.push(hgt);
            }
            // (the count of the zone's columns that stay with the old rule)
            let first = n_end - gone.len();
            gone = match lost {
                None => Vec::new(),
                Some(k) => gone[..gone.len() - k.saturating_sub(first).min(gone.len())].to_vec(),
            };
        }
        for x in gone {
            out[x] = true;
        }
    }
    out
}

/// The columns of each part of the curve of 1 or 2 columns with no curve on its two sides, or at an end of the band
/// (`top`: NaN where there is no curve): not a part that the app can trust (between two cuts; measured at the grid's
/// edge: one column between two gaps of 10 made a gap of 21 two gaps of 10, and the curve 0.5 dB off there).
pub fn short_parts(top: &[f64]) -> Vec<bool> {
    let mut out = vec![false; top.len()];
    for (a, b) in runs(&top.iter().map(|v| v.is_finite()).collect::<Vec<_>>()) {
        if b - a <= 2 {
            for o in &mut out[a..b] {
                *o = true;
            }
        }
    }
    out
}

/// The runs of a column with the breaks of 1.5 line widths or less closed (a JPEG breaks a steep line; two level
/// lines that close are 3.5 line widths high: not more than 4).
fn closed_runs(rs: &[(usize, usize)], lw: f64) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    for &(a, b) in rs {
        let (a, b) = (a as i64, b as i64);
        match out.last_mut() {
            Some(l) if (a - l.1) as f64 <= 1.5 * lw => l.1 = b,
            _ => out.push((a, b)),
        }
    }
    out
}

/// The columns where a line of the band goes out of the grid steeply: from each column where the band touches the top
/// or bottom edge (`edges`: (top, bottom) boundary rows of solid, the band's pixels; 1.5 rows or nearer), that line's
/// run of rows (the first or the last run), and in the columns beside it, on both sides, the run nearest that edge that
/// touches it, while the run is more than 4 line widths high; and that column at the edge, when a column beside it is
/// so (a line that goes out of the grid slowly stays). Not where the line is near the edge (3 line widths) in the
/// columns on both sides of the columns that touch it, and goes on for 2 line widths there: a peak or a dip that
/// touches the edge and comes back (a dip 0.5 dB under the bottom dB grid line lost 41 columns, 1000 px). (A steep
/// line's rows in a column reach far past its middle, and the edge cuts them: a real picture of the website, a channel
/// that fell out of the grid at 18.7 kHz, and the look-alike: 1.5 dB off at 18.2 kHz with ok=True.) `top`, `bot`: the
/// band's edges in the picture's rows (from y0).
pub fn steep_exit(solid: &Mask, top: &[f64], bot: &[f64], edges: (f64, f64), y0: f64, lw: f64) -> Vec<bool> {
    let n = solid.w;
    let mut out = vec![false; n];
    let high = 4.0 * lw;
    let plain: Vec<Vec<(usize, usize)>> = (0..n).map(|x| runs(&solid.column(x))).collect();
    let closed: Vec<Vec<(i64, i64)>> = plain.iter().map(|rs| closed_runs(rs, lw)).collect();
    let in_range = |j: i64| j >= 0 && (j as usize) < n;
    let col_runs = |j: i64| if in_range(j) { closed[j as usize].clone() } else { Vec::new() };
    let far = 3usize.max((2.0 * lw).ceil() as usize);
    for at_top in [true, false] {
        let mut hit: Vec<bool> =
            (0..n).map(|x| if at_top { top[x] - y0 <= edges.0 + 1.5 } else { bot[x] - y0 >= edges.1 - 1.5 }).collect();
        // column j has a run of rows 3 line widths or nearer to the edge (the line is there)
        let at_edge = |j: i64| {
            if !in_range(j) {
                return false;
            }
            let rs = &plain[j as usize];
            match (rs.first(), rs.last()) {
                (Some(f), Some(l)) => {
                    if at_top {
                        f.0 as f64 <= edges.0 + 3.0 * lw
                    } else {
                        (l.1 - 1) as f64 >= edges.1 - 3.0 * lw
                    }
                }
                _ => false,
            }
        };
        // the run nearest the edge at column j continues for `far` columns on that way (each run touches the rows
        // of the one before): the line itself, not the tip of a line that went out
        let goes_on = |mut j: i64, way: i64| {
            let mut rs = col_runs(j);
            for _ in 0..far - 1 {
                let Some(&(a, b)) = (if at_top { rs.first() } else { rs.last() }) else { return false };
                j += way;
                rs = col_runs(j).into_iter().filter(|r| r.0 <= b && a <= r.1).collect();
            }
            !rs.is_empty()
        };
        for (a, b) in runs(&hit) {
            // (the line is at the edge on both sides: its peak or dip touches it and comes back. And it goes on there
            // for 2 line widths: beside a steep line that goes out, the tip of the line's own width is at the edge on
            // both sides, and no exit was found: 5.3 dB off at 3 points with all checks passed, 2400 px, JPEG 50)
            let (a, b) = (a as i64, b as i64);
            if at_edge(a - 1) && at_edge(b) && goes_on(a - 1, -1) && goes_on(b, 1) {
                for h in &mut hit[a as usize..b as usize] {
                    *h = false;
                }
            }
        }
        for x in (0..n).filter(|&x| hit[x]) {
            let rs = &closed[x];
            let Some(&run) = (if at_top { rs.first() } else { rs.last() }) else { continue };
            for way in [1i64, -1] {
                let (mut a, mut b, mut j) = (run.0, run.1, x as i64 + way);
                while in_range(j) {
                    // (the run nearest that edge that touches it: the same line, not the other channel)
                    let nxt: Vec<(i64, i64)> =
                        closed[j as usize].iter().copied().filter(|r| r.0 <= b && a <= r.1).collect();
                    let Some(&r) = (if at_top { nxt.first() } else { nxt.last() }) else { break };
                    (a, b) = r;
                    if (b - a) as f64 <= high {
                        break;
                    }
                    // (and the column at the edge: the edge cut the line there)
                    out[j as usize] = true;
                    out[x] = true;
                    j += way;
                }
            }
        }
    }
    out
}

/// The rows (from row y0 of the picture; y1: the row after the band's last one) where a curve goes out of the grid at
/// the top and at the bottom: the top and bottom dB grid lines (`hy`: their rows) where the website does not draw a
/// curve past them (`solid`: the band's pixels; no pixel more than 2 rows past that line), else the band's first and
/// last row (also with fewer than 2 dB grid lines).
pub fn grid_edges(hy: &[f64], y0: i64, y1: i64, solid: Option<&Mask>) -> (f64, f64) {
    let mut rows = hy.to_vec();
    rows.sort_by(f64::total_cmp);
    let (mut top, mut bot) = (0.0, (y1 - y0 - 1) as f64);
    if rows.len() >= 2 {
        let (rt, rb) = (rows[0] - y0 as f64, rows[rows.len() - 1] - y0 as f64);
        let have: Vec<usize> = solid.map(|s| (0..s.h).filter(|&y| s.row_any(y)).collect()).unwrap_or_default();
        if rt > top && !(have.first().is_some_and(|&f| (f as f64) < rt - 2.0)) {
            top = rt;
        }
        if rb < bot && !(have.last().is_some_and(|&l| (l as f64) > rb + 2.0)) {
            bot = rb;
        }
    }
    (top, bot)
}
