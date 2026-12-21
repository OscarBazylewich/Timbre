//! Spike S4's measurements for DECISION.md (cargo run --release --example measure): Windows' reader from Rust next to
//! what record_reads.py measured from 1.7.17 (python\reads.json): the time of each read of the recorded pictures,
//! the edges (a picture under 40 px, a side over Windows' limit), two reads at the same time, and how much a picture
//! may change before its words do.

#[path = "../tests/common/mod.rs"]
mod common;

use std::sync::{Arc, Barrier};
use std::time::Instant;

use common::{kept, mark, mark_of, record, sample, texts, words_of};
use s4_ocr::region::{self, Picture};
use s4_ocr::{Engine, ReadError, Reader, TextReader, Windows, Word, padded_bgra};
use windows::Media::Ocr::OcrEngine;

/// What one read gave, in a few words.
fn said(r: &Result<Vec<Word>, ReadError>) -> String {
    match r {
        Ok(w) if w.len() <= 12 => format!("words {:?}", texts(w)),
        Ok(w) => format!("{} words", w.len()),
        Err(ReadError::Unavailable(s)) => format!("unavailable: {s}"),
        Err(ReadError::Failed(s)) => format!("error: {s}"),
    }
}

/// The engine's own read of an RGB picture, without the reader's padding and lock (ocr.py's _read).
fn direct(engine: &Windows, rgb: &[u8], w: usize, h: usize) -> Result<Vec<Word>, ReadError> {
    let bgra: Vec<u8> = rgb.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*b, *g, *r, 255]).collect();
    engine.read(&bgra, w, h)
}

fn white(w: usize, h: usize) -> Vec<u8> {
    vec![255; w * h * 3]
}

/// The label read's parts, made again from the sample graph: (name, picture, width, height, its record).
fn label_parts() -> Vec<(String, Vec<u8>, usize, usize, &'static serde_json::Value)> {
    let s = sample();
    let pic = Picture { rgb: &s.rgb, width: s.width, height: s.height };
    let mut out = Vec::new();
    for r in record()["label_read"]["regions"].as_array().unwrap() {
        let [x0, y0, x1, y1] = [0, 1, 2, 3].map(|i| r["region"][i].as_f64().unwrap());
        let p = region::part(pic, x0, y0, x1, y1, r["scale"].as_f64().unwrap());
        if let (Some((big, w, h)), Some(key)) = (p.big, r["picture"].as_str()) {
            out.push((r["part"].as_str().unwrap().to_owned(), big, w, h, &record()["pictures"][key]));
        }
    }
    out
}

/// Every recorded picture: (its key, its RGB, width, height, its record).
fn all_pictures() -> Vec<(String, Vec<u8>, usize, usize, &'static serde_json::Value)> {
    let mut out: Vec<_> = label_parts()
        .into_iter()
        .map(|(_, big, w, h, rec)| {
            let (pw, ph, c, a) = mark_of(rec);
            (format!("{pw}x{ph}-{c:08x}-{a:08x}"), big, w, h, rec)
        })
        .collect();
    for (key, p, rec) in kept() {
        out.push((key.clone(), p.rgb.clone(), p.width, p.height, *rec));
    }
    out
}

fn ms(s: f64) -> String {
    format!("{:.1} ms", s * 1000.0)
}

