//! The band parts of tests\tracer\test_trace_website.py, their names kept: band()'s edge rule, its near pieces and the
//! pieces beside the widest piece, its "apart"; faded_ends, short_parts, lost_channel, flat_beside_steep and
//! height_steps on arrays. The file's checks of a whole read (the trace_* checks' failing cases on look-alikes, "read
//! within 0.5 dB") are R24's; their look-alikes' band steps are checked against python-final in band_recorded.rs.

mod auto_kit;
mod band_kit;
mod common;

use band_kit::{CREAM, Colour, drawn};
use testkit::checks;
use tracer::auto::band::{Band, Limits, NEAR_ALONE, NEAR_LONG_PX, NEAR_ONE_RUN, NEAR_PIECE_PX, Plot, TEXT_RUNS, band};
use tracer::auto::band_checks::{Step, height_steps};
use tracer::auto::band_cuts::{LOST_APART, LOST_DB, Lines, faded_ends, flat_beside_steep, lost_channel, short_parts};

const BLUE: Colour = [26, 72, 160];

type Block = (usize, usize, usize, usize, Colour);

fn band_with(blocks: &[Block], hy: Vec<f64>) -> Band {
    let rgb = drawn(800, 300, CREAM, blocks);
    let plot = Plot { x0: 10.0, x1: 789.0, y0: 10.0, y1: 290.0, hy };
    band(&rgb, &plot, CREAM.map(f64::from), BLUE.map(f64::from), None, &Limits::default()).expect("a band")
}

/// band() of a drawn picture: cream, a blue line in rows 100 to 102 from column 10 to 789, and more blue.
fn band_of(blocks: &[(usize, usize, usize, usize)]) -> Band {
    let mut all: Vec<Block> = vec![(100, 103, 10, 790, BLUE)];
    all.extend(blocks.iter().map(|&(a, b, c, d)| (a, b, c, d, BLUE)));
    band_with(&all, Vec::new())
}

fn blue(blocks: &[(usize, usize, usize, usize)]) -> Vec<Block> {
    blocks.iter().map(|&(a, b, c, d)| (a, b, c, d, BLUE)).collect()
}

fn at(b: &Band, x: usize) -> f64 {
    b.bot[x - b.x0]
}

fn near(a: f64, want: f64) -> bool {
    (a - want).abs() < 0.6
}

fn set(a: &[bool]) -> Vec<usize> {
    (0..a.len()).filter(|&x| a[x]).collect()
}

#[test]
fn one_line_at_the_grid_edge() {
    let mut c = checks();
    // (two lines, the second at the grid's bottom row: 8 rows between the middles; then one line)
    let edge_cut = |r0: usize| {
        band_with(&blue(&[(278, 281, 10, 400), (286, 289, 10, 400), (r0, r0 + 3, 400, 790)]), Vec::new()).cut.edge
    };
    let (far, near_cut) = (edge_cut(250), edge_cut(282));
    c.check(
        "one line 39 rows from the grid's bottom edge (more than the distance of the two lines and a line width): not \
         left out",
        far == 0,
        &far,
    );
    c.check(
        "one line 7 rows from the grid's bottom edge (under the distance of the two lines and a line width): the \
         columns near the edge columns (5 % of the width) left out",
        (35..=40).contains(&near_cut),
        &near_cut,
    );
}

