//! Saving the traced curves against python-final (fixtures\trace.json, recorded by rust\tools\record_trace_fixtures.py
//! on the sample graph traced): points and file text for 12 to 96 points per octave and several ranges, with a target
//! added back, the untraced gaps, outputs' names, files and errors, and 3 Save's gray line for each type of graph;
//! the checks of tests\tracer\test_trace_messages.py (their names kept character for character); and the words of 3
//! Save's notes and boxes as inventory 5 has them.

mod common;
mod trace_kit;

use std::sync::OnceLock;

use base::pyjson::Value;
use common::{field, filled, list, number, same, text};
use testkit::checks;
use trace_kit::*;
use tracer::labels::LabelsRead;
use tracer::save::{
    Compensation, NBSP, Output, Shows, added_words, cant_save_words, gaps_text, replace_question, saved_words,
    short_words, source_note,
};
use tracer::{Setting, Tracer};

/// The sample graph traced 3 times (L, R, and the dashed target as L2), as the recorder's saving() has it.
fn traced() -> &'static Tracer {
    static DONE: OnceLock<Tracer> = OnceLock::new();
    DONE.get_or_init(|| {
        let mut t = set_up("sample", &Value::Null);
        for _ in 0..3 {
            t.auto_trace();
        }
        t
    })
}

fn saving() -> &'static Value {
    part("saving")
}

fn compensation() -> Compensation {
    let vals = list(field(saving(), "comp_vals")).iter().map(number).collect();
    Compensation::new("Harman IE 2019.txt", vals).expect("480 values")
}

fn gaps_alike(got: &[(f64, f64)], want: &Value) -> bool {
    let want = list(want);
    want.len() == got.len()
        && want.iter().zip(got).all(|(w, g)| same(number(&list(w)[0]), g.0) && same(number(&list(w)[1]), g.1))
}

/// The checksum of a curve's file with the app's name in its first line as 1.7.17 wrote it.
fn old_name_crc(file: &str) -> u32 {
    crc32fast::hash(file.replacen(" with Timbre", " with AutoEQ Studio", 1).as_bytes())
}

#[test]
fn points_and_files_as_in_1_7_17() {
    let mut c = checks();
    let mut t = traced().clone();
    let comp = compensation();
    let mut wrong = Vec::new();
    for case in list(field(saving(), "points")) {
        t.v.ppo = field(case, "ppo").as_i64().unwrap_or(0);
        (t.v.fmin, t.v.fmax) = (text(field(case, "fmin")).to_owned(), text(field(case, "fmax")).to_owned());
        let with = field(case, "comp").as_bool() == Some(true);
        let got = t.points(&t.curves[0].ys, with.then_some(&comp));
        let ok = match (&got, case.get("error")) {
            (Ok((pts, gaps)), None) => {
                let file = t.file_text(pts, &if with { comp.note() } else { String::new() });
                field(case, "n").as_i64() == Some(pts.len() as i64)
                    && field(case, "crc").as_i64() == Some(i64::from(crc_of_pairs(pts)))
                    && field(case, "text_crc").as_i64() == Some(i64::from(old_name_crc(&file)))
                    && case.get("text").is_none_or(|w| w.as_str() == Some(file.as_str()))
                    && gaps_alike(gaps, field(case, "gaps"))
            }
            (Err(e), Some(w)) => w.as_str() == Some(e.as_str()),
            _ => false,
        };
        if !ok {
            wrong.push(format!(
                "{} per octave from {:?} to {:?}{}: {:?}",
                t.v.ppo,
                t.v.fmin,
                t.v.fmax,
                if with { " with the target" } else { "" },
                got.map(|p| p.0.len())
            ));
        }
    }
    c.check(
        "save: each curve's points and file text as 1.7.17's, to the last bit, for 12, 24, 48 and 96 points per octave and Save from and to (empty, 0, not a number, past the curve, too few points), with a target added back",
        wrong.is_empty() && list(field(saving(), "points")).len() > 30,
        &wrong,
    );
    // (parts of the left channel erased: the untraced parts over 40 px said, those of 40 px or less not)
    (t.v.ppo, t.v.fmin, t.v.fmax) = (48, "20".into(), "20000".into());
    t.cur = 0;
    for (a, b) in [(300.0, 345.0), (600.0, 641.0), (800.0, 839.0)] {
        t.erase(a, 0.0, b, 720.0);
    }
    let gapped = field(saving(), "gapped");
    let got = t.points(&t.curves[0].ys, None);
    // (and on a white picture: 39 columns erased leave 40 px untraced, no gap; 40 columns, a gap)
    let mut w = white();
    w.curves[0].ys.fill(150.0);
    w.erase(100.0, 0.0, 138.0, 300.0);
    w.erase(200.0, 0.0, 239.0, 300.0);
    let white_gaps = w.points(&w.curves[0].ys, None).map(|p| p.1.len());
    c.check(
        "save: the untraced parts over 40 px of a curve are its gaps, at 1.7.17's frequencies, and those of 40 px or less are not; its points bridge them as 1.7.17's",
        got.as_ref().is_ok_and(|(pts, gaps)| {
            gaps_alike(gaps, field(gapped, "gaps"))
                && field(gapped, "crc").as_i64() == Some(i64::from(crc_of_pairs(pts)))
                && field(gapped, "n").as_i64() == Some(pts.len() as i64)
        }) && white_gaps == Ok(1),
        &(got.map(|g| g.1), white_gaps),
    );
}

