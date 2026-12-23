//! Tracing and editing curves against python-final (fixtures\trace.json, recorded by
//! rust\tools\record_trace_fixtures.py on the sample graph's forms): Trace automatically on every form, clicks with
//! the automatic settings on, off and with the user's values, follow() and pick_colour from fixed places, the hue
//! bins, and the tools in a row (Add a curve, rename, remove, Undo and Redo, Smooth, Draw, Erase, Clear); and the
//! checks of tests\tracer\test_trace_core.py that trace (their names kept character for character).

mod common;
mod trace_kit;

use std::sync::OnceLock;

use base::pyjson::Value;
use common::{field, list, number, same, text};
use testkit::checks;
use trace_kit::*;
use tracer::trace::{Matches, NO_OTHER_CURVE, hue_bin};
use tracer::{Setting, Tracer};

/// The sample graph traced 3 times, as test_trace_core.py's chain has it: the tracer, the messages, and each curve's
/// largest difference from the curve the picture was drawn from (L, R, then the dashed target).
fn three_curves() -> &'static (Tracer, Vec<String>, Vec<f64>) {
    static DONE: OnceLock<(Tracer, Vec<String>, Vec<f64>)> = OnceLock::new();
    DONE.get_or_init(|| {
        let mut t = set_up("sample", &Value::Null);
        let msgs: Vec<String> = (0..3).map(|_| t.auto_trace()).collect();
        let errs = t
            .curves
            .iter()
            .zip(0..3)
            .map(|(c, which)| t.points(&c.ys, None).map_or(f64::INFINITY, |(pts, _)| worst(&pts, which)))
            .collect();
        (t, msgs, errs)
    })
}

#[test]
fn auto_trace_finds_three_curves() {
    let mut c = checks();
    let (t, msgs, errs) = three_curves();
    let labels: Vec<&str> = t.curves.iter().map(|c| c.label.as_str()).collect();
    c.check(
        "trace: Auto trace finds the left and right channels and then the dashed target, each within 0.7 dB",
        labels == ["L", "R", "L2"] && errs.iter().all(|e| *e < 0.7) && msgs[0].contains("dashed"),
        &(errs, msgs),
    );
}

#[test]
fn blended_pixel_not_taken_for_target() {
    let mut c = checks();
    let (_, _, errs) = three_curves();
    c.check(
        "trace: a pixel where two other lines blend into the target's grey isn't taken for it (within 0.2 dB)",
        errs[2] < 0.2,
        errs,
    );
}

#[test]
fn truth_of_the_sample_graph() {
    let mut c = checks();
    let wrong: Vec<_> = list(part("truth"))
        .iter()
        .map(list)
        .filter(|v| (0..3).any(|k| (truth(k, number(&v[0])) - number(&v[k + 1])).abs() > 1e-9))
        .map(|v| number(&v[0]))
        .collect();
    c.check(
        "trace: the sample graph's true curves (left, right, target) are trace_window.sample_image's",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn auto_trace_on_every_form() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("auto")) {
        let (d, t) = replay(case);
        wrong.extend(d);
        for (curve, want) in t.curves.iter().zip(list(field(case, "points"))) {
            let got = t.points(&curve.ys, None);
            let ok = match (&got, want.get("error")) {
                (Ok((pts, _)), None) => {
                    field(want, "crc").as_i64() == Some(i64::from(crc_of_pairs(pts)))
                        && field(want, "n").as_i64() == Some(pts.len() as i64)
                }
                (Err(e), Some(w)) => w.as_str() == Some(e.as_str()),
                _ => false,
            };
            if !ok {
                wrong.push(format!(
                    "{}: {}'s points {:?}",
                    text(field(case, "name")),
                    curve.label,
                    got.map(|p| p.0.len())
                ));
            }
        }
    }
    c.check(
        "trace: Trace automatically 4 times on each form of the sample graph (clean, shrunk, JPEG, both, blurred, enlarged) finds 1.7.17's curves, colours and words, with its settings after, to the last bit, and each curve's points",
        wrong.is_empty() && list(part("auto")).len() == 8,
        &wrong,
    );
}

