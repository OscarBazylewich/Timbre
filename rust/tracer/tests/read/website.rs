//! The automatic read of a graph from a CrinGraph website, ported from tests\tracer\test_trace_website.py with its
//! checks' names (those of a whole read; the axes' and the band's are in auto_*.rs and band_*.rs): on its look-alikes
//! recorded by rust\tools\record_read_fixtures.py (the true words stand in for the text reader), and the tracer's
//! part for the read (Tracer::take of a result, outputs, the target line's mark).

use crate::{auto_kit, band_kit, common};
use std::sync::Arc;

use crate::read_kit::*;
use base::pyjson::Value;
use base::text_reader::ReadError;
use eqset::py::round_places;
use testkit::{Checks, checks};
use tracer::auto::band::Limits;
use tracer::auto::band_checks::{curve_read, measured, single_check};
use tracer::auto::read::{auto_reads, prepare};
use tracer::auto::target::{TARGET_END, target_ends};
use tracer::auto::{AutoRead, Strip, StripWord, Strips, Want, auto_read, find_plot};
use tracer::trace::Matches;
use tracer::values::Setting;
use tracer::{Rgb, Tracer};

use crate::auto_kit::rules;
use crate::common::{field, list, number, text};

fn with(c: &mut Checks, name: &str, labels: &[&str], f: impl FnOnce(&mut Checks, &CaseRead, &Value)) {
    match (case(name), read(name)) {
        (Some(k), Some(r)) => f(c, &r, k),
        _ => c.skipped(NO_LOCAL, labels),
    }
}

fn avg(k: &Value) -> Vec<f64> {
    truth(k, "avg").expect("a true average")
}

fn tgt(k: &Value) -> Vec<f64> {
    truth(k, "tgt").expect("a true target")
}

/// test_trace_website.py's errors: (mean, largest) difference from the true curve between lo and hi Hz, and the share
/// of 20 Hz to 20 kHz (in octaves) that the points cover.
fn errors3(pts: Option<&[(f64, f64)]>, at: &[f64], lo: f64, hi: f64) -> Option<(f64, f64, f64)> {
    let p = pts.filter(|p| !p.is_empty())?;
    let e = errors(Some(p), at, lo, hi);
    let span = (p[p.len() - 1].0.min(20000.0) / p[0].0.max(20.0)).log2() / 1000f64.log2();
    Some((mean(&e)?, worst(&e)?, span))
}

fn errs(r: &AutoRead, at: &[f64]) -> Option<(f64, f64, f64)> {
    errors3(r.points.as_deref(), at, 20.5, 19500.0)
}

/// _worst: the largest difference of the curve's points from the true average between lo and hi Hz.
fn worst_avg(r: &AutoRead, k: &Value, lo: f64, hi: f64) -> Option<f64> {
    worst(&errors(r.points.as_deref(), &avg(k), lo, hi))
}

const CHECKS: [&str; 11] = [
    "axes_plot",
    "axes_grid",
    "axes_hz_labels",
    "axes_hz_range",
    "axes_db_labels",
    "axes_db_range",
    "trace_curve",
    "trace_gaps",
    "trace_band",
    "trace_steps",
    "trace_single",
];

#[test]
fn all_checks_pass() {
    let mut c = checks();
    let got = read("w1000").expect("the committed look-alike w1000");
    let r = got.r();
    let t = &r.tracer;
    c.check(
        "website graph 1000 px PNG: all checks pass",
        r.ok && failed(r).is_empty() && r.checks.len() == 11,
        &r.checks,
    );
    let names: Vec<&str> = r.checks.iter().map(|q| q.name).collect();
    c.check(
        "website graph: the checks come in their sequence, each one an axes_ or trace_ check",
        names == CHECKS,
        &names,
    );
    c.check(
        "website graph: one curve, named Average, the selected one, and its points",
        t.curves.len() == 1
            && t.curves[0].label == "Average"
            && t.cur == 0
            && r.curve == Some(0)
            && r.target.is_none()
            && r.points.is_some()
            && r.target_points.is_none(),
        &(t.curves.iter().map(|q| &q.label).collect::<Vec<_>>(), t.cur),
    );
    c.check(
        "website graph: the axis values are 20 Hz to 20 kHz and 80 dB to 40 dB, from the grid lines",
        (t.v.f1.as_str(), t.v.f2.as_str(), t.v.d1.as_str(), t.v.d2.as_str()) == ("20", "20000", "80", "40")
            && t.v_lines.len() == 25
            && t.grid_x.len() == 25
            && t.h_lines.len() == 9
            && t.v.every,
        &(&t.v, t.h_lines.len()),
    );
    let p = r.plot.expect("a crop");
    let px = t.px.as_ref().expect("a picture");
    c.check(
        "website graph: the tracer has the crop of the picture (the graph and a small margin)",
        t.width == p.2 - p.0 && t.height == p.3 - p.1 && (px.width, px.height) == (t.width, t.height),
        &(p, t.width, t.height),
    );
    c.check(
        "website graph: the green boxes of the window show the labels that the app used",
        t.label_words.len() >= 7,
        &t.label_words.len(),
    );
    let colour = t.curves[0].colour.expect("the curve's colour").map(f64::from);
    let near = [[0x1a, 0x48, 0xa0], [0x0d, 0x35, 0x7d]]
        .iter()
        .map(|d: &[i32; 3]| (0..3).map(|i| (colour[i] - f64::from(d[i])).powi(2)).sum::<f64>().sqrt())
        .fold(f64::INFINITY, f64::min);
    c.check("website graph: the curve has the color of the drawn channels (within 30)", near <= 30.0, &colour);
    c.check("website graph: a PNG is not loaded as a JPEG", !t.ta.jpeg, &t.ta.jpeg);
    let want = "Axes: 20 Hz to 20 kHz, 40 to 80 dB";
    c.check(
        "website graph: the axis note gives the two axes in one line",
        t.axis_note == want && t.detect_note == want,
        &(&t.axis_note, &t.detect_note),
    );
}

#[test]
fn curve_is_the_true_average() {
    let mut c = checks();
    for w in [600, 1000, 1400] {
        for jpeg in [false, true] {
            let form = format!("{w} px, {}", if jpeg { "JPEG" } else { "PNG" });
            let names = [
                format!(
                    "website graph 600, 1000 and 1400 px, PNG and JPEG: the average curve is less than 0.1 dB from the \
                     true average (mean), 0.5 dB at the worst point ({form})"
                ),
                format!("website graph: a JPEG is loaded as a JPEG, a PNG not ({form})"),
            ];
            with(
                &mut c,
                &format!("w{w}{}", if jpeg { "-jpeg60" } else { "" }),
                &[&names[0], &names[1]],
                |c, got, k| {
                    let r = got.r();
                    let e = errs(r, &avg(k));
                    c.check(&names[0], e.is_some_and(|e| e.0 < 0.1 && e.1 < 0.5 && e.2 > 0.96), &e);
                    c.check(&names[1], r.tracer.ta.jpeg == jpeg, &r.tracer.ta.jpeg);
                },
            );
        }
    }
}

