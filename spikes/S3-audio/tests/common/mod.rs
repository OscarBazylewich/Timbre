//! What the checks share: the record of 1.7.17's reading of each test file (python\read_file.json, made by
//! record_files.py) and what a sound measures, made as the recorder measures 1.7.17's: the level of each ear, the RMS
//! of each 50 ms block, the RMS in each third-octave band (a band-pass biquad of Q 4.32 run as SciPy's lfilter runs
//! it) and the CRC-32 of the float32 samples.

#![allow(dead_code)]

pub mod capped;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::Value;

pub fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

pub fn file(name: &str) -> PathBuf {
    here().join("files").join(name)
}

/// The record, read once.
pub fn record() -> &'static Value {
    static RECORD: OnceLock<Value> = OnceLock::new();
    RECORD.get_or_init(|| {
        let text = std::fs::read_to_string(here().join("python").join("read_file.json")).expect("the record");
        serde_json::from_str(&text).expect("the record is JSON")
    })
}

pub fn cases() -> &'static serde_json::Map<String, Value> {
    record()["cases"].as_object().expect("the record's cases")
}

pub fn case(name: &str) -> &'static Value {
    cases().get(name).unwrap_or_else(|| panic!("the record has no {name}"))
}

pub fn card_rates() -> Vec<u32> {
    record()["about"]["card_rates"].as_array().expect("card rates").iter().map(|v| v.as_u64().unwrap() as u32).collect()
}

pub fn band_centres() -> (Vec<f64>, f64) {
    let about = &record()["about"];
    let centres = about["bands"].as_array().expect("bands").iter().map(|v| v.as_f64().unwrap()).collect();
    (centres, about["band_q"].as_f64().expect("band q"))
}

/// A recorded number (NaN and the infinities as their words).
pub fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("NaN") => f64::NAN,
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => v.as_f64().expect("a number in the record"),
    }
}

pub fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().expect("a list in the record").iter().map(number).collect()
}

/// One reading's measures.
#[derive(Clone, Debug)]
pub struct Measures {
    pub frames: usize,
    pub level: [f64; 2],
    pub block: usize,
    pub blocks: Vec<[f64; 2]>,
    pub bands: [Vec<f64>; 2],
    pub crc32: u32,
}

impl Measures {
    pub fn recorded(v: &Value) -> Measures {
        let level = numbers(&v["level"]);
        let blocks = v["blocks"].as_array().expect("blocks").iter().map(|b| {
            let b = numbers(b);
            [b[0], b[1]]
        });
        let bands = v["bands"].as_array().expect("bands");
        Measures {
            frames: v["frames"].as_u64().expect("frames") as usize,
            level: [level[0], level[1]],
            block: v["block"].as_u64().expect("block") as usize,
            blocks: blocks.collect(),
            bands: [numbers(&bands[0]), numbers(&bands[1])],
            crc32: v["crc32"].as_u64().expect("crc32") as u32,
        }
    }

    pub fn of(frames: &[[f32; 2]], rate: u32) -> Measures {
        let ears = [ear(frames, 0), ear(frames, 1)];
        let block = (f64::from(rate) * 0.05).round() as usize;
        Measures {
            frames: frames.len(),
            level: [db(rms(&ears[0])), db(rms(&ears[1]))],
            block,
            blocks: frames.chunks(block.max(1)).map(|b| [rms(&ear(b, 0)), rms(&ear(b, 1))]).collect(),
            bands: [bands(&ears[0], rate), bands(&ears[1], rate)],
            crc32: crc32(frames),
        }
    }
}

pub fn ear(frames: &[[f32; 2]], which: usize) -> Vec<f64> {
    frames.iter().map(|f| f64::from(f[which])).collect()
}

pub fn rms(x: &[f64]) -> f64 {
    if x.is_empty() { 0.0 } else { (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt() }
}

pub fn db(v: f64) -> f64 {
    20.0 * (v + 1e-12).log10()
}

/// The band-pass biquad at fc (the Audio EQ Cookbook's, 0 dB at its peak): ([b0, b1, b2], [1, a1, a2]).
pub fn band_filter(fc: f64, rate: f64, q: f64) -> ([f64; 3], [f64; 3]) {
    let w0 = 2.0 * std::f64::consts::PI * fc / rate;
    let alpha = w0.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    ([alpha / a0, 0.0, -alpha / a0], [1.0, -2.0 * w0.cos() / a0, (1.0 - alpha) / a0])
}

/// The RMS of one ear in each band below 45 % of the rate, the filter run as SciPy's lfilter runs it, from silence.
pub fn bands(x: &[f64], rate: u32) -> Vec<f64> {
    let (centres, q) = band_centres();
    let rate = f64::from(rate);
    centres
        .iter()
        .take_while(|&&fc| fc < rate * 0.45)
        .map(|&fc| {
            let (b, a) = band_filter(fc, rate, q);
            let (mut z0, mut z1, mut sum) = (0.0, 0.0, 0.0);
            for &v in x {
                let y = z0 + b[0] * v;
                z0 = z1 + v * b[1] - y * a[1];
                z1 = v * b[2] - y * a[2];
                sum += y * y;
            }
            if x.is_empty() { 0.0 } else { (sum / x.len() as f64).sqrt() }
        })
        .collect()
}

/// zlib's CRC-32 of the frames as little-endian float32, left and right in turn (NumPy's tobytes of the result).
pub fn crc32(frames: &[[f32; 2]]) -> u32 {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *e = c;
        }
        t
    });
    let mut crc = !0u32;
    for b in frames.iter().flat_map(|f| f.iter().flat_map(|s| s.to_le_bytes())) {
        crc = table[((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

/// The CRC-32 of a file's bytes.
pub fn file_crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { 0xEDB8_8320 ^ (crc >> 1) } else { crc >> 1 };
        }
    }
    !crc
}

/// The largest difference in dB between two lists of levels: a pair where both are under `floor` (linear) counts 0;
/// a level under it counts as the floor. Lists of different lengths: infinity.
pub fn worst_db(got: &[f64], want: &[f64], floor: f64) -> f64 {
    if got.len() != want.len() {
        return f64::INFINITY;
    }
    got.iter()
        .zip(want)
        .map(
            |(&g, &w)| {
                if g <= floor && w <= floor { 0.0 } else { (20.0 * (g.max(floor) / w.max(floor)).log10()).abs() }
            },
        )
        .fold(0.0, f64::max)
}