#[test]
fn compensation_as_in_1_7_17() {
    let mut c = checks();
    let comp = compensation();
    let wrong: Vec<_> = list(field(saving(), "comp_at"))
        .iter()
        .map(list)
        .filter(|p| !same(comp.at(number(&p[0])), number(&p[1])))
        .map(|p| (number(&p[0]), comp.at(number(&p[0])), number(&p[1])))
        .collect();
    c.check(
        "save: the graph's target added back is read between its 1/48-octave points on a log scale, its end values outside them, as 1.7.17's, to the last bit; the file's first line names it",
        wrong.is_empty() && comp.note() == text(field(saving(), "comp_note")),
        &(wrong, comp.note()),
    );
    let short = Compensation::new("x", vec![0.0; 479]);
    c.check(
        "save: a target's curve that isn't one value per grid point is refused with NumPy's words",
        short == Err("fp and xp are not of the same length.".to_owned()),
        &short,
    );
}

/// The changes the recorder's out_case made before outputs().
fn prepare(t: &mut Tracer, kw: &Value) {
    for (k, v) in kw.as_dict().expect("the changes") {
        match k.as_str() {
            "labels" => {
                for (c, l) in t.curves.iter_mut().zip(list(v)) {
                    c.label = text(l).to_owned();
                }
            }
            "target" => t.curves[v.as_i64().unwrap_or(0) as usize].target = true,
            "cur" => t.cur = v.as_i64().unwrap_or(0) as usize,
            "empty" => {
                for i in list(v) {
                    t.curves[i.as_i64().unwrap_or(0) as usize].ys.fill(f64::NAN);
                }
            }
            "few" => {
                let ys = &mut t.curves[v.as_i64().unwrap_or(0) as usize].ys;
                let keep = ys.clone();
                ys.fill(f64::NAN);
                ys[500..525].copy_from_slice(&keep[500..525]);
            }
            "name" => t.v.name = text(v).to_owned(),
            "d1" => t.v.d1 = text(v).to_owned(),
            "fmin" => t.v.fmin = text(v).to_owned(),
            "fmax" => t.v.fmax = text(v).to_owned(),
            "ppo" => t.v.ppo = v.as_i64().unwrap_or(0),
            other => panic!("no change {other}"),
        }
    }
}

