//! Listen's sound made without a sound card (tests\listen\test_audio.py, ported: each check keeps its name): each
//! version through its own filters, level matching, a switch faded (no click), a filter the sound card can't play left
//! out, the music loop; a changed EQ crossfaded, the volume glided. Then what the engine adds: the tone's fade-in and
//! frequency changes, the marker, Stop's fade-out, the sounds made and kept, a block of no frames, the tone row's
//! frequency, and a renderer that never came back.

mod common;

use std::sync::Arc;

use audio::engine::{sections, sounds, tone};
use audio::{Engine, Frames, Kind, Source};
use common::*;
use eqtext::EqFilter;
use testkit::checks;

fn boost() -> Vec<EqFilter> {
    vec![pk(1000.0, 6.0, 1.0)]
}

/// The engine of test_audio.py's chain: at full volume, EQ off and +6 dB at 1 kHz, no level matching, a 1 kHz tone.
fn chain_engine() -> Engine {
    let mut eng = Engine::new(48000.0);
    eng.set_volume_db(0.0);
    eng.set_versions(&[version("off", &[]), version("sel", &boost())]);
    eng.set_level_match(false);
    eng.set_source(Source::Tone);
    eng.set_tone_hz(1000.0);
    eng
}

fn left(y: &Frames) -> Vec<f64> {
    ear(y, 0)
}

fn level_of(eng: &Engine, key: &str) -> f64 {
    eng.levels().into_iter().find(|l| l.key == key).map_or(f64::NAN, |l| l.db)
}

#[test]
fn the_chain_on_one_engine() {
    // (test_audio.py's first three tests are a chain on one engine, in the order written)
    let mut c = checks();
    let mut eng = chain_engine();
    let mut lv = Vec::new();
    for k in ["off", "sel"] {
        eng.set_active(k);
        eng.render(4800);
        lv.push(rms_db(left(&eng.render(4800))));
    }
    c.check(
        "listen: each version plays through its own filters (+6 dB at 1 kHz, turned down by its boost: the same level)",
        (lv[0] - lv[1]).abs() < 0.1 && (lv[0] + 16.99).abs() < 0.1,
        &lv,
    );

    eng.set_level_match(true);
    let g = (level_of(&eng, "off"), level_of(&eng, "sel"));
    let l = eqtext::listen_levels(&boost(), 48000.0);
    c.check(
        "listen: level-matched, every version at the same A-weighted loudness, none above full scale",
        ((g.0 - g.1) - l.loud).abs() < 0.01 && (g.1 + l.peak).max(g.0) <= 1e-9,
        &(g, l),
    );

    eng.set_active("nothing");
    let y = left(&eng.render(4800));
    let (first, last) = (rms_db(y[..1200].iter().copied()), rms_db(y[3600..].iter().copied()));
    let after = eng.render(4800);
    c.check(
        "listen: a switch fades over a block (no click), then it's silent",
        first > last + 6.0 && y[4799].abs() < 0.01 && rms_db(after.iter().flatten().map(|v| f64::from(*v))) < -200.0,
        &(first, last),
    );
}

#[test]
fn filter_above_card_and_music_loop() {
    let mut c = checks();
    let frames = [44100.0f64, 48000.0].map(|sr| (sounds::music(sr).len(), (sr * 9.6).ceil() as usize));
    c.check(
        "listen: a filter above what the sound card can play is left out; the music loop at 44.1 and 48 kHz",
        sections(&[pk(30000.0, 3.0, 1.0)], 48000.0).is_empty() && frames.iter().all(|(got, want)| got == want),
        &frames,
    );
}

