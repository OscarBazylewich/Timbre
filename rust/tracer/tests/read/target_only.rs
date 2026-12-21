//! The automatic read of a picture with only a target line (target_only, its want, line_alone), ported from
//! tests\tracer\test_trace_target_only.py with its checks' names, on its look-alikes recorded by
//! rust\tools\record_read_fixtures.py (the true words stand in for the text reader).

use crate::read_kit::*;
use testkit::{Checks, checks};
use tracer::auto::AutoRead;
use tracer::auto::band_checks::{NO_STRONG_CURVE, ONLY_GREY_LINE};
use tracer::auto::target::KIND_NOT_TARGET;

/// A case read, or its checks skipped where its look-alike isn't here.
fn with(c: &mut Checks, name: &str, labels: &[&str], f: impl FnOnce(&mut Checks, &CaseRead, &base::pyjson::Value)) {
    match (case(name), read(name)) {
        (Some(k), Some(r)) => f(c, &r, k),
        _ => c.skipped(NO_LOCAL, labels),
    }
}

/// (largest difference in dB, the count of points more than 0.5 dB off, the count of points) from 20 Hz to 20 kHz.
fn errors_of(pts: Option<&[(f64, f64)]>, at: &[f64]) -> Option<(f64, usize, usize)> {
    let e = errors(pts, at, 20.0, 20000.0);
    worst(&e).map(|w| (w, e.iter().filter(|&&x| x > 0.5).count(), e.len()))
}

/// The result is the target line alone: target_only, one curve "Target" with the mark, no second target.
fn is_target(r: &AutoRead) -> bool {
    let t = &r.tracer;
    r.target_only
        && t.curves.len() == 1
        && r.curve == Some(0)
        && t.curves[0].label == "Target"
        && t.curves[0].target
        && r.target.is_none()
        && r.target_points.is_none()
}

fn has_curve(r: &AutoRead) -> bool {
    r.tracer.curves.iter().any(|c| c.has_data())
}

fn tgt(k: &base::pyjson::Value) -> Vec<f64> {
    truth(k, "tgt").expect("a true target line")
}

#[test]
fn target_line_alone() {
    let mut c = checks();
    for w in [1000, 1396, 2234] {
        for kind in ["solid", "dashed"] {
            for jpeg in [false, true] {
                let form = format!("{kind}, {w} px, {}", if jpeg { "JPEG 85" } else { "PNG" });
                let names = [
                    format!(
                        "a picture with only a target line ({form}): all checks pass, and the result is the target \
                         line alone"
                    ),
                    format!(
                        "a picture with only a target line ({form}): the curve is within 0.5 dB of the true target, \
                         from 23 Hz or less to 17 kHz or more"
                    ),
                ];
                let case = format!("alone-{kind}-{w}{}", if jpeg { "-jpeg85" } else { "" });
                with(&mut c, &case, &[&names[0], &names[1]], |c, got, k| {
                    let r = got.r();
                    c.check(&names[0], r.ok && is_target(r), &failures(r));
                    let e = errors_of(r.points.as_deref(), &tgt(k));
                    let p = r.points.as_deref().unwrap_or(&[]);
                    c.check(
                        &names[1],
                        e.is_some_and(|e| e.0 <= 0.5)
                            && p.first().is_some_and(|q| q.0 <= 23.0)
                            && p.last().is_some_and(|q| q.0 >= 17000.0),
                        &(e, p.first(), p.last()),
                    );
                });
            }
        }
    }
}

#[test]
fn target_line_alone_checks() {
    let mut c = checks();
    let names = [
        "a target line alone: the checks of the axes, then trace_kind, trace_single, trace_curve and trace_gaps",
        "a target line alone: the words of its checks are for a target line",
    ];
    with(&mut c, "alone-dashed-1000", &names, |c, got, _| {
        let r = got.r();
        let order: Vec<&str> = r.checks.iter().map(|q| q.name).collect();
        c.check(
            names[0],
            order
                == [
                    "axes_plot",
                    "axes_grid",
                    "axes_hz_labels",
                    "axes_hz_range",
                    "axes_db_labels",
                    "axes_db_range",
                    "trace_kind",
                    "trace_single",
                    "trace_curve",
                    "trace_gaps",
                ],
            &order,
        );
        c.check(
            names[1],
            reason(r, "trace_kind") == "The image has a target line and no measurement curve."
                && reason(r, "trace_single") == "The image has one target line."
                && reason(r, "trace_curve").starts_with("The target line is on ")
                && reason(r, "trace_gaps") == "All of the target line is traced.",
            &r.checks,
        );
    });
}