#[test]
fn faded_end_rule() {
    let mut c = checks();
    // (the end zone: 3 % of 500, 15 columns)
    let n = 500;
    let (top, c1) = (vec![100.0; n], vec![101.5; n]);
    // (the first 10 columns: one line, the other channel faded)
    let runs: Vec<usize> = (0..n).map(|x| if x < 10 { 1 } else { 2 }).collect();
    let zone = Limits::default().ends_zone;
    let ends = |apart: f64, px_db: Option<f64>, split: Option<f64>| -> Vec<usize> {
        let mut c2: Vec<f64> = (0..n).map(|x| if runs[x] >= 2 { c1[x] + apart } else { c1[x] }).collect();
        let mut r = runs.clone();
        // (a JPEG splits the one line into two runs `split` rows apart in columns 4 and 5)
        if let Some(s) = split {
            for x in 4..6 {
                (r[x], c2[x]) = (2, c1[x] + s);
            }
        }
        set(&faded_ends(&Lines { top: &top, bot: &top, runs: &r, c1: &c1, c2: &c2 }, 3.0, px_db, false, zone))
    };
    let first = |k: usize| (0..k).collect::<Vec<_>>();
    c.check(
        "two lines 7 rows apart (more than 2 line widths of 3 rows), the first 10 columns one line: those columns",
        ends(7.0, None, None) == first(10),
        &ends(7.0, None, None),
    );
    c.check(
        "two lines 5.4 rows apart (under 2 line widths): no column",
        ends(5.4, None, None).is_empty(),
        &ends(5.4, None, None),
    );
    c.check(
        "two lines 7 rows apart with 8 rows for each dB (under 1 dB, but 2 line widths or more): those columns",
        ends(7.0, Some(8.0), None) == first(10),
        &ends(7.0, Some(8.0), None),
    );
    c.check(
        "two lines 5 rows apart with 2 rows for each dB (1 dB or more, and 1.5 line widths or more, under 2): those \
         columns",
        ends(5.0, Some(2.0), None) == first(10),
        &ends(5.0, Some(2.0), None),
    );
    c.check(
        "two lines 4 rows apart with 2 rows for each dB (1 dB or more, but under 1.5 line widths): no column",
        ends(4.0, Some(2.0), None).is_empty(),
        &ends(4.0, Some(2.0), None),
    );
    c.check(
        "the one line split into two runs 2 rows apart (under half the distance) in 2 columns: still those columns",
        ends(7.0, None, Some(2.0)) == first(10),
        &ends(7.0, None, Some(2.0)),
    );
    c.check(
        "two lines again at column 4 (half the distance or more): the columns before it only",
        ends(7.0, None, Some(4.0)) == first(4),
        &ends(7.0, None, Some(4.0)),
    );
    // (just inside the end zone, columns 15 to 24, two lines 14 rows apart in each second column only: the median of
    // the distances is 7 rows, but the band there is not two lines)
    let mut r = runs.clone();
    for x in (15..25).step_by(2) {
        r[x] = 1;
    }
    let c2: Vec<f64> = (0..n).map(|x| if r[x] >= 2 { c1[x] + 14.0 } else { c1[x] }).collect();
    let got = set(&faded_ends(&Lines { top: &top, bot: &top, runs: &r, c1: &c1, c2: &c2 }, 3.0, None, false, zone));
    c.check("the band just inside the end zone two lines in half of its columns only: no column", got.is_empty(), &got);
}

/// Letters: three level strokes from column a to b, and an upright stroke in each `every` column.
fn word(a: usize, b: usize, every: usize) -> Vec<(usize, usize, usize, usize)> {
    let mut out: Vec<_> = (a..b).step_by(every).map(|c| (120, 128, c, c + 1)).collect();
    out.extend([120, 123, 126].map(|r| (r, r + 2, a, b)));
    out
}

#[test]
fn near_pieces() {
    let mut c = checks();
    let b = band_of(&[(120, 123, 300, 361)]);
    c.check("a near line of 61 pixels: a part of the band", near(at(&b, 330), 122.5), &at(&b, 330));
    let b = band_of(&word(300, 361, 2));
    c.check(
        &format!(
            "a near 'word' of 61 pixels (one run in half of its columns, under {NEAR_LONG_PX} pixels: {} or more): not a \
             part of the band",
            NEAR_ONE_RUN.0
        ),
        near(at(&b, 331), 102.5),
        &at(&b, 331),
    );
    let b = band_of(&word(300, 401, 6));
    c.check(
        &format!(
            "a near line of text of 101 pixels (one run in a sixth of its columns: {} or more): not a part of the band",
            NEAR_ONE_RUN.1
        ),
        near(at(&b, 332), 102.5),
        &at(&b, 332),
    );
    // (a line in rows 120 to 122; in each even column also rows 124 and 125, in each odd column row 123: one piece)
    let mut broken = vec![(120, 123, 300, 401)];
    broken.extend((300..401).step_by(2).map(|c| (124, 126, c, c + 1)));
    broken.extend((301..401).step_by(2).map(|c| (123, 124, c, c + 1)));
    let b = band_of(&broken);
    c.check(
        "a near line of 101 pixels with two runs in half of its columns (as a JPEG breaks a line): a part of the band",
        near(at(&b, 351), 123.5),
        &at(&b, 351),
    );
    let b = band_of(&[(115, 131, 300, 361)]);
    c.check(
        "a near block 16 rows high (more than 4 line widths): not a part of the band",
        near(at(&b, 330), 102.5),
        &at(&b, 330),
    );
    let b = band_of(&[(120, 123, 300, 316)]);
    c.check(
        &format!("a near line of 16 pixels (under {NEAR_PIECE_PX}: a word of a small picture): not a part of the band"),
        near(at(&b, 308), 102.5),
        &at(&b, 308),
    );
    let b = band_of(&[(120, 123, 300, 323)]);
    c.check(
        "a near line of 23 pixels (the lighter channel's piece at the grid's end, 800 px, JPEG 30): a part of the band",
        near(at(&b, 311), 122.5),
        &at(&b, 311),
    );
    // (a second line, joined to it)
    let b = band_of(&[(105, 108, 280, 381), (100, 108, 280, 281), (120, 123, 300, 361)]);
    c.check(
        "a near line where the band has its two lines: a second measurement, not a part of the band",
        near(at(&b, 330), 107.5),
        &at(&b, 330),
    );
    // (the band has two lines in 18 of the near line's 61 columns: one line in 70 %, under NEAR_ALONE)
    let b = band_of(&[(105, 108, 301, 319), (100, 108, 300, 301), (120, 123, 300, 361)]);
    c.check(
        &format!(
            "a near line where the band has two lines in 30 % of its columns (one line in {NEAR_ALONE} or more of them \
             is necessary): not a part of the band"
        ),
        near(at(&b, 340), 102.5),
        &at(&b, 340),
    );
    let b = band_of(&[(200, 203, 300, 361)]);
    c.check(
        "a line of 61 pixels 98 rows from the band (more than 0.15 of the grid's height): not a part of the band",
        near(at(&b, 330), 102.5),
        &at(&b, 330),
    );
    let b = band_of(&[(120, 123, 300, 330)]);
    c.check(
        &format!(
            "a near line of 30 pixels ({NEAR_PIECE_PX} or more: a channel's piece after a JPEG break): a part of the band"
        ),
        near(at(&b, 315), 122.5),
        &at(&b, 315),
    );
    // (a line of 50 pixels with a second run of rows in 14 of its columns, joined to it in its first column: one run
    // in 72 % of its columns; the legend's words had 62 to 81 %, the channels' pieces 83 to 100 %)
    let b = band_of(&[(120, 123, 300, 350), (125, 127, 301, 315), (120, 127, 300, 301)]);
    c.check(
        &format!(
            "a near piece of 50 pixels with one run in 72 % of its columns (under {}): not a part of the band",
            NEAR_ONE_RUN.0
        ),
        near(at(&b, 340), 102.5),
        &at(&b, 340),
    );
}

