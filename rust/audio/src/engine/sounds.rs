//! Listen's test sounds, made by the app at the sound card's rate (no audio files), as ui\audio.py made them:
//! "Music (short loop)", "Pink noise", "White noise" and "Sweep 20 Hz-20 kHz". Each is a whole loop of stereo frames,
//! the same every time: its random parts come from fixed seeds. They are made anew (the plan's answer to I2 q9): the
//! noises and the music's hiss take random numbers of the kind NumPy gave, from a generator of their own, so they are
//! checked against 1.7.17's by level and spectrum (TS-D16). With `Fixed` numbers in place of the random ones, each
//! sound is 1.7.17's sample for sample (the recorder gives Python the same numbers).

use std::f64::consts::{PI, SQRT_2};

use super::{Frames, tone};

/// Where the random numbers of a sound come from: each one even between -1 and 1 (NumPy's uniform(-1, 1)).
pub trait Numbers {
    fn uniform(&mut self) -> f64;
}

/// Random numbers from a seed (xoshiro256**, seeded by SplitMix64): the same seed, the same numbers.
pub struct Random {
    s: [u64; 4],
}

impl Random {
    pub fn new(seed: u64) -> Random {
        let mut x = seed;
        let mut next = || {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        Random { s: [next(), next(), next(), next()] }
    }

    fn next_u64(&mut self) -> u64 {
        let s = &mut self.s;
        let out = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        out
    }
}

impl Numbers for Random {
    fn uniform(&mut self) -> f64 {
        // (53 random bits: a number from 0 to 1 in steps of 2^-53, as NumPy makes its own)
        -1.0 + 2.0 * ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64)
    }
}

/// Numbers in a fixed order instead of random ones: the j-th is -1 + 2 × (the fraction of j × 0.618…). The recorder
/// gives the Python app the same numbers, so a sound made with them can be checked against it sample for sample.
#[derive(Default)]
pub struct Fixed {
    j: u64,
}

/// The fixed numbers' step (the golden ratio's fraction).
pub const FIXED_STEP: f64 = 0.618_033_988_749_894_9;

impl Numbers for Fixed {
    fn uniform(&mut self) -> f64 {
        let u = (self.j as f64 * FIXED_STEP) % 1.0;
        self.j += 1;
        -1.0 + 2.0 * u
    }
}

/// The seeds of 1.7.17's sounds (fixed: the same sound every time).
const NOISE_SEED: u64 = 1;
const MUSIC_SEED: u64 = 2;

/// "Pink noise" or "White noise": 8 s, the same in both ears, pink by a -3 dB per octave filter, at -20 dBFS RMS.
pub fn noise(rate: f64, pink: bool) -> Frames {
    noise_with(rate, pink, &mut Random::new(NOISE_SEED))
}

/// The noise made with these numbers.
pub fn noise_with(rate: f64, pink: bool, numbers: &mut dyn Numbers) -> Frames {
    let mut w: Vec<f64> = (0..(rate * 8.0) as usize).map(|_| numbers.uniform()).collect();
    if pink {
        // (a standard pink-noise filter: -3 dB per octave)
        let b = [0.049922035, -0.095993537, 0.050612699, -0.004408786];
        let a = [1.0, -2.494956002, 2.017265875, -0.522189400];
        w = lfilter(&b, &a, &w);
    }
    let mean = w.iter().map(|v| v * v).sum::<f64>() / w.len().max(1) as f64;
    let scale = 0.1 / mean.sqrt(); // (-20 dBFS RMS)
    w.iter().map(|v| (v * scale) as f32).map(|v| [v, v]).collect()
}

/// The sweep's length, its silence after, and its ends (the upper one lower on a card that can't play it: sweep_to).
pub const SWEEP_SECONDS: f64 = 10.0;
pub const SWEEP_GAP: f64 = 1.0;
pub const SWEEP_FROM: f64 = 20.0;
pub const SWEEP_TO: f64 = 20000.0;

/// Where the sweep ends on a card of this rate: 20 kHz, or the card's top when that is lower (the tone's rule). Above
/// half the rate a card plays another, lower frequency: 1.7.17's sweep came back down there while its marker went on
/// up.
fn sweep_to(rate: f64) -> f64 {
    tone::range(SWEEP_FROM, SWEEP_TO, rate).1
}

