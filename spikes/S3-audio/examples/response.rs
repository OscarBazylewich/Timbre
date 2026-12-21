//! The resampler's response: a sine at each frequency resampled as Listen resamples a file, and its level after
//! (dB; 0 is unchanged), measured over the middle half second.
//!
//!     cargo run --release --example response

use s3_audio::files::{Sound, to_rate};

const CASES: [(u32, u32, &[f64]); 4] = [
    (44100, 48000, &[1000.0, 10000.0, 15000.0, 16000.0, 17000.0, 18000.0, 19000.0, 20000.0, 21000.0, 21500.0, 22000.0]),
    (22050, 48000, &[1000.0, 5000.0, 8000.0, 9000.0, 9500.0, 10000.0, 10500.0, 11000.0]),
    (48000, 44100, &[1000.0, 15000.0, 18000.0, 19000.0, 20000.0, 21000.0, 21500.0, 22000.0, 23000.0]),
    (8000, 48000, &[1000.0, 2500.0, 3000.0, 3500.0, 3800.0, 3950.0]),
];

fn main() {
    for (from, to, freqs) in CASES {
        let mut row = Vec::new();
        for &f in freqs {
            let frames = (0..from)
                .map(|i| {
                    let v = (2.0 * std::f64::consts::PI * f * f64::from(i) / f64::from(from)).sin() as f32;
                    [v, v]
                })
                .collect();
            let y = to_rate(&Sound { rate: from, frames }, to).expect("resampled");
            let mid = &y[y.len() / 4..3 * y.len() / 4];
            let rms = (mid.iter().map(|s| f64::from(s[0]).powi(2)).sum::<f64>() / mid.len() as f64).sqrt();
            row.push(format!("{f}: {:+.3}", 20.0 * (rms * 2f64.sqrt()).log10()));
        }
        println!("{from} -> {to}: {}", row.join(", "));
    }
}
