//! The timing at 16 MP: each large picture that `record_pictures.py --big DIR` made, read here (the fastest of 3
//! runs), and compared with what 1.7.17 made of it (DIR\qt-<name>.png).
//!
//!     cargo run --release --example time16mp -- DIR

use s8_pictures::{MAX_PIXELS, picture_mark, read};
use std::time::Instant;

fn fastest<T>(mut f: impl FnMut() -> T) -> (f64, T) {
    let mut best = f64::MAX;
    let mut out = None;
    for _ in 0..3 {
        let t = Instant::now();
        let r = f();
        best = best.min(t.elapsed().as_secs_f64());
        out = Some(r);
    }
    (best, out.unwrap())
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder of record_pictures.py --big"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("big-"))
        .collect();
    names.sort();
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let (decode, img) = fastest(|| image::load_from_memory(&bytes).unwrap());
        let (whole, p) = fastest(|| read(&bytes, MAX_PIXELS).unwrap());
        let (mark_s, _) = fastest(|| picture_mark(&p));
        let want = image::open(dir.join(format!("qt-{name}.png"))).unwrap().to_rgb8();
        let differ = want.as_raw().iter().zip(&p.rgb).filter(|(a, b)| a != b).count();
        println!(
            "{name}: {}x{} to {}x{} ({}), decode {decode:.3} s, read in all {whole:.3} s, mark {mark_s:.4} s; \
             {} bytes differ from 1.7.17's",
            img.width(),
            img.height(),
            p.width,
            p.height,
            p.header.qt.name(),
            if want.dimensions() == (p.width as u32, p.height as u32) { differ.to_string() } else { "size".into() }
        );
    }
}
