//! The labels of the automatic read and the checks of the axes against python-final: each recorded look-alike read
//! with its true words standing in for the reader (read_hz, read_db, and auto_read's axes checks, values, note and
//! green boxes), votes, db_fit and the loose letters on seeded inputs (fixtures\auto\auto.json, record_auto_fixtures
//! .py); and the label checks of tests\tracer\test_trace_website.py, test_trace_real_page.py and
//! test_trace_target_rules.py, their names kept. (Checks that also need the curve, "r.ok" or the points, are R24's.)

mod auto_kit;
mod common;

use std::sync::Mutex;

use auto_kit::*;
use base::pyjson::Value;
use base::text_reader::{ReadError, Word};
use common::{field, list, number, text, word};
use testkit::checks;
use tracer::Rgb;
use tracer::auto::labels::{
    Cand, HzLabel, agree_words, axes_words, db_fit, db_loose, db_range_check, hz_loose, labels_ok, read_db, read_hz,
    votes,
};
use tracer::auto::{
    Axes, Check, Fit, Found, Grid, LABEL_COPIES, Reading, Rules, Strip, StripWord, Strips, TREATMENTS, Treatment, Want,
    axes, find_plot,
};
use tracer::labels::{Part, Reader, db_num, hz_num};

/// A stand-in for read_strip made of a closure (as the Python tests' own readers).
struct With<F: Fn(&Rgb, Strip) -> Vec<StripWord> + Sync>(F);

impl<F: Fn(&Rgb, Strip) -> Vec<StripWord> + Sync> Strips for With<F> {
    fn read(&self, rgb: &Rgb, s: Strip) -> Result<Vec<StripWord>, ReadError> {
        Ok((self.0)(rgb, s))
    }
}

fn grid_of(rgb: &Rgb) -> Grid {
    match find_plot(rgb, &rules()) {
        Found::Grid(g) => *g,
        Found::None { why, .. } => panic!("a look-alike's grid ({why:?})"),
    }
}

/// The axes of a look-alike read with these words standing in for the reader.
fn axes_with(rgb: &Rgb, words: Vec<Word>, rules: &Rules) -> Axes {
    axes(rgb, Some(&Truth::new(words)), Want::Any, rules, None)
}

fn reason<'a>(a: &'a Axes, name: &str) -> Option<&'a str> {
    a.checks.iter().find(|c| c.name == name).map(|c| c.reason.as_str())
}

fn failed(a: &Axes) -> Vec<&'static str> {
    a.checks.iter().filter(|c| !c.ok).map(|c| c.name).collect()
}

// ---------------------------------------------------------------- against the record

fn hz_diff(got: &tracer::auto::HzVotes, want: &Value) -> Vec<String> {
    let mut d = Vec::new();
    let agree: Vec<f64> = list(field(want, "agree")).iter().map(number).collect();
    if got.shift != field(want, "shift").as_i64()
        || got.agree != agree
        || got.against as i64 != int(field(want, "against"))
        || got.tries as i64 != int(field(want, "tries"))
    {
        d.push(format!("vote {:?} {:?} {} {}", got.shift, got.agree, got.against, got.tries));
    }
    let same = |a: &HzLabel, b: &Value| {
        near(a.v, number(field(b, "v")))
            && near(a.x, number(field(b, "x")))
            && a.n as i64 == int(field(b, "n"))
            && Some(a.strict) == field(b, "strict").as_bool()
            && a.w.text == text(field(field(b, "w"), "text"))
    };
    let (words, other) = (list(field(want, "words")), list(field(want, "other")));
    if words.len() != got.words.len() || !got.words.iter().zip(words).all(|(a, b)| same(a, b)) {
        d.push(format!("{} labels voting", got.words.len()));
    }
    if other.len() != got.other.len() || !got.other.iter().zip(other).all(|(a, b)| same(a, b)) {
        d.push(format!("{} labels at no tick", got.other.len()));
    }
    d
}

fn cand_same(a: &Cand, b: &Value) -> bool {
    near(a.p, number(field(b, "p")))
        && near(a.v, number(field(b, "v")))
        && Some(a.strict) == field(b, "strict").as_bool()
        && a.n as i64 == int(field(b, "n"))
        && a.w.text == text(field(field(b, "w"), "text"))
}

fn db_diff(got: &Option<tracer::auto::DbFit>, want: &Value) -> Vec<String> {
    match (got, want.is_null()) {
        (None, true) => Vec::new(),
        (Some(g), false) => {
            let mut d = Vec::new();
            let pairs = list(field(want, "pairs"));
            if pairs.len() != g.pairs.len() || !g.pairs.iter().zip(pairs).all(|(a, b)| cand_same(a, b)) {
                d.push(format!("{} pairs", g.pairs.len()));
            }
            let near_opt = |a: f64, b: Option<f64>| match b {
                Some(b) => near(a, b),
                None => a.is_nan(),
            };
            if !near_opt(g.step, opt(field(want, "step")))
                || !near_opt(g.k, opt(field(want, "k")))
                || !near_opt(g.v0, opt(field(want, "v0")))
            {
                d.push(format!("step, k, v0 {} {} {}", g.step, g.k, g.v0));
            }
            if (g.against as i64, g.rows as i64, g.tries as i64, g.wrong.len() as i64)
                != (
                    int(field(want, "against")),
                    int(field(want, "rows")),
                    int(field(want, "tries")),
                    int(field(want, "wrong")),
                )
            {
                d.push(format!("against, rows, tries, wrong {} {} {} {}", g.against, g.rows, g.tries, g.wrong.len()));
            }
            let single = field(want, "single");
            if g.single.is_some() == single.is_null() || g.single.as_ref().is_some_and(|s| !cand_same(s, single)) {
                d.push("single".into());
            }
            d
        }
        _ => vec![format!("read here {}, in 1.7.17 {}", got.is_some(), !want.is_null())],
    }
}

