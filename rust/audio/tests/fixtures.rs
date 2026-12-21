//! The engine against what the Python app's engine does today (tests/fixtures/audio.json, recorded by
//! rust/tools/record_audio_fixtures.py from a copy of python-final, without a sound card): each filter's biquad and
//! the ones left out, the filters run as SciPy runs them, the level-matching gains, the test sounds, and scenarios of
//! steps on one engine with every block's level, every band, gain, fade and marker. Where the sound is the same
//! (the tone, the sweep, and the music and noises made with the fixed numbers), levels agree within 0.0001 dB; the
//! sounds made with random numbers (NumPy's there, others here) are alike in level and spectrum. Same level counts
//! only the filters the card plays (the owner, 2026-12-21): where a version has one it doesn't play (at or above 49 %
//! of the rate), the gains are 1.7.17's for the filters it plays ("gains heard", "scenarios heard").

mod common;

use std::sync::{Arc, Mutex, OnceLock};

use audio::engine::sounds::{self, Fixed};
use audio::engine::{filter, sections};
use audio::{Engine, Frames, Source};
use base::pyjson::Value;
use common::*;
use testkit::checks;

/// Two levels (RMS) the same within 0.0001 dB, or both silence (below 1e-9: -180 dB).
fn same_level(got: f64, want: f64) -> bool {
    (got - want).abs() <= 1.2e-5 * want.abs().max(got.abs()) || (got.abs() < 1e-9 && want.abs() < 1e-9)
}

/// The sounds a scenario plays at this rate: the music and noises from the fixed numbers, as the recorder made them.
fn scenario_sound(name: &str, rate: f64) -> Source {
    match name {
        "tone" => Source::Tone,
        "sweep" => Source::Sweep,
        "music" | "pink" | "white" => Source::File(made(name, rate, true)),
        other => panic!("a sound the recording doesn't have: {other}"),
    }
}

/// What a step measured, here or in the recording.
#[derive(Debug, PartialEq)]
enum Said {
    Blocks(Vec<[f64; 2]>),
    Bands(Vec<Vec<f64>>),
    Faded(bool),
    Marker(Option<f64>),
    Gains(Vec<(String, f64)>),
    Fading(usize),
}

/// The steps on one engine; what each step that measures something gave, in order.
fn run(rate: f64, steps: &[Value]) -> Vec<Said> {
    let mut eng = Engine::new(rate);
    let mut said = Vec::new();
    for step in steps {
        let step = list(step);
        let arg = |i: usize| &step[i];
        let n = |i: usize| arg(i).as_i64().expect("a whole number") as usize;
        match text(&step[0]) {
            "versions" => eng.set_versions(&versions(arg(1))),
            "level_match" => eng.set_level_match(arg(1).as_bool().expect("true or false")),
            "active" => eng.set_active(text(arg(1))),
            "volume_db" => eng.set_volume_db(number(arg(1))),
            "tone_hz" => eng.set_tone_hz(number(arg(1))),
            "source" => eng.set_source(scenario_sound(text(arg(1)), rate)),
            "render" => said.push(Said::Blocks(blocks(&eng.render(n(1)), n(2)))),
            "bands" => {
                let y = eng.render(n(1));
                said.push(Said::Bands(vec![bands(&ear(&y, 0), rate), bands(&ear(&y, 1), rate)]));
            }
            "fade_out" => eng.fade_out(),
            "faded" => said.push(Said::Faded(eng.faded())),
            "stop" => eng.stopped(),
            "marker" => said.push(Said::Marker(eng.marker_hz())),
            "gains" => said.push(Said::Gains(eng.levels().into_iter().map(|l| (l.key, l.db)).collect())),
            "fading" => said.push(Said::Fading(eng.fading())),
            other => panic!("a step this test doesn't know: {other}"),
        }
    }
    said
}