#[test]
fn outputs_as_in_1_7_17() {
    let mut c = checks();
    let comp = compensation();
    let mut wrong = Vec::new();
    for case in list(field(saving(), "outputs")) {
        // (the recorder's tracer after its points and gaps: the first curve selected)
        let mut t = traced().clone();
        t.cur = 0;
        prepare(&mut t, field(case, "prepare"));
        let labels: Vec<&str> = list(field(case, "labels")).iter().map(text).collect();
        let marks: Vec<bool> = list(field(case, "targets")).iter().map(|v| v.as_bool() == Some(true)).collect();
        let set = labels == t.curves.iter().map(|c| c.label.as_str()).collect::<Vec<_>>()
            && marks == t.curves.iter().map(|c| c.target).collect::<Vec<_>>()
            && field(case, "cur").as_i64() == Some(t.cur as i64)
            && text(field(case, "v_name")) == t.v.name;
        let with = field(case, "comp").as_bool() == Some(true);
        let note = if with { comp.note() } else { String::new() };
        let got = t.outputs(
            field(case, "only_current").as_bool() == Some(true),
            with.then_some(&comp),
            &note,
            field(case, "name_arg").as_str(),
        );
        let ok = match (&got, case.get("error")) {
            (Ok(outs), None) => {
                let want = list(field(case, "outs"));
                want.len() == outs.len()
                    && want.iter().zip(outs).all(|(w, o)| {
                        text(field(w, "file")) == o.file
                            && text(field(w, "label")) == o.label
                            && field(w, "text_crc").as_i64() == Some(i64::from(old_name_crc(&o.text)))
                            && gaps_alike(&o.gaps, field(w, "gaps"))
                    })
                    && field(case, "gaps_text").as_str() == Some(gaps_text(outs).as_str())
            }
            (Err(e), Some(w)) => w.as_str() == Some(e.as_str()),
            _ => false,
        };
        if !ok || !set {
            wrong.push(format!(
                "{}: {:?}",
                text(field(case, "name")),
                got.map(|o| o.into_iter().map(|o| o.file).collect::<Vec<_>>())
            ));
        }
    }
    c.check(
        "save: the files of the curves as 1.7.17's: \"<name> <label>.txt\" (\"<name>.txt\" for one), odd characters made \"_\", no name or no label, the selected curve only, the target line left out, a target added back; and its errors: no curve, no dB value, the range, too few points, one of several curves, names alike in another case",
        wrong.is_empty() && list(field(saving(), "outputs")).len() >= 18,
        &wrong,
    );
}

#[test]
fn gray_line_as_in_1_7_17() {
    let mut c = checks();
    let rec = part("what_words");
    let shows: Vec<(String, String)> = list(field(rec, "shows"))
        .iter()
        .map(|s| (text(&list(s)[0]).to_owned(), text(&list(s)[1]).to_owned()))
        .collect();
    let ours: Vec<(String, String)> = Shows::ALL.iter().map(|s| (s.key().to_owned(), s.words().to_owned())).collect();
    c.check("save: the four types of \"The graph shows\" are 1.7.17's, in its order", shows == ours, &ours);
    let mut wrong = Vec::new();
    let mut tracers: Vec<(String, Tracer)> = Vec::new();
    for case in list(field(rec, "cases")) {
        let state = text(field(case, "state"));
        if !tracers.iter().any(|(n, _)| n == state) {
            let mut t = set_up("sample", &Value::Null);
            for a in list(field(case, "actions")) {
                act(&mut t, list(a));
            }
            tracers.push((state.to_owned(), t));
        }
        let t = &tracers.iter().find(|(n, _)| n == state).expect("made").1;
        let kind = Shows::ALL.into_iter().find(|s| s.key() == text(field(case, "kind"))).expect("a type");
        let got = t.what_words(
            kind,
            field(case, "chosen").as_bool() == Some(true),
            field(case, "targets").as_bool() == Some(true),
        );
        if got != text(field(case, "words")) {
            wrong.push(format!("{state}, {kind:?}: {got}"));
        }
    }
    c.check(
        "save: 3 Save's gray line says what the add does for each type of graph and curves as 1.7.17's, and what to do first when the graph's target isn't chosen",
        wrong.is_empty() && list(field(rec, "cases")).len() == 60,
        &wrong,
    );
}

