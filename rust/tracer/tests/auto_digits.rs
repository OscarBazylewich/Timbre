//! The drawn numbers of the automatic read (fontdue, from Windows' own font files, read only) and drawn_labels:
//! spikes\S9-digits' checks against 1.7.17's numbers drawn by Qt (fixtures\auto\qt-digits.json, taken over from the
//! spike), drawn_labels against python-final's run with these same numbers in place of Qt's (fixtures\auto\auto.json's
//! drawn, record_auto_fixtures.py), and the checks of tests\tracer\test_trace_real_page.py's
//! test_db_labels_read_with_no_text_reader, their names kept. Where Windows lacks one of the four fonts (GitHub's
//! computer may), the checks that need them skip, saying which.

mod auto_kit;
mod common;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use auto_kit::*;
use base::pyjson::Value;
use base::text_reader::Word;
use common::{field, list, number, text};
use testkit::checks;
use tracer::Rgb;
use tracer::auto::digits::{Digits, Drawer, DrawnNumbers, FONTS};
use tracer::auto::labels::{drawn_labels, labels_ok, read_db};
use tracer::auto::plot::distance;
use tracer::auto::{Axes, DRAWN, Found, Grid, Rules, Strip, StripWord, Strips, Want, axes, find_plot};

/// Windows' font folder from the session's places (WINDIR\Fonts), and the fonts it lacks.
fn fonts() -> (Option<PathBuf>, Vec<&'static str>) {
    let folder = testkit::session().places().fonts;
    let missing = FONTS
        .iter()
        .filter(|(_, file)| !folder.as_ref().is_some_and(|f| f.join(file).is_file()))
        .map(|(name, _)| *name)
        .collect();
    (folder, missing)
}

/// The drawn numbers of this test binary (read once), or why the checks that need them skip.
fn drawn() -> Result<&'static DrawnNumbers, String> {
    static DRAWN_NUMBERS: OnceLock<DrawnNumbers> = OnceLock::new();
    let (folder, missing) = fonts();
    if !missing.is_empty() {
        return Err(format!(
            "Windows' font folder lacks {} here (the drawn numbers need all four)",
            missing.join(", ")
        ));
    }
    Ok(DRAWN_NUMBERS.get_or_init(|| DrawnNumbers::new(folder)))
}

fn drawer() -> Result<&'static Drawer, String> {
    drawn()?.drawer().ok_or_else(|| "the fonts could not be read".to_owned())
}

/// 1.7.17's numbers: (text, font, px, Qt's array).
fn qt() -> Vec<(String, String, u32, Digits)> {
    let json = testkit::fixture(&auto_dir().join("qt-digits.json"));
    list(field(json, "numbers"))
        .iter()
        .map(|n| {
            let d = Digits {
                height: int(field(n, "height")) as usize,
                width: int(field(n, "width")) as usize,
                ink: bytes(field(n, "ink")),
            };
            (text(field(n, "text")).to_owned(), text(field(n, "font")).to_owned(), int(field(n, "px")) as u32, d)
        })
        .collect()
}

/// S9's likeness: the largest correlation of the two arrays with the second moved up to 2 px each way.
fn likeness(a: &Digits, b: &Digits) -> f64 {
    let (h, w) = (a.height.max(b.height) + 4, a.width.max(b.width) + 4);
    let place = |d: &Digits, dy: usize, dx: usize| {
        let mut out = vec![0.0f64; h * w];
        for y in 0..d.height {
            for x in 0..d.width {
                out[(y + dy) * w + x + dx] = f64::from(d.ink[y * d.width + x]) / 255.0;
            }
        }
        out
    };
    let pa = place(a, 2, 2);
    let mut best = -1.0f64;
    for dy in 0..5 {
        for dx in 0..5 {
            let pb = place(b, dy, dx);
            let n = (h * w) as f64;
            let (ma, mb) = (pa.iter().sum::<f64>() / n, pb.iter().sum::<f64>() / n);
            let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
            for (x, y) in pa.iter().zip(&pb) {
                sab += (x - ma) * (y - mb);
                saa += (x - ma) * (x - ma);
                sbb += (y - mb) * (y - mb);
            }
            best = best.max(sab / (saa * sbb).sqrt());
        }
    }
    best
}

