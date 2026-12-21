//! Listen's sound card on the silent stand-in (EW-A01, 02, 13, EW-L39): the rate asked once, Play, Stop's fade then
//! the stream closed, "Couldn't open playback device: …", a stream that stops by itself, a change of Windows' default
//! device, a device that stalls. The stand-in opens no device and makes no sound; the device itself is opened only by
//! the ignored check at the end, with silence, after the owner's yes.

use std::sync::Arc;
use std::time::{Duration, Instant};

use audio::device::{Heard, Output, StandIn};
use audio::engine::sounds;
use audio::{Engine, Frames, Source, Version};
use testkit::{checks, time_factor};

fn limit(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds * time_factor())
}

/// An engine playing the tone through EQ off, at the volume's default (-24 dB): a sound that costs nothing to make.
fn tone(rate: u32) -> Engine {
    let mut engine = Engine::new(f64::from(rate));
    engine.set_versions(&[Version { key: "off".to_owned(), filters: Vec::new() }]);
    engine.set_active("off");
    engine.set_source(Source::Tone);
    engine
}

fn peak(y: &Frames) -> f32 {
    y.iter().flatten().fold(0f32, |m, v| m.max(v.abs()))
}

/// Whether the engine has its renderer: it makes the tone itself then (while a card has it, it gives silence).
fn renderer_home(engine: &mut Engine) -> bool {
    peak(&engine.render(4800)) > 0.0
}

fn stand_in(script: StandIn) -> (Output, Arc<Heard>) {
    let heard = Arc::clone(&script.heard);
    (Output::stand_in(script), heard)
}

#[test]
fn play_then_stop_fades_closes_and_gives_the_renderer_back() {
    let mut c = checks();
    let (mut output, heard) = stand_in(StandIn::default());
    let rate = output.rate();
    let mut engine = tone(rate);
    let played = output.play(&mut engine);
    let asked = heard.wait_for_blocks(3, limit(5.0));
    c.check(
        "listen: Play opens the card at its rate, 2 channels, and the card asks for blocks of the sound",
        played.is_ok() && output.playing() && asked && heard.block_frames() == 480 && heard.loudest() > 0.0,
        &(played, asked, heard.block_frames(), heard.loudest()),
    );
    c.check(
        "listen: while the card plays, the renderer is the card's (the engine makes no sound itself)",
        !renderer_home(&mut engine),
        &"the engine made sound",
    );
    let again = output.play(&mut engine);
    c.check("listen: Play while playing opens nothing more", again.is_ok() && heard.opens() == 1, &heard.opens());

    let start = Instant::now();
    output.stop(&mut engine);
    let took = start.elapsed();
    let blocks = heard.blocks();
    c.check(
        "listen: Stop fades to silence before the stream closes (the last frame the card was given is silent)",
        heard.last_end() == 0.0 && !output.playing(),
        &heard.last_end(),
    );
    c.check(
        "listen: Stop waits for the faded block and 30 ms more, never past 0.25 s and 30 ms",
        took >= Duration::from_millis(30) && took < Duration::from_millis(280) + limit(0.5),
        &took,
    );
    c.check(
        "listen: after Stop the renderer is the engine's again, and the card asks for nothing more",
        renderer_home(&mut engine) && heard.blocks() == blocks && heard.wait_for_ends(1, limit(1.0)),
        &(heard.blocks(), blocks),
    );

    // the next Play opens a new stream, with the sound where the engine has it
    let played = output.play(&mut engine);
    let asked = heard.wait_for_blocks(blocks + 2, limit(5.0));
    c.check(
        "listen: the next Play opens a new stream",
        played.is_ok() && asked && heard.opens() == 2 && heard.last_peak() > 0.0,
        &(played, heard.opens(), heard.last_peak()),
    );
    output.stop(&mut engine);
    c.check("listen: the card's rate was asked once", heard.rate_asks() == 1, &heard.rate_asks());
}