#[test]
fn piece_beside_the_widest_piece() {
    let mut c = checks();
    // (the widest piece; a wide piece beside it, 200 of 780 columns; a piece of 21 columns 94 rows under the wide
    // piece: a word; a piece of 41 columns 2 rows under the wide piece: the other channel; a piece of 41 columns
    // where no wide piece is: a faded end cut off by a break)
    let b = band_with(
        &blue(&[
            (100, 103, 10, 490),
            (104, 107, 500, 700),
            (200, 206, 520, 541),
            (108, 111, 600, 641),
            (150, 153, 720, 761),
        ]),
        Vec::new(),
    );
    c.check(
        "a piece beside the widest piece, 94 rows from the wide piece in its columns (more than 0.15 of the grid's \
         height): not a part of the band",
        near(at(&b, 530), 106.5),
        &at(&b, 530),
    );
    c.check(
        "a piece beside the widest piece, 2 rows from the wide piece in its columns: a part of the band",
        near(at(&b, 620), 110.5),
        &at(&b, 620),
    );
    c.check(
        "a piece beside the widest piece where no wide piece is: a part of the band",
        near(at(&b, 740), 152.5),
        &at(&b, 740),
    );
    let beside = |more: &[(usize, usize, usize, usize)]| {
        let mut all = vec![(100, 103, 10, 490), (104, 107, 500, 700)];
        all.extend_from_slice(more);
        band_with(&blue(&all), Vec::new())
    };
    // (42 rows: 0.15 of the grid's height)
    let near_rows = 0.15 * 280.0;
    let b = beside(&[(137, 140, 600, 641)]);
    c.check(
        &format!(
            "a piece beside the widest piece, 31 rows from the wide piece (between half of {near_rows} rows and \
             {near_rows}): a part of the band"
        ),
        near(at(&b, 620), 139.5),
        &at(&b, 620),
    );
    let b = beside(&[(167, 173, 650, 671)]);
    c.check(
        &format!(
            "a word beside the widest piece, 61 rows from the wide piece (between {near_rows} rows and 2 times that): \
             not a part of the band"
        ),
        near(at(&b, 660), 106.5),
        &at(&b, 660),
    );
    // (an L: a level stroke 94 rows under the wide piece, columns 520 to 579, and an upright stroke in columns 520 to
    // 524 up to 4 rows from it)
    let b = beside(&[(200, 203, 520, 580), (110, 203, 520, 525)]);
    c.check(
        "a piece beside the widest piece with 5 columns near the wide piece and 55 columns 94 rows from it (the \
         median distance): not a part of the band",
        near(at(&b, 550), 106.5),
        &at(&b, 550),
    );
    // two wide pieces beside the widest piece: one far (rows 30 to 32, columns 300 to 569: the wider one, first in
    // the sequence) and one near (rows 154 to 156, columns 340 to 599); the piece is 2 rows under the near one in 50
    // of its columns, and 126 rows under the far one in 20 of its columns
    let b = band_with(
        &blue(&[(150, 153, 10, 300), (30, 33, 300, 570), (154, 157, 340, 600), (158, 161, 550, 620)]),
        Vec::new(),
    );
    // (before the cuts: lost_channel leaves out these columns)
    let full = b.full_bot[610 - b.x0];
    c.check(
        "a piece near one wide piece in most of its columns and far from a second wide piece in a few: a part of the \
         band",
        near(full, 160.5) && b.pieces == 4,
        &(full, b.pieces),
    );
}

