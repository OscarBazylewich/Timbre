//! The whole reads of tests\tracer\test_trace_steep_end.py, ported with their checks' names (its rules on drawn bands
//! are in band_steep_end.rs; the window's checks, the status line and 3 Save's note shown, are the window's): the forms
//! of a real screen copy (steep peaks, a curve out of the grid at an end or in the middle, cut copies), recorded by
//! rust\tools\record_read_fixtures.py.

use crate::read_kit::*;
use eqset::py::round_places;
use regex::Regex;
use testkit::{Checks, checks};
use tracer::auto::AutoRead;
use tracer::core_axes::fmt_hz;

fn with(c: &mut Checks, name: &str, labels: &[&str], f: impl FnOnce(&mut Checks, &AutoRead, &base::pyjson::Value)) {
    match (case(name), read(name)) {
        (Some(k), Some(r)) => f(c, r.r(), k),
        _ => c.skipped(NO_LOCAL, labels),
    }
}

/// (mean, largest) difference of the points from the true average, 20 Hz to 20 kHz.
fn errs(r: &AutoRead, k: &base::pyjson::Value) -> Option<(f64, f64)> {
    let e = errors(r.points.as_deref(), &truth(k, "avg").expect("a true average"), 20.0, 20000.0);
    Some((mean(&e)?, worst(&e)?))
}

fn under(e: Option<(f64, f64)>, limit: f64) -> bool {
    e.is_some_and(|e| e.1 < limit)
}

/// The frequency of the last traced column of the curve in the grid, in the words of the app.
fn last_column_hz(r: &AutoRead) -> Option<String> {
    let t = &r.tracer;
    let ys = &t.curves[r.curve?].ys;
    let (lo, hi) = (t.cal.x1.ceil() as usize, t.cal.x2.floor() as usize);
    let last = (lo..=hi.min(ys.len() - 1)).rev().find(|&x| ys[x].is_finite())?;
    Some(fmt_hz(t.calib()?.hz_at(last as f64)))
}

fn first_hz(r: &AutoRead) -> Option<f64> {
    r.points.as_deref().and_then(|p| p.first()).map(|p| p.0)
}

fn last_hz(r: &AutoRead) -> Option<f64> {
    r.points.as_deref().and_then(|p| p.last()).map(|p| p.0)
}

#[test]
fn real_form_is_read() {
    let mut c = checks();
    let names = [
        "the look-alike of the real screen copy (1396 px, PNG): all checks pass (before: trace_curve and trace_gaps \
         failed)",
        "the look-alike of the real screen copy: the curve is less than 0.05 dB from the true average (mean), and less \
         than 0.5 dB at the worst point (measured: 0.014 and 0.42 dB)",
        "the look-alike of the real screen copy: the points go from 20 Hz to between 17 and 18.6 kHz (the right curve \
         goes out of the grid at 18.6 kHz)",
        "the look-alike of the real screen copy: the curve check says where a curve goes out of the grid, and to where \
         the app traced the curve",
        "the look-alike of the real screen copy: the frequency in \"Traced to\" is the frequency of the last traced \
         column",
        "the look-alike of the real screen copy: the gaps check passes with its usual words",
    ];
    with(&mut c, "steep-1396", &names, |c, r, k| {
        let e = errs(r, k);
        c.check(names[0], r.ok && failed(r).is_empty(), &failures(r));
        c.check(names[1], e.is_some_and(|e| e.0 < 0.05 && e.1 < 0.5), &e);
        c.check(
            names[2],
            first_hz(r).is_some_and(|f| f < 21.5) && last_hz(r).is_some_and(|f| 17000.0 < f && f < 18600.0),
            &(first_hz(r), last_hz(r)),
        );
        let words = reason(r, "trace_curve");
        c.check(
            names[3],
            words.contains("a channel curve goes below the grid. Traced to ") && words.starts_with("The curve is on 9"),
            &words,
        );
        let last = last_column_hz(r);
        c.check(names[4], last.as_ref().is_some_and(|l| words.ends_with(&format!("Traced to {l}."))), &(words, last));
        c.check(names[5], reason(r, "trace_gaps") == "All of the curve is traced.", &reason(r, "trace_gaps"));
    });
}