/// What the recording says each measuring step gave, as Said, by the steps' order.
fn recorded(steps: &[Value], said: &[Value]) -> Vec<Said> {
    let measuring = steps
        .iter()
        .map(|s| text(&list(s)[0]))
        .filter(|w| matches!(*w, "render" | "bands" | "faded" | "marker" | "gains" | "fading"));
    measuring
        .zip(said)
        .map(|(what, v)| match what {
            "render" => Said::Blocks(
                list(v)
                    .iter()
                    .map(|b| {
                        let b = numbers(b);
                        [b[0], b[1]]
                    })
                    .collect(),
            ),
            "bands" => Said::Bands(list(v).iter().map(numbers).collect()),
            "faded" => Said::Faded(v.as_bool().expect("true or false")),
            "marker" => Said::Marker(if v.is_null() { None } else { Some(number(v)) }),
            "gains" => Said::Gains(
                list(v)
                    .iter()
                    .map(|g| {
                        let g = list(g);
                        (text(&g[0]).to_owned(), number(&g[1]))
                    })
                    .collect(),
            ),
            _ => Said::Fading(v.as_i64().expect("a count") as usize),
        })
        .collect()
}

/// Where a scenario's answers first differ from the recording (None: the same within the limits).
fn first_difference(got: &[Said], want: &[Said]) -> Option<String> {
    if got.len() != want.len() {
        return Some(format!("{} answers, the recording has {}", got.len(), want.len()));
    }
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let same = match (g, w) {
            (Said::Blocks(a), Said::Blocks(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_level(x[0], y[0]) && same_level(x[1], y[1]))
            }
            (Said::Bands(a), Said::Bands(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|(x, y)| x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_level(*p, *q)))
            }
            (Said::Marker(Some(a)), Said::Marker(Some(b))) => (a - b).abs() <= 1e-9 * b.abs(),
            (Said::Gains(a), Said::Gains(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.0 == y.0 && (x.1 - y.1).abs() <= 1e-9)
            }
            _ => g == w,
        };
        if !same {
            return Some(format!("answer {i}: {g:?}, recorded {w:?}"));
        }
    }
    None
}

#[test]
fn every_scenario_plays_as_1_7_17_s_engine() {
    let mut c = checks();
    for sc in list(part("scenarios")) {
        let name = text(field(sc, "name"));
        let rate = number(field(sc, "rate"));
        let steps = list(field(sc, "steps"));
        let got = run(rate, steps);
        let heard = list(part("scenarios heard")).iter().find(|h| text(field(h, "name")) == name);
        let want = recorded(steps, list(field(heard.unwrap_or(sc), "said")));
        let wrong = first_difference(&got, &want);
        let of = if heard.is_some() { " for the filters the card plays (the owner, 2026-12-21)" } else { "" };
        c.check(
            &format!(
                "audio: {name}: every block's level and band, every gain, fade and marker as 1.7.17's engine gives \
                 them{of} (within 0.0001 dB)"
            ),
            wrong.is_none(),
            &wrong,
        );
    }
}

/// A recorded sound as the engine makes it (with the fixed numbers, or its random ones), made once in this test
/// binary: the scenarios and the sounds' checks share them.
fn made(sound: &str, rate: f64, fixed: bool) -> Arc<Frames> {
    /// The sound's name, its rate's bits, and whether the fixed numbers make it.
    type Key = (String, u64, bool);
    type Once = Arc<OnceLock<Arc<Frames>>>;
    static MADE: Mutex<Vec<(Key, Once)>> = Mutex::new(Vec::new());
    let key: Key = (sound.to_owned(), rate.to_bits(), fixed);
    let once = {
        let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
        match made.iter().find(|(k, _)| *k == key) {
            Some((_, once)) => Arc::clone(once),
            None => {
                let once: Once = Arc::default();
                made.push((key, Arc::clone(&once)));
                once
            }
        }
    };
    Arc::clone(once.get_or_init(|| {
        let mut numbers = Fixed::default();
        Arc::new(match (sound, fixed) {
            ("sweep", _) => sounds::sweep(rate),
            ("music", true) => sounds::music_with(rate, &mut numbers),
            ("music", false) => sounds::music(rate),
            (noise, true) => sounds::noise_with(rate, noise == "pink", &mut numbers),
            (noise, false) => sounds::noise(rate, noise == "pink"),
        })
    }))
}

/// What a stereo sound measures, as the recorder measured Python's.
struct Measured {
    frames: usize,
    peak: [f64; 2],
    rms: [f64; 2],
    blocks: Vec<[f64; 2]>,
    bands: [Vec<f64>; 2],
}