#[test]
fn word_beside_a_kept_piece() {
    let mut c = checks();
    // (the widest piece; two pieces of 140 of 780 columns, 18 %: not wide; a word of 21 columns 94 rows under the
    // first piece, and one 72 rows over the second piece)
    let b = band_with(
        &blue(&[
            (100, 103, 10, 490),
            (104, 107, 500, 640),
            (108, 111, 650, 790),
            (200, 206, 520, 541),
            (30, 36, 700, 721),
        ]),
        Vec::new(),
    );
    c.check(
        "a word 94 rows under a kept piece of 18 %: not a part of the band (the bottom edge at column 530 is the \
         piece's own edge)",
        near(at(&b, 530), 106.5),
        &at(&b, 530),
    );
    let top = b.top[710 - b.x0];
    c.check(
        "a word 72 rows over a kept piece of 18 %: not a part of the band (the top edge at column 710 is the piece's \
         own edge)",
        near(top, 107.5),
        &top,
    );
    c.check("the widest piece and the two pieces of 18 % are kept, the two words are not", b.pieces == 3, &b.pieces);
}

#[test]
fn channel_far_from_the_band() {
    let mut c = checks();
    let b = band_of(&[(200, 203, 300, 600)]);
    c.check(
        "a line of 300 of 780 columns 98 rows from the band: a wide piece, kept, so not apart",
        b.apart == 0.0,
        &b.apart,
    );
    let b = band_of(&[(200, 203, 300, 460)]);
    c.check(
        "a line of 160 of 780 columns 98 rows from the band (not kept): its share of the columns is apart",
        (b.apart - 160.0 / 780.0).abs() < 0.01,
        &b.apart,
    );
    // (letters: three level strokes from column 300 to 459, and an upright stroke in each second column)
    let mut letters: Vec<_> = (300..460).step_by(2).map(|c| (200, 208, c, c + 1)).collect();
    letters.extend([200, 203, 206].map(|r| (r, r + 2, 300, 460)));
    let b = band_of(&letters);
    c.check(
        "a word of 160 columns 98 rows from the band (three runs of rows in half of its columns): not apart",
        b.apart == 0.0,
        &b.apart,
    );
    let b = band_with(&blue(&[(100, 103, 10, 790), (199, 202, 300, 460)]), vec![200.0]);
    c.check(
        "a line of 160 columns on a dB grid row (row 200: a JPEG gives the grid line next to a light curve the curve's \
         color): not apart",
        b.apart == 0.0,
        &b.apart,
    );
}

#[test]
fn short_part_between_gaps() {
    let mut c = checks();
    let mut top = vec![50.0; 100];
    // (columns 50 and 51 between two gaps of 10)
    for x in (40..50).chain(52..62).chain([80]) {
        top[x] = f64::NAN;
    }
    let got = set(&short_parts(&top));
    c.check(
        "2 columns between two gaps: those columns; a gap with a long part on each side, and the ends: none",
        got == [50, 51],
        &got,
    );
    let mut end = vec![50.0; 100];
    for v in &mut end[2..12] {
        *v = f64::NAN;
    }
    let got = set(&short_parts(&end));
    c.check(
        "2 columns at the band's first column, before a gap: those columns (an end is no better than a gap)",
        got == [0, 1],
        &got,
    );
    for v in &mut top[50..53] {
        *v = 50.0;
    }
    c.check("3 columns between two gaps: none", set(&short_parts(&top)).is_empty(), &set(&short_parts(&top)));
    // through band(): two lines (the second at the grid's bottom row), then one line; the edge rule leaves out the one
    // line near the edge columns, but not columns 416 and 417, where a second line joins it: those 2 columns go too
    let b = band_with(
        &blue(&[
            (278, 281, 10, 400),
            (286, 289, 10, 400),
            (282, 285, 400, 790),
            (279, 282, 415, 416),
            (276, 279, 416, 418),
            (279, 282, 418, 419),
        ]),
        Vec::new(),
    );
    let kept: Vec<usize> = (0..b.top.len())
        .filter(|&x| b.top[x].is_finite())
        .map(|x| x + b.x0)
        .filter(|x| (400..437).contains(x))
        .collect();
    c.check(
        "band(): 2 columns with two lines between columns that the edge rule left out: left out too ('alone')",
        b.cut.alone == 2 && kept.is_empty(),
        &(b.cut, &kept),
    );
}

/// lost_channel's arrays: (top, bot, runs, c1, c2).
#[derive(Clone)]
struct Arrays {
    top: Vec<f64>,
    bot: Vec<f64>,
    runs: Vec<usize>,
    c1: Vec<f64>,
    c2: Vec<f64>,
}

