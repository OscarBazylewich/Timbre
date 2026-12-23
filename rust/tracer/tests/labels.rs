//! The axis labels against python-final (fixtures\core.json, recorded by rust\tools\record_tracer_fixtures.py):
//! each form of the sample graph read part by part with the words Windows' reader gave 1.7.17 (found by each part's
//! place and enlargement), the labels' numbers, joined words, labels matched to grid lines, SciPy's zoom; and the
//! checks of tests\tracer\test_ocr.py and test_pictures_hostile.py that are the tracer's logic (their names kept).

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use base::text_reader::{ReadError, Word};
use common::*;
use testkit::checks;
use tracer::core_axes::CANT_READ_AXES;
use tracer::labels::{
    HZ_NOT_READ, LabelsRead, OCR_SIDE, Pair, Part, Reader, db_num, db_pairs, hz_num, hz_pairs, join_words,
    pairs_on_one_line, read_region, zoom_linear,
};
use tracer::{CalLine, Line, Rgb, Tracer, Typed, ValueBox};

fn form(i: usize) -> &'static base::pyjson::Value {
    &list(part("pictures"))[i]
}

/// A tracer that loaded a recorded form of the sample graph.
fn loaded(f: &base::pyjson::Value) -> Tracer {
    let mut t = Tracer::new();
    t.load(png(text(field(f, "file"))), "Sample IEM", field(f, "jpeg").as_bool() == Some(true));
    t
}

fn pairs(v: &base::pyjson::Value) -> Option<Vec<Pair>> {
    v.as_list().map(|l| {
        l.iter().map(|p| Pair { p: number(field(p, "p")), v: number(field(p, "v")), w: word(field(p, "w")) }).collect()
    })
}

fn same_pairs(a: &Option<Vec<Pair>>, b: &Option<Vec<Pair>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter().zip(b).all(|(x, y)| same(x.p, y.p) && same(x.v, y.v) && same_word(&x.w, &y.w))
        }
        (None, None) => true,
        _ => false,
    }
}

/// The label read as the window runs it: started, read off the window's thread with `reader`, then used.
fn read_labels(t: &mut Tracer, reader: &dyn Reader) -> Result<Option<String>, ReadError> {
    let job = t.start_label_read().expect("a picture to read");
    match job.read(reader, &|| true) {
        Ok(res) => Ok(t.use_labels(&res, &job.before)),
        Err(e) => Err(e),
    }
}

/// A reader that has no text reader language (as test_no_text_reader_said's stand-in).
struct NoReader;

impl Reader for NoReader {
    fn words(&self, _: &Part, _: &[u8], _: usize, _: usize) -> Result<Vec<Word>, ReadError> {
        Err(ReadError::Unavailable("No text reader for this language (a stand-in for the test).".into()))
    }
}

#[test]
fn axis_labels_read() {
    let mut c = checks();
    let f = form(0);
    let mut t = loaded(f);
    let reader = Recorded::new(field(f, "reads"));
    let said = read_labels(&mut t, &reader);
    c.check(
        "trace: the axis labels read (+90 to +40 dB; the Hz labels match the gridlines), or said when Windows has no text reader",
        (t.v.d1.as_str(), t.v.d2.as_str()) == ("90", "40") && t.axis_note.contains("frequency labels match the grid"),
        &(said, &t.axis_note),
    );
}

#[test]
fn no_text_reader_said() {
    let mut c = checks();
    let mut t = loaded(form(0));
    let job = t.start_label_read().expect("a picture to read");
    let note = match job.read(&NoReader, &|| true) {
        Err(ReadError::Unavailable(why) | ReadError::Failed(why)) => t.labels_unread(job.token, &job.before, &why),
        Ok(_) => None,
    };
    c.check(
        "trace: with no text reader in Windows, the tracer says it couldn't read the axis labels, and why (the values are typed instead; the reason's own end period is not doubled)",
        note.is_some()
            && t.axis_note.contains(
                "Couldn't read axis labels: No text reader for this language (a stand-in for the test). Enter the values manually.",
            )
            && !t.axis_note.contains(".."),
        &t.axis_note,
    );
}