#[test]
fn changed_eq_crossfades() {
    // (its own engine: the EQ heard, then its filter changed while it plays)
    let mut c = checks();
    let mut eng = Engine::new(48000.0);
    eng.set_volume_db(0.0);
    eng.set_versions(&[version("off", &[]), version("sel", &[pk(1000.0, 6.0, 1.0)])]);
    eng.set_level_match(false);
    eng.set_source(Source::Tone);
    eng.set_tone_hz(1000.0);
    eng.set_active("sel");
    for _ in 0..3 {
        eng.render(4800);
    }
    eng.set_versions(&[version("off", &[]), version("sel", &[pk(1000.0, 5.0, 1.0)])]);
    let y = left(&eng.render(480));
    let peaks: Vec<f64> = y.chunks(48).map(|w| w.iter().fold(0f64, |top, v| top.max(v.abs()))).collect();
    let (low, high) = (peaks.iter().copied().fold(f64::INFINITY, f64::min), peaks.iter().copied().fold(0f64, f64::max));
    c.check(
        "review: changing the EQ being heard crossfades to the new one (no dip), and the old one goes after",
        low > 0.9 * high && eng.fading() == 0,
        &peaks,
    );
}

#[test]
fn volume_glides() {
    // (its own engine: a tone at -40 dB, then the volume turned up to 0 dB)
    let mut c = checks();
    let mut eng = Engine::new(48000.0);
    eng.set_versions(&[version("off", &[])]);
    eng.set_source(Source::Tone);
    eng.set_tone_hz(1000.0);
    eng.set_active("off");
    eng.set_volume_db(-40.0);
    for _ in 0..3 {
        eng.render(4800);
    }
    eng.set_volume_db(0.0);
    let y: Vec<f64> = left(&eng.render(4800)).iter().map(|v| v.abs()).collect();
    let (start, end) = (y[..200].iter().copied().fold(0f64, f64::max), y[4600..].iter().copied().fold(0f64, f64::max));
    c.check(
        "review: Listen's volume glides to a new value over a block (no step, no click)",
        start < 0.2 * end,
        &(start, end),
    );
}

/// The largest step between two samples in a row of one ear.
fn largest_step(y: &[f64]) -> f64 {
    y.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max)
}

#[test]
fn the_tone_fades_in_and_changes_without_a_click() {
    let mut c = checks();
    let mut eng = Engine::new(48000.0);
    eng.set_versions(&[version("off", &[])]);
    eng.set_volume_db(0.0);
    // (a version just added fades in over its first block: here before any sound)
    eng.render(4800);
    eng.set_source(Source::Tone);
    eng.set_tone_hz(440.0);
    let start = left(&eng.render(4800));
    let early = start[..48].iter().fold(0f64, |top, v| top.max(v.abs()));
    let late = start[480..].iter().fold(0f64, |top, v| top.max(v.abs()));
    eng.set_tone_hz(5000.0);
    let changed = left(&eng.render(4800));
    // (a 5 kHz sine of amplitude 0.2 moves at most 2π × 5000 / 48000 × 0.2 ≈ 0.131 between two samples)
    let joined: Vec<f64> = start[4790..].iter().chain(&changed[..10]).copied().collect();
    let steps = (largest_step(&joined), largest_step(&changed));
    eng.stopped();
    let again = left(&eng.render(480));
    let again_early = again[..48].iter().fold(0f64, |top, v| top.max(v.abs()));
    c.check(
        "listen: the tone fades in over 10 ms at each start (at amplitude 0.2), and a new frequency follows at the next \
         block without a click (its phase goes on)",
        early < 0.03 && (late - 0.2).abs() < 0.001 && steps.0 <= 0.132 && steps.1 <= 0.132 && again_early < 0.03,
        &(early, late, steps, again_early),
    );
}

