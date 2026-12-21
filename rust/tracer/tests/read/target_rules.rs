//! The rules of the automatic read of a target line alone (find_target's alone, second_line, line_alone, target_ends,
//! rows_are_grey, traced_range_words) and their known limits, ported from tests\tracer\test_trace_target_rules.py with
//! its checks' names: on made data, and on its look-alikes recorded by rust\tools\record_read_fixtures.py.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::read_kit::*;
use eqset::py::round_places;
use testkit::{Checks, checks};
use tracer::auto::target::{
    ALONE_APART, AloneGrid, TARGET_END, TargetLine, line_alone, line_width, rows_are_grey, second_line, target_ends,
    target_seeds, traced_range_words,
};
use tracer::{Frame, Rgb, Tracer};

fn with(c: &mut Checks, name: &str, labels: &[&str], f: impl FnOnce(&mut Checks, &CaseRead, &base::pyjson::Value)) {
    match (case(name), read(name)) {
        (Some(k), Some(r)) => f(c, &r, k),
        _ => c.skipped(NO_LOCAL, labels),
    }
}

/// The largest difference of the points from 20 Hz to 20 kHz from a true curve.
fn worst_of(r: &tracer::auto::AutoRead, at: &[f64]) -> Option<f64> {
    worst(&errors(r.points.as_deref(), at, 20.0, 20000.0))
}

fn line(xs: impl IntoIterator<Item = i64>, y: impl Fn(i64) -> f64) -> BTreeMap<i64, f64> {
    xs.into_iter().map(|x| (x, y(x))).collect()
}

fn target_line(ys: BTreeMap<i64, f64>, line: BTreeMap<i64, f64>, fade: i64) -> TargetLine {
    TargetLine { ys, hidden: BTreeSet::new(), colour: [158, 158, 163], strong: false, line, fade, second: false }
}

// ---------------------------------------------------------------- target_ends and traced_range_words

#[test]
fn target_ends_of_a_line_alone() {
    let mut c = checks();
    let width = 1000.0;
    let at = |cols: Vec<i64>| -> BTreeSet<i64> {
        target_ends(&line(cols, |_| 50.0), width, ALONE_APART).into_iter().collect()
    };
    let out = at((0..400).chain(430..1000).collect());
    c.check(
        "target_ends: two parts of a line alone 3 % of the width apart (more than ALONE_APART): the ends next to the \
         gap have no points",
        [397, 398, 399, 430, 431, 432].iter().all(|x| out.contains(x)),
        &out.iter().take(12).collect::<Vec<_>>(),
    );
    let out = at((0..980).chain(992..1000).collect());
    c.check(
        "target_ends: a short last piece 1.2 % of the width from the rest (a label after the line's end) has no points",
        (992..1000).all(|x| out.contains(&x)),
        &out.iter().rev().take(12).collect::<Vec<_>>(),
    );
    let out = at((0..8).chain(20..1000).collect());
    c.check(
        "target_ends: a short first piece 1.2 % of the width from the rest has no points",
        (0..8).all(|x| out.contains(&x)),
        &out.iter().take(12).collect::<Vec<_>>(),
    );
}

#[test]
fn traced_range_words_say_where() {
    let mut c = checks();
    let words: Vec<String> = [
        vec![(24.1, 10.0), (18486.0, -1.4)],
        vec![(20.0, 10.0), (18486.0, -1.4)],
        vec![(24.1, 10.0), (19990.0, -1.4)],
        vec![(20.01, 10.0), (19960.0, -1.4)],
        vec![],
    ]
    .iter()
    .map(|pts| traced_range_words(pts, 20.0, 20000.0))
    .collect();
    c.check(
        "traced_range_words: 3 Save's sentence gives the first and the last traced frequency when one of them, or the \
         two, are not at an end of the frequency axis; none when the line reaches the two ends",
        words
            == [
                "Target traced from 24.1 Hz to 18.5 kHz",
                "Target traced from 20 Hz to 18.5 kHz",
                "Target traced from 24.1 Hz to 20 kHz",
                "",
                "",
            ],
        &words,
    );
}

