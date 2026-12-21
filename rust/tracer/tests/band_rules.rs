//! The automatic read's rules for what is a part of the curve's band, on drawn pictures and arrays: the checks of
//! tests\tracer\test_trace_band_rules.py, their names kept (band()'s gray rule, its pale pieces, its steep near pieces
//! and the piece past the widest piece's end; pale_lines; flat_beside_steep; height_steps; lost_channel's line that was
//! no channel and LOST_CLOSING; measurement_colour's pale stages; faded_ends with the band's bottom edge; comes_in;
//! steep_exit's peak or dip at the edge; uniform_rows and weak_ticks; straight_gap). The file's checks of a whole read
//! ("read within 0.5 dB", auto_read's later reads, the target line) are R24's; their look-alikes' band steps are checked
//! against python-final in band_recorded.rs.

mod auto_kit;
mod band_kit;
mod common;

use band_kit::{CREAM, Colour, drawn};
use testkit::checks;
use tracer::Rgb;
use tracer::auto::LOGT;
use tracer::auto::band::{Band, Limits, NEAR_ONE_RUN, NEAR_PIECE_PX, PALE_PIECE, Plot, band};
use tracer::auto::band_checks::{STEP_TEXT, STEP_TEXT_PX, height_steps, straight_gap};
use tracer::auto::band_colour::measurement_colour;
use tracer::auto::band_cuts::{
    BandLines, LONG_LOST, Level, Lines, comes_in, faded_ends, flat_beside_steep, lost_channel, lost_channel_run,
    steep_exit,
};
use tracer::auto::band_lines::{PALE_LINE, PALE_LINE_COLS, pale_lines};
use tracer::auto::band_np::{Img, Mask};
use tracer::auto::plot::{strong_peaks, tick_fit, uniform_rows, weak_ticks};
use tracer::auto::{ALL_ENDS, Rules};

const BLUE: Colour = [26, 72, 160];
const GREEN: Colour = [46, 139, 87];
/// GREEN's darkness with 0.36 of its hue, and with none: the gray target line next to a green curve in a JPEG.
const PALE_GREEN: Colour = [98, 122, 97];
const GRAY: Colour = [112, 104, 91];

fn f(c: Colour) -> [f64; 3] {
    c.map(f64::from)
}

/// band() of a drawn picture: cream, a line of `colour` in rows 100 to 102 from column 10 to 789, and more blocks.
fn band_of(blocks: &[(usize, usize, usize, usize, Colour)], colour: Colour, limits: &Limits) -> Band {
    let mut all = vec![(100, 103, 10, 790, colour)];
    all.extend_from_slice(blocks);
    let rgb = drawn(800, 300, CREAM, &all);
    let plot = Plot { x0: 10.0, x1: 789.0, y0: 10.0, y1: 290.0, hy: Vec::new() };
    band(&rgb, &plot, f(CREAM), f(colour), None, limits).expect("a band")
}

fn bottom(b: &Band, x: usize) -> f64 {
    b.bot[x - b.x0]
}

fn near(a: f64, want: f64) -> bool {
    (a - want).abs() < 0.6
}

