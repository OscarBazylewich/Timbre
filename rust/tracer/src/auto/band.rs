//! The measurement curve(s) of one colour as a band (trace_auto.band): at each column of the grid its top and bottom
//! edge (between pixels: a pixel's centre is its index), its lines and the middle of the two channels, the curve. The
//! pieces of the colour that are the curve are kept (the widest, the wide ones, those that continue it, the near ones
//! with the form of a line); in each column only the rows that continue the band; then columns are left out where the
//! band can't be trusted (band_cuts). The rules' limits are in `Limits` (auto_read's later reads loosen one of them).

use super::band_cuts::{
    BandLines, Level, Lines, continued, faded_ends, flat_beside_steep, grid_edges, lost_channel, short_parts,
    steep_exit,
};
use super::band_lines::{average_rows, line_middles, pale_lines, solid_rows, weighted_middle};
use super::band_np::{Img, Mask, dilate, median, median_32, percentile, py_range, share, sum_f32};
use super::band_parts::{PieceCols, PieceRows, Pieces, gap_to, piece_form};
use super::plot::Grid;
use crate::core_axes::{py_max, py_min};
use crate::picture::Rgb;

/// How far a pixel can be beside the line of colours from the background to the curve's colour, as a part of that
/// line's length (and 10 levels). For auto_read's reads of a picture whose curve failed its checks, the wider limits
/// COVER_OFF_WIDE (a JPEG moves the pixels of a thin or pale line off that line of colours, and a channel had breaks
/// or was not seen: of 1,500 look-alikes 35 more read with 0.2, 16 more with 0.32 after it, 3 more with 0.45; one of
/// them alone read fewer: a picture that 0.2 reads failed with 0.25 or 0.32. As the limit of every picture's first
/// read, 0.15 to 0.23 passed one or two pictures over 1 dB off, a channel lost at a steep part, and 3 or 4 of the
/// pictures that 0.14 reads failed).
pub const COVER_OFF: f64 = 0.14;
pub const COVER_OFF_WIDE: [f64; 3] = [0.2, 0.32, 0.45];
/// A pixel is a gray, not the curve, when its distance from the grays is under GREY_NEARER of its distance from the
/// line of the curve's colours; only for a curve colour GREY_APART levels or more from the grays. (0.3 to 0.5 trace
/// the same number of the look-alikes; 0.7 loses pieces of a JPEG's curve.)
pub const GREY_NEARER: f64 = 0.4;
pub const GREY_APART: f64 = 30.0;
/// A near piece of the band's colour that band() keeps (the other channel, cut from the band by a JPEG break): at
/// least NEAR_PIECE_PX pixels wide, one run of rows in NEAR_ONE_RUN's first share of its columns (under NEAR_LONG_PX
/// wide, and its second share from there), and each column at most NEAR_THICK line widths high (less its slope); and
/// the widest piece one run of rows in NEAR_ALONE of the piece's columns (it lost the channel there). The legend's
/// words of a 600 px graph are pieces of 16 to 19 pixels with one run in 62 to 81 % of their columns (at 800 px and
/// more each letter is a piece); the channels' pieces were 22 pixels or more with 83 to 100 % at 1000 px, but 46 to 84
/// % for pieces of 97 to 244 pixels at 1000 and 1400 px, JPEG 60 and 75 (a JPEG breaks a line of 4 pixels into two
/// runs); the widest piece had one run in 94 to 100 % of their columns (a second measurement in a near colour: 0 to 68
/// % for most of its pieces). Measured on the look-alike, JPEG 8 to PNG. (On 1500 look-alikes: 20 reads 3 more than 24
/// with none wrong, among them a channel's piece of 23 pixels at the grid's end, 800 px, JPEG 30; 14 gave a curve 4.6
/// dB off with all checks passed.)
pub const NEAR_PIECE_PX: usize = super::band_cuts::NEAR_PIECE_PX;
pub const NEAR_LONG_PX: usize = 72;
pub const NEAR_ONE_RUN: (f64, f64) = (0.85, 0.4);
pub const NEAR_THICK: f64 = 4.0;
/// (a piece at least this many times as high as it is wide is a steep line, with NEAR_ONE_RUN's second share at any
/// width: a JPEG broke a piece of 48 columns and 60 rows into two runs in 44 % of its columns, 1800 px, JPEG 50; a word
/// is wider than it is high)
pub const NEAR_STEEP: f64 = 1.0;
pub const NEAR_ALONE: f64 = 0.8;
/// (a piece this wide or wider that starts 1 or 2 columns after a kept piece's last column, or ends that near before
/// its first, 2 rows from it at most, is the same line after a JPEG break: on 1500 look-alikes 4 more were read, none
/// wrong; from 4 pixels: the same)
pub const JOIN_PIECE_PX: usize = 8;
/// A piece with under this share of the widest piece's hue (how far its pixels are from a gray, the median) is no
/// piece of the curve: where the gray target line is near a green curve, a JPEG gives 30 to 55 columns of it a little
/// of the curve's hue (0.23 to 0.28 of it; the pieces of a curve: 0.55 and more), and they were a second line of the
/// band that came and went (lost_channel left out 476 and 928 of 1400 columns of a single curve, JPEG 70).
pub const PALE_PIECE: f64 = 0.4;
/// faded_ends: the end zone, of the width (0.02: 3 more look-alikes read, 5 fewer, one over 1 dB off; 0.04: 1 more, 2
/// fewer).
pub const ENDS_ZONE: f64 = 0.03;
/// flat_beside_steep(): see TEXT_FLAT (band_cuts).
pub const TEXT_RUNS: usize = 3;
/// lost_channel_run: two lines that were closing by this many line widths or more for each column meet; no channel is
/// lost.
pub const LOST_CLOSING: f64 = 2.0;