#[test]
fn average_not_one_channel() {
    let mut c = checks();
    let k = case("w1000").expect("w1000");
    let got = read("w1000").expect("w1000");
    let r = got.r();
    let e = errs(r, &avg(k));
    let el = errs(r, &truth(k, "chans0").expect("the left channel"));
    let er = errs(r, &truth(k, "chans1").expect("the right channel"));
    c.check(
        "website graph: the curve is the average of the two channels, not one of them",
        matches!((e, el, er), (Some(e), Some(l), Some(r)) if e.0 < l.0 && e.0 < r.0 && e.1 < l.1 && e.1 < r.1),
        &(e, el, er),
    );
}

#[test]
fn grid_in_a_full_page() {
    let mut c = checks();
    for w in [600, 1000] {
        let name = format!("w{w}-page");
        let (k, got) = (case(&name).expect("a page"), read(&name).expect("a page"));
        let r = got.r();
        let tp = field(field(k, "truth"), "plot");
        let found = find_plot(&got.rgb, &rules());
        let off = found.grid().map(|g| {
            [(g.x0, "x0"), (g.x1, "x1"), (g.y0 as f64, "y0"), (g.y1 as f64, "y1")]
                .iter()
                .map(|(v, key)| (v - number(field(tp, key))).abs())
                .fold(0.0, f64::max)
        });
        c.check(
            &format!(
                "website graph in a full page: the app finds the grid within 1.5 pixels of its true edges ({w} px)"
            ),
            off.is_some_and(|o| o <= 1.5) && r.ok,
            &(off, failed(r)),
        );
        let e = errs(r, &avg(k));
        c.check(
            &format!(
                "website graph in a full page: the average curve is less than 0.1 dB from the true average ({w} px)"
            ),
            e.is_some_and(|e| e.0 < 0.1 && e.1 < 0.5),
            &e,
        );
    }
    // the state moved to the crop (1000 px: the crop's corner is not 0, 0)
    let (k, got) = (case("w1000-page").expect("a page"), read("w1000-page").expect("a page"));
    let r = got.r();
    let t = &r.tracer;
    let crop = r.plot.expect("a crop");
    let (cx, cy) = (crop.0 as f64, crop.1 as f64);
    let tr = field(k, "truth");
    let tp = |key: &str| number(field(field(tr, "plot"), key));
    let pw = tp("x1") - tp("x0");
    c.check(
        "website graph in a full page: the crop is the grid with the margins of the code (0.05 of the width at the \
         sides, 0.04 above, 0.07 below, cut at the picture's edges), within 2 pixels",
        cx > 0.0
            && cy > 0.0
            && (cx - (tp("x0") - 0.05 * pw)).abs() <= 2.0
            && (cy - (tp("y0") - 0.04 * pw)).abs() <= 2.0
            && (crop.2 as f64 - (got.rgb.width as f64).min(tp("x1") + 0.05 * pw)).abs() <= 2.0
            && (crop.3 as f64 - (tp("y1") + 0.07 * pw)).abs() <= 2.0,
        &(crop, pw),
    );
    let truth_words = words(k);
    let far: Vec<(String, f64)> = t
        .label_words
        .iter()
        .filter_map(|w| {
            let best = truth_words
                .iter()
                .filter(|q| q.text == w.text)
                .map(|q| {
                    [
                        (w.x0 - (q.x0 - cx)).abs(),
                        (w.y0 - (q.y0 - cy)).abs(),
                        (w.x1 - (q.x1 - cx)).abs(),
                        (w.y1 - (q.y1 - cy)).abs(),
                    ]
                    .into_iter()
                    .fold(0.0, f64::max)
                })
                .fold(99.0, f64::min);
            (best > 2.0).then(|| (w.text.clone(), best))
        })
        .collect();
    c.check(
        "website graph in a full page: each green box is at its label in the crop, within 2 pixels",
        t.label_words.len() >= 7 && far.is_empty(),
        &far,
    );
    let rows: Vec<f64> = list(field(tr, "db_rows")).iter().map(|v| number(v) - cy).collect();
    let row_off = t.h_lines.iter().zip(&rows).map(|(a, b)| (a.pos - b).abs()).fold(0.0, f64::max);
    c.check(
        "website graph in a full page: the dB grid lines are at their rows in the crop, within 1.5 pixels",
        t.h_lines.len() == rows.len() && row_off <= 1.5,
        &row_off,
    );
    let cols: Vec<f64> = list(field(tr, "ticks")).iter().map(|v| number(v) - cx).collect();
    let col_off = t.v_lines.iter().zip(&cols).map(|(a, b)| (a.pos - b).abs()).fold(0.0, f64::max);
    let grid_off = t.grid_x.iter().zip(&cols).map(|(g, b)| (g.p - b).abs()).fold(0.0, f64::max);
    c.check(
        "website graph in a full page: the frequency grid lines are at their columns in the crop, within 1.5 pixels",
        t.v_lines.len() == 25 && col_off <= 1.5 && grid_off <= 1.5,
        &(col_off, grid_off),
    );
    let f = t.frame.expect("a frame");
    c.check(
        "website graph in a full page: the box is the grid in the crop, within 1.5 pixels",
        (f.x0 as f64 - (tp("x0") - cx)).abs() <= 1.5
            && (f.x1 as f64 - (tp("x1") - cx)).abs() <= 1.5
            && (f.y0 as f64 - (tp("y0") - cy)).abs() <= 1.5
            && (f.y1 as f64 - (tp("y1") - cy)).abs() <= 1.5,
        &f,
    );
}

#[test]
fn one_curve() {
    let mut c = checks();
    let name = "website graph with one curve: the curve is that line, all checks pass";
    with(&mut c, "one-curve-1000", &[name], |c, got, k| {
        let r = got.r();
        let e = errs(r, &avg(k));
        c.check(name, r.ok && e.is_some_and(|e| e.0 < 0.1 && e.1 < 0.5), &(failed(r), e));
    });
}

#[test]
fn target() {
    let mut c = checks();
    for (kind, case_name) in [("solid", "target-solid-1000"), ("dashed", "target-dashed-1000-jpeg60")] {
        let names = [
            format!(
                "website graph with a solid target and with a dashed target: the second curve is marked as target, the \
                 first curve stays selected ({kind})"
            ),
            format!(
                "website graph with a target: the target curve is less than 0.4 dB from the true target (mean), 1 dB at \
                 the worst point, on 79 % of the width ({kind})"
            ),
            format!(
                "website graph with a target: the average curve stays less than 0.1 dB from the true average ({kind})"
            ),
        ];
        with(&mut c, case_name, &[&names[0], &names[1], &names[2]], |c, got, k| {
            let r = got.r();
            let t = &r.tracer;
            c.check(
                &names[0],
                t.curves.len() == 2
                    && r.target == Some(1)
                    && t.curves[1].target
                    && t.curves[1].label == "Target"
                    && !t.curves[0].target
                    && t.cur == 0
                    && r.ok,
                &(t.curves.iter().map(|q| (&q.label, q.target)).collect::<Vec<_>>(), t.cur, failed(r)),
            );
            let e = errors3(r.target_points.as_deref(), &tgt(k), 20.5, 19500.0);
            c.check(&names[1], e.is_some_and(|e| e.0 < 0.4 && e.1 < 1.0 && e.2 >= 0.79), &e);
            let ea = errs(r, &avg(k));
            c.check(&names[2], ea.is_some_and(|e| e.0 < 0.1 && e.1 < 0.5), &ea);
        });
    }
}