#[test]
fn pieces_that_are_no_part_of_the_curve() {
    let mut c = checks();
    let near_line = |col: Colour| (120, 123, 300, 361, col);
    let plain = Limits::default();
    let b = band_of(&[near_line(GREEN)], GREEN, &plain);
    c.check(
        "a near line of 61 pixels in the curve's green: a part of the band",
        near(bottom(&b, 330), 122.5),
        &bottom(&b, 330),
    );
    let b = band_of(&[near_line(PALE_GREEN)], GREEN, &plain);
    c.check(
        &format!(
            "the same line with 0.36 of the curve's hue (under {PALE_PIECE}: a piece of the gray target line that a JPEG \
             gave a little green): not a part of the band"
        ),
        near(bottom(&b, 330), 102.5),
        &bottom(&b, 330),
    );
    // (pale_lines would take it out of the band's columns too)
    let off = Limits { pale_piece: 0.0, pale_line: 0.0, ..plain };
    let b = band_of(&[near_line(PALE_GREEN)], GREEN, &off);
    c.check(
        "the same line without the rules for pale pieces and lines is a part of the band (they leave it out)",
        near(bottom(&b, 330), 122.5),
        &bottom(&b, 330),
    );
    let b = band_of(&[near_line(GRAY)], GREEN, &plain);
    c.check(
        "the same line in a gray as dark as the green (the target line, a grid line): not a part of the band",
        near(bottom(&b, 330), 102.5),
        &bottom(&b, 330),
    );
    // (a line that falls 1 row for each column, 4 rows high; with a second run of 2 rows in each third column)
    let mut blocks: Vec<_> = (0..30).map(|k| (110 + k, 114 + k, 300 + k, 301 + k, BLUE)).collect();
    blocks.extend((0..30).step_by(3).map(|k| (115 + k, 117 + k, 300 + k, 301 + k, BLUE)));
    let b = band_of(&blocks, BLUE, &plain);
    c.check(
        &format!(
            "a near piece of 30 pixels as high as it is wide, one run in 67 % of its columns (a steep line that a JPEG \
             broke: {} or more): a part of the band",
            NEAR_ONE_RUN.1
        ),
        near(bottom(&b, 315), 128.5),
        &bottom(&b, 315),
    );
}

#[test]
fn pale_line_joined_to_the_curve() {
    let mut c = checks();
    let lines = |second_hue: f32, a: usize, e: usize, rows: (usize, usize)| -> Level {
        let (mut cv, mut hue) = (Img::new(400, 200), Img::new(400, 200));
        for x in 0..400 {
            for y in 100..103 {
                cv.set(x, y, 1.0);
                hue.set(x, y, 100.0);
            }
        }
        for x in a..e {
            for y in rows.0..rows.1 {
                cv.set(x, y, 1.0);
                hue.set(x, y, second_hue);
            }
        }
        // (the count of runs of rows in each column)
        let nruns: Vec<usize> = (0..400)
            .map(|x| (0..200).filter(|&y| cv.at(x, y) > 0.5 && (y == 0 || cv.at(x, y - 1) <= 0.5)).count())
            .collect();
        pale_lines(&cv, &hue, &nruns, PALE_LINE)
    };
    let all = |a: usize, e: usize, v: usize| -> Level { (a..e).map(|x| (x, v)).collect() };
    let got = lines(25.0, 300, 340, (120, 123));
    c.check(
        &format!(
            "a second line under the curve for 40 columns with a quarter of its hue (under {PALE_LINE}): the last line \
             of those columns"
        ),
        got == all(300, 340, 1),
        &got.iter().take(3).collect::<Vec<_>>(),
    );
    let got = lines(25.0, 300, 340, (80, 83));
    c.check(
        "the same line over the curve: the first line of those columns",
        got == all(300, 340, 0),
        &got.iter().take(3).collect::<Vec<_>>(),
    );
    let got = lines(40.0, 300, 340, (120, 123));
    c.check("a second line with 0.4 of the curve's hue (a lighter channel): no column", got.is_empty(), &got);
    let got = lines(25.0, 300, 302, (120, 123));
    c.check(
        &format!("a line of 2 columns with a quarter of the hue (under {PALE_LINE_COLS} columns): no column"),
        got.is_empty(),
        &got,
    );
}

#[test]
fn piece_that_goes_on_from_a_kept_piece() {
    let mut c = checks();
    let plain = Limits::default();
    // (a kept near piece: the other channel)
    let near_piece = (120, 123, 300, 361, BLUE);
    // (13 columns from the column after the near piece, a row lower: the two touch at a corner only, two pieces)
    let short = |r0: usize, a: usize| (r0, r0 + 3, a, a + 13, BLUE);
    // (the band's bottom edge before its cuts: lost_channel leaves out the columns after a second line's end)
    let full = |b: &Band, x: usize| b.full_bot[x - b.x0];
    let b = band_of(&[near_piece, short(123, 361)], BLUE, &plain);
    c.check(
        &format!(
            "a piece of 13 pixels (under {NEAR_PIECE_PX}) from the column after a kept piece, next to its rows: a part \
             of the band"
        ),
        near(full(&b, 367), 125.5),
        &full(&b, 367),
    );
    let b = band_of(&[short(123, 361)], BLUE, &plain);
    c.check(
        "the same piece with no kept piece before it: not a part of the band",
        near(full(&b, 367), 102.5),
        &full(&b, 367),
    );
    let b = band_of(&[near_piece, short(126, 361)], BLUE, &plain);
    c.check(
        "the same piece from 4 rows under the kept piece's last row (2 at most): not a part of the band",
        near(full(&b, 367), 102.5),
        &full(&b, 367),
    );
    let b = band_of(&[near_piece, short(123, 364)], BLUE, &plain);
    c.check(
        "the same piece 4 columns after the kept piece's end (2 at most): not a part of the band",
        near(full(&b, 370), 102.5),
        &full(&b, 370),
    );
}