// ---------------------------------------------------------------- rows_are_grey and second_line (made data)

const WHITE: [u8; 3] = [255, 255, 255];
const CREAM: [u8; 3] = [255, 247, 234];

/// rows_are_grey of a page of one colour with dB grid lines of 1 row in another colour, each at its position (20, 40,
/// 60, 80) plus `below` rows (a thin line that the position rounds to the row above it).
fn grey(bg: [u8; 3], colour: [u8; 3], below: usize) -> bool {
    let mut rgb = Rgb::filled(200, 100, bg);
    let rows = [20.0, 40.0, 60.0, 80.0];
    for r in rows {
        let y = r as usize + below;
        for x in 0..200 {
            let i = (y * 200 + x) * 3;
            rgb.data[i..i + 3].copy_from_slice(&colour);
        }
    }
    let mut t = Tracer::new();
    (t.width, t.height, t.bg) = (200, 100, bg);
    t.px = Some(Arc::new(rgb));
    let xs: Vec<usize> = (3..197).step_by(2).collect();
    rows_are_grey(&t, &rows, &xs)
}

#[test]
fn rows_are_grey_rules() {
    let mut c = checks();
    let got = [
        grey(WHITE, [150, 150, 156], 0),
        grey(WHITE, [150, 150, 162], 0),
        grey(WHITE, [238, 238, 238], 0),
        grey(WHITE, [243, 243, 243], 0),
        grey(CREAM, [158, 160, 175], 0),
        grey(CREAM, [158, 160, 177], 0),
        grey(WHITE, [150, 150, 150], 1),
    ];
    c.check(
        "rows_are_grey: on a white page, dB grid lines with 6 levels between their channels are gray (ROW_GREY 8), with \
         12 levels they are not",
        got[0] && !got[1],
        &got,
    );
    c.check(
        "rows_are_grey: dB grid lines 29 levels from the page are gray, 20 levels from it are not (25 levels)",
        got[2] && !got[3],
        &got,
    );
    c.check(
        "rows_are_grey: on the cream page (21 levels), dB grid lines with 17 levels are gray, with 19 levels they are \
         not (the page's levels less 3)",
        got[4] && !got[5],
        &got,
    );
    c.check(
        "rows_are_grey: a thin dB grid line one row below its position is found (the pixel farthest from the page's \
         color, not the middle row)",
        got[6],
        &got,
    );
}

fn second(other: BTreeMap<i64, f64>) -> bool {
    let best = target_line(line(0..1000, |_| 100.0), line(0..1000, |_| 100.0), 15);
    let o = target_line(other, BTreeMap::new(), 15);
    second_line(&best, &[&o], 2.0, Frame { x0: 0, x1: 1000, y0: 0, y1: 0 })
}

#[test]
fn second_line_rules() {
    let mut c = checks();
    let got = [
        second(line((0..1000).filter(|x| x % 5 < 2), |_| 300.0)),
        second(line((0..1000).step_by(5), |_| 300.0)),
        second(line(0..800, |_| 300.0)),
        second(line(0..600, |_| 300.0)),
        second(line(0..1000, |_| 105.0)),
        second(line(0..1000, |_| 107.0)),
        second(line(0..1000, |x| if x < 400 { 100.0 } else { 300.0 })),
        second(line(0..1000, |x| if x < 600 { 100.0 } else { 300.0 })),
    ];
    c.check(
        "second_line: a line apart from the best line with 40 % of its points is a second target line, with 20 % it is \
         not (SECOND_SHARE 0.3)",
        got[0] && !got[1],
        &got,
    );
    c.check(
        "second_line: a line apart in 8 tenths of the width is a second target line, in 6 tenths it is not \
         (SECOND_TENTHS 7)",
        got[2] && !got[3],
        &got,
    );
    c.check(
        "second_line: a line 5 rows from the best line (a line width of 2: 2 line widths and 2 rows) is the same line, \
         7 rows from it is a second line",
        !got[4] && got[5],
        &got,
    );
    c.check(
        "second_line: a line near the best line for 40 % of its points and apart for the others is a second line; near \
         for 60 % it is not (half of its points)",
        got[6] && !got[7],
        &got,
    );
}

