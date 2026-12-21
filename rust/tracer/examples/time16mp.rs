//! The timing at 16 MP: each large picture that `record_tracer_pictures.py --big DIR` made, read here (the fastest
//! of 3 runs), and compared with what 1.7.17 made of it (DIR\qt-<name>.png).
//!
//!     cargo run --release --example time16mp -- DIR

use std::time::Instant;

use tracer::picture::{MAX_PIXELS, read};

fn fastest<T>(mut f: impl FnMut() -> T) -> (f64, T) {
    let mut best = f64::MAX;
    let mut out = None;
    for _ in 0..3 {
        let t = Instant::now();
        let r = f();
        best = best.min(t.elapsed().as_secs_f64());
        out = Some(r);
    }
    (best, out.expect("3 runs"))
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder of record_tracer_pictures.py --big"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("the folder")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("big-"))
        .collect();
    names.sort();
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).expect("the picture");
        let (decode, img) = fastest(|| image::load_from_memory(&bytes).expect("a picture"));
        let (whole, p) = fastest(|| read(&bytes, MAX_PIXELS).expect("read"));
        let (mark, _) = fastest(|| p.rgb.mark());
        let want = image::open(dir.join(format!("qt-{name}.png"))).expect("Qt's picture").to_rgb8();
        let differ = want.as_raw().iter().zip(&p.rgb.data).filter(|(a, b)| a != b).count();
        let same_size = want.dimensions() == (p.rgb.width as u32, p.rgb.height as u32);
        println!(
            "{name}: {}x{} to {}x{} ({}), decode {decode:.3} s, read in all {whole:.3} s, mark {mark:.4} s; {} bytes differ from 1.7.17's",
            img.width(),
            img.height(),
            p.rgb.width,
            p.rgb.height,
            p.header.qt.name(),
            if same_size { differ.to_string() } else { "size".into() }
        );
    }
}
