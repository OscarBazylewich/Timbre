//! The Tracer's axes and values against python-final (fixtures\core.json and the sample graph's forms, recorded by
//! rust\tools\record_tracer_fixtures.py): each form of the sample graph loaded as 1.7.17 loads it, the frequency axis
//! of recorded line lists, the calibration, lines moved and snapped, small and hostile pictures, the default values
//! and their marks; and the checks of tests\tracer\test_trace_core.py and test_trace_load.py that are the tracer's
//! workings (their names kept character for character).

mod common;

use std::sync::Arc;

use base::pyjson::Value;
use common::*;
use testkit::checks;
use tracer::core_axes::{
    CalLine, GridLine, Piecewise, Scale, fmt_db, fmt_hz, freq_values, js_round, nice_log, np_sum, round_3_digits,
    sentences, sequence_axis, uniform_axis,
};
use tracer::{Arrow, Marks, Rgb, Setting, Snapshot, Tracer, Typed, ValueBox};

fn axis(v: &Value) -> Option<Vec<Option<f64>>> {
    v.as_list().map(|l| l.iter().map(maybe).collect())
}

fn same_axis(a: &Option<Vec<Option<f64>>>, b: &Option<Vec<Option<f64>>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_maybe(*x, *y)),
        (None, None) => true,
        _ => false,
    }
}

/// A loaded Tracer of a recorded form of the sample graph.
fn loaded(form: &Value) -> Tracer {
    let mut t = Tracer::new();
    t.load(png(text(field(form, "file"))), "Sample IEM", field(form, "jpeg").as_bool() == Some(true));
    t
}

#[test]
fn ten_gridlines_before_first_decade() {
    let mut c = checks();
    let xs = [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 400.0, 410.0, 420.0];
    let vals = std::panic::catch_unwind(|| freq_values(&xs));
    c.check(
        "review: the tracer reads an axis with ten gridlines before its first decade line (it crashed)",
        matches!(vals, Ok(Some(_))),
        &vals.as_ref().map(|v| v.is_some()).map_err(|_| "it stopped"),
    );
}

#[test]
fn hz_far_from_two_close_blue_lines() {
    let mut c = checks();
    // (a plain white 400 x 300 picture, as pasted on Make an EQ, which the tracer opens as "Traced graph")
    let mut t = Tracer::new();
    t.load(filled(400, 300, 255), "Traced graph", false);
    assert!(t.has_image(), "the white picture didn't load");
    (t.v.f1, t.v.f2, t.v.d1, t.v.d2) = ("1000".into(), "1001".into(), "90".into(), "40".into());
    (t.cal.x1, t.cal.x2) = (200.0, 203.0);
    let far = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.calib().map(|k| k.hz_at(0.0))));
    c.check(
        "review: the tracer's Hz far from two close blue lines is huge, not an error",
        matches!(far, Ok(Some(f)) if f > 0.0 && !f.is_nan()),
        &far.map_err(|_| "it stopped"),
    );
}

#[test]
fn gridlines_found() {
    let mut c = checks();
    let t = loaded(&list(part("pictures"))[0]);
    let first: Vec<f64> = t.grid_x.iter().take(3).map(|g| g.v).collect();
    c.check(
        "trace: the gridlines and their frequencies found (20 Hz to 20 kHz, 28 lines), the frame, the clean colours",
        first == [20.0, 30.0, 40.0]
            && t.grid_x.len() == 28
            && t.v.f2 == "20000"
            && t.bg == [255, 255, 255]
            && t.v.tol == 45,
        &(&t.v, t.frame),
    );
}