#[test]
fn target_where_the_band_hides_it() {
    let mut c = checks();
    for (case_name, what) in [
        ("hides-cross-1000-jpeg60", "a dashed target that crosses the curve many times, JPEG 60"),
        ("hides-600-jpeg60", "600 px, dashed, JPEG 60"),
        ("target-solid-1000", "1000 px, solid"),
        ("hides-page-800-solid-jpeg50", "a page, 800 px, solid, JPEG 50"),
        ("hides-page-800-dashed-jpeg50", "a page, 800 px, dashed, JPEG 50"),
        ("hides-near-600", "600 px, dashed, 1.5 dB under the curve"),
        ("hides-level-800-jpeg60", "a level target at the band's edge, 800 px, JPEG 60"),
    ] {
        let name = format!(
            "a target line that the band hides: no target, or the target is less than 1 dB from the true target at each \
             point ({what})"
        );
        with(&mut c, case_name, &[&name], |c, got, k| {
            let r = got.r();
            let e = errors3(r.target_points.as_deref(), &tgt(k), 20.0, 20000.0);
            c.check(&name, r.target.is_none() || e.is_some_and(|e| e.1 < 1.0), &e);
        });
    }
    // the rule itself: no target point in a column where the band hides the line, or between two parts of the line far
    // apart; a target that crosses the curve many times (a PNG: the target is found)
    let names = [
        "a target that crosses the curve: it is found, some columns are hidden, and two parts of it are far apart",
        "a target that crosses the curve: no target point is in a hidden column, and the columns between two parts far \
         apart are hidden",
    ];
    with(&mut c, "hides-cross-1000", &names, |c, got, _| {
        let r = got.r();
        // (the last line find_target gave, as the Python test keeps it)
        let tg = got.reads.last().and_then(|q| q.targets.last()).and_then(|q| q.line.clone());
        let t = &r.tracer;
        let f = t.frame.expect("a frame");
        let width = f.x1 - f.x0;
        let xs: Vec<i64> = tg.as_ref().map(|g| g.ys.keys().copied().collect()).unwrap_or_default();
        let far: Vec<(i64, i64)> = xs
            .windows(2)
            .filter(|p| p[1] - p[0] > 12.max((0.02 * width as f64) as i64))
            .map(|p| (p[0], p[1]))
            .collect();
        let k = t.calib().expect("a calibration");
        let at: Vec<i64> =
            r.target_points.as_deref().unwrap_or(&[]).iter().map(|p| k.x_at(p.0).round_ties_even() as i64).collect();
        let hidden = tg.as_ref().map(|g| g.hidden.clone()).unwrap_or_default();
        c.check(names[0], r.target.is_some() && hidden.len() >= 20 && !far.is_empty(), &(hidden.len(), &far));
        c.check(
            names[1],
            tg.is_some()
                && !xs.iter().any(|x| hidden.contains(x))
                && !at.iter().any(|x| hidden.contains(x))
                && far.iter().all(|&(a, b)| (a + 1..b).all(|x| hidden.contains(&x))),
            &far,
        );
    });
}

fn ends(cols: impl IntoIterator<Item = i64>, width: f64) -> Vec<i64> {
    target_ends(&cols.into_iter().map(|x| (x, 50.0)).collect(), width, 0.01)
}

#[test]
fn target_off_the_line() {
    let mut c = checks();
    for (i, what) in [
        "dashed, 1 dB under the curve, 700 px, JPEG 30: gray text at the top right",
        "solid, 1 dB over the curve, 500 px, JPEG 50: one point after a part's end",
        "dashed, 2 dB under the curve, 1200 px, JPEG 30",
        "solid, level at 61 dB, 700 px, JPEG 30",
    ]
    .iter()
    .enumerate()
    {
        let name = format!(
            "a target line near the band or near text: no target, or each target point 1.0 dB or less from the true \
             target ({what})"
        );
        with(&mut c, &format!("off-line-{i}"), &[&name], |c, got, k| {
            let r = got.r();
            let e = worst(&errors(r.target_points.as_deref(), &tgt(k), 20.0, 20000.0));
            c.check(&name, r.target.is_none() || e.is_some_and(|e| e <= 1.0), &(r.target.is_none(), e));
        });
    }
    let got = ends((100..160).chain(200..205).chain(400..470), 1000.0);
    c.check(
        "target_ends: the first and last 3 columns of each part (parts apart by more than 1 % of 1000 columns)",
        got == [100, 101, 102, 157, 158, 159, 200, 201, 202, 203, 204, 400, 401, 402, 467, 468, 469],
        &got,
    );
    let got = ends((100..160).chain(300..319).chain(500..520), 1000.0);
    let want: Vec<i64> =
        [100, 101, 102, 157, 158, 159].into_iter().chain(300..319).chain([500, 501, 502, 517, 518, 519]).collect();
    c.check(
        "target_ends: all the columns of a part shorter than 2 % of 1000 columns (19 columns), the ends of a part of 20 \
         columns",
        got == want,
        &got,
    );
    let got = ends((100..160).chain(300..311), 500.0);
    let want: Vec<i64> = [100, 101, 102, 157, 158, 159].into_iter().chain(300..311).collect();
    c.check(
        "target_ends: all the columns of a part shorter than 4 times the ends (12 columns) of 500 columns (11 columns)",
        got == want,
        &got,
    );
    // (a dashed part: 3 dashes of 4 columns, 10 columns apart, 30 columns from end to end and 12 points)
    let got = ends((100..160).chain([300, 301, 302, 303, 313, 314, 315, 316, 326, 327, 328, 329]), 1000.0);
    c.check(
        "target_ends: a dashed part of 30 columns from end to end with 12 points (of 1000 columns) is not short: its \
         ends only",
        got == [100, 101, 102, 157, 158, 159, 300, 301, 302, 327, 328, 329],
        &got,
    );
    let got = ends(100..160, 2000.0);
    c.check(
        &format!(
            "target_ends: the first and last {} of 2000 columns (6 columns) of a part",
            eqset::py::fmt_g(TARGET_END)
        ),
        got == [100, 101, 102, 103, 104, 105, 154, 155, 156, 157, 158, 159],
        &got,
    );
}

#[test]
fn target_near_gray_text() {
    let mut c = checks();
    for (i, what, w, jpeg, rng) in
        [(0, "dashed, 1 dB under", 700, "None", (32, 72)), (1, "solid, 1 dB over", 1000, "30", (33, 73))]
    {
        let name = format!(
            "a target near the band and the gray text: no target, or each target point 1.0 dB or less from the true \
             target ({what} the curve, {w} px, JPEG {jpeg}, a dB axis of {} to {})",
            rng.0, rng.1
        );
        with(&mut c, &format!("gray-text-{i}"), &[&name], |c, got, k| {
            let r = got.r();
            let e = worst(&errors(r.target_points.as_deref(), &tgt(k), 20.0, 20000.0));
            c.check(&name, r.target.is_none() || e.is_some_and(|e| e <= 1.0), &(r.target.is_none(), e));
        });
    }
}

#[test]
fn target_known_limit() {
    let mut c = checks();
    let name = "a level target 1 dB over its own name (1000 px, PNG): no target, or each target point 1.62 dB or less \
                from the true target (the known limit, to 0.01 dB)";
    with(&mut c, "level-48.6-1000", &[name], |c, got, k| {
        let r = got.r();
        let e = worst(&errors(r.target_points.as_deref(), &tgt(k), 20.0, 20000.0));
        c.check(name, r.target.is_none() || e.is_some_and(|e| round_places(e, 2) <= 1.62), &(r.target.is_none(), e));
    });
}