#[test]
fn checks_say_image() {
    let mut c = checks();
    let name = "the checks of the automatic read say “image”, never “picture”: “The app found the graph in the image.”, \
                “The image has one measurement.”";
    let (got, all) = reads_of(&["alone-dashed-1000", "w1000"]);
    if !all {
        return c.skipped(NO_LOCAL, &[name]);
    }
    let (alone, meas) = (got[0].1.r(), got[1].1.r());
    let words: Vec<&str> = alone.checks.iter().chain(&meas.checks).map(|q| q.reason.as_str()).collect();
    c.check(
        name,
        !words.iter().any(|w| w.to_lowercase().contains("picture"))
            && [alone, meas]
                .iter()
                .all(|r| reason(r, "axes_plot").starts_with("The app found the graph in the image. "))
            && reason(meas, "trace_single") == "The image has one measurement.",
        &words,
    );
}

#[test]
fn target_line_alone_more_forms() {
    let mut c = checks();
    for (form, case) in [
        ("dB axis 35 to 85, JPEG 60", "alone-dashed-1000-35-85-jpeg60"),
        ("dB axis 45 to 75, dark, JPEG 85", "alone-dashed-1000-45-75-dark-jpeg85"),
        ("dB axis 40 to 80, dark, PNG", "alone-dashed-1000-dark"),
    ] {
        let name = format!("a dashed target line alone ({form}, 1000 px): all checks pass, within 0.5 dB");
        with(&mut c, case, &[&name], |c, got, k| {
            let r = got.r();
            let e = errors_of(r.points.as_deref(), &tgt(k));
            c.check(&name, r.ok && is_target(r) && e.is_some_and(|e| e.0 <= 0.5), &(failures(r), e));
        });
    }
}

#[test]
fn target_graph_of_a_website() {
    let mut c = checks();
    for w in [1200, 1458, 2400] {
        for jpeg in [false, true] {
            let names = [
                format!(
                    "the look of a website's graph of a target ({w} px, {}): all checks pass, the result is the target \
                     line, within 0.5 dB of the truth on the axis of the picture (-20 to 20 dB)",
                    if jpeg { "JPEG 85" } else { "PNG" }
                ),
                format!(
                    "the look of a website's graph of a target ({w} px): the dB axis -20 dB to 20 dB is usual for a \
                     target, and 1 Axes' note gives the two axes"
                ),
            ];
            let case = format!("graph-{w}{}", if jpeg { "-jpeg85" } else { "" });
            with(&mut c, &case, &[&names[0], &names[1]], |c, got, k| {
                let r = got.r();
                let e = errors_of(r.points.as_deref(), &tgt(k));
                c.check(
                    &names[0],
                    r.ok && is_target(r) && e.is_some_and(|e| e.0 <= 0.5 && e.2 >= 450),
                    &(failures(r), e),
                );
                let why = reason(r, "axes_db_range");
                c.check(
                    &names[1],
                    why == "Detected dB range is -20 to 20 dB."
                        && r.tracer.axis_note == "Axes: 20 Hz to 20 kHz, -20 to 20 dB",
                    &(why, &r.tracer.axis_note),
                );
            });
        }
    }
}

#[test]
fn negative_axis_only_for_a_target() {
    let mut c = checks();
    let name = "a measurement on a dB axis of -20 to 20 dB: axes_db_range fails, as before";
    with(&mut c, "negative-axis-1000", &[name], |c, got, _| {
        let r = got.r();
        let why = reason(r, "axes_db_range");
        c.check(
            name,
            !r.ok
                && !r.target_only
                && why == "Detected dB range is -20 to 20 dB. Unusual range for an IEM or headphone graph.",
            &(why, failures(r)),
        );
    });
}