#[test]
fn the_cards_rate_is_its_own_or_48_khz_when_it_cant_be_asked() {
    let mut c = checks();
    let (mut output, heard) =
        stand_in(StandIn { rate: Err("the device can't be asked".to_owned()), ..StandIn::default() });
    let rates = [output.rate(), output.rate()];
    c.check(
        "listen: the card's rate is 48,000 Hz when it can't be asked, and is asked once",
        rates == [48000; 2] && heard.rate_asks() == 1,
        &(rates, heard.rate_asks()),
    );
    let (mut output, heard) = stand_in(StandIn { rate: Ok(44100), ..StandIn::default() });
    let rate = output.rate();
    let mut engine = tone(rate);
    let played = output.play(&mut engine);
    let asked = heard.wait_for_blocks(1, limit(5.0));
    c.check(
        "listen: everything is made at the card's own rate, and the stream opens at it",
        rate == 44100 && engine.rate() == 44100.0 && played.is_ok() && asked && heard.block_frames() == 441,
        &(rate, played, heard.block_frames()),
    );
    output.stop(&mut engine);
}

#[test]
fn a_card_that_cant_be_opened_says_why_and_play_comes_back() {
    let mut c = checks();
    let refuse = Some("No default output device".to_owned());
    let (mut output, heard) = stand_in(StandIn { refuse, ..StandIn::default() });
    let mut engine = tone(output.rate());
    let played = output.play(&mut engine);
    c.check(
        "listen: a card that can't be opened gives Listen's box words \"Couldn't open playback device: <error>\"",
        played.as_ref().err().map(String::as_str) == Some("Couldn't open playback device: No default output device"),
        &played,
    );
    c.check(
        "listen: after a card that can't be opened, nothing plays and the renderer is the engine's again",
        !output.playing() && heard.opens() == 1 && heard.blocks() == 0 && renderer_home(&mut engine),
        &(output.playing(), heard.opens(), heard.blocks()),
    );
    let again = output.play(&mut engine);
    c.check("listen: Play tries the card again", again.is_err() && heard.opens() == 2, &(again, heard.opens()));
    output.stop(&mut engine);
}

#[test]
fn a_stream_that_stops_by_itself_is_closed_without_the_fade() {
    let mut c = checks();
    let (mut output, heard) = stand_in(StandIn { ends_after: Some(3), ..StandIn::default() });
    let mut engine = tone(output.rate());
    let played = output.play(&mut engine);
    let ended = heard.wait_for_ends(1, limit(5.0));
    let start = Instant::now();
    let why = output.poll(&mut engine);
    let took = start.elapsed();
    c.check(
        "listen: a card unplugged while playing is found by the poll, with cpal's words for the log",
        played.is_ok()
            && ended
            && heard.blocks() == 3
            && why.as_deref() == Some("The requested audio device is not available. It may have been disconnected."),
        &(played, ended, heard.blocks(), &why),
    );
    c.check(
        "listen: the stream that stopped by itself is closed at once (no fade to wait for), and the renderer is back",
        took < limit(0.2) && !output.playing() && renderer_home(&mut engine) && output.poll(&mut engine).is_none(),
        &took,
    );
    let played = output.play(&mut engine);
    c.check("listen: the next Play opens a new stream", played.is_ok() && heard.opens() == 2, &(played, heard.opens()));
    output.stop(&mut engine);
}

#[test]
fn a_change_of_windows_default_device_while_playing_plays_on() {
    let mut c = checks();
    let (mut output, heard) = stand_in(StandIn { default_changes_after: Some(1), ..StandIn::default() });
    let mut engine = tone(output.rate());
    let played = output.play(&mut engine);
    let asked = heard.wait_for_blocks(3, limit(5.0));
    let polled = output.poll(&mut engine);
    c.check(
        "listen: a change of Windows' default device while playing isn't followed: the sound plays on",
        played.is_ok() && asked && polled.is_none() && output.playing() && !renderer_home(&mut engine),
        &(played, asked, polled),
    );
    output.stop(&mut engine);
    c.check("listen: Stop then closes it as usual", !output.playing() && renderer_home(&mut engine), &output.playing());
}

