//! One line per test file and sound card rate: what this reading gives next to 1.7.17's record.
//!
//!     cargo run --release --example compare [-- RAW_DIR]
//!
//! Columns: the frames here and in 1.7.17; the largest difference of an ear's level, of a 50 ms block's level and
//! of a third-octave band's level up to 35 % of the lower of the file's and the card's rates, and of the bands above
//! that ("top", where the two resamplers' filters differ); whether the samples are the same bit for bit. Opus files
//! get a second line with the stream decoded at its input rate, as libsndfile decodes it, and a third decoded by
//! opus-decoder (the pure-Rust decoder that was measured and not chosen).
//!
//! RAW_DIR (optional): record_files.py --raw's folder of 1.7.17's results, for the sample-by-sample numbers: the
//! largest difference, the difference's level under the sound's (dB) and the shift that lines the two up best.

#[path = "../tests/common/mod.rs"]
mod common;

use std::path::{Path, PathBuf};
use std::time::Instant;

use common::*;
use s3_audio::files::{self, OPUS_WAY, OpusEngine, OpusRate, OpusWay};
use serde_json::Value;

fn main() {
    let raw: Option<PathBuf> = std::env::args().nth(1).map(PathBuf::from);
    println!(
        "{:<30} {:>5} {:>7} {:>7} {:>7} {:>7} {:>7} {:>6} {:>4} {:>9} {:>9} {:>6}",
        "file", "rate", "frames", "py", "level", "blocks", "bands", "top", "crc", "maxdiff", "residual", "shift"
    );
    for (name, rec) in cases() {
        let mut ways = vec![(name.clone(), OPUS_WAY)];
        if name.ends_with(".opus") || name.starts_with("ogg-opus") {
            ways.push((
                format!("{name} (as written)"),
                OpusWay { rate: OpusRate::AsWritten, engine: OpusEngine::Libopus },
            ));
            ways.push((format!("{name} (opus-decoder)"), OpusWay { rate: OpusRate::Native, engine: OpusEngine::Rust }));
        }
        for (label, opus) in ways {
            let t0 = Instant::now();
            let sound = files::decode_with(&file(name), opus);
            let took = t0.elapsed().as_secs_f64();
            for rate in card_rates() {
                let got = sound.as_ref().map_err(|e| e.clone()).and_then(|s| files::to_rate(s, rate));
                show(&label, name, rec, rate, &got, raw.as_deref());
            }
            if took > 0.05 {
                println!("    (decoded in {took:.3} s)");
            }
        }
    }
}

fn show(label: &str, name: &str, rec: &Value, rate: u32, got: &Result<Vec<[f32; 2]>, String>, raw: Option<&Path>) {
    let py = &rec["read_file"][rate.to_string()];
    match (got, py.get("error")) {
        (Err(e), Some(pe)) => {
            println!("{label:<30} {rate:>5} both refuse: here \"{e}\"; 1.7.17 \"{}\"", pe.as_str().unwrap_or(""))
        }
        (Err(e), None) => println!("{label:<30} {rate:>5} REFUSED here: \"{e}\" (1.7.17 reads it)"),
        (Ok(f), Some(pe)) => {
            println!(
                "{label:<30} {rate:>5} {:>7} READ here; 1.7.17 refuses: \"{}\"",
                f.len(),
                pe.as_str().unwrap_or("")
            )
        }
        (Ok(f), None) => {
            let want = Measures::recorded(py);
            let mine = Measures::of(f, rate);
            let level = (mine.level[0] - want.level[0]).abs().max((mine.level[1] - want.level[1]).abs());
            let blocks = (0..2)
                .map(|k| {
                    let g: Vec<f64> = mine.blocks.iter().map(|b| b[k]).collect();
                    let w: Vec<f64> = want.blocks.iter().map(|b| b[k]).collect();
                    worst_db(&g, &w, 1e-3)
                })
                .fold(0.0, f64::max);
            let file_rate = rec["info"]["rate"].as_u64().unwrap_or(0) as f64;
            let lower = file_rate.min(f64::from(rate));
            let (centres, _) = band_centres();
            let low = centres.iter().take_while(|&&c| c <= 0.35 * lower).count();
            let (mut bands, mut top) = (0.0f64, f64::NAN);
            for k in 0..2 {
                let (g, w) = (&mine.bands[k], &want.bands[k]);
                let n = g.len().min(w.len()).min(low);
                bands = bands.max(worst_db(&g[..n], &w[..n], 1e-4));
                if g.len() > low && w.len() > low {
                    let d = worst_db(&g[low..], &w[low..], 1e-4);
                    top = if top.is_nan() { d } else { top.max(d) };
                }
            }
            let crc = if mine.crc32 == want.crc32 { "same" } else { "-" };
            let (maxdiff, residual, shift) = match raw {
                Some(dir) => samples(f, &dir.join(format!("{name}@{rate}.f32"))),
                None => (f64::NAN, f64::NAN, 0),
            };
            println!(
                "{label:<30} {rate:>5} {:>7} {:>7} {level:>7.4} {blocks:>7.4} {bands:>7.4} {top:>6.2} {crc:>4} \
                 {maxdiff:>9.2e} {residual:>9.1} {shift:>6}",
                mine.frames, want.frames
            );
        }
    }
}

/// (the largest sample difference, the difference's level under 1.7.17's sound in dB, the shift in frames of this
/// reading that matches 1.7.17's best within ±2400, looked for when they differ)
fn samples(mine: &[[f32; 2]], raw: &Path) -> (f64, f64, i64) {
    let Ok(bytes) = std::fs::read(raw) else { return (f64::NAN, f64::NAN, 0) };
    let py: Vec<[f32; 2]> = bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|c| [f32::from_le_bytes([c[0], c[1], c[2], c[3]]), f32::from_le_bytes([c[4], c[5], c[6], c[7]])])
        .collect();
    let n = mine.len().min(py.len());
    let (mut maxd, mut diff, mut sig) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..n {
        for k in 0..2 {
            let d = f64::from(mine[i][k]) - f64::from(py[i][k]);
            maxd = maxd.max(d.abs());
            diff += d * d;
            sig += f64::from(py[i][k]).powi(2);
        }
    }
    let residual = if sig > 0.0 { 10.0 * (diff / sig).log10() } else { f64::NAN };
    // the shift, looked for only when the two differ by more than a decoder's rounding: the correlation of the left
    // ears over the first half second
    if residual.is_nan() || residual < -40.0 {
        return (maxd, residual, 0);
    }
    let m = n.min(24000);
    let mut best = (0i64, f64::MIN);
    for s in -2400i64..=2400 {
        let mut c = 0.0;
        for (i, p) in py.iter().enumerate().take(m) {
            let j = i as i64 + s;
            if j >= 0 && (j as usize) < mine.len() {
                c += f64::from(mine[j as usize][0]) * f64::from(p[0]);
            }
        }
        if c > best.1 {
            best = (s, c);
        }
    }
    (maxd, residual, best.0)
}
