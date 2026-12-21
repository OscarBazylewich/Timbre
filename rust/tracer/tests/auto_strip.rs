//! The parts the automatic read gives the text reader (read_strip), against python-final's: the sample graph read by
//! 1.7.17's automatic read with Windows' reader (fixtures\auto\auto.json's sample, record_auto_fixtures.py), each
//! enlarged part made here to the last byte, and the reader's recorded words giving the same labels; and the checks
//! of tests\tracer\test_trace_website.py's test_read_strip and test_trace_real_page.py's sharp part (their names
//! kept).

mod auto_kit;
mod common;

use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use auto_kit::*;
use base::pyjson::Value;
use base::text_reader::{ReadError, Word};
use common::{field, list, number, png, text, word};
use testkit::checks;
use tracer::Rgb;
use tracer::auto::labels::{read_db, read_hz};
use tracer::auto::strip::enlarge;
use tracer::auto::{Found, Reading, Strip, StripWord, Strips, Treatment, Want, axes, find_plot, read_strip};
use tracer::labels::{Part, Reader};

fn sample() -> &'static Value {
    part("sample")
}

/// A recorded read_strip call as the read asks for it.
fn strip_of(r: &Value) -> Strip {
    let g: Vec<f64> = list(field(r, "region")).iter().map(number).collect();
    Strip {
        x0: g[0],
        y0: g[1],
        x1: g[2],
        y1: g[3],
        k: number(field(r, "k")),
        how: treatment(field(r, "gray")),
        copies: int(field(r, "copies")) as usize,
    }
}

/// Windows' reader as 1.7.17 had it on the sample graph: the words it gave for each part, found by the part the read
/// asked for (its place within 1e-6 px, its enlargement within 1e-9 of its size, its treatment and copies), not by its
/// pixels; each picture it gets is checked against 1.7.17's (size, CRC-32 and Adler-32 of its bytes) when it is cut
/// to the same whole pixels. (The read's places come from straight-line fits that 1.7.17 made with LAPACK, whose last
/// bits are its own: a dB grid row it had at 132.00000000000009 is 132 here, and the part ending there one row
/// shorter; the byte-for-byte check gives read_strip 1.7.17's own places.)
struct Recorded {
    reads: Vec<&'static Value>,
    size: (usize, usize),
    asked: Mutex<Option<Strip>>,
    calls: AtomicUsize,
    wrong: Mutex<Vec<String>>,
    cut_otherwise: AtomicUsize,
}

impl Recorded {
    fn new(reads: Vec<&'static Value>, rgb: &Rgb) -> Recorded {
        Recorded {
            reads,
            size: (rgb.width, rgb.height),
            asked: Mutex::new(None),
            calls: AtomicUsize::new(0),
            wrong: Mutex::new(Vec::new()),
            cut_otherwise: AtomicUsize::new(0),
        }
    }

    fn wrong(&self) -> Vec<String> {
        self.wrong.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The recorded call of a part asked for.
    fn find(&self, s: &Strip) -> Option<&'static Value> {
        self.reads.iter().copied().find(|r| {
            let t = strip_of(r);
            (t.x0 - s.x0).abs() <= 1e-6
                && (t.y0 - s.y0).abs() <= 1e-6
                && (t.x1 - s.x1).abs() <= 1e-6
                && (t.y1 - s.y1).abs() <= 1e-6
                && (t.k - s.k).abs() <= 1e-9 * s.k
                && (t.how, t.copies) == (s.how, s.copies)
        })
    }
}

/// The part read_strip cuts for a call.
fn cut_of(s: &Strip, w: usize, h: usize) -> [usize; 4] {
    [
        (s.x0 as i64).max(0) as usize,
        (s.y0 as i64).max(0) as usize,
        (s.x1.ceil() as i64).min(w as i64) as usize,
        (s.y1.ceil() as i64).min(h as i64) as usize,
    ]
}

