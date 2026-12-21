//! The automatic read's rules for the forms of a real screen copy (steep, narrow peaks and dips at 8 to 16 kHz, a curve
//! that goes out of the grid), on drawn bands and arrays: the checks of tests\tracer\test_trace_steep_end.py, their
//! names kept (_continued with edge_slope, comes_in, flat_beside_steep's line_edge, height_steps with meet,
//! average_rows, out_parts, steep_exit, grid_edges, line_middles). The file's checks of a whole read and of the
//! tracer's window are R24's and the window's; their look-alikes' band steps are checked against python-final in
//! band_recorded.rs.

mod auto_kit;
mod band_kit;
mod common;

use band_kit::{CREAM, Colour, drawn};
use testkit::checks;
use tracer::auto::band::{Band, Limits, Plot, TEXT_RUNS, band};
use tracer::auto::band_checks::{height_steps, meet, out_parts};
use tracer::auto::band_cuts::{
    BandLines, Kept, Lines, comes_in, continued, edge_slope, flat_beside_steep, grid_edges, steep_exit,
};
use tracer::auto::band_lines::{average_rows, line_middles};
use tracer::auto::band_np::{Img, Mask};

const BLUE: Colour = [0, 72, 180];

fn set(a: &[bool]) -> Vec<usize> {
    (0..a.len()).filter(|&x| a[x]).collect()
}

fn band_of(rgb: &tracer::Rgb) -> Band {
    let plot = Plot { x0: 10.0, x1: 589.0, y0: 10.0, y1: 290.0, hy: Vec::new() };
    band(rgb, &plot, CREAM.map(f64::from), BLUE.map(f64::from), None, &Limits::default()).expect("a band")
}

#[test]
fn steep_line_not_cut() {
    let mut c = checks();
    let mut blocks = vec![(100, 104, 10, 590, BLUE)];
    for x in 10usize..590 {
        // (from column 300 the line falls 12 rows for each column)
        let y = 110 + x.saturating_sub(300) * 12;
        if y + 4 < 290 {
            blocks.push((y, y + 4 + if x >= 300 { 12 } else { 0 }, x, x + 1, BLUE));
        }
    }
    let b = band_of(&drawn(600, 300, CREAM, &blocks));
    for x in [303usize, 306, 310] {
        let y = 110 + (x - 300) * 12;
        let bot = b.full_bot[x - b.x0];
        c.check(
            &format!(
                "a line that falls 12 rows for each column beside a level line: its rows are kept at column {x} (the \
                 band's bottom edge within 2 rows of {})",
                y + 16
            ),
            (bot - (y as f64 + 15.5)).abs() <= 2.0,
            &bot,
        );
    }
}

fn mask_of(w: usize, h: usize, blocks: &[(usize, usize, usize, usize)]) -> Mask {
    let mut m = Mask::new(w, h);
    for &(r0, r1, c0, c1) in blocks {
        for y in r0..r1.min(h) {
            for x in c0..c1 {
                m.set(x, y, true);
            }
        }
    }
    m
}