#[test]
fn points_per_octave_of_0_or_less() {
    let mut c = checks();
    let mut t = traced().clone();
    (t.v.fmin, t.v.fmax) = ("20".into(), "20000".into());
    let few = "Only 0 points (32 min). Trace more of the curve or increase points per octave.";
    let got: Vec<(i64, Result<usize, String>)> = [0, -12, i64::MIN]
        .into_iter()
        .map(|ppo| {
            t.v.ppo = ppo;
            (ppo, t.points(&t.curves[0].ys, None).map(|(pts, _)| pts.len()))
        })
        .collect();
    c.check(
        "save: a points per octave of 0 or less is refused with the too-few-points words (a negative one never ended, \
         0 said \"Only 1 points\")",
        got.iter().all(|(_, r)| r.as_ref().err().map(String::as_str) == Some(few)),
        &got,
    );
}

// ---------------------------------------------------------------- tests\tracer\test_trace_messages.py

/// A tracer on a white picture with the 4 axis values typed: 20 Hz to 20 kHz across 0 to 399 px.
fn white() -> Tracer {
    let mut t = Tracer::new();
    t.load(filled(400, 300, 255), "Traced graph", false);
    (t.v.f1, t.v.f2, t.v.d1, t.v.d2) = ("20".into(), "20000".into(), "90".into(), "40".into());
    (t.cal.x1, t.cal.x2, t.cal.y1, t.cal.y2) = (0.0, 399.0, 50.0, 250.0);
    t
}

#[test]
fn error_of_one_curve_of_several() {
    let mut c = checks();
    let mut t = white();
    // (L: the whole width traced)
    t.curves[0].ys.fill(150.0);
    t.add_curve();
    // (R: 25 px, too few points to save)
    t.curves[1].ys[200..225].fill(150.0);
    let said = t.outputs(false, None, "", None).err().unwrap_or_default();
    c.check(
        "tracer: an error of one of several curves names the curve and ends with “(or remove it on 2 Trace)”, with no period of the error before the bracket",
        said.starts_with("Curve \u{201c}R\u{201d}: Only ")
            && said.contains(&format!(
                "(32 min). Trace more of the curve or increase points per octave (or remove it on 2{NBSP}Trace)"
            ))
            && !said.contains(". ("),
        &said,
    );
}

fn gaps(g: &[(f64, f64)]) -> Output {
    Output { file: String::new(), text: String::new(), label: String::new(), gaps: g.to_vec() }
}

#[test]
fn gaps_message() {
    let mut c = checks();
    let one = gaps_text(&[gaps(&[(1000.0, 2000.0)])]);
    let two = gaps_text(&[gaps(&[(1000.0, 2000.0)]), gaps(&[(5000.0, 8000.0)])]);
    c.check(
        "tracer: the message after a save with untraced parts says “gap” for one and “gaps” for more, with each range",
        one.starts_with("Saved a straight line across untraced gap at ")
            && !one.split('.').next().unwrap_or("").contains("gaps")
            && two.starts_with("Saved a straight line across untraced gaps at ")
            && two.ends_with(". Trace or draw across those gaps for an accurate curve.")
            && two.matches('\u{2013}').count() == 2,
        &(&one, &two),
    );
    // (one gap said "Trace or draw across those gaps")
    c.check(
        "tracer: the message after a save with one untraced gap says “across that gap”",
        one.ends_with(". Trace or draw across that gap for an accurate curve.") && !one.contains("those"),
        &one,
    );
    c.check("tracer: no message when every part is traced", gaps_text(&[gaps(&[])]).is_empty(), &());
}

#[test]
fn sentences() {
    let mut c = checks();
    use tracer::core_axes::sentences;
    // (the causes of the automatic read have no end period, and the window joins them with the next sentence: the
    // first part gets a period, the last stays as typed, an empty cause is left out)
    c.check(
        "tracer: sentences gives a part with no end period one when another sentence follows it, and leaves out empty parts",
        sentences(&["Couldn't auto-trace this image.", "No graph grid found", "Copy a new graph image and paste it here (Ctrl+V)."])
            == "Couldn't auto-trace this image. No graph grid found. Copy a new graph image and paste it here (Ctrl+V)."
            && sentences(&["Axes: 20 Hz to 20 kHz, 40 to 90 dB", "", "Reading axis labels\u{2026}"])
                == "Axes: 20 Hz to 20 kHz, 40 to 90 dB. Reading axis labels\u{2026}"
            && sentences(&["", "Detected dB labels don't match each other"]) == "Detected dB labels don't match each other"
            && sentences(&[]).is_empty(),
        &(),
    );
}