impl Arrays {
    fn lost(&self, lw: f64, px_db: Option<f64>) -> Vec<usize> {
        let l = Lines { top: &self.top, bot: &self.bot, runs: &self.runs, c1: &self.c1, c2: &self.c2 };
        set(&lost_channel(&l, lw, px_db, None, &Limits::default()))
    }

    fn reversed(&self) -> Arrays {
        let rev = |v: &Vec<f64>| v.iter().rev().copied().collect();
        Arrays {
            top: rev(&self.top),
            bot: rev(&self.bot),
            runs: self.runs.iter().rev().copied().collect(),
            c1: rev(&self.c1),
            c2: rev(&self.c2),
        }
    }
}

fn span(a: usize, b: usize) -> Vec<usize> {
    (a..b).collect()
}

#[test]
fn lost_channel_rule() {
    let mut c = checks();
    // (a grid 500 pixels wide; the columns 200 to 239 with one line)
    let n = 500;
    let one = 200..240;
    let mut base =
        Arrays { top: vec![100.0; n], bot: vec![123.0; n], runs: vec![2; n], c1: vec![101.5; n], c2: vec![121.5; n] };
    for x in one.clone() {
        (base.bot[x], base.runs[x], base.c2[x]) = (103.0, 1, 101.5);
    }
    let got = base.lost(3.0, None);
    c.check(
        "two lines 20 rows apart, then the first line only for 40 columns: those 40 columns",
        got == span(200, 240),
        &got,
    );
    let edit = |f: &dyn Fn(&mut Arrays)| {
        let mut a = base.clone();
        f(&mut a);
        a
    };
    let joined = edit(&|a| {
        a.bot = vec![123.0; n];
        a.c2 = vec![121.5; n];
        for x in 200..240 {
            (a.c1[x], a.c2[x]) = (111.5, 111.5);
        }
    });
    let got = joined.lost(3.0, None);
    c.check(
        "two lines that join into one high run (a steep part): in the middle and as high as both, no column",
        got.is_empty(),
        &got,
    );
    let close = edit(&|a| {
        a.bot = (0..n).map(|x| if (200..240).contains(&x) { 103.0 } else { 106.0 }).collect();
        a.c2 = (0..n).map(|x| if (200..240).contains(&x) { 101.5 } else { 104.5 }).collect();
    });
    let got = close.lost(1.0, None);
    c.check(
        &format!("two lines only 3 rows apart (under {LOST_APART} of the width, 4 rows): no column"),
        got.is_empty(),
        &got,
    );
    // (after the stretch, the two lines only 5 rows apart)
    let after = |bot: f64, c2: f64| {
        edit(&|a| {
            for x in 240..n {
                (a.bot[x], a.c2[x]) = (bot, c2);
            }
        })
    };
    let got = after(108.0, 106.5).lost(3.0, None);
    c.check(
        "two lines 20 rows apart, one line for 40 columns, then two lines 5 rows apart (1.5 line widths or more): those \
         40 columns only",
        got == span(200, 240),
        &got,
    );
    // (after the stretch, two runs only 4 rows apart: under 1.5 line widths)
    let got = after(107.0, 105.5).lost(3.0, None);
    c.check(
        "two lines 20 rows apart, one line for 40 columns, then two runs 4 rows apart (under 1.5 line widths: the edges \
         of one line): from column 200 to the end",
        got == span(200, n),
        &got.iter().rev().take(3).collect::<Vec<_>>(),
    );
    // (the lost line comes back for one column: a fading line)
    let fade = edit(&|a| (a.bot[215], a.runs[215], a.c2[215]) = (123.0, 2, 121.5));
    let got = fade.lost(3.0, None);
    c.check(
        "the second line back for one column only (a fading line comes and goes): still those 40 columns",
        got == span(200, 240),
        &got,
    );
    // (one run from 92 to 112: not the middle, but as high as both lines)
    let high = edit(&|a| {
        for x in 200..240 {
            (a.top[x], a.bot[x]) = (92.0, 112.0);
        }
    });
    let got = high.lost(3.0, None);
    c.check(
        "one run off the middle but as high as two lines with the space between them (text over a line): no column",
        got.is_empty(),
        &got,
    );
    // (one line in the middle of the two)
    let middle = edit(&|a| {
        a.c2 = vec![121.5; n];
        for x in 200..240 {
            (a.top[x], a.bot[x], a.c1[x], a.c2[x]) = (109.0, 114.0, 111.5, 111.5);
        }
    });
    let got = middle.lost(3.0, None);
    c.check("one line in the middle of the two lines: no column", got.is_empty(), &got);
    let got = close.lost(1.0, Some(2.0));
    c.check(
        &format!("the same with 2 rows for each dB (3 rows: 1.5 dB, {LOST_DB} dB or more): those 40 columns"),
        got == span(200, 240),
        &got,
    );
    let got = close.lost(1.0, Some(4.0));
    c.check("the same with 4 rows for each dB (3 rows: under 1 dB): no column", got.is_empty(), &got);
    // (two runs 3 rows apart, 1 row for each dB: LOST_DB, but under 1.5 line widths: the edge of one line)
    let got = close.lost(3.0, Some(1.0));
    c.check(
        "two runs 3 rows apart (1 dB with 1 row for each dB, but under 1.5 line widths of 3 rows): no column",
        got.is_empty(),
        &got,
    );
    // (one line, 9 rows high: a JPEG makes a line thicker)
    let thick = edit(&|a| {
        for x in 200..240 {
            (a.bot[x], a.c1[x], a.c2[x]) = (109.0, 104.5, 104.5);
        }
    });
    let got = thick.lost(3.0, None);
    c.check(
        "the first line only, 3 line widths high (higher than one line, but under one line and half the distance): \
         those 40 columns",
        got == span(200, 240),
        &got,
    );
    // (one line 8 rows from the middle: 0.4 of the distance)
    let off = edit(&|a| {
        for x in 200..240 {
            (a.top[x], a.bot[x], a.c1[x], a.c2[x]) = (102.0, 105.0, 103.5, 103.5);
        }
    });
    let got = off.lost(3.0, None);
    c.check(
        "one line 0.4 of the distance from the middle of the two lines (0.3 or more): those 40 columns",
        got == span(200, 240),
        &got,
    );
}

