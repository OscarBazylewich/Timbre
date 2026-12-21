//! Spike S4's checks against 1.7.17: what python\reads.json says 1.7.17's tracer gave Windows' reader on the sample
//! graph and got back (record_reads.py, in a copy of python-final), against the reader here. The pictures are checked
//! on every PC; the reads need Windows' text reader, and are said as skipped, with the reason, on a PC whose Windows
//! has none (GitHub's computer may be one).

mod common;

use std::sync::{Mutex, PoisonError};

use common::{Checks, kept, mark, mark_of, reader, record, sample, texts, words_of};
use s4_ocr::region::{self, Picture};
use s4_ocr::{ReadError, TextReader, Word};
use serde_json::Value;

/// A reader that keeps what it gave last (the words before read_region puts them in the picture's pixels).
struct Kept<'a> {
    reader: &'a dyn TextReader,
    last: Mutex<Vec<Word>>,
}

impl TextReader for Kept<'_> {
    fn words(&self, rgb: &[u8], width: u32, height: u32) -> Result<Vec<Word>, ReadError> {
        let words = self.reader.words(rgb, width, height)?;
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = words.clone();
        Ok(words)
    }
}

fn regions() -> &'static [Value] {
    record()["label_read"]["regions"].as_array().expect("the label read's parts")
}

fn region_of(r: &Value) -> [f64; 4] {
    [0, 1, 2, 3].map(|i| r["region"][i].as_f64().expect("a part's corner"))
}

fn sample_picture() -> Picture<'static> {
    let s = sample();
    Picture { rgb: &s.rgb, width: s.width, height: s.height }
}

/// How many of the pictures kept as PNG are the automatic read's and how many the treatments'.
fn kept_counts() -> (usize, usize) {
    let auto = kept().iter().filter(|(_, _, p)| p["png"].as_str().is_some_and(|n| n.starts_with("auto-"))).count();
    (auto, kept().len() - auto)
}

#[test]
fn the_recorded_pictures_are_made_here_byte_for_byte() {
    let mut c = Checks::new();
    let s = sample();
    let want = mark_of(&record()["about"]["sample"]);
    c.check(
        "sample: the sample graph here (python\\sample.png) is the picture 1.7.17's tracer read (its size, CRC-32 and \
         Adler-32)",
        mark(&s.rgb, s.width, s.height) == want,
        (mark(&s.rgb, s.width, s.height), want),
    );
    let mut wrong = Vec::new();
    for r in regions() {
        let [x0, y0, x1, y1] = region_of(r);
        let p = region::part(sample_picture(), x0, y0, x1, y1, r["scale"].as_f64().expect("scale"));
        let made = p.big.as_ref().map(|(big, w, h)| mark(big, *w, *h));
        let given = r["picture"].as_str().map(|key| mark_of(&record()["pictures"][key]));
        if made != given {
            wrong.push((r["part"].clone(), made, given));
        }
    }
    c.check(
        &format!(
            "label read: each part made here (read_region's cut and SciPy's zoom of order 1) is the picture 1.7.17 gave \
             the reader, byte for byte ({} parts)",
            regions().len()
        ),
        wrong.is_empty() && !regions().is_empty(),
        &wrong,
    );
    let wrong: Vec<_> =
        kept().iter().filter(|(_, pic, p)| mark(&pic.rgb, pic.width, pic.height) != mark_of(p)).map(|k| &k.0).collect();
    let (auto, treated) = kept_counts();
    c.check(
        &format!(
            "automatic read and treatments: each picture kept as PNG is the picture 1.7.17 gave the reader ({auto} of \
             the automatic read, {treated} of read_strip's treatments on the sample's label places: size, CRC-32, \
             Adler-32)"
        ),
        wrong.is_empty() && auto > 0 && treated > 0,
        &wrong,
    );
}

/// record_reads.py's seeded_bytes: x = x * 1103515245 + 12345 modulo 2^31, each byte bits 16 to 23 of x.
fn seeded_bytes(seed: u64, n: usize) -> Vec<u8> {
    let mut x = seed;
    (0..n)
        .map(|_| {
            x = (x * 1_103_515_245 + 12_345) & 0x7FFF_FFFF;
            (x >> 16) as u8
        })
        .collect()
}