#[test]
fn label_read_after_the_automatic_note() {
    let mut c = checks();
    // (1 Axes' note of the automatic read, "Axes: … dB", has no end period: a label read that finds no labels adds its
    // sentence after a period, not run together)
    let mut t = white();
    let res = LabelsRead { token: t.label_token, hz: None, db: None };
    let note = t.use_labels(&res, "Axes: 20 Hz to 20 kHz, 40 to 90 dB");
    c.check(
        "tracer: a label read with no labels after the automatic read's note joins the two with a period",
        note.as_deref()
            == Some(
                "Axes: 20 Hz to 20 kHz, 40 to 90 dB. Couldn't read axis labels. Enter the red and blue line values manually.",
            ),
        &note,
    );
}

#[test]
fn range_note_follows_the_range() {
    let mut c = checks();
    // (the range to save snaps to 20 kHz for a frame that ends above 18.5 kHz, but its note said "visible graph
    // range" for a frame that ends below 19.9 kHz: "Save 20 Hz–20 kHz: visible graph range". The frame's right side
    // is moved. The plot's frame holds whole pixels here (1.7.17's test put it between pixels), so the blue lines are
    // at 30 Hz and 15 kHz, on whole pixels, and each frame is the nearest one)
    let mut t = white();
    (t.v.f1, t.v.f2, t.cal.x1, t.cal.x2) = ("30".into(), "15000".into(), 50.0, 350.0);
    let k = t.calib().expect("a calibration");
    let mut notes = Vec::new();
    for (name, lo, hi) in [("whole", 20.0, 20000.0), ("to 18.7 kHz", 20.0, 18700.0), ("30 Hz to 15 kHz", 30.0, 15000.0)]
    {
        let frame = t.frame.as_mut().expect("a frame");
        (frame.x0, frame.x1) = (k.x_at(lo).round() as i64, k.x_at(hi).round() as i64);
        t.fit_settings();
        notes.push((name, t.ta.notes.fmin.clone().unwrap_or_default()));
    }
    c.check(
        "tracer: the note of the range to save says “audible range” when it saves 20 Hz to 20 kHz, and “visible graph range” for a shorter range",
        notes
            == [
                ("whole", "Save 20 Hz\u{2013}20 kHz: audible range (covered by graph)".to_owned()),
                ("to 18.7 kHz", "Save 20 Hz\u{2013}20 kHz: audible range (covered by graph)".to_owned()),
                ("30 Hz to 15 kHz", "Save 30 Hz\u{2013}15 kHz: visible graph range".to_owned()),
            ],
        &notes,
    );
}

#[test]
fn your_value_ends_with_a_new_picture() {
    let mut c = checks();
    // (Help said that the app keeps your value "for the next picture", but a new picture gives the automatic values
    // again. tests\tracer\test_trace_messages.py also reads Help's and the Guide's words: that half is the Help's
    // and the Guide's units')
    let mut t = white();
    t.v.tol = 70;
    t.mark_your_value(Setting::Tol);
    let yours = t.is_your_value(Setting::Tol);
    t.load(filled(400, 300, 255), "Another picture", false);
    c.check(
        "tracer: a value you set stops being yours with a new picture",
        yours && !t.is_your_value(Setting::Tol),
        &t.ta.manual,
    );
}

// ---------------------------------------------------------------- 3 Save's notes and boxes (inventory 5)

