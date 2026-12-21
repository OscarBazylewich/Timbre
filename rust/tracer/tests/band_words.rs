//! The words of the curve's checks (trace_curve, trace_gaps, trace_band, trace_steps, trace_single: inventory 5's
//! TR-1248 to TR-1252), each form on a band made by hand on axes made by hand: a grid of 900 columns from column 10
//! (300 columns a decade, so column c of the grid is at 20 × 10^(c / 300) Hz) and 10 rows for each dB. The same words
//! on python-final's look-alikes: band_recorded.rs.

use std::sync::Arc;

use testkit::checks;
use tracer::auto::band::{Band, Cut, Limits};
use tracer::auto::band_checks::{
    CurveRead, NO_STRONG_CURVE, NO_TARGET_LINE, ONLY_GREY_LINE, curve_read, no_curve_check, single_check,
};
use tracer::auto::band_colour::Measurement;
use tracer::auto::band_np::Img;
use tracer::auto::{Axes, DbAt, Fit, Found, Grid, Want};

const N: usize = 901;

fn axes(db: bool) -> Axes {
    let fit = Fit { a: 10.0, b: 300.0, hits: 25, extra: 0, err: 0.0, resid: vec![0.0; 25], few: false };
    let grid = Grid {
        x0: 10.0,
        x1: 910.0,
        y0: 20,
        y1: 380,
        fit,
        vx: Vec::new(),
        hy: vec![(20.0, 1.0), (380.0, 1.0)],
        bg: [255.0; 3],
        noise: 0.0,
        d: Arc::new(Vec::new()),
        width: 1000,
        height: 400,
    };
    Axes {
        found: Found::Grid(Box::new(grid)),
        checks: Vec::new(),
        crop: Some((0, 0, 1000, 400)),
        hz: None,
        db: None,
        k10: 1.0,
        f1: 20.0,
        f2: 20000.0,
        rows: vec![20.0, 380.0],
        db_at: db.then_some(DbAt::Fit { v0: 100.0, k: -0.1 }),
        db_axis: db.then_some((62.0, 98.0)),
        label_words: Vec::new(),
        note: String::new(),
    }
}

/// A band of the grid's 901 columns from column 10: one line 3 rows high at rows 100 to 103, changed by `edit`.
fn band(edit: impl Fn(&mut Band)) -> Band {
    let top = vec![100.0; N];
    let mut b = Band {
        x0: 10,
        top: top.clone(),
        bot: vec![103.0; N],
        mid: vec![101.5; N],
        first: vec![103.0; N],
        c1: vec![101.5; N],
        c2: vec![101.5; N],
        m1: vec![101.5; N],
        m2: vec![101.5; N],
        mruns: vec![1; N],
        touch: vec![0; N],
        runs: vec![1; N],
        lw: 3.0,
        cut: Cut::default(),
        clip: vec![-1, 1],
        full_top: top,
        full_bot: vec![103.0; N],
        cover: Img::new(0, 0),
        pieces: 1,
        apart: 0.0,
    };
    edit(&mut b);
    b
}

/// The band with no curve in columns a..e (none before the cuts either: a part the picture doesn't have).
fn none_in(b: &mut Band, a: usize, e: usize) {
    for x in a..e {
        for v in [&mut b.top, &mut b.bot, &mut b.mid, &mut b.c1, &mut b.c2, &mut b.full_top, &mut b.full_bot] {
            v[x] = f64::NAN;
        }
        b.runs[x] = 0;
    }
}

fn read(b: &Band, db: bool) -> CurveRead {
    let mc = Measurement { colour: [26.0, 72.0, 160.0], share: 1.0, hue: 8, second: 0.0 };
    curve_read(&axes(db), &mc, b, &Limits::default()).expect("a grid")
}

/// The words of one check of a read: (ok, reason).
fn said(r: &CurveRead, name: &str) -> (bool, String) {
    let c = r.checks.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("no {name}"));
    (c.ok, c.reason.clone())
}

#[test]
fn the_checks_of_a_curve_that_passes() {
    let mut c = checks();
    let r = read(&band(|_| {}), true);
    let names: Vec<&str> = r.checks.iter().map(|k| k.name).collect();
    c.check(
        "automatic read: the curve's checks come in their sequence (trace_curve, trace_gaps, trace_band, trace_steps)",
        names == ["trace_curve", "trace_gaps", "trace_band", "trace_steps"],
        &names,
    );
    let words = [
        ("trace_curve", "The curve is on 100 % of the width of the grid."),
        ("trace_gaps", "All of the curve is traced."),
        ("trace_band", "The difference between the left and right curves is 0.0 dB or less on most of the curve."),
        ("trace_steps", "The difference between the left and right curves has no sudden steps."),
    ];
    let wrong: Vec<_> = words.iter().filter(|(n, w)| said(&r, n) != (true, (*w).to_owned())).collect();
    c.check(
        "automatic read: a curve on all of the grid's width, one line, no step: each check passes with today's words",
        wrong.is_empty() && r.out_words.is_empty() && r.curve_ok && r.got == 1.0,
        &(&wrong, &r.checks),
    );
    c.check(
        "automatic read: the curve \"Average\" is the band's middle on the crop's columns, in the measurement's colour",
        r.ys[10..911].iter().all(|&y| y == 101.5) && r.ys[..10].iter().all(|y| y.is_nan()) && r.colour == [26, 72, 160],
        &(&r.ys[..12], r.colour),
    );
}