#[test]
fn line_that_falls_to_the_end() {
    let mut c = checks();
    type Pair = (Option<(usize, usize)>, Option<(usize, usize)>);
    let end: [Pair; 14] = [
        (Some((30, 36)), Some((52, 58))),
        (Some((24, 30)), Some((48, 54))),
        (Some((20, 25)), Some((46, 50))),
        (Some((18, 22)), Some((45, 48))),
        (Some((20, 28)), Some((46, 53))),
        (Some((27, 41)), Some((42, 56))),
        (Some((38, 72)), None),
        (Some((51, 84)), Some((85, 86))),
        (Some((66, 77)), Some((79, 92))),
        (Some((76, 81)), Some((89, 96))),
        (Some((80, 83)), Some((93, 96))),
        (Some((81, 84)), Some((92, 95))),
        (Some((82, 84)), Some((91, 94))),
        (None, Some((91, 93))),
    ];
    // (two level lines)
    let mut blocks = vec![(40, 44, 0, 30), (60, 64, 0, 30)];
    for (i, pair) in end.iter().enumerate() {
        for (a, b) in [pair.0, pair.1].into_iter().flatten() {
            blocks.push((a, b, 30 + i, 31 + i));
        }
    }
    let solid = mask_of(30 + end.len(), 130, &blocks);
    let lost_of = |m: &Mask| -> Vec<(usize, usize)> {
        let stay = continued(m, 4, 7, Some((0.0, 129.0)));
        (40..43).map(|x| (x, (0..m.h).filter(|&y| m.at(x, y) && !stay.at(x, y)).count())).filter(|q| q.1 > 0).collect()
    };
    let lost = lost_of(&solid);
    c.check(
        "two lines that fall steeply to the band's end: all rows are kept in the upper line's last 3 columns (columns \
         40 to 42)",
        lost.is_empty(),
        &lost,
    );
    // (the mirror form: two lines that go up steeply to the band's end. The part of a run left out is then below the
    // part kept, and the track continues where the whole run touches it: its top row, not only the part's top row)
    let mut up = Mask::new(solid.w, solid.h);
    for y in 0..solid.h {
        for x in 0..solid.w {
            up.set(x, y, solid.at(x, solid.h - 1 - y));
        }
    }
    let lost = lost_of(&up);
    c.check(
        "two lines that go up steeply to the band's end (the mirror form): all rows are kept in the lower line's last \
         3 columns (columns 40 to 42)",
        lost.is_empty(),
        &lost,
    );
}

#[test]
fn edge_slope_s_rules() {
    let mut c = checks();
    let last: [Kept; 3] = [(10, 50, 60, 50, 60), (11, 50, 63, 50, 66), (12, 50, 66, 50, 72)];
    c.check(
        "edge_slope: a bottom edge that moves 6 rows for each column, twice: at the next column 78 rows, margin 5",
        edge_slope(&last, 4, 13) == Some((78.0, 5.0)),
        &edge_slope(&last, 4, 13),
    );
    c.check("edge_slope: a top edge that does not move: none", edge_slope(&last, 3, 13).is_none(), &"");
    let jump: [Kept; 3] = [(10, 50, 60, 50, 60), (11, 50, 61, 50, 61), (12, 50, 75, 50, 75)];
    c.check(
        "edge_slope: a jump of 14 rows after a move of 1 row (text): none",
        edge_slope(&jump, 4, 13).is_none(),
        &"",
    );
    let apart: [Kept; 3] = [(10, 0, 0, 0, 60), (11, 0, 0, 0, 66), (13, 0, 0, 0, 72)];
    c.check("edge_slope: columns that are not side by side: none", edge_slope(&apart, 4, 14).is_none(), &"");
}

#[test]
fn comes_in_s_rules() {
    let mut c = checks();
    let e = (18.0, 569.0);
    c.check(
        "comes_in: a track from the bottom edge row that moves up 15 rows for each column: a line",
        comes_in(&[(0, 560, 569), (1, 530, 569), (2, 500, 569)], e),
        &"",
    );
    c.check(
        "comes_in: a level track on the bottom edge row (a grid line in the curve's color): not a line",
        !comes_in(&[(0, 566, 569), (1, 566, 569), (2, 566, 569)], e),
        &"",
    );
    c.check(
        "comes_in: a track that moves up, 40 rows from the edge: not a line",
        !comes_in(&[(0, 500, 529), (1, 470, 529), (2, 440, 529)], e),
        &"",
    );
    c.check("comes_in: 2 columns only: not yet", !comes_in(&[(0, 560, 569), (1, 530, 569)], e), &"");
    c.check(
        "comes_in: a track from the bottom edge row that moves up 1 row for each column: a line",
        comes_in(&[(0, 567, 570), (1, 566, 569), (2, 565, 568)], e),
        &"",
    );
    c.check(
        "comes_in: a track from the top edge row that moves down 1 row for each column: a line",
        comes_in(&[(0, 18, 21), (1, 19, 22), (2, 20, 23)], e),
        &"",
    );
    c.check(
        "comes_in: a track from the bottom edge row that moves up half a row for each column: not a line",
        !comes_in(&[(0, 567, 570), (1, 567, 569), (2, 566, 569)], e),
        &"",
    );
}