// ---------------------------------------------------------------- line_alone (a made line, no picture)

/// line_alone's result for a line with points ys (line: all of the line, ys when None) on a grid of 1000 columns with
/// dB grid rows 100 to 500 and the frame's rows 90 to 510, a line width of 2.
fn alone(ys: BTreeMap<i64, f64>, all: Option<BTreeMap<i64, f64>>) -> tracer::auto::target::Alone {
    let all = all.unwrap_or_else(|| ys.clone());
    let tg = target_line(ys, all, 15);
    let hz_at = |c: usize| format!("column {c}");
    let grid = AloneGrid {
        rows: (100..=500).step_by(50).map(f64::from).collect(),
        y0: 90.0,
        y1: 510.0,
        lo_c: 0,
        hi_c: 1000,
        pw: 1000.0,
        f1: 20.0,
        hz_at: &hz_at,
    };
    line_alone(&tg, 2.0, &grid)
}

fn checks_of(a: &tracer::auto::target::Alone) -> BTreeMap<&'static str, (bool, String)> {
    a.checks.iter().map(|c| (c.name, (c.ok, c.reason.clone()))).collect()
}

#[test]
fn line_alone_gaps() {
    let mut c = checks();
    let got = checks_of(&alone(line((0..1000).filter(|x| !(400..415).contains(x)), |_| 300.0), None));
    c.check(
        "line_alone: a gap of 15 columns (1.5 % of the width, ALONE_GAP 2 %) counts as line: all of the target line is \
         traced",
        got["trace_gaps"] == (true, "All of the target line is traced.".to_owned()) && got["trace_curve"].0,
        &got,
    );
    let got = checks_of(&alone(line((0..1000).filter(|x| !(400..425).contains(x)), |_| 300.0), None));
    c.check(
        "line_alone: a gap of 25 columns (2.5 % of the width) fails trace_gaps, with its width",
        got["trace_gaps"] == (false, "Missed a 25-pixel gap in the target curve".to_owned()),
        &got,
    );
}

#[test]
fn line_alone_ends() {
    let mut c = checks();
    let got = checks_of(&alone(line(10..991, |_| 300.0), None));
    c.check(
        "line_alone: the faded ends (10 columns at each end, within the fade and the trim) count as line: the target \
         line is on 100 % of the width",
        got["trace_curve"] == (true, "The target line is on 100 % of the width of the grid.".to_owned()),
        &got,
    );
    // (down to the bottom row, 500, at column 900)
    let mut all = line(0..900, |x| 300.0 + 0f64.max((x - 700) as f64));
    all.extend((895..905).map(|x| (x, 500.0)));
    let ys: BTreeMap<i64, f64> = all.iter().filter(|(x, _)| **x < 895).map(|(&x, &y)| (x, y)).collect();
    let got = alone(ys, Some(all));
    let cut: BTreeSet<i64> = (885..895).collect();
    c.check(
        "line_alone: the line goes out of the grid at the bottom at column 895: the 10 columns before it (EXIT_CUT, 1 % \
         of the width) have no points",
        got.drop == cut,
        &got.drop,
    );
    let why = checks_of(&got)["trace_curve"].clone();
    c.check(
        "line_alone: a line out of the grid from 89 % of the width fails trace_curve (MIN_IN_GRID, 90 %), with the \
         words of the end",
        !why.0
            && why.1.starts_with(
                "Target curve covers only 89% of the grid width. At column 895, the target curve goes below the grid. \
                 Traced to column ",
            ),
        &why,
    );
}