#[test]
fn stop_on_a_card_that_stalls_waits_at_most_0_25_s_and_30_ms() {
    let mut c = checks();
    let (mut output, heard) = stand_in(StandIn { stalls: true, ..StandIn::default() });
    let mut engine = tone(output.rate());
    let played = output.play(&mut engine);
    let start = Instant::now();
    output.stop(&mut engine);
    let took = start.elapsed();
    c.check(
        "listen: Stop on a card that asks for no block waits 0.25 s for the faded block and 30 ms more, then closes",
        played.is_ok() && took >= Duration::from_millis(280) && took < Duration::from_millis(280) + limit(0.5),
        &(played, took),
    );
    c.check(
        "listen: and the renderer is the engine's again",
        heard.blocks() == 0 && !output.playing() && renderer_home(&mut engine),
        &heard.blocks(),
    );
}

#[test]
fn an_output_let_go_while_playing_closes_its_stream() {
    let mut c = checks();
    let (mut output, heard) = stand_in(StandIn::default());
    let mut engine = tone(output.rate());
    let played = output.play(&mut engine);
    let asked = heard.wait_for_blocks(1, limit(5.0));
    drop(output);
    let blocks = heard.blocks();
    c.check(
        "listen: an output let go while playing ends its stream (the card asks for nothing more)",
        played.is_ok() && asked && heard.wait_for_ends(1, limit(1.0)) && heard.blocks() == blocks,
        &(played, asked, heard.blocks(), blocks),
    );
    // (its renderer went with the stream: the engine makes a new one for the next card)
    let (mut output, heard) = stand_in(StandIn::default());
    let played = output.play(&mut engine);
    let asked = heard.wait_for_blocks(2, limit(5.0));
    c.check(
        "listen: the engine plays again on a new card, with a renderer made anew",
        played.is_ok() && asked && heard.last_peak() > 0.0,
        &(played, asked, heard.last_peak()),
    );
    output.stop(&mut engine);
    c.check("listen: which comes back on Stop", renderer_home(&mut engine), &"no sound from the engine");
}

#[test]
#[ignore = "opens this PC's playback device, silence only: run with the owner's yes"]
fn the_default_device_opens_in_wasapi_shared_mode_plays_silence_and_closes() {
    // (the sweep through no version: nothing is heard, every block is zeros; the sweep's place, the marker, says the
    // device asked for blocks. cpal is asked on this test's own thread for the host only)
    assert_eq!(cpal::default_host().id(), cpal::HostId::Wasapi, "WASAPI (cpal opens it in shared mode only)");
    let mut output = Output::device();
    let rate = output.rate();
    let mut engine = Engine::new(f64::from(rate));
    engine.set_source(Source::Sweep);
    let start = engine.marker_hz();
    if let Err(words) = output.play(&mut engine) {
        panic!("{words}");
    }
    let asked = Instant::now();
    while engine.marker_hz() == start && asked.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_ne!(engine.marker_hz(), start, "the device asked for blocks of silence");
    // (0.2 s of blocks asked for, and the stream still fine)
    let later = sounds::sweep_hz(u64::from(rate / 5), f64::from(rate));
    while engine.marker_hz() < later && asked.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(engine.marker_hz() >= later, "0.2 s of silence asked for");
    assert!(output.poll(&mut engine).is_none(), "the stream plays on");
    output.stop(&mut engine);
    // (the renderer came back from cpal's thread: the engine moves the sweep on again itself)
    let before = engine.marker_hz();
    engine.render(rate as usize / 10);
    assert_ne!(engine.marker_hz(), before, "the renderer came back from the device's thread");
    println!("{rate} Hz");
}