fn measure(y: &Frames, rate: f64) -> Measured {
    let (l, r) = (ear(y, 0), ear(y, 1));
    let peak = |x: &[f64]| x.iter().fold(0f64, |top, v| top.max(v.abs()));
    let left_bands = bands(&l, rate);
    // (the noises and the sweep are the same in both ears: their bands are worked out once)
    let right_bands = if l == r { left_bands.clone() } else { bands(&r, rate) };
    Measured {
        frames: y.len(),
        peak: [peak(&l), peak(&r)],
        rms: [rms(l.iter().copied()), rms(r.iter().copied())],
        blocks: blocks(y, (rate / 10.0) as usize),
        bands: [left_bands, right_bands],
    }
}

fn recorded_blocks(v: &Value) -> Vec<[f64; 2]> {
    list(v)
        .iter()
        .map(|b| {
            let b = numbers(b);
            [b[0], b[1]]
        })
        .collect()
}

#[test]
fn the_sweep_and_the_sounds_of_the_fixed_numbers_are_1_7_17_s() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for rec in list(part("sounds")).iter().filter(|s| field(s, "numbers").as_str() != Some("random")) {
        let (sound, rate) = (text(field(rec, "sound")), number(field(rec, "rate")));
        let y = made(sound, rate, true);
        let m = measure(&y, rate);
        let name = format!("{sound} at {rate}");
        let peak = numbers(field(rec, "peak"));
        let level = numbers(field(rec, "rms"));
        let want_blocks = recorded_blocks(field(rec, "blocks"));
        let want_bands: Vec<Vec<f64>> = list(field(rec, "bands")).iter().map(numbers).collect();
        let samples_off: Vec<String> = list(field(rec, "at"))
            .iter()
            .filter_map(|a| {
                let a = list(a);
                let i = a[0].as_i64().expect("a frame") as usize;
                let got = y.get(i).map(|f| [f64::from(f[0]), f64::from(f[1])]);
                let want = [number(&a[1]), number(&a[2])];
                (got.is_none_or(|g| (g[0] - want[0]).abs() > 1e-6 || (g[1] - want[1]).abs() > 1e-6))
                    .then(|| format!("frame {i}: {got:?}, recorded {want:?}"))
            })
            .collect();
        let ok = m.frames == field(rec, "frames").as_i64().expect("frames") as usize
            && (0..2).all(|e| same_level(m.peak[e], peak[e]) && same_level(m.rms[e], level[e]))
            && m.blocks.len() == want_blocks.len()
            && m.blocks.iter().zip(&want_blocks).all(|(a, b)| same_level(a[0], b[0]) && same_level(a[1], b[1]))
            && (0..2).all(|e| m.bands[e].iter().zip(&want_bands[e]).all(|(a, b)| same_level(*a, *b)))
            && samples_off.is_empty();
        if !ok {
            wrong.push(format!(
                "{name}: frames {} (recorded {}), peak {:?} ({peak:?}), rms {:?} ({level:?}), worst block {:.6} dB, \
                 worst band {:.6} dB, samples {samples_off:?}",
                m.frames,
                field(rec, "frames").as_i64().unwrap_or(-1),
                m.peak,
                m.rms,
                worst_db(
                    &m.blocks.iter().flatten().copied().collect::<Vec<_>>(),
                    &want_blocks.iter().flatten().copied().collect::<Vec<_>>(),
                    1e-9
                ),
                (0..2).map(|e| worst_db(&m.bands[e], &want_bands[e], 1e-9)).fold(0.0, f64::max),
            ));
        }
    }
    c.check(
        "audio: the sweep, and the music loop and the noises made with the fixed numbers, are 1.7.17's: their length, \
         peak, level, each 0.1 s block's level and each third-octave band within 0.0001 dB, and their samples",
        wrong.is_empty(),
        &wrong,
    );
}

/// How far two different random noises' levels in a band can be apart and still be the same noise: four standard
/// deviations of the difference of two power estimates, each over the band filter's noise bandwidth (π/2 × fc / Q)
/// for `seconds` (a relative spread of 1 / √(bandwidth × seconds)); at least 0.25 dB. About 2.9 dB at 25 Hz, 0.46 dB
/// at 1 kHz, 0.25 dB from 6 kHz up, for 8 s of noise.
fn noise_band_limit(fc: f64, q: f64, seconds: f64) -> f64 {
    let bandwidth = std::f64::consts::FRAC_PI_2 * fc / q;
    let spread_db = 10.0 * std::f64::consts::LOG10_E * std::f64::consts::SQRT_2 / (bandwidth * seconds).sqrt();
    (4.0 * spread_db).max(0.25)
}