#[test]
fn line_alone_out_of_the_grid_in_the_middle() {
    let mut c = checks();
    // (on the top row: the line goes above the grid there)
    let mut all = line(0..1000, |_| 300.0);
    all.extend((450..511).map(|x| (x, 100.0)));
    let ys: BTreeMap<i64, f64> = all.iter().filter(|(x, _)| !(450..511).contains(*x)).map(|(&x, &y)| (x, y)).collect();
    let got = checks_of(&alone(ys, Some(all)));
    c.check(
        "line_alone: a part of the line above the grid in the middle fails trace_gaps, with where",
        got["trace_gaps"]
            == (
                false,
                "Between column 449 and column 511, the target curve goes above the grid and can't be traced"
                    .to_owned(),
            ),
        &got,
    );
}

// ---------------------------------------------------------------- reads of look-alikes

#[test]
fn tinted_grey_target() {
    let mut c = checks();
    let name = "a target line in a gray with a tint (#a09890, 16 levels): all checks pass, within 0.5 dB";
    with(&mut c, "tinted-grey-1000", &[name], |c, got, k| {
        let r = got.r();
        let e = worst_of(r, &truth(k, "tgt").expect("a target"));
        c.check(name, r.ok && r.target_only && e.is_some_and(|e| e <= 0.5), &(failures(r), e));
    });
}

#[test]
fn no_points_on_a_label() {
    let mut c = checks();
    let name = "a target line alone that starts 2 pixels under a dB label: all checks pass, and the first point is \
                after the label, a line width and the trimmed end of the part";
    with(&mut c, "label-start-1200", &[name], |c, got, _| {
        let r = got.r();
        let t = &r.tracer;
        let nan = vec![f64::NAN; t.width];
        let seeds: Vec<(i64, f64)> = target_seeds(t, &nan, &nan, 2.0).into_iter().take(40).collect();
        let lw = line_width(t, &seeds);
        let f = t.frame.expect("a frame");
        let trim = 3.max((TARGET_END * (f.x1 - f.x0) as f64).ceil() as i64) as f64;
        let label = t.label_words.iter().find(|w| w.text == "65").map(|w| w.x1);
        let first = r.curve.and_then(|i| t.curves[i].ys.iter().position(|y| y.is_finite())).map_or(-1.0, |x| x as f64);
        c.check(
            name,
            r.ok && r.target_only && label.is_some_and(|x1| first >= x1 + lw + trim),
            &(failures(r), first, label, lw, trim),
        );
    });
}

#[test]
fn grey_db_grid_lines_are_not_the_target() {
    let mut c = checks();
    let forms = [
        "800 px, PNG, rows and line #9e9ea3",
        "1700 px, JPEG 20, a page, thick rows #808080, dashed #6e6e6e",
        "2600 px, JPEG 20, dark, rows #a0a8a0, dashed #808080",
        "2600 px, JPEG 85, rows #6e6e6e, a pale line #c8c8c8",
    ];
    for (i, form) in forms.iter().enumerate() {
        for over in [true, false] {
            let name = format!(
                "gray dB grid lines ({form}, the rows {} the line): no result with all checks passed that is more than \
                 0.5 dB off",
                if over { "over" } else { "under" }
            );
            with(&mut c, &format!("grey-rows-{i}-{}", if over { "over" } else { "under" }), &[&name], |c, got, k| {
                let r = got.r();
                let e = worst_of(r, &truth(k, "tgt").expect("a target"));
                c.check(&name, !r.ok || e.is_some_and(|e| e <= 0.5), &(failures(r), e));
            });
        }
    }
}

#[test]
fn row_grey_on_a_white_page() {
    let mut c = checks();
    let names = [
        "a white page, dB grid lines #707078 (8 levels) over a level dashed line, 1000 px, PNG: no result with all \
         checks passed more than 0.5 dB off (with ROW_GREY 4: 8.13 dB at all points)",
        "a white page, dB grid lines #b4b4c0 (12 levels: not gray) under a level line on a row, 2234 px, PNG: all \
         checks pass, within 0.5 dB (with ROW_GREY 16 the line has no points on the row: trace_curve fails)",
    ];
    with(&mut c, "row-grey-white-1000", &names[..1], |c, got, k| {
        let r = got.r();
        let e = worst_of(r, &truth(k, "tgt").expect("a target"));
        c.check(names[0], !r.ok || e.is_some_and(|e| e <= 0.5), &(failures(r), e));
    });
    with(&mut c, "row-grey-white-2234", &names[1..], |c, got, k| {
        let r = got.r();
        let e = worst_of(r, &truth(k, "tgt").expect("a target"));
        c.check(names[1], r.ok && r.target_only && e.is_some_and(|e| e <= 0.5), &(failures(r), e));
    });
}