/// Whether a number is cut to its ink: ink over 0.2 in its first and last row and column.
fn cut_to_ink(n: &Digits) -> bool {
    let dark = |y: usize, x: usize| n.ink[y * n.width + x] > 51;
    (0..n.width).any(|x| dark(0, x))
        && (0..n.width).any(|x| dark(n.height - 1, x))
        && (0..n.height).any(|y| dark(y, 0))
        && (0..n.height).any(|y| dark(y, n.width - 1))
}

#[test]
fn drawn_like_1_7_17_s() {
    let mut c = checks();
    let names = [
        "the four fonts are read from Windows' font folder",
        "a drawn number is cut to its ink, and three digits are wider than two",
        "every number drawn_labels asks for on a graph up to about 4,200 px wide is drawn in each font, cut to its ink",
        "automatic read: the larger numbers a graph wider than about 4,200 px asks for (55 to 96 px) are drawn in each \
         font, cut to their ink",
        "each recorded number of 1.7.17 is like fontdue's (likeness 0.73 or more)",
        "1.7.17's recorded numbers and fontdue's: likeness 0.95 or more on average",
        "fontdue's numbers are 1 row lower to 2 rows higher and 2 columns narrower to 1 wider",
        "Arial's \"11\" is kerned as Qt kerns it (fontdue reads the kern table)",
    ];
    let d = match drawer() {
        Ok(d) => d,
        Err(why) => return c.skipped(&why, &names),
    };
    c.check(names[0], d.names() == FONTS.map(|f| f.0), &d.names());
    let (a, b) = (d.number("85", "Arial", 30).expect("85"), d.number("105", "Arial", 30).expect("105"));
    let values = a.values();
    let max = values.iter().copied().fold(0.0, f32::max);
    let first_col = (0..a.height).map(|y| values[y * a.width]).fold(0.0, f32::max);
    let first_row = values[..a.width].iter().copied().fold(0.0, f32::max);
    c.check(
        names[1],
        a.width < b.width && max > 0.8 && first_col > 0.2 && first_row > 0.2,
        &((a.height, a.width), (b.height, b.width)),
    );
    let uncut = |sizes: std::ops::RangeInclusive<u32>| -> Vec<(i32, &str, u32)> {
        let mut out = Vec::new();
        for v in (-40..=140).step_by(5) {
            for (font, _) in FONTS {
                for px in sizes.clone() {
                    if !d.draw(&v.to_string(), font, px, true).is_some_and(|n| cut_to_ink(&n)) {
                        out.push((v, font, px));
                    }
                }
            }
        }
        out
    };
    let small = uncut(15..=54);
    c.check(names[2], small.is_empty(), &small);
    let large: Vec<_> = [55u32, 60, 72, 86, 96].iter().flat_map(|&px| uncut(px..=px)).collect();
    c.check(names[3], large.is_empty(), &large);
    let (mut low, mut off, mut sum) = (Vec::new(), Vec::new(), 0.0);
    let recorded = qt();
    for (t, f, px, q) in &recorded {
        let r = d.draw(t, f, *px, true).expect("a recorded number");
        let l = likeness(q, &r);
        sum += l;
        if l < 0.73 {
            low.push((t.clone(), f.clone(), *px, l));
        }
        let (dh, dw) = (r.height as i64 - q.height as i64, r.width as i64 - q.width as i64);
        if !(-1..=2).contains(&dh) || !(-2..=1).contains(&dw) {
            off.push((t.clone(), f.clone(), *px, dh, dw));
        }
    }
    let mean = sum / recorded.len() as f64;
    c.check(names[4], low.is_empty() && recorded.len() == 72, &low);
    c.check(names[5], mean >= 0.95, &mean);
    c.check(names[6], off.is_empty(), &off);
    let kerned = |on: bool| -> Vec<i64> {
        recorded
            .iter()
            .filter(|(t, f, _, _)| t == "110" && f == "Arial")
            .map(|(t, f, px, q)| d.draw(t, f, *px, on).expect("110").width as i64 - q.width as i64)
            .collect()
    };
    let (with, without) = (kerned(true), kerned(false));
    c.check(
        names[7],
        with.len() == 3 && with.iter().all(|w| *w == 0) && without.iter().all(|w| *w >= 1),
        &(with, without),
    );
}