/// How the axes read here differ from 1.7.17's read (its first six checks, the values, the note, the green boxes
/// in the crop's pixels).
fn axes_diff(a: &Axes, read: &Value) -> Vec<String> {
    let mut d = Vec::new();
    let want: Vec<(String, bool, String)> = list(field(read, "checks"))
        .iter()
        .filter(|v| text(&list(v)[0]).starts_with("axes_"))
        .map(|v| {
            let v = list(v);
            (text(&v[0]).to_owned(), v[1].as_bool() == Some(true), text(&v[2]).to_owned())
        })
        .collect();
    let got: Vec<(String, bool, String)> =
        a.checks.iter().map(|k| (k.name.to_owned(), k.ok, k.reason.clone())).collect();
    if got != want {
        d.push(format!("checks {got:?}"));
    }
    let crop: Option<Vec<i64>> = field(read, "plot").as_list().map(|l| l.iter().map(int).collect());
    if crop != a.crop.map(|c| vec![c.0 as i64, c.1 as i64, c.2 as i64, c.3 as i64]) {
        d.push(format!("crop {:?}", a.crop));
    }
    if a.crop.is_none() {
        return d;
    }
    let v = field(read, "v");
    let (f1, f2, db) = a.values();
    let (d1, d2) = db.unwrap_or_default();
    if [f1, f2, d1, d2] != ["f1", "f2", "d1", "d2"].map(|k| text(field(v, k)).to_owned()) {
        d.push("values".into());
    }
    if a.note != text(field(read, "axis_note")) {
        d.push(format!("note {:?}", a.note));
    }
    let (cx, cy) = a.crop.map(|c| (c.0 as f64, c.1 as f64)).unwrap_or_default();
    let boxes = list(field(read, "label_words"));
    let ok = boxes.len() == a.label_words.len()
        && boxes.iter().zip(&a.label_words).all(|(b, w)| {
            let b = word(b);
            b.text == w.text
                && near(b.x0, w.x0 - cx)
                && near(b.x1, w.x1 - cx)
                && near(b.y0, w.y0 - cy)
                && near(b.y1, w.y1 - cy)
        });
    if !ok {
        d.push(format!("{} green boxes", a.label_words.len()));
    }
    d
}

/// The look-alikes that differ from 1.7.17's record, each with how.
type Differences = Vec<(String, Vec<String>)>;

/// The labels and the axes' checks of recorded look-alikes compared with 1.7.17's: (labels, checks).
fn compare_cases(cases: &[Value], folder: &std::path::Path) -> (Differences, Differences) {
    let rules = rules();
    let (mut labels, mut checks) = (Vec::new(), Vec::new());
    for c in cases {
        let name = text(field(c, "name")).to_owned();
        let rgb = png_in(folder, text(field(c, "file")));
        let truth = Truth::new(true_words(c));
        let mut d = Vec::new();
        if let Found::Grid(g) = find_plot(&rgb, &rules) {
            match read_hz(&rgb, &truth, &g, &rules) {
                Ok(hz) => d.extend(hz_diff(&hz, field(c, "hz"))),
                Err(e) => d.push(format!("{e:?}")),
            }
            match read_db(&rgb, &truth, &g, &rules, None) {
                Ok(db) => d.extend(db_diff(&db, field(c, "db"))),
                Err(e) => d.push(format!("{e:?}")),
            }
        }
        if !d.is_empty() {
            labels.push((name.clone(), d));
        }
        let a = axes(&rgb, Some(&truth), Want::Any, &rules, None);
        let d = axes_diff(&a, field(c, "read"));
        if !d.is_empty() {
            checks.push((name, d));
        }
    }
    (labels, checks)
}

#[test]
fn each_look_alike_s_labels_and_axes_as_1_7_17_read_them() {
    let mut c = checks();
    let (labels, axes_checks) = compare_cases(cases(), &auto_dir());
    c.check(
        "automatic read: read_hz and read_db give 1.7.17's labels on each recorded look-alike, its true words standing \
         in for the reader (the vote, the ticks, the labels and their counts, the dB rows that agree, the step, the \
         fit, the readings against, the treatments read)",
        labels.is_empty(),
        &labels,
    );
    c.check(
        "automatic read: the axes' six checks and their words, the axis values, 1 Axes' note, the crop and the green \
         boxes are 1.7.17's on each recorded look-alike",
        axes_checks.is_empty(),
        &axes_checks,
    );
    let names = ["automatic read: the labels and the axes' checks of each look-alike kept on this PC are 1.7.17's"];
    match local() {
        None => c.skipped(NO_LOCAL, &names),
        Some(l) => {
            let (labels, axes_checks) = compare_cases(list(field(l, "cases")), &local_dir());
            c.check(names[0], labels.is_empty() && axes_checks.is_empty(), &(labels, axes_checks));
        }
    }
}

