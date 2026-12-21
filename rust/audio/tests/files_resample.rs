//! The resampler as Listen uses it (files::to_rate): what it keeps, its length and its timing (spike S3's checks,
//! ported).

use audio::Frames;
use audio::files::{Sound, to_rate};

fn sine(rate: u32, hz: f64, frames: usize) -> Sound {
    let frames = (0..frames)
        .map(|i| {
            let v = (2.0 * std::f64::consts::PI * hz * i as f64 / f64::from(rate)).sin() as f32;
            [v, v]
        })
        .collect();
    Sound { rate, frames }
}

/// The level of the middle half of the left ear, in dB of a full-scale sine.
fn middle_db(y: &Frames) -> f64 {
    let mid = &y[y.len() / 4..3 * y.len() / 4];
    let rms = (mid.iter().map(|s| f64::from(s[0]).powi(2)).sum::<f64>() / mid.len() as f64).sqrt();
    20.0 * (rms * 2f64.sqrt() + 1e-30).log10()
}

#[test]
fn the_resampler_keeps_every_tone_up_to_21_5_khz_and_none_past_the_top() {
    // (1.7.17's resample_poly, measured the same way by spike S3: -0.12 dB at 19 kHz, -0.78 at 20, -2.07 at 21 from
    // 44.1 to 48 kHz, and a 23 kHz tone going from 48 to 44.1 kHz came through at -11 dB, folded to 21.1 kHz)
    let kept: [(u32, u32, &[f64]); 3] = [
        (44100, 48000, &[1000.0, 10000.0, 15000.0, 18000.0, 19000.0, 20000.0, 21000.0, 21500.0]),
        (48000, 44100, &[1000.0, 15000.0, 20000.0, 21000.0, 21500.0]),
        (22050, 48000, &[1000.0, 8000.0, 9500.0, 10000.0, 10500.0]),
    ];
    for (from, to, tones) in kept {
        for &hz in tones {
            let y = to_rate(sine(from, hz, from as usize / 2), to).expect("resampled");
            let db = middle_db(&y);
            assert!(db.abs() < 0.01, "{hz} Hz from {from} to {to}: {db:.4} dB");
        }
    }
    let gone: [(u32, u32, f64, f64); 3] =
        [(44100, 48000, 22000.0, -50.0), (22050, 48000, 11000.0, -50.0), (48000, 44100, 23000.0, -100.0)];
    for (from, to, hz, below) in gone {
        let db = middle_db(&to_rate(sine(from, hz, from as usize / 2), to).expect("resampled"));
        assert!(db < below, "{hz} Hz from {from} to {to}: {db:.1} dB");
    }
}

#[test]
fn the_resampled_length_is_1_7_17s() {
    // (resample_poly's length: the frames times the ratio, rounded up; 1.7.17 rounded an unusual rate's ratio first,
    // which for 44,101 Hz gave the same lengths)
    for (n, from, to, want) in [
        (88200, 44100, 48000, 96000),
        (5512, 22050, 48000, 11999),
        (11025, 44101, 48000, 12000),
        (11025, 44101, 44100, 11025),
        (1, 8000, 48000, 6),
        (7, 48000, 44100, 7),
        (12345, 96000, 44100, 5671),
        (100_000, 16000, 44100, 275_625),
    ] {
        let sound = Sound { rate: from, frames: vec![[0.1, -0.1]; n] };
        assert_eq!(to_rate(sound, to).expect("resampled").len(), want, "{n} frames from {from} to {to}");
    }
}

#[test]
fn a_resampled_click_comes_on_time() {
    // A click at frame 1000 comes out at frame 1000 x to / from, found to a twentieth of a frame by the centre of
    // its energy. (rubato trims half its FFT's output size as the delay; with an odd size, 48 to 44.1 kHz or 16 to
    // 44.1 kHz with other block counts, the sound came half a frame late)
    for (from, to) in [(44100, 48000), (48000, 44100), (16000, 44100), (22050, 48000), (96000, 48000)] {
        let mut frames = vec![[0.0f32; 2]; 4000];
        frames[1000] = [1.0, 1.0];
        let y = to_rate(Sound { rate: from, frames }, to).expect("resampled");
        let at = 1000.0 * f64::from(to) / f64::from(from);
        let (lo, hi) = ((at - 64.0) as usize, (at + 64.0) as usize);
        let (mut sum, mut moment) = (0.0, 0.0);
        for (i, f) in y.iter().enumerate().take(hi).skip(lo) {
            let e = f64::from(f[0]).powi(2);
            sum += e;
            moment += e * i as f64;
        }
        let centre = moment / sum;
        assert!((centre - at).abs() < 0.05, "from {from} to {to}: at {centre:.3}, not {at:.3}");
    }
}