#[test]
fn the_marker_follows_the_tone_and_the_sweep() {
    let mut c = checks();
    let mut eng = Engine::new(48000.0);
    let none_yet = eng.marker_hz();
    eng.set_versions(&[version("off", &[])]);
    eng.set_source(Source::Tone);
    eng.set_tone_hz(632.0);
    let tone = eng.marker_hz();
    eng.set_source(Source::Sweep);
    let at_start = eng.marker_hz();
    eng.render(48000 * 5);
    let after_5_s = eng.marker_hz();
    eng.render(48000 * 5 + 24000);
    let in_the_gap = eng.marker_hz();
    eng.render(24000 + 48000);
    let next_loop = eng.marker_hz();
    eng.set_source(Source::Music);
    let music = eng.marker_hz();
    // (20 Hz × 1000^(5 / 10): halfway through the sweep on its log scale)
    let half = 20.0 * 1000f64.powf(0.5);
    c.check(
        "listen: the marker is the tone's frequency, and where the sweep is (none in its 1 s of silence, and none for \
         the other sounds)",
        none_yet.is_none()
            && tone == Some(632.0)
            && at_start == Some(20.0)
            && after_5_s.is_some_and(|f| (f - half).abs() < 1e-9)
            && in_the_gap.is_none()
            && next_loop.is_some_and(|f| (f - 20.0 * 1000f64.powf(0.1)).abs() < 1e-9)
            && music.is_none(),
        &(none_yet, tone, at_start, after_5_s, in_the_gap, next_loop, music),
    );
}

/// The sweep played by a card of this rate, 0.05 s at a time: where the marker first says another frequency than the
/// one heard (counted from the sound's sign changes: two each cycle, one more or less in a part), the marker's highest
/// frequency, and the highest one heard.
fn sweep_on_a_card(rate: f64) -> (Option<String>, f64, f64) {
    let mut eng = Engine::new(rate);
    eng.set_versions(&[version("off", &[])]);
    eng.set_volume_db(0.0);
    // (the version just added fades in before the sweep starts)
    eng.render(480);
    eng.set_source(Source::Sweep);
    let part = (rate / 20.0) as usize;
    let seconds = part as f64 / rate;
    let (mut wrong, mut top, mut heard_top) = (None, 0f64, 0f64);
    let mut last = 0f64;
    while let Some(from) = eng.marker_hz() {
        let y = left(&eng.render(part));
        let Some(to) = eng.marker_hz() else { break };
        let changes = std::iter::once(&last).chain(&y).zip(&y).filter(|(a, b)| (**a < 0.0) != (**b < 0.0)).count();
        last = y[part - 1];
        let heard = changes as f64 / 2.0 / seconds;
        let one = 1.0 / seconds;
        if wrong.is_none() && !(from - one..=to + one).contains(&heard) {
            wrong = Some(format!("the marker goes from {from:.0} to {to:.0} Hz, the sound is at {heard:.0} Hz"));
        }
        (top, heard_top) = (top.max(to), heard_top.max(heard));
    }
    (wrong, top, heard_top)
}

#[test]
fn the_sweep_stays_within_what_the_card_plays() {
    let mut c = checks();
    // (1.7.17's sweep went to 20 kHz on every card: from half the card's rate on, the sound came back down while the
    // marker went on up)
    let cards: Vec<_> = [8000.0, 16000.0, 32000.0, 40000.0].map(|rate| (rate, sweep_on_a_card(rate))).into();
    c.check(
        "listen: on a card whose rate is below 40 kHz the sweep goes up to the card's top (half its rate less 1 Hz, as \
         the tone's), and the marker says the frequency heard to its end",
        // (the sweep rises by up to 3.5 % in a part: the last whole part heard is up to 7 % below its end)
        cards.iter().all(|(rate, (wrong, top, heard))| {
            let card = tone::range(20.0, 20000.0, *rate).1;
            let end = sounds::sweep_hz((*rate * 10.0) as u64 - 1, *rate).unwrap_or_default();
            wrong.is_none() && *top <= card && *heard > 0.93 * card && end <= card && end > 0.9999 * card
        }),
        &cards,
    );
    let usual: Vec<_> = [44100.0, 48000.0, 96000.0, 192000.0]
        .map(|rate| {
            // (the last frame of the sweep, and 20 Hz × 1000^(its part of 10 s))
            let last = (rate * 10.0) as u64 - 1;
            (
                rate,
                sweep_on_a_card(rate).0,
                sounds::sweep_hz(last, rate),
                20.0 * 1000f64.powf(last as f64 / rate / 10.0),
            )
        })
        .into();
    c.check(
        "listen: on a card of 44.1 kHz or more the sweep goes to 20 kHz, the marker with it",
        usual.iter().all(|(_, wrong, hz, want)| wrong.is_none() && *hz == Some(*want)),
        &usual,
    );
}

