//! The test files read here and by 1.7.17's ui\audio.read_file (python\read_file.json, record_files.py): T8's rule,
//! Rust's samples within 0.1 dB in level and alike in spectrum, case by case, at the two usual card rates and at the
//! file's own rate.
//!
//! The kinds of check, by how 1.7.17's result was made:
//! - a lossless file at the card's rate or its own: the same samples, bit for bit;
//! - an MP3, Vorbis or Opus file at the card's rate: 1.7.17's decoder (libmpg123, libvorbis, libopus) within
//!   0.01 dB in every 50 ms block and every band;
//! - a resampled file: T8. The level of each ear within 0.1 dB; each 50 ms block within 0.25 dB (blocks within 30 dB
//!   of the loudest: a quieter block is mostly the two resamplers' ringing before a drum hit); each third-octave band
//!   up to 35 % of the lower rate within 0.25 dB; above that ("the top"), within -0.25 to +2 dB: 1.7.17's
//!   resample_poly rolled the top off (-0.8 dB at 20 kHz from 44.1 kHz), rubato keeps it;
//! - an IMA or MS ADPCM WAV: T8's level and bands only. symphonia's ADPCM decoders round otherwise than
//!   libsndfile's (a multiplication for IMA's shifts, a division for MS's shift), so a 50 ms block may differ by up to
//!   1.6 dB.

mod common;

use std::collections::HashMap;
use std::sync::OnceLock;

use common::*;
use s3_audio::files::{self, Frames, OpusEngine, OpusRate, OpusWay, Sound};
use serde_json::Value;

/// At most 256 MB for these checks: a damaged file that asks for more fails its check here instead of taking this
/// PC's memory.
#[global_allocator]
static MEMORY: capped::Capped = capped::Capped;

/// 1.7.17's subtypes whose samples a reader can give exactly.
const LOSSLESS: [&str; 9] = ["PCM_16", "PCM_24", "PCM_32", "FLOAT", "DOUBLE", "PCM_U8", "PCM_S8", "ULAW", "ALAW"];
const ADPCM: [&str; 2] = ["IMA_ADPCM", "MS_ADPCM"];
/// The files of more than 2 channels in Ogg's order, where 1.7.17 took the front left and the centre.
const OGG_MULTICHANNEL: [&str; 2] = ["ogg-vorbis-48000-6.ogg", "opus-48000-6.opus"];

/// Kinds symphonia 0.6.1 refuses as they are, read here as 1.7.17 reads them (DECISION.md): A-law and µ-law in
/// WAVEX, RF64 and CAF (their width mended, and WAVEX's µ-law sub-format); RIFX, big-endian WAV, in each kind
/// libsndfile writes and symphonia decodes; AIFF-C of little-endian 24 and 32-bit samples ('42n1', 'sowt'); an MP3
/// inside a WAV file.
const MENDED: [&str; 20] = [
    "wavex-alaw-8000-1.wav",
    "wavex-ulaw-8000-1.wav",
    "rf64-alaw-8000-1.wav",
    "rf64-ulaw-8000-1.wav",
    "caf-alaw-8000-1.caf",
    "caf-ulaw-8000-1.caf",
    "rifx-pcm16-8000-2.wav",
    "rifx-pcm24-8000-1.wav",
    "rifx-pcm32-8000-1.wav",
    "rifx-u8-8000-1.wav",
    "rifx-float-8000-1.wav",
    "rifx-double-8000-1.wav",
    "rifx-alaw-8000-1.wav",
    "rifx-ulaw-8000-1.wav",
    "rifx-imaadpcm-8000-1.wav",
    "rifx-msadpcm-8000-1.wav",
    "aifc-42n1-8000-1.aiff",
    "aifc-sowt24-8000-1.aiff",
    "aifc-sowt32-8000-1.aiff",
    "wav-mp3-22050-1.wav",
];

/// Kinds 1.7.17 read that this reading leaves out (DECISION.md, "Kinds that can't be kept").
const LEFT_OUT: [&str; 15] = [
    "wav-gsm610-8000-1.wav",
    "ogg-vorbis-48000-6.ogg",
    "au-pcm16-8000-1.au",
    "w64-pcm16-8000-1.w64",
    "wav-g721-8000-1.wav",
    "wav-nms16-8000-1.wav",
    "wav-nms24-8000-1.wav",
    "wav-nms32-8000-1.wav",
    "aifc-gsm610-8000-1.aiff",
    "aifc-ima4-8000-1.aiff",
    "caf-alac16-8000-1.caf",
    "caf-s8-8000-1.caf",
    "wav-pcm16-8000-27.wav",
    "wavex-pcm16-8000-19.wav",
    "caf-pcm16-8000-27.caf",
];

/// (name, rate) → the frames read here and their measures, or the words of the refusal.
type Readings = HashMap<(String, u32), Result<(Frames, Measures), String>>;