#[test]
fn flat_edge_that_is_no_text() {
    let mut c = checks();
    let n = 60;
    // (falls 6 rows for each column: 3 line widths)
    let top: Vec<f64> = (0..n).map(|x| 50.0 + 6.0 * x as f64).collect();
    let cut = |flat: usize, runs: usize| -> usize {
        let mut bot: Vec<f64> = top.iter().map(|t| t + 8.0).collect();
        let a = 30 - flat / 2;
        let level = bot[a];
        for v in &mut bot[a..a + flat] {
            *v = level; // (the bottom edge level for `flat` columns)
        }
        let nruns = vec![runs; n];
        let first: Vec<f64> = top.iter().map(|t| t + 2.0).collect();
        let c1: Vec<f64> = top.iter().map(|t| t + 1.0).collect();
        let c2: Vec<f64> = bot.iter().map(|b| b - 1.0).collect();
        let line = BandLines { runs: &nruns, first: &first, c1: &c1, c2: &c2 };
        flat_beside_steep(&top, &bot, 2.0, Some(&line), Limits::default().text_runs).iter().filter(|&&v| v).count()
    };
    c.check(
        "a bottom edge level for 3 columns beside a top edge 3 line widths steep, two lines: no text",
        cut(3, 2) == 0,
        &cut(3, 2),
    );
    c.check(
        "the same where the band has 3 lines: text, its columns and 3 on each side are left out",
        cut(3, 3) == 7,
        &cut(3, 3),
    );
    c.check("level for 5 columns, two lines: text", cut(5, 2) == 7, &cut(5, 2));
    c.check("one line, level for 3 columns: no text", cut(3, 1) == 0, &cut(3, 1));
}

#[test]
fn small_rise_of_the_band_s_height() {
    let mut c = checks();
    let steps = |rise: f64, lw: f64| -> Vec<String> {
        let n = 400;
        let top = vec![100.0; n];
        let mut bot = vec![100.0 + lw; n];
        for v in &mut bot[200..203] {
            *v += rise;
        }
        let runs = vec![1usize; n];
        let mid: Vec<f64> = top.iter().map(|t| t + lw / 2.0).collect();
        let l = Lines { top: &top, bot: &bot, runs: &runs, c1: &mid, c2: &mid };
        height_steps(&l, lw, 0, &Limits::default()).iter().map(|s| format!("{:?}", s.1).to_lowercase()).collect()
    };
    let px = STEP_TEXT_PX;
    c.check(
        &format!("a rise of 6 pixels for 3 columns, a line of 1.2 pixels (5 line widths, under {px} pixels): no step"),
        steps(6.0, 1.2).is_empty(),
        &steps(6.0, 1.2),
    );
    c.check(
        &format!("a rise of 9 pixels there ({px} or more): a step"),
        steps(9.0, 1.2).contains(&"text".into()),
        &steps(9.0, 1.2),
    );
    c.check(
        &format!("a rise of 9 pixels, a line of 3 pixels (under {STEP_TEXT} line widths): no step"),
        steps(9.0, 3.0).is_empty(),
        &steps(9.0, 3.0),
    );
    c.check("a rise of 13 pixels there: a step", steps(13.0, 3.0).contains(&"text".into()), &steps(13.0, 3.0));
}

/// The band's lines for lost_channel: (top, bot, runs, c1, c2).
type Arrays = (Vec<f64>, Vec<f64>, Vec<usize>, Vec<f64>, Vec<f64>);