#[test]
fn grey_target_in_a_jpeg() {
    let mut c = checks();
    // (the sample as a JPEG of quality 50; its scales set as read on the clean picture: the same columns and rows)
    let rec = part("jpeg_grey");
    let clean = set_up("sample", &Value::Null);
    let (rgb, _) = form("jpeg-50");
    let mut tj = Tracer::new();
    tj.load(rgb, "Sample IEM (JPEG)", true);
    tj.cal = clean.cal;
    (tj.v.d1, tj.v.d2, tj.v.f1, tj.v.f2) =
        (clean.v.d1.clone(), clean.v.d2.clone(), clean.v.f1.clone(), clean.v.f2.clone());
    let cal: Vec<f64> = list(field(rec, "cal")).iter().map(number).collect();
    let mut wrong = Vec::new();
    if ![clean.cal.y1, clean.cal.y2, clean.cal.x1, clean.cal.x2].iter().zip(&cal).all(|(a, b)| same(*a, *b)) {
        wrong.push(format!("the clean sample's lines {:?}", clean.cal));
    }
    for (i, step) in list(field(rec, "steps")).iter().enumerate() {
        let said = tj.auto_trace();
        if field(step, "said").as_str() != Some(said.as_str()) {
            wrong.push(format!("step {}: {said}", i + 1));
        }
        wrong.extend(state_diff(&tj, field(step, "state")));
    }
    let grey = tj.curves.iter().position(|c| c.colour.is_some_and(|k| tracer::trace::chroma(k) < 45));
    let jerr = grey.and_then(|g| tj.points(&tj.curves[g].ys, None).ok()).map(|(pts, _)| worst(&pts, 2));
    c.check(
        "trace: the dashed grey target in a JPEG found by Auto trace and traced within 0.3 dB (it went along the coloured curves where they neared it)",
        jerr.is_some_and(|e| e < 0.3),
        &(jerr, tj.curves.iter().map(|c| c.colour).collect::<Vec<_>>()),
    );
    c.check(
        "trace: the JPEG of the sample graph traced 3 times as in 1.7.17, to the last bit",
        wrong.is_empty() && field(rec, "grey").as_i64() == grey.map(|g| g as i64),
        &wrong,
    );
}

#[test]
fn erase_beside_the_picture() {
    let mut c = checks();
    let mut t = three_curves().0.clone();
    let n = t.ys().map_or(0, |ys| ys.iter().filter(|y| y.is_finite()).count());
    // (a fault: a box left of the picture erased nearly the whole curve)
    let beside = t.erase(-50.0, 0.0, -10.0, t.height as f64);
    let after = t.ys().map_or(0, |ys| ys.iter().filter(|y| y.is_finite()).count());
    c.check("trace: Erase with a box beside the picture erases nothing", beside == 0 && after == n, &(beside, n));
}

#[test]
fn erase_undo_smooth_redo() {
    let mut c = checks();
    let mut t = three_curves().0.clone();
    let count = |t: &Tracer| t.ys().map_or(0, |ys| ys.iter().filter(|y| y.is_finite()).count());
    let n = count(&t);
    t.erase(0.0, 0.0, t.width as f64, t.height as f64);
    let erased = count(&t);
    t.undo();
    t.smooth();
    t.undo();
    t.redo();
    c.check(
        "trace: Erase, Undo, Smooth and Redo",
        erased == 0 && count(&t) == n && !t.undo_stack.is_empty(),
        &(n, erased),
    );
}

#[test]
fn each_curve_its_own_file() {
    let mut c = checks();
    let mut t = set_up("sample", &Value::Null);
    t.auto_trace();
    t.auto_trace();
    t.curves[0].label = "R".into();
    let same_name = t.outputs(false, None, "", None).err().unwrap_or_default();
    t.curves[0].label = "L".into();
    let outs = t.outputs(false, None, "", None).unwrap_or_default();
    let files: Vec<&str> = outs.iter().map(|o| o.file.as_str()).collect();
    let lines = outs.first().map_or(0, |o| o.text.lines().count());
    c.check(
        "trace: each curve its own file (“Sample IEM L.txt”, “… R.txt”, 48 points per octave); two named alike refused",
        files == ["Sample IEM L.txt", "Sample IEM R.txt"]
            && same_name.contains("Duplicate curve name \u{201c}R\u{201d}")
            && outs[0].text.starts_with("* Traced from Sample IEM")
            && 470 < lines
            && lines < 480,
        &(files, same_name, lines),
    );
}