/// lost_channel's arrays of two steep lines (6 rows for each column, each 22 rows high, their middles 40 rows apart)
/// where the first line is lost from column 200 to the end.
fn steep() -> Arrays {
    let n = 300;
    let x = |k: usize| 6.0 * k as f64;
    let mut a = Arrays {
        top: (0..n).map(x).collect(),
        bot: (0..n).map(|k| x(k) + 62.0).collect(),
        runs: vec![2; n],
        c1: (0..n).map(|k| x(k) + 11.0).collect(),
        c2: (0..n).map(|k| x(k) + 51.0).collect(),
    };
    for k in 200..n {
        (a.top[k], a.c1[k], a.runs[k]) = (x(k) + 40.0, a.c2[k], 1);
    }
    a
}

#[test]
fn lost_channel_at_a_gap_and_a_junk_run() {
    let mut c = checks();
    let n = 500;
    let mut a =
        Arrays { top: vec![100.0; n], bot: vec![123.0; n], runs: vec![2; n], c1: vec![101.5; n], c2: vec![121.5; n] };
    // (the first line only, from column 200 to the end)
    for x in 200..n {
        (a.bot[x], a.runs[x], a.c2[x]) = (103.0, 1, 101.5);
    }
    let gap = |a: &mut Arrays, cols: std::ops::Range<usize>| {
        for x in cols {
            (a.top[x], a.bot[x], a.c1[x], a.c2[x], a.runs[x]) = (f64::NAN, f64::NAN, f64::NAN, f64::NAN, 0);
        }
    };
    // (no curve in 5 columns: under MAX_GAP of the width, 0.01 x 500)
    gap(&mut a, 195..200);
    let got = a.lost(3.0, None);
    c.check(
        "two lines, a gap of 5 columns (under MAX_GAP of the width), then the first line only to the end: those \
         columns",
        got == span(200, n),
        &&got[..got.len().min(5)],
    );
    // (the same, the lines 2 rows lower in each next column: the middle at the real column)
    let slope = |v: &[f64]| -> Vec<f64> { v.iter().enumerate().map(|(k, y)| y + 2.0 * k as f64).collect() };
    let sloped =
        Arrays { top: slope(&a.top), bot: slope(&a.bot), runs: a.runs.clone(), c1: slope(&a.c1), c2: slope(&a.c2) };
    let got = sloped.lost(3.0, None);
    c.check(
        "the same on lines that fall 2 rows for each column: those columns",
        got == span(200, n),
        &&got[..got.len().min(5)],
    );
    gap(&mut a, 190..200);
    let got = a.lost(3.0, None);
    c.check("the same with a gap of 10 columns (more than MAX_GAP of the width): no column", got.is_empty(), &got);
    // a junk run in the last column with two lines (a JPEG at a steep part): the middle of the two lines comes from
    // the median of the 3 columns before, not from the last one only
    let mut junk = steep();
    (junk.c2[199], junk.runs[199]) = (junk.c2[199] + 20.0, 3);
    for (way, arrays, want) in
        [("from the left", junk.clone(), span(200, 300)), ("from the right", junk.reversed(), span(0, 100))]
    {
        let got = arrays.lost(3.0, None);
        c.check(
            &format!(
                "two steep lines, a junk run under the second one in the last column, then the second line only to the \
                 end: those columns ({way})"
            ),
            got == want,
            &&got[..got.len().min(5)],
        );
    }
    // the second line split into two runs 15 rows apart by a JPEG (nearer than its height of 22 rows): the lost
    // stretch goes on
    let mut split = steep();
    for k in 260..263 {
        let c2 = split.c2[k];
        (split.c1[k], split.c2[k], split.runs[k]) = (c2 - 7.0, c2 + 8.0, 2);
    }
    let got = split.lost(3.0, None);
    c.check(
        "the one line split into two runs 15 rows apart (nearer than one line's height) for 3 columns: the lost \
         stretch goes on to the end",
        got == span(200, 300),
        &got.iter().rev().take(5).collect::<Vec<_>>(),
    );
}