#[test]
fn notes_after_an_add_or_a_save() {
    let mut c = checks();
    let names = |n: &[&str]| n.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let long = "N".repeat(90);
    let words = [
        added_words(false, &names(&["X.txt"]), false),
        added_words(false, &names(&["X L.txt", "X R.txt"]), false),
        added_words(true, &names(&["X.txt"]), true),
        added_words(true, &names(&[&format!("{long} .txt")]), false),
        saved_words(&names(&["C:\\Users\\a\\Downloads\\X L.txt", "C:\\Users\\a\\Downloads\\X R.txt"])),
        cant_save_words("C:\\Users\\a\\X.txt", "[Errno 13] Permission denied: 'C:\\\\Users\\\\a\\\\X.txt'."),
        replace_question(&names(&["X L.txt", "X R.txt"])),
    ];
    let end = " Close this window to view it on the graph, or keep tracing.";
    c.check(
        "save: the notes after an add (\"Added measurement “X”.\", \"Added 2-curve measurement “X L”, “X R”.\", \"Added target “X”.\" and what to do next; a target of several curves; each name cut to 80 characters), after a Save .txt (\"Saved <files>\"), and its boxes (couldn't save, replace), as 1.7.17 words them",
        words
            == [
                format!("Added measurement \u{201c}X\u{201d}.{end}"),
                format!("Added 2-curve measurement \u{201c}X L\u{201d}, \u{201c}X R\u{201d}.{end}"),
                format!("Added target \u{201c}X\u{201d}.{end} (Only the selected curve was added: targets hold one curve.)"),
                format!("Added target \u{201c}{}\u{2026}\u{201d}.{end}", "N".repeat(80)),
                "Saved X L.txt, X R.txt".to_owned(),
                "Couldn't save X.txt: [Errno 13] Permission denied: 'C:\\\\Users\\\\a\\\\X.txt'. Try another folder.".to_owned(),
                "These files already exist in this folder:\n\nX L.txt\nX R.txt\n\nReplace them?".to_owned(),
            ]
            && short_words(&format!("{} {}", "a".repeat(79), "b")) == format!("{}\u{2026}", "a".repeat(79)),
        &words,
    );
}

#[test]
fn what_an_add_needs_and_saves() {
    let mut c = checks();
    let mut t = Tracer::new();
    let empty = t.save_need();
    t.load(filled(400, 300, 255), "White", false);
    let no_values = t.save_need();
    // (an impossible frequency guess leaves both Hz boxes empty)
    (t.v.f1, t.v.f2) = (String::new(), String::new());
    let all_empty = t.save_need();
    (t.v.d1, t.v.d2) = ("90".into(), "40".into());
    let no_hz = t.save_need();
    (t.v.f1, t.v.f2, t.v.d1, t.v.d2) = ("20".into(), "20000".into(), "90".into(), "40".into());
    (t.cal.x1, t.cal.x2, t.cal.y1, t.cal.y2) = (0.0, 399.0, 50.0, 250.0);
    let no_curve = t.save_need();
    t.curves[0].ys.fill(150.0);
    let nothing = t.save_need();
    c.check(
        "save: 3 Save's second note says what is needed first: nothing with no picture, the axis values, a traced curve; then nothing",
        empty.as_deref() == Some("")
            && no_values.as_deref()
                == Some(&format!("To save, enter the red dB line values on 1{NBSP}Axes and check the blue Hz values")[..])
            && no_curve.as_deref() == Some("Trace a curve to save it")
            && nothing.is_none(),
        &(empty, no_values, no_curve, nothing),
    );
    c.check(
        "save: 3 Save's note asks for the blue Hz values when their boxes are empty, and for the red dB values only when \
         those are",
        all_empty.as_deref() == Some(&format!("To save, enter the red dB and blue Hz line values on 1{NBSP}Axes")[..])
            && no_hz.as_deref() == Some(&format!("To save, enter the blue Hz line values on 1{NBSP}Axes")[..]),
        &(all_empty, no_hz),
    );
    // (the automatic read's target line beside a measurement curve: its own button, its own name, left out of Add
    // as measurement; changed by the user, it loses its mark and is said)
    t.add_curve();
    t.curves[1].ys[50..350].fill(180.0);
    (t.curves[1].target, t.curves[1].website_line) = (true, true);
    t.src_name = "Sample IEM".into();
    let button = t.has_target_line_to_add();
    let name = t.target_line_name();
    let line = t.target_line_outputs("  Line  ", None, "");
    let empty_name = t.target_line_outputs("   ", None, "");
    let measurement = t.save_outputs(false, None, " (an image from Site: https://site/x)");
    t.cur = 0;
    let target = t.save_outputs(true, None, "");
    let edited_before = t.edited_line_words();
    t.cur = 1;
    t.smooth();
    let edited = t.edited_line_words();
    let files = |o: &Option<Result<Vec<Output>, String>>| {
        o.as_ref().and_then(|r| r.as_ref().ok()).map(|v| v.iter().map(|o| o.file.clone()).collect::<Vec<_>>())
    };
    c.check(
        "save: the automatic read's target line has its own add (\"Target from <picture>\", the marked line alone, under the name given), Add as measurement leaves it out, Add as target takes the selected curve; changed by the user it is a measurement curve, and 3 Save says so",
        button
            && name == "Target from Sample IEM"
            && files(&line) == Some(vec!["Line.txt".to_owned()])
            && empty_name.is_none()
            && measurement.as_ref().is_ok_and(|o| {
                o.len() == 1 && o[0].label == "L" && o[0].text.starts_with("* Traced from Sample IEM with Timbre (an image from Site: https://site/x)\n")
            })
            && target.as_ref().is_ok_and(|o| o.len() == 1 && o[0].label == "L")
            && edited_before.is_none()
            && edited.as_deref()
                == Some(&format!("Edited curve \u{201c}R\u{201d} will be included in Add as measurement. To save it as a target instead, select it, choose \u{201c}A target line\u{201d} under \u{201c}The graph shows\u{201d}, and click Add as target. To exclude it, click \u{2715} on 2{NBSP}Trace.")[..])
            && !t.has_target_line_to_add(),
        &(button, name, files(&line), measurement.map(|o| o.len()), edited),
    );
    // (a target line alone: Add as measurement and Save .txt save it)
    let mut alone = white();
    alone.curves[0].ys.fill(120.0);
    alone.curves[0].target = true;
    let saved = alone.save_outputs(false, None, "");
    c.check(
        "save: a target line alone (no measurement curve) is saved by Add as measurement and Save .txt",
        alone.target_line_alone() && saved.as_ref().is_ok_and(|o| o.len() == 1),
        &saved.map(|o| o.len()),
    );
}