#[test]
fn limit_grey_db_grid_lines_with_a_tint() {
    let mut c = checks();
    for (i, (form, limit)) in [
        ("dB grid lines #9ea3b0 over a level dashed line, 1000 px, PNG", 15.36),
        ("dB grid lines #9ea3b0 under a dashed line, 1800 px, PNG", 9.94),
    ]
    .iter()
    .enumerate()
    {
        let name = format!(
            "{form}: the read fails, or the result is {limit} dB or less from the true target (the known limit, to \
             0.01 dB)"
        );
        with(&mut c, &format!("tinted-rows-{i}"), &[&name], |c, got, k| {
            let r = got.r();
            let e = worst_of(r, &truth(k, "tgt").expect("a target"));
            c.check(&name, !r.ok || e.is_some_and(|e| round_places(e, 2) <= *limit), &(failures(r), e));
        });
    }
}

#[test]
fn two_target_lines() {
    let mut c = checks();
    for (i, form) in
        ["8 dB above it, solid", "6 dB under it, dashed", "across it, solid", "level, solid"].iter().enumerate()
    {
        let name =
            format!("two target lines (a second line {form}, 1396 px, PNG): trace_single fails first, with its words");
        with(&mut c, &format!("two-lines-{i}"), &[&name], |c, got, _| {
            let r = got.r();
            let f = failures(r);
            c.check(
                &name,
                !r.ok
                    && f.first()
                        == Some(&(
                            "trace_single",
                            "Multiple target curves found. Show only one target on the graph.".to_owned(),
                        )),
                &f,
            );
        });
    }
}

#[test]
fn one_thin_line_is_one_target_line() {
    let mut c = checks();
    let name = "a thin target line (0.8 units, 1000 px, a page): one target line, all checks pass, within 0.5 dB";
    with(&mut c, "thin-line-1000-target", &[name], |c, got, k| {
        let r = got.r();
        let e = worst_of(r, &truth(k, "tgt").expect("a target"));
        c.check(
            name,
            r.ok && reason(r, "trace_single") == "The image has one target line." && e.is_some_and(|e| e <= 0.5),
            &(failures(r), e),
        );
    });
}

#[test]
fn limit_dotted_line() {
    let mut c = checks();
    let name = "a dotted target line (1000 px, PNG): the read fails, or it is within 0.5 dB";
    with(&mut c, "dotted-1000", &[name], |c, got, k| {
        let r = got.r();
        let e = worst_of(r, &truth(k, "tgt").expect("a target"));
        c.check(name, !r.ok || e.is_some_and(|e| e <= 0.5), &(failures(r), e));
    });
}

#[test]
fn limit_text_across_the_line() {
    let mut c = checks();
    let name =
        "gray text across the target line (1000 px, JPEG 85): no result with all checks passed more than 1.1 dB off";
    with(&mut c, "text-across-1000-jpeg85-target", &[name], |c, got, k| {
        let r = got.r();
        let e = worst_of(r, &truth(k, "tgt").expect("a target"));
        c.check(name, !r.ok || e.is_some_and(|e| e <= 1.1), &(failures(r), e));
    });
}

#[test]
fn limit_text_along_the_line() {
    let mut c = checks();
    let name = "gray text along the target line at 60 Hz (700 px, PNG): the read fails, or the result is 1.66 dB or \
                less from the true target (the known limit, to 0.01 dB)";
    with(&mut c, "text-along-700-target", &[name], |c, got, k| {
        let r = got.r();
        let e = worst_of(r, &truth(k, "tgt").expect("a target"));
        c.check(name, !r.ok || e.is_some_and(|e| round_places(e, 2) <= 1.66), &(failures(r), e));
    });
}