fn lines_of(a: &Arrays) -> Lines<'_> {
    Lines { top: &a.0, bot: &a.1, runs: &a.2, c1: &a.3, c2: &a.4 }
}

fn set(a: &[bool]) -> Vec<usize> {
    (0..a.len()).filter(|&x| a[x]).collect()
}

#[test]
fn line_that_was_no_channel() {
    let mut c = checks();
    let limits = Limits::default();
    // a line 3 rows high that falls `slope` rows for each column; in the columns `second` also a line 20 rows under it
    // at the first of them, that moves `second_slope` rows for each column
    let band = |n: usize, slope: f64, second: std::ops::Range<usize>, second_slope: f64| -> Arrays {
        let top: Vec<f64> = (0..n).map(|x| 100.0 + slope * x as f64).collect();
        let c1: Vec<f64> = top.iter().map(|t| t + 1.5).collect();
        let mut bot: Vec<f64> = top.iter().map(|t| t + 3.0).collect();
        let mut c2 = c1.clone();
        let mut runs = vec![1usize; n];
        for k in second.clone() {
            c2[k] = c1[second.start] + 20.0 + second_slope * (k - second.start) as f64;
            bot[k] = c2[k] + 1.5;
            runs[k] = 2;
        }
        (top, bot, runs, c1, c2)
    };
    let arrays = band(500, 0.8, 200..214, 0.0);
    let mut level = Level::new();
    let got = lost_channel(&lines_of(&arrays), 3.0, None, Some(&mut level), &limits);
    c.check(
        "a level line for 14 columns beside a curve that moves 0.8 rows for each column: no column left out, and its \
         14 columns are the second line's",
        set(&got).is_empty() && level == (200..214).map(|x| (x, 1)).collect::<Level>(),
        &(set(&got), &level),
    );
    let got = lost_channel(&lines_of(&arrays), 3.0, None, None, &limits);
    c.check(
        "the same without `level` (the text rule's look): the columns after it are left out",
        got[214..].iter().all(|&v| v),
        &set(&got),
    );
    let (top, mut bot, mut runs, c1, mut c2) = band(500, 0.8, 0..200, 0.8);
    for k in 240..500 {
        (c2[k], bot[k], runs[k]) = (c1[k] + 20.0, c1[k] + 21.5, 2);
    }
    let mut level = Level::new();
    let got = lost_channel(&lines_of(&(top, bot, runs, c1, c2)), 3.0, None, Some(&mut level), &limits);
    c.check(
        "two lines that move together, the second lost for 40 columns after 200 with it: a channel, those 40 columns \
         are left out",
        set(&got) == (200..240).collect::<Vec<_>>() && level.is_empty(),
        &(set(&got), &level),
    );
    let mut level = Level::new();
    let got = lost_channel(&lines_of(&band(500, 0.8, 200..205, 0.8)), 3.0, None, Some(&mut level), &limits);
    c.check(
        &format!(
            "a second line that moves with the curve for 5 columns and is lost for 295 ({LONG_LOST} times as long or \
             more): no channel"
        ),
        set(&got).is_empty() && level.keys().copied().collect::<Vec<_>>() == (200..205).collect::<Vec<_>>(),
        &(set(&got), &level),
    );
    let mut level = Level::new();
    let got = lost_channel(&lines_of(&band(500, 0.8, 0..40, 0.8)), 3.0, None, Some(&mut level), &limits);
    c.check(
        &format!(
            "the same for 40 columns ({NEAR_PIECE_PX} or more: a channel's piece can be that wide), lost for 460: a \
             channel, the 460 columns are left out"
        ),
        set(&got) == (40..500).collect::<Vec<_>>() && level.is_empty(),
        &(set(&got).len(), &level),
    );
    // (a column with no curve next to the last one with two lines: one column only to fit a slope to)
    let n = 200;
    let (mut top, mut c1, mut c2, mut runs, mut bot) =
        (vec![99.0; n], vec![100.0; n], vec![110.0; n], vec![2; n], vec![111.0; n]);
    (top[49], c1[49], c2[49], bot[49], runs[49]) = (f64::NAN, f64::NAN, f64::NAN, f64::NAN, 0);
    for k in 51..n {
        (c2[k], bot[k], runs[k]) = (100.0, 101.0, 1);
    }
    let mut level = Level::new();
    let got = lost_channel(&lines_of(&(top, bot, runs, c1, c2)), 2.0, None, Some(&mut level), &limits);
    c.check(
        "a line lost one column after a column with no curve: the columns are left out (no error)",
        got[51..].iter().all(|&v| v) && level.is_empty(),
        &(set(&got), &level),
    );
}