/// One limit looser for one of auto_read's later reads of a picture that failed a check of the curve (LOOSE_READS):
/// first with COVER_OFF, then with COVER_OFF_WIDE's first value; a read counts only with all checks passed and no
/// channel lost. Measured on 1,500 look-alikes: 7 more read within 0.5 dB, none wrong. Each of these values for every
/// first read passed 1 or 2 pictures over 1 dB off. Not in the list, wrong also as a last read: STEP_TEXT_PX 9 (1.12 dB
/// off, 500 px, PNG), LOST_DB 1.5 (1.97 dB off, 500 px, JPEG 30); no more read: STEP_TEXT 5 (4 before STEP_HUMP, then
/// none), NEAR_THICK 6, ENDS_ZONE 0.04, LOST_APART 0.012, NEAR_PIECE_PX 30, JOIN_PIECE_PX 12.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Loose {
    StepLine(f64),
    EndsZone(f64),
    TextRuns(usize),
}

pub const LOOSE_READS: [Loose; 3] = [Loose::StepLine(5.0), Loose::EndsZone(0.02), Loose::TextRuns(9)];

/// The limits of the band's rules and of the curve's checks. The app's first read uses `Limits::default()`; auto_read's
/// later reads change `cover_off` or one of LOOSE_READS; the checks of a rule turn it off as the Python tests replace a
/// limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// band(): COVER_OFF, or one of COVER_OFF_WIDE.
    pub cover_off: f64,
    /// band(): PALE_PIECE.
    pub pale_piece: f64,
    /// band()'s pale_lines: PALE_LINE.
    pub pale_line: f64,
    /// lost_channel_run: LOST_CLOSING.
    pub lost_closing: f64,
    /// faded_ends: ENDS_ZONE.
    pub ends_zone: f64,
    /// flat_beside_steep: TEXT_RUNS.
    pub text_runs: usize,
    /// height_steps: STEP_TEXT, STEP_LINE, STEP_HUMP and LINE_JUMP (band_checks).
    pub step_text: f64,
    pub step_line: f64,
    pub step_hump: f64,
    pub line_jump: f64,
    /// trace_gaps: GAP_STRAIGHT (band_checks).
    pub gap_straight: f64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            cover_off: COVER_OFF,
            pale_piece: PALE_PIECE,
            pale_line: super::band_lines::PALE_LINE,
            lost_closing: LOST_CLOSING,
            ends_zone: ENDS_ZONE,
            text_runs: TEXT_RUNS,
            step_text: super::band_checks::STEP_TEXT,
            step_line: super::band_checks::STEP_LINE,
            step_hump: super::band_checks::STEP_HUMP,
            line_jump: super::band_checks::LINE_JUMP,
            gap_straight: super::band_checks::GAP_STRAIGHT,
        }
    }
}

impl Limits {
    /// These limits with one of LOOSE_READS in place.
    pub fn loosened(self, l: Loose) -> Limits {
        match l {
            Loose::StepLine(v) => Limits { step_line: v, ..self },
            Loose::EndsZone(v) => Limits { ends_zone: v, ..self },
            Loose::TextRuns(v) => Limits { text_runs: v, ..self },
        }
    }
}

/// The grid as the band and the measurement's colour see it: its columns x0..x1 (20 Hz and 20 kHz), rows y0..y1 and
/// the rows of its dB grid lines (find_plot's).
#[derive(Clone, Debug, PartialEq)]
pub struct Plot {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub hy: Vec<f64>,
}

impl Plot {
    pub fn of(grid: &Grid) -> Plot {
        Plot {
            x0: grid.x0,
            x1: grid.x1,
            y0: grid.y0 as f64,
            y1: grid.y1 as f64,
            hy: grid.hy.iter().map(|q| q.0).collect(),
        }
    }
}

/// The count of columns band() left out for each reason, and of the columns where rows were cut off (text that
/// touches the curve, continued).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cut {
    pub edge: usize,
    pub exit: usize,
    pub ends: usize,
    pub lost: usize,
    pub text: usize,
    pub alone: usize,
    pub clipped: usize,
}