#[test]
fn votes_db_fit_and_loose_letters_as_1_7_17() {
    let mut c = checks();
    let labels = part("labels");
    let rules = Rules::default();
    let mut wrong = Vec::new();
    for (i, v) in list(field(labels, "votes")).iter().enumerate() {
        let seen: Vec<HzLabel> = list(field(v, "seen"))
            .iter()
            .enumerate()
            .map(|(j, q)| HzLabel {
                v: number(field(q, "v")),
                x: number(field(q, "x")),
                n: int(field(q, "n")) as usize,
                w: Word { text: j.to_string(), x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 },
                strict: field(q, "strict").as_bool() == Some(true),
                tick: None,
            })
            .collect();
        let g = votes(&seen, number(field(v, "a")), number(field(v, "b")), &rules);
        let ids = |ls: &[HzLabel]| -> Vec<i64> { ls.iter().map(|l| l.w.text.parse().unwrap_or(-1)).collect() };
        let want_ids = |k: &str| -> Vec<i64> { list(field(v, k)).iter().map(int).collect() };
        let agree: Vec<f64> = list(field(v, "agree")).iter().map(number).collect();
        if g.shift != field(v, "shift").as_i64()
            || g.agree != agree
            || g.against as i64 != int(field(v, "against"))
            || ids(&g.words) != want_ids("words")
            || ids(&g.other) != want_ids("other")
        {
            wrong.push(i);
        }
    }
    c.check("automatic read: votes gives 1.7.17's vote on 40 seeded label sets", wrong.is_empty(), &wrong);
    let mut wrong = Vec::new();
    for (i, f) in list(field(labels, "db_fit")).iter().enumerate() {
        let cands: Vec<Cand> = list(field(f, "cands"))
            .iter()
            .enumerate()
            .map(|(j, q)| Cand {
                p: number(field(q, "p")),
                v: number(field(q, "v")),
                w: Word { text: j.to_string(), x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 },
                strict: field(q, "strict").as_bool() == Some(true),
                n: int(field(q, "n")) as usize,
            })
            .collect();
        let g = db_fit(&cands, number(field(f, "gap")), &rules);
        let ids = |cs: &[Cand]| -> Vec<i64> { cs.iter().map(|q| q.w.text.parse().unwrap_or(-1)).collect() };
        let want_ids = |k: &str| -> Vec<i64> { list(field(f, k)).iter().map(int).collect() };
        let numbers_alike = |a: f64, k: &str| opt(field(f, k)).map_or(a.is_nan(), |b| near(a, b));
        let single = field(f, "single").as_i64();
        if ids(&g.pairs) != want_ids("pairs")
            || ids(&g.wrong) != want_ids("wrong")
            || g.against as i64 != int(field(f, "against"))
            || g.rows as i64 != int(field(f, "rows"))
            || !numbers_alike(g.step, "step")
            || !numbers_alike(g.k, "k")
            || !numbers_alike(g.v0, "v0")
            || g.single.as_ref().map(|q| q.w.text.parse::<i64>().unwrap_or(-1)) != single
        {
            wrong.push(i);
        }
    }
    c.check("automatic read: db_fit gives 1.7.17's dB axis on 60 seeded label sets", wrong.is_empty(), &wrong);
    let loose = field(labels, "loose");
    let hz_wrong: Vec<&str> = list(field(loose, "hz"))
        .iter()
        .filter(|r| {
            let r = list(r);
            let (v, strict) = hz_loose(text(&r[0]));
            v != opt(&r[1]) || Some(strict) != r[2].as_bool()
        })
        .map(|r| text(&list(r)[0]))
        .collect();
    let db_wrong: Vec<&str> = list(field(loose, "db"))
        .iter()
        .filter(|r| db_loose(text(&list(r)[0])) != opt(&list(r)[1]))
        .map(|r| text(&list(r)[0]))
        .collect();
    c.check(
        "automatic read: hz_loose and db_loose read 1.7.17's numbers from the reader's letters",
        hz_wrong.is_empty() && db_wrong.is_empty(),
        &(hz_wrong, db_wrong),
    );
}

// ---------------------------------------------------------------- test_trace_website.py's label checks

#[test]
fn hz_labels_fail() {
    let mut c = checks();
    let case = case("w1000");
    let rgb = picture("w1000");
    let words = true_words(case);
    let (db, hz): (Vec<Word>, Vec<Word>) = words.iter().cloned().partition(|w| !is_hz(case, w));
    for (n, text) in [
        (2, "Only 2 frequency labels match the grid. Need at least 3 matching labels."),
        (1, "Only 1 frequency label matches the grid. Need at least 3 matching labels."),
    ] {
        let only: Vec<Word> = db.iter().cloned().chain(hz[5..5 + n].iter().cloned()).collect();
        let a = axes_with(&rgb, only, &rules());
        c.check(
            &format!(
                "{n} frequency label(s) read: the frequency label check fails with its own sentence, and the range \
                 check fails with no words (the text survey removed them) ({n})"
            ),
            reason(&a, "axes_hz_labels") == Some(text)
                && failed(&a).contains(&"axes_hz_labels")
                && failed(&a).contains(&"axes_hz_range")
                && reason(&a, "axes_hz_range") == Some(""),
            &(reason(&a, "axes_hz_labels"), failed(&a)),
        );
    }
    let mut six: Vec<Word> = hz[5..11].to_vec();
    for w in &mut six[..2] {
        let v = hz_num(&w.text).expect("a frequency label") * 10.0;
        w.text = if v >= 1000.0 { format!("{}k", eqset::py::fmt_g(v / 1000.0)) } else { eqset::py::fmt_g(v) };
    }
    let a = axes_with(&rgb, db.iter().cloned().chain(six).collect(), &rules());
    c.check(
        "6 frequency labels read, 2 of them 10 times too high: too many labels do not agree, the check fails",
        reason(&a, "axes_hz_labels")
            == Some("4 frequency labels match the grid, and 2 don't. Too many mismatched labels.")
            && failed(&a).contains(&"axes_hz_labels"),
        &reason(&a, "axes_hz_labels"),
    );
}

/// The true words with the dB labels changed (test_trace_website.py's _db): keep [(true dB value, text)]; dB labels
/// not in keep are not read.
fn db_words(case: &Value, keep: &[(i64, &str)]) -> Vec<Word> {
    true_words(case)
        .into_iter()
        .filter_map(|w| {
            if is_hz(case, &w) {
                return Some(w);
            }
            let v = db_num(&w.text).expect("a dB label") as i64;
            keep.iter().find(|(k, _)| *k == v).map(|(_, t)| Word { text: (*t).to_owned(), ..w })
        })
        .collect()
}