#[test]
fn nothing_drawn() {
    let mut c = checks();
    let names = ["an unknown font, size 0, an empty text or a character the font lacks: nothing drawn"];
    match drawer() {
        Err(why) => c.skipped(&why, &names),
        Ok(d) => {
            c.check(
                names[0],
                d.number("85", "Consolas", 20).is_none()
                    && d.number("85", "Arial", 0).is_none()
                    && d.number("", "Arial", 20).is_none()
                    && d.number("8\u{4e00}", "Arial", 20).is_none(),
                &"",
            );
        }
    }
    let s = testkit::session();
    let none = Drawer::from_folder(&s.root.join("a folder that does not exist"));
    c.check(
        "a folder without the fonts: an error that names each one",
        none.as_ref().err().is_some_and(|e| FONTS.iter().all(|(name, file)| e.contains(&format!("{name} ({file}")))),
        &none.err(),
    );
    let lazy = DrawnNumbers::new(None);
    c.check(
        "automatic read: with no fonts folder there are no drawn numbers (the reader's labels stand)",
        lazy.drawer().is_none(),
        &"",
    );
}

/// A stand-in that gives the same words for every part.
struct Always(Vec<Word>);

impl Strips for Always {
    fn read(&self, _rgb: &Rgb, _s: Strip) -> Result<Vec<StripWord>, base::text_reader::ReadError> {
        Ok(self.0.iter().map(|w| StripWord { word: w.clone(), copy: 0 }).collect())
    }
}

fn grid_of(rgb: &Rgb) -> Grid {
    match find_plot(rgb, &rules()) {
        Found::Grid(g) => *g,
        Found::None { why, .. } => panic!("a look-alike's grid ({why:?})"),
    }
}

/// The dB at each grid row of an axis, to 2 places.
fn at(v0: f64, k: f64, lines: &[f64]) -> Vec<f64> {
    lines.iter().map(|r| eqset::py::round_places(v0 + k * r, 2)).collect()
}

#[test]
fn db_labels_read_with_no_text_reader() {
    let mut c = checks();
    let names = [
        "no reader and no drawn numbers: no label",
        "the drawn numbers give the axis that the reader gives",
        "each label has its box above its grid line, for the window's green boxes",
        "the axis passes the labels' check",
        "one number of the reader that differs from the drawn axis: the drawn axis is not taken",
        "a graph with no dB labels: no axis",
        "a line between two grid lines: no axis",
        "DRAWN None: not used",
    ];
    let case = case("w1000");
    let rgb = picture("w1000");
    let grid = grid_of(&rgb);
    let on = Rules { drawn: Some(DRAWN), ..rules() };
    let truth = Truth::new(true_words(case));
    let none = Always(Vec::new());
    let read = read_db(&rgb, &truth, &grid, &on, None).expect("words").expect("dB grid lines");
    let mut lines: Vec<f64> = grid.hy.iter().map(|q| q.0).collect();
    lines.sort_by(f64::total_cmp);
    let no_label = read_db(&rgb, &none, &grid, &on, None).expect("words").expect("dB grid lines");
    c.check(names[0], no_label.pairs.is_empty(), &no_label.pairs.len());
    let numbers = match drawn() {
        Ok(d) => d,
        Err(why) => return c.skipped(&why, &names[1..]),
    };
    let best = read_db(&rgb, &none, &grid, &on, Some(numbers)).expect("words").expect("dB grid lines");
    c.check(
        names[1],
        best.drawn.is_some() && at(best.v0, best.k, &lines) == at(read.v0, read.k, &lines),
        &(best.drawn, at(best.v0, best.k, &lines), at(read.v0, read.k, &lines)),
    );
    let gap0 = lines[1] - lines[0];
    let boxes: Vec<(f64, &Word)> = best.pairs.iter().map(|q| (q.p, &q.w)).collect();
    c.check(
        names[2],
        best.pairs.iter().all(|q| {
            q.p - 0.75 * gap0 <= q.w.y0 && q.w.y0 < q.w.y1 && q.w.y1 <= q.p + 2.0 && grid.x0 < q.w.x0 && q.w.x0 < q.w.x1
        }) && !best.pairs.is_empty(),
        &boxes,
    );
    c.check(names[3], labels_ok(best.pairs.len(), best.against), &(best.pairs.len(), best.against));
    // (the reader gives the 70 dB label as "10" for every part)
    let seventy: Vec<Word> = true_words(case)
        .into_iter()
        .filter(|w| !is_hz(case, w) && tracer::labels::db_num(&w.text) == Some(70.0))
        .map(|w| Word { text: "10".into(), ..w })
        .collect();
    let one_wrong = read_db(&rgb, &Always(seventy), &grid, &on, Some(numbers)).expect("words").expect("lines");
    c.check(names[4], one_wrong.drawn.is_none(), &one_wrong.drawn);
    let mut diffs: Vec<f64> = lines.windows(2).map(|w| w[1] - w[0]).collect();
    let gap = tracer::auto::ndimage::median_f64(&mut diffs);
    let mut bare = rgb.as_ref().clone();
    let bg = grid.bg.map(|v| v.round_ties_even() as u8);
    let (bx0, bx1) = (grid.x0 as i64 + 2, (grid.x0 + 0.07 * (grid.x1 - grid.x0)) as i64);
    for y in (grid.y0 as i64 - gap as i64).max(0)..grid.y1 as i64 + 2 {
        for x in bx0..bx1 {
            let i = ((y * bare.width as i64 + x) * 3) as usize;
            bare.data[i..i + 3].copy_from_slice(&bg);
        }
    }
    let bare_grid = Grid { d: Arc::new(distance(&bare, grid.bg)), ..grid.clone() };
    c.check(names[5], drawn_labels(&bare_grid, &lines, gap, &on, Some(numbers)).is_none(), &"");
    let mut between = lines.clone();
    between.push(lines[2] + gap / 2.0);
    between.sort_by(f64::total_cmp);
    c.check(names[6], drawn_labels(&grid, &between, gap, &on, Some(numbers)).is_none(), &"");
    c.check(names[7], drawn_labels(&grid, &lines, gap, &rules(), Some(numbers)).is_none(), &"");
}