#[test]
fn screen_scales_and_jpeg() {
    let mut c = checks();
    for w in [1117, 1675, 2234] {
        let name = format!(
            "the look-alike of the real screen copy at {w} px (PNG): all checks pass, and the curve is less than 0.5 dB \
             from the true average at each point (before: 1117 px failed, 1675 and 2234 px passed with 1.01 and 7.37 dB)"
        );
        with(&mut c, &format!("steep-{w}"), &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(&name, r.ok && under(e, 0.5), &(failed(r), e));
        });
    }
    for w in [1117, 1396, 1675, 2234] {
        let name = format!(
            "the look-alike of the real screen copy as a JPEG 85 ({w} px): the read fails, or the curve is less than 0.5 \
             dB from the true average at each point"
        );
        with(&mut c, &format!("steep-{w}-jpeg85"), &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(&name, !r.ok || under(e, 0.5), &(failed(r), e));
        });
    }
    for (w, q, limit) in [(1396, 60, 0.65), (1396, 30, 1.11), (2234, 60, 0.77), (2234, 30, 0.70)] {
        let name = format!(
            "the look-alike of the real screen copy as a JPEG {q} ({w} px): the read fails, or the curve is {limit} dB or \
             less from the true average (the known limit, to 0.01 dB)"
        );
        with(&mut c, &format!("steep-{w}-jpeg{q}"), &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(&name, !r.ok || e.is_some_and(|e| round_places(e.1, 2) <= limit), &(failed(r), e));
        });
    }
}

#[test]
fn out_at_the_top_and_in_the_bass() {
    let mut c = checks();
    for w in [1000, 1396] {
        let name = format!(
            "the curves upside down (a curve goes out of the grid at the top before 20 kHz, {w} px): all checks pass, \
             the curve is less than 0.5 dB from the true average at each point, and the curve check says so"
        );
        with(&mut c, &format!("out-top-{w}"), &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(
                &name,
                r.ok && under(e, 0.5) && reason(r, "trace_curve").contains("goes above the grid"),
                &(failed(r), e),
            );
        });
    }
    let from = Regex::new(r"Traced from ([\d.]+) (k?)Hz\.").expect("a pattern");
    let ends = Regex::new(
        r"^From 20 Hz to [\d.]+ Hz, a channel curve goes below the grid\. Traced from [\d.]+ Hz\. At 1[89][\d.]* kHz, a channel curve goes below the grid\. Traced to 1[78][\d.]* kHz\.$",
    )
    .expect("a pattern");
    for (w, q, case_name) in
        [(1000, "PNG", "bass-1000"), (1396, "PNG", "bass-1396"), (2234, "JPEG 85", "bass-2234-jpeg85")]
    {
        let names = [
            format!(
                "a bass roll-off under the grid below 26 Hz ({w} px, {q}): all checks pass, the curve is less than 0.5 dB \
                 from the true average at each point and starts at 25 to 28 Hz, and the curve check says from where it \
                 traced the curve"
            ),
            format!(
                "a bass roll-off under the grid ({w} px): the frequency in \"Traced from\" is the first point's frequency \
                 (2 % or nearer), not 20 Hz"
            ),
            format!(
                "a bass roll-off under the grid ({w} px): out_words are the sentences of the two ends, the low end first, \
                 with one space between them"
            ),
        ];
        with(&mut c, case_name, &[&names[0], &names[1], &names[2]], |c, r, k| {
            let e = errs(r, k);
            let words = reason(r, "trace_curve");
            c.check(
                &names[0],
                r.ok && under(e, 0.5)
                    && first_hz(r).is_some_and(|f| 25.0 < f && f < 28.0)
                    && words.starts_with("The curve is on 9")
                    && words.contains("From 20 Hz to ")
                    && words.contains("a channel curve goes below the grid. Traced from "),
                &(failed(r), e, first_hz(r), words),
            );
            let start = from.captures(words).and_then(|m| {
                let v: f64 = m[1].parse().ok()?;
                Some(if &m[2] == "k" { v * 1000.0 } else { v })
            });
            c.check(
                &names[1],
                matches!((start, first_hz(r)), (Some(s), Some(f)) if (s / f - 1.0).abs() <= 0.02),
                &(start, first_hz(r)),
            );
            c.check(&names[2], ends.is_match(&r.out_words), &r.out_words);
        });
    }
}