/// The rates the record holds a file's reading at: the card rates, and the file's own rate when it is neither.
fn rates_of(name: &str) -> Vec<u32> {
    case(name)["read_file"].as_object().expect("readings").keys().map(|r| r.parse().expect("a rate")).collect()
}

/// Each file read here once and resampled to each rate the record holds it at.
fn readings() -> &'static Readings {
    static READINGS: OnceLock<Readings> = OnceLock::new();
    READINGS.get_or_init(|| {
        let names: Vec<&String> = cases().keys().collect();
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
        std::thread::scope(|s| {
            let parts: Vec<_> = names
                .chunks(names.len().div_ceil(threads))
                .map(|part| {
                    s.spawn(move || {
                        let mut out = Vec::new();
                        for &name in part {
                            let sound = files::decode(&file(name));
                            for rate in rates_of(name) {
                                let got = sound.clone().and_then(|s| files::to_rate(&s, rate)).map(|f| {
                                    let m = Measures::of(&f, rate);
                                    (f, m)
                                });
                                out.push(((name.clone(), rate), got));
                            }
                        }
                        out
                    })
                })
                .collect();
            parts.into_iter().flat_map(|p| p.join().expect("a reading thread")).collect()
        })
    })
}

fn reading(name: &str, rate: u32) -> &'static Result<(Frames, Measures), String> {
    &readings()[&(name.to_owned(), rate)]
}

fn info(name: &str) -> &'static Value {
    &case(name)["info"]
}

fn python(name: &str, rate: u32) -> &'static Value {
    &case(name)["read_file"][rate.to_string()]
}

/// The cases 1.7.17 and this reading both read as the front left and right (not the Ogg files of more channels).
fn both_read() -> Vec<(&'static str, u32)> {
    let mut out = Vec::new();
    for (name, rec) in cases() {
        for rate in card_rates() {
            let read_there = rec["read_file"][rate.to_string()].get("error").is_none();
            if reading(name, rate).is_ok() && read_there && !OGG_MULTICHANNEL.contains(&name.as_str()) {
                out.push((name.as_str(), rate));
            }
        }
    }
    out
}

fn same_rate(name: &str, rate: u32) -> bool {
    info(name)["rate"].as_u64() == Some(u64::from(rate))
}

/// The largest difference of the 50 ms blocks' levels, in dB, over the blocks within `range` dB of the loudest one
/// (and above -60 dBFS).
fn worst_block(mine: &Measures, want: &Measures, range: f64) -> f64 {
    let loudest = want.blocks.iter().flat_map(|b| b.iter().copied()).fold(0.0, f64::max);
    let floor = (loudest * 10f64.powf(-range / 20.0)).max(1e-3);
    (0..2)
        .map(|k| {
            let g: Vec<f64> = mine.blocks.iter().map(|b| b[k]).collect();
            let w: Vec<f64> = want.blocks.iter().map(|b| b[k]).collect();
            if g.len() != w.len() {
                return f64::INFINITY;
            }
            g.iter()
                .zip(&w)
                .filter(|&(_, &w)| w > floor)
                .map(|(&g, &w)| (20.0 * (g.max(1e-12) / w).log10()).abs())
                .fold(0.0, f64::max)
        })
        .fold(0.0, f64::max)
}

/// The bands up to 35 % of the lower of the file's and the card's rates: how many there are.
fn low_bands(name: &str, rate: u32) -> usize {
    let file_rate = info(name)["rate"].as_f64().expect("the file's rate");
    let lower = file_rate.min(f64::from(rate));
    band_centres().0.iter().take_while(|&&c| c <= 0.35 * lower).count()
}

/// (this reading's band level minus 1.7.17's, in dB) for each band from `from` on, both ears, where either is above
/// -80 dBFS.
fn band_differences(mine: &Measures, want: &Measures, from: usize, to: usize) -> Vec<f64> {
    let mut out = Vec::new();
    for k in 0..2 {
        let (g, w) = (&mine.bands[k], &want.bands[k]);
        assert_eq!(g.len(), w.len(), "the same bands");
        for i in from..to.min(g.len()) {
            if g[i] > 1e-4 || w[i] > 1e-4 {
                out.push(20.0 * (g[i].max(1e-4) / w[i].max(1e-4)).log10());
            }
        }
    }
    out
}