/// "Sweep 20 Hz-20 kHz": exponential over 10 s (also to a lower top), amplitude 0.2, with 20 ms fades at its ends,
/// then 1 s of silence.
pub fn sweep(rate: f64) -> Frames {
    let (t_all, l) = (SWEEP_SECONDS, (sweep_to(rate) / SWEEP_FROM).ln());
    let n = (rate * t_all) as usize;
    let mut out: Frames = (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            let phase = 2.0 * PI * SWEEP_FROM * t_all / l * ((t / t_all * l).exp() - 1.0);
            let fade = 1f64.min((t / 0.02).min((t_all - t) / 0.02));
            let v = (0.2 * fade * phase.sin()) as f32;
            [v, v]
        })
        .collect();
    out.resize(n + (rate * SWEEP_GAP) as usize, [0.0, 0.0]);
    out
}

/// Where the sweep is after this many frames since it started, in Hz; None in its silence.
pub fn sweep_hz(frames: u64, rate: f64) -> Option<f64> {
    let t = (frames as f64 / rate) % (SWEEP_SECONDS + SWEEP_GAP);
    (t < SWEEP_SECONDS).then(|| SWEEP_FROM * (sweep_to(rate) / SWEEP_FROM).powf(t / SWEEP_SECONDS))
}

/// "Music (short loop)": four bars at 100 bpm (about 9.6 s), chords Am F C G, kick, snare, hi-hats, saw bass, pad and
/// a bell melody, panned in stereo, peak 0.5.
pub fn music(rate: f64) -> Frames {
    music_with(rate, &mut Random::new(MUSIC_SEED))
}

/// The music made with these numbers (its hiss: the snare's and the hi-hats').
pub fn music_with(rate: f64, numbers: &mut dyn Numbers) -> Frames {
    let mut m = Mix::new(rate);
    let (beat, chords, bell) = (BEAT, CHORDS, BELL);
    let bar = 4.0 * beat;
    for (k, ch) in chords.iter().enumerate() {
        let t0 = k as f64 * bar;
        let kicks: &[f64] = if k % 2 == 1 { &[0.0, 2.0, 2.5] } else { &[0.0, 2.0] };
        for b in kicks {
            let kick = m.tone(150.0, 0.42, 0.9, Wave::Sine, 0.002, None, Some(42.0));
            m.put(&kick, t0 + b * beat, 0.0);
        }
        for b in [1.0, 3.0] {
            let snare =
                mix(&m.hiss(numbers, 0.22, 1400.0, 0.45), &m.tone(190.0, 0.12, 0.3, Wave::Triangle, 0.004, None, None));
            m.put(&snare, t0 + b * beat, 0.0);
        }
        for e in 0..8 {
            let hat = m.hiss(numbers, if e == 7 { 0.28 } else { 0.05 }, 8000.0, if e % 2 == 1 { 0.12 } else { 0.18 });
            m.put(&hat, t0 + e as f64 * beat / 2.0, 0.35);
            let note = ch[0] - 24 + if e == 6 { 12 } else { 0 };
            let bass = m.tone(midi(note), beat / 2.0 * 0.9, 0.32, Wave::Saw, 0.004, Some(520.0), None);
            m.put(&bass, t0 + e as f64 * beat / 2.0, 0.0);
        }
        for (i, &note) in ch.iter().enumerate() {
            for cents in [-7.0, 7.0] {
                let f = midi(note) * 2f64.powf(cents / 1200.0);
                let pad = m.tone(f, bar * 0.98, 0.035, Wave::Saw, 0.35, Some(1900.0), None);
                m.put(&pad, t0, (i as f64 - 1.0) * 0.5);
            }
        }
        for (i, &note) in bell[k].iter().enumerate() {
            let t = t0 + i as f64 * beat;
            let f = midi(note + 12);
            let ding = mix(
                &m.tone(f, 0.9, 0.09, Wave::Sine, 0.002, None, None),
                &m.tone(f * 3.01, 0.35, 0.02, Wave::Sine, 0.002, None, None),
            );
            m.put(&ding, t, -0.3);
            let echo = m.tone(midi(chords[k][i % 3] + 24), 0.5, 0.05, Wave::Sine, 0.002, None, None);
            m.put(&echo, t + beat / 2.0, 0.3);
        }
    }
    let peak = m.out.iter().flatten().fold(0f64, |top, v| top.max(v.abs()));
    let scale = 0.5 / peak;
    m.out.iter().map(|[l, r]| [(l * scale) as f32, (r * scale) as f32]).collect()
}