#[test]
fn stop_fades_out_then_resets() {
    let mut c = checks();
    let mut eng = chain_engine();
    eng.set_active("sel");
    eng.render(4800);
    let before = eng.faded();
    eng.fade_out();
    let y = left(&eng.render(4800));
    let faded = eng.faded();
    let silent = rms_db(left(&eng.render(4800)));
    let (first, last) = (rms_db(y[..480].iter().copied()), y[4799].abs());
    eng.stopped();
    let reset = eng.faded();
    let after = rms_db(left(&eng.render(4800))[2400..].iter().copied());
    c.check(
        "listen: Stop's fade takes the volume to 0 over one block and says so, then it's silent; after Stop the next \
         Play is heard again",
        !before && faded && first > -20.0 && last < 0.001 && silent < -200.0 && !reset && after > -18.0,
        &(before, faded, first, last, silent, reset, after),
    );
}

#[test]
fn the_app_s_sounds_are_made_once_at_the_engine_s_rate() {
    let mut c = checks();
    let mut eng = Engine::new(44100.0);
    eng.set_versions(&[version("off", &[])]);
    eng.set_volume_db(0.0);
    // (a version just added fades in over its first block: here before any sound)
    eng.render(4410);
    eng.set_source(Source::Music);
    let first = eng.sound().map(Arc::clone);
    eng.set_source(Source::Pink);
    let pink_frames = eng.sound().map_or(0, |s| s.len());
    eng.set_source(Source::Music);
    let kept = matches!((&first, eng.sound()), (Some(a), Some(b)) if Arc::ptr_eq(a, b));
    let y = eng.render(4410);
    let own = sounds::music(44100.0);
    let same = y.iter().zip(&own).all(|(a, b)| a == b);
    eng.set_source(Source::File(Arc::new(vec![[0.25f32, -0.25]; 100])));
    let looped = eng.render(250);
    eng.set_source(Source::Tone);
    let tone_frames = eng.sound().is_none();
    c.check(
        "listen: the app's sounds are made at the engine's rate the first time they play, and kept (the same music \
         again); a file plays as given, at once, and loops",
        kept && same
            && pink_frames == 8 * 44100
            && looped.iter().all(|f| *f == [0.25, -0.25])
            && eng.kind() == Some(Kind::Tone)
            && tone_frames,
        &(kept, same, pink_frames, looped.first(), tone_frames),
    );
}

#[test]
fn a_block_of_no_frames_changes_nothing() {
    // (1.7.17's render stopped with an error on a block of no frames when a version had filters)
    let mut c = checks();
    let mut eng = chain_engine();
    eng.set_active("sel");
    eng.render(4800);
    eng.set_active("off");
    let none = eng.render(0);
    let mut other = chain_engine();
    other.set_active("sel");
    other.render(4800);
    other.set_active("off");
    let (a, b) = (eng.render(4800), other.render(4800));
    c.check(
        "listen: a block of no frames changes nothing (the switch after it still fades over the next block)",
        none.is_empty() && a == b,
        &(a.len(), b.len()),
    );
}