#[test]
fn dip_beside_a_steep_line() {
    let mut c = checks();
    let (n, lw) = (60, 3.0);
    let x: Vec<f64> = (0..n).map(|v| v as f64).collect();
    // (the top edge: a channel that falls 10 rows for each column; the bottom edge: the other channel's dip)
    let steep: Vec<f64> = x.iter().map(|x| 100.0 + 10.0 * x).collect();
    let dip: Vec<f64> = x.iter().map(|x| 400.0 + 0.05 * (x - 30.0).powi(2)).collect();
    let runs = vec![2usize; n];
    let first: Vec<f64> = steep.iter().map(|s| s + 30.0).collect();
    let c1: Vec<f64> = steep.iter().map(|s| s + 15.0).collect();
    let with = |edge: &[f64], c2: Vec<f64>| -> Vec<usize> {
        set(&flat_beside_steep(
            &steep,
            edge,
            lw,
            Some(&BandLines { runs: &runs, first: &first, c1: &c1, c2: &c2 }),
            TEXT_RUNS,
        ))
    };
    // (a line 3 rows high)
    let got = with(&dip, dip.iter().map(|d| d - 1.5).collect());
    c.check("a dip of one channel beside a steep channel: no column", got.is_empty(), &got);
    c.check(
        "the same with no lines given (as before): the columns of the dip",
        flat_beside_steep(&steep, &dip, lw, None, TEXT_RUNS).iter().any(|&v| v),
        &"",
    );
    let level_then = |step: f64| -> Vec<f64> {
        let mut e = dip.clone();
        let flat = e[30];
        for v in &mut e[26..34] {
            *v = flat;
        }
        for v in &mut e[34..] {
            *v += step; // (the end of a word: the edge jumps back to the curve)
        }
        e
    };
    let text = level_then(12.0);
    let got = with(&text, text.iter().map(|t| t - 6.0).collect());
    c.check(
        "a level edge of text 12 rows high beside a steep channel: its columns",
        (27..33).all(|x| got.contains(&x)),
        &got,
    );
    // (each rule of line_edge alone: a line of the usual height whose edge jumps 3 line widths at the end of a word,
    // and a smooth edge of a line 3 line widths high, are text)
    let jump = level_then(3.0 * lw);
    let got = with(&jump, jump.iter().map(|t| t - lw / 2.0).collect());
    c.check(
        "a level edge of the usual line height (1 line width) that jumps 3 line widths at a word's end, beside a steep \
         channel: text (the edge must bend by less than 1.5 line widths)",
        (27..33).all(|x| got.contains(&x)),
        &got,
    );
    let got = with(&dip, dip.iter().map(|d| d - 1.5 * lw).collect());
    c.check(
        "a smooth level edge of a line 3 line widths high beside a steep channel: text (a line is 0.75 to 2 line widths \
         high)",
        (28..33).all(|x| got.contains(&x)),
        &got,
    );
}