#[test]
fn lost_channel_parts_and_middle() {
    let mut c = checks();
    let nan = |n: usize| Arrays {
        top: vec![f64::NAN; n],
        bot: vec![f64::NAN; n],
        runs: vec![0; n],
        c1: vec![f64::NAN; n],
        c2: vec![f64::NAN; n],
    };
    // (the only part with a curve: 20 columns between long gaps)
    let mut a = nan(500);
    for x in 300..320 {
        (a.top[x], a.c1[x], a.c2[x], a.bot[x], a.runs[x]) = (100.0, 101.5, 121.5, 123.0, 2);
    }
    for x in 306..320 {
        (a.bot[x], a.c2[x], a.runs[x]) = (103.0, 101.5, 1);
    }
    let got = a.lost(3.0, None);
    c.check(
        "a part of 20 columns between long gaps, the first line only from its 7th column: those columns",
        got == span(306, 320),
        &got,
    );
    // (lines 5 rows apart in a part of 200 columns of a band of 1000: under LOST_APART of 1000 columns, 8 rows, but more
    // than LOST_APART of the part, 1.6 rows)
    let mut a = nan(1000);
    for x in 400..600 {
        (a.top[x], a.c1[x], a.c2[x], a.bot[x], a.runs[x]) = (100.0, 101.5, 106.5, 108.0, 2);
    }
    for x in 500..600 {
        (a.bot[x], a.c2[x], a.runs[x]) = (103.0, 101.5, 1);
    }
    let got = a.lost(1.0, None);
    c.check(
        &format!(
            "two lines 5 rows apart in a part of 200 columns of 1000 (under {LOST_APART} of the band's full width, 8 \
             rows): no column"
        ),
        got.is_empty(),
        &got,
    );
    // a junk run over the first line in the middle one of the 3 columns before the lost line (each way): the median of
    // the 3 middles stays the middle of the two lines (the mean moves 6.7 rows towards the line that stays)
    let n = 500;
    let mut a =
        Arrays { top: vec![100.0; n], bot: vec![123.0; n], runs: vec![2; n], c1: vec![101.5; n], c2: vec![121.5; n] };
    for x in 200..240 {
        (a.bot[x], a.runs[x], a.c2[x]) = (103.0, 1, 101.5);
    }
    for x in [198, 241] {
        (a.top[x], a.c1[x], a.runs[x]) = (60.0, 61.5, 3);
    }
    let got = a.lost(3.0, None);
    c.check(
        "a junk run 40 rows over the first line in the middle one of the 3 columns before (each way): the 40 columns \
         with one line",
        got == span(200, 240),
        &got,
    );
    // two lines again 20 rows apart after a lost stretch of lines 30 rows apart, each 22 rows high: 0.6 of the
    // distance (18 rows) or more ends the stretch, though under one line's height
    let x = |k: usize| 6.0 * k as f64;
    let mut a = Arrays {
        top: (0..300).map(x).collect(),
        bot: (0..300).map(|k| x(k) + 52.0).collect(),
        runs: vec![2; 300],
        c1: (0..300).map(|k| x(k) + 11.0).collect(),
        c2: (0..300).map(|k| x(k) + 41.0).collect(),
    };
    for k in 200..300 {
        (a.top[k], a.c1[k], a.runs[k]) = (a.c2[k] - 11.0, a.c2[k], 1);
    }
    for k in 260..300 {
        (a.c1[k], a.top[k], a.runs[k]) = (a.c2[k] - 20.0, a.c2[k] - 31.0, 2);
    }
    let got = a.lost(3.0, None);
    c.check(
        "two lines 20 rows apart again after a stretch with one line (0.6 of the distance of 30 rows or more): the \
         stretch ends there",
        got == span(200, 260),
        &got.iter().rev().take(5).collect::<Vec<_>>(),
    );
}