#[test]
fn the_test_files_are_the_recorded_ones_and_hold_under_2_mb() {
    let mut total = 0;
    for (name, rec) in cases() {
        let bytes = std::fs::read(file(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(u64::from(file_crc32(&bytes)), rec["file_crc32"].as_u64().unwrap(), "{name} is the recorded file");
        total += bytes.len();
    }
    assert_eq!(cases().len(), 78);
    assert!(total < 2_000_000, "{total} bytes");
}

#[test]
fn lossless_files_at_the_cards_rate_are_1_7_17s_samples_bit_for_bit() {
    let mut checked = 0;
    for (name, rate) in both_read() {
        let subtype = info(name)["subtype"].as_str().unwrap_or("");
        if !LOSSLESS.contains(&subtype) || !same_rate(name, rate) {
            continue;
        }
        let (frames, mine) = reading(name, rate).as_ref().unwrap();
        let want = Measures::recorded(python(name, rate));
        assert_eq!(frames.len(), want.frames, "{name} at {rate}: frames");
        assert_eq!(mine.crc32, want.crc32, "{name} at {rate}: the samples");
        checked += 1;
    }
    // (WAV 16, 24 and 32 bits and float, FLAC 16 bits in 2 and 6 channels, AIFF 16 and 24 bits, the empty WAV)
    assert_eq!(checked, 9);
}

#[test]
fn mp3_vorbis_and_opus_at_the_cards_rate_match_1_7_17s_decoders_within_0_01_db() {
    let mut checked = Vec::new();
    for (name, rate) in both_read() {
        let format = info(name)["subtype"].as_str().unwrap_or("");
        if !["MPEG_LAYER_III", "VORBIS", "OPUS"].contains(&format) || !same_rate(name, rate) {
            continue;
        }
        let (_, mine) = reading(name, rate).as_ref().unwrap();
        let want = Measures::recorded(python(name, rate));
        assert_eq!(mine.frames, want.frames, "{name} at {rate}: frames");
        for k in 0..2 {
            assert!((mine.level[k] - want.level[k]).abs() < 0.001, "{name} at {rate}: level {:?}", mine.level);
        }
        let blocks = worst_block(mine, &want, 60.0);
        let bands = band_differences(mine, &want, 0, usize::MAX).iter().fold(0.0f64, |m, d| m.max(d.abs()));
        assert!(blocks < 0.01 && bands < 0.01, "{name} at {rate}: blocks {blocks:.4} dB, bands {bands:.4} dB");
        checked.push(name);
    }
    // (MP3 at 44.1 and 48 kHz, with tags, cut; Vorbis cut and whole; Opus whole, cut, in a .ogg, with a gain)
    assert_eq!(checked.len(), 10, "{checked:?}");
}

#[test]
fn resampled_files_are_within_0_1_db_in_level_and_alike_in_spectrum() {
    let mut checked = 0;
    let (mut level, mut blocks, mut low, mut top) = (0.0f64, 0.0f64, 0.0f64, (0.0f64, 0.0f64));
    for (name, rate) in both_read() {
        let adpcm = ADPCM.contains(&info(name)["subtype"].as_str().unwrap_or(""));
        if same_rate(name, rate) {
            continue;
        }
        let (_, mine) = reading(name, rate).as_ref().unwrap();
        let want = Measures::recorded(python(name, rate));
        assert_eq!(mine.frames, want.frames, "{name} at {rate}: 1.7.17's length");
        let l = (0..2).map(|k| (mine.level[k] - want.level[k]).abs()).fold(0.0, f64::max);
        let b = if adpcm { 0.0 } else { worst_block(mine, &want, 30.0) };
        if adpcm {
            assert!(worst_block(mine, &want, 30.0) < 1.7, "{name} at {rate}: an ADPCM block");
        }
        let n = low_bands(name, rate);
        let lo = band_differences(mine, &want, 0, n).iter().fold(0.0f64, |m, d| m.max(d.abs()));
        let hi = band_differences(mine, &want, n, usize::MAX);
        let (hi_min, hi_max) = hi.iter().fold((0.0f64, 0.0f64), |(a, b), &d| (a.min(d), b.max(d)));
        assert!(l < 0.1, "{name} at {rate}: level {l:.4} dB");
        assert!(b < 0.25, "{name} at {rate}: a block {b:.4} dB");
        assert!(lo < 0.25, "{name} at {rate}: a band {lo:.4} dB");
        assert!(hi_min > -0.25 && hi_max < 2.0, "{name} at {rate}: the top {hi_min:.3} to {hi_max:.3} dB");
        (level, blocks, low) = (level.max(l), blocks.max(b), low.max(lo));
        top = (top.0.min(hi_min), top.1.max(hi_max));
        checked += 1;
    }
    println!("worst: level {level:.4} dB, block {blocks:.4} dB, band {low:.4} dB, top {:.3} to {:.3} dB", top.0, top.1);
    assert_eq!(checked, 99);
}

#[test]
fn a_six_channel_opus_file_plays_its_front_left_and_right_where_1_7_17_took_the_centre() {
    let name = "opus-48000-6.opus";
    let channels = &case(name)["each_channel"];
    let rate = channels["rate"].as_u64().unwrap() as u32;
    let (frames, mine) = reading(name, rate).as_ref().unwrap();
    assert_eq!(frames.len() as u64, channels["frames"].as_u64().unwrap(), "frames");
    let channel = |k: usize| &channels["channels"][k];
    // (Ogg's order for 6 channels: front left, centre, front right, rear left, rear right, LFE)
    for (ear, k) in [(0, 0), (1, 2)] {
        let want = number(&channel(k)["level"]);
        assert!((mine.level[ear] - want).abs() < 0.001, "ear {ear} is channel {k}: {:?}", mine.level);
        let worst = worst_db(&mine.bands[ear], &numbers(&channel(k)["bands"]), 1e-4);
        assert!(worst < 0.01, "ear {ear} has channel {k}'s spectrum ({worst:.4} dB)");
    }
    // 1.7.17's right ear was the centre channel (a fault of 1.7.17 that this reading fixes)
    let old = Measures::recorded(python(name, rate));
    assert!((old.level[1] - number(&channel(1)["level"])).abs() < 0.001, "1.7.17's right ear");
    assert!((old.level[1] - mine.level[1]).abs() > 5.0, "the right ear differs from 1.7.17's");
}

#[test]
fn an_opus_files_output_gain_is_applied_as_1_7_17_applies_it() {
    // (the same sound and stream, the header's gain set to +3 dB: 768 in Q7.8)
    let (_, plain) = reading("ogg-opus-48000-2.ogg", 48000).as_ref().unwrap();
    let (_, louder) = reading("opus-48000-2-head.opus", 48000).as_ref().unwrap();
    for k in 0..2 {
        assert!((louder.level[k] - plain.level[k] - 3.0).abs() < 0.001, "{:?} {:?}", louder.level, plain.level);
    }
}

#[test]
fn files_1_7_17_couldnt_read_and_the_kinds_this_reading_leaves_out() {
    // both refuse a text file named .mp3
    assert!(reading("text.mp3", 48000).is_err());
    assert!(python("text.mp3", 48000).get("error").is_some());
    // a FLAC file cut short: 1.7.17 refused it ("flac decoder lost sync"); here the part before the cut plays
    assert!(python("cut-flac-22050-1.flac", 48000).get("error").is_some());
    let sound = files::decode(&file("cut-flac-22050-1.flac")).expect("the part before the cut");
    let whole = info("cut-flac-22050-1.flac")["frames"].as_u64().unwrap() as usize;
    assert!(sound.frames.len() > whole / 4 && sound.frames.len() < whole, "{} of {whole} frames", sound.frames.len());
    // kinds 1.7.17 read that this reading leaves out (DECISION.md): GSM 6.10, G.721 and NMS ADPCM in a WAV, GSM 6.10
    // and IMA ADPCM in an AIFF-C, which symphonia has no decoder or reader for; Ogg Vorbis of more than 2 channels,
    // which symphonia 0.6.1 decodes wrongly; WAV files of more than 26 channels, WAVEX of more than 18, and CAF of more
    // than 26; and, through "All files" only (1.7.17's file dialog listed their names there): Sun's AU, Sony's W64,
    // and CAF in ALAC or 8-bit samples
    for name in LEFT_OUT {
        for rate in rates_of(name) {
            assert!(python(name, rate).get("error").is_none(), "1.7.17 read {name} at {rate} Hz");
            assert!(reading(name, rate).is_err(), "{name} is left out here");
        }
    }
}

#[test]
fn lossless_files_at_their_own_rate_are_1_7_17s_samples_bit_for_bit() {
    // (soundfile's own samples, nothing resampled on either side: each file whose rate isn't a card rate)
    let mut checked = Vec::new();
    for name in cases().keys().map(String::as_str).filter(|n| !LEFT_OUT.contains(n)) {
        let (rate, subtype) = (info(name)["rate"].as_u64().unwrap_or(0) as u32, info(name)["subtype"].as_str());
        if card_rates().contains(&rate) || !LOSSLESS.contains(&subtype.unwrap_or("")) {
            continue;
        }
        let Some(frames) = python(name, rate)["frames"].as_u64() else { continue };
        let (mine, measures) = reading(name, rate).as_ref().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(mine.len() as u64, frames, "{name}: frames");
        assert_eq!(measures.crc32, Measures::recorded(python(name, rate)).crc32, "{name}: the samples");
        checked.push(name);
    }
    // (WAV double, unsigned 8, µ-law, A-law, 44,101 Hz and cut; WAVEX 4 channels; FLAC 8 and 24 bits; AIFF 8 bits and
    // float; CAF; RF64; and the lossless kinds of MENDED)
    assert_eq!(checked.len(), 30, "{checked:?}");
}

#[test]
fn kinds_symphonia_refuses_are_read_mended_as_1_7_17_reads_them() {
    // (at the file's own rate: the lossless kinds bit for bit; IMA and MS ADPCM, rounded otherwise by symphonia, and
    // the MP3, another decoder's, within T8's 0.1 dB with the same frames)
    for name in MENDED {
        let rate = info(name)["rate"].as_u64().unwrap() as u32;
        let (frames, mine) = reading(name, rate).as_ref().unwrap_or_else(|e| panic!("{name}: {e}"));
        let want = Measures::recorded(python(name, rate));
        assert_eq!(frames.len(), want.frames, "{name}: frames");
        if LOSSLESS.contains(&info(name)["subtype"].as_str().unwrap()) {
            assert_eq!(mine.crc32, want.crc32, "{name}: 1.7.17's samples");
        } else {
            for k in 0..2 {
                assert!((mine.level[k] - want.level[k]).abs() < 0.1, "{name}: level {:?} {:?}", mine.level, want.level);
            }
        }
    }
}

/// Big-endian numbers' bytes, 4 each.
fn big_endian(numbers: &[u32]) -> Vec<u8> {
    numbers.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// A RIFX file (big-endian WAV: 16-bit stereo at 44.1 kHz) whose samples are `data`'s bytes.
fn rifx_of(data: &[u8]) -> Vec<u8> {
    let fmt = [&big_endian(&[16])[..], &[0, 1, 0, 2], &big_endian(&[44100, 44100 * 4]), &[0, 4, 0, 16]].concat();
    let body = [b"WAVEfmt ".as_slice(), &fmt, b"data", &big_endian(&[data.len() as u32]), data].concat();
    [b"RIFX".as_slice(), &big_endian(&[body.len() as u32]), &body].concat()
}

/// An RF64 file (the test file's header: 16-bit mono at 8 kHz) whose samples are `data`'s bytes.
fn rf64_of(data: &[u8]) -> Vec<u8> {
    let mut rf64 = std::fs::read(file("rf64-pcm16-8000-1.rf64")).unwrap()[..104].to_vec();
    // (ds64's data length)
    rf64[28..36].copy_from_slice(&(data.len() as u64).to_le_bytes());
    [rf64.as_slice(), data].concat()
}

#[test]
fn an_mpeg_frame_inside_a_file_of_another_kind_is_never_read_as_an_mp3() {
    // (in a file whose start it doesn't know, symphonia's probe looks up to 1 MB in for any kind's mark, and an MPEG
    // frame's 11-bit mark turns up in other kinds' samples: 10-second AU and RIFX files of 24-bit samples were read as
    // MP3 noise in a scratch run, and W64 files taken for MPEG Layer I or II. libsndfile takes MPEG only from a file's
    // start or from its name: an MP3 behind 100 zero bytes is read named .mp3 and refused named .wav, by both)
    assert!(python("zeros-mp3-22050-1.wav", 48000).get("error").is_some());
    assert!(reading("zeros-mp3-22050-1.wav", 48000).is_err(), "behind zero bytes, named .wav");
    let (_, behind) = reading("zeros-mp3-22050-1.mp3", 48000).as_ref().expect("behind zero bytes, named .mp3");
    let want = Measures::recorded(python("zeros-mp3-22050-1.mp3", 48000));
    assert!(behind.frames == want.frames && (behind.level[0] - want.level[0]).abs() < 0.001, "named .mp3");
    // an MP3's bytes as the samples of an AU file (Sun's: ".snd", where its samples start, their bytes, 16-bit,
    // 44.1 kHz, stereo): refused, as AU files are here, never played as the MP3
    let mp3 = std::fs::read(file("mp3-cbr-44100-2.mp3")).unwrap();
    let data = &mp3[..mp3.len() / 4 * 4];
    let au = [b".snd".as_slice(), &big_endian(&[24, data.len() as u32, 3, 44100, 2]), data].concat();
    assert!(files::decode_bytes(au, Some("au"), files::OPUS_WAY).is_err(), "AU");
}

#[test]
fn rf64_and_rifx_files_are_read_as_their_own_samples_whatever_they_hold() {
    // (symphonia has no reader for RF64, BW64 or RIFX, so its probe would look in them for another kind's mark, and
    // take what it finds: they are read mended at once. Here their samples hold a whole WAV file, which the probe found
    // and read when it was asked first; and an MP3, which the probe found too)
    for (what, held) in [
        ("a WAV file", std::fs::read(file("wav-pcm16-44100-2.wav")).unwrap()),
        ("an MP3", std::fs::read(file("mp3-cbr-44100-2.mp3")).unwrap()),
    ] {
        let data = &held[..held.len() / 4 * 4];
        let sound = files::decode_bytes(rifx_of(data), Some("wav"), files::OPUS_WAY).expect("RIFX");
        let sample = |at: usize| f32::from(i16::from_be_bytes([data[at], data[at + 1]])) / 32768.0;
        assert_eq!(sound.frames.len(), data.len() / 4, "RIFX holding {what}");
        assert_eq!(sound.frames[1], [sample(4), sample(6)], "RIFX holding {what}: the samples");
        let sound = files::decode_bytes(rf64_of(data), Some("wav"), files::OPUS_WAY).expect("RF64");
        let sample = |at: usize| f32::from(i16::from_le_bytes([data[at], data[at + 1]])) / 32768.0;
        assert_eq!(sound.frames.len(), data.len() / 2, "RF64 holding {what}");
        assert_eq!(sound.frames[1], [sample(2); 2], "RF64 holding {what}: the samples");
    }
}

#[test]
fn a_damaged_header_cant_ask_for_more_than_1024_channels() {
    // (an AIFF header's channel count goes to 65,535. 1.7.17's libsndfile refused more than 1,024 channels, "Bad
    // channel count", and read the 8-bit AIFF stating 1,024 as 7 frames whose first two channels have the CRC-32
    // 2334673649, measured in a scratch run on these files; this reading refuses the same, before its decoder is made
    // (memory.rs: a_damaged_channel_count_makes_no_room_for_its_channels). 8-bit samples, as symphonia 0.6.1's AIFF
    // reader counts a frame's bytes in 16 bits: 32,768 channels of 16-bit samples or more pass 65,535, which stops it
    // where overflow checks are on, as in this test build)
    let bytes = std::fs::read(file("aiff-s8-8000-1.aiff")).unwrap();
    let comm = bytes.windows(4).position(|w| w == b"COMM").expect("the COMM chunk");
    assert_eq!(&bytes[comm + 8..comm + 10], &1u16.to_be_bytes(), "the channel count's place in this file");
    let with = |channels: u16| {
        let mut damaged = bytes.clone();
        damaged[comm + 8..comm + 10].copy_from_slice(&channels.to_be_bytes());
        files::decode_bytes(damaged, Some("aiff"), files::OPUS_WAY)
    };
    for channels in [1025, 65535] {
        assert!(with(channels).is_err(), "{channels} channels: {:?}", with(channels).map(|s| s.frames.len()));
    }
    let sound = with(1024).expect("1,024 channels");
    assert_eq!((sound.frames.len(), crc32(&sound.frames)), (7, 2_334_673_649), "1,024 channels: 1.7.17's samples");
}

#[test]
fn a_damaged_header_cant_ask_for_a_huge_rate() {
    // (the 16-bit WAV with its rate field, bytes 24 to 27, set to 1,000,000 Hz and then to 768,000 Hz, the highest
    // taken: a huge rate would make the resampler's blocks huge)
    let bytes = std::fs::read(file("wav-pcm16-44100-2.wav")).unwrap();
    assert_eq!(&bytes[24..28], &44100u32.to_le_bytes(), "the rate's place in this file");
    for (rate, taken) in [(1_000_000u32, false), (768_000, true)] {
        let mut damaged = bytes.clone();
        damaged[24..28].copy_from_slice(&rate.to_le_bytes());
        let got = files::decode_bytes(damaged, Some("wav"), files::OPUS_WAY).and_then(|s| files::to_rate(&s, 48000));
        assert_eq!(got.is_ok(), taken, "{rate} Hz: {:?}", got.map(|f| f.len()));
    }
}

#[test]
fn a_damaged_header_cant_ask_for_a_tiny_rate() {
    // (the 16-bit WAV with its rate field set under 1,000 Hz, the lowest taken; at 1,000 Hz it lasts 44.1 s, 1.7.17's
    // length too. 1.7.17 read such a file as a long, slow sound (at 1 Hz, 100 frames became 4.8 million); without the
    // floor a rate that low made the resampler's blocks and the sound at the card's rate huge: 633 MB for a 244-byte
    // file at 10 Hz, and at 3 Hz and 1 Hz a failed allocation ended the program)
    let bytes = std::fs::read(file("wav-pcm16-44100-2.wav")).unwrap();
    for (rate, taken) in [(999u32, false), (1000, true), (100, false), (1, false)] {
        let mut damaged = bytes.clone();
        damaged[24..28].copy_from_slice(&rate.to_le_bytes());
        let got = files::decode_bytes(damaged, Some("wav"), files::OPUS_WAY);
        assert_eq!(got.is_ok(), taken, "{rate} Hz: {:?}", got.map(|s| s.frames.len()));
        if let Ok(sound) = got {
            assert_eq!(files::to_rate(&sound, 48000).map(|f| f.len()), Ok(2_116_800), "{rate} Hz at 48 kHz");
        }
    }
    let made = Sound { rate: 999, frames: vec![[0.25, -0.25]; 16] };
    assert!(files::to_rate(&made, 48000).is_err(), "a sound at 999 Hz isn't resampled either");
}

/// An ID3v2.3 tag holding a title and a JPEG-like picture of `size` seeded bytes, which hold MPEG sync words as
/// pictures do.
fn id3v2_tag(size: usize) -> Vec<u8> {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut picture = vec![0xFF, 0xD8, 0xFF, 0xE0];
    picture.extend((0..size).map(|_| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 24) as u8
    }));
    picture.extend([0xFF, 0xD9]);
    let frame = |id: &[u8], data: &[u8]| [id, &(data.len() as u32).to_be_bytes(), &[0, 0], data].concat();
    let apic = [b"\0image/jpeg\0\x03\0".as_slice(), &picture].concat();
    let body = [frame(b"TIT2", b"\0S3 big tag"), frame(b"APIC", &apic)].concat();
    let n = body.len() as u32;
    // (the tag's length in 4 bytes of 7 bits each)
    let length = [(n >> 21) as u8 & 0x7F, (n >> 14) as u8 & 0x7F, (n >> 7) as u8 & 0x7F, n as u8 & 0x7F];
    [b"ID3\x03\0\0".as_slice(), &length, &body].concat()
}

#[test]
fn an_mp3_behind_an_id3v2_tag_over_1_mb_reads_as_without_it() {
    // (a large cover picture makes the tag megabytes. Without symphonia's ID3v2 reader its probe looked for the sound
    // in the first 1 MB only and refused such a file; 1.7.17 read tags of 0.02 to 3.07 MB with the plain file's
    // samples, measured in a scratch run)
    let mp3 = std::fs::read(file("mp3-cbr-44100-2.mp3")).unwrap();
    let (plain, _) = reading("mp3-cbr-44100-2.mp3", 48000).as_ref().unwrap();
    for size in [1_100_000, 3_000_000] {
        let tagged = [id3v2_tag(size), mp3.clone()].concat();
        let got = files::decode_bytes(tagged, Some("mp3"), files::OPUS_WAY).and_then(|s| files::to_rate(&s, 48000));
        let frames = got.unwrap_or_else(|e| panic!("a tag of {size} bytes: {e}"));
        assert!(frames == *plain, "a tag of {size} bytes: {} frames, the plain file {}", frames.len(), plain.len());
    }
}

#[test]
fn wav_lengths_libsndfile_mends_are_read_as_1_7_17_reads_them() {
    // (made from the 16-bit WAV; symphonia refused each, 1.7.17 read each, measured in a scratch run: a data length
    // of 0xFFFFFFFF under a right RIFF length, one past the RIFF length, a LIST chunk of odd length (its entry's pad
    // byte not counted) and a RIFF length of 8 over a data length of 0 (what libsndfile writes first, so a file it
    // never closed) give the whole sound; RIFF and data lengths of 0 give no sound, as 1.7.17's "(0 s, loops)")
    let bytes = std::fs::read(file("wav-pcm16-44100-2.wav")).unwrap();
    assert_eq!(&bytes[36..40], b"data", "the data chunk's place in this file");
    let (whole, _) = reading("wav-pcm16-44100-2.wav", 48000).as_ref().unwrap();
    let with = |changes: &[(usize, u32)]| {
        let mut b = bytes.clone();
        for &(at, value) in changes {
            b[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        b
    };
    let mut listed = [&bytes[..36], b"LIST\x0d\0\0\0INFOINAM\x01\0\0\0x\0".as_slice(), &bytes[36..]].concat();
    let riff = (listed.len() - 8) as u32;
    listed[4..8].copy_from_slice(&riff.to_le_bytes());
    for (what, damaged, sound) in [
        ("a data length of 0xFFFFFFFF", with(&[(40, u32::MAX)]), true),
        ("a data length past the RIFF length", with(&[(40, 352_800)]), true),
        ("a LIST chunk of odd length", listed, true),
        ("a file libsndfile never closed", with(&[(4, 8), (40, 0)]), true),
        ("RIFF and data lengths of 0", with(&[(4, 0), (40, 0)]), false),
    ] {
        let got = files::decode_bytes(damaged, Some("wav"), files::OPUS_WAY).and_then(|s| files::to_rate(&s, 48000));
        let frames = got.unwrap_or_else(|e| panic!("{what}: {e}"));
        if sound {
            assert!(frames == *whole, "{what}: {} frames", frames.len());
        } else {
            assert!(frames.is_empty(), "{what}: {} frames", frames.len());
        }
    }
}

#[test]
fn rf64_and_bw64_files_named_wav_are_read_as_wav_files() {
    // (RF64 is EBU's WAV for files past 4 GB: libsndfile writes its RIFF and data lengths as 0xFFFFFFFF and the real
    // ones in a ds64 chunk. Named .wav, its usual name, it is in the file dialog's "Audio" list, and 1.7.17 played it;
    // symphonia has no reader for it. BW64 is the ITU's, with another first tag; 1.7.17 refused it ("Format not
    // recognised"), measured in a scratch run. The test file holds the CAF file's samples, as 1.7.17 read them too)
    let rf64 = std::fs::read(file("rf64-pcm16-8000-1.rf64")).unwrap();
    assert_eq!((&rf64[..4], &rf64[12..16], &rf64[96..104]), (&b"RF64"[..], &b"ds64"[..], &b"data\xff\xff\xff\xff"[..]));
    let caf = files::decode(&file("caf-pcm16-8000-1.caf")).unwrap();
    assert_eq!(caf.frames.len(), 2000);
    // (with a LIST chunk after the sound, which ds64's RIFF length counts: read as sound it would be 11 frames more)
    let list = b"LIST\x0e\0\0\0INFOINAM\x02\0\0\0x\0";
    let mut tail = [rf64.as_slice(), list].concat();
    let riff = u64::from_le_bytes(tail[20..28].try_into().unwrap()) + list.len() as u64;
    tail[20..28].copy_from_slice(&riff.to_le_bytes());
    let bw64 = |b: &[u8]| [b"BW64".as_slice(), &b[4..]].concat();
    for (what, bytes) in [
        ("RF64", rf64.clone()),
        ("RF64 with a chunk after the sound", tail.clone()),
        ("BW64", bw64(&rf64)),
        ("BW64 with a chunk after the sound", bw64(&tail)),
    ] {
        let sound = files::decode_bytes(bytes, Some("wav"), files::OPUS_WAY).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(sound.rate == 8000 && sound.frames == caf.frames, "{what}: {} frames", sound.frames.len());
    }
    // the file by its path too (a refused file is read whole only when it starts as a WAV, RF64 or BW64 file)
    assert!(files::decode(&file("rf64-pcm16-8000-1.rf64")).unwrap().frames == caf.frames, "by its path");
}

#[test]
fn an_empty_file_gives_no_sound() {
    for rate in card_rates() {
        let (frames, _) = reading("empty-44100-2.wav", rate).as_ref().unwrap();
        assert!(frames.is_empty());
        assert_eq!(python("empty-44100-2.wav", rate)["frames"].as_u64(), Some(0));
    }
}

#[test]
fn opus_decoder_0_1_1_is_alike_where_it_runs_but_was_not_chosen() {
    // The pure-Rust decoder (DECISION.md): about 150 times slower than libopus, and with Rust's overflow checks on, as
    // in every test build, it stops on stereo 48 kHz music ("attempt to shift left with overflow" in its
    // celt\vq.rs); without them (a release build) it gives libopus's sound within 0.01 dB. The 1-second files only.
    let rust = OpusWay { rate: OpusRate::Native, engine: OpusEngine::Rust };
    for name in ["ogg-opus-48000-2.ogg", "opus-48000-2-head.opus", "opus-48000-6.opus"] {
        let Ok(sound) = std::panic::catch_unwind(|| files::decode_with(&file(name), rust)) else {
            assert!(cfg!(debug_assertions) && name != "opus-48000-6.opus", "{name} stopped opus-decoder");
            continue;
        };
        let mine = Measures::of(&sound.expect("decoded").frames, 48000);
        let (_, chosen) = reading(name, 48000).as_ref().unwrap();
        assert_eq!(mine.frames, chosen.frames, "{name}");
        for k in 0..2 {
            assert!((mine.level[k] - chosen.level[k]).abs() < 0.001, "{name}: {:?} {:?}", mine.level, chosen.level);
            let worst = worst_db(&mine.bands[k], &chosen.bands[k], 1e-4);
            assert!(worst < 0.01, "{name}: bands {worst:.4} dB");
        }
        assert!(worst_block(&mine, chosen, 60.0) < 0.01, "{name}: blocks");
    }
}

#[test]
fn damaged_files_never_stop_the_reading() {
    // every test file cut at 16 places and with a byte changed at 16 others, read from memory: each read gives sound
    // or words, never a panic
    let mut tries = 0;
    for name in cases().keys() {
        let bytes = std::fs::read(file(name)).unwrap();
        if bytes.len() < 64 {
            continue;
        }
        let ext = name.rsplit('.').next();
        for k in 0..32u64 {
            let mut damaged = bytes.clone();
            if k < 16 {
                damaged.truncate(bytes.len() * (k as usize + 1) / 17);
            } else {
                // (seeded places: a multiplicative hash of the try and the file's length)
                let at = (k.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ bytes.len() as u64) % bytes.len() as u64;
                damaged[at as usize] ^= 0x5A;
            }
            let got = std::panic::catch_unwind(|| {
                files::decode_bytes(damaged, ext, files::OPUS_WAY).and_then(|s| files::to_rate(&s, 48000))
            });
            assert!(got.is_ok(), "{name} damaged ({k}) stopped the reading");
            tries += 1;
        }
    }
    assert!(tries > 1000, "{tries}");
    // a CAF file with the top byte of its frames a packet (file byte 40) damaged, 0xFF stating 4,278,190,081 frames:
    // symphonia's decoder asked for 8.6 GB in one go, and the failed allocation ended the program. 1.7.17 played it
    // (libsndfile reads PCM by its samples' size; measured in a scratch run); here it is refused, as a reading error
    let caf = std::fs::read(file("caf-pcm16-8000-1.caf")).unwrap();
    assert_eq!(&caf[36..44], &[0, 0, 0, 2, 0, 0, 0, 1], "2 bytes and 1 frame a packet, in this file");
    for top in [0xFF, 0x80, 0x7F, 0x5A] {
        let mut damaged = caf.clone();
        damaged[40] = top;
        let got = std::panic::catch_unwind(|| files::decode_bytes(damaged, Some("caf"), files::OPUS_WAY));
        assert!(matches!(got, Ok(Err(_))), "byte 40 = {top:#04x}: {:?}", got.map(|r| r.map(|s| s.frames.len())));
    }
}