#[test]
fn target_with_two_level_parts() {
    let mut c = checks();
    let names = [
        "a target with two level parts (52 dB and 72 dB, 1600 px, JPEG 30): no target, or each target point 1.0 dB or \
         less from the true target",
        "a target with two level parts: the curve is 0.5 dB or less from the true average",
        "a target of dashes of 8 units with gaps of 4 (1300 px, JPEG 30): no target, or each target point 1.0 dB or \
         less from the true target",
    ];
    with(&mut c, "two-level-1600-jpeg30", &names[..2], |c, got, k| {
        let r = got.r();
        let e = worst(&errors(r.target_points.as_deref(), &tgt(k), 20.0, 20000.0));
        c.check(names[0], r.target.is_none() || e.is_some_and(|e| e <= 1.0), &(r.target.is_none(), e));
        let w = worst_avg(r, k, 20.0, 20000.0);
        c.check(names[1], w.is_some_and(|w| w <= 0.5), &(r.ok, failed(r), w));
    });
    with(&mut c, "dashes-8-4-1300-jpeg30", &names[2..], |c, got, k| {
        let r = got.r();
        let e = worst(&errors(r.target_points.as_deref(), &tgt(k), 20.0, 20000.0));
        c.check(names[2], r.target.is_none() || e.is_some_and(|e| e <= 1.0), &(r.target.is_none(), e));
    });
}

#[test]
fn no_target() {
    let mut c = checks();
    for (what, case_name) in
        [("the graph only", "w1000"), ("{'page': True}", "w1000-page"), ("{'one_curve': True}", "one-curve-1000")]
    {
        let name = format!("website graph with no target: no second curve ({what})");
        with(&mut c, case_name, &[&name], |c, got, _| {
            let r = got.r();
            c.check(&name, r.tracer.curves.len() == 1 && r.target.is_none(), &r.tracer.curves.len());
        });
    }
}

#[test]
fn labels_ten_times_off() {
    let mut c = checks();
    for (case_name, words, f1) in
        [("w1000-ten-times-high", "200 Hz to 200 kHz", "200"), ("w1000-ten-times-low", "2 Hz to 2 kHz", "2")]
    {
        let name = format!(
            "labels 10 times too high and 10 times too low: the frequency range check fails and gives the range, the \
             other checks pass ({words})"
        );
        with(&mut c, case_name, &[&name], |c, got, _| {
            let r = got.r();
            c.check(
                &name,
                failed(r) == ["axes_hz_range"] && reason(r, "axes_hz_range").contains(words) && r.tracer.v.f1 == f1,
                &(failed(r), reason(r, "axes_hz_range")),
            );
        });
    }
}

#[test]
fn no_labels() {
    let mut c = checks();
    let names = [
        "no labels in the picture: the label checks fail, the curve is traced, no points, no error",
        "no labels in the picture: the reasons say that a larger image can help",
    ];
    with(&mut c, "no-labels-1000", &names, |c, got, _| {
        let r = got.r();
        let mut f = failed(r);
        f.sort_unstable();
        let traced = r.curve.map_or(0, |i| r.tracer.curves[i].ys.iter().filter(|y| y.is_finite()).count());
        c.check(
            names[0],
            f == ["axes_db_labels", "axes_db_range", "axes_hz_labels", "axes_hz_range", "trace_band"]
                && traced > 900
                && r.points.is_none()
                && r.tracer.v.d1.is_empty()
                && (r.tracer.v.f1.as_str(), r.tracer.v.f2.as_str()) == ("20", "20000"),
            &f,
        );
        c.check(
            names[1],
            reason(r, "axes_hz_labels") == "Couldn't read frequency labels. Try a larger image."
                && reason(r, "axes_db_labels") == "Couldn't read dB labels. Try a larger image.",
            &(reason(r, "axes_hz_labels"), reason(r, "axes_db_labels")),
        );
    });
}

#[test]
fn no_text_reader() {
    let mut c = checks();
    let got = read("w1000-unavailable").expect("w1000");
    let r = got.r();
    let (hz, db) = (reason(r, "axes_hz_labels"), reason(r, "axes_db_labels"));
    c.check(
        "no text reader: the label checks give the cause of ocr.Unavailable in a sentence of its own, no error",
        hz == "Couldn't read frequency labels. No text reader for this language (a stand-in for the test)."
            && db == "Couldn't read dB labels. No text reader for this language (a stand-in for the test)."
            && r.curve.is_some()
            && !r.ok,
        &(hz, db),
    );
    let got = read("w1000-no-reader").expect("w1000");
    let r2 = got.r();
    c.check(
        "no text reader: with no ocr_words, the label checks say that the app did not read the labels",
        reason(r2, "axes_hz_labels") == "Couldn't read frequency labels."
            && reason(r2, "axes_db_labels") == "Couldn't read dB labels."
            && r2.curve.is_some(),
        &(reason(r2, "axes_hz_labels"), reason(r2, "axes_db_labels")),
    );
    let later: Vec<(&str, bool, &str)> = r2
        .checks
        .iter()
        .filter(|q| ["axes_hz_range", "axes_db_range", "trace_band"].contains(&q.name))
        .map(|q| (q.name, q.ok, q.reason.as_str()))
        .collect();
    c.check(
        "no labels read: the frequency range, the dB range and the band checks fail with no words, and the first check \
         that fails is the frequency label check",
        later == [("axes_hz_range", false, ""), ("axes_db_range", false, ""), ("trace_band", false, "")]
            && failed(r2).first() == Some(&"axes_hz_labels"),
        &(later, failed(r2)),
    );
}

#[test]
fn channels_apart() {
    let mut c = checks();
    let name = "channels 10 dB apart: the band check fails";
    with(&mut c, "channels-apart-1000", &[name], |c, got, _| {
        let r = got.r();
        let why = reason(r, "trace_band");
        c.check(
            name,
            failed(r).contains(&"trace_band")
                && !r.ok
                && why.starts_with("Left/right difference is ")
                && why.ends_with(" dB. The image may contain multiple measurements."),
            &(failed(r), why),
        );
    });
}

/// A picture of noise from a fixed seed.
fn noise(w: usize, h: usize, seed: u64) -> Rgb {
    let mut s = seed;
    let data = (0..w * h * 3)
        .map(|_| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 56) as u8
        })
        .collect();
    Rgb::new(w, h, data)
}