#[test]
fn text_beside_a_steep_part() {
    let mut c = checks();
    let top: Vec<f64> = (0..100).map(|x| 50.0 + 4.0 * x as f64).collect();
    let bot: Vec<f64> = top.iter().map(|t| t + 3.0).collect();
    let text = |t: &[f64], b: &[f64]| flat_beside_steep(t, b, 1.5, None, TEXT_RUNS);
    let around =
        |got: &[bool]| got[41..45].iter().all(|&v| v) && !got[..35].iter().any(|&v| v) && !got[52..].iter().any(|&v| v);
    let mut flat = top.clone();
    let level = flat[40];
    for v in &mut flat[40..46] {
        *v = level;
    }
    let got = text(&flat, &bot);
    c.check(
        "the top edge level for 6 columns where the curve moves 4 rows for each column: those columns, and 3 on each \
         side",
        around(&got),
        &set(&got),
    );
    c.check("a steep curve with no text: no column", set(&text(&top, &bot)).is_empty(), &set(&text(&top, &bot)));
    let mut flat_b = bot.clone();
    let level = flat_b[45];
    for v in &mut flat_b[40..46] {
        *v = level;
    }
    let got = text(&top, &flat_b);
    c.check(
        "the bottom edge level for 6 columns where the curve moves 4 rows for each column (text under the curve): \
         those columns",
        around(&got),
        &set(&got),
    );
    let mut t2: Vec<f64> = (0..100).map(|x| 50.0 + 2.0 * x as f64).collect();
    let mut b2: Vec<f64> = t2.iter().map(|t| t + 4.0).collect();
    let level = t2[40];
    for v in &mut t2[39..42] {
        *v = level;
    }
    b2[41] += 2.5;
    let got = text(&t2, &b2);
    c.check(
        "a JPEG break: the top edge level for 3 columns and the bottom edge 3.2 rows a column there, on a curve that \
         moves 2 rows a column (under 2 line widths in 9 columns): no column",
        set(&got).is_empty(),
        &set(&got),
    );
    let got = text(&[50.0; 100], &[53.0; 100]);
    c.check("a level curve: no column", set(&got).is_empty(), &set(&got));
}

#[test]
fn steps_check() {
    let mut c = checks();
    // (a grid 1000 pixels wide: a step of text is 2 to 12 columns)
    let n = 1000;
    let steps = |top: &[f64], bot: &[f64], runs: &[usize], c1: &[f64], c2: &[f64]| -> Vec<Step> {
        height_steps(&Lines { top, bot, runs, c1, c2 }, 2.0, 0, &Limits::default()).into_iter().map(|s| s.1).collect()
    };
    let (top, bot, ones, mid) = (vec![100.0; n], vec![104.0; n], vec![1usize; n], vec![102.0; n]);
    let got = steps(&top, &bot, &ones, &mid, &mid);
    c.check("a band with no step: no step", got.is_empty(), &got);
    let mut text = bot.clone();
    for v in &mut text[80..84] {
        *v += 9.0;
    }
    let got = steps(&top, &text, &ones, &mid, &mid);
    c.check("the band 9 rows higher for 4 columns (4.5 line widths): a step of text", got.contains(&Step::Text), &got);
    let mut low = bot.clone();
    for v in &mut low[80..84] {
        *v += 7.0;
    }
    let got = steps(&top, &low, &ones, &mid, &mid);
    c.check(
        "the band 7 rows higher for 4 columns (3.5 line widths): no step (the real pictures go to 3)",
        got.is_empty(),
        &got,
    );
    let half = |a: f64, b: f64| -> Vec<f64> { (0..n).map(|x| if x < 500 { a } else { b }).collect() };
    let runs: Vec<usize> = (0..n).map(|x| if x < 500 { 2 } else { 1 }).collect();
    let got = steps(&top, &half(114.0, 104.0), &runs, &mid, &half(112.0, 102.0));
    c.check(
        "two lines 10 rows apart that become one line suddenly, in the place of the first: a step of a lost line",
        got.first() == Some(&Step::Line),
        &got,
    );
    let got = steps(&top, &vec![114.0; n], &runs, &mid, &half(112.0, 102.0));
    c.check("two lines that become one run with the same height (a steep part): no step", got.is_empty(), &got);
}

#[test]
fn apart_form_and_grid_row() {
    let mut c = checks();
    let b = band_with(&blue(&[(100, 103, 10, 790), (206, 209, 300, 460)]), vec![200.0]);
    c.check(
        "a line of 160 columns 6 rows under a dB grid row: apart",
        (b.apart - 160.0 / 780.0).abs() < 0.01,
        &b.apart,
    );
    let b = band_of(&[(190, 220, 300, 460)]);
    c.check("a block of 160 columns that is 30 rows thick (not a line): not apart", b.apart == 0.0, &b.apart);
}

#[test]
fn piece_not_kept_gives_no_rows() {
    let mut c = checks();
    // (the widest piece; a wide piece beside it; a word of 60 columns, 94 rows under the wide piece: not kept; a
    // piece of 40 columns, 4 rows under the wide piece and 87 rows over the word)
    let b = band_with(
        &blue(&[(100, 103, 10, 490), (104, 107, 500, 700), (200, 206, 520, 580), (110, 113, 530, 570)]),
        Vec::new(),
    );
    let bot = b.full_bot[550 - b.x0];
    c.check(
        "a piece near the wide piece, in the columns of a word that is not kept: a part of the band",
        near(bot, 112.5) && b.pieces == 3,
        &(bot, b.pieces),
    );
}