#[test]
fn every_form_read_as_in_1_7_17() {
    let mut c = checks();
    for f in list(part("pictures")) {
        let name = text(field(f, "name"));
        let mut t = loaded(f);
        let reader = Recorded::new(field(f, "reads"));
        let job = t.start_label_read().expect("a picture to read");
        let mut wrong = Vec::new();
        match job.read(&reader, &|| true) {
            Err(e) => wrong.push(format!("the read stopped: {e:?}")),
            Ok(res) => {
                let want = field(f, "res");
                if !same_pairs(&res.hz, &pairs(field(want, "hz"))) || !same_pairs(&res.db, &pairs(field(want, "db"))) {
                    wrong.push(format!("read {:?} {:?}", res.hz, res.db));
                }
                let said = t.use_labels(&res, &job.before);
                if said.as_deref() != field(f, "said").as_str() {
                    wrong.push(format!("said {said:?}"));
                }
                wrong.extend(state_diff(&t, field(f, "read")));
                wrong.extend(calib_diff(&t, field(f, "read_calib")));
            }
        }
        let asked = reader.asked.lock().map(|a| a.clone()).unwrap_or_default();
        if asked != reader.recorded() {
            wrong.push(format!("parts asked {asked:?}, 1.7.17 {:?}", reader.recorded()));
        }
        wrong.extend(reader.wrong.lock().map(|w| w.clone()).unwrap_or_default());
        c.check(
            &format!("labels: the sample graph ({name}) is read as 1.7.17 reads it: the same parts at the same enlargements (pixels and sizes), the labels matched to the same grid lines, and the same values, lines, note and green boxes after"),
            wrong.is_empty(),
            &wrong,
        );
    }
}

#[test]
fn a_late_read_is_dropped() {
    let mut c = checks();
    let f = form(0);
    let mut t = loaded(f);
    let reader = Recorded::new(field(f, "reads"));
    let job = t.start_label_read().expect("a picture to read");
    let res = job.read(&reader, &|| true).expect("the recorded words");
    // (a new picture meanwhile: the read's answer is not the tracer's any more)
    t.load(png("sample-shrunk-60.png"), "Another", false);
    let before = (t.v.clone(), t.cal, t.axis_note.clone());
    let dropped = t.use_labels(&res, &job.before).is_none();
    let error_dropped = t.labels_unread(job.token, &job.before, "an error").is_none();
    let unchanged = (t.v.clone(), t.cal, t.axis_note.clone()) == before;
    // (a second read started meanwhile: the first one's answer is dropped too)
    let first = t.start_label_read().expect("a picture to read");
    let second = t.start_label_read().expect("a picture to read");
    let res = first.read(&reader, &|| true).expect("the recorded words");
    c.check(
        "labels: a label read of a picture that changed meanwhile, or of a read that another replaced, is dropped and changes nothing",
        dropped && error_dropped && unchanged && t.use_labels(&res, &first.before).is_none() && second.token == t.label_token,
        &(dropped, error_dropped, unchanged),
    );
    // (no longer wanted after the first try: the second, at 2x, isn't made)
    let mut t = loaded(form(4));
    let job = t.start_label_read().expect("a picture to read");
    let reader = Recorded::new(field(form(4), "reads"));
    let _ = job.read(&reader, &|| false);
    let asked = reader.asked.lock().map(|a| a.clone()).unwrap_or_default();
    c.check(
        "labels: the second try at 2x is made only while the read is still wanted",
        !asked.is_empty() && asked.iter().all(|a| a.ends_with("at 4")),
        &asked,
    );
}