#[test]
fn not_a_graph() {
    let mut c = checks();
    let text_only = auto_kit::png_in(&auto_kit::auto_dir(), "text-only.png");
    for (what, rgb) in [
        ("white", Rgb::filled(600, 400, [255, 255, 255])),
        ("noise", noise(600, 400, 1)),
        ("text only", (*text_only).clone()),
    ] {
        let before = rgb.clone();
        let r = auto_read(&rgb, None, false, "Not a graph", Want::Any, &rules(), None);
        let t = &r.tracer;
        c.check(
            &format!(
                "a picture that is not a graph (white, noise, text only): the plot check fails, the tracer has the \
                 picture, no error ({what})"
            ),
            r.checks.iter().map(|q| q.name).collect::<Vec<_>>() == ["axes_plot"]
                && !r.ok
                && t.has_image()
                && (t.width, t.height) == (rgb.width, rgb.height)
                && r.curve.is_none()
                && r.plot.is_none(),
            &r.checks,
        );
        c.check(&format!("auto_read does not change the caller's picture ({what})"), rgb == before, &"");
    }
    for (what, rgb) in [
        ("1 x 1", Rgb::filled(1, 1, [0, 0, 0])),
        ("10 x 2000", noise(2000, 10, 2)),
        ("2000 x 10", Rgb::filled(10, 2000, [0, 0, 0])),
        ("one color", Rgb::filled(900, 300, [12, 80, 200])),
        ("noise 900 x 1600", noise(1600, 900, 3)),
        ("an empty picture", Rgb::new(0, 0, Vec::new())),
    ] {
        let found = find_plot(&rgb, &rules());
        let r = auto_read(&rgb, None, false, "x", Want::Any, &rules(), None);
        c.check(
            &format!("find_plot and auto_read do not raise for a picture of any size, color or form ({what})"),
            found.grid().is_none() && !r.ok && r.checks.first().is_some_and(|q| q.name == "axes_plot"),
            &r.checks,
        );
    }
}

/// A stand-in for the reader that reads nothing.
struct Nothing;

impl Strips for Nothing {
    fn read(&self, _rgb: &Rgb, _s: Strip) -> Result<Vec<StripWord>, ReadError> {
        Ok(Vec::new())
    }
}

#[test]
fn app_sample_graph() {
    let mut c = checks();
    let rgb = common::png("sample-sample.png");
    let r = auto_read(&rgb, Some(&Nothing), false, "Sample IEM", Want::Any, &rules(), None);
    c.check(
        "the app's sample graph (two colors): the one-measurement check fails, no error",
        failed(&r).contains(&"trace_single"),
        &failed(&r),
    );
}

#[test]
fn trace_curve_and_gaps_fail() {
    let mut c = checks();
    // (the look-alike w1000 with the curve's pixels erased from 700 Hz, recorded by record_band_fixtures.py)
    let erased = |name: &str| {
        let k = list(field(band_kit::fx(), "cases"))
            .iter()
            .find(|k| text(field(k, "name")) == name)
            .expect("an erased look-alike");
        let rgb = band_kit::case_picture(k).expect("a committed picture");
        let truth = auto_kit::Truth::new(list(field(k, "words")).iter().map(common::word).collect());
        let p = prepare(&rgb, Some(&truth), false, "Sample IEM", Want::Any, &rules(), None);
        let (mut reads, i) = auto_reads(&p);
        reads.swap_remove(i).result
    };
    let r = erased("w1000-erased-12");
    let why = reason(&r, "trace_gaps");
    let w: Vec<&str> = why.split_whitespace().collect();
    let px = w.get(2).and_then(|s| s.strip_suffix("-pixel")).and_then(|s| s.parse::<i64>().ok());
    c.check(
        "1.2 % of the curve not in the picture: the traced-parts check fails with the width of the part (11 to 15 \
         pixels), the curve check passes",
        failed(&r).contains(&"trace_gaps")
            && !failed(&r).contains(&"trace_curve")
            && w.get(..2) == Some(&["Missed", "a"][..])
            && px.is_some_and(|n| (11..=15).contains(&n))
            && w.get(3..).map(|x| x.join(" ")).as_deref() == Some("gap in the curve"),
        &(failed(&r), why),
    );
    let r = erased("w1000-erased-50");
    let why = reason(&r, "trace_curve");
    let w: Vec<&str> = why.split_whitespace().collect();
    let pct = w.get(3).and_then(|s| s.strip_suffix('%')).and_then(|s| s.parse::<i64>().ok());
    c.check(
        "5 % of the curve not in the picture: the curve check fails (only 92 to 95 %)",
        failed(&r).contains(&"trace_curve")
            && w.get(..3) == Some(&["Curve", "covers", "only"][..])
            && pct.is_some_and(|n| (92..=95).contains(&n))
            && w.get(4..).map(|x| x.join(" ")).as_deref() == Some("of the grid width"),
        &why,
    );
}

/// The dB number of the band check's reason, in its passing and its failing form.
fn band_db(why: &str) -> Option<f64> {
    let re = regex::Regex::new(r"\bis (\d+(?:\.\d+)?) dB\b").expect("a pattern");
    re.captures(why).and_then(|m| m[1].parse().ok())
}

#[test]
fn band_check() {
    let mut c = checks();
    let name = "channels about 7 dB apart (6 to 9): the band check fails and gives the width";
    with(&mut c, "band-minus6.5-1000", &[name], |c, got, _| {
        let r = got.r();
        let x = band_db(reason(r, "trace_band"));
        c.check(
            name,
            failed(r).contains(&"trace_band") && x.is_some_and(|x| 6.0 < x && x < 9.0),
            &reason(r, "trace_band"),
        );
    });
    for (off, case_name) in [("+5", "band-plus5-1000"), ("-5", "band-minus5-1000")] {
        let name = format!(
            "the band check gives the true difference of the channels within 0.3 dB, the same for the higher one left or \
             right (offset {off} dB)"
        );
        with(&mut c, case_name, &[&name], |c, got, k| {
            let r = got.r();
            let x = band_db(reason(r, "trace_band"));
            let true_db = number(field(field(k, "truth"), "band_true"));
            c.check(&name, x.is_some_and(|x| (x - true_db).abs() <= 0.3), &(x, true_db, reason(r, "trace_band")));
        });
    }
}

/// A check of the curve's points: the read fails, or each point is within `limit` dB (lo to hi Hz).
fn fails_or_within(c: &mut Checks, case_name: &str, name: &str, lo: f64, hi: f64, ok: impl Fn(f64) -> bool) {
    with(c, case_name, &[name], |c, got, k| {
        let r = got.r();
        let e = errors3(r.points.as_deref(), &avg(k), lo, hi).map(|e| e.1);
        c.check(name, !r.ok || e.is_some_and(&ok), &(r.ok, failed(r), e));
    });
}