impl Reader for Recorded {
    fn words(&self, p: &Part, rgb: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let s = self.asked.lock().unwrap_or_else(|e| e.into_inner()).expect("a part asked for");
        let mut wrong = self.wrong.lock().unwrap_or_else(|e| e.into_inner());
        let Some(r) = self.find(&s) else {
            wrong.push(format!("{s:?}: never given to the reader by 1.7.17"));
            return Ok(Vec::new());
        };
        if cut_of(&strip_of(r), self.size.0, self.size.1) != [p.x0, p.y0, p.x1, p.y1] {
            self.cut_otherwise.fetch_add(1, Ordering::SeqCst);
        } else {
            let m = field(r, "picture");
            let mut adler = adler2::Adler32::new();
            adler.write_slice(rgb);
            let ours = (width as i64, height as i64, i64::from(crc32fast::hash(rgb)), i64::from(adler.checksum()));
            let theirs =
                (int(field(m, "width")), int(field(m, "height")), int(field(m, "crc32")), int(field(m, "adler32")));
            if ours != theirs {
                wrong.push(format!(
                    "{s:?}: {}x{} here, {}x{} in 1.7.17, or other bytes",
                    ours.0, ours.1, theirs.0, theirs.1
                ));
            }
        }
        Ok(list(field(r, "words")).iter().map(word).collect())
    }
}

/// The parts read through a reader that is told each part asked for; `reading`: through the app's Reading (the
/// words kept by picture), else read_strip itself.
struct Asking<'a> {
    recorded: &'a Recorded,
    reading: Option<Reading<'a>>,
    pictures: Mutex<HashSet<u64>>,
    parts: AtomicUsize,
}

impl<'a> Asking<'a> {
    fn new(recorded: &'a Recorded, kept: bool) -> Asking<'a> {
        Asking {
            recorded,
            reading: kept.then(|| Reading::new(recorded)),
            pictures: Mutex::new(HashSet::new()),
            parts: AtomicUsize::new(0),
        }
    }
}

impl Strips for Asking<'_> {
    fn read(&self, rgb: &Rgb, s: Strip) -> Result<Vec<StripWord>, ReadError> {
        *self.recorded.asked.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
        self.parts.fetch_add(1, Ordering::SeqCst);
        if let Some(e) = enlarge(rgb, s) {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (e.width, e.height, &e.rgb).hash(&mut h);
            self.pictures.lock().unwrap_or_else(|e| e.into_inner()).insert(h.finish());
        }
        match &self.reading {
            Some(r) => r.read(rgb, s),
            None => read_strip(rgb, self.recorded, s),
        }
    }
}

fn the_sample() -> std::sync::Arc<Rgb> {
    png("sample-sample.png")
}

#[test]
fn the_sample_graph_s_parts_byte_for_byte() {
    let mut c = checks();
    let rgb = the_sample();
    let strips: Vec<&Value> = list(field(sample(), "strips")).iter().collect();
    let recorded = Recorded::new(strips.clone(), &rgb);
    let asking = Asking::new(&recorded, false);
    for r in &strips {
        let _ = asking.read(&rgb, strip_of(r));
    }
    let distinct: HashSet<i64> = strips.iter().map(|r| int(field(field(r, "picture"), "crc32"))).collect();
    c.check(
        "automatic read: each part of the sample graph that 1.7.17's automatic read gave Windows' reader is made here to \
         the last byte (63 pictures: SciPy's cubic zoom, gray, sharp, 3 copies side by side, 24 px of edge)",
        recorded.wrong().is_empty()
            && distinct.len() == 63
            && recorded.calls.load(Ordering::SeqCst) == strips.len()
            && recorded.cut_otherwise.load(Ordering::SeqCst) == 0,
        &recorded.wrong(),
    );
    let treated: Vec<&Value> = list(field(sample(), "treated")).iter().collect();
    let recorded = Recorded::new(treated.clone(), &rgb);
    let asking = Asking::new(&recorded, false);
    for r in &treated {
        let _ = asking.read(&rgb, strip_of(r));
    }
    c.check(
        "automatic read: read_strip's treatments on the sample graph's own labels are made here to the last byte (26 \
         pictures, spikes\\S4-ocr's)",
        recorded.wrong().is_empty() && treated.len() == 26 && recorded.cut_otherwise.load(Ordering::SeqCst) == 0,
        &recorded.wrong(),
    );
}