#[test]
fn lines_that_meet() {
    let mut c = checks();
    let (n, lw) = (40, 1.6);
    let c2 = vec![100.0; n];
    let c1: Vec<f64> = (0..n).map(|x| if x < 20 { 100.0 - 8.0 * (20 - x) as f64 } else { 100.0 }).collect();
    let runs: Vec<usize> = (0..n).map(|x| if x < 20 { 2 } else { 1 }).collect();
    let top: Vec<f64> = c1.iter().map(|v| v - 1.5).collect();
    let bot: Vec<f64> = c2.iter().map(|v| v + 1.5).collect();
    let l = Lines { top: &top, bot: &bot, runs: &runs, c1: &c1, c2: &c2 };
    c.check(
        "meet(): both lines, moved by their slopes, are in the rows of the one line: met",
        meet(&l, lw, 20, 20),
        &"",
    );
    let steps = height_steps(&l, lw, 0, &Limits::default());
    c.check("height_steps: two lines that met: no step", steps.is_empty(), &steps);
    // (8 rows over it, level: not coming)
    let c1b: Vec<f64> = (0..n).map(|x| if x < 20 { 92.0 - (20 - x) as f64 } else { 100.0 }).collect();
    let topb: Vec<f64> = c1b.iter().map(|v| v - 1.5).collect();
    let l2 = Lines { top: &topb, bot: &bot, runs: &runs, c1: &c1b, c2: &c2 };
    c.check("meet(): an upper line 8 rows away that does not come down: not met", !meet(&l2, lw, 20, 20), &"");
    let steps = height_steps(&l2, lw, 0, &Limits::default());
    c.check(
        "height_steps: the upper line lost there: a step",
        !steps.is_empty() && steps.iter().all(|s| s.1 == tracer::auto::band_checks::Step::Line),
        &steps,
    );
}

/// np.allclose's rule: within 1e-8 and 1e-5 of the wanted value.
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8 + 1e-5 * b.abs()
}

#[test]
fn average_rows_s_rules() {
    let mut c = checks();
    let (n, lw) = (30, 3.0);
    let (top, bot, c1, c2) = (vec![100.0; n], vec![200.0; n], vec![110.0; n], vec![196.0; n]);
    let runs = vec![2usize; n];
    let l = Lines { top: &top, bot: &bot, runs: &runs, c1: &c1, c2: &c2 };
    let got = average_rows(&l, lw, Some(&vec![true; n]));
    c.check(
        "two lines, one steep: the middle of the lines (153), not of the band's edges (150)",
        got.iter().all(|&v| close(v, 153.0)),
        &&got[..3],
    );
    let got = average_rows(&l, lw, Some(&vec![false; n]));
    c.check(
        "two level lines: the middle of the band's edges (150), as before",
        got.iter().all(|&v| close(v, 150.0)),
        &&got[..3],
    );
    // (two lines that cross at a steep part)
    let x: Vec<f64> = (0..n).map(|v| v as f64).collect();
    let (a1, a2): (Vec<f64>, Vec<f64>) = x.iter().map(|x| (100.0 + 10.0 * x, 300.0 - 2.0 * x)).unzip();
    let top: Vec<f64> = (0..n).map(|k| a1[k].min(a2[k]) - 1.5).collect();
    let bot: Vec<f64> = (0..n).map(|k| a1[k].max(a2[k]) + 1.5).collect();
    let runs: Vec<usize> = (0..n).map(|k| if (a1[k] - a2[k]).abs() < 20.0 { 1 } else { 2 }).collect();
    let c1m: Vec<f64> = (0..n).map(|k| if runs[k] >= 2 { a1[k].min(a2[k]) } else { f64::NAN }).collect();
    let c2m: Vec<f64> = (0..n).map(|k| if runs[k] >= 2 { a1[k].max(a2[k]) } else { f64::NAN }).collect();
    let steep = vec![true; n];
    let got = average_rows(&Lines { top: &top, bot: &bot, runs: &runs, c1: &c1m, c2: &c2m }, lw, Some(&steep));
    let one: Vec<usize> = (0..n).filter(|&k| runs[k] == 1).collect();
    c.check(
        "two lines that cross (one line for 3 columns): those columns on the straight line of the true middle",
        one.iter().all(|&k| close(got[k], (a1[k] + a2[k]) / 2.0)),
        &one.iter().map(|&k| (got[k], (a1[k] + a2[k]) / 2.0)).collect::<Vec<_>>(),
    );
    let after = one[one.len() - 1] + 1;
    let mut runs2 = runs.clone();
    let mut top2 = top.clone();
    for k in after..n {
        (runs2[k], top2[k]) = (0, f64::NAN);
    }
    let got = average_rows(&Lines { top: &top2, bot: &bot, runs: &runs2, c1: &c1m, c2: &c2m }, lw, Some(&steep));
    c.check(
        "the same with no band after the crossing: no value in those columns",
        one.iter().all(|&k| got[k].is_nan()),
        &one.iter().map(|&k| got[k]).collect::<Vec<_>>(),
    );
}