#[test]
fn the_curve_check_s_words() {
    let mut c = checks();
    // (the last 30 columns have no curve; the band touched the grid's top edge at column 875)
    let r = read(
        &band(|b| {
            none_in(b, 871, N);
            b.touch[875] = -1;
        }),
        true,
    );
    let want = "The curve is on 96 % of the width of the grid. At 16.5 kHz, a channel curve goes above the grid. Traced \
                to 15.9 kHz.";
    c.check(
        "automatic read: trace_curve with an end out of the grid at the top: the share, where the curve goes out and \
         to where the app traced it (and out_words, for 3 Save's note)",
        said(&r, "trace_curve") == (true, want.to_owned())
            && r.out_words == "At 16.5 kHz, a channel curve goes above the grid. Traced to 15.9 kHz.",
        &(said(&r, "trace_curve"), &r.out_words),
    );
    let r = read(
        &band(|b| {
            none_in(b, 0, 20);
            b.touch[5] = 1;
        }),
        true,
    );
    c.check(
        "automatic read: trace_curve with the low end out of the grid at the bottom: from 20 Hz to where it goes out, \
         and from where the app traced it",
        said(&r, "trace_curve")
            .1
            .ends_with("From 20 Hz to 20.8 Hz, a channel curve goes below the grid. Traced from 23.3 Hz."),
        &said(&r, "trace_curve"),
    );
    // (the last 120 columns have no curve and touch no edge: a curve that is not traced there)
    let r = read(&band(|b| none_in(b, 781, N)), true);
    c.check(
        "automatic read: trace_curve fails for a curve on 86 % of the grid's width: \"Curve covers only 86% of the grid \
         width\"",
        said(&r, "trace_curve") == (false, "Curve covers only 86% of the grid width".to_owned()) && !r.curve_ok,
        &said(&r, "trace_curve"),
    );
    c.check(
        "automatic read: trace_curve with no measurement: \"No colored measurement curve found\", with the gray line's \
         sentence when one was found, \"No target curve found\" for an entry of a target",
        no_curve_check(Want::Any, false).reason == NO_STRONG_CURVE
            && no_curve_check(Want::Measurement, true).reason == format!("{NO_STRONG_CURVE}. {ONLY_GREY_LINE}")
            && no_curve_check(Want::Target, true).reason == NO_TARGET_LINE
            && !no_curve_check(Want::Any, false).ok,
        &(no_curve_check(Want::Measurement, true), no_curve_check(Want::Target, false)),
    );
}

#[test]
fn the_gaps_check_s_words() {
    let mut c = checks();
    let r = read(&band(|b| none_in(b, 400, 415)), true);
    c.check(
        "automatic read: trace_gaps fails for a part of 15 columns with no curve: \"Missed a 15-pixel gap in the \
         curve\"",
        said(&r, "trace_gaps") == (false, "Missed a 15-pixel gap in the curve".to_owned()),
        &said(&r, "trace_gaps"),
    );
    let r = read(
        &band(|b| {
            none_in(b, 400, 420);
            b.touch[410] = 1;
        }),
        true,
    );
    c.check(
        "automatic read: trace_gaps fails for a part out of the grid in the middle, with the frequencies of its two \
         sides",
        said(&r, "trace_gaps")
            == (false, "Between 428 Hz and 502 Hz, a channel curve goes below the grid and can't be traced".to_owned())
            && r.middle == [(400, 420, 1, 410, 410)],
        &(said(&r, "trace_gaps"), &r.middle),
    );
}

#[test]
fn the_band_and_steps_checks_words() {
    let mut c = checks();
    // (two lines 70 rows apart: 7 dB with 10 rows for each dB)
    let r = read(
        &band(|b| {
            b.runs = vec![2; N];
            b.c2 = vec![171.5; N];
            b.bot = vec![173.0; N];
        }),
        true,
    );
    c.check(
        "automatic read: trace_band fails for channels 7 dB apart, with the difference",
        said(&r, "trace_band")
            == (false, "Left/right difference is 7.0 dB. The image may contain multiple measurements.".to_owned()),
        &said(&r, "trace_band"),
    );
    let r = read(&band(|_| {}), false);
    c.check(
        "automatic read: with no dB axis trace_band fails with no words (axes_db_labels says why)",
        said(&r, "trace_band") == (false, String::new()),
        &said(&r, "trace_band"),
    );
    // (the band 13 rows higher for 3 columns: text that touches the curve)
    let r = read(
        &band(|b| {
            for v in &mut b.bot[400..403] {
                *v += 13.0;
            }
        }),
        true,
    );
    c.check(
        "automatic read: trace_steps fails for a sudden step of the band's height, at its frequency",
        said(&r, "trace_steps")
            == (
                false,
                "Sudden left/right jump at 431 Hz. Colored text or a missed channel curve may cause this.".to_owned(),
            ),
        &said(&r, "trace_steps"),
    );
}

#[test]
fn the_single_check_s_words() {
    let mut c = checks();
    let one = single_check(0.0, false, 0.0);
    c.check(
        "automatic read: trace_single passes with \"The image has one measurement.\"",
        one.ok && one.name == "trace_single" && one.reason == "The image has one measurement.",
        &one,
    );
    let many = [single_check(0.5, false, 0.0), single_check(0.0, true, 0.0), single_check(0.0, false, 0.2)];
    c.check(
        "automatic read: trace_single fails for a second hue on half of the columns, a line in a strong colour, or \
         pieces apart on 0.2 of the columns: \"Multiple measurements detected; traced the most prominent one\"",
        many.iter().all(|k| !k.ok && k.reason == "Multiple measurements detected; traced the most prominent one"),
        &many,
    );
}