#[test]
fn blue_shape_and_watermark_are_not_the_curve() {
    let mut c = checks();
    for (w, jpeg, dark, case) in [
        (1000, true, true, "graph-1000-dark-jpeg85"),
        (1000, false, false, "graph-1000"),
        (1700, false, false, "graph-1700"),
    ] {
        let name = format!(
            "the look of a website's graph of a target ({w} px, {}{}): the curve is the target line, not the blue logo \
             or the watermark",
            if jpeg { "JPEG 85" } else { "PNG" },
            if dark { ", dark" } else { "" }
        );
        with(&mut c, case, &[&name], |c, got, k| {
            let r = got.r();
            let e = errors_of(r.points.as_deref(), &tgt(k));
            c.check(&name, r.ok && is_target(r) && e.is_some_and(|e| e.0 <= 0.5), &(failures(r), e));
        });
    }
}

#[test]
fn soft_db_bands_in_a_strong_color_are_not_the_curve() {
    let mut c = checks();
    let names = [
        "a target graph with strong dB bands: no result with all checks passed that is more than 0.5 dB off",
        "a target graph with strong dB bands: the result is the target line",
    ];
    with(&mut c, "graph-1700-strong-bands", &names, |c, got, k| {
        let r = got.r();
        let e = errors_of(r.points.as_deref(), &tgt(k));
        c.check(names[0], !r.ok || (is_target(r) && e.is_some_and(|e| e.0 <= 0.5)), &(failures(r), e));
        c.check(names[1], r.ok && is_target(r), &failures(r));
    });
}

#[test]
fn entry_of_a_target() {
    let mut c = checks();
    for kind in ["solid", "dashed"] {
        let name = format!(
            "an entry of a target, a picture with a measurement and a {kind} target line apart from it: the result is \
             the target line alone, all checks pass"
        );
        with(&mut c, &format!("beside-{kind}-1000-target"), &[&name], |c, got, k| {
            let r = got.r();
            let e = errors_of(r.points.as_deref(), &tgt(k));
            c.check(&name, r.ok && is_target(r) && e.is_some_and(|e| e.0 <= 0.5), &(failures(r), e));
        });
    }
    for (what, case) in [("a target line across it", "target-solid-1000-target"), ("no target line", "w1000-target")] {
        let name = format!(
            "an entry of a target, a picture with a measurement and {what}: trace_kind fails first and tells the user \
             to remove the measurement"
        );
        with(&mut c, case, &[&name], |c, got, _| {
            let r = got.r();
            let first: Vec<(&str, String)> = failures(r).into_iter().take(1).collect();
            c.check(&name, !r.ok && !r.target_only && first == [("trace_kind", KIND_NOT_TARGET.to_owned())], &first);
        });
    }
    c.check(
        "the words of KIND_NOT_TARGET",
        KIND_NOT_TARGET == "Hide the measurement curve on the graph to trace the target alone",
        &KIND_NOT_TARGET,
    );
}

#[test]
fn words_for_an_entry_of_a_target() {
    let mut c = checks();
    let names = [
        "an entry of a target, a picture with no line: trace_curve fails with \"No target curve found\", and the dB \
         axis -30 dB to 30 dB is usual for a target",
        "an entry of a target, a dB axis of -60 dB to -20 dB: not usual, with the words of a target",
        "an entry of a target, a measurement and a target line apart from it: trace_kind tells that the picture has a \
         measurement curve too, and that the app traced only the target line",
    ];
    with(&mut c, "graph-1000-no-line-30-target", &names[..1], |c, got, _| {
        let r = got.r();
        let range = r.checks.iter().find(|q| q.name == "axes_db_range").map(|q| (q.ok, q.reason.clone()));
        c.check(
            names[0],
            !r.ok
                && failures(r).first() == Some(&("trace_curve", "No target curve found".to_owned()))
                && range == Some((true, "Detected dB range is -30 to 30 dB.".to_owned())),
            &failures(r),
        );
    });
    with(&mut c, "graph-1000-no-line-60-target", &names[1..2], |c, got, _| {
        let r = got.r();
        c.check(
            names[1],
            failures(r).contains(&(
                "axes_db_range",
                "Detected dB range is -60 to -20 dB. Unusual range for a target graph.".to_owned(),
            )),
            &failures(r),
        );
    });
    with(&mut c, "beside-solid-1000-target", &names[2..], |c, got, _| {
        let r = got.r();
        let kind = reason(r, "trace_kind");
        c.check(
            names[2],
            r.ok && kind == "The image has a target line and a measurement curve. The app traced only the target line.",
            &kind,
        );
    });
}