#[test]
fn hard_cases_of_the_curve() {
    let mut c = checks();
    let name = "orange channels, JPEG 60: the second channel is kept where it breaks from the band, the curve is less \
                than 0.5 dB from the true average at each point";
    with(&mut c, "orange-1000-jpeg60", &[name], |c, got, k| {
        let r = got.r();
        let e = errs(r, &avg(k));
        c.check(name, r.ok && e.is_some_and(|e| e.1 < 0.5), &(failed(r), e));
    });
    for (what, case_name) in
        [("{'db_range': (50, 90)}", "out-50-90-1000"), ("{'db_range': (50, 76), 'db_step': 2}", "out-50-76-1000")]
    {
        let name = format!(
            "one channel goes below the grid: the read fails, or the curve is less than 0.5 dB from the true average \
             ({what})"
        );
        fails_or_within(&mut c, case_name, &name, 20.5, 19500.0, |e| e < 0.5);
    }
    for (what, case_name) in [
        ("600 px, {'db_range': (46, 76), 'db_step': 2, 'offset_db': -3}", "edge-600-jpeg60"),
        ("1000 px, {'db_range': (40, 70), 'offset_db': -3}", "edge-40-70-1000"),
        ("1000 px, {'db_range': (50, 76), 'db_step': 2, 'offset_db': -3}", "edge-50-76-1000"),
        ("900 px, {'db_range': (48, 72), 'db_step': 2}", "edge-48-72-900"),
    ] {
        let name = format!(
            "a channel past the grid's edge: the read fails, or the curve is less than 0.5 dB from the true average \
             ({what})"
        );
        fails_or_within(&mut c, case_name, &name, 20.0, 20000.0, |e| e < 0.5);
    }
    for (off, case_name) in [("-3", "faded-minus3-1000"), ("+3", "faded-plus3-1000")] {
        let name = format!(
            "channels 3 dB apart: at the faded ends the curve is the average of both, less than 0.5 dB at each point \
             ({off} dB)"
        );
        with(&mut c, case_name, &[&name], |c, got, k| {
            let r = got.r();
            let e = errors3(r.points.as_deref(), &avg(k), 20.0, 20000.0);
            c.check(&name, r.ok && e.is_some_and(|e| e.1 < 0.5), &(failed(r), e));
        });
    }
    fails_or_within(
        &mut c,
        "faded-20-100-1000",
        "an axis of 20 to 100 dB, channels about 1 dB apart at the right end, one of them faded: the read fails, or the \
         curve is less than 0.5 dB from the true average",
        20.0,
        20000.0,
        |e| e < 0.5,
    );
    for (xy, one, case_name) in [("(650, 236)", true, "legend-650-236-one"), ("(300, 150)", false, "legend-300-150")] {
        let name = format!(
            "the legend's text in the curve's color on the curve: the read fails, or the curve is less than 0.5 dB from \
             the true average ({xy}, {})",
            if one { "one curve" } else { "two channels" }
        );
        fails_or_within(&mut c, case_name, &name, 20.5, 19500.0, |e| e < 0.5);
    }
    for (xy, case_name) in
        [("(650, 232)", "legend-650-232"), ("(650, 220)", "legend-650-220"), ("(620, 160)", "legend-620-160")]
    {
        let name = format!(
            "the legend's text across a steep part of the curve: the read fails, or the curve is less than 1 dB from the \
             true average (a known limit: under 0.5 dB is not always possible) ({xy})"
        );
        fails_or_within(&mut c, case_name, &name, 20.5, 19500.0, |e| e < 1.0);
    }
    for (xy, case_name) in [("(680, 220)", "legend-700-680-220"), ("(680, 184)", "legend-700-680-184")] {
        let name = format!(
            "the legend's words along a steep part at 700 px: the read fails, or the curve is 1.56 dB or less from the \
             true average (the known limit, to 0.01 dB) ({xy})"
        );
        fails_or_within(&mut c, case_name, &name, 20.0, 20000.0, |e| round_places(e, 2) <= 1.56);
    }
    fails_or_within(
        &mut c,
        "light-colour-700-jpeg40",
        "a dB grid line next to a light curve (#d9a05b, 700 px, JPEG 40, +1.5 dB): the read fails, or the curve is 2.77 \
         dB or less from the true average (the known limit, to 0.01 dB)",
        20.0,
        20000.0,
        |e| round_places(e, 2) <= 2.77,
    );
    for (x, y) in [(300, 212), (300, 196), (590, 84), (300, 120), (650, 188), (650, 84)] {
        let name = format!(
            "the legend's words near the curve at 600 px: the read fails, or the curve is less than 0.5 dB from the true \
             average at each point (({x}, {y}))"
        );
        fails_or_within(&mut c, &format!("legend-600-{x}-{y}"), &name, 20.0, 20000.0, |e| e < 0.5);
    }
    for (w, jpeg, colour, case_name) in
        [(900, 50, "#74a9f7", "far-900-jpeg50"), (1300, 30, "#a4b000", "far-1300-jpeg30")]
    {
        let name = format!(
            "a channel far from the band, cut into pieces: the read fails, or the curve is 0.5 dB or less from the true \
             average ({w} px, JPEG {jpeg}, {colour}, -5 dB, a dB axis of 40 to 70 dB)"
        );
        fails_or_within(&mut c, case_name, &name, 20.0, 20000.0, |e| e <= 0.5);
    }
    for (w, jpeg, colour, off, case_name) in
        [(800, 30, "#a4b000", "+1.5", "word-far-800-jpeg30"), (500, 85, "#74a9f7", "+1", "word-far-500-jpeg85")]
    {
        let name = format!(
            "a word of the legend far under the curve: the curve's points are 1.0 dB or less from the true average, and \
             0.5 dB or less when the read passes ({w} px, JPEG {jpeg}, {colour}, {off} dB)"
        );
        with(&mut c, case_name, &[&name], |c, got, k| {
            let r = got.r();
            let e = worst_avg(r, k, 20.0, 20000.0);
            c.check(&name, e.is_some_and(|e| e <= 1.0 && (!r.ok || e <= 0.5)), &(r.ok, failed(r), e));
        });
    }
    fails_or_within(
        &mut c,
        "short-part-1000",
        "channels 3 dB apart, one at the grid's bottom edge (axis 50 to 90 dB): the read fails, or the curve is less \
         than 0.5 dB from the true average",
        20.0,
        20000.0,
        |e| e < 0.5,
    );
    for (w, jpeg, colour, off, case_name) in
        [(1600, 30, "#74a9f7", "-4", "lost-1600-jpeg30"), (900, 85, "#a4b000", "+4", "lost-900-jpeg85")]
    {
        let name = format!(
            "a channel lost after a gap in the band: the read fails, or the curve is 0.5 dB or less from the true \
             average ({w} px, JPEG {jpeg}, {colour}, {off} dB)"
        );
        fails_or_within(&mut c, case_name, &name, 20.0, 20000.0, |e| e <= 0.5);
    }
    let name = "a channel lost for 2 columns after a junk run (1600 px, JPEG 30, orange, -2 dB): the read fails, or the \
                curve is 0.5 dB or less from the true average from 8 to 9 kHz, and 0.6 dB or less at each point";
    with(&mut c, "lost-orange-1600-jpeg30", &[name], |c, got, k| {
        let r = got.r();
        let (e8, e) = (worst_avg(r, k, 8000.0, 9000.0), worst_avg(r, k, 20.0, 20000.0));
        c.check(
            name,
            !r.ok || (e8.is_some_and(|x| x <= 0.5) && e.is_some_and(|x| x <= 0.6)),
            &(r.ok, failed(r), e8, e),
        );
    });
    for (w, jpeg, colour, off, before, case_name) in [
        (1800, 20, "#00a8c6", "-3", "1.87 dB at 16 points", "lost-text-1800-jpeg20"),
        (1000, 30, "#e67e22", "-2.5", "2.02 dB at 29 points", "lost-text-1000-jpeg30"),
    ] {
        let name = format!(
            "a channel lost near the columns of the text rule: the read fails, or the curve is 0.5 dB or less from the \
             true average ({w} px, JPEG {jpeg}, {colour}, {off} dB; with one look only: {before})"
        );
        fails_or_within(&mut c, case_name, &name, 20.0, 20000.0, |e| e <= 0.5);
    }
    for (i, (w, colour, off, jpeg)) in [
        (1000, "#00a8c6", "+3", 60),
        (1000, "#74a9f7", "-3", 40),
        (1000, "#e84393", "+3", 60),
        (1000, "#00a8c6", "+3", 40),
        (1400, "#e67e22", "-3", 40),
    ]
    .iter()
    .enumerate()
    {
        let name = format!(
            "channels 3 dB apart, JPEG: the read fails, or the curve is less than 0.5 dB from the true average at each \
             point ({w} px, {colour}, {off} dB, JPEG {jpeg})"
        );
        fails_or_within(&mut c, &format!("stretch-{i}"), &name, 20.0, 20000.0, |e| e < 0.5);
    }
}