#[test]
fn a_label_read_keeps_what_the_user_set_meanwhile() {
    let mut c = checks();
    let f = form(0);
    let base = loaded(f);
    // (the read's answer depends on the picture alone: read once, then given to each tracer that started a read)
    let res = {
        let job = base.clone().start_label_read().expect("a picture to read");
        job.read(&Recorded::new(field(f, "reads")), &|| true).expect("the recorded words")
    };
    let (mut typed, mut dragged) = (Vec::new(), Vec::new());
    for case in list(part("marked_reads")) {
        let name = text(field(case, "name"));
        let mut t = base.clone();
        let job = t.start_label_read().expect("a picture to read");
        assert_eq!(job.token, res.token, "the read's answer is this read's");
        // (while it reads: two values typed as the boxes take them, or a line dragged and let go)
        let taken = match name {
            "dB typed" => [(ValueBox::D1, "80"), (ValueBox::D2, "30")].map(|(k, s)| t.typed(k, s)),
            "Hz typed" => [(ValueBox::F1, "25"), (ValueBox::F2, "16000")].map(|(k, s)| t.typed(k, s)),
            _ => {
                let (line, at) = if name == "a red line dragged" { (CalLine::Y1, 150.0) } else { (CalLine::X2, 900.0) };
                t.move_line(line, at, 1.0);
                t.fit_settings();
                [Typed::Used, Typed::Used]
            }
        };
        let (v, cal, grid) = (t.v.clone(), t.cal, t.grid_x.clone());
        let said = t.use_labels(&res, &job.before);
        let kept = match name {
            "dB typed" | "a red line dragged" => {
                (&t.v.d1, &t.v.d2, t.cal.y1, t.cal.y2) == (&v.d1, &v.d2, cal.y1, cal.y2)
            }
            _ => (&t.v.f1, &t.v.f2, t.cal.x1, t.cal.x2, &t.grid_x) == (&v.f1, &v.f2, cal.x1, cal.x2, &grid),
        };
        let mut d = state_diff(&t, field(case, "state"));
        d.extend(calib_diff(&t, field(case, "calib")));
        if said.as_deref() != field(case, "said").as_str() {
            d.push(format!("said {said:?}"));
        }
        if !kept {
            d.push("the read changed what the user set".into());
        }
        if taken != [Typed::Used, Typed::Used] {
            d.push(format!("the boxes took {taken:?}"));
        }
        if name.ends_with("typed") { &mut typed } else { &mut dragged }.push((name, d));
    }
    let wrong = |cases: &[(&str, Vec<String>)]| cases.len() != 2 || cases.iter().any(|(_, d)| !d.is_empty());
    c.check(
        "labels: a dB or Hz value typed while the labels are read is the user's: the read writes over neither the values nor their lines and takes the other axis, as in 1.7.17",
        !wrong(&typed),
        &typed,
    );
    c.check(
        "labels: a red or blue line dragged while the labels are read is the user's: the read neither moves it nor changes its values and takes the other axis, as in 1.7.17",
        !wrong(&dragged),
        &dragged,
    );
}

#[test]
fn labels_read_four_times_larger_then_two() {
    let mut c = checks();
    let t = loaded(form(0));
    let job = {
        let mut t = t.clone();
        t.start_label_read().expect("a picture to read")
    };
    let counted = AtomicUsize::new(0);
    struct Count<'a>(&'a AtomicUsize, std::sync::Mutex<Vec<(f64, f64)>>);
    impl Reader for Count<'_> {
        fn words(&self, part: &Part, _: &[u8], _: usize, _: usize) -> Result<Vec<Word>, ReadError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            self.1.lock().unwrap_or_else(|e| e.into_inner()).push((part.scale, part.k));
            Ok(Vec::new())
        }
    }
    let reader = Count(&counted, Default::default());
    let res = job.read(&reader, &|| true).expect("no error");
    let scales = reader.1.lock().map(|s| s.clone()).unwrap_or_default();
    c.check(
        "labels: the parts beside and under the plot (and just inside its left edge) are read 4 times larger, then 2 times when a side read nothing",
        res.hz.is_none() && res.db.is_none() && counted.load(Ordering::Relaxed) == 8
            && scales[..4].iter().all(|s| s.0 == 4.0) && scales[4..].iter().all(|s| s.0 == 2.0),
        &scales,
    );
}