/// band()'s result. Arrays over the grid's columns from `x0` (a column of the picture), NaN where there is no curve:
/// `mid` the curve (average_rows); `first` the bottom edge of the first line; `c1`, `c2` the middles of the first and
/// the last line; `m1`, `m2`, `mruns` the same with the breaks of a JPEG closed (line_middles); `touch` -1 or 1 where
/// the band touched the grid's top or bottom edge before the cuts, else 0; `runs` the count of lines in the column;
/// `full_top`, `full_bot` the edges before the columns were left out (where the band hides a target line). `lw` the
/// line's width; `clip` the edges (-1, 1: top, bottom) that are a dB grid line where the website cut the curves (no
/// pixel past it); `cover` each pixel's share of the colour (rows y0.., columns x0..); `pieces` the count of pieces
/// kept; `apart` the share of the grid's columns with a piece of 2 % of the width or more that has the form of a line,
/// is not on a dB grid row and is not kept (a channel or one more measurement apart from the band).
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub x0: usize,
    pub top: Vec<f64>,
    pub bot: Vec<f64>,
    pub mid: Vec<f64>,
    pub first: Vec<f64>,
    pub c1: Vec<f64>,
    pub c2: Vec<f64>,
    pub m1: Vec<f64>,
    pub m2: Vec<f64>,
    pub mruns: Vec<usize>,
    pub touch: Vec<i8>,
    pub runs: Vec<usize>,
    pub lw: f64,
    pub cut: Cut,
    pub clip: Vec<i8>,
    pub full_top: Vec<f64>,
    pub full_bot: Vec<f64>,
    pub cover: Img,
    pub pieces: usize,
    pub apart: f64,
}

impl Band {
    /// The band's lines (edges, count of lines, middles) for the rules and checks that read them.
    pub fn lines(&self) -> Lines<'_> {
        Lines { top: &self.top, bot: &self.bot, runs: &self.runs, c1: &self.c1, c2: &self.c2 }
    }
}

/// A column of the band measured: its edges, the bottom edge of the first line, the middles of the first and the last
/// line, and the count of lines.
struct Column {
    top: f64,
    bot: f64,
    first: f64,
    c1: f64,
    c2: f64,
    runs: usize,
}

/// band()'s measure: the edges between pixels from the first and last solid pixel and the two outside each, by how
/// much of each is covered; the lines (two channels apart: the band is two lines), with their soft edges up to the
/// next line.
fn measure(col: &[f32], y0: f64) -> Column {
    let (nz, brk) = solid_rows(col, 1.0);
    let (Some(&a), Some(&b)) = (nz.first(), nz.last()) else {
        return Column { top: f64::NAN, bot: f64::NAN, first: f64::NAN, c1: f64::NAN, c2: f64::NAN, runs: 0 };
    };
    let h = col.len();
    let part = |s: usize, e: usize| f64::from(sum_f32(&col[s.min(h)..e.min(h).max(s.min(h))]));
    let top = a as f64 + 0.5 - part(a.saturating_sub(2), a + 1) + y0;
    let bot = b as f64 - 0.5 + part(b, b + 3) + y0;
    let (e, nxt) = match brk.first() {
        Some(&f) => (nz[f], nz[f + 1]),
        None => (b, b + 3),
    };
    let first = e as f64 - 0.5 + part(e, (e + 3).min(nxt)) + y0;
    let s1 = if brk.is_empty() { b + 3 } else { (e + 3).min(nxt) };
    let c1 = weighted_middle(col, a.saturating_sub(2), s1, y0);
    let c2 = match brk.last() {
        Some(&l) => weighted_middle(col, (nz[l] + 1).max(nz[l + 1].saturating_sub(2)), b + 3, y0),
        None => c1,
    };
    Column { top, bot, first, c1, c2, runs: brk.len() + 1 }
}

/// The band's arrays while band() works on them.
struct Arrays {
    top: Vec<f64>,
    bot: Vec<f64>,
    first: Vec<f64>,
    c1: Vec<f64>,
    c2: Vec<f64>,
    runs: Vec<usize>,
}

impl Arrays {
    fn set(&mut self, x: usize, c: Column) {
        (self.top[x], self.bot[x], self.first[x], self.c1[x], self.c2[x], self.runs[x]) =
            (c.top, c.bot, c.first, c.c1, c.c2, c.runs);
    }

    fn lines(&self) -> Lines<'_> {
        Lines { top: &self.top, bot: &self.bot, runs: &self.runs, c1: &self.c1, c2: &self.c2 }
    }
}