/// A beat at 100 bpm, in seconds.
const BEAT: f64 = 60.0 / 100.0;
/// The bars' chords (MIDI notes): Am, F, C, G.
const CHORDS: [[i32; 3]; 4] = [[57, 60, 64], [53, 57, 60], [48, 52, 55], [55, 59, 62]];
/// The bell melody, one note a beat.
const BELL: [[i32; 4]; 4] = [[76, 72, 69, 72], [77, 72, 69, 72], [79, 76, 72, 76], [74, 71, 67, 71]];

/// The pan's gain at the centre: 1.7.17's own number, not quite √2 (kept for the same samples; the loop's peak is
/// set to 0.5 afterwards, so it changes nothing heard).
#[allow(clippy::approx_constant)]
const PAN_GAIN: f64 = 1.4142;

fn midi(note: i32) -> f64 {
    440.0 * 2f64.powf(f64::from(note - 69) / 12.0)
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Saw,
    Triangle,
}

/// The music being made: its frames, in f64 until the end.
struct Mix {
    rate: f64,
    out: Vec<[f64; 2]>,
}

impl Mix {
    fn new(rate: f64) -> Mix {
        let n = (rate * 4.0 * (4.0 * BEAT)).ceil() as usize;
        Mix { rate, out: vec![[0.0; 2]; n] }
    }

    /// The part added at time t, panned (-1 left, 1 right).
    fn put(&mut self, x: &[f64], t: f64, pan: f64) {
        let i = (t * self.rate) as usize;
        let (left, right) = (((1.0 - pan) / 2.0).sqrt(), ((1.0 + pan) / 2.0).sqrt());
        for (o, v) in self.out.iter_mut().skip(i).zip(x) {
            o[0] += v * left * PAN_GAIN;
            o[1] += v * right * PAN_GAIN;
        }
    }

    /// The times of a part this long, in seconds from its start.
    fn times(&self, length: f64) -> impl Iterator<Item = f64> + use<> {
        let rate = self.rate;
        (0..(length * rate) as usize).map(move |i| i as f64 / rate)
    }

    /// An envelope: up in a straight line over `attack`, then down exponentially to the part's end.
    fn envelope(&self, length: f64, vol: f64, attack: f64) -> Vec<f64> {
        self.times(length)
            .map(|k| {
                let v = if k < attack {
                    k / attack.max(1e-4)
                } else {
                    (-(k - attack) / (length - attack).max(1e-3) * 9.2).exp()
                };
                vol * v
            })
            .collect()
    }

    /// A note: a sine, saw or triangle wave (its frequency gliding to f_end over 0.13 s when given), low-passed when
    /// asked, in its envelope.
    #[allow(clippy::too_many_arguments)]
    fn tone(
        &self,
        f: f64,
        length: f64,
        vol: f64,
        wave: Wave,
        attack: f64,
        low_pass: Option<f64>,
        f_end: Option<f64>,
    ) -> Vec<f64> {
        let mut sum = 0.0;
        let mut w: Vec<f64> = self
            .times(length)
            .map(|k| {
                sum += match f_end {
                    Some(end) => f * (end / f).powf((k / 0.13).min(1.0)),
                    None => f,
                };
                let phase = 2.0 * PI * sum / self.rate;
                let turn = (phase / (2.0 * PI)) % 1.0;
                match wave {
                    Wave::Sine => phase.sin(),
                    Wave::Saw => 2.0 * turn - 1.0,
                    Wave::Triangle => 2.0 * (2.0 * turn - 1.0).abs() - 1.0,
                }
            })
            .collect();
        if let Some(lp) = low_pass {
            butterworth(&mut w, lp.min(self.rate * 0.45), self.rate, false);
        }
        let env = self.envelope(length, vol, attack);
        w.iter().zip(env).map(|(a, b)| a * b).collect()
    }