#[test]
fn numbers_of_many_digits() {
    let mut c = checks();
    let said = [
        db_num(&"9".repeat(300)),
        db_num(&"9".repeat(400)),
        hz_num(&("9".repeat(300) + "k")),
        db_num("+85dB"),
        db_num("\u{2212}12"),
        hz_num("20k"),
        hz_num("1.5kHz"),
    ];
    c.check(
        "labels: a number of more than 6 digits is no label; real labels are read",
        said == [None, None, None, Some(85.0), Some(-12.0), Some(20000.0), Some(1500.0)],
        &said,
    );
    let labels = part("labels");
    let mut wrong = Vec::new();
    for (key, f) in [("db_num", db_num as fn(&str) -> Option<f64>), ("hz_num", hz_num)] {
        for case in list(field(labels, key)) {
            let (s, want) = (text(&list(case)[0]), maybe(&list(case)[1]));
            if !same_maybe(f(s), want) {
                wrong.push((key, s.to_owned(), f(s)));
            }
        }
    }
    c.check(
        "labels: every recorded text gives 1.7.17's dB and Hz numbers (dashes, dB and Hz, k, digits of other scripts, up to 6 digits each side of the point)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn a_region_too_large_for_the_text_reader() {
    let mut c = checks();
    let mut t = Tracer::new();
    t.load(Arc::new(Rgb::filled(300, 12000, [255, 255, 255])), "tall", false);
    struct Sizes(std::sync::Mutex<Vec<(usize, usize)>>);
    impl Reader for Sizes {
        fn words(&self, _: &Part, _: &[u8], w: usize, h: usize) -> Result<Vec<Word>, ReadError> {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).push((h, w));
            Ok(Vec::new())
        }
    }
    let given = Sizes(Default::default());
    let px = t.px.clone().expect("the picture");
    let read = read_region(&px, &given, 0, 0, 300, 12000, 2.0);
    let given = given.0.lock().map(|g| g.clone()).unwrap_or_default();
    c.check(
        "labels: a region taller than the reader takes is made smaller to fit",
        read.is_ok() && !given.is_empty() && given[0].0.max(given[0].1) <= OCR_SIDE,
        &given,
    );
}

#[test]
fn a_position_that_is_not_a_number() {
    let mut c = checks();
    let at = |text: String, y: f64| Word { text, x0: 0.0, y0: y, x1: 10.0, y1: y + 10.0 };
    // (rows far apart, given from the last to the first, every fifth with no place)
    let ws: Vec<Word> =
        (0..100).rev().map(|i| at(i.to_string(), if i % 5 == 0 { f64::NAN } else { f64::from(i) * 100.0 })).collect();
    let got: Vec<i32> = join_words(&ws).iter().map(|w| w.text.parse().unwrap()).collect();
    let placed: Vec<i32> = (0..100).filter(|i| i % 5 != 0).collect();
    c.check(
        "labels: a word whose position is not a number goes after the others, which keep their reading order",
        got.len() == 100 && got[..80] == placed && got[80..].iter().all(|i| i % 5 == 0),
        &got,
    );
}

