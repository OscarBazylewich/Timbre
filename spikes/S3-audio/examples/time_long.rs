//! The time to read a long file as Listen reads it (decode, then resample to 48 kHz), the fastest of 3 runs, next to
//! 1.7.17's read_file times that record_files.py --long left in the same folder.
//!
//!     cargo run --release --example time_long -- DIR

use std::time::Instant;

use s3_audio::files::{self, OPUS_WAY, OpusWay};

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder of record_files.py --long"));
    let python = std::fs::read_to_string(dir.join("python-times.json")).unwrap_or_default();
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .expect("the folder")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.starts_with("long-") && !n.ends_with(".json"))
        .collect();
    names.sort();
    let mut ways = vec![("", OPUS_WAY)];
    ways.push((" (opus-decoder)", OpusWay { rate: files::OpusRate::Native, engine: files::OpusEngine::Rust }));
    for name in names {
        for &(label, way) in &ways {
            if !label.is_empty() && !name.ends_with(".opus") {
                continue;
            }
            let path = dir.join(&name);
            let (mut decode, mut resample, mut frames) = (f64::MAX, f64::MAX, 0);
            for _ in 0..3 {
                let t0 = Instant::now();
                let sound = files::decode_with(&path, way).expect("decoded");
                let t1 = Instant::now();
                let out = files::to_rate(&sound, 48000).expect("resampled");
                let t2 = Instant::now();
                decode = decode.min((t1 - t0).as_secs_f64());
                resample = resample.min((t2 - t1).as_secs_f64());
                frames = out.len();
            }
            let py = python
                .split(&format!("\"{name}\""))
                .nth(1)
                .and_then(|rest| rest.split("\"seconds\": ").nth(1))
                .and_then(|s| s.split([',', '\n']).next())
                .unwrap_or("?");
            println!(
                "{:<30} decode {decode:.3} s, resample {resample:.3} s, in all {:.3} s, {frames} frames; 1.7.17 {py} s",
                format!("{name}{label}"),
                decode + resample
            );
        }
    }
}