    /// Noise, high-passed, in a quick envelope (the snare's and the hi-hats').
    fn hiss(&self, numbers: &mut dyn Numbers, length: f64, high_pass: f64, vol: f64) -> Vec<f64> {
        let mut w: Vec<f64> = self.times(length).map(|_| numbers.uniform()).collect();
        butterworth(&mut w, high_pass.min(self.rate * 0.45), self.rate, true);
        let env = self.envelope(length, vol, 0.001);
        w.iter().zip(env).map(|(a, b)| a * b).collect()
    }
}

/// Two parts added, the shorter one as if silent after its end.
fn mix(a: &[f64], b: &[f64]) -> Vec<f64> {
    (0..a.len().max(b.len())).map(|i| a.get(i).unwrap_or(&0.0) + b.get(i).unwrap_or(&0.0)).collect()
}

/// A second-order Butterworth low-pass or high-pass at fc (SciPy's butter(2, fc, fs=rate): the bilinear transform with
/// its frequency warped), run from silence as sosfilt runs it.
fn butterworth(x: &mut [f64], fc: f64, rate: f64, high: bool) {
    let s = butterworth_section(fc, rate, high);
    let (mut z0, mut z1) = (0.0, 0.0);
    for v in x.iter_mut() {
        let y = s[0] * *v + z0;
        z0 = s[1] * *v - s[3] * y + z1;
        z1 = s[2] * *v - s[4] * y;
        *v = y;
    }
}

/// The Butterworth section's [b0, b1, b2, a1, a2].
pub fn butterworth_section(fc: f64, rate: f64, high: bool) -> [f64; 5] {
    let k = (PI * fc / rate).tan();
    let norm = 1.0 / (1.0 + SQRT_2 * k + k * k);
    let (a1, a2) = (2.0 * (k * k - 1.0) * norm, (1.0 - SQRT_2 * k + k * k) * norm);
    if high { [norm, -2.0 * norm, norm, a1, a2] } else { [k * k * norm, 2.0 * k * k * norm, k * k * norm, a1, a2] }
}

/// SciPy's lfilter (direct form II transposed, its order of operations kept), from silence; a[0] is 1.
pub fn lfilter(b: &[f64], a: &[f64], x: &[f64]) -> Vec<f64> {
    let n = b.len().max(a.len());
    let coef = |c: &[f64], i: usize| c.get(i).copied().unwrap_or(0.0);
    let mut z = vec![0.0; n.saturating_sub(1)];
    x.iter()
        .map(|&v| {
            let y = z.first().copied().unwrap_or(0.0) + coef(b, 0) * v;
            for i in 1..n {
                let next = z.get(i).copied().unwrap_or(0.0);
                z[i - 1] = next + v * coef(b, i) - y * coef(a, i);
            }
            y
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers() {
        let (mut a, mut b, mut c) = (Random::new(5), Random::new(5), Random::new(6));
        let take = |r: &mut Random| (0..8).map(|_| r.uniform()).collect::<Vec<_>>();
        let (x, y, z) = (take(&mut a), take(&mut b), take(&mut c));
        assert_eq!(x, y);
        assert_ne!(x, z);
        assert!(x.iter().all(|v| (-1.0..1.0).contains(v)));
    }

    #[test]
    fn the_random_numbers_are_even_and_unrelated() {
        // (a million numbers even between -1 and 1: mean 0 and variance 1/3, give or take 3.5 and 6.7 standard
        // deviations of their estimates; each next one unrelated to the one before, within 3)
        let mut r = Random::new(1);
        let x: Vec<f64> = (0..1_000_000).map(|_| r.uniform()).collect();
        let n = x.len() as f64;
        let mean = x.iter().sum::<f64>() / n;
        let var = x.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n;
        let lag = x.windows(2).map(|w| (w[0] - mean) * (w[1] - mean)).sum::<f64>() / (n - 1.0) / var;
        assert!(x.iter().all(|v| (-1.0..1.0).contains(v)));
        assert!(mean.abs() < 0.002 && (var - 1.0 / 3.0).abs() < 0.002 && lag.abs() < 0.003, "{mean} {var} {lag}");
    }

    #[test]
    fn lfilter_with_one_coefficient_scales() {
        assert_eq!(lfilter(&[0.5], &[1.0], &[1.0, 2.0]), [0.5, 1.0]);
    }
}