#[test]
fn words_joined_and_matched() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("join_words")) {
        let ws: Vec<Word> = list(field(case, "words")).iter().map(word).collect();
        let want: Vec<Word> = list(field(case, "joined")).iter().map(word).collect();
        let got = join_words(&ws);
        if got.len() != want.len() || !got.iter().zip(&want).all(|(a, b)| same_word(a, b)) {
            wrong.push(got);
        }
    }
    c.check("labels: pieces of one label side by side are joined as 1.7.17 joins them", wrong.is_empty(), &wrong);
    let mut wrong = Vec::new();
    for case in list(part("pairs_on_one_line")) {
        let ps: Vec<Pair> = list(field(case, "pairs"))
            .iter()
            .enumerate()
            .map(|(i, p)| Pair {
                p: number(&list(p)[0]),
                v: number(&list(p)[1]),
                w: Word { text: i.to_string(), x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 },
            })
            .collect();
        let got = pairs_on_one_line(&ps)
            .map(|kept| kept.iter().map(|p| p.w.text.parse::<i64>().unwrap_or(-1)).collect::<Vec<_>>());
        let want =
            field(case, "kept").as_list().map(|l| l.iter().map(|v| v.as_i64().unwrap_or(-2)).collect::<Vec<_>>());
        if got != want {
            wrong.push((got, want));
        }
    }
    c.check("labels: the largest set of labels on one straight line is 1.7.17's", wrong.is_empty(), &wrong);
    let t = loaded(form(0));
    let frame = t.frame.expect("the sample's frame");
    let mut wrong = Vec::new();
    for case in list(part("label_pairs")) {
        let ws: Vec<Word> = list(field(case, "words")).iter().map(word).collect();
        let few = case.get("few_lines").is_some_and(|v| v.as_bool() == Some(true));
        let (h, v): (Vec<Line>, Vec<Line>) = if few {
            (t.h_lines[..1].to_vec(), t.v_lines[..2].to_vec())
        } else {
            (t.h_lines.clone(), t.v_lines.clone())
        };
        let got = (db_pairs(&ws, true, &h, frame), db_pairs(&ws, false, &h, frame), hz_pairs(&ws, &v));
        if !same_pairs(&got.0, &pairs(field(case, "db_left")))
            || !same_pairs(&got.1, &pairs(field(case, "db_right")))
            || !same_pairs(&got.2, &pairs(field(case, "hz")))
        {
            wrong.push(format!("{} words, few lines {few}: {got:?}", ws.len()));
        }
    }
    c.check(
        "labels: dB labels matched to the sample's horizontal grid lines (the nearest to the plot, on one straight line) and Hz labels to its vertical ones (the longest rising run), as 1.7.17 matches them",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn scipy_zoom() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("zoom")) {
        let (h, w) = (field(case, "h").as_i64().unwrap_or(0) as usize, field(case, "w").as_i64().unwrap_or(0) as usize);
        let k = number(field(case, "k"));
        // (the recorder's picture: a ramp, a checkerboard and a quadratic pattern, one in each channel)
        let input: Vec<u8> = (0..h)
            .flat_map(|y| {
                (0..w).flat_map(move |x| {
                    [
                        ((x * 47 + y * 13) % 256) as u8,
                        (255 * ((x + y) % 2)) as u8,
                        ((x * x * 31 + y * 17 + x * y) % 256) as u8,
                    ]
                })
            })
            .collect();
        let (out, ow, oh) = zoom_linear(&input, w, h, k);
        let hex = text(field(case, "output"));
        let want: Vec<u8> =
            (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap_or(0)).collect();
        let shape: Vec<i64> = list(field(case, "shape")).iter().map(|v| v.as_i64().unwrap_or(-1)).collect();
        if shape != [oh as i64, ow as i64] || out != want {
            let n = out.iter().zip(&want).filter(|(a, b)| a != b).count();
            wrong.push(format!("{h}x{w} at {k}: {oh}x{ow} (1.7.17 {shape:?}), {n} bytes differ"));
        }
    }
    c.check(
        "labels: a part is enlarged as SciPy's zoom of order 1 makes it, byte for byte (sizes rounded as Python, a last position past the last pixel too)",
        wrong.is_empty() && list(part("zoom")).len() >= 10,
        &wrong,
    );
}

#[test]
fn the_note_while_reading() {
    let mut c = checks();
    let mut t = loaded(form(0));
    let grid = t.detect_note.clone();
    t.moved.f = true;
    let job = t.start_label_read().expect("a picture to read");
    c.check(
        "labels: while the labels are read, 1 Axes' note is the grid's note and \"Reading axis labels…\"; the lines dragged before are no longer the user's",
        job.reading_note == format!("{grid} Reading axis labels\u{2026}") && job.before == grid && !t.moved.f,
        &job.reading_note,
    );
    let mut empty = Tracer::new();
    c.check("labels: with no picture no label read starts", empty.start_label_read().is_none(), &());
}

/// Labels as read beside these grid lines: (position, value).
fn labels(at: &[(f64, f64)]) -> Option<Vec<Pair>> {
    let word = |p: f64, v: f64| Word { text: v.to_string(), x0: p - 5.0, y0: 5.0, x1: p + 5.0, y1: 15.0 };
    Some(at.iter().map(|&(p, v)| Pair { p, v, w: word(p, v) }).collect())
}

/// A label read that ended with these labels, used.
fn used(t: &mut Tracer, hz: Option<Vec<Pair>>, db: Option<Vec<Pair>>) {
    let job = t.start_label_read().expect("a picture to read");
    t.use_labels(&LabelsRead { token: job.token, hz, db }, &job.before);
}