#[test]
fn the_tone_row_s_frequency() {
    let mut c = checks();
    let ranges = [
        tone::range(20.0, 20000.0, 48000.0),
        tone::range(5.0, 30000.0, 32000.0),
        tone::range(500.0, 100.0, 48000.0),
        tone::range(25000.0, 30000.0, 44100.0),
    ];
    let (lo, hi) = ranges[0];
    let at = [tone::at(0.0, lo, hi), tone::at(0.5, lo, hi), tone::at(1.0, lo, hi)];
    let words = [tone::words(632.4), tone::words(999.4), tone::words(1250.0), tone::words(20000.0)];
    c.check(
        "listen: the tone moves between From and To on a log scale (From at least 20 Hz, To not below From, both at \
         most the card's top: half its rate less 1 Hz, at most 20 kHz), shown as \"632 Hz\" or \"1.25 kHz\"",
        ranges == [(20.0, 20000.0), (20.0, 15999.0), (500.0, 500.0), (20000.0, 20000.0)]
            && (at[0] - 20.0).abs() < 1e-9
            && (at[1] - 20.0 * 1000f64.sqrt()).abs() < 1e-9
            && (at[2] - 20000.0).abs() < 1e-9
            && words == ["632 Hz", "999 Hz", "1.25 kHz", "20.00 kHz"],
        &(ranges, at, words),
    );
}

#[test]
fn changes_for_a_sound_card_that_stopped_asking_stay_few() {
    let mut c = checks();
    let mut eng = chain_engine();
    let renderer = eng.take_renderer();
    for i in 0..3000 {
        eng.set_versions(&[version("off", &[]), version("sel", &[pk(500.0 + i as f64, 3.0, 1.0)])]);
        eng.set_level_match(i % 2 == 0);
        eng.set_active(if i % 3 == 0 { "off" } else { "sel" });
        if i % 100 == 0 {
            eng.set_source(Source::Tone);
        }
    }
    let most = eng.waiting();
    eng.set_versions(&[version("off", &[]), version("sel", &boost())]);
    eng.set_level_match(false);
    eng.set_active("sel");
    eng.give_back(renderer);
    let left_waiting = eng.waiting();
    eng.render(4800);
    let heard = rms_db(left(&eng.render(4800)));
    c.check(
        "listen: changes for a sound card that stopped asking for blocks stay few (the newest of each kind once the \
         queue is full), and once it asks again the sound is the last change's",
        most <= 256 && left_waiting == 0 && (heard + 16.99).abs() < 0.1,
        &(most, left_waiting, heard),
    );
}

#[test]
fn the_engine_and_its_renderer_can_go_to_other_threads() {
    // (the bound itself is the check: this file doesn't build when either can't be sent)
    fn sendable<T: Send>() {}
    sendable::<Engine>();
    sendable::<audio::Renderer>();
    let mut c = checks();
    c.check(
        "listen: the engine and its renderer can be handed to other threads (a command's, the sound card's)",
        true,
        &(),
    );
}

#[test]
fn a_renderer_that_never_came_back_is_made_again() {
    let mut c = checks();
    let mut eng = chain_engine();
    eng.set_active("sel");
    let lost = eng.take_renderer();
    let silent = eng.render(480);
    drop(lost);
    let mut renderer = eng.take_renderer();
    let mut out = vec![0.0f32; 2 * 4800];
    renderer.render(&mut out);
    renderer.render(&mut out);
    let heard = rms_db(out.iter().step_by(2).map(|v| f64::from(*v)));
    eng.give_back(renderer);
    // (after Stop the tone fades in again over 10 ms: the second half of the block is measured)
    let back = rms_db(left(&eng.render(4800))[2400..].iter().copied());
    c.check(
        "listen: while a sound card has the renderer the engine renders silence; a renderer that never came back is \
         made again from the engine's versions, sound and choice, and plays them",
        silent.iter().all(|f| *f == [0.0, 0.0]) && (heard + 16.99).abs() < 0.1 && (back + 16.99).abs() < 0.1,
        &(heard, back),
    );
}