#[test]
fn raised_color_tolerance_is_the_default() {
    let mut c = checks();
    // (a trace that stops early is tried again with more colour tolerance: that value is then the default one, so the
    // box set to another value and back says default again, 2026-12-06. The blurred sample graph's first curve stops
    // early at its own tolerance; Dashed or dotted line is the user's, so the only second try is the one with more
    // colour tolerance)
    let mut t = set_up("blurred", &Value::Null);
    t.v.dashed = true;
    t.ta.manual.insert(Setting::Dashed);
    let first = t.v.tol;
    let said = t.auto_trace();
    let raised = t.v.tol;
    t.v.tol = raised + 5;
    t.mark_your_value(Setting::Tol);
    let changed = t.is_your_value(Setting::Tol);
    t.v.tol = raised;
    t.mark_your_value(Setting::Tol);
    c.check(
        "trace: the colour tolerance that a second try raised is the default value: changed, it is yours; set back to the raised value, it is default again",
        said.contains("(higher color tolerance)")
            && raised > first
            && changed
            && !t.is_your_value(Setting::Tol)
            && t.ta.auto.tol == Some(raised),
        &(said, first, raised, changed, &t.ta.manual, t.ta.auto),
    );
}

#[test]
fn clicks_as_in_1_7_17() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("clicks")) {
        wrong.extend(replay(case).0);
    }
    c.check(
        "trace: clicks on the curves, in a dash's gap, beside them, outside the plot, on a grid line and on the title follow and say as in 1.7.17, to the last bit: with the automatic settings on (a trace that stops early tried again as dashed, then with more colour tolerance), off, and with the user's own values; with Trace automatically's hue; each curve in turn, a grey target among traced curves",
        wrong.is_empty() && list(part("clicks")).len() >= 40,
        &wrong,
    );
}

#[test]
fn tools_in_a_row_as_in_1_7_17() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("edits")) {
        wrong.extend(replay(case).0);
    }
    c.check(
        "curves: Add a curve (the first free name), select, rename, remove (the last one emptied), Undo and Redo of all curves (80 steps kept), Smooth, Draw, Erase and Clear, Trace automatically at 6 curves, and a change of the automatic read's target line, as in 1.7.17, to the last bit",
        wrong.is_empty() && list(part("edits")).len() == 6,
        &wrong,
    );
}

#[test]
fn follow_and_pick_as_in_1_7_17() {
    let mut c = checks();
    let mut wrong = Vec::new();
    let mut tracers: Vec<(String, Tracer)> = Vec::new();
    for case in list(part("follows")) {
        let name = text(field(case, "form"));
        if !tracers.iter().any(|(n, _)| n == name) {
            tracers.push((name.to_owned(), set_up(name, &Value::Null)));
        }
        let t = &mut tracers.iter_mut().find(|(n, _)| n == name).expect("set up").1;
        let colour = |v: &Value| -> Option<[u8; 3]> {
            v.as_list().map(|l| [0, 1, 2].map(|i| l[i].as_i64().unwrap_or(-1) as u8))
        };
        match text(field(case, "kind")) {
            "pick" => {
                let (x, y) = (field(case, "x").as_i64().unwrap_or(0), field(case, "y").as_i64().unwrap_or(0));
                let got = t.pick_colour(x, y, field(case, "hue").as_i64());
                if got != colour(field(case, "colour")) {
                    wrong.push(format!("pick at {x}, {y} ({name}): {got:?}"));
                }
            }
            _ => {
                let x = field(case, "x").as_i64().unwrap_or(0);
                let k = colour(field(case, "colour")).expect("a colour");
                let tol = (!field(case, "tol").is_null()).then(|| number(field(case, "tol")));
                let tint = field(case, "tint").as_i64().unwrap_or(0);
                let got = t.follow(x, number(field(case, "y")), k, field(case, "dashed").as_bool(), tol, tint);
                let want = field(case, "got");
                let ok = match (&got, want.is_null()) {
                    (None, true) => true,
                    (Some(g), false) => {
                        let pairs: Vec<(f64, f64)> = g.iter().map(|(&x, &y)| (x as f64, y)).collect();
                        field(want, "n").as_i64() == Some(g.len() as i64)
                            && field(want, "first").as_i64() == g.keys().next().copied()
                            && field(want, "last").as_i64() == g.keys().last().copied()
                            && field(want, "crc").as_i64() == Some(i64::from(crc_of_pairs(&pairs)))
                    }
                    _ => false,
                };
                if !ok {
                    wrong.push(format!(
                        "follow at {x} ({name}) of {k:?}, tolerance {tol:?}, tint {tint}: {:?}",
                        got.map(|g| (g.len(), g.keys().next().copied(), g.keys().last().copied()))
                    ));
                }
            }
        }
    }
    c.check(
        "trace: follow() from fixed places (dashed or not, tolerances with a fraction, tints) and pick_colour (with and without a hue) give 1.7.17's results, to the last bit",
        wrong.is_empty() && list(part("follows")).len() >= 100,
        &wrong,
    );
}