#[test]
fn limit_two_lines_with_one_not_found() {
    let mut c = checks();
    let name = "two target lines, a pale dashed one and a solid one across it (1000 px, JPEG 70): the read fails, or \
                the result is one of the two lines";
    with(&mut c, "two-lines-one-found-1000-jpeg70-target", &[name], |c, got, k| {
        let r = got.r();
        let e = worst_of(r, &truth(k, "tgt").expect("a target"));
        let e2 = worst_of(r, &truth(k, "other").expect("the other line"));
        c.check(name, !r.ok || e.is_some_and(|e| e <= 0.6) || e2.is_some_and(|e| e <= 0.6), &(failures(r), e, e2));
    });
}

#[test]
fn limit_two_lines_the_same_except_at_one_end() {
    let mut c = checks();
    for (i, form) in [
        "a bass shelf of 8 dB, 1000 px, PNG, solid, the second line #808080",
        "a treble shelf of 5 dB, 1396 px, PNG, dashed, the second line #b0b0b0",
        "a treble shelf of 5 dB, 1000 px, JPEG 85, solid, the second line #b0b0b0",
    ]
    .iter()
    .enumerate()
    {
        let name = format!(
            "two target lines, the same except at one end ({form}): the read fails, or the result is one of the two \
             lines, 1.62 dB or less from it (the known limit, to 0.01 dB)"
        );
        with(&mut c, &format!("shelf-{i}-target"), &[&name], |c, got, k| {
            let r = got.r();
            let e = worst_of(r, &truth(k, "tgt").expect("a target"));
            let e2 = worst_of(r, &truth(k, "other").expect("the other line"));
            let fits = |e: Option<f64>| e.is_some_and(|e| round_places(e, 2) <= 1.62);
            c.check(&name, !r.ok || fits(e) || fits(e2), &(failures(r), e, e2));
        });
    }
}

#[test]
fn limit_grey_measurement() {
    let mut c = checks();
    let names = [
        "a black measurement with no entry (1000 px, JPEG 40, a page): no result with all checks passed more than \
         1.35 dB from the average of the channels",
        "the same picture for an entry of a measurement: no target result",
    ];
    with(&mut c, "black-1000-jpeg40-page", &names[..1], |c, got, k| {
        let r = got.r();
        let e = worst_of(r, &truth(k, "avg").expect("an average"));
        c.check(names[0], !r.ok || e.is_some_and(|e| e <= 1.35), &(failures(r), e));
    });
    with(&mut c, "black-1000-jpeg40-page-measurement", &names[1..], |c, got, _| {
        let r = got.r();
        c.check(names[1], !r.ok && !r.target_only, &failures(r));
    });
}

#[test]
fn limit_grey_measurement_beside_a_target() {
    let mut c = checks();
    let name = "a gray measurement 14 dB above a target line, an entry of a target (1396 px, PNG): trace_single fails";
    with(&mut c, "grey-measurement-1396-target", &[name], |c, got, _| {
        let r = got.r();
        c.check(name, !r.ok && failed(r).first() == Some(&"trace_single"), &failures(r));
    });
}

#[test]
fn soft_grey_db_bands() {
    let mut c = checks();
    for (i, form) in
        ["#c8c8c8, 1000 px, JPEG 70", "#b0b0b0, 2000 px, PNG", "#9ca29a, 2000 px, PNG", "#c8c8c8, 2400 px, PNG"]
            .iter()
            .enumerate()
    {
        let name = format!(
            "the look of a target graph with soft gray dB bands (a target line {form}): all checks pass, within 0.5 dB"
        );
        with(&mut c, &format!("soft-bands-{i}"), &[&name], |c, got, k| {
            let r = got.r();
            let e = worst_of(r, &truth(k, "tgt").expect("a target"));
            c.check(&name, r.ok && r.target_only && e.is_some_and(|e| e <= 0.5), &(failures(r), e));
        });
    }
}