/// How a drawn axis differs from 1.7.17's with the same drawn numbers (empty: none).
fn drawn_diff(got: &tracer::auto::DbFit, want: &Value, tolerance: f64) -> Vec<String> {
    let mut d = Vec::new();
    let pairs = list(field(want, "pairs"));
    let same_pairs = pairs.len() == got.pairs.len()
        && got.pairs.iter().zip(pairs).all(|(a, b)| near(a.p, number(field(b, "p"))) && a.v == number(field(b, "v")));
    if !same_pairs {
        d.push(format!("labels {:?}", got.pairs.iter().map(|q| (q.p, q.v)).collect::<Vec<_>>()));
    }
    let boxes_alike = got.pairs.iter().zip(pairs).all(|(a, b)| {
        let w = common::word(field(b, "w"));
        (a.w.x0 - w.x0).abs() <= 1.0 && (a.w.y0 - w.y0).abs() <= 1.0 && a.w.text == w.text
    });
    if !boxes_alike {
        d.push("the labels' boxes".into());
    }
    match (got.drawn, opt(&list(field(want, "drawn"))[0]), opt(&list(field(want, "drawn"))[1])) {
        (Some((s, l)), Some(ws), Some(wl)) if (s - ws).abs() <= tolerance && (l - wl).abs() <= tolerance => {}
        other => d.push(format!("score and lead {other:?}")),
    }
    if !near(got.k, number(field(want, "k")))
        || !near(got.v0, number(field(want, "v0")))
        || got.step != number(field(want, "step"))
    {
        d.push(format!("k, v0, step {} {} {}", got.k, got.v0, got.step));
    }
    d
}