#[test]
fn the_sounds_of_random_numbers_are_alike_in_level_and_spectrum() {
    let mut c = checks();
    let (centres, q) = band_centres();
    let mut noises = Vec::new();
    let mut music = Vec::new();
    for rec in list(part("sounds")).iter().filter(|s| field(s, "numbers").as_str() == Some("random")) {
        let (sound, rate) = (text(field(rec, "sound")), number(field(rec, "rate")));
        let m = measure(&made(sound, rate, false), rate);
        let level = numbers(field(rec, "rms"));
        let want_blocks = recorded_blocks(field(rec, "blocks"));
        let want_bands: Vec<Vec<f64>> = list(field(rec, "bands")).iter().map(numbers).collect();
        let flat = |b: &[[f64; 2]]| b.iter().flatten().copied().collect::<Vec<_>>();
        let level_db = (0..2).map(|e| worst_db(&[m.rms[e]], &[level[e]], 1e-9)).fold(0.0, f64::max);
        let band_db: Vec<f64> = (0..centres.len())
            .map(|i| (0..2).map(|e| worst_db(&[m.bands[e][i]], &[want_bands[e][i]], 1e-9)).fold(0.0, f64::max))
            .collect();
        let frames_ok = m.frames == field(rec, "frames").as_i64().expect("frames") as usize;
        if sound == "music" {
            let blocks_db = worst_db(&flat(&m.blocks), &flat(&want_blocks), 1e-9);
            let peak_ok = m.peak.iter().fold(0f64, |a, &b| a.max(b)) == 0.5;
            let ok = frames_ok && peak_ok && level_db <= 0.25 && blocks_db <= 0.5 && band_db.iter().all(|d| *d <= 1.0);
            music.push((rate, ok, level_db, blocks_db, band_db.iter().fold(0f64, |a, &b| a.max(b))));
        } else {
            let seconds = m.frames as f64 / rate;
            let over: Vec<(f64, f64)> = centres
                .iter()
                .zip(&band_db)
                .filter(|(fc, d)| **d > noise_band_limit(**fc, q, seconds))
                .map(|(fc, d)| (*fc, *d))
                .collect();
            let same_ears = m.bands[0] == m.bands[1];
            noises.push((sound, frames_ok && same_ears && level_db <= 0.01 && over.is_empty(), level_db, over));
        }
    }
    c.check(
        "audio: Pink noise and White noise made with random numbers are 1.7.17's in level (-20 dBFS RMS, within 0.01 \
         dB) and alike in spectrum: each third-octave band as near as two random noises can be (four times the spread \
         of their difference), the same in both ears",
        noises.len() == 2 && noises.iter().all(|n| n.1),
        &noises,
    );
    c.check(
        "audio: the music loop made with random numbers is alike: its length and peak (0.5) the same, its level within \
         0.25 dB, each 0.1 s block's level within 0.5 dB, each third-octave band within 1 dB (only its hiss is random)",
        music.len() == 2 && music.iter().all(|m| m.1),
        &music,
    );
}