#[test]
fn out_parts_s_rules() {
    let mut c = checks();
    let inside = |n: usize, gap: std::ops::Range<usize>| -> Vec<bool> { (0..n).map(|x| !gap.contains(&x)).collect() };
    let touch = |n: usize, at: &[(usize, f64)]| -> Vec<f64> {
        let mut t = vec![0.0; n];
        for &(x, v) in at {
            t[x] = v;
        }
        t
    };
    let (ends, middle) = out_parts(&inside(100, 90..100), &touch(100, &[(93, 1.0)]), &[]);
    c.check(
        "out_parts: the end after a column that touches the bottom edge: out (the columns 90 to 99)",
        ends == [(90, 100, 1, 93, 93)] && middle.is_empty(),
        &(&ends, &middle),
    );
    let (ends, middle) = out_parts(&inside(100, 90..100), &vec![0.0; 100], &[]);
    c.check(
        "out_parts: an end with no column at an edge (a faded end): not out",
        ends.is_empty() && middle.is_empty(),
        &(&ends, &middle),
    );
    let (_, middle) = out_parts(&inside(100, 40..50), &touch(100, &[(44, -1.0)]), &[]);
    c.check(
        "out_parts: a gap with a column at the top edge: out in the middle",
        middle == [(40, 50, -1, 44, 44)],
        &middle,
    );
    // (the traced columns next to the gap touch the bottom edge)
    let next = touch(100, &[(37, 1.0), (38, 1.0), (39, 1.0), (50, 1.0), (51, 1.0)]);
    let (_, middle) = out_parts(&inside(100, 40..50), &next, &[1]);
    c.check(
        "out_parts: a gap next to columns at the bottom edge, where the website cut the curves (clip): out in the \
         middle (one channel went out of the grid there)",
        middle == [(40, 50, 1, 39, 50)],
        &middle,
    );
    let (_, middle) = out_parts(&inside(100, 40..50), &next, &[]);
    c.check(
        "out_parts: the same gap where the website draws the curves past the edge (no clip): not out",
        middle.is_empty(),
        &middle,
    );
    let (_, middle) = out_parts(&inside(100, 40..50), &next, &[-1]);
    c.check("out_parts: the same gap with a cut at the top edge only: not out", middle.is_empty(), &middle);
    let (_, middle) =
        out_parts(&inside(1000, 400..403), &touch(1000, &[(398, 1.0), (399, 1.0), (403, 1.0), (404, 1.0)]), &[1]);
    c.check(
        "out_parts: a gap of 3 columns of 1000 next to columns at the bottom edge, where the website cut the curves: \
         not out (a straight line across it is nearly correct)",
        middle.is_empty(),
        &middle,
    );
    let (_, middle) =
        out_parts(&inside(1000, 400..406), &touch(1000, &[(398, 1.0), (399, 1.0), (406, 1.0), (407, 1.0)]), &[1]);
    c.check(
        "out_parts: a gap of 6 columns of 1000 (0.6 % of the width) next to the same columns: out in the middle",
        middle == [(400, 406, 1, 399, 406)],
        &middle,
    );
}