fn main() {
    let rec = record();
    let reader = Reader::new(Windows::new());
    let engine = reader.engine();
    if let Err(e) = engine.engine() {
        println!("Windows has no text reader here: {e:?}");
        return;
    }
    println!("== Windows' reader");
    println!("language {:?}, MaxImageDimension {:?}", engine.language(), OcrEngine::MaxImageDimension());
    let mut starts = Vec::new();
    for _ in 0..3 {
        let t = Instant::now();
        let _ = OcrEngine::TryCreateFromUserProfileLanguages();
        starts.push(ms(t.elapsed().as_secs_f64()));
    }
    println!("making an engine: {starts:?} (1.7.17: {:?} s)", rec["measured"]["engine_seconds"]);

    println!("\n== The recorded pictures, each read 3 times (the fastest kept)");
    let pictures = all_pictures();
    let (mut ours, mut theirs, mut same, mut marks) = (0.0, 0.0, 0, 0);
    let mut rows = Vec::new();
    for (key, rgb, w, h, prec) in &pictures {
        marks += usize::from(mark(rgb, *w, *h) == mark_of(prec));
        let mut best = f64::MAX;
        let mut got = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            let r = reader.words(rgb, *w as u32, *h as u32).expect("a read");
            best = best.min(t.elapsed().as_secs_f64());
            got.push(r);
        }
        let py = prec["seconds"].as_array().unwrap().iter().map(|s| s.as_f64().unwrap()).fold(f64::MAX, f64::min);
        let want = words_of(&prec["words"]);
        same += usize::from(got.iter().all(|g| *g == want));
        ours += best;
        theirs += py;
        rows.push((key.clone(), *w, *h, best, py, want.len()));
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.1 * r.2));
    for (key, w, h, t, py, n) in rows.iter().take(6) {
        println!("{key:32} {w:5} x {h:4}  {n:2} words  here {}  1.7.17 {}", ms(*t), ms(*py));
    }
    println!(
        "{} pictures: marks the same {marks}, words and boxes the same each time {same}; all reads: here {}, 1.7.17 {}",
        pictures.len(),
        ms(ours),
        ms(theirs)
    );
    let spread = |mut t: Vec<f64>| {
        t.sort_by(f64::total_cmp);
        format!("fastest {}, median {}, slowest {}", ms(t[0]), ms(t[t.len() / 2]), ms(t[t.len() - 1]))
    };
    println!("a read here: {}", spread(rows.iter().map(|r| r.3).collect()));
    println!("a read in 1.7.17: {}", spread(rows.iter().map(|r| r.4).collect()));

    println!("\n== Pictures under 40 px (the engine's own read, no padding)");
    let m = &rec["measured"];
    for (w, h) in [(1, 1), (20, 20), (39, 39), (100, 39), (39, 100), (40, 40)] {
        let r = direct(engine, &white(w, h), w, h);
        println!("white {w} x {h}: here {}  1.7.17 {}", said(&r), m["small"][format!("white {w} x {h}")]);
    }
    let s = sample();
    let (y0, y1, x0, x1) = (64, 88, 50, 86);
    let mut label = Vec::new();
    for y in y0..y1 {
        label.extend_from_slice(&s.rgb[(y * s.width + x0) * 3..(y * s.width + x1) * 3]);
    }
    let (lw, lh) = (x1 - x0, y1 - y0);
    println!(
        "the 90 label, {lw} x {lh}: as it is {}, padded {}  (1.7.17: {} / {})",
        said(&direct(engine, &label, lw, lh)),
        said(&reader.words(&label, lw as u32, lh as u32)),
        m["small"]["the 90 label, 36 x 24, as it is"],
        m["small"]["the 90 label, 36 x 24, padded by ocr.words"]
    );
    let (bgra, pw, ph) = padded_bgra(&label, lw, lh);
    println!("padded to {pw} x {ph} ({} bytes)", bgra.len());

    println!("\n== A side over Windows' limit");
    for (w, h) in [(10000, 40), (10001, 40), (40, 10000), (40, 10001)] {
        let r = direct(engine, &white(w, h), w, h);
        println!("white {w} x {h}: here {}  1.7.17 {}", said(&r), m["side"][format!("white {w} x {h}")]);
    }
    let tall = white(300, 12000);
    let p = region::part(Picture { rgb: &tall, width: 300, height: 12000 }, 0.0, 0.0, 300.0, 12000.0, 2.0);
    let (_, bw, bh) = p.big.as_ref().unwrap();
    println!("read_region of a 300 x 12000 part at scale 2: given {bw} x {bh} (k {})", p.k);

    println!("\n== Two reads at the same time (each 3 rounds; the tiled sample, 2400 x 1440)");
    let (tw, th) = (s.width * 2, s.height * 2);
    let mut tiled = Vec::with_capacity(tw * th * 3);
    for y in 0..th {
        let row = &s.rgb[(y % s.height) * s.width * 3..][..s.width * 3];
        tiled.extend_from_slice(row);
        tiled.extend_from_slice(row);
    }
    let (bgra, _, _) = padded_bgra(&tiled, tw, th);
    let bgra = Arc::new(bgra);
    let t = Instant::now();
    let alone = engine.read(&bgra, tw, th).map(|w| w.len());
    let one = t.elapsed().as_secs_f64();
    println!("one read alone: {:?} words in {}", alone, ms(one));
    let shared = Arc::new(Windows::new());
    for (name, own) in [("one engine, no lock", false), ("an engine each", true)] {
        for _ in 0..3 {
            let gate = Arc::new(Barrier::new(2));
            let t = Instant::now();
            let handles: Vec<_> = (0..2)
                .map(|_| {
                    let (gate, bgra, shared) = (gate.clone(), bgra.clone(), shared.clone());
                    std::thread::spawn(move || {
                        let mine = Windows::new();
                        let e: &Windows = if own { &mine } else { &shared };
                        e.engine().expect("an engine");
                        gate.wait();
                        said(&e.read(&bgra, tw, th))
                    })
                })
                .collect();
            let got: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
            println!("{name}: {got:?} in {}", ms(t.elapsed().as_secs_f64()));
        }
    }
    println!("1.7.17, one engine without its lock: {}", rec["measured"]["two_at_once"]);
    let gate = Arc::new(Barrier::new(6));
    let reader = Arc::new(reader);
    let t = Instant::now();
    let handles: Vec<_> = (0..6)
        .map(|_| {
            let (gate, reader, tiled) = (gate.clone(), reader.clone(), tiled.clone());
            std::thread::spawn(move || {
                gate.wait();
                reader.words(&tiled, tw as u32, th as u32).map(|w| w.len())
            })
        })
        .collect();
    let got: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    println!("the reader (its lock) from 6 threads at once: {got:?} in {}", ms(t.elapsed().as_secs_f64()));

    println!("\n== How much a picture may change before its words do");
    let parts = label_parts();
    let mut changed = Vec::new();
    for (name, big, w, h, prec) in &parts {
        let want = words_of(&prec["words"]);
        let pic = Picture { rgb: &s.rgb, width: s.width, height: s.height };
        let r = record()["label_read"]["regions"].as_array().unwrap().iter().find(|r| r["part"] == name.as_str());
        let r = r.unwrap();
        let [x0, y0, x1, y1] = [0, 1, 2, 3].map(|i| r["region"][i].as_f64().unwrap());
        let p = region::part(pic, x0, y0, x1, y1, r["scale"].as_f64().unwrap());
        let (cut, cw, ch) = cut(&s.rgb, s.width, p.x0, p.y0, p.x1, p.y1);
        let (centres, ow, oh) = centre_zoom(&cut, cw, ch, p.k);
        let by_centres = reader.words(&centres, ow as u32, oh as u32).unwrap();
        let lighter: Vec<u8> = big.iter().map(|v| v.saturating_add(1)).collect();
        let lighter = reader.words(&lighter, *w as u32, *h as u32).unwrap();
        let noisy = checker(big, *w);
        let noisy = reader.words(&noisy, *w as u32, *h as u32).unwrap();
        println!(
            "label read, {name} ({w} x {h}): texts {:?}\n  zoom by pixel centres ({ow} x {oh}): texts {} boxes {}\n  \
             every value 1 lighter: texts {} boxes {}\n  values 1 up and down in a checkerboard: texts {} boxes {}",
            texts(&want),
            same_texts(&by_centres, &want),
            by_centres == want,
            same_texts(&lighter, &want),
            lighter == want,
            same_texts(&noisy, &want),
            noisy == want
        );
        if by_centres != want || lighter != want || noisy != want {
            changed.push(name.clone());
        }
    }
    let (mut n, mut texts_differ, mut boxes_differ) = (0, Vec::new(), 0);
    for (key, rgb, w, _h, prec) in all_pictures().into_iter().skip(parts.len()) {
        let want = words_of(&prec["words"]);
        let noisy = checker(&rgb, w);
        let got = reader.words(&noisy, w as u32, (rgb.len() / w / 3) as u32).unwrap();
        n += 1;
        if !same_texts(&got, &want) {
            texts_differ.push(format!("{key}: {:?} -> {:?}", texts(&want), texts(&got)));
        } else if got != want {
            boxes_differ += 1;
        }
    }
    println!(
        "automatic read's {n} pictures, values 1 up and down in a checkerboard: texts differ in {} ({texts_differ:?}), \
         only boxes in {boxes_differ}",
        texts_differ.len()
    );
}