#[test]
fn types_of_graph_and_their_words() {
    let mut c = checks();
    let words: Vec<_> = Shows::ALL
        .iter()
        .map(|s| {
            (
                s.add_words(),
                s.from_target(),
                s.missing_target(false, true),
                s.missing_target(false, false),
                s.missing_target(true, true),
            )
        })
        .collect();
    let select = Some("Choose a target under \u{201c}Target of the graph\u{201d} to add it to the curve");
    let none = Some("No targets available. Add one on Make an EQ via Find\u{2026} or Add\u{2026} next to Target.");
    c.check(
        "save: the add button says Add as target for the two target types, Add as measurement for the others; the two difference types need a target chosen first (or one in the app)",
        words
            == [
                ("Add as measurement", false, None, None, None),
                ("Add as measurement", true, select, none, None),
                ("Add as target", false, None, None, None),
                ("Add as target", true, select, none, None),
            ],
        &words,
    );
    c.check(
        "save: a picture from a website names its site and the entry's link in the file's first line; with no link nothing",
        source_note(Some("Site"), Some("https://x/y")) == " (an image from Site: https://x/y)"
            && source_note(Some("Site"), None).is_empty()
            && source_note(Some("Site"), Some("")).is_empty(),
        &source_note(Some("Site"), Some("https://x/y")),
    );
}

#[test]
fn file_numbers_as_python_writes_them() {
    let mut c = checks();
    let mut t = white();
    t.src_name = "N".into();
    let text = t.file_text(&[(20.0, -0.0004), (99.9995, 1.0005), (100.0, f64::NAN), (20000.0, f64::INFINITY)], "");
    c.check(
        "save: a file's numbers as 1.7.17's \"%.3f\" and \"%.2f\" (an exact half to the even digit, -0.000, nan, inf)",
        text == "* Traced from N with Timbre\n20.000\t-0.000\n99.999\t1.000\n100.00\tnan\n20000.00\tinf\n",
        &text,
    );
}