/// Two fragments of the owner's with no end period: the first gets one, as another sentence follows it.
const GREY_REASON: &str =
    "No colored measurement curve found. If only a target is shown, enable the measurement on the graph";

#[test]
fn entry_of_a_measurement() {
    let mut c = checks();
    let names = [
        "an entry of a measurement, a picture with only a target line: trace_curve fails with the words of a \
         measurement and one sentence about the gray line; no curve in the tracer",
        "an entry of a measurement, a picture with a measurement: all checks pass, no trace_kind (as before)",
    ];
    with(&mut c, "alone-solid-1000-measurement", &names[..1], |c, got, _| {
        let r = got.r();
        c.check(
            names[0],
            !r.ok && !r.target_only && failures(r) == [("trace_curve", GREY_REASON.to_owned())] && !has_curve(r),
            &(failures(r), has_curve(r)),
        );
    });
    with(&mut c, "w1000-measurement", &names[1..], |c, got, _| {
        let r = got.r();
        c.check(names[1], r.ok && !r.checks.iter().any(|q| q.name == "trace_kind"), &failures(r));
    });
}

#[test]
fn measurement_that_the_app_cannot_read() {
    let mut c = checks();
    for (form, case) in [
        ("purple, 550 px, JPEG 20, 5 dB apart", "purple-550-jpeg20-measurement"),
        ("gray (#808080), 1000 px, PNG", "gray-1000-measurement"),
        ("black, 1396 px, JPEG 85", "black-1396-jpeg85-measurement"),
    ] {
        let name = format!(
            "an entry of a measurement, a measurement that the app cannot read ({form}): trace_curve fails first with \
             the words of a measurement, no target result, no curve in the tracer"
        );
        with(&mut c, case, &[&name], |c, got, _| {
            let r = got.r();
            let first = failures(r).into_iter().next();
            c.check(
                &name,
                !r.ok
                    && !r.target_only
                    && first
                        .as_ref()
                        .is_some_and(|f| f.0 == "trace_curve" && (f.1 == NO_STRONG_CURVE || f.1 == GREY_REASON))
                    && !has_curve(r),
                &(first, has_curve(r)),
            );
        });
    }
}

#[test]
fn pale_measurement_in_a_small_jpeg() {
    let mut c = checks();
    let name = "a blue measurement, 500 px, JPEG 50, the channels 6 dB apart: all checks pass, within 0.5 dB of the \
                true average (measured 0.13 dB)";
    with(&mut c, "blue-500-jpeg50-6db", &[name], |c, got, k| {
        let r = got.r();
        let e = errors_of(r.points.as_deref(), &truth(k, "avg").expect("a true average"));
        c.check(name, r.ok && !r.target_only && e.is_some_and(|e| e.0 <= 0.5), &(failures(r).first().cloned(), e));
    });
    for (kind, jpeg) in [("solid", 50), ("dashed", 85)] {
        let name = format!(
            "a picture with only a target line ({kind}, 500 px, JPEG {jpeg}): no measurement found (the result is the \
             target line alone, or the read fails with no curve of a measurement)"
        );
        with(&mut c, &format!("alone-{kind}-500-jpeg{jpeg}"), &[&name], |c, got, _| {
            let r = got.r();
            c.check(&name, r.target_only || (!r.ok && !has_curve(r)), &(failures(r).first().cloned(), r.target_only));
        });
    }
}

#[test]
fn entry_of_a_measurement_with_no_grey_line() {
    let mut c = checks();
    let name = "an entry of a measurement, a picture with no curve and no line: trace_curve fails with the words of \
                version 1.6.1 only (no sentence about a gray line)";
    with(&mut c, "grid-only-1000-measurement", &[name], |c, got, _| {
        let r = got.r();
        c.check(name, !r.ok && failures(r) == [("trace_curve", NO_STRONG_CURVE.to_owned())], &failures(r));
    });
}

