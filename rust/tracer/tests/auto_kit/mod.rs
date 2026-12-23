//! What the automatic read's checks share: the recorded fixtures (fixtures\auto\auto.json and the core look-alikes
//! beside it; fixtures\local\ the others, on this PC only), made by rust\tools\record_auto_fixtures.py; the true words
//! of a look-alike standing in for the reader (as helpers.website_graph.truth_reader stands in for read_strip); and the
//! rules the Python tests read with (drawn_labels off, as tests\tracer\conftest.py turns it off).

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use base::pyjson::Value;
use base::text_reader::{ReadError, Word};
use tracer::Rgb;
use tracer::auto::{Rules, Strip, StripWord, Strips, Treatment};

use crate::common::{field, fixtures, list, number, text, word};

pub fn auto_dir() -> PathBuf {
    fixtures().join("auto")
}

/// The folder of the look-alikes kept on this PC only (git-ignored; recorded again by record_auto_fixtures.py).
pub fn local_dir() -> PathBuf {
    fixtures().join("local")
}

/// Why the local look-alikes' checks skip here.
pub const NO_LOCAL: &str = "the look-alikes kept on this PC only (tests\\fixtures\\local, git-ignored: the owner's \
                            decision O2) aren't here; record_auto_fixtures.py (the git tag python-tools) records them";

pub fn fx() -> &'static Value {
    testkit::fixture(&auto_dir().join("auto.json"))
}

/// local.json, or None where the local folder isn't (as on GitHub).
pub fn local() -> Option<&'static Value> {
    let path = local_dir().join("local.json");
    path.is_file().then(|| testkit::fixture(&path))
}

pub fn part(name: &str) -> &'static Value {
    fx().get(name).unwrap_or_else(|| panic!("auto.json has no {name}"))
}

/// The core look-alikes' records.
pub fn cases() -> &'static Vec<Value> {
    list(part("cases"))
}

/// A core look-alike's record by name.
pub fn case(name: &str) -> &'static Value {
    cases().iter().find(|c| text(field(c, "name")) == name).unwrap_or_else(|| panic!("no look-alike {name}"))
}

/// A recorded picture (PNG, lossless) from a folder.
pub fn png_in(folder: &std::path::Path, file: &str) -> Arc<Rgb> {
    let img = image::open(folder.join(file)).unwrap_or_else(|e| panic!("{file}: {e}")).to_rgb8();
    Arc::new(Rgb::new(img.width() as usize, img.height() as usize, img.into_raw()))
}

/// A core look-alike's picture.
pub fn picture(name: &str) -> Arc<Rgb> {
    png_in(&auto_dir(), text(field(case(name), "file")))
}

/// The rules of the Python tests: drawn_labels off (tests\tracer\conftest.py).
pub fn rules() -> Rules {
    Rules { drawn: None, ..Rules::default() }
}

/// A look-alike's true words.
pub fn true_words(c: &Value) -> Vec<Word> {
    list(field(field(c, "truth"), "words")).iter().map(word).collect()
}

/// Whether a true word is a frequency label (under the grid; the dB labels are in it).
pub fn is_hz(c: &Value, w: &Word) -> bool {
    w.y0 > number(field(field(field(c, "truth"), "plot"), "y1"))
}

/// The true words standing in for the reader: those whose middle is in the part asked for, for each copy (as
/// helpers.website_graph.truth_reader), and the parts asked for.
pub struct Truth {
    pub words: Vec<Word>,
    pub asked: Mutex<Vec<Strip>>,
}

impl Truth {
    pub fn new(words: Vec<Word>) -> Truth {
        Truth { words, asked: Mutex::new(Vec::new()) }
    }

    pub fn asked(&self) -> Vec<Strip> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Strips for Truth {
    fn read(&self, _rgb: &Rgb, s: Strip) -> Result<Vec<StripWord>, ReadError> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).push(s);
        let copies = s.copies.max(1);
        Ok((0..copies)
            .flat_map(|i| {
                self.words
                    .iter()
                    .filter(move |w| {
                        let (xc, yc) = ((w.x0 + w.x1) / 2.0, (w.y0 + w.y1) / 2.0);
                        s.x0 <= xc && xc <= s.x1 && s.y0 <= yc && yc <= s.y1
                    })
                    .map(move |w| StripWord { word: w.clone(), copy: i })
            })
            .collect())
    }
}

/// A stand-in that reads with another one only when `when` says so (else nothing), keeping each part asked for.
pub struct Only<'a, F: Fn(&Strip, usize) -> bool + Sync> {
    pub inner: &'a dyn Strips,
    pub when: F,
    pub asked: Mutex<Vec<Strip>>,
}

impl<'a, F: Fn(&Strip, usize) -> bool + Sync> Only<'a, F> {
    pub fn new(inner: &'a dyn Strips, when: F) -> Only<'a, F> {
        Only { inner, when, asked: Mutex::new(Vec::new()) }
    }

    pub fn asked(&self) -> Vec<Strip> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl<F: Fn(&Strip, usize) -> bool + Sync> Strips for Only<'_, F> {
    fn read(&self, rgb: &Rgb, s: Strip) -> Result<Vec<StripWord>, ReadError> {
        let n = {
            let mut asked = self.asked.lock().unwrap_or_else(|e| e.into_inner());
            asked.push(s);
            asked.len()
        };
        if (self.when)(&s, n) { self.inner.read(rgb, s) } else { Ok(Vec::new()) }
    }
}

/// A recorded treatment (read_strip's gray: false, true or "sharp").
pub fn treatment(v: &Value) -> Treatment {
    match (v.as_bool(), v.as_str()) {
        (Some(false), _) => Treatment::Plain,
        (Some(true), _) => Treatment::Gray,
        (_, Some("sharp")) => Treatment::Sharp,
        _ => panic!("no treatment {v:?}"),
    }
}

/// Bytes from their recorded hex.
pub fn bytes(v: &Value) -> Vec<u8> {
    let s = text(v);
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

/// float32 numbers from their recorded hex (little-endian).
pub fn f32s(v: &Value) -> Vec<f32> {
    bytes(v).chunks(4).map(|c| f32::from_le_bytes(c.try_into().expect("4 bytes"))).collect()
}

/// float64 numbers from their recorded hex (little-endian).
pub fn f64s(v: &Value) -> Vec<f64> {
    bytes(v).chunks(8).map(|c| f64::from_le_bytes(c.try_into().expect("8 bytes"))).collect()
}

/// A recorded number or None (null).
pub fn opt(v: &Value) -> Option<f64> {
    (!v.is_null()).then(|| number(v))
}

/// Within 1e-6 (the fixtures' bar for maths), or both NaN.
pub fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 || (a.is_nan() && b.is_nan())
}

pub fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("an integer in the fixture, not {v:?}"))
}