#[test]
fn hue_bins() {
    let mut c = checks();
    let wrong: Vec<_> = list(part("hues"))
        .iter()
        .map(list)
        .filter(|v| {
            let k = [0, 1, 2].map(|i| v[i].as_i64().unwrap_or(-1) as u8);
            Some(hue_bin(k)) != v[3].as_i64() || Some(hue_bin(k)) != v[4].as_i64()
        })
        .map(|v| v.iter().filter_map(Value::as_i64).collect::<Vec<_>>())
        .collect();
    c.check(
        "trace: each colour's hue bin (12 of 30°) is 1.7.17's hue_bin and hue_bins'",
        wrong.is_empty() && list(part("hues")).len() > 300,
        &wrong,
    );
}

#[test]
fn colour_matches_kept_per_picture() {
    let mut c = checks();
    let mut t = set_up("shrunk-60", &Value::Null);
    let at_first = t.cache.get::<Matches>().len();
    t.auto_trace();
    let traced = t.cache.get::<Matches>().len();
    let mut copy = t.clone();
    let copied = copy.cache.get::<Matches>().len();
    t.detect();
    let detected = t.cache.get::<Matches>().len();
    t.auto_trace();
    let other = set_up("shrunk-75", &Value::Null);
    t.take(other);
    let taken = t.cache.get::<Matches>().len();
    t.auto_trace();
    let (rgb, jpeg) = form("blurred");
    t.load(rgb, "Another", jpeg);
    let loaded = t.cache.get::<Matches>().len();
    c.check(
        "trace: the colour matches are kept in the tracer's cache, and emptied with each new picture, Find axes again and a picture taken; a copy starts with none",
        at_first == 0 && traced > 0 && copied == 0 && detected == 0 && taken == 0 && loaded == 0,
        &(at_first, traced, copied, detected, taken, loaded),
    );
}

#[test]
fn a_colour_tolerance_past_the_boxes_choices() {
    let mut c = checks();
    let picture = set_up("sample", &Value::Null);
    let seed = picture.clone().auto_seed(None).expect("a curve to click");
    // (a tolerance whose square is past every colour's distance, 3 x 255²: every pixel matches, whatever its size.
    // 3,037,000,500 is the first whose square a 64-bit whole number can't hold)
    let click = |tol: i64| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut t = picture.clone();
            t.v.tol = tol;
            let said = t.trace_at(seed.x as f64, seed.y, seed.hue);
            let ys: Vec<u64> = t.curves[t.cur].ys.iter().map(|y| y.to_bits()).collect();
            (said, ys, t.v.tol == tol)
        }))
        .ok()
    };
    let within = click(1_000_000);
    let past: Vec<(i64, bool)> =
        [3_037_000_500, 3_100_000_000, i64::MAX].into_iter().map(|tol| (tol, click(tol) == within)).collect();
    c.check(
        "trace: a click with a colour tolerance past 3e9 (its square past what a whole number holds) matches every \
         pixel, as one of 1,000,000 does, and never stops the tracer",
        within.is_some() && past.iter().all(|(_, same)| *same),
        &(past, within.map(|w| w.0)),
    );
}

#[test]
fn trace_with_no_picture_or_curve() {
    let mut c = checks();
    let mut t = Tracer::new();
    let none = (t.trace_at(10.0, 10.0, None), t.auto_trace(), t.pick_colour(1, 1, None), t.auto_seed(None));
    let mut u = set_up("sample", &Value::Null);
    u.curves.clear();
    let no_curve = u.trace_at(400.0, 300.0, None);
    u.draw_segment(1.0, 2.0, 30.0, 40.0);
    let erased = u.erase(0.0, 0.0, 100.0, 100.0);
    u.smooth();
    let cleared = u.clear();
    c.check(
        "trace: with no picture, or a picture with no curve, a click, Trace automatically and the tools do nothing and never stop the tracer",
        none == ("Click a curve in the graph".to_owned(), String::new(), None, None)
            && no_curve == "Click a curve in the graph"
            && erased == 0
            && cleared.is_empty()
            && u.curves.is_empty(),
        &(none, no_curve),
    );
}

#[test]
fn no_curve_on_the_picture() {
    let mut c = checks();
    let mut t = Tracer::new();
    t.load(common::filled(400, 300, 255), "White", false);
    let said = t.auto_trace();
    c.check(
        "trace: Trace automatically on a picture with no curve says \"No curve detected automatically. Click a curve to trace it manually.\"",
        said == "No curve detected automatically. Click a curve to trace it manually." && !t.curves[0].has_data(),
        &said,
    );
}