/// A line of a column that was no channel taken out of the band's cover (`gone` 0: the first line, 1: the last).
fn take_out_line(c: &mut Img, x: usize, gone: usize) {
    let (nz, brk) = solid_rows(&c.column(x), 1.0);
    let (Some(&f), Some(&l)) = (brk.first(), brk.last()) else { return };
    let rows = if gone == 1 { nz[f + 1]..c.h } else { 0..nz[l] + 1 };
    for y in rows {
        c.set(x, y, 0.0);
    }
}

/// The measurement curve(s) of `colour` on the background `bg` as a band, in the grid of `plot` (rows y0..y1, columns
/// from 20 Hz to 20 kHz and the next one). `px_db`: the pixels for each dB (from the dB labels), or None. None when
/// the part is empty, the colour is the background's, or no pixel has the colour.
///
/// A piece beside the widest piece (2 % of the width or more, not wide: under 25 %) is kept when the median of its
/// distances to the wide pieces and to the pieces kept beside it, in its columns, is 0.15 of the grid's height or less,
/// or when none of them is in its columns. Columns are left out where the band is one line near the grid's top or
/// bottom row (a channel can go past it: edge), where a steep line goes out of the grid (steep_exit: exit), at the
/// faded ends until both lines are there (faded_ends: ends), where text touches the curve at a steep part
/// (flat_beside_steep: text), where one channel is lost on a stretch (lost_channel: lost), and each part of 1 or 2
/// columns between columns with no curve (alone). A second line that was no channel (lost_channel's level, or a line
/// with little of the curve's hue, pale_lines) is taken out of the band in its columns.
pub fn band(
    rgb: &Rgb,
    plot: &Plot,
    bg: [f64; 3],
    colour: [f64; 3],
    px_db: Option<f64>,
    limits: &Limits,
) -> Option<Band> {
    let x0 = (plot.x0.floor() as i64).max(0);
    let x1 = (plot.x1.ceil() as i64 + 1).min(rgb.width as i64);
    let (y0, y1) = (plot.y0 as i64, plot.y1 as i64 + 1);
    let (cols, rows) = (py_range(x0, x1, rgb.width), py_range(y0, y1, rgb.height));
    let (pw, ph) = (cols.len(), rows.len());
    let bg32 = bg.map(|v| v as f32);
    let colour32 = colour.map(|v| v as f32);
    let v = [0, 1, 2].map(|k| colour32[k] - bg32[k]);
    let vv32 = (0f32 + v[0] * v[0]) + v[1] * v[1] + v[2] * v[2];
    let vv = f64::from(vv32);
    if pw == 0 || ph == 0 || vv < 1.0 {
        return None;
    }
    let (x0, y0f) = (cols.start, y0 as f64);
    let wide = pw;
    // how far each pixel is from the background towards the colour (alpha, 0 to 1) and how far beside that line of
    // colours (off); the cover: alpha where the pixel is near that line
    let beside = (limits.cover_off * vv.sqrt()) as f32;
    let v_mean = ((0f32 + v[0]) + v[1] + v[2]) / 3.0;
    let dv = v.map(|q| q - v_mean);
    let has_hue = f64::from(((0f32 + dv[0] * dv[0]) + dv[1] * dv[1] + dv[2] * dv[2]).sqrt()) >= GREY_APART;
    let mut cover = Img::new(pw, ph);
    let mut hue = has_hue.then(|| Img::new(pw, ph));
    for (r, y) in rows.clone().enumerate() {
        for (cx, x) in cols.clone().enumerate() {
            let p = rgb.at(x, y);
            let rel = [0, 1, 2].map(|k| f32::from(p[k]) - bg32[k]);
            let alpha = ((0f32 + rel[0] * v[0]) + rel[1] * v[1] + rel[2] * v[2]) / vv32;
            let d = [0, 1, 2].map(|k| rel[k] - alpha * v[k]);
            let off = ((0f32 + d[0] * d[0]) + d[1] * d[1] + d[2] * d[2]).sqrt();
            let lim = 10f32 + beside * alpha.clamp(0.0, 1.3);
            let mut cv = if off <= lim { alpha.clamp(0.0, 1.0) } else { 0.0 };
            // not the pixels that are nearer to a gray than to the curve's colour (a gray differs from the background
            // by the same amount in each channel: the target line, the grid lines, the labels). For a green or an
            // olive curve a gray is inside the limit: pieces of the target line were a second line of the band that
            // came and went (lost_channel left out 985 of 1400 columns of a single curve, JPEG 70), and the vertical
            // grid lines made the band higher where the curve crossed them (trace_steps failed, 2400 px PNG)
            if let Some(hue) = hue.as_mut() {
                let m = ((0f32 + rel[0]) + rel[1] + rel[2]) / 3.0;
                let e = rel.map(|q| q - m);
                let hv = ((0f32 + e[0] * e[0]) + e[1] * e[1] + e[2] * e[2]).sqrt();
                hue.set(cx, r, hv);
                if hv < GREY_NEARER as f32 * off {
                    cv = 0.0;
                }
            }
            cover.set(cx, r, cv);
        }
    }
    let solid = cover.over(0.5);
    let pieces = Pieces::of(&solid);
    if pieces.is_empty() {
        return None;
    }
    let n = pieces.len();
    let spans: Vec<usize> = pieces.boxes.iter().map(|b| b.cols()).collect();
    // the widest piece first (1.7.17 took NumPy's argsort reversed, whose order of pieces of one width isn't defined:
    // here the later piece first, as a stable sort reversed)
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| spans[b].cmp(&spans[a]).then(b.cmp(&a)));
    let part = Part { hy: &plot.hy, y0: y0f, height: y1 - y0, wide };
    let keep = keep_pieces(&pieces, &spans, &order, hue.as_ref(), &part, limits);
    let pieces_kept = keep.kept.iter().filter(|&&k| k).count();

    // the pixels of the kept pieces, with their soft edge pixels
    let own = Mask { w: pw, h: ph, data: pieces.lab.iter().map(|&l| l != 0 && keep.kept[l as usize - 1]).collect() };
    let own = dilate(&own, 1, 1);
    let mut c = Img::new(pw, ph);
    for (i, (&o, &cv)) in own.data.iter().zip(&cover.data).enumerate() {
        if o && cv > 0.08 {
            c.data[i] = cv;
        }
    }
    // in each column only the rows that continue the band of the columns beside it (text in the curve's colour that
    // touches the curve is a part of its piece: here it goes); with the soft pixels next to the rows that stay
    let solid = c.over(0.5);
    let edges = grid_edges(&plot.hy, y0, y1, Some(&solid));
    // (the edges where the website cut the curves: grid_edges gave the top or bottom dB grid line there)
    let mut hy: Vec<f64> = plot.hy.iter().map(|r| r - y0f).collect();
    hy.sort_by(f64::total_cmp);
    let mut clip = Vec::new();
    if hy.len() >= 2 {
        if edges.0 == hy[0] {
            clip.push(-1);
        }
        if edges.1 == hy[hy.len() - 1] {
            clip.push(1);
        }
    }
    let stay = continued(
        &solid,
        4usize.max((0.006 * wide as f64) as usize),
        6usize.max((0.015 * wide as f64) as usize),
        Some(edges),
    );
    let near_stay = dilate(&stay, 3, 0);
    let clipped = (0..pw)
        .filter(|&x| (0..ph).any(|y| solid.at(x, y)) && (0..ph).any(|y| solid.at(x, y) && !stay.at(x, y)))
        .count();
    for i in 0..c.data.len() {
        if !(stay.data[i] || (!solid.data[i] && near_stay.data[i])) {
            c.data[i] = 0.0;
        }
    }

    let nan = || vec![f64::NAN; pw];
    let mut a = Arrays { top: nan(), bot: nan(), first: nan(), c1: nan(), c2: nan(), runs: vec![0; pw] };
    for x in 0..pw {
        a.set(x, measure(&c.column(x), y0f));
    }
    let traced: Vec<f64> = (0..pw).filter(|&x| a.top[x].is_finite()).map(|x| a.first[x] - a.top[x]).collect();
    let lw = if traced.is_empty() { 1.0 } else { percentile(&traced, 10.0) };
    // a level line beside the curve that is no channel (lost_channel_run's level), or a line with little of the
    // curve's hue (pale_lines): out of the band in its columns
    if let Some(hue) = &hue {
        for (x, gone) in pale_lines(&c, hue, &a.runs, limits.pale_line) {
            take_out_line(&mut c, x, gone);
            a.set(x, measure(&c.column(x), y0f));
        }
    }
    let mut no_channel = Level::new();
    lost_channel(&a.lines(), lw, px_db, Some(&mut no_channel), limits);
    for (x, gone) in no_channel {
        if solid_rows(&c.column(x), 1.0).1.is_empty() {
            continue;
        }
        take_out_line(&mut c, x, gone);
        a.set(x, measure(&c.column(x), y0f));
    }
    // (the line's width where the band's top is level: a JPEG breaks steep lines into short runs, and lw, from the
    // 10th percentile, was 2.8 rows for a line of 6.7, 2234 px, JPEG 60; measured the median here: 6.8)
    let level: Vec<usize> = (1..pw.saturating_sub(1)).filter(|&x| (a.top[x + 1] - a.top[x - 1]).abs() <= 1.0).collect();
    let lw_line =
        if level.len() >= 10 { median(&level.iter().map(|&x| a.first[x] - a.top[x]).collect::<Vec<_>>()) } else { lw };
    let lw_line = py_max(lw, lw_line);
    let mid = line_middles(&c, lw_line, y0f, &plot.hy);
    let (mut m1, mut m2, mut mruns, steep) = (mid.m1, mid.m2, mid.count, mid.steep);
    let mut cut = Cut { clipped, ..Cut::default() };
    // (before the cuts: where the band hides a target line)
    let (full_top, full_bot) = (a.top.clone(), a.bot.clone());
    let mut leave_out = |a: &mut Arrays, m: &[bool], why: &mut usize| {
        for x in 0..pw {
            if m[x] && a.top[x].is_finite() {
                *why += 1;
                (a.top[x], a.bot[x], a.first[x], a.c1[x], a.c2[x], m1[x], m2[x]) =
                    (f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN);
                a.runs[x] = 0;
                mruns[x] = 0;
            }
        }
    };
    // at the grid's first or last row a part of the band can be past it (a channel that goes out of the grid): near
    // those columns, one line where the other channel (as far away as the lines are apart beside it) would be past the
    // grid's edge is left out (the other channel is out of the grid there). (The columns at the row themselves stay:
    // measured on 492 look-alikes, leaving them out made 23 correct curves fail and no wrong curve fail.)
    let (ea, eb) = (y0f + edges.0 - 0.5, y0f + edges.1 + 0.5);
    let edge_cols: Vec<usize> = (0..pw).filter(|&x| a.top[x] < ea + lw || a.bot[x] > eb - lw).collect();
    let zone = 4usize.max((0.05 * wide as f64) as usize);
    if !edge_cols.is_empty() {
        let two: Vec<usize> = (0..pw).filter(|&x| a.runs[x] >= 2).collect();
        let mut out = vec![false; pw];
        for x in (0..pw).filter(|&x| a.top[x].is_finite() && a.runs[x] == 1) {
            if two.is_empty() || edge_cols.iter().map(|&e| e.abs_diff(x)).min().unwrap_or(usize::MAX) > zone {
                continue;
            }
            let near_two: Vec<f64> =
                two.iter().filter(|&&t| t.abs_diff(x) <= zone).map(|&t| a.c2[t] - a.c1[t]).collect();
            if near_two.is_empty() {
                continue;
            }
            let sep = median(&near_two);
            let room = py_min(a.c1[x] - ea, eb - a.c1[x]); // (from the line to the nearer edge)
            out[x] = room < sep + lw;
        }
        leave_out(&mut a, &out, &mut cut.edge);
    }
    let exit = steep_exit(&c.over(0.5), &full_top, &full_bot, (ea - y0f, eb - y0f), y0f, lw_line);
    leave_out(&mut a, &exit, &mut cut.exit);
    let ends = faded_ends(&a.lines(), lw, px_db, true, limits.ends_zone);
    leave_out(&mut a, &ends, &mut cut.ends);
    // lost_channel before and after the text rule's cut, both: before it, it finds a channel lost in the text's
    // columns (orange, 1000 px, JPEG 30: 2.02 dB at 29 points with the second only); after it, a channel lost after
    // those columns where they were one high run (cyan, 1800 px, JPEG 20: 1.87 dB at 16 points with the first only)
    let text = flat_beside_steep(
        &a.top,
        &a.bot,
        lw,
        Some(&BandLines { runs: &a.runs, first: &a.first, c1: &a.c1, c2: &a.c2 }),
        limits.text_runs,
    );
    let lost = lost_channel(&a.lines(), lw, px_db, None, limits);
    leave_out(&mut a, &text, &mut cut.text);
    let again = lost_channel(&a.lines(), lw, px_db, None, limits);
    let lost: Vec<bool> = lost.iter().zip(&again).map(|(p, q)| *p || *q).collect();
    leave_out(&mut a, &lost, &mut cut.lost);
    let alone = short_parts(&a.top);
    leave_out(&mut a, &alone, &mut cut.alone);
    let mid = average_rows(&Lines { top: &a.top, bot: &a.bot, runs: &mruns, c1: &m1, c2: &m2 }, lw_line, Some(&steep));
    let touch: Vec<i8> = (0..pw)
        .map(|x| {
            if full_top[x] <= ea + 1.5 {
                -1
            } else if full_bot[x] >= eb - 1.5 {
                1
            } else {
                0
            }
        })
        .collect();
    let apart = share(&keep.far);
    Some(Band {
        x0,
        top: a.top,
        bot: a.bot,
        mid,
        first: a.first,
        c1: a.c1,
        c2: a.c2,
        m1,
        m2,
        mruns,
        touch,
        runs: a.runs,
        lw,
        cut,
        clip,
        full_top,
        full_bot,
        cover: c,
        pieces: pieces_kept,
        apart,
    })
}