#[test]
fn two_lines_that_meet_at_a_steep_part() {
    let mut c = checks();
    // (the band of a 600 px PNG look-alike, 20 columns: runs, top, bottom, the two lines' middles)
    let rows = [
        (2, 150.4, 182.5, 155.0, 179.3),
        (2, 141.2, 180.2, 148.4, 175.2),
        (2, 132.1, 175.7, 140.4, 169.1),
        (2, 123.2, 169.6, 131.9, 161.8),
        (3, 115.2, 163.2, 123.4, 162.2),
        (2, 108.6, 152.7, 115.6, 143.8),
        (2, 104.5, 142.9, 109.6, 134.9),
        (2, 103.4, 134.6, 106.1, 126.8),
        (2, 103.1, 119.5, 104.4, 116.6),
        (2, 103.7, 118.7, 105.3, 114.6),
        (1, 104.6, 113.4, 109.0, 109.0),
        (1, 106.8, 112.7, 109.8, 109.8),
        (1, 109.2, 116.4, 112.8, 112.8),
        (1, 111.7, 120.8, 116.2, 116.2),
        (1, 114.3, 125.6, 119.9, 119.9),
        (2, 116.4, 129.7, 118.2, 125.6),
        (2, 117.4, 134.3, 118.6, 130.1),
        (2, 115.8, 138.8, 117.6, 134.5),
        (2, 112.7, 143.9, 115.4, 139.1),
        (2, 109.5, 149.5, 112.6, 144.5),
    ];
    let a: Arrays = (
        rows.iter().map(|r| r.1).collect(),
        rows.iter().map(|r| r.2).collect(),
        rows.iter().map(|r| r.0).collect(),
        rows.iter().map(|r| r.3).collect(),
        rows.iter().map(|r| r.4).collect(),
    );
    let lost = |limits: &Limits| lost_channel_run(&lines_of(&a), 1.82, Some(5.89), Some(602), None, None, limits);
    let got = lost(&Limits::default());
    c.check(
        "two lines that close by 6 rows for each column and cross: no channel lost",
        set(&got).is_empty(),
        &set(&got),
    );
    let got = lost(&Limits { lost_closing: 99.0, ..Limits::default() });
    c.check(
        "the same without the rule: the columns of the crossing are left out (the look-alike failed)",
        set(&got).len() >= 5,
        &set(&got),
    );
    // (a channel lost where the lines close slowly: 14, 12, 10 rows apart, then one line in the first one's place)
    let c1 = vec![100.0; 12];
    let c2 = vec![114.0, 114.0, 114.0, 114.0, 114.0, 114.0, 112.0, 110.0, 100.0, 100.0, 100.0, 100.0];
    let runs: Vec<usize> = c2.iter().zip(&c1).map(|(b, a)| if b > a { 2 } else { 1 }).collect();
    let a: Arrays = (c1.iter().map(|v| v - 1.2).collect(), c2.iter().map(|v| v + 1.2).collect(), runs, c1, c2);
    let got = lost_channel_run(&lines_of(&a), 1.63, Some(3.0), Some(500), None, None, &Limits::default());
    c.check(
        "two lines that close by 1.2 line widths for each column, then one line: the channel is lost there",
        got[8..].iter().all(|&v| v),
        &set(&got),
    );
    // (the rate is for each column: 0.8 rows for each column over 7 columns with no curve is no steep closing)
    let n = 800;
    let mut c1 = vec![100.0; n];
    let mut c2: Vec<f64> = (0..n).map(|x| if x < 17 { 120.0 - 0.8 * x as f64 } else { 100.0 }).collect();
    let (mut top, mut bot): (Vec<f64>, Vec<f64>) =
        (c1.iter().map(|v| v - 1.2).collect(), c2.iter().map(|v| v + 1.2).collect());
    for v in [&mut top, &mut bot, &mut c1, &mut c2] {
        for x in &mut v[8..15] {
            *x = f64::NAN;
        }
    }
    let runs: Vec<usize> = c2.iter().zip(&c1).map(|(b, a)| if b > a { 2 } else { 1 }).collect();
    let got = lost_channel(&lines_of(&(top, bot, runs, c1, c2)), 1.63, Some(3.0), None, &Limits::default());
    c.check(
        "two lines that close by 0.8 rows for each column, 7 columns with no curve between them, then one line: the \
         channel is lost",
        got[17..].iter().all(|&v| v),
        &set(&got).len(),
    );
}