#[test]
fn steps_check() {
    let mut c = checks();
    // (the band with a short step of 6 line widths at its 400th column, as the Python test changes band(): every read
    // then fails trace_steps, so the result is the first read)
    let k = case("w1000").expect("w1000");
    let rgb = picture(k).expect("w1000's picture");
    let p = prepared(k, &rgb);
    let limits = Limits::default();
    let (mc, b) = measured(&rgb, &p.axes, &limits, None);
    let (mc, mut b) = (mc.expect("a measurement"), b.expect("a band"));
    let j = (0..b.top.len()).filter(|&x| b.top[x].is_finite()).nth(400).expect("400 columns");
    for x in j..j + 4 {
        b.bot[x] += 6.0 * b.lw;
    }
    let cr = curve_read(&p.axes, &mc, &b, &limits).expect("a curve");
    let first = read("w1000").expect("w1000");
    let strong = first.reads[0].targets.first().and_then(|t| t.line.as_ref()).is_some_and(|l| l.strong);
    let all: Vec<_> =
        p.axes.checks.iter().cloned().chain(cr.checks).chain([single_check(mc.second, strong, b.apart)]).collect();
    let fails: Vec<&str> = all.iter().filter(|q| !q.ok).map(|q| q.name).collect();
    let why = all.iter().find(|q| q.name == "trace_steps").map_or("", |q| q.reason.as_str());
    c.check(
        "a band with a short step: the steps check fails, with the frequency of the step",
        fails == ["trace_steps"]
            && why.starts_with("Sudden left/right jump at ")
            && why.ends_with(" Colored text or a missed channel curve may cause this."),
        &(fails, why),
    );
}

#[test]
fn two_measurements() {
    let mut c = checks();
    for (what, case_name) in [
        ("a red curve on 57 % of the width only (the hue rule; too short for a second line)", "red-hue-1000"),
        ("a violet curve (a second line in a strong color; its hue is near the first one's)", "violet-line-1000"),
    ] {
        let name = format!("a second measurement in another color: the one-measurement check fails ({what})");
        with(&mut c, case_name, &[&name], |c, got, _| {
            let r = got.r();
            c.check(
                &name,
                failed(r).contains(&"trace_single")
                    && reason(r, "trace_single") == "Multiple measurements detected; traced the most prominent one",
                &failed(r),
            );
        });
    }
    let name =
        "a second measurement in a near color (#5a48c0) beside the two channels: the one-measurement check fails";
    with(&mut c, "near-colour-1000-jpeg60", &[name], |c, got, _| {
        let r = got.r();
        c.check(name, failed(r).contains(&"trace_single") && !r.ok, &failed(r));
    });
}

#[test]
fn orange_curve_is_one_measurement() {
    let mut c = checks();
    for (form, case_name) in [("PNG", "orange-1000"), ("JPEG 90", "orange-1000-jpeg90")] {
        let names = [
            format!("orange channels: a dB grid line is not a second line, the one-measurement check passes ({form})"),
            format!("orange channels: a dB grid line is not a target line ({form})"),
        ];
        with(&mut c, case_name, &[&names[0], &names[1]], |c, got, _| {
            let r = got.r();
            c.check(&names[0], r.ok && !failed(r).contains(&"trace_single"), &failed(r));
            c.check(&names[1], r.target.is_none() && r.tracer.curves.len() == 1, &r.tracer.curves.len());
        });
    }
}

// ---------------------------------------------------------------- the tracer's part

fn taken(name: &str) -> Option<Tracer> {
    let got = read(name)?;
    let mut t = Tracer::new();
    t.take(got.r().tracer.clone());
    Some(t)
}

#[test]
fn outputs() {
    let mut c = checks();
    let mut t = taken("target-solid-1000").expect("a committed look-alike");
    let files = |o: &[tracer::save::Output]| o.iter().map(|q| q.file.clone()).collect::<Vec<_>>();
    let outs = t.outputs(false, None, "", None).expect("files");
    c.check(
        "the result's Tracer saves one file for the average, without the target",
        files(&outs) == ["Sample IEM.txt"] && outs[0].label == "Average",
        &files(&outs),
    );
    t.cur = 1;
    let one = t.outputs(true, None, "", None).expect("a file");
    t.cur = 0;
    c.check(
        "outputs(only_current=True) with the target selected gives the target",
        one.iter().map(|q| q.label.as_str()).collect::<Vec<_>>() == ["Target"] && one[0].file == "Sample IEM.txt",
        &files(&one),
    );
    let named = t.outputs(false, None, "", Some("Aria 2")).expect("files");
    c.check("outputs with a name use it", files(&named) == ["Aria 2.txt"] && t.v.name == "Sample IEM", &files(&named));
}

#[test]
fn traced_again_is_a_measurement() {
    let mut c = checks();
    let names = [
        "a curve that the user traces again is a measurement curve",
        "undo gives back the target line's mark",
        "a target curve that the user changes is a measurement curve (make a line)",
        "a target curve that the user changes is a measurement curve (erase)",
        "a target curve that the user changes is a measurement curve (smooth)",
        "a target curve that the user changes is a measurement curve (clear)",
    ];
    match taken("target-dashed-1000-jpeg60") {
        None => c.skipped(NO_LOCAL, &names),
        Some(mut t) => {
            let i = t.curves.iter().position(|q| q.target).expect("a target line");
            t.cur = i;
            let (ys, avg) = (t.curves[i].ys.clone(), t.curves[0].ys.clone());
            // (a click on the target line where it is far from the measurement)
            let x = (0..ys.len())
                .filter(|&x| ys[x].is_finite() && avg[x].is_finite())
                .fold(None, |best: Option<usize>, x| match best {
                    Some(b) if (ys[b] - avg[b]).abs() >= (ys[x] - avg[x]).abs() => Some(b),
                    _ => Some(x),
                })
                .expect("columns with both");
            let y = ys[x];
            let said = t.trace_at(x as f64, y, None);
            let files: Vec<String> =
                t.outputs(false, None, "", None).map(|o| o.into_iter().map(|q| q.file).collect()).unwrap_or_default();
            c.check(
                names[0],
                !t.curves[i].target && files == ["Sample IEM Average.txt", "Sample IEM Target.txt"],
                &(files, said),
            );
            t.undo();
            c.check(names[1], t.curves[i].target, &"");
            let h = t.height as f64;
            for (k, act) in [0, 1, 2, 3].iter().enumerate() {
                t.cur = i;
                match act {
                    0 => {
                        t.push_undo(); // (as the window does before a line)
                        t.draw_segment(x as f64, y, x as f64 + 5.0, y);
                    }
                    1 => {
                        t.erase(x as f64 - 3.0, 0.0, x as f64 + 3.0, h);
                    }
                    2 => t.smooth(),
                    _ => {
                        t.clear();
                    }
                }
                c.check(names[2 + k], !t.curves[i].target, &"");
                t.undo();
            }
        }
    }
    let mut t2 = taken("target-solid-1000").expect("a committed look-alike");
    t2.remove_curve(0);
    c.check(
        "after the average is removed, the target curve stays, with its mark",
        t2.curves.len() == 1 && t2.curves[0].target,
        &t2.curves.iter().map(|q| q.target).collect::<Vec<_>>(),
    );
    t2.remove_curve(0);
    c.check(
        "a target curve that stays as the only curve and is removed is a measurement curve",
        t2.curves.len() == 1 && !t2.curves[0].target,
        &t2.curves.len(),
    );
}