#[test]
fn the_zoom_is_scipys() {
    let mut c = Checks::new();
    let cases = record()["zoom_cases"].as_array().expect("the zoom cases");
    let n = |z: &Value, k: &str| z[k].as_u64().unwrap_or_else(|| panic!("{k} in {z}"));
    let mut wrong = Vec::new();
    for z in cases {
        let (w, h) = (n(z, "w") as usize, n(z, "h") as usize);
        let mut rgb = seeded_bytes(n(z, "seed"), w * h * 3);
        if z["bilevel"] == true {
            rgb.iter_mut().for_each(|v| *v = (*v >> 7) * 255);
        }
        let (big, bw, bh) = region::zoom(&rgb, w, h, z["k"].as_f64().expect("k"));
        if mark(&big, bw, bh) != mark_of(z) {
            wrong.push(format!("{w} x {h} at k {}: {bw} x {bh}", z["k"]));
        }
    }
    let black = cases.iter().filter(|z| z["black_end"] == true).count();
    c.check(
        &format!(
            "label read: read_region's zoom here is SciPy's ndimage.zoom of order 1, byte for byte, on {} seeded \
             pictures (sides 1 to 60 px, k 0.5 to 6; {black} of them with SciPy's last row or column black)",
            cases.len()
        ),
        wrong.is_empty() && cases.len() == 300 && black > 0,
        &wrong,
    );
}

#[test]
fn the_record_is_a_label_read_that_passed() {
    let mut c = Checks::new();
    let lr = &record()["label_read"];
    c.check(
        "the record: 1.7.17 read the sample graph's labels with Windows' reader as +90 to +40 dB, with 10 frequency \
         labels matching the grid",
        lr["values"]["d1"] == "90"
            && lr["values"]["d2"] == "40"
            && lr["axis_note"]
                == "Detected labels: dB +90 to +40; 10 frequency labels match the grid. Verify the green boxes against \
                    the image.",
        (&lr["values"], &lr["axis_note"]),
    );
    let pictures = record()["pictures"].as_object().expect("pictures");
    c.check(
        &format!(
            "the record: 1.7.17's reader read each of the {} pictures into the same words at each of its 3 reads",
            pictures.len()
        ),
        pictures.values().all(|p| p["same_each_time"] == true && p["seconds"].as_array().map(Vec::len) == Some(3)),
        pictures.iter().filter(|(_, p)| p["same_each_time"] != true).map(|(k, _)| k).collect::<Vec<_>>(),
    );
}

#[test]
fn the_reader_here_gives_1717s_words() {
    let (auto, treated) = kept_counts();
    let parts = regions().iter().filter(|r| r["picture"].is_string()).count();
    let all = parts + auto + treated;
    let same = format!(
        "the reader here reads each picture 1.7.17's reader read on the sample graph into the same words, with the \
         same boxes ({all} pictures: the label read's {parts} parts, the automatic read's {auto}, the treatments' \
         {treated})"
    );
    let region =
        "label read: read_region's words here are 1.7.17's, put in the sample graph's pixels (left, right, below)";
    let mut c = Checks::new();
    let reader = match reader() {
        Ok(r) => r,
        Err(why) => return c.skipped(&why, &[&same, region]),
    };
    let keeping = Kept { reader, last: Mutex::new(Vec::new()) };
    let (mut read, mut differ, mut region_differ) = (0, Vec::new(), Vec::new());
    for r in regions() {
        let [x0, y0, x1, y1] = region_of(r);
        *keeping.last.lock().unwrap_or_else(PoisonError::into_inner) = Vec::new();
        let got = region::read_region(&keeping, sample_picture(), x0, y0, x1, y1, r["scale"].as_f64().expect("scale"));
        let got = got.unwrap_or_else(|e| panic!("the label read's {} part: {e:?}", r["part"]));
        if got != words_of(&r["words"]) {
            region_differ.push((r["part"].clone(), texts(&got).join(" "), texts(&words_of(&r["words"])).join(" ")));
        }
        if let Some(key) = r["picture"].as_str() {
            read += 1;
            let raw = keeping.last.lock().unwrap_or_else(PoisonError::into_inner).clone();
            if raw != words_of(&record()["pictures"][key]["words"]) {
                differ.push(key.to_owned());
            }
        }
    }
    for (key, pic, p) in kept() {
        let got = reader.words(&pic.rgb, pic.width as u32, pic.height as u32);
        read += 1;
        if got.as_ref().ok() != Some(&words_of(&p["words"])) {
            differ.push(format!("{key}: {:?}", got.map(|w| texts(&w).join(" "))));
        }
    }
    c.check(
        &same,
        differ.is_empty() && read == all && all == record()["pictures"].as_object().map_or(0, |p| p.len()),
        (read, &differ),
    );
    c.check(region, region_differ.is_empty(), &region_differ);
}
