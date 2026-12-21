//! What the checks and the measurement share: the record of 1.7.17's reads (python\reads.json and its pictures,
//! made by record_reads.py), the reader made once, and the plain-words checks.

#![allow(dead_code)] // (each test file and the measurement use a part)

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use s4_ocr::{ReadError, Reader, Windows, Word, windows_reader};
use serde_json::Value;

pub fn here() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

pub fn recorded() -> PathBuf {
    here().join("python")
}

/// python\reads.json, read once.
pub fn record() -> &'static Value {
    static RECORD: OnceLock<Value> = OnceLock::new();
    RECORD.get_or_init(|| {
        let text = std::fs::read_to_string(recorded().join("reads.json")).expect("python\\reads.json");
        serde_json::from_str(&text).expect("reads.json is JSON")
    })
}

/// An RGB picture: its bytes, width and height.
pub struct Rgb {
    pub rgb: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

/// A recorded PNG as RGB (a gray one too: each pixel's three values the same).
pub fn png(name: &str) -> Rgb {
    let img = image::open(recorded().join(name)).unwrap_or_else(|e| panic!("python\\{name}: {e}")).to_rgb8();
    let (width, height) = (img.width() as usize, img.height() as usize);
    Rgb { rgb: img.into_raw(), width, height }
}

/// The sample graph as 1.7.17's tracer got it (python\sample.png).
pub fn sample() -> &'static Rgb {
    static SAMPLE: OnceLock<Rgb> = OnceLock::new();
    SAMPLE.get_or_init(|| png("sample.png"))
}

/// The pictures the record keeps as PNG (the automatic read's, "auto-…", and the treatments', "treated-…"), each read
/// once: (its key, the picture, its record).
pub fn kept() -> &'static [(String, Rgb, &'static Value)] {
    static KEPT: OnceLock<Vec<(String, Rgb, &'static Value)>> = OnceLock::new();
    KEPT.get_or_init(|| {
        let pictures = record()["pictures"].as_object().expect("pictures");
        pictures.iter().filter_map(|(key, p)| p["png"].as_str().map(|name| (key.clone(), png(name), p))).collect()
    })
}

/// A picture's mark as the record keeps it: width, height, CRC-32 and Adler-32 of its RGB bytes.
pub fn mark(rgb: &[u8], width: usize, height: usize) -> (u64, u64, u64, u64) {
    let mut adler = adler2::Adler32::new();
    adler.write_slice(rgb);
    (width as u64, height as u64, u64::from(crc32fast::hash(rgb)), u64::from(adler.checksum()))
}

/// The mark a record gives (a picture's record, or the sample's).
pub fn mark_of(v: &Value) -> (u64, u64, u64, u64) {
    let n = |k: &str| v[k].as_u64().unwrap_or_else(|| panic!("{k} in {v}"));
    (n("width"), n("height"), n("crc32"), n("adler32"))
}

/// Recorded words as Words (read_strip's "copy" left out: it isn't the reader's).
pub fn words_of(v: &Value) -> Vec<Word> {
    v.as_array()
        .expect("a list of words")
        .iter()
        .map(|w| Word {
            text: w["text"].as_str().expect("text").to_owned(),
            x0: w["x0"].as_f64().expect("x0"),
            y0: w["y0"].as_f64().expect("y0"),
            x1: w["x1"].as_f64().expect("x1"),
            y1: w["y1"].as_f64().expect("y1"),
        })
        .collect()
}

pub fn texts(words: &[Word]) -> Vec<&str> {
    words.iter().map(|w| w.text.as_str()).collect()
}

/// The process's one reader (as the app has one), and whether Windows has one here: Err holds why not.
pub fn reader() -> Result<&'static Reader<Windows>, String> {
    static READER: OnceLock<Result<Reader<Windows>, String>> = OnceLock::new();
    READER
        .get_or_init(|| {
            let r = windows_reader();
            match r.engine().engine() {
                Ok(_) => Ok(r),
                Err(ReadError::Unavailable(words)) => Err(format!("Windows has no text reader here ({words})")),
                Err(ReadError::Failed(words)) => Err(format!("Windows' text reader didn't start here ({words})")),
            }
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The plain-words checks: each prints "ok name" or "FAIL name (detail)"; a check that can't run here is printed as
/// skipped with the reason. The test fails at its end, listing every failed name.
pub struct Checks(Vec<String>);

impl Checks {
    pub fn new() -> Self {
        Checks(Vec::new())
    }

    pub fn check(&mut self, name: &str, ok: bool, detail: impl Debug) {
        if ok {
            println!("ok   {name}");
        } else {
            println!("FAIL {name}  ({detail:?})");
            self.0.push(name.to_owned());
        }
    }

    pub fn skipped(&mut self, reason: &str, names: &[&str]) {
        for name in names {
            println!("skip {name}  ({reason})");
        }
    }
}

impl Drop for Checks {
    fn drop(&mut self) {
        if !self.0.is_empty() && !std::thread::panicking() {
            panic!("{} check(s) failed: {:?}", self.0.len(), self.0);
        }
    }
}