#[test]
fn steep_exit_s_rules() {
    let mut c = checks();
    // (a level line, and a line that falls 10 rows for each column and leaves at row 99)
    let mut blocks = vec![(20, 23, 0, 30)];
    blocks.extend((10..20).map(|x| (30 + (x - 10) * 7, 100.min(45 + (x - 10) * 10), x, x + 1)));
    let solid = mask_of(30, 100, &blocks);
    let top = vec![20.0; 30];
    let bot: Vec<f64> =
        (0..30).map(|x| (0..100).rev().find(|&y| solid.at(x, y)).map_or(f64::NAN, |y| y as f64 + 0.5)).collect();
    let got = set(&steep_exit(&solid, &top, &bot, (-0.5, 99.5), 0.0, 3.0));
    c.check(
        "steep_exit: the steep line's columns to the edge, and not the level line's columns",
        got.len() >= 5 && got.iter().all(|&x| (10..=19).contains(&x)),
        &got,
    );
    // (a level line along the edge: it goes out slowly)
    let solid2 = mask_of(30, 100, &[(96, 99, 0, 30)]);
    let got = set(&steep_exit(&solid2, &[96.0; 30], &[99.0; 30], (-0.5, 99.5), 0.0, 3.0));
    c.check("steep_exit: a level line at the edge: no column", got.is_empty(), &got);
}

#[test]
fn grid_edges_s_rules() {
    let mut c = checks();
    let hy = [40.0, 60.0, 240.0];
    let mut solid = mask_of(10, 280, &[(100, 110, 0, 10)]);
    let got = grid_edges(&hy, 10, 290, Some(&solid));
    c.check(
        "grid_edges: the top and bottom dB grid lines when no curve pixel is past them",
        got == (30.0, 230.0),
        &got,
    );
    // (a curve 5 rows past the bottom dB grid line: the website draws it there)
    for y in 235..240 {
        solid.set(3, y, true);
    }
    let got = grid_edges(&hy, 10, 290, Some(&solid));
    c.check(
        "grid_edges: the band's last row when a curve goes past the bottom dB grid line",
        got == (30.0, 279.0),
        &got,
    );
    let got = grid_edges(&[], 10, 290, None);
    c.check("grid_edges: with no dB grid lines, the band's first and last row", got == (0.0, 279.0), &got);
}

#[test]
fn line_middles_s_rules() {
    let mut c = checks();
    let cover = |blocks: &[(usize, usize, usize, usize)]| -> Img {
        let mut img = Img::new(8, 200);
        for &(r0, r1, c0, c1) in blocks {
            for y in r0..r1 {
                for x in c0..c1 {
                    img.set(x, y, 1.0);
                }
            }
        }
        img
    };
    // (a level line, and a line that falls 10 rows a column, broken by a JPEG: 2 pieces)
    let mut blocks = Vec::new();
    for x in 0..6 {
        blocks.extend([(10, 13, x, x + 1), (50 + 10 * x, 58 + 10 * x, x, x + 1), (60 + 10 * x, 66 + 10 * x, x, x + 1)]);
    }
    let m = line_middles(&cover(&blocks), 3.0, 0.0, &[]);
    c.check(
        "line_middles: a level line and a steep line in two pieces: 2 lines, the middles 11 and 57.4 (of rows 50 to 65)",
        m.count[0] == 2 && (m.m1[0] - 11.0).abs() < 0.01 && (m.m2[0] - 803.0 / 14.0).abs() < 0.01,
        &(m.count[0], m.m1[0], m.m2[0]),
    );
    c.check(
        "line_middles: the columns of the steep line that moves, between others: steep",
        m.steep[1..5].iter().all(|&s| s),
        &&m.steep[..6],
    );
    c.check("line_middles: an empty column: no line", m.count[7] == 0 && m.m1[7].is_nan(), &(m.count[7], m.m1[7]));
    // (a high run that does not move: a letter's stem)
    let stem = line_middles(&cover(&[(10, 13, 0, 8), (50, 70, 0, 8)]), 3.0, 0.0, &[]);
    c.check(
        "line_middles: a high run that does not move (a letter's stem): not steep",
        !stem.steep.iter().any(|&s| s),
        &"",
    );
    // (two lines in 2 columns only, then one: a piece of a word)
    let mut word: Vec<(usize, usize, usize, usize)> = blocks.iter().copied().filter(|b| b.2 < 2).collect();
    word.push((10, 13, 2, 8));
    let w = line_middles(&cover(&word), 3.0, 0.0, &[]);
    c.check("line_middles: two lines in 2 columns only: not steep", !w.steep.iter().any(|&s| s), &"");
}