#[test]
fn second_measurement_in_the_background_s_hue() {
    let mut c = checks();
    let rgb = drawn(200, 100, [255, 255, 255], &[(30, 33, 0, 200, [150, 105, 105]), (60, 63, 0, 200, [105, 105, 150])]);
    let d: Vec<f32> = rgb
        .data
        .chunks(3)
        .map(|p| p.iter().map(|&v| (f64::from(v) - 255.0).powi(2)).sum::<f64>().sqrt() as f32)
        .collect();
    let plot = Plot { x0: 0.0, x1: 199.0, y0: 0.0, y1: 99.0, hy: Vec::new() };
    let mc = measurement_colour(&rgb, &plot, [255.0; 3], &d, None);
    c.check(
        "a pale red and a pale blue line on white: the second one is on half of the columns or more (trace_single \
         fails)",
        mc.is_none_or(|m| m.second >= 0.5),
        &mc,
    );
}

#[test]
fn ends_that_come_together() {
    let mut c = checks();
    let (n, lw) = (1000, 3.0);
    // (10 rows apart from column 30, together at column 0)
    let apart: Vec<f64> = (0..n).map(|x| 10f64.min(x as f64 / 3.0)).collect();
    let c1 = vec![100.0; n];
    let c2: Vec<f64> = c1.iter().zip(&apart).map(|(a, d)| a + d).collect();
    let runs: Vec<usize> = apart.iter().map(|&d| if d >= 4.5 { 2 } else { 1 }).collect();
    let top: Vec<f64> = c1.iter().map(|v| v - 1.5).collect();
    let bot: Vec<f64> = c2.iter().map(|v| v + 1.5).collect();
    let zone = Limits::default().ends_zone;
    let l = Lines { top: &top, bot: &bot, runs: &runs, c1: &c1, c2: &c2 };
    let old = faded_ends(&l, lw, None, false, zone);
    let got = faded_ends(&l, lw, None, true, zone);
    c.check(
        "two lines that come together at the left end: no column with the bottom edge (without it: the columns where \
         they are one line)",
        old[..10].iter().all(|&v| v) && set(&got).is_empty(),
        &(set(&old), set(&got)),
    );
    let mut c2b: Vec<f64> = c1.iter().map(|v| v + 10.0).collect();
    let mut runs_b = vec![2usize; n];
    for x in 0..15 {
        (c2b[x], runs_b[x]) = (c1[x], 1);
    }
    let bot_b: Vec<f64> = c2b.iter().map(|v| v + 1.5).collect();
    let got = faded_ends(&Lines { top: &top, bot: &bot_b, runs: &runs_b, c1: &c1, c2: &c2b }, lw, None, true, zone);
    c.check(
        "two lines 10 rows apart, the second lost in the first 15 columns: those 15 columns",
        set(&got) == (0..15).collect::<Vec<_>>(),
        &set(&got),
    );
}

#[test]
fn tip_one_column_before_the_edge() {
    let mut c = checks();
    let track = [(0, 540, 566), (1, 500, 569), (2, 470, 569), (3, 440, 569)];
    c.check(
        "comes_in: the tip of a steep line 3 rows from the bottom edge in its first column, at the edge in the next 3: \
         it comes in",
        comes_in(&track, (18.0, 569.0)),
        &"",
    );
    c.check(
        "comes_in: a level run 3 rows from the edge: not",
        !comes_in(&[(0, 563, 566), (1, 563, 566), (2, 563, 566), (3, 563, 566)], (18.0, 569.0)),
        &"",
    );
}