#[test]
fn the_sample_graph_s_labels_as_1_7_17_read_them() {
    let mut c = checks();
    let rgb = the_sample();
    let strips: Vec<&Value> = list(field(sample(), "strips")).iter().collect();
    let recorded = Recorded::new(strips.clone(), &rgb);
    let asking = Asking::new(&recorded, false);
    let rules = rules();
    let found = find_plot(&rgb, &rules);
    let Found::Grid(grid) = &found else { panic!("the sample graph's grid") };
    let hz = read_hz(&rgb, &asking, grid, &rules).expect("recorded words");
    let db = read_db(&rgb, &asking, grid, &rules, None).expect("recorded words").expect("dB grid lines");
    let want_hz = field(sample(), "hz");
    let ticks: Vec<f64> = list(field(want_hz, "agree")).iter().map(number).collect();
    c.check(
        "automatic read: the sample graph's frequency labels read from Windows' recorded words as 1.7.17 read them (10 \
         of them, 20 Hz to 20 kHz)",
        hz.shift == field(want_hz, "shift").as_i64()
            && hz.agree == ticks
            && hz.tries as i64 == int(field(want_hz, "tries"))
            && recorded.wrong().is_empty(),
        &(hz.shift, &hz.agree, hz.tries, recorded.wrong()),
    );
    let want_db = field(sample(), "db");
    c.check(
        "automatic read: the sample graph's dB labels, left of the grid, are not read (the read looks inside it, where \
         the websites put them), after the same 20 treatments as 1.7.17",
        db.pairs.is_empty()
            && db.tries as i64 == int(field(want_db, "tries"))
            && db.rows as i64 == int(field(want_db, "rows"))
            && recorded.wrong().is_empty(),
        &(db.pairs.len(), db.tries, db.rows, recorded.wrong()),
    );
    // the axes' checks through the app's reading (the reader's words kept by picture)
    let counted = Recorded::new(strips, &rgb);
    let kept = Asking::new(&counted, true);
    let a = axes(&rgb, Some(&kept), Want::Any, &rules, None);
    let want: Vec<(String, bool, String)> = list(field(field(sample(), "read"), "checks"))
        .iter()
        .take(6)
        .map(|v| {
            let v = list(v);
            (text(&v[0]).to_owned(), v[1].as_bool() == Some(true), text(&v[2]).to_owned())
        })
        .collect();
    let got: Vec<(String, bool, String)> =
        a.checks.iter().map(|k| (k.name.to_owned(), k.ok, k.reason.clone())).collect();
    c.check(
        "automatic read: the sample graph's axes checks with Windows' recorded words, as 1.7.17's",
        got == want && counted.wrong().is_empty(),
        &(got, counted.wrong()),
    );
    let (calls, pictures) =
        (counted.calls.load(Ordering::SeqCst), kept.pictures.lock().unwrap_or_else(|e| e.into_inner()).len());
    c.check(
        "automatic read: the reader is given each picture once in a read (its words kept by picture), 133 parts of \
         the sample graph",
        calls == pictures && kept.parts.load(Ordering::SeqCst) == 133,
        &(calls, pictures, kept.parts.load(Ordering::SeqCst)),
    );
}

/// An ocr_words for test_read_strip: keeps the picture it gets, gives the mark of each copy (columns 10 to 30, rows
/// 10 to 20 of the part, enlarged k times) and a word across the first two copies.
struct Marks {
    k: f64,
    copies: usize,
    w: f64,
    h: f64,
    seen: Mutex<Option<(Vec<u8>, usize, usize)>>,
}