#[test]
fn curve_rows_and_names() {
    let mut c = checks();
    let mut t = set_up("shrunk-60", &Value::Null);
    let empty = t.curves[0].count_words();
    let note_one = t.curves_note();
    t.auto_trace();
    let one = (t.curves[0].count_words(), t.curves_note());
    t.auto_trace();
    let two = t.curves_note();
    t.curves[1].target = true;
    let marked = t.curves_note();
    t.rename_curve(0, "A long name of the curve");
    let long = t.curves[0].label.clone();
    t.rename_curve(1, "T");
    let renamed = (t.curves[1].label.clone(), t.curves[1].target);
    let missing = (t.rename_curve(9, "X"), t.select_curve(9), t.cur);
    c.check(
        "curves: a curve's row says \"<n> px\" or \"empty\"; 2 Trace's note \"Saved as one measurement: one file per curve, named after each curve (e.g. L, R)\" shows with more than one measurement curve with points (not the automatic read's target line); a name keeps 12 characters, white space around it left out; a renamed target line is a measurement curve; no such curve changes nothing",
        empty == "empty"
            && note_one.is_empty()
            && one.0 == format!("{} px", t.curves[0].traced())
            && one.1.is_empty()
            && two == "Saved as one measurement: one file per curve, named after each curve (e.g. L, R)"
            && marked.is_empty()
            && long == "A long name"
            && renamed == ("T".to_owned(), false)
            && missing == (false, false, 1),
        &(empty, one, two, marked, long, renamed, missing),
    );
}

#[test]
fn small_pictures_and_odd_frames_never_stop_the_tracer() {
    let mut c = checks();
    let stripes = {
        let data: Vec<u8> =
            (0..30).flat_map(|y| (0..40).flat_map(move |x| [if (x + y) % 3 == 0 { 20u8 } else { 240 }; 3])).collect();
        std::sync::Arc::new(tracer::Rgb::new(40, 30, data))
    };
    let pictures = [
        ("one pixel", common::filled(1, 1, 7)),
        ("a row", common::filled(50, 1, 200)),
        ("a column", common::filled(1, 50, 30)),
        ("two colours", stripes),
        ("the sample graph", form("sample").0),
    ];
    let mut stopped = Vec::new();
    for (name, rgb) in pictures {
        for frame in [None, Some((-20, 5000, -10, 3000)), Some((30, 10, 5, 2)), Some((5000, 6000, 3000, 4000))] {
            let rgb = rgb.clone();
            let ran = std::panic::catch_unwind(move || {
                let mut t = Tracer::new();
                t.load(rgb, "Odd", false);
                (t.v.d1, t.v.d2) = ("90".into(), "40".into());
                if let (Some((x0, x1, y0, y1)), Some(f)) = (frame, t.frame.as_mut()) {
                    (f.x0, f.x1, f.y0, f.y1) = (x0, x1, y0, y1);
                }
                for (x, y) in [(0.0, 0.0), (-5.0, 3.0), (400.0, 300.0), (1e9, -1e9), (f64::NAN, 2.0)] {
                    t.trace_at(x, y, None);
                    t.trace_at(x, y, Some(3));
                }
                t.auto_trace();
                t.auto_trace();
                t.follow(-3, 1.0, [200, 0, 0], Some(true), Some(33.3), 10);
                t.add_curve();
                t.draw_segment(-10.0, 1.0, 1e6, 2.0);
                t.erase(-1e9, -1e9, 1e9, 1e9);
                t.smooth();
                t.undo();
                let _ = t.outputs(false, None, "", None);
            });
            if ran.is_err() {
                stopped.push(format!("{name}, frame {frame:?}"));
            }
        }
    }
    c.check(
        "trace: on small and hostile pictures (1 pixel, a row, a column, stripes), and with a frame partly or wholly beside the picture, clicks, Trace automatically, the tools and a save never stop the tracer",
        stopped.is_empty(),
        &stopped,
    );
}

#[test]
fn auto_trace_takes_no_short_piece_for_a_curve() {
    let mut c = checks();
    // (one curve, its title and a watermark: a second Trace automatically gave 55 px of the letters as a dashed line)
    let mut t = Tracer::new();
    t.load(common::png("auto/w1300-light-labels.png"), "One curve", false);
    let said = [t.auto_trace(), t.auto_trace()];
    let traced: Vec<usize> = t.curves.iter().map(|c| c.ys.iter().filter(|y| y.is_finite()).count()).collect();
    c.check(
        "trace: with the graph's one curve traced, Trace automatically again says that there is no other curve, and adds \
         none for the letters of a watermark",
        said[0].starts_with("Traced 1200 px") && said[1] == NO_OTHER_CURVE && traced == [1200],
        &(&said, &traced),
    );
}