#[test]
fn every_form_loaded_as_in_1_7_17() {
    let mut c = checks();
    for form in list(part("pictures")) {
        let name = text(field(form, "name"));
        let mut t = Tracer::new();
        let note = t.load(png(text(field(form, "file"))), "Sample IEM", field(form, "jpeg").as_bool() == Some(true));
        let mut wrong = state_diff(&t, field(form, "loaded"));
        if note != text(field(form, "note")) {
            wrong.push(format!("note: {note}"));
        }
        c.check(
            &format!("axes: the sample graph ({name}) loads as in 1.7.17: background, grid lines, frame, red and blue lines, frequencies, note, colour noise, default values"),
            wrong.is_empty(),
            &wrong,
        );
        // (the dB values typed: the calibration and the defaults with all 4 values)
        let mut typed = loaded(form);
        (typed.v.d1, typed.v.d2) = ("90".into(), "40".into());
        typed.typed.d = true;
        typed.fit_settings();
        let mut wrong = state_diff(&typed, field(form, "typed"));
        wrong.extend(calib_diff(&typed, field(form, "typed_calib")));
        c.check(
            &format!("axes: the sample graph ({name}) with its dB values typed: 1.7.17's calibration (Hz, column and dB at fixed places), points per octave and range to save"),
            wrong.is_empty(),
            &wrong,
        );
    }
}

#[test]
fn frequency_axis_of_recorded_lines() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("axes")) {
        let xs = numbers(field(case, "xs"));
        let got = (sequence_axis(&xs), uniform_axis(&xs), freq_values(&xs));
        let want = (axis(field(case, "sequence")), axis(field(case, "uniform")), axis(field(case, "freq")));
        if !field(case, "error").is_null()
            || !same_axis(&got.0, &want.0)
            || !same_axis(&got.1, &want.1)
            || !same_axis(&got.2, &want.2)
        {
            wrong.push((xs, got, field(case, "error").as_str()));
        }
    }
    c.check(
        "axes: every recorded list of grid lines gets 1.7.17's frequencies (sequence_axis for 2, 3 … 9 a decade, uniform_axis for even axes, freq_values' power of ten), to the last bit",
        wrong.is_empty() && list(part("axes")).len() >= 60,
        &wrong,
    );
    let mut wrong = Vec::new();
    for case in list(part("nice_log")) {
        let case = list(case);
        let got = nice_log(number(&case[0]), number(&case[1]));
        if !same_maybe(got, maybe(&case[2])) {
            wrong.push((number(&case[0]), got));
        }
    }
    c.check("axes: nice_log rounds to a grid line's value as 1.7.17 does", wrong.is_empty(), &wrong);
    let constants = field(field(part("numbers"), "constants"), "LOG_DIGITS");
    let logs: Vec<f64> = (1..=10).map(|i| f64::from(i).log10()).collect();
    let nice: Vec<f64> = [1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0].map(f64::log10).to_vec();
    c.check(
        "axes: the logarithms of 1 to 10 are NumPy's and Python's to the last bit (the axis's tables)",
        numbers(constants).iter().zip(&logs).all(|(a, b)| same(*a, *b))
            && numbers(field(field(part("numbers"), "constants"), "NICE")).iter().zip(&nice).all(|(a, b)| same(*a, *b)),
        &logs,
    );
}