#[test]
fn drawn_labels_as_1_7_17_with_the_same_numbers() {
    let mut c = checks();
    // (1.7.17 works out the correlations with float32 FFTs, here with float64 ones: the scores differ by its
    // rounding, 1e-7 at most on the recorded look-alikes, measured 2026-12-21)
    let tolerance = 1e-6;
    let names = [
        "automatic read: drawn_labels gives 1.7.17's dB axis with the same drawn numbers on the recorded look-alikes \
         (the labels, their rows and boxes, the fit, the best axis's score and its lead within 1e-6), and none where \
         1.7.17 found none",
        "automatic read: drawn_labels gives 1.7.17's dB axis with the same drawn numbers on the look-alikes kept on \
         this PC (JPEG 60)",
    ];
    let numbers = match drawn() {
        Ok(d) => d,
        Err(why) => return c.skipped(&why, &names),
    };
    let on = Rules { drawn: Some(DRAWN), ..rules() };
    let compare = |records: &Vec<Value>, cases: &Vec<Value>, folder: &std::path::Path| {
        let mut wrong = Vec::new();
        for r in records {
            let name = text(field(r, "name"));
            let case = cases.iter().find(|k| text(field(k, "name")) == name).expect("the drawn case's look-alike");
            let rgb = png_in(folder, text(field(case, "file")));
            let grid = grid_of(&rgb);
            let hz: Vec<Word> = true_words(case).into_iter().filter(|w| is_hz(case, w)).collect();
            let got = read_db(&rgb, &Truth::new(hz), &grid, &on, Some(numbers)).expect("words").expect("lines");
            let want = field(r, "db");
            let d = if list(field(want, "pairs")).is_empty() {
                if got.pairs.is_empty() { Vec::new() } else { vec![format!("{} labels drawn", got.pairs.len())] }
            } else {
                drawn_diff(&got, want, tolerance)
            };
            if !d.is_empty() {
                wrong.push((name.to_owned(), d));
            }
        }
        wrong
    };
    let wrong = compare(list(part("drawn")), cases(), &auto_dir());
    c.check(names[0], wrong.is_empty(), &wrong);
    match local() {
        None => c.skipped(NO_LOCAL, &names[1..]),
        Some(l) => {
            let wrong = compare(list(field(l, "drawn")), list(field(l, "cases")), &local_dir());
            c.check(names[1], wrong.is_empty(), &wrong);
        }
    }
}

/// A white picture 400 × 560 px of a small graph (its grid 270 px wide from x = 60, lines gray 200; 15 dB grid lines
/// 30 px apart from y = 60) with its dB labels from `top` down by 5 dB, drawn dark in Arial at 11 px at the grid's
/// left edge, 3 px above their lines.
fn small_graph(d: &Drawer, top: i64) -> Rgb {
    let (w, h) = (400, 560);
    let mut data = vec![255u8; w * h * 3];
    let mut ink = |x: usize, y: usize, v: u8| {
        for c in &mut data[(y * w + x) * 3..(y * w + x) * 3 + 3] {
            *c = (*c).min(v);
        }
    };
    let (x0, x1, y0, gap, rows) = (60usize, 330usize, 60usize, 30usize, 15usize);
    for t in tracer::auto::LOGT.iter() {
        let x = (x0 as f64 + (x1 - x0) as f64 * t / 3.0).round() as usize;
        for y in y0..=y0 + gap * (rows - 1) {
            ink(x, y, 200);
        }
    }
    for j in 0..rows {
        let y = y0 + gap * j;
        for x in x0..=x1 {
            ink(x, y, 200);
        }
        let label = d.number(&(top - 5 * j as i64).to_string(), "Arial", 11).expect("a drawn label");
        for (k, v) in label.ink.iter().enumerate() {
            ink(x0 + 2 + k % label.width, y - 3 - label.height + k / label.width, 255 - v);
        }
    }
    Rgb::new(w, h, data)
}

#[test]
fn three_digit_labels_wider_than_their_part() {
    let mut c = checks();
    let names = [
        "automatic read: a small graph with dB labels from 110 dB, the best axis's \"110\" wider than the part \
         drawn_labels compares, the reader reading none: no drawn axis and no crash, and the dB label check asks for \
         a larger image",
        "the same graph with dB labels from 80 dB (2 digits): the drawn axis",
    ];
    let numbers = match drawn() {
        Ok(d) => d,
        Err(why) => return c.skipped(&why, &names),
    };
    let d = numbers.drawer().expect("the fonts read");
    let none = Always(Vec::new());
    let read = |top: i64| axes(&small_graph(d, top), Some(&none), Want::Any, &Rules::default(), Some(numbers));
    let db_words = |a: &Axes| a.checks.iter().find(|k| k.name == "axes_db_labels").map(|k| k.reason.clone());
    let wide = read(110);
    c.check(
        names[0],
        wide.db.as_ref().is_some_and(|b| b.drawn.is_none())
            && db_words(&wide).as_deref() == Some("Couldn't read dB labels. Try a larger image."),
        &db_words(&wide),
    );
    let narrow = read(80);
    c.check(names[1], narrow.db.as_ref().is_some_and(|b| b.drawn.is_some()), &db_words(&narrow));
}