/// The part of the picture band() looks at: the rows of the dB grid lines, its first row, its height (from the grid's
/// rows, as 1.7.17 takes it) and its width.
struct Part<'a> {
    hy: &'a [f64],
    y0: f64,
    height: i64,
    wide: usize,
}

/// A piece's first column with its rows, and its last column with its rows.
type PieceEnds = (usize, (usize, usize), usize, (usize, usize));

/// Which pieces band() keeps, and the columns of the pieces apart from the band (`far`).
struct Kept {
    kept: Vec<bool>,
    far: Vec<bool>,
}

/// The widest piece, the wide pieces, the pieces that continue it at the left and right (a faded end, a break at a
/// JPEG block), and the near pieces that have the form of a line (the other channel, cut from it by a break); this
/// leaves out the legend's text (each letter is a piece under 1 % wide; a word of a small picture can be one piece of
/// 2 to 3 %, but not of NEAR_PIECE_PX and with one run in most columns) and the logo.
fn keep_pieces(
    pieces: &Pieces,
    spans: &[usize],
    order: &[usize],
    hue: Option<&Img>,
    part: &Part,
    limits: &Limits,
) -> Kept {
    let (y0, wide) = (part.y0, part.wide);
    let n = pieces.len();
    let boxes = &pieces.boxes;
    let mut keep = vec![false; n];
    let main = order[0];
    keep[main] = true;
    let mrows = pieces.rows(main);
    let near = 0.15 * part.height as f64;
    let mut mcols = None;
    let mut lw_main = 1.0;
    let mut form_of_main = |mcols: &mut Option<PieceCols>| {
        if mcols.is_none() {
            let m = pieces.cols(main);
            lw_main = py_max(1.0, piece_form(&m).2);
            *mcols = Some(m);
        }
        lw_main
    };
    // (the rows of each wide piece kept)
    let mut wide_rows: Vec<PieceRows> = Vec::new();
    // (the near pieces that the test below looks at)
    let mut waits: Vec<usize> = Vec::new();
    let hue_of = |i: usize| {
        hue.map_or(0.0, |h| f64::from(median_32(&pieces.pixels(i).map(|(x, y)| h.at(x, y)).collect::<Vec<_>>())))
    };
    // a piece with under PALE_PIECE of the widest piece's hue is no piece of the curve
    let mut pale = vec![false; n];
    let hue_main = hue_of(main);
    let beside_main = |i: usize| boxes[i].c0 + 2 >= boxes[main].c1 || boxes[i].c1 <= boxes[main].c0 + 2;
    let least_of = |i: usize| {
        if spans[i] < NEAR_LONG_PX && (boxes[i].rows() as f64) < NEAR_STEEP * spans[i] as f64 {
            NEAR_ONE_RUN.0
        } else {
            NEAR_ONE_RUN.1
        }
    };
    let alone_of = |mcols: &Option<PieceCols>, cols: &PieceCols| -> Vec<bool> {
        let m = mcols.as_ref().expect("the widest piece's columns");
        cols.keys().filter_map(|x| m.get(x).map(|c| c.0 == 1)).collect()
    };
    for &i in &order[1..] {
        if (spans[i] as f64) < 0.02 * wide as f64 {
            break;
        }
        if hue_main != 0.0 && hue_of(i) < limits.pale_piece * hue_main {
            pale[i] = true;
            continue;
        }
        if spans[i] as f64 >= 0.25 * wide as f64 {
            keep[i] = true;
            wide_rows.push(pieces.rows(i));
            continue;
        }
        // (or with half of its columns or more beside it, and near it in the others: the widest piece ended at a JPEG
        // break 36 columns before the grid's end as one channel, and the piece from 5 columns before that had both
        // channels, joined: not kept as a near piece, which is one line, and the curve ended there, on 91 % of the
        // grid, 500 px, JPEG 70)
        let past = boxes[i].c1.saturating_sub(boxes[main].c1) + boxes[main].c0.saturating_sub(boxes[i].c0);
        let rows_i = pieces.rows(i);
        if !beside_main(i) && past as f64 >= 0.5 * spans[i] as f64 {
            let gaps = gap_to(&rows_i, &mrows);
            if !gaps.is_empty() && median(&gaps) <= near {
                keep[i] = true;
                wide_rows.push(rows_i);
                continue;
            }
        }
        if beside_main(i) {
            // beside the widest piece, but in the columns of a wide piece: only near that piece (a JPEG cuts the
            // lighter channel into pieces, and a word of the legend far below the curve was a part of the band: 10.9
            // dB off at 11 points, 800 px, JPEG 30). A piece kept here gives its rows to this test too (the pieces
            // come from the widest down): a word beside it is then tested against it
            let gaps: Vec<f64> = wide_rows.iter().flat_map(|wr| gap_to(&rows_i, wr)).collect();
            if gaps.is_empty() || median(&gaps) <= near {
                keep[i] = true;
                wide_rows.push(rows_i);
            }
            continue;
        }
        if spans[i] < NEAR_PIECE_PX {
            continue;
        }
        waits.push(i);
        let gaps = gap_to(&rows_i, &mrows);
        if !(gaps.len() as f64 >= 0.5 * spans[i] as f64 && median(&gaps) <= near) {
            continue;
        }
        let lw_main = form_of_main(&mut mcols);
        let cols = pieces.cols(i);
        let (one, thick, _) = piece_form(&cols);
        // (and where the widest piece is one run of rows: where it has two, the two channels are there, and a third
        // line near them is a second measurement in a near colour, not a channel; the columns of both are never none:
        // the test of the gaps above needs them)
        let alone = alone_of(&mcols, &cols);
        if one >= least_of(i) && thick <= NEAR_THICK * lw_main && share(&alone) >= NEAR_ALONE {
            keep[i] = true;
        }
    }
    // once more for the near pieces not kept, against the widest piece and the pieces kept beside it as one line (the
    // widest piece ended at a JPEG break 41 columns before the grid's end, and the rest of its channel was a kept
    // piece beside it; the lighter channel's piece of 59 columns had 19 of them at the widest piece, under half, and
    // was not kept: the curve was the darker channel alone there, 1.2 dB off at 36 points with all checks passed, 700
    // px, JPEG 70)
    if !wide_rows.is_empty() && waits.iter().any(|&i| !keep[i]) {
        let lw_main = form_of_main(&mut mcols);
        let mut line = mrows.clone();
        for wr in &wide_rows {
            for (&x, &r) in wr {
                line.entry(x).or_insert(r);
            }
        }
        for &i in &waits {
            if keep[i] {
                continue;
            }
            let gaps = gap_to(&pieces.rows(i), &line);
            if !(gaps.len() as f64 >= 0.5 * spans[i] as f64 && median(&gaps) <= near) {
                continue;
            }
            let cols = pieces.cols(i);
            let (one, thick, _) = piece_form(&cols);
            let alone = alone_of(&mcols, &cols);
            if !alone.is_empty() && one >= least_of(i) && thick <= NEAR_THICK * lw_main && share(&alone) >= NEAR_ALONE {
                keep[i] = true;
            }
        }
    }
    // a piece that goes on from the end of a kept piece, column to column and row to row (a JPEG break in a line): a
    // part of that line, at any width from JOIN_PIECE_PX, with NEAR_ONE_RUN's second share
    let mut ends_of: Vec<Option<PieceEnds>> = vec![None; n];
    let mut ends = |j: usize| {
        *ends_of[j].get_or_insert_with(|| {
            let r = pieces.rows(j);
            let (&xa, &ra) = r.iter().next().expect("a piece has a column");
            let (&xb, &rb) = r.iter().next_back().expect("a piece has a column");
            (xa, ra, xb, rb)
        })
    };
    let mut changed = true;
    while changed {
        changed = false;
        let kept: Vec<usize> = (0..n).filter(|&j| keep[j]).collect();
        for &i in &order[1..] {
            if spans[i] < JOIN_PIECE_PX {
                break;
            }
            if keep[i] || pale[i] {
                continue;
            }
            let (xa, ra, xb, rb) = ends(i);
            let mut met = false;
            for &j in &kept {
                let (ja, rja, jb, rjb) = ends(j);
                for (dx, (p0, p1), (q0, q1)) in [(ja as i64 - xb as i64, rb, rja), (xa as i64 - jb as i64, ra, rjb)] {
                    let gap = 0i64.max(q0 as i64 - p1 as i64).max(p0 as i64 - q1 as i64);
                    if (1..=2).contains(&dx) && gap <= 2 {
                        met = true;
                    }
                }
            }
            if !met {
                continue;
            }
            let lw_main = form_of_main(&mut mcols);
            let (one, thick, _) = piece_form(&pieces.cols(i));
            if one >= NEAR_ONE_RUN.1 && thick <= NEAR_THICK * lw_main {
                keep[i] = true;
                changed = true;
            }
        }
    }
    // the pieces of 2 % of the width or more that are not kept and have the form of a line: a channel (or one more
    // measurement) apart from the band. Their share of the grid's columns goes to auto_read: trace_single fails at 0.2
    // or more (the second channel 5.5 dB from the first on a dB axis of 30 dB, cut into pieces by a JPEG, was not read:
    // 3.7 dB off at all points, 900 px, JPEG 50)
    let mut far = vec![false; wide];
    for &i in &order[1..] {
        if (spans[i] as f64) < 0.02 * wide as f64 {
            break;
        }
        if keep[i] || pale[i] {
            continue;
        }
        // (not a piece on a dB grid row: a JPEG gives the grid line next to a light curve the curve's colour)
        let (ra, rb) = (boxes[i].r0 as f64 + y0, (boxes[i].r1 - 1) as f64 + y0);
        if part.hy.iter().any(|&q| ra >= q - 2.5 && rb <= q + 2.5) {
            continue;
        }
        let lw_main = form_of_main(&mut mcols);
        let (one, thick, _) = piece_form(&pieces.cols(i));
        if one >= NEAR_ONE_RUN.0 && thick <= NEAR_THICK * lw_main {
            for f in &mut far[boxes[i].c0..boxes[i].c1] {
                *f = true;
            }
        }
    }
    Kept { kept: keep, far }
}