#[test]
fn parts_out_of_the_grid() {
    let mut c = checks();
    for w in [1000, 1396] {
        let names = [
            format!(
                "a dip under the grid at 1 kHz ({w} px): the gaps check fails, and says between which frequencies the \
                 curve goes out of the grid"
            ),
            format!(
                "a dip under the grid at 1 kHz ({w} px): the gaps check is the first check that fails (the curve check \
                 passes)"
            ),
        ];
        with(&mut c, &format!("dip-out-{w}"), &[&names[0], &names[1]], |c, r, _| {
            let words = reason(r, "trace_gaps");
            c.check(
                &names[0],
                !r.ok
                    && failed(r).contains(&"trace_gaps")
                    && words.starts_with("Between ")
                    && words.ends_with("a channel curve goes below the grid and can't be traced"),
                &(failed(r), words),
            );
            c.check(
                &names[1],
                failed(r).first() == Some(&"trace_gaps") && reason(r, "trace_curve").starts_with("The curve is on 9"),
                &(failed(r), reason(r, "trace_curve")),
            );
        });
    }
    let between =
        Regex::new(r"^Between 10\.\d+ kHz and 11\.\d+ kHz, a channel curve goes below the grid and can't be traced$")
            .expect("a pattern");
    for (w, q, case_name) in [
        (800, "PNG", "one-out-800"),
        (1000, "PNG", "one-out-1000"),
        (1000, "JPEG 85", "one-out-1000-jpeg85"),
        (1300, "PNG", "one-out-1300"),
    ] {
        let name = format!(
            "one channel cut at the bottom edge at 10.5 to 11 kHz ({w} px, {q}): the gaps check fails first, with the \
             frequencies of that part"
        );
        with(&mut c, case_name, &[&name], |c, r, _| {
            let words = reason(r, "trace_gaps");
            c.check(&name, failed(r).first() == Some(&"trace_gaps") && between.is_match(words), &(failed(r), words));
        });
    }
    for w in [800, 1396] {
        let name = format!(
            "the same dB axis where the website draws the curves past the bottom dB grid line (no cut, {w} px): all \
             checks pass, the curve less than 0.5 dB from the true average at each point"
        );
        with(&mut c, &format!("no-cut-{w}"), &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(&name, r.ok && under(e, 0.5), &(failed(r), e));
        });
    }
    for (lo, w, off, case_name) in [
        (47.5, 800, "+0.0", "narrow-gap-800"),
        (47.5, 1000, "+0.0", "narrow-gap-1000"),
        (47.5, 1396, "+0.0", "narrow-gap-1396"),
        (44.5, 1396, "-3.0", "narrow-gap-1396-minus3"),
    ] {
        let name = format!(
            "a narrow gap next to the bottom edge (dB axis {lo} to {} dB, right channel {off} dB, {w} px): all checks \
             pass, the curve less than 0.5 dB from the true average at each point",
            lo + 40.0
        );
        with(&mut c, case_name, &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(&name, r.ok && under(e, 0.5), &(failed(r), e));
        });
    }
    for (w, limit) in [(800, 0.66), (1000, 0.63)] {
        let name = format!(
            "a short part with no curve where the curve bends (dB axis 48.5 to 88.5 dB, {w} px): the read fails, or the \
             curve is {limit} dB or less from the true average (the known limit, to 0.01 dB)"
        );
        with(&mut c, &format!("straight-{w}"), &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(&name, !r.ok || e.is_some_and(|e| round_places(e.1, 2) <= limit), &(failed(r), e));
        });
    }
    for (w, lo) in [(1000, 47), (1396, 48)] {
        let name = format!(
            "an end and a part in the middle out of the grid (dB axis {lo} to {} dB, {w} px): the curve check fails, and \
             the gaps check fails too",
            lo + 40
        );
        with(&mut c, &format!("end-middle-{w}"), &[&name], |c, r, _| {
            let f = failed(r);
            c.check(
                &name,
                f.get(..2) == Some(&["trace_curve", "trace_gaps"][..])
                    && reason(r, "trace_curve").starts_with("Curve covers only 8"),
                &(f, reason(r, "trace_curve")),
            );
        });
    }
    let name = "a wide part out of the grid in the middle (1000 px): the gaps check is the first check that fails, and \
                the curve check passes";
    with(&mut c, "wide-out-1000", &[name], |c, r, _| {
        c.check(
            name,
            failed(r).first() == Some(&"trace_gaps")
                && reason(r, "trace_gaps").starts_with("Between 7.")
                && reason(r, "trace_curve").starts_with("The curve is on 8"),
            &(failed(r), reason(r, "trace_curve"), reason(r, "trace_gaps")),
        );
    });
}