/// The band's edges of a drawn mask, as the Python tests find them: the first row with a pixel, and the row after the
/// last one less half a row (NaN in a column with none).
fn edges_of(m: &Mask) -> (Vec<f64>, Vec<f64>) {
    (0..m.w)
        .map(|x| {
            let rows: Vec<usize> = (0..m.h).filter(|&y| m.at(x, y)).collect();
            match (rows.first(), rows.last()) {
                (Some(&a), Some(&b)) => (a as f64, b as f64 + 0.5),
                _ => (f64::NAN, f64::NAN),
            }
        })
        .unzip()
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
fn exit_beside_the_line_s_own_tip() {
    let mut c = checks();
    // (a line that falls 10 rows for each column from row 4 and leaves in column 19, its tip in the next column 3
    // rows from the edge)
    let mut blocks: Vec<_> = (10..20).map(|x| (4 + (x - 10) * 10, 100.min(16 + (x - 10) * 10), x, x + 1)).collect();
    blocks.push((92, 97, 20, 21));
    let solid = mask_of(40, 100, &blocks);
    let (top, bot) = edges_of(&solid);
    let got = set(&steep_exit(&solid, &top, &bot, (-0.5, 99.5), 0.0, 2.0));
    c.check(
        "a steep line that leaves at the bottom with its tip in the next column: its columns are an exit",
        got.len() >= 3 && got.iter().all(|&x| (10..=19).contains(&x)),
        &got,
    );
    // (8 rows for each column down to the edge at column 20 and up again, 14 rows high)
    let blocks: Vec<_> = (10..31)
        .map(|x: usize| {
            let low = 99 - 8 * x.abs_diff(20);
            (low.saturating_sub(13), low + 1, x, x + 1)
        })
        .collect();
    let dip = mask_of(40, 100, &blocks);
    let (top, bot) = edges_of(&dip);
    let got = set(&steep_exit(&dip, &top, &bot, (-0.5, 99.5), 0.0, 3.0));
    c.check("a steep dip that touches the bottom edge and comes back: no exit", got.is_empty(), &got);
}

#[test]
fn db_grid_line_with_two_peaks() {
    let mut c = checks();
    let rules = Rules::default();
    let rows = [65, 143, 222, 300, 379, 457, 535, 614, 692, 771, 849, 928, 1006];
    let py: Vec<(f64, f64)> = rows
        .iter()
        .flat_map(|&r| {
            let ds: &[i32] = if r % 2 == 1 { &[0, 1] } else { &[-1, 0, 1] };
            ds.iter().map(move |&d| (f64::from(r + d), 100.0 + f64::from(d)))
        })
        .collect();
    let within =
        |got: &[(f64, f64)]| got.len() == 13 && got.iter().zip(&rows).all(|(g, &r)| (g.0 - f64::from(r)).abs() <= 1.0);
    let got = uniform_rows(&py, &rules);
    c.check(
        "13 dB grid lines, each with peaks in 2 or 3 rows next to each other: 13 rows, each within 1 row",
        within(&got),
        &got,
    );
    let py: Vec<(f64, f64)> = (10..60).step_by(5).flat_map(|r| [r, r + 2]).map(|r| (f64::from(r), 100.0)).collect();
    let got = uniform_rows(&py, &rules);
    c.check(
        "lines 5 rows apart, each with a second peak 2 rows after it: 10 rows (no two lines joined)",
        got.len() == 10,
        &got,
    );
    let got = uniform_rows(&rows.iter().map(|&r| (f64::from(r), 100.0)).collect::<Vec<_>>(), &rules);
    c.check("one peak for each line: the same 13 rows", within(&got), &got);
}

#[test]
fn tip_near_the_fitted_edge_row() {
    let mut c = checks();
    let track = [(0, 900, 975), (1, 860, 975), (2, 820, 975), (3, 780, 975)];
    c.check(
        "comes_in: a steep line's last row 2.05 rows before the bottom edge's fitted row: it comes in",
        comes_in(&track, (34.8, 976.05)),
        &"",
    );
    c.check("comes_in: the same line 3 rows before it: not", !comes_in(&track, (34.8, 977.0)), &"");
}

#[test]
fn light_grid_lines() {
    let mut c = checks();
    // 25 ticks from column 20, 200 columns for each decade: 10 heavy (100 high), 9 of 30, 6 of `light`
    let profile = |light: f32, stray: Option<usize>| -> Vec<f32> {
        let mut p = vec![0f32; 660];
        for (k, t) in LOGT.iter().enumerate() {
            let x = (20.0 + 200.0 * t).round_ties_even() as usize;
            p[x] = if k % 8 == 0 || k % 8 == 3 || k % 8 == 6 || k == 24 {
                100.0
            } else if k % 2 == 1 {
                30.0
            } else {
                light
            };
        }
        if let Some(s) = stray {
            p[s] = 20.0;
        }
        p
    };
    let fits = |p: &[f32]| {
        let (px, noise) = strong_peaks(p, 1.0);
        let fit = tick_fit(&px.iter().map(|q| q.x).collect::<Vec<_>>(), 200.0, ALL_ENDS, 15, None).expect("a fit");
        let more = weak_ticks(p, &px, noise, &fit, 200.0, ALL_ENDS);
        (fit, more)
    };
    let (fit, more) = fits(&profile(20.0, None));
    c.check(
        "6 light lines a fifth as high as the heavy ones: not strong peaks, and ticks of the second fit",
        fit.hits == 19 && more.hits == 25 && more.err <= 1.0,
        &(fit.hits, more.hits, more.err),
    );
    let (_, more) = fits(&profile(5.0, None));
    c.check("light lines a twentieth as high (under 0.1): no ticks", more.hits == 19, &more.hits);
    let (_, more) = fits(&profile(5.0, Some(330)));
    c.check("a weak peak 5 columns or more from each tick: no tick", more.hits == 19, &more.hits);
}

#[test]
fn part_with_no_curve_where_the_curve_goes_on_evenly() {
    let mut c = checks();
    let x: Vec<f64> = (0..60).map(f64::from).collect();
    let gap = |mut ys: Vec<f64>| {
        for v in &mut ys[26..34] {
            *v = f64::NAN;
        }
        ys
    };
    let ys = gap(x.iter().map(|&x| 100.0 + 0.5 * x + 0.004 * (x - 30.0).powi(2)).collect());
    c.check(
        "a gently bent curve with 8 columns left out: the curve goes on evenly",
        straight_gap(&ys, 25, 34, 1.5, Some(5.0)),
        &"",
    );
    let peak: Vec<f64> = ys.iter().zip(&x).map(|(y, &x)| y + if x > 33.0 { 12.0 } else { 0.0 }).collect();
    c.check(
        "the same with the right side 12 rows lower (a step in the part): not even",
        !straight_gap(&peak, 25, 34, 1.5, Some(5.0)),
        &"",
    );
    let bend = gap(x.iter().map(|&x| 100.0 + (x - 30.0).abs() * 2.0).collect());
    c.check(
        "two straight sides that meet at a tip in the part (the straight line across is 8 rows from it): not even",
        !straight_gap(&bend, 25, 34, 1.5, Some(5.0)),
        &"",
    );
    c.check(
        "under GAP_SIDE columns on a side, or a column with no curve there: not even",
        !straight_gap(&ys, 2, 34, 1.5, Some(5.0)) && !straight_gap(&ys, 27, 34, 1.5, Some(5.0)),
        &"",
    );
}

/// (A picture of one colour, to check that a band of no colour is none.)
#[test]
fn band_of_the_background_s_own_colour() {
    let mut c = checks();
    let rgb = Rgb::filled(100, 60, CREAM);
    let plot = Plot { x0: 5.0, x1: 90.0, y0: 5.0, y1: 50.0, hy: Vec::new() };
    let none = band(&rgb, &plot, f(CREAM), f(CREAM), None, &Limits::default()).is_none()
        && band(&rgb, &plot, f(CREAM), f(BLUE), None, &Limits::default()).is_none();
    c.check(
        "automatic read: band() of the background's own colour, or of a colour no pixel has, is none (1.7.17's None)",
        none,
        &"",
    );
}