impl Reader for Marks {
    fn words(&self, _p: &Part, rgb: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError> {
        *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = Some((rgb.to_vec(), width, height));
        let k = self.k;
        let step = self.w * k + 8f64.max((self.h * k / 2.0).floor());
        let mut out: Vec<Word> = (0..self.copies)
            .map(|i| Word {
                text: "40".into(),
                x0: 24.0 + i as f64 * step + 10.0 * k,
                y0: 24.0 + 10.0 * k,
                x1: 24.0 + i as f64 * step + 30.0 * k,
                y1: 24.0 + 20.0 * k,
            })
            .collect();
        if self.copies > 1 {
            out.push(Word {
                text: "4040".into(),
                x0: 24.0 + 10.0 * k,
                y0: 24.0 + 10.0 * k,
                x1: 24.0 + step + 30.0 * k,
                y1: 24.0 + 20.0 * k,
            });
        }
        Ok(out)
    }
}

#[test]
fn read_strip_as_the_reader_gets_it() {
    let mut c = checks();
    let (paper, ink) = ([250u8, 228, 190], [40u8, 70, 170]);
    let mut rgb = Rgb::filled(200, 60, paper);
    for y in 20..30 {
        for x in 40..60 {
            let i = (y * 200 + x) * 3;
            rgb.data[i..i + 3].copy_from_slice(&ink);
        }
    }
    let (x0, y0, x1, y1) = (30.0, 10.0, 130.0, 40.0);
    for (k, gray, copies) in
        [(1.0, false, 1), (4.0, false, 1), (4.0, false, 3), (1.0, true, 1), (4.0, true, 1), (4.0, true, 3)]
    {
        let marks = Marks { k, copies, w: x1 - x0, h: y1 - y0, seen: Mutex::new(None) };
        let how = if gray { Treatment::Gray } else { Treatment::Plain };
        let got = read_strip(&rgb, &marks, Strip { x0, y0, x1, y1, k, how, copies }).expect("words");
        let (big, bw, bh) = marks.seen.lock().unwrap_or_else(|e| e.into_inner()).clone().expect("a picture read");
        let (h, w) = ((y1 - y0) * k, (x1 - x0) * k);
        let width = w + 48.0 + (copies as f64 - 1.0) * (w + 8f64.max((h / 2.0).floor()));
        let px = |y: f64, x: f64| {
            let i = (y as usize * bw + x as usize) * 3;
            [big[i], big[i + 1], big[i + 2]].map(i32::from)
        };
        let dark = px(24.0 + 15.0 * k, 24.0 + 20.0 * k);
        let light = px(24.0 + 2.0 * k, 24.0 + 80.0 * k);
        let what = format!(
            "k = {k}, {}, {copies} {}",
            if gray { "gray" } else { "color" },
            if copies > 1 { "copies" } else { "copy" }
        );
        let grays = big.chunks(3).all(|p| p[0] == p[1] && p[1] == p[2]);
        let off = |a: [i32; 3], b: [u8; 3]| (0..3).map(|i| (a[i] - i32::from(b[i])).abs()).max().unwrap_or(0);
        let look = if gray {
            *dark.iter().max().unwrap_or(&255) < 60 && *light.iter().min().unwrap_or(&0) > 230 && grays
        } else {
            off(dark, ink) <= 8 && off(light, paper) <= 8 && !grays && off(px(0.0, 0.0), paper) <= 8
        };
        c.check(
            &format!(
                "read_strip gives the reader the part enlarged k times with 24 px of edge: gray gives dark text on \
                 white (equal red, green and blue), color gives the picture's own colors ({what})"
            ),
            (bh as f64, bw as f64) == (h + 48.0, width) && look,
            &((bh, bw), dark, light, grays),
        );
        let at_place = got.iter().all(|g| {
            (g.word.x0 - 40.0).abs() < 1e-6
                && (g.word.x1 - 60.0).abs() < 1e-6
                && (g.word.y0 - 20.0).abs() < 1e-6
                && (g.word.y1 - 30.0).abs() < 1e-6
        });
        let mut ids: Vec<usize> = got.iter().map(|g| g.copy).collect();
        ids.sort_unstable();
        c.check(
            &format!("read_strip gives each word at its place in the picture ({what})"),
            got.len() == copies && at_place && (copies == 1 || ids == (0..copies).collect::<Vec<_>>()),
            &got,
        );
    }
}

/// The pictures read_strip gives the reader, kept (and no words).
struct Keep(Mutex<Vec<(Vec<u8>, usize, usize)>>);

impl Reader for Keep {
    fn words(&self, _p: &Part, rgb: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push((rgb.to_vec(), width, height));
        Ok(Vec::new())
    }
}

#[test]
fn sharp_has_more_contrast() {
    let mut c = checks();
    let mut part = Rgb::filled(40, 12, [250, 250, 250]);
    for y in 4..8 {
        for x in 10..30 {
            let i = (y * 40 + x) * 3;
            part.data[i..i + 3].copy_from_slice(&[120, 120, 120]);
        }
    }
    let strip = |how| Strip { x0: 0.0, y0: 0.0, x1: 40.0, y1: 12.0, k: 4.0, how, copies: 1 };
    let (big, plain) = (Keep(Mutex::new(Vec::new())), Keep(Mutex::new(Vec::new())));
    let _ = read_strip(&part, &big, strip(Treatment::Sharp));
    let _ = read_strip(&part, &plain, strip(Treatment::Plain));
    let (b, p) =
        (&big.0.lock().unwrap_or_else(|e| e.into_inner())[0], &plain.0.lock().unwrap_or_else(|e| e.into_inner())[0]);
    let least = |v: &[u8]| v.iter().copied().min().unwrap_or(255);
    c.check(
        "read_strip with SHARP gives a picture of the same size with more contrast at the edges",
        (b.1, b.2) == (p.1, p.2) && least(&b.0) < least(&p.0),
        &((b.1, b.2), least(&b.0), least(&p.0)),
    );
}