fn axis_values(t: &Tracer) -> [&str; 4] {
    [&t.v.d1, &t.v.d2, &t.v.f1, &t.v.f2].map(String::as_str)
}

#[test]
fn a_whole_page_gives_no_axis_values() {
    let mut c = checks();
    // (its menu's lines gave 9e-05 Hz and 1.2e+58 Hz, and "Sample IEM 5" and "6" beside it gave 5 and 6 dB)
    let mut page = Tracer::new();
    page.load(png("auto/w1000-page.png"), "A page", false);
    let loaded = (page.v.f1.clone(), page.v.f2.clone(), page.axis_note.clone());
    let menu = || labels(&[(60.0, 5.0), (90.0, 6.0)]);
    let mut t = page.clone();
    used(&mut t, None, menu());
    c.check(
        "trace: a picture of a whole page, whose lines give impossible frequencies: the 4 axis values stay empty also \
         with numbers of its menu read as dB, no green box, and 1 Axes says to crop the image",
        loaded == (String::new(), String::new(), CANT_READ_AXES.to_owned())
            && axis_values(&t) == [""; 4]
            && t.label_words.is_empty()
            && t.axis_note == CANT_READ_AXES,
        &(loaded, axis_values(&t), &t.axis_note),
    );
    let mut t = page.clone();
    used(&mut t, labels(&[(300.0, 20.0), (600.0, 632.0), (900.0, 20000.0)]), labels(&[(100.0, 90.0), (500.0, 40.0)]));
    c.check(
        "trace: the same page with its Hz labels read: they and the dB labels are used",
        axis_values(&t) == ["90", "40", "20", "20000"]
            && t.axis_note.starts_with("Detected labels: dB +90 to +40; frequency 20 Hz to 20 kHz.")
            && !t.axis_note.contains(HZ_NOT_READ),
        &(axis_values(&t), &t.axis_note),
    );
    let (mut nothing, mut no_reader) = (page.clone(), page.clone());
    used(&mut nothing, None, None);
    let job = no_reader.start_label_read().expect("a picture to read");
    no_reader.labels_unread(job.token, &job.before, "No text reader.");
    c.check(
        "trace: a page with no labels read, or with no text reader: the note says one time only to enter the values",
        nothing.axis_note == CANT_READ_AXES
            && no_reader.axis_note == format!("{CANT_READ_AXES} Couldn't read axis labels: No text reader.")
            && axis_values(&no_reader) == [""; 4],
        &(&nothing.axis_note, &no_reader.axis_note),
    );
    // (you typed the Hz values, then Read labels: the dB labels are the graph's)
    let mut t = page.clone();
    t.typed(ValueBox::F1, "20");
    t.typed(ValueBox::F2, "20000");
    t.typed = Default::default();
    used(&mut t, None, menu());
    c.check(
        "trace: with the Hz values entered, Read labels on the same picture takes its dB labels",
        axis_values(&t) == ["5", "6", "20", "20000"],
        &(axis_values(&t), &t.axis_note),
    );
}

#[test]
fn hz_values_no_label_confirmed_are_said() {
    let mut c = checks();
    let note = |hz: Option<Vec<Pair>>, type_hz: bool| {
        let mut t = loaded(form(0));
        if type_hz {
            t.typed(ValueBox::F1, "20");
        }
        used(&mut t, hz, labels(&[(100.0, 90.0), (500.0, 40.0)]));
        t.axis_note
    };
    let alone = note(None, false);
    let with_hz = note(labels(&[(300.0, 20.0), (900.0, 20000.0)]), false);
    let typed = note(None, true);
    c.check(
        "trace: with only the dB labels read, 1 Axes says to check the blue lines' values (they are the grid's guess); \
         not with Hz labels read too, nor with the values typed",
        alone == format!("Detected labels: dB +90 to +40. Verify the green boxes against the image. {HZ_NOT_READ}")
            && !with_hz.contains(HZ_NOT_READ)
            && !typed.contains(HZ_NOT_READ),
        &(alone, with_hz, typed),
    );
}