#[test]
fn curve_that_ends_early() {
    let mut c = checks();
    let names = [
        "a curve out of the grid at 9.2 kHz (1000 px, 85 % of the width): the curve check fails, and only it",
        "the curve check's words: 'only' 85 %, where the curve goes out of the grid, and to where the app traced it",
        "AutoRead's out_words: the words of the curve check after its first sentence",
        "the points of that curve: correct (0.5 dB or less), to 7.4 to 7.8 kHz",
        "the frequency in \"Traced to\" is the frequency of the last traced column",
    ];
    let pattern = Regex::new(
        r"^Curve covers only 85% of the grid width\. At 9\.\d+ kHz, a channel curve goes below the grid\. Traced to 7\.\d+ kHz\.$",
    )
    .expect("a pattern");
    with(&mut c, "ends-early-1000", &names, |c, r, k| {
        let words = reason(r, "trace_curve");
        let e = errs(r, k);
        c.check(names[0], !r.ok && failed(r) == ["trace_curve"], &failed(r));
        c.check(names[1], pattern.is_match(words), &words);
        c.check(
            names[2],
            !r.out_words.is_empty() && words == format!("Curve covers only 85% of the grid width. {}", r.out_words),
            &(words, &r.out_words),
        );
        c.check(
            names[3],
            e.is_some_and(|e| e.1 <= 0.5) && last_hz(r).is_some_and(|f| 7400.0 < f && f < 7800.0),
            &(e, last_hz(r)),
        );
        let last = last_column_hz(r);
        c.check(names[4], last.as_ref().is_some_and(|l| words.ends_with(&format!("Traced to {l}."))), &(words, last));
    });
    let name = "a curve out of the grid at 9.8 kHz on 88 % of the width (1000 px, a correct curve to there): the curve \
                check fails, and only it (MIN_IN_GRID is 90 %)";
    with(&mut c, "falls-1000", &[name], |c, r, k| {
        let e = errs(r, k);
        c.check(
            name,
            e.is_some_and(|e| e.1 <= 0.5)
                && failed(r) == ["trace_curve"]
                && reason(r, "trace_curve").starts_with("Curve covers only 88% "),
            &(failed(r), e, reason(r, "trace_curve")),
        );
    });
    let name = "a curve that stays in the grid: out_words is empty";
    with(&mut c, "stays-1000", &[name], |c, r, _| {
        c.check(name, r.ok && r.out_words.is_empty(), &r.out_words);
    });
}