/// Python's repr of a dict of whole numbers to texts, as the check's name has it: {60: '60', 65: '65'}.
fn dict_repr(keep: &[(i64, &str)]) -> String {
    format!("{{{}}}", keep.iter().map(|(k, t)| format!("{k}: '{t}'")).collect::<Vec<_>>().join(", "))
}

/// A case of test_db_labels: the dB labels kept (true value, text), the label check's words (None: any), the axis
/// values d1 and d2 (None: any).
type DbCase<'a> = (&'a [(i64, &'a str)], Option<&'a str>, Option<(&'a str, &'a str)>);

#[test]
fn db_labels() {
    let mut c = checks();
    let case = case("w1000");
    let rgb = picture("w1000");
    // (the cases whose check passes also ask that the whole read passes: R24's, with the curve)
    let cases: [DbCase; 5] = [
        (&[(60, "60")], Some("Only one dB label read; assumed 5 dB per grid line"), Some(("80", "40"))),
        (
            &[(70, "10"), (75, "15")],
            Some("Only 2 dB labels match the grid (5 dB per grid line). Need at least 3 matching labels."),
            None,
        ),
        (&[(60, "80"), (65, "85")], None, None),
        (&[(70, "10"), (75, "15"), (60, "60")], None, None),
        (
            &[(60, "60"), (65, "65"), (70, "70"), (45, "15"), (50, "20")],
            Some("3 dB labels match the grid (5 dB per grid line), and 2 don't. Too many mismatched labels."),
            None,
        ),
    ];
    for (keep, words, axis) in cases {
        let a = axes_with(&rgb, db_words(case, keep), &rules());
        let got = reason(&a, "axes_db_labels");
        let values = a.values().2;
        c.check(
            &format!(
                "the dB labels {}: the dB label check fails (3 or more labels that agree, and at most one against for \
                 each 3)",
                dict_repr(keep)
            ),
            failed(&a).contains(&"axes_db_labels")
                && words.is_none_or(|t| got == Some(t))
                && axis
                    .is_none_or(|(d1, d2)| values.as_ref().is_some_and(|v| (v.0.as_str(), v.1.as_str()) == (d1, d2))),
            &(got, failed(&a), values),
        );
    }
}

#[test]
fn db_labels_read_no_more_than_needed() {
    let mut c = checks();
    let case = case("w1000");
    let rgb = picture("w1000");
    let grid = grid_of(&rgb);
    let strip = Truth::new(true_words(case));
    let rules = rules();
    let mut seen = Vec::new();
    for (name, second) in [("the second read of the strip", true), ("the first read of each label's part", false)] {
        let strips_read = Mutex::new(0usize);
        let reader = Only::new(&strip, |s: &Strip, _n: usize| {
            if s.copies > 1 {
                return !second;
            }
            let mut n = strips_read.lock().unwrap_or_else(|e| e.into_inner());
            *n += 1;
            second && *n >= 2
        });
        let db = read_db(&rgb, &reader, &grid, &rules, None).expect("words").expect("dB grid lines");
        seen.push((name, (db.tries, reader.asked().len(), db.pairs.len())));
    }
    let (lines, strips) = (grid.hy.len(), TREATMENTS.len());
    c.check(
        "dB labels: no more reads than needed, and the number of reads told",
        seen == [
            ("the second read of the strip", (2, 2, 9)),
            ("the first read of each label's part", (strips + 1, strips + lines, 9)),
        ],
        &(seen, lines),
    );
}

#[test]
fn db_labels_each_by_itself() {
    let mut c = checks();
    let case = case("w1000");
    let rgb = picture("w1000");
    let grid = grid_of(&rgb);
    let strip = Truth::new(true_words(case));
    let reader = Only::new(&strip, |s: &Strip, _| s.copies > 1);
    let db = read_db(&rgb, &reader, &grid, &rules(), None).expect("words").expect("dB grid lines");
    let asked: Vec<usize> = reader.asked().iter().map(|s| s.copies).collect();
    c.check(
        "dB labels that the strip does not give: read each by itself with 3 copies, and they agree (9 labels, 5 dB)",
        db.pairs.len() == 9
            && db.step == -5.0
            && db.against == 0
            && asked.contains(&LABEL_COPIES)
            && asked.iter().filter(|&&n| n == 1).count() == TREATMENTS.len(),
        &(db.pairs.len(), &asked[..8.min(asked.len())]),
    );
}

#[test]
fn db_range() {
    let mut c = checks();
    let case = case("w1000");
    let rgb = picture("w1000");
    let all: Vec<i64> = (40..=80).step_by(5).collect();
    let texts = |f: &dyn Fn(i64) -> i64| -> Vec<(i64, String)> { all.iter().map(|&v| (v, f(v).to_string())).collect() };
    let as_keep = |k: &[(i64, String)]| -> Vec<Word> {
        let keep: Vec<(i64, &str)> = k.iter().map(|(v, t)| (*v, t.as_str())).collect();
        db_words(case, &keep)
    };
    let a = axes_with(&rgb, as_keep(&texts(&|v| v + 60)), &rules());
    c.check(
        "all dB labels read 60 dB too high (they agree): the dB range check fails, its highest value is not usual",
        reason(&a, "axes_db_range")
            == Some("Detected dB range is 100 to 140 dB. Unusual range for an IEM or headphone graph.")
            && !failed(&a).contains(&"axes_db_labels"),
        &(reason(&a, "axes_db_range"), failed(&a)),
    );
    let a = axes_with(&rgb, as_keep(&texts(&|v| 120 - v)), &rules());
    c.check(
        "dB labels that rise downwards (a dB axis always falls downwards): they do not agree, the label check fails",
        reason(&a, "axes_db_labels") == Some("Detected dB labels don't match each other") && !failed(&a).is_empty(),
        &(reason(&a, "axes_db_labels"), failed(&a)),
    );
    let half = [(60, "60"), (65, "65"), (70, "70"), (45, "47.5"), (50, "52.5"), (75, "77.5")];
    let a = axes_with(&rgb, db_words(case, &half), &rules());
    c.check(
        "3 dB labels at their grid lines and 3 half-way between two grid lines: the 3 do not agree, too many against",
        reason(&a, "axes_db_labels")
            == Some("3 dB labels match the grid (5 dB per grid line), and 3 don't. Too many mismatched labels.")
            && !failed(&a).is_empty(),
        &reason(&a, "axes_db_labels"),
    );
    let a = axes_with(&rgb, as_keep(&texts(&|v| v - 60)), &rules());
    c.check(
        "all dB labels read 60 dB too low (they agree): the dB range check fails, its values are not usual",
        reason(&a, "axes_db_range")
            == Some("Detected dB range is -20 to 20 dB. Unusual range for an IEM or headphone graph.")
            && !failed(&a).contains(&"axes_db_labels")
            && failed(&a).contains(&"axes_db_range"),
        &(reason(&a, "axes_db_range"), failed(&a)),
    );
    let twelve = case_axes("w1000-db-60-72");
    c.check(
        "an axis of 12 dB: the dB range check fails, its span is not usual",
        reason(&twelve, "axes_db_range")
            == Some("Detected dB range is 60 to 72 dB. Unusual range for an IEM or headphone graph.")
            && failed(&twelve).contains(&"axes_db_range"),
        &reason(&twelve, "axes_db_range"),
    );
    let forty = case_axes("w1000-db-55-95");
    c.check(
        "an axis of 55 dB to 95 dB: the dB range check passes, and 1 Axes' note gives the two axes",
        reason(&forty, "axes_db_range") == Some("Detected dB range is 55 to 95 dB.")
            && !failed(&forty).contains(&"axes_db_range")
            && forty.note == "Axes: 20 Hz to 20 kHz, 55 to 95 dB",
        &(reason(&forty, "axes_db_range"), &forty.note),
    );
}

/// A core look-alike's axes, read with its true words.
fn case_axes(name: &str) -> Axes {
    axes_with(&picture(name), true_words(case(name)), &rules())
}

/// A reader that gives one of Windows' errors for every picture.
struct Broken;

impl Reader for Broken {
    fn words(&self, _p: &Part, _rgb: &[u8], _w: usize, _h: usize) -> Result<Vec<Word>, ReadError> {
        Err(ReadError::Failed("[WinError 5] Access is denied".into()))
    }
}

/// A stand-in that reads the frequency labels' strip with the true words and gives an error for the dB labels.
struct DbError(Truth);

impl Strips for DbError {
    fn read(&self, rgb: &Rgb, s: Strip) -> Result<Vec<StripWord>, ReadError> {
        if s.x1 - s.x0 > 0.2 * rgb.width as f64 {
            self.0.read(rgb, s)
        } else {
            Err(ReadError::Failed("a stand-in's error at the dB labels".into()))
        }
    }
}

#[test]
fn errors_of_the_text_reader() {
    let mut c = checks();
    let rgb = picture("w1000");
    let reading = Reading::new(&Broken);
    let a = axes(&rgb, Some(&reading), Want::Any, &rules(), None);
    c.check(
        "a text reader that gives an other error: a fixed sentence, without the error's own text",
        reason(&a, "axes_hz_labels") == Some("Couldn't read frequency labels. Windows OCR returned an error")
            && !reason(&a, "axes_db_labels").unwrap_or("WinError").contains("WinError"),
        &(reason(&a, "axes_hz_labels"),),
    );
    let a = axes(&rgb, Some(&DbError(Truth::new(true_words(case("w1000"))))), Want::Any, &rules(), None);
    let four: Vec<(&str, bool, &str)> = a.checks[2..6].iter().map(|k| (k.name, k.ok, k.reason.as_str())).collect();
    c.check(
        "an error at the dB labels only: the frequency label check and the frequency range check both pass, the dB \
         label check gives the fixed sentence",
        a.checks[2..4].iter().all(|k| k.ok)
            && reason(&a, "axes_db_labels") == Some("Couldn't read dB labels. Windows OCR returned an error"),
        &four,
    );
    let unavailable = |words: &str| tracer::auto::labels::why_not(&ReadError::Unavailable(words.into()));
    c.check(
        "automatic read: the reader's \"unavailable\" words become a sentence of their own after \"Couldn't read … \
         labels.\" (a capital first letter, an end period when it has none)",
        unavailable("no text reader for this language (a stand-in for the test)")
            == " No text reader for this language (a stand-in for the test)."
            && unavailable("Windows OCR unavailable. In Windows Settings > Time & language > Language, add English with Optical character recognition.")
                == " Windows OCR unavailable. In Windows Settings > Time & language > Language, add English with Optical character recognition."
            && unavailable("  ").is_empty(),
        &unavailable("no text reader for this language (a stand-in for the test)"),
    );
    let none = axes(&rgb, None, Want::Any, &rules(), None);
    c.check(
        "automatic read: with no text reader at all, the label checks say only that the labels weren't read, and the \
         range checks fail with no words",
        reason(&none, "axes_hz_labels") == Some("Couldn't read frequency labels.")
            && reason(&none, "axes_db_labels") == Some("Couldn't read dB labels.")
            && reason(&none, "axes_hz_range") == Some("")
            && reason(&none, "axes_db_range") == Some("")
            && failed(&none)[..1] == ["axes_hz_labels"],
        &none.checks,
    );
}

#[test]
fn treatments_in_sequence() {
    let mut c = checks();
    let case = case("w1000");
    let rgb = picture("w1000");
    let grid = grid_of(&rgb);
    let strip = Truth::new(true_words(case));
    let reader = Only::new(&strip, |s: &Strip, _| s.how == Treatment::Gray);
    let hz = read_hz(&rgb, &reader, &grid, &rules()).expect("words");
    let tried: Vec<(f64, bool)> =
        reader.asked().iter().map(|s| ((s.k * 100.0).round() / 100.0, s.how == Treatment::Gray)).collect();
    c.check(
        "frequency labels that only the gray treatment gives: read at the second treatment (6 times, gray)",
        hz.agree.len() >= 4 && tried == [(2.4, false), (3.6, true)],
        &(hz.agree.len(), tried),
    );
}

#[test]
fn loose_letters() {
    let mut c = checks();
    let hz: Vec<(Option<f64>, bool)> = ["1.5k", "4o", "2oHt", "1ok", "Hz", "2e"].iter().map(|s| hz_loose(s)).collect();
    let db: Vec<Option<f64>> = ["65", "SS", "oos", "x"].iter().map(|s| db_loose(s)).collect();
    c.check(
        "the letters that the text reader gives for the website's digits are read as digits (a zero with a line through \
         it, 5, 1), and a strict number stays strict",
        hz == [
            (Some(1500.0), true),
            (Some(40.0), false),
            (Some(20.0), false),
            (Some(10000.0), false),
            (None, false),
            (Some(20.0), false),
        ] && db == [Some(65.0), Some(55.0), Some(5.0), None],
        &(hz, db),
    );
}

// ---------------------------------------------------------------- test_trace_real_page.py's label checks

#[test]
fn light_labels_just_under_light_lines() {
    let mut c = checks();
    let a = axes_with(
        &picture("w1300-light-labels"),
        true_words(case("w1300-light-labels")),
        &Rules { labels_up: 0.0, ..rules() },
    );
    c.check(
        "with one read from the lines' ends only, the frequency labels are not read",
        failed(&a).contains(&"axes_hz_labels"),
        &failed(&a),
    );
}

#[test]
fn db_labels_written_on_their_grid_lines() {
    let mut c = checks();
    let case = case("w1000-labels-on-lines");
    let rgb = picture("w1000-labels-on-lines");
    let rows: Vec<f64> = list(field(field(case, "truth"), "db_rows")).iter().map(number).collect();
    let gap = (rows[1] - rows[0]).abs();
    let whole = Truth::new(true_words(case));
    // (a text reader that needs each small label by itself, whole: a word only in a part under 1.2 grid rows high
    // that has the word's middle in its middle third)
    let reader = With(|rgb: &Rgb, s: Strip| {
        let ws = whole.read(rgb, s).expect("true words");
        if s.x1 - s.x0 > 0.2 * rgb.width as f64 {
            return ws;
        }
        if s.y1 - s.y0 > 1.2 * gap {
            return Vec::new();
        }
        ws.into_iter()
            .filter(|w| ((w.word.y0 + w.word.y1) / 2.0 - (s.y0 + s.y1) / 2.0).abs() <= (s.y1 - s.y0) / 6.0)
            .collect()
    });
    let best = read_db(&rgb, &reader, &grid_of(&rgb), &rules(), None).expect("words").expect("dB grid lines");
    c.check(
        "the dB labels on their lines are read in the parts around the lines",
        best.pairs.len() >= 5 && best.against == 0 && best.step == -5.0,
        &(best.pairs.len(), best.against),
    );
}

fn label(v: f64, x: f64, text: &str) -> HzLabel {
    HzLabel { v, x, n: 1, w: Word { text: text.into(), x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 }, strict: true, tick: None }
}

#[test]
fn frequency_labels_read_without_their_k() {
    let mut c = checks();
    let (a, b) = (100.0, 400.0);
    let at = |f: f64| a + b * (f / 20.0).log10();
    let low = [20.0, 30.0, 50.0, 100.0, 200.0, 500.0];
    let high = [1000.0, 2000.0, 3000.0, 5000.0, 10000.0, 15000.0, 20000.0];
    let mut seen: Vec<HzLabel> = low.iter().map(|&f| label(f, at(f), &format!("{f}"))).collect();
    seen.extend(high.iter().map(|&f| label(f / 1000.0, at(f), &format!("{}", f / 1000.0))));
    let rules = Rules::default();
    let g = votes(&seen, a, b, &rules);
    c.check(
        "the labels with no k count with the others",
        g.shift == Some(0) && g.against == 0 && g.agree.len() == low.len() + high.len(),
        &(g.shift, &g.agree, g.against),
    );
    let g = votes(&seen, a, b, &Rules { k_lost: 0, ..Rules::default() });
    c.check("without the rule they are against", g.against >= low.len(), &(g.shift, g.against));
    let only: Vec<HzLabel> = seen[low.len()..].to_vec();
    let g = votes(&only, a, b, &rules);
    c.check(
        "with no label under 1 kHz the vote stays a thousandth (the axis check then fails)",
        g.shift == Some(-3),
        &g.shift,
    );
    let mut mixed = seen.clone();
    mixed.push(label(0.1, at(100.0), "0.1"));
    let g = votes(&mixed, a, b, &rules);
    c.check(
        "a thousandth read under 1 kHz too: no label is moved",
        g.shift == Some(-3) && g.against == low.len(),
        &(g.shift, g.against),
    );
}

fn cand(p: f64, v: f64) -> Cand {
    Cand { p, v, w: Word { text: String::new(), x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 }, strict: true, n: 3 }
}

#[test]
fn one_wrong_db_value_at_two_rows() {
    let mut c = checks();
    let gap = 40.0;
    let right: Vec<Cand> = (0..4).map(|i| cand(100.0 + gap * 2.0 * f64::from(i), 85.0 - 10.0 * f64::from(i))).collect();
    let wrong: Vec<Cand> = [4.0, 5.0].iter().map(|&i| cand(100.0 + gap * 2.0 * i, 64.0)).collect();
    let rules = Rules::default();
    let best = db_fit(&[right.clone(), wrong.clone()].concat(), gap, &rules);
    c.check(
        "the same wrong value at two rows counts once",
        best.pairs.len() == 4 && best.against == 1 && labels_ok(4, best.against),
        &(best.pairs.len(), best.against),
    );
    let other = vec![wrong[0].clone(), Cand { v: 31.0, ..wrong[1].clone() }];
    let best = db_fit(&[right.clone(), other].concat(), gap, &rules);
    c.check(
        "two different wrong values count twice, and the labels are refused",
        best.against == 2 && !labels_ok(4, best.against),
        &best.against,
    );
    let off = Rules { same_once: false, ..Rules::default() };
    c.check("without the rule the two rows count twice", db_fit(&[right, wrong].concat(), gap, &off).against == 2, &"");
}

#[test]
fn minus_zero_read_as_zero() {
    let mut c = checks();
    let rows = [100.0, 130.0, 160.0, 190.0, 220.0];
    let grid = Grid {
        x0: 100.0,
        x1: 1000.0,
        y0: 90,
        y1: 230,
        fit: Fit { a: 100.0, b: 300.0, hits: 25, extra: 0, err: 0.0, resid: Vec::new(), few: false },
        vx: Vec::new(),
        hy: rows.iter().map(|&r| (r, 1.0)).collect(),
        bg: [255.0; 3],
        noise: 0.0,
        d: std::sync::Arc::new(Vec::new()),
        width: 1100,
        height: 300,
    };
    let at = |text: &str, r: f64| StripWord {
        word: Word { text: text.into(), x0: 103.0, y0: r - 12.0, x1: 113.0, y1: r - 2.0 },
        copy: 0,
    };
    let reads = Mutex::new(0);
    // (the reader gives the 0 dB label as "0", then as "-0", then as "5")
    let reader = With(|_: &Rgb, _: Strip| {
        let mut n = reads.lock().expect("the count of reads");
        *n += 1;
        match *n {
            1 => vec![at("10", 100.0), at("0", 160.0)],
            2 => vec![at("-0", 160.0)],
            3 => vec![at("5", 160.0), at("-5", 190.0)],
            _ => Vec::new(),
        }
    });
    let best = read_db(&Rgb::new(1, 1, vec![255; 3]), &reader, &grid, &rules(), None).expect("words").expect("lines");
    let pairs: Vec<(f64, f64)> = best.pairs.iter().map(|q| (q.p, q.v)).collect();
    c.check(
        "automatic read: a dB label read as \"-0\" counts with the readings of \"0\" at its grid line, as in 1.7.17 (3 \
         labels match after the third read)",
        pairs == [(100.0, 10.0), (160.0, 0.0), (190.0, -5.0)] && best.against == 0 && best.tries == 3,
        &(pairs, best.against, best.tries),
    );
}

#[test]
fn labels_of_a_small_graph_are_enlarged_more() {
    let mut c = checks();
    let case = case("w450");
    let rgb = picture("w450");
    let grid = grid_of(&rgb);
    let strip = Truth::new(true_words(case));
    let reader = Only::new(&strip, |_: &Strip, _| true);
    let _ = read_hz(&rgb, &reader, &grid, &rules());
    let w = 3.0 * grid.fit.b;
    let k = reader.asked()[0].k;
    c.check(
        "a grid 450 px wide: its frequency labels are enlarged 4 * 600 / 450 times",
        (k - 2400.0 / w).abs() < 0.01 && k > 5.0,
        &(k, w),
    );
    let reader = Only::new(&strip, |_: &Strip, _| true);
    let _ = read_hz(&rgb, &reader, &grid, &Rules { small_grid: 600.0, ..rules() });
    c.check("without the rule 4 times", reader.asked()[0].k == 4.0, &reader.asked()[0].k);
}

#[test]
fn db_labels_read_only_with_stronger_edges() {
    let mut c = checks();
    let case = case("w1000");
    let rgb = picture("w1000");
    let grid = grid_of(&rgb);
    let whole = Truth::new(true_words(case));
    let width = rgb.width as f64;
    let reader = Only::new(&whole, |s: &Strip, _| s.x1 - s.x0 > 0.2 * width || s.how == Treatment::Sharp);
    let best = read_db(&rgb, &reader, &grid, &rules(), None).expect("words").expect("dB grid lines");
    c.check(
        "the dB labels are read in the last reads",
        best.pairs.len() >= 5 && best.against == 0,
        &(best.pairs.len(), best.against),
    );
    let reader = Only::new(&whole, |s: &Strip, _| s.x1 - s.x0 > 0.2 * width || s.how == Treatment::Sharp);
    let best = read_db(&rgb, &reader, &grid, &Rules { sharp: false, ..rules() }, None).expect("words").expect("lines");
    c.check("without them no label is read", best.pairs.is_empty(), &best.pairs.len());
}

// ---------------------------------------------------------------- the words of the axes' checks

#[test]
fn db_range_of_a_target() {
    let mut c = checks();
    let usual = db_range_check(-40.0, 0.0, true);
    let low = db_range_check(-50.0, -10.0, true);
    let meas = db_range_check(-20.0, 20.0, false);
    c.check(
        "db_range_check: -40 dB to 0 dB is usual for a target (DB_TARGET_LOWEST -40)",
        usual.ok && usual.reason == "Detected dB range is -40 to 0 dB.",
        &usual,
    );
    c.check(
        "db_range_check: -50 dB to -10 dB is not usual for a target, with the words of a target",
        !low.ok && low.reason == "Detected dB range is -50 to -10 dB. Unusual range for a target graph.",
        &low,
    );
    c.check(
        "db_range_check: -20 dB to 20 dB is not usual for a measurement, with the words of a measurement",
        !meas.ok && meas.reason == "Detected dB range is -20 to 20 dB. Unusual range for an IEM or headphone graph.",
        &meas,
    );
}

#[test]
fn the_words_of_the_axes() {
    let mut c = checks();
    let words = [
        agree_words(3, 1, "frequency", "", true),
        agree_words(1, 0, "frequency", "", false),
        agree_words(9, 0, "dB", " (5 dB per grid line)", true),
        agree_words(3, 2, "dB", " (2.5 dB per grid line)", false),
    ];
    c.check(
        "automatic read: the labels' words count in the singular for one, and say why they fail",
        words
            == [
                "3 frequency labels match the grid, and 1 doesn't.",
                "Only 1 frequency label matches the grid. Need at least 3 matching labels.",
                "9 dB labels match the grid (5 dB per grid line).",
                "3 dB labels match the grid (2.5 dB per grid line), and 2 don't. Too many mismatched labels.",
            ],
        &words,
    );
    let check = |name: &'static str, ok: bool, reason: &str| Check { name, ok, reason: reason.into() };
    let both =
        [check("axes_hz_range", true, "The frequency axis is 20 Hz to 20 kHz."), db_range_check(40.0, 80.0, false)];
    let failing = [
        check("axes_hz_range", false, "Detected frequency range is 2 Hz to 2 kHz; expected 20 Hz to 20 kHz"),
        db_range_check(40.0, 80.0, false),
    ];
    let notes =
        [axes_words(&both, Some((40.0, 80.0))), axes_words(&failing, Some((40.0, 80.0))), axes_words(&both, None)];
    c.check(
        "automatic read: 1 Axes' note gives the two axes when both range checks pass, else the reasons of the two",
        notes
            == [
                "Axes: 20 Hz to 20 kHz, 40 to 80 dB",
                "Detected frequency range is 2 Hz to 2 kHz; expected 20 Hz to 20 kHz. Detected dB range is 40 to 80 dB.",
                "The frequency axis is 20 Hz to 20 kHz. Detected dB range is 40 to 80 dB.",
            ],
        &notes,
    );
}

#[test]
fn the_words_of_each_axes_check() {
    let mut c = checks();
    let text_page = png_in(&auto_dir(), text(field(part("text_only"), "file")));
    let a = axes_with(&text_page, Vec::new(), &rules());
    let got: Vec<(&str, bool, &str)> = a.checks.iter().map(|k| (k.name, k.ok, k.reason.as_str())).collect();
    c.check(
        "automatic read: a page of text only: axes_plot fails with \"No graph grid found\", and no other check comes",
        got == [("axes_plot", false, "No graph grid found")] && a.crop.is_none(),
        &got,
    );
    let all = Rules { faint_ends: tracer::auto::ALL_ENDS, ..rules() };
    let a = axes_with(&picture("w1000-no-ends"), true_words(case("w1000-no-ends")), &all);
    let got: Vec<(&str, bool, &str)> = a.checks.iter().map(|k| (k.name, k.ok, k.reason.as_str())).collect();
    c.check(
        "automatic read: grid lines that make no ticks of the website's: axes_plot fails with \"Grid lines don't match \
         the expected graph layout\"",
        got == [("axes_plot", false, "Grid lines don't match the expected graph layout")],
        &got,
    );
    let a = axes_with(&picture("w1000"), Vec::new(), &rules());
    c.check(
        "automatic read: no label read at all: the label checks say a larger image can help, the range checks fail \
         with no words",
        reason(&a, "axes_hz_labels") == Some("Couldn't read frequency labels. Try a larger image.")
            && reason(&a, "axes_db_labels") == Some("Couldn't read dB labels. Try a larger image.")
            && reason(&a, "axes_hz_range") == Some("")
            && reason(&a, "axes_db_range") == Some("")
            && a.values().2.is_none()
            && (a.values().0.as_str(), a.values().1.as_str()) == ("20", "20000"),
        &a.checks,
    );
    let case = case("w1000");
    let scaled = |times: f64| -> Vec<Word> {
        true_words(case)
            .into_iter()
            .map(|w| {
                if !is_hz(case, &w) {
                    return w;
                }
                let v = hz_num(&w.text).expect("a frequency label") * times;
                let text = if v >= 1000.0 { format!("{}k", eqset::py::fmt_g(v / 1000.0)) } else { eqset::py::fmt_g(v) };
                Word { text, ..w }
            })
            .collect()
    };
    let (high, low) =
        (axes_with(&picture("w1000"), scaled(10.0), &rules()), axes_with(&picture("w1000"), scaled(0.1), &rules()));
    c.check(
        "automatic read: frequency labels ten times too high or too low: the range check fails and gives the range \
         read, and the axis values are the labels'",
        reason(&high, "axes_hz_range")
            == Some("Detected frequency range is 200 Hz to 200 kHz; expected 20 Hz to 20 kHz")
            && reason(&low, "axes_hz_range")
                == Some("Detected frequency range is 2 Hz to 2 kHz; expected 20 Hz to 20 kHz")
            && failed(&high) == ["axes_hz_range"]
            && (high.values().0.as_str(), low.values().0.as_str()) == ("200", "2"),
        &(reason(&high, "axes_hz_range"), reason(&low, "axes_hz_range"), failed(&high)),
    );
}