#[test]
fn entry_of_a_measurement_and_a_graph_of_a_target() {
    let mut c = checks();
    let names = [
        "an entry of a measurement, the look of a website's graph of a target: axes_db_range fails first, with the \
         sentence about the gray line after its own words; trace_curve has its words; no target result, no curve",
        "an entry of a measurement, the look of a website's graph of a target with no line: axes_db_range fails first \
         with its own words only",
    ];
    let range = "Detected dB range is -20 to 20 dB. Unusual range for an IEM or headphone graph.";
    with(&mut c, "graph-1200-measurement", &names[..1], |c, got, _| {
        let r = got.r();
        let f = failures(r);
        c.check(
            names[0],
            !r.ok
                && !r.target_only
                && !has_curve(r)
                && f.first() == Some(&("axes_db_range", format!("{range} {ONLY_GREY_LINE}")))
                && f.last() == Some(&("trace_curve", GREY_REASON.to_owned())),
            &f,
        );
    });
    with(&mut c, "graph-1200-no-line-measurement", &names[1..], |c, got, _| {
        let f = failures(got.r());
        c.check(names[1], f.first() == Some(&("axes_db_range", range.to_owned())), &f);
    });
}

#[test]
fn target_line_out_of_the_grid() {
    let mut c = checks();
    for (i, form) in
        ["treble down", "treble up, cut", "bass out at the bottom, cut", "bass out to 21.9 Hz, cut"].iter().enumerate()
    {
        let name = format!(
            "a target line alone that goes out of the grid ({form}, 1000 px): no result with all checks passed that is \
             more than 0.5 dB off (the columns before the edge have no points: EXIT_CUT; the label next to the end is \
             not the line: target_ends, and no points on a label)"
        );
        let down = "a target line alone out of the grid at 15.6 kHz: all checks pass, and trace_curve and the note tell \
                    where";
        let labels: Vec<&str> = if i == 0 { vec![&name, down] } else { vec![&name] };
        with(&mut c, &format!("alone-out-{i}"), &labels, |c, got, k| {
            let r = got.r();
            let e = errors_of(r.points.as_deref(), &tgt(k));
            c.check(&name, !r.ok || e.is_some_and(|e| e.0 <= 0.5), &(failures(r), e));
            if i == 0 {
                let curve = reason(r, "trace_curve");
                c.check(
                    down,
                    r.ok && curve.contains("the target curve goes below the grid. Traced to ")
                        && !r.out_words.is_empty()
                        && curve.contains(&r.out_words)
                        && r.points.as_deref().and_then(|p| p.last()).is_some_and(|p| p.0 < 15600.0),
                    &curve,
                );
            }
        });
    }
}

#[test]
fn no_line_gives_no_target() {
    let mut c = checks();
    for w in [600, 1000, 2234] {
        for (what, kind) in [
            ("the grid only, with its gray text", "grid"),
            ("a page, the grid only", "page"),
            ("the look of a target graph, no line", "graph"),
            ("the look of a target graph, the legend only", "legend"),
        ] {
            for jpeg in [false, true] {
                let name = format!(
                    "{what} ({w} px, {}): no target result with all checks passed",
                    if jpeg { "JPEG 60" } else { "PNG" }
                );
                with(
                    &mut c,
                    &format!("noline-{kind}-{w}{}", if jpeg { "-jpeg60" } else { "" }),
                    &[&name],
                    |c, got, _| {
                        let r = got.r();
                        c.check(&name, !r.ok, &(r.target_only, failures(r).first().cloned()));
                    },
                );
            }
        }
    }
}

#[test]
fn pale_measurement_is_not_a_target() {
    let mut c = checks();
    for (c1, w, jpeg, off) in [("#27ae60", 550, 40, 5), ("#8e44ad", 800, 40, 3), ("#27ae60", 500, 50, 5)] {
        let name = format!(
            "a measurement in {c1}, {w} px, JPEG {jpeg}, the channels {off} dB apart: no target result with all checks \
             passed"
        );
        with(&mut c, &format!("pale-{}-{w}-jpeg{jpeg}", &c1[1..]), &[&name], |c, got, _| {
            let r = got.r();
            c.check(&name, !(r.ok && r.target_only), &(r.target_only, failures(r).first().cloned()));
        });
    }
}

#[test]
fn the_read_s_entry_kind() {
    let mut c = checks();
    use tracer::auto::Want;
    c.check(
        "automatic read: the read gets want, the entry's kind: \"target\" or \"measurement\", and either kind for any \
         other or none (TR-1215)",
        Want::of_kind(Some("target")) == Want::Target
            && Want::of_kind(Some("measurement")) == Want::Measurement
            && Want::of_kind(Some("graph")) == Want::Any
            && Want::of_kind(None) == Want::Any,
        &"",
    );
}