#[test]
fn take_of_a_result_with_no_picture() {
    let mut c = checks();
    let r = auto_read(&Rgb::new(0, 0, Vec::new()), None, false, "Traced graph", Want::Any, &rules(), None);
    let mut t = Tracer::new();
    t.take(r.tracer);
    c.check(
        "Tracer.take of a result with no picture: no error, no picture (an empty picture)",
        !t.has_image() && t.axis_note.is_empty(),
        &t.axis_note,
    );
}

/// The same curves, their rows compared bit for bit (NaN where none).
fn same_curves(a: &[tracer::Curve], b: &[tracer::Curve]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(p, q)| {
            (&p.label, p.colour, p.target, p.website_line) == (&q.label, q.colour, q.target, q.website_line)
                && p.ys.iter().map(|v| v.to_bits()).eq(q.ys.iter().map(|v| v.to_bits()))
        })
}

#[test]
fn take_values() {
    let mut c = checks();
    for auto in [true, false] {
        let on = if auto { "on" } else { "off" };
        let mut names = vec![
            format!(
                "Tracer.take: before take, undo, redo and the color matches have entries (automatic settings {on})"
            ),
            format!(
                "Tracer.take: the picture, axes, curves and notes are copied from the result, each value of the list \
                 (automatic settings {on})"
            ),
            format!(
                "Tracer.take: undo, redo, the color matches and the values typed or moved start again (automatic settings \
                 {on})"
            ),
        ];
        if auto {
            names.push(
                "Tracer.take: with the automatic settings on, the settings fit the new picture, and the user's other \
                 selections stay"
                    .to_owned(),
            );
            names.push(
                "Tracer.take: the curve's points are the same as in the result (automatic settings on)".to_owned(),
            );
        } else {
            names.push("Tracer.take: with the automatic settings off, the settings stay as they were".to_owned());
        }
        let labels: Vec<&str> = names.iter().map(String::as_str).collect();
        let (Some(got), Some(old)) = (read("target-solid-1000-jpeg60"), case("w600").and_then(picture)) else {
            c.skipped(NO_LOCAL, &labels);
            continue;
        };
        let src = got.r().tracer.clone();
        let mut t = Tracer::new();
        t.ta.enabled = auto;
        t.load(Arc::clone(&old), "Old picture", false);
        (t.v.tol, t.v.ppo, t.v.fmin, t.v.fmax, t.v.snap, t.v.dashed) =
            (99, 12, "40".into(), "16000".into(), false, true);
        t.mark_your_value(Setting::Tol);
        t.auto_trace(); // (a trace: undo and the color matches of the old picture)
        t.push_undo();
        t.undo(); // (and a redo)
        t.typed.d = true;
        t.moved.f = true;
        let token = t.label_token;
        let matches = |t: &mut Tracer| t.cache.get::<Matches>().len();
        let before_matches = matches(&mut t);
        c.check(
            &names[0],
            !t.undo_stack.is_empty() && !t.redo_stack.is_empty() && before_matches > 0,
            &(t.undo_stack.len(), t.redo_stack.len(), before_matches),
        );
        let before = (t.v.tol, t.v.ppo, t.v.fmin.clone(), t.v.fmax.clone(), t.v.snap, t.v.dashed);
        t.take(src.clone());
        let same = Arc::ptr_eq(t.px.as_ref().expect("a picture"), src.px.as_ref().expect("a picture"))
            && (t.width, t.height) == (src.width, src.height)
            && t.h_lines == src.h_lines
            && t.v_lines == src.v_lines
            && t.grid_x == src.grid_x
            && t.frame == src.frame
            && t.label_words == src.label_words
            && t.src_name == src.src_name
            && same_curves(&t.curves, &src.curves)
            && t.cur == src.cur
            && t.cal == src.cal
            && t.bg == src.bg
            && t.dbg == src.dbg
            && t.axis_note == src.axis_note
            && t.detect_note == src.detect_note
            && t.ta.jpeg == src.ta.jpeg
            && t.ta.noise == src.ta.noise
            && t.ta.px_oct == src.ta.px_oct
            && t.ta.notes == src.ta.notes
            && t.ta.dashed_found == src.ta.dashed_found
            && (&t.v.name, &t.v.f1, &t.v.f2, &t.v.d1, &t.v.d2, t.v.every)
                == (&src.v.name, &src.v.f1, &src.v.f2, &src.v.d1, &src.v.d2, src.v.every);
        c.check(&names[1], same && t.ta.enabled == auto && t.ta.jpeg && t.curves.len() == 2, &"");
        c.check(
            &names[2],
            t.undo_stack.is_empty()
                && t.redo_stack.is_empty()
                && matches(&mut t) == 0
                && t.ta.manual.is_empty()
                && !t.typed.d
                && !t.typed.f
                && !t.moved.d
                && !t.moved.f
                && t.label_token == token + 1,
            &(t.undo_stack.len(), t.redo_stack.len(), &t.ta.manual),
        );
        let now = (t.v.tol, t.v.ppo, t.v.fmin.clone(), t.v.fmax.clone(), t.v.snap, t.v.dashed);
        if auto {
            c.check(
                &names[3],
                !now.4
                    && now.5 == src.ta.dashed_found
                    && now.0 == src.v.tol
                    && now.1 == 48
                    && (now.2.as_str(), now.3.as_str()) == ("20", "20000"),
                &now,
            );
            let a = t.points(&t.curves[0].ys, None).map(|p| p.0);
            let b = src.points(&src.curves[0].ys, None).map(|p| p.0);
            c.check(&names[4], a.is_ok() && a == b, &"");
        } else {
            c.check(&names[3], now == before, &(now, before));
        }
    }
}

#[test]
fn time() {
    let mut c = checks();
    let k = case("w1000").expect("w1000");
    let rgb = picture(k).expect("w1000's picture");
    let truth = auto_kit::Truth::new(words(k));
    let r = auto_read(&rgb, Some(&truth), false, "Sample IEM", Want::Any, &rules(), None);
    c.check(
        "a 1000 px graph is read in less than 1.5 s without the text reader (the stand-in words)",
        0.0 < r.seconds && r.seconds < testkit::seconds(1.5).as_secs_f64(),
        &format!("{:.2} s", r.seconds),
    );
}

#[test]
fn apart_limit() {
    let mut c = checks();
    // (band()'s "apart" made 0.19 and 0.21, as the Python test changes it: every read gets it, and a failed
    // trace_single gives no later read, so the result is the first read)
    let got = read("w1000").expect("w1000");
    let k = case("w1000").expect("w1000");
    let p = prepared(k, &got.rgb);
    let (mc, _b) = measured(&got.rgb, &p.axes, &Limits::default(), None);
    let mc = mc.expect("a measurement");
    let strong = got.reads[0].targets.first().and_then(|t| t.line.as_ref()).is_some_and(|l| l.strong);
    for (apart, single) in [(0.19, true), (0.21, false)] {
        let ok = single_check(mc.second, strong, apart).ok;
        c.check(
            &format!("band()'s apart is {apart}: trace_single {}", if single { "passes" } else { "fails" }),
            ok == single,
            &ok,
        );
    }
}