#[test]
fn each_filter_s_biquad_is_1_7_17_s() {
    let mut c = checks();
    let wrong: Vec<String> = list(part("sections"))
        .iter()
        .filter_map(|case| {
            let rate = number(field(case, "rate"));
            let got: Vec<[f64; 6]> = sections(&filters(field(case, "filters")), rate)
                .iter()
                .map(|s| [s.b0, s.b1, s.b2, 1.0, s.a1, s.a2])
                .collect();
            let want: Vec<Vec<f64>> = list(field(case, "sos")).iter().map(numbers).collect();
            let same = got.len() == want.len()
                && got.iter().zip(&want).all(|(g, w)| g.iter().zip(w).all(|(a, b)| (a - b).abs() <= 1e-12));
            (!same).then(|| format!("{rate}: {got:?}, recorded {want:?}"))
        })
        .collect();
    c.check(
        "audio: each filter's biquad at the sound card's rate is 1.7.17's, and so are the filters left out (switched \
         off, no frequency or Q, at or above 49 % of the rate); a filter of 0 dB stays (sos_of at 48 and 44.1 kHz)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn the_filters_run_as_scipy_runs_them() {
    let mut c = checks();
    let close = |got: &[f64], want: &[f64], limit: f64| {
        got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() <= limit)
    };
    let runs: Vec<bool> = list(part("sosfilt"))
        .iter()
        .map(|r| {
            let s = sections(&filters(field(r, "filters")), number(field(r, "rate")));
            close(&filter(&s, &numbers(field(r, "x"))), &numbers(field(r, "y")), 1e-12)
        })
        .collect();
    let butter: Vec<bool> = list(part("butter"))
        .iter()
        .map(|b| {
            let s = sounds::butterworth_section(
                number(field(b, "fc")),
                number(field(b, "rate")),
                field(b, "high").as_bool().expect("true or false"),
            );
            let want = numbers(field(b, "sos"));
            close(&[s[0], s[1], s[2], 1.0, s[3], s[4]], &want, 1e-12)
        })
        .collect();
    let pink = part("pink filter");
    let pink_ok = close(
        &sounds::lfilter(&numbers(field(pink, "b")), &numbers(field(pink, "a")), &numbers(field(pink, "x"))),
        &numbers(field(pink, "y")),
        1e-15,
    );
    let band = part("band filter");
    let (_, q) = band_centres();
    let x = numbers(field(band, "x"));
    let band_ok = list(field(band, "y")).iter().all(|pair| {
        let pair = list(pair);
        let (b, a) = band_filter(number(&pair[0]), number(field(band, "rate")), q);
        close(&lfilter2(b, a, &x), &numbers(&pair[1]), 1e-15)
    });
    c.check(
        "audio: the versions' filters run as SciPy's sosfilt runs them, the music's Butterworth filters are SciPy's, \
         and the pink-noise and band filters run as its lfilter runs them",
        runs.iter().all(|r| *r) && butter.iter().all(|b| *b) && pink_ok && band_ok,
        &(runs, butter, pink_ok, band_ok),
    );
}

/// Whether a version of the case has a filter the card doesn't play: at or above 49 % of its rate.
fn unheard(case: &Value) -> bool {
    let rate = number(field(case, "rate"));
    versions(field(case, "versions")).iter().any(|v| v.filters.iter().any(|f| f.enabled && f.freq >= rate * 0.49))
}

#[test]
fn the_level_matching_gains_are_1_7_17_s() {
    let mut c = checks();
    let wrong: Vec<String> = list(part("gains heard"))
        .iter()
        .filter_map(|case| {
            let mut eng = Engine::new(number(field(case, "rate")));
            eng.set_level_match(field(case, "level_match").as_bool().expect("true or false"));
            eng.set_versions(&versions(field(case, "versions")));
            let got: Vec<(String, f64)> = eng.levels().into_iter().map(|l| (l.key, l.db)).collect();
            let want: Vec<(String, f64)> = list(field(case, "gains"))
                .iter()
                .map(|g| {
                    let g = list(g);
                    (text(&g[0]).to_owned(), number(&g[1]))
                })
                .collect();
            let same =
                got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() <= 1e-9);
            (!same).then(|| format!("{got:?}, recorded {want:?}"))
        })
        .collect();
    c.check(
        "audio: each version's level (the gain it plays at) is 1.7.17's, with Same level on and off, at 48 and 44.1 \
         kHz, of the filters the card plays (the owner, 2026-12-21)",
        wrong.is_empty(),
        &wrong,
    );
    // (the recordings of all the filters and of those heard differ where a filter isn't heard, and only there)
    let differ: Vec<(bool, bool)> = list(part("gains"))
        .iter()
        .zip(list(part("gains heard")))
        .map(|(all, heard)| (field(all, "gains") != field(heard, "gains"), unheard(all)))
        .collect();
    c.check(
        "audio: 1.7.17 counted a filter the card doesn't play in each version's level; only such a version's level \
         differs from 1.7.17's",
        differ.len() == list(part("gains")).len() && differ.iter().all(|(d, u)| d == u) && differ.iter().any(|d| d.0),
        &differ,
    );
}
