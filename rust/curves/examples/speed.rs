//! Times the library on the sample files, the same work rust/tools/record_curve_fixtures.py --times gives the
//! app's Python (texts already read; the mean of up to 3 seconds of repeats):
//!
//!     cargo run --release --example speed
//!
//! The times also go to reports\\curves-speed-rust.json in the project folder, beside the Python ones.
use std::time::Instant;

use curves::{count_points, graphic_eq_text, load_curves, preview_curve, read_curve_file, Filter, Site, TargetAdjust};

/// One timed job: its name and its work.
type Job<'a> = (&'a str, Box<dyn Fn() + 'a>);

fn main() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("samples");
    let dev = root.join("measurements").join("Truthear GATe - B&K 5128, 10 seatings");
    let mut names: Vec<_> = std::fs::read_dir(&dev).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    let texts: Vec<String> = names.iter().map(|p| read_curve_file(&std::fs::read(p).unwrap()).unwrap()).collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let target = read_curve_file(
        &std::fs::read(root.join("targets").join("Diffuse field 5128 -1dB per octave (AutoEq).csv")).unwrap(),
    )
    .unwrap();
    let fit: Vec<Filter> = [
        (32.0, 2.1, 0.8),
        (180.0, -1.4, 1.1),
        (900.0, 0.8, 2.3),
        (2600.0, 3.9, 1.7),
        (5400.0, -5.2, 3.1),
        (8100.0, 2.2, 4.4),
        (11500.0, -3.3, 2.0),
        (15800.0, 4.0, 1.0),
    ]
    .iter()
    .map(|&(f, g, q)| Filter::new("PK", f, g, q))
    .collect();
    let (site, adjust) = (Site::default(), TargetAdjust::default());
    let jobs: [Job<'_>; 4] = [
        (
            "load_curves, 10 files and a target",
            Box::new(|| {
                load_curves(&site, &adjust, &refs, &target).unwrap();
            }),
        ),
        (
            "preview_curve, 10 files",
            Box::new(|| {
                preview_curve(&site, &refs).unwrap();
            }),
        ),
        (
            "count_points, one file",
            Box::new(|| {
                count_points(refs[0]);
            }),
        ),
        (
            "graphic_eq_text, 8 filters",
            Box::new(|| {
                graphic_eq_text(&fit, 48000.0);
            }),
        ),
    ];
    let mut times = Vec::new();
    for (name, job) in &jobs {
        job();
        let (t0, mut n) = (Instant::now(), 0u32);
        while t0.elapsed().as_secs_f64() < 3.0 && n < 100_000 {
            job();
            n += 1;
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
        println!("{name}: {ms:.4} ms (mean of {n})");
        times.push(format!("  \"{name}\": {ms}"));
    }
    let reports = root.join("..").join("reports");
    if std::fs::create_dir_all(&reports).is_ok() {
        let _ = std::fs::write(reports.join("curves-speed-rust.json"), format!("{{\n{}\n}}\n", times.join(",\n")));
    }
}