fn same_texts(a: &[Word], b: &[Word]) -> bool {
    texts(a) == texts(b)
}

fn cut(rgb: &[u8], width: usize, x0: i64, y0: i64, x1: i64, y1: i64) -> (Vec<u8>, usize, usize) {
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut out = Vec::with_capacity(w * h * 3);
    for y in y0 as usize..y1 as usize {
        out.extend_from_slice(&rgb[(y * width + x0 as usize) * 3..][..w * 3]);
    }
    (out, w, h)
}

/// A bilinear zoom that samples at pixel centres ((i + 0.5) / k - 0.5, as most picture libraries' resize does),
/// rounded: a zoom "a level off" SciPy's.
fn centre_zoom(rgb: &[u8], w: usize, h: usize, k: f64) -> (Vec<u8>, usize, usize) {
    let (ow, oh) = ((w as f64 * k).round() as usize, (h as f64 * k).round() as usize);
    let at = |i: usize, n: usize, o: usize| {
        let c = ((i as f64 + 0.5) * n as f64 / o as f64 - 0.5).clamp(0.0, (n - 1) as f64);
        let i0 = c.floor() as usize;
        (i0, (i0 + 1).min(n - 1), c - i0 as f64)
    };
    let mut out = vec![0u8; ow * oh * 3];
    for oy in 0..oh {
        let (y0, y1, fy) = at(oy, h, oh);
        for ox in 0..ow {
            let (x0, x1, fx) = at(ox, w, ow);
            for c in 0..3 {
                let v = |y: usize, x: usize| f64::from(rgb[(y * w + x) * 3 + c]);
                let top = v(y0, x0) * (1.0 - fx) + v(y0, x1) * fx;
                let bottom = v(y1, x0) * (1.0 - fx) + v(y1, x1) * fx;
                out[(oy * ow + ox) * 3 + c] = (top * (1.0 - fy) + bottom * fy).round() as u8;
            }
        }
    }
    (out, ow, oh)
}

/// Each value 1 up or down, by a checkerboard of pixels.
fn checker(rgb: &[u8], w: usize) -> Vec<u8> {
    rgb.iter()
        .enumerate()
        .map(|(i, v)| {
            let p = i / 3;
            if (p % w + p / w).is_multiple_of(2) { v.saturating_add(1) } else { v.saturating_sub(1) }
        })
        .collect()
}