#[test]
fn piecewise_calibration() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("piecewise")) {
        let anchors: Vec<GridLine> = list(field(case, "anchors"))
            .iter()
            .map(|a| GridLine { p: number(&list(a)[0]), v: number(&list(a)[1]) })
            .collect();
        let scale = if field(case, "log").as_bool() == Some(true) { Scale::Log } else { Scale::Lin };
        let pw = Piecewise::make(&anchors, scale);
        if pw.is_some() != (field(case, "made").as_bool() == Some(true)) {
            wrong.push(format!("{anchors:?}: made {}", pw.is_some()));
            continue;
        }
        let Some(pw) = pw else { continue };
        for (key, f) in [("val", Piecewise::val as fn(&Piecewise, f64) -> f64), ("pos", Piecewise::pos)] {
            for at in list(field(case, key)) {
                let (x, want) = (number(&list(at)[0]), maybe(&list(at)[1]));
                // (None: Python stopped at a division by 0 on a flat piece, which calib never makes)
                if let Some(want) = want
                    && !same(f(&pw, x), want)
                {
                    wrong.push(format!("{key}({x}) = {} (1.7.17 {want})", f(&pw, x)));
                }
            }
        }
    }
    c.check(
        "calibration: Piecewise is made, or refused, and gives values and places as 1.7.17's, to the last bit (log for Hz, linear for dB)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn numbers_in_words() {
    let mut c = checks();
    let n = part("numbers");
    let bad = |key: &str, f: &dyn Fn(f64) -> f64| -> Vec<(f64, f64)> {
        list(field(n, key))
            .iter()
            .map(|p| (number(&list(p)[0]), number(&list(p)[1])))
            .filter(|(x, want)| !same(f(*x), *want))
            .collect()
    };
    let (js, three) = (bad("js_round", &js_round), bad("round_3", &round_3_digits));
    c.check(
        "numbers: JavaScript's rounding kept: floor(v + 0.5) at every half, toPrecision(3) with a half to the even digit",
        js.is_empty() && three.is_empty(),
        &(js, three),
    );
    let words = |key: &str, f: &dyn Fn(f64) -> String| -> Vec<(f64, String)> {
        list(field(n, key))
            .iter()
            .map(|p| (number(&list(p)[0]), text(&list(p)[1]).to_owned()))
            .filter(|(x, want)| f(*x) != *want)
            .collect()
    };
    let (hz, db) = (words("fmt_hz", &fmt_hz), words("fmt_db", &fmt_db));
    let parts: Vec<_> = list(field(n, "sentences"))
        .iter()
        .filter(|p| {
            let ps: Vec<&str> = list(&list(p)[0]).iter().map(text).collect();
            sentences(&ps) != text(&list(p)[1])
        })
        .collect();
    c.check(
        "numbers: frequencies and dB in 1.7.17's words (\"20 Hz\", \"1.5 kHz\", \"+5\"), and messages joined as its sentences",
        hz.is_empty() && db.is_empty() && parts.is_empty(),
        &(hz, db, parts.len()),
    );
    let mut wrong = Vec::new();
    for case in list(part("sums")) {
        let k = field(case, "n").as_i64().unwrap_or(0) as usize;
        // (the recorder's numbers: ((i * 7919 + 13) % 1009) / 7 times 1, 1e-8 or 1e8 in turn)
        let a: Vec<f64> = (0..k).map(|i| ((i * 7919 + 13) % 1009) as f64 / 7.0 * [1.0, 1e-8, 1e8][i % 3]).collect();
        let (sum, mean) = (np_sum(&a), np_sum(&a) / k as f64);
        if !same(sum, number(field(case, "sum"))) || (k > 0 && !same(mean, number(field(case, "mean")))) {
            wrong.push((k, sum, number(field(case, "sum"))));
        }
    }
    c.check(
        "numbers: NumPy's sums and means of float64 numbers (pairwise, in blocks of 128), to the last bit",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn small_and_hostile_pictures() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("hostile")) {
        let name = text(field(case, "name"));
        let (h, w) = (field(case, "h").as_i64().unwrap_or(0) as usize, field(case, "w").as_i64().unwrap_or(0) as usize);
        let rgb = match name {
            "one pixel" => Rgb::filled(w, h, [7; 3]),
            "a row" => Rgb::filled(w, h, [200; 3]),
            "a column" => Rgb::filled(w, h, [30; 3]),
            "white" => Rgb::filled(w, h, [255; 3]),
            "none" => Rgb::filled(0, 0, [0; 3]),
            "two colours" => {
                let data = (0..h)
                    .flat_map(|y| (0..w).flat_map(move |x| [if (x + y) % 3 == 0 { 20u8 } else { 240 }; 3]))
                    .collect();
                Rgb::new(w, h, data)
            }
            _ => {
                let hex = text(field(case, "pixels"));
                let data =
                    (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap_or(0)).collect();
                Rgb::new(w, h, data)
            }
        };
        let loaded = std::panic::catch_unwind(move || {
            let mut t = Tracer::new();
            let note = t.load(Arc::new(rgb), &format!("  {name}\u{202e}  "), false);
            (t, note)
        });
        match loaded {
            Err(_) => wrong.push(format!("{name}: stopped")),
            Ok((t, note)) => {
                let mut d = state_diff(&t, field(case, "state"));
                if note != text(field(case, "note")) {
                    d.push(format!("note {note}"));
                }
                if !d.is_empty() {
                    wrong.push(format!("{name}: {d:?}"));
                }
            }
        }
    }
    c.check(
        "axes: small and hostile pictures (1 pixel, a row, a column, all white, none, noise, two colours) load as in 1.7.17, and never stop the tracer",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn lines_moved_and_snapped() {
    let mut c = checks();
    let sample = png("sample-sample.png");
    let mut wrong = Vec::new();
    for case in list(part("moves")) {
        let key = match text(field(case, "key")) {
            "x1" => CalLine::X1,
            "x2" => CalLine::X2,
            "y1" => CalLine::Y1,
            _ => CalLine::Y2,
        };
        let mut t = Tracer::new();
        t.load(sample.clone(), "Sample IEM", false);
        (t.v.d1, t.v.d2) = ("90".into(), "40".into());
        t.v.snap = field(case, "snap").as_bool() == Some(true);
        t.v.every = field(case, "every").as_bool() == Some(true);
        t.move_line(key, number(field(case, "value")), number(field(case, "scale")));
        t.fit_settings();
        let mut d = state_diff(&t, field(case, "state"));
        d.extend(calib_diff(&t, field(case, "calib")));
        if !d.is_empty() {
            wrong.push(format!("{key:?} to {}: {d:?}", number(field(case, "value"))));
        }
    }
    c.check(
        "axes: a red or blue line dragged snaps onto a grid line within 8 screen pixels (with Align with grid lines), stays on the picture, and a blue one on a grid line of known frequency takes its value (with Follow all grid lines), as in 1.7.17",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn arrow_keys_move_the_selected_line() {
    let mut c = checks();
    let mut base = Tracer::new();
    base.load(png("sample-sample.png"), "Sample IEM", false);
    (base.v.d1, base.v.d2) = ("90".into(), "40".into());
    let mut wrong = Vec::new();
    for case in list(part("arrows")) {
        let line = match text(field(case, "line")) {
            "x1" => CalLine::X1,
            "x2" => CalLine::X2,
            "y1" => CalLine::Y1,
            _ => CalLine::Y2,
        };
        let mut t = base.clone();
        t.v.snap = field(case, "snap").as_bool() == Some(true);
        t.v.every = field(case, "every").as_bool() == Some(true);
        t.fit_settings();
        let zoom = number(field(case, "zoom"));
        let mut keys = Vec::new();
        let mut shown = Vec::new();
        for key in list(field(case, "keys")) {
            let (name, shift) = (text(&list(key)[0]), list(key)[1].as_bool() == Some(true));
            let arrow = match name {
                "up" => Arrow::Up,
                "down" => Arrow::Down,
                "left" => Arrow::Left,
                _ => Arrow::Right,
            };
            keys.push(format!("{name}{}", if shift { " with Shift" } else { "" }));
            shown.push(t.arrow_key(line, arrow, shift, zoom));
        }
        // (1.7.17 showed 1 Axes for each key that moved the line)
        let tabs: Vec<bool> =
            list(field(case, "tabs")).iter().map(|k| list(k).iter().any(|tab| tab.as_i64() == Some(0))).collect();
        let mut d = state_diff(&t, field(case, "state"));
        d.extend(calib_diff(&t, field(case, "calib")));
        if shown != tabs {
            d.push(format!("1 Axes shown {shown:?}, 1.7.17 {tabs:?}"));
        }
        if !d.is_empty() {
            wrong.push(format!("{line:?} at zoom {zoom}, {keys:?}: {d:?}"));
        }
    }
    c.check(
        "axes: the arrow keys move the selected line as in 1.7.17: Up and Down a red line, Left and Right a blue one, by 1 screen pixel (Shift: 10) when zoomed in, 1 picture pixel when not, with no snap onto a grid line, not kept on the picture, taking no grid line's frequency; the line is the user's, the default values follow it; another arrow does nothing",
        wrong.is_empty() && list(part("arrows")).len() >= 13,
        &wrong,
    );
    // (the blue line on the 20 Hz grid line: a drag to 97 snaps back onto it, the arrow key leaves it at 97; with no
    // picture nothing moves)
    let (mut dragged, mut stepped) = (base.clone(), base.clone());
    dragged.move_line(CalLine::X1, 97.0, 1.0);
    let moved = stepped.arrow_key(CalLine::X1, Arrow::Right, false, 1.0);
    let mut empty = Tracer::new();
    let nothing = !empty.arrow_key(CalLine::X1, Arrow::Right, false, 1.0) && empty.cal.x1 == 0.0 && !empty.moved.f;
    c.check(
        "axes: a blue line on a grid line moves 1 pixel with an arrow key, where a drag there snaps back onto the grid line; with no picture an arrow key moves nothing",
        moved && (dragged.cal.x1, stepped.cal.x1) == (96.0, 97.0) && nothing,
        &(dragged.cal.x1, stepped.cal.x1, nothing),
    );
}

#[test]
fn values_and_their_marks() {
    let mut c = checks();
    let sample = png("sample-sample.png");
    let steps = list(field(part("values"), "steps"));
    let mut t = Tracer::new();
    let mut wrong = Vec::new();
    let mut step = |t: &Tracer, i: usize| {
        let d = state_diff(t, field(&steps[i], "state"));
        if !d.is_empty() {
            wrong.push(format!("{}: {d:?}", text(field(&steps[i], "step"))));
        }
    };
    t.load(sample.clone(), "Sample IEM", false);
    (t.v.d1, t.v.d2) = ("90".into(), "40".into());
    t.fit_settings();
    step(&t, 0);
    t.v.tol = 70;
    t.mark_your_value(Setting::Tol);
    step(&t, 1);
    let px = t.px.clone().expect("the picture");
    t.load(px, "Again", false);
    (t.v.d1, t.v.d2) = ("90".into(), "40".into());
    t.fit_settings();
    step(&t, 2);
    t.v.tol = 70;
    t.mark_your_value(Setting::Tol);
    t.fit_settings();
    step(&t, 3);
    t.make_auto(Some(Setting::Tol));
    step(&t, 4);
    t.v.fmin = " 30 ".into();
    t.mark_your_value(Setting::Fmin);
    step(&t, 5);
    t.v.fmin = "20".into();
    t.mark_your_value(Setting::Fmin);
    step(&t, 6);
    t.v.fmax = "20000.0".into();
    t.mark_your_value(Setting::Fmax);
    step(&t, 7);
    t.v.dashed = true;
    t.mark_your_value(Setting::Dashed);
    t.v.ppo = 24;
    t.mark_your_value(Setting::Ppo);
    step(&t, 8);
    t.make_auto(None);
    step(&t, 9);
    (t.v.f1, t.v.f2) = ("1000".into(), "1001".into());
    (t.cal.x1, t.cal.x2) = (200.0, 203.0);
    t.fit_settings();
    step(&t, 10);
    t.ta.enabled = false;
    t.v.tol = 99;
    t.mark_your_value(Setting::Tol);
    t.load(sample.clone(), "off", false);
    step(&t, 11);
    c.check(
        "values: the default values and their marks as in 1.7.17: a value set is the user's, kept by the automatic settings, default again when set back to the default's text or handed back (one or all); a new picture brings its own defaults",
        wrong.is_empty() && steps.len() == 12,
        &wrong,
    );
}

#[test]
fn value_you_set_is_yours() {
    let mut c = checks();
    let mut t = Tracer::new();
    t.load(png("sample-sample.png"), "Sample IEM", false);
    t.v.d1 = "90".into();
    t.v.tol = 70;
    t.mark_your_value(Setting::Tol);
    let px = t.px.clone().expect("the picture");
    t.load(px, "Again", false); // (another picture: its own automatic values again)
    t.fit_settings();
    t.v.tol = 70;
    t.mark_your_value(Setting::Tol);
    t.fit_settings();
    let kept_tol = t.v.tol;
    t.make_auto(Some(Setting::Tol));
    c.check(
        "trace: a value you set is yours (kept by the automatic settings) until handed back",
        kept_tol == 70 && t.v.tol == 45 && !t.is_your_value(Setting::Tol),
        &(kept_tol, t.v.tol),
    );
}

fn white() -> Tracer {
    let mut t = Tracer::new();
    t.load(filled(400, 300, 255), "Traced graph", false);
    assert!(t.has_image(), "the white picture didn't load");
    t
}

#[test]
fn default_values_are_of_the_picture_taken() {
    let mut c = checks();
    // (a value set back to its default is default again, 2026-12-06: the defaults are the picture's, so they go with
    // a picture that the tracer takes; the tracer kept the ones of the picture before)
    let mut t = white();
    (t.v.f1, t.v.f2, t.v.d1, t.v.d2) = ("20".into(), "20000".into(), "90".into(), "40".into());
    (t.cal.x1, t.cal.x2, t.cal.y1, t.cal.y2) = (10.0, 390.0, 10.0, 290.0);
    t.fit_settings();
    let before = t.ta.auto;
    let other = white(); // (no axis values: no default for the points per octave or the range to save)
    t.take(other);
    let after = t.ta.auto;
    t.v.fmax = before.fmax.map(|f| f.to_string()).unwrap_or_default();
    t.mark_your_value(Setting::Fmax);
    c.check(
        "trace: a picture taken from another tracer brings its own default values: the range to save of the picture before is no default of a picture with no axis values",
        before.ppo.is_some() && before.fmin.is_some() && before.fmax.is_some()
            && after.tol.is_some() && after.ppo.is_none() && after.fmin.is_none() && after.fmax.is_none()
            && t.is_your_value(Setting::Fmax),
        &(before, after, &t.ta.manual),
    );
    // (the same steps as recorded, the whole state compared)
    let take = field(part("values"), "take");
    let mut a = Tracer::new();
    a.load(filled(400, 300, 255), "Traced graph", false);
    (a.v.f1, a.v.f2, a.v.d1, a.v.d2) = ("20".into(), "20000".into(), "90".into(), "40".into());
    (a.cal.x1, a.cal.x2, a.cal.y1, a.cal.y2) = (10.0, 390.0, 10.0, 290.0);
    a.fit_settings();
    let mut wrong = state_diff(&a, field(take, "before"));
    let mut b = Tracer::new();
    b.load(filled(400, 300, 255), "Traced graph", false);
    b.v.tol = 77;
    b.mark_your_value(Setting::Tol);
    wrong.extend(state_diff(&b, field(take, "taken")));
    let fmax_before = a.ta.auto.fmax;
    (a.v.snap, a.v.ppo) = (false, 12);
    a.take(b);
    wrong.extend(state_diff(&a, field(take, "after")));
    // (the range to save of the picture before, typed: Python's str() of it, "None" when it had none)
    a.v.fmax = fmax_before.map_or_else(|| "None".to_owned(), |f| f.to_string());
    a.mark_your_value(Setting::Fmax);
    c.check(
        "values: take() of another tracer's picture copies what describes it, keeps the user's selections (snap, points per octave, tolerance) and sets Undo, the marks and the typed values back, as in 1.7.17",
        wrong.is_empty() && a.is_your_value(Setting::Fmax) == (field(take, "fmax_yours").as_bool() == Some(true)),
        &wrong,
    );
}

#[test]
fn loaded_in_a_thread_as_on_the_windows_thread() {
    let mut c = checks();
    let (picture, name) = (png("sample-shrunk-75.png"), "Large graph");
    // (test_trace_load's check: the window's tracer with no picture, the user's two settings set, takes the picture
    // loaded off the window's thread (prepared, then take); the reference is a new tracer with the same settings that
    // loaded it. Remove image keeps the last picture's Color tolerance in its box: so no picture before here, as
    // there. Their own counts of label reads differ, as the window's grows with each picture)
    let off_the_thread = |enabled: bool, every: bool| -> Vec<&'static str> {
        let mut w = Tracer::new();
        (w.ta.enabled, w.v.every) = (enabled, every);
        let p = w.prepared(picture.clone(), name, false);
        w.take(p);
        let mut r = Tracer::new();
        (r.ta.enabled, r.v.every) = (enabled, every);
        r.load(picture.clone(), name, false);
        tracer_diff(&w, &r).into_iter().filter(|part| *part != "label_token").collect()
    };
    let wrong = off_the_thread(false, false);
    c.check(
        "tracer: a picture loaded in a thread gives the same tracer as Tracer.load on the window's thread, with the user's settings (Follow all grid lines off, the automatic settings off)",
        wrong.is_empty(),
        &wrong,
    );
    // (the other settings; and a tracer that holds the user's work on the picture before, compared with Tracer.load
    // on the same tracer, its count of label reads too)
    let mut before = Tracer::new();
    before.load(png("sample-shrunk-60.png"), "Picture before", false);
    let mut wrong = Vec::new();
    for (enabled, every) in [(true, true), (true, false), (false, false)] {
        if enabled {
            let d = off_the_thread(enabled, every);
            if !d.is_empty() {
                wrong.push(format!("no picture before, automatic settings on, Follow all grid lines {every}: {d:?}"));
            }
        }
        let mut w = before.clone();
        (w.ta.enabled, w.v.every) = (enabled, every);
        w.typed(ValueBox::D1, "90");
        w.typed(ValueBox::D2, "40");
        w.move_line(CalLine::X1, w.cal.x1 + 30.0, 1.0);
        (w.v.tol, w.v.ppo, w.v.dashed) = (70, 24, true);
        for k in [Setting::Tol, Setting::Ppo, Setting::Dashed] {
            w.mark_your_value(k);
        }
        w.undo_stack.push(Snapshot { cur: 0, curves: w.curves.clone() });
        let mut by_load = w.clone();
        by_load.load(picture.clone(), name, false);
        let p = w.prepared(picture.clone(), name, false);
        w.take(p);
        let d = tracer_diff(&w, &by_load);
        if !d.is_empty() {
            wrong.push(format!(
                "over the user's work, automatic settings {enabled}, Follow all grid lines {every}: {d:?}"
            ));
        }
    }
    c.check(
        "tracer: a picture loaded in a thread (prepared, then take) gives the same tracer as Tracer.load also with the automatic settings on (Follow all grid lines on or off), and over a picture with the user's work on it (typed values, a dragged line, their own values, Undo)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn unload_sets_typed_and_moved_back() {
    let mut c = checks();
    let mut t = Tracer::new();
    t.typed = Marks { d: true, f: true };
    t.moved = Marks { d: true, f: true };
    t.unload();
    c.check(
        "tracer: Tracer.unload sets the typed values and the moved lines back",
        t.typed == Marks::default() && t.moved == Marks::default(),
        &(t.typed, t.moved),
    );
}

#[test]
fn direction_marks_out_of_a_pictures_name() {
    let mut c = checks();
    let mut t = Tracer::new();
    t.load(filled(50, 50, 255), "graph\u{202e}gnp.exe\u{200f}", false);
    let file = base::files::safe_name("graph\u{202e}gnp.exe.png", "file", 150, true);
    c.check(
        "pictures: a picture's name has no direction mark, in the tracer and in a file name made of it",
        t.src_name == "graphgnp.exe" && !file.contains('\u{202e}'),
        &(&t.src_name, &file),
    );
}

#[test]
fn value_boxes() {
    let mut c = checks();
    let mut t = Tracer::new();
    t.load(png("sample-sample.png"), "Sample IEM", false);
    let typed = [
        (ValueBox::D1, "abc"),
        (ValueBox::D1, "200"),
        (ValueBox::F1, "0.5"),
        (ValueBox::F2, "96000,5"),
        (ValueBox::D1, "nan"),
        (ValueBox::Fmin, "inf"),
    ]
    .map(|(k, s)| t.typed(k, s));
    c.check(
        "values: a value box marks what isn't a number (\"Enter a number\") or is past its limits (\"Allowed: -194 to 194 dB\", \"Allowed: 1 to 96000 Hz\") and doesn't use it",
        typed
            == [
                Typed::Bad("Enter a number".into()),
                Typed::Bad("Allowed: -194 to 194 dB".into()),
                Typed::Bad("Allowed: 1 to 96000 Hz".into()),
                Typed::Bad("Allowed: 1 to 96000 Hz".into()),
                Typed::Bad("Enter a number".into()),
                Typed::Bad("Allowed: 20 to 20000 Hz".into()),
            ]
            && t.v.d1.is_empty()
            && !t.typed.d,
        &typed,
    );
    let used = [t.typed(ValueBox::D1, " 90 "), t.typed(ValueBox::D2, "40,5")];
    let after = (t.v.d1.clone(), t.v.d2.clone(), t.typed, t.ta.auto.ppo.is_some());
    let emptied = t.typed(ValueBox::D2, "");
    c.check(
        "values: a value typed with a comma or a point is used as typed (white space around it left out), is the user's (a label read doesn't write over it), and the default values follow it; an empty box empties the value",
        used == [Typed::Used, Typed::Used]
            && after == ("90".into(), "40.5".into(), Marks { d: true, f: false }, true)
            && emptied == Typed::Used
            && t.v.d2.is_empty(),
        &(used, after),
    );
    let left = [
        t.left(ValueBox::D1, "250"),
        t.left(ValueBox::F2, "-3"),
        t.left(ValueBox::D1, "50"),
        t.left(ValueBox::D1, "x"),
    ];
    let adjusted = left.iter().flatten().map(|a| (a.shown.as_str(), a.said.as_str())).collect::<Vec<_>>();
    c.check(
        "values: leaving a box with a value past its limit moves it to the limit and says \"Adjusted to 194 (allowed: -194 to 194 dB)\"; another value stays",
        adjusted
            == [("194", "Adjusted to 194 (allowed: -194 to 194 dB)"), ("1", "Adjusted to 1 (allowed: 1 to 96000 Hz)")]
            && left[2].is_none()
            && left[3].is_none()
            && t.v.d1 == "194"
            && t.v.f2 == "1",
        &left,
    );
    t.typed(ValueBox::Fmax, "19000");
    let custom = t.is_your_value(Setting::Fmax);
    let auto = t.ta.auto.fmax.map(|f| f.to_string()).unwrap_or_default();
    t.typed(ValueBox::Fmax, &auto);
    c.check(
        "values: Save from and to typed are the user's (custom), and default again when typed back to the default",
        custom && !t.is_your_value(Setting::Fmax),
        &(custom, auto),
    );
}

#[test]
fn a_16_mp_picture_loads_in_under_a_second() {
    let mut c = checks();
    // (a picture far larger than the sample's forms: its load stays well under a second, as 1.7.17's did)
    let big = Arc::new(Rgb::filled(4000, 4000, [250, 250, 250]));
    let started = std::time::Instant::now();
    let mut t = Tracer::new();
    t.load(big, "Large", false);
    let took = started.elapsed();
    c.check(
        "axes: a 16 MP picture loads (background, distances, grid lines, colour noise) in under a second",
        took < testkit::seconds(1.0) && t.has_image(),
        &took,
    );
}

#[test]
fn remove_image_keeps_the_users_values() {
    let mut c = checks();
    let mut t = Tracer::new();
    t.load(png("sample-sample.png"), "Sample IEM", false);
    (t.v.d1, t.v.d2) = ("90".into(), "40".into());
    t.typed.d = true;
    t.move_line(CalLine::X1, t.cal.x1 + 3.0, 1.0);
    t.v.tol = 70;
    t.mark_your_value(Setting::Tol);
    t.v.dashed = true;
    t.ta.dashed_found = true;
    t.fit_settings();
    t.remove_picture();
    let gone = !t.has_image()
        && [&t.v.d1, &t.v.d2, &t.v.f1, &t.v.f2, &t.v.name].iter().all(|s| s.is_empty())
        && t.ta.auto == Default::default()
        && t.ta.notes == Default::default()
        && t.curves.is_empty()
        && t.typed == Marks::default()
        && t.moved == Marks::default();
    let kept = t.v.tol == 70 && t.is_your_value(Setting::Tol) && !t.v.dashed && !t.ta.dashed_found;
    // (Dashed or dotted line that is the user's stays on)
    let mut u = Tracer::new();
    u.load(png("sample-sample.png"), "Sample IEM", false);
    u.v.dashed = true;
    u.mark_your_value(Setting::Dashed);
    u.remove_picture();
    c.check(
        "values: Remove image takes the picture, its curves, axis values, name and how each default was set, sets the typed values and moved lines back, keeps the user's own values, and turns Dashed or dotted line off unless it is the user's",
        gone && kept && u.v.dashed && u.is_your_value(Setting::Dashed),
        &(gone, kept, u.v.dashed),
    );
}