#[test]
fn target_when_the_curve_is_out() {
    let mut c = checks();
    let target_errs = |r: &AutoRead, k: &base::pyjson::Value| {
        worst(&errors(r.target_points.as_deref(), &truth(k, "tgt").expect("a true target"), 0.0, f64::INFINITY))
    };
    for kind in ["solid", "dashed"] {
        for clip in [false, true] {
            let name = format!(
                "a {kind} target, the curve out of the grid at 9 kHz (800 px, a dB axis of 55 to 85 dB, clip_db {}): no \
                 target line, and never one more than 1 dB off with all checks passed",
                if clip { "True" } else { "False" }
            );
            with(
                &mut c,
                &format!("target-out-800-{kind}-{}", if clip { "cut" } else { "drawn" }),
                &[&name],
                |c, r, k| {
                    let te = target_errs(r, k);
                    c.check(
                        &name,
                        r.target.is_none() && r.target_points.is_none() && !(r.ok && te.is_some_and(|e| e > 1.0)),
                        &(r.ok, failed(r), te),
                    );
                },
            );
        }
    }
    for w in [1000, 1396] {
        for kind in ["solid", "dashed"] {
            let name = format!(
                "a {kind} target on the real form with a bass roll-off out of the grid ({w} px, all checks pass, the curve \
                 on 94 % of the grid, out only at its ends): the target line, less than 0.5 dB from the true target at \
                 each point (measured: 0.03 to 0.11 dB)"
            );
            with(&mut c, &format!("target-bass-{w}-{kind}"), &[&name], |c, r, k| {
                let te = target_errs(r, k);
                c.check(
                    &name,
                    r.ok && r.target.is_some() && te.is_some_and(|e| e < 0.5),
                    &(failed(r), reason(r, "trace_curve"), te),
                );
            });
        }
    }
    let name = "the same curve on a dB axis of 48 to 88 dB: no target line, or one less than 0.5 dB from the true target \
                at each point (measured: 0.04 dB)";
    with(&mut c, "target-48-88-1000", &[name], |c, r, k| {
        let te = target_errs(r, k);
        c.check(name, r.target.is_none() || te.is_some_and(|e| e < 0.5), &(failed(r), te));
    });
    let name = "a target where one curve goes out of the grid in the middle (1000 px, a dB axis of 50 to 90 dB): no \
                target line";
    with(&mut c, "target-50-90-1000", &[name], |c, r, _| {
        c.check(name, r.target.is_none() && failed(r).contains(&"trace_gaps"), &failed(r));
    });
}

#[test]
fn dip_legend_and_cut_copies() {
    let mut c = checks();
    let name = "a dip that touches the bottom edge and comes back (1000 px): all checks pass, the curve less than 0.5 dB \
                from the true average at each point";
    with(&mut c, "dip-touches-1000", &[name], |c, r, k| {
        let e = errs(r, k);
        c.check(name, r.ok && under(e, 0.5), &(failed(r), e));
    });
    for (x, y) in [(700, 150), (650, 120), (560, 100), (680, 180), (700, 220)] {
        let name = format!(
            "the legend on the steep peaks of the real form (({x}, {y}), 1396 px): the read fails, or the curve is less \
             than 0.5 dB from the true average at each point"
        );
        with(&mut c, &format!("steep-legend-{x}-{y}"), &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(&name, !r.ok || under(e, 0.5), &(failed(r), e));
        });
    }
    for (w, (x, y), limit) in [(1396, (690, 200), 1.79), (1000, (690, 200), 1.08), (1000, (700, 150), 1.43)] {
        let name = format!(
            "the legend across the crossing at 15 kHz (({x}, {y}), {w} px): the read fails, or the curve is {limit} dB or \
             less from the true average (the known limit, to 0.01 dB)"
        );
        with(&mut c, &format!("steep-legend-{w}-{x}-{y}"), &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(&name, !r.ok || e.is_some_and(|e| round_places(e.1, 2) <= limit), &(failed(r), e));
        });
    }
    for (l, rgt) in [(5, 5), (20, 0), (0, 25)] {
        let name = format!(
            "a screen copy that cuts ({l}, {rgt}) columns off at the left and right, not into the grid: all checks pass, \
             the curve less than 0.5 dB from the true average"
        );
        with(&mut c, &format!("cut-{l}-{rgt}"), &[&name], |c, r, k| {
            let e = errs(r, k);
            c.check(&name, r.ok && under(e, 0.5), &(failed(r), e));
        });
    }
    for (l, rgt) in [(40, 0), (0, 40)] {
        let name = format!(
            "a screen copy that cuts the 20 Hz or the 20 kHz grid line off ({l}, {rgt}): the read fails at the grid"
        );
        with(&mut c, &format!("cut-{l}-{rgt}"), &[&name], |c, r, _| {
            c.check(&name, !r.ok && failed(r).contains(&"axes_plot"), &failed(r));
        });
    }
}
