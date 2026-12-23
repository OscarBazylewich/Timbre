//! Listen: your EQs to compare (test_service.py's check), and the sound through the silent stand-in (no device, no
//! sound): Play and Stop heard of, the marker, a stream that stops by itself, a device that can't be opened, the
//! levels, the Selected EQ following an edit, your audio file; and the playing device's own EQ.

use std::sync::Arc;

use audio::device::{Output, StandIn};
use base::files;
use serde_json::json;
use studio::listen::{DeviceEq, DeviceEqs, PlayingEq, Sound};

use crate::{ask, part, studio};

#[test]
fn eqs_to_compare_kept_and_read_back() {
    let mut c = testkit::checks();
    let (t, _) = studio("eqs to compare");
    let f =
        json!([{ "type": "PK", "freq": 1000, "gain": -2, "q": 1 }, { "type": "PK", "freq": 3000, "gain": 3, "q": 2 }]);
    let r = ask(&t, "listen_save", json!({ "device": "Selftest IEM", "eqs": [{ "name": "A", "filters": f }] }));
    let r2 = ask(&t, "listen_list", json!({ "device": "Selftest IEM" }));
    let names: Vec<String> = r2
        .as_ref()
        .map(|a| {
            a["eqs"].as_array().into_iter().flatten().map(|e| e["name"].as_str().unwrap_or("").to_owned()).collect()
        })
        .unwrap_or_default();
    let fx = part("listen");
    c.check(
        "requests: EQs to compare kept for an IEM and read back",
        r.is_ok() && names == ["A"] && r2.as_ref().is_ok_and(|a| a["max"] == 12),
        &(&r, &r2),
    );
    c.check(
        "listen: the list as kept and as read back is python-final's",
        r.as_ref().ok() == Some(&fx["saved"]) && r2.as_ref().ok() == Some(&fx["read"]),
        &(&r, &fx["saved"]),
    );
    let full: Vec<serde_json::Value> = (0..13).map(|i| json!({ "name": format!("E{i}"), "filters": f })).collect();
    let refused = ask(&t, "listen_save", json!({ "device": "Selftest IEM", "eqs": full }));
    let no_list = ask(&t, "listen_save", json!({ "device": "Selftest IEM" }));
    c.check(
        "listen: a list over 12 EQs, or none, is refused in the list's words",
        refused.as_ref().err().map(String::as_str)
            == Some("Limit of 12 EQs per headphone or IEM reached. Remove one first.")
            && no_list.as_ref().err().map(String::as_str) == Some("EQ list is missing"),
        &(refused, no_list),
    );
    c.done();
}

/// A studio whose sound goes to a silent stand-in with this script; what it heard.
fn with_sound(name: &str, script: StandIn) -> (crate::common::Test, Arc<audio::device::Heard>) {
    let (t, _) = studio(name);
    let heard = script.heard.clone();
    t.studio.put(Arc::new(Sound::new(Output::stand_in(script))));
    (t, heard)
}

fn versions(sel: serde_json::Value) -> serde_json::Value {
    json!([{ "key": "off", "filters": [] }, { "key": "sel", "filters": sel }])
}

fn level(levels: &serde_json::Value, key: &str) -> Option<f64> {
    levels["levels"].as_array()?.iter().find(|l| l["key"] == key)?["db"].as_f64()
}

#[test]
fn play_and_stop() {
    let mut c = testkit::checks();
    let (t, heard) = with_sound("play and stop", StandIn::default());
    let early = ask(&t, "audio_set", json!({ "versions": versions(json!([])), "same_level": false }));
    let played = ask(&t, "audio_play", json!({ "source": "music", "chosen": "sel", "volume": -30 }));
    let state = t.events.wait_for("audio-state", testkit::seconds(5.0), |p| p["playing"] == true);
    let blocks = heard.wait_for_blocks(3, testkit::seconds(5.0));
    c.check(
        "listen: Play opens the stream (the stand-in's, silent) and the page hears it plays; the card's changes made \
         before the first Play are kept for it",
        early.as_ref().is_ok_and(|a| a["levels"] == json!([]))
            && played.as_ref().is_ok_and(|a| a["levels"].as_array().map(Vec::len) == Some(2))
            && state.is_some()
            && blocks
            && heard.opens() == 1,
        &(&early, &played, heard.opens()),
    );
    c.check(
        "listen: the first Play of the music answers once the music is made and sounds: the page's “In progress…” lasts \
         as long as its request",
        heard.loudest() > 0.0,
        &heard.loudest(),
    );
    ask(&t, "audio_set", json!({ "source": "tone", "tone_hz": 1000 })).unwrap();
    let marked = t.events.wait_for("audio-marker", testkit::seconds(5.0), |p| p["hz"] == 1000.0);
    ask(&t, "audio_stop", json!({})).unwrap();
    let stopped = t.events.of("audio-state").last().cloned();
    let unmarked = t.events.of("audio-marker").last().cloned();
    c.check(
        "listen: while a tone plays the graph's marker is at its frequency; Stop closes the stream, the page hears it \
         stopped and the marker goes",
        marked.is_some()
            && stopped == Some(json!({ "playing": false, "error": null }))
            && unmarked == Some(json!({ "hz": null }))
            && heard.wait_for_ends(1, testkit::seconds(5.0)),
        &(marked, stopped, unmarked),
    );
    let again = ask(&t, "audio_play", json!({}));
    c.check(
        "listen: Play again opens a new stream",
        again.is_ok() && heard.wait_for_blocks(heard.blocks() + 2, testkit::seconds(5.0)) && heard.opens() == 2,
        &(again, heard.opens()),
    );
    c.done();
}

#[test]
fn a_stop_while_the_sound_is_made() {
    let mut c = testkit::checks();
    let (t, heard) = with_sound("a stop while the sound is made", StandIn::default());
    let played = std::thread::scope(|threads| {
        let play =
            threads.spawn(|| ask(&t, "audio_play", json!({ "source": "music", "versions": versions(json!([])) })));
        // (the card's rate is asked for first, then the music is made: Stop comes in that time, as when the window
        // goes to the tray)
        let end = std::time::Instant::now() + testkit::seconds(5.0);
        while heard.rate_asks() == 0 && std::time::Instant::now() < end {
            std::thread::yield_now();
        }
        let asked = heard.rate_asks() > 0;
        ask(&t, "audio_stop", json!({})).unwrap();
        (asked, play.join().unwrap())
    });
    c.check(
        "listen: Stop while Play still makes its sound: nothing sounds, not for a moment",
        played.0 && played.1.is_ok() && heard.opens() == 0 && t.events.of("audio-state").is_empty(),
        &(&played, heard.opens(), t.events.of("audio-state")),
    );
    let again = ask(&t, "audio_play", json!({}));
    c.check("listen: the next Play plays it", again.is_ok() && heard.opens() == 1, &(again, heard.opens()));
    c.done();
}

#[test]
fn the_tone_within_what_the_card_plays() {
    let mut c = testkit::checks();
    let mut seen = Vec::new();
    for (rate, top) in [(Ok(16000), 7999.0), (Ok(32000), 15999.0), (Ok(48000), 20000.0), (Err(String::new()), 20000.0)]
    {
        let (t, _) = with_sound("tone's top", StandIn { rate, ..StandIn::default() });
        let marker = |hz: f64| t.events.wait_for("audio-marker", testkit::seconds(5.0), |p| p["hz"] == hz).is_some();
        // (Listen as it opens: the card isn't asked its rate yet)
        let early = ask(&t, "audio_set", json!({ "source": "tone", "tone_hz": 25000 })).unwrap_or_default();
        let played = ask(&t, "audio_play", json!({})).unwrap_or_default();
        let marked = marker(top);
        let lower = ask(&t, "audio_set", json!({ "tone_hz": 632.5 })).unwrap_or_default();
        let follows = marker(632.5);
        let lowest = ask(&t, "audio_set", json!({ "tone_hz": 3 })).unwrap_or_default();
        let again = ask(&t, "audio_play", json!({ "tone_hz": 19999.5 })).unwrap_or_default();
        ask(&t, "audio_stop", json!({})).unwrap();
        let highest = t.events.of("audio-marker").iter().filter_map(|p| p["hz"].as_f64()).fold(0.0, f64::max);
        let tone = |a: &serde_json::Value| (a["tone_hz"].as_f64(), a["tone_top"].as_f64());
        let ok = tone(&early) == (Some(20000.0), Some(20000.0))
            && early["levels"] == json!([])
            && tone(&played) == (Some(top), Some(top))
            && marked
            && tone(&lower) == (Some(632.5), Some(top))
            && follows
            && tone(&lowest) == (Some(20.0), Some(top))
            && tone(&again) == (Some(top.min(19999.5)), Some(top))
            && highest <= top;
        seen.push((ok, top, tone(&early), tone(&played), marked, tone(&lower), follows, tone(&lowest), tone(&again)));
    }
    c.check(
        "listen: the tone never goes above the card's top (half its rate less 1 Hz, at most 20 kHz: cards of 16, 32 and \
         48 kHz, and one that can't be asked): the answer gives the tone as it plays and the top, and the graph's marker \
         is at the tone that plays",
        seen.iter().all(|s| s.0),
        &seen,
    );
    c.done();
}

#[test]
fn play_starts_the_sound_from_its_start() {
    let mut c = testkit::checks();
    let (t, _) = with_sound("from the start", StandIn::default());
    let marks = |from: usize| -> Vec<f64> {
        t.events.of("audio-marker").iter().skip(from).filter_map(|p| p["hz"].as_f64()).collect()
    };
    ask(&t, "audio_play", json!({ "source": "sweep" })).unwrap();
    let up = t.events.wait_for("audio-marker", testkit::seconds(5.0), |p| p["hz"].as_f64().is_some_and(|hz| hz > 28.0));
    ask(&t, "audio_stop", json!({})).unwrap();
    let seen = t.events.of("audio-marker").len();
    ask(&t, "audio_play", json!({})).unwrap();
    let end = std::time::Instant::now() + testkit::seconds(5.0);
    while marks(seen).is_empty() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let again = marks(seen).first().copied();
    ask(&t, "audio_stop", json!({})).unwrap();
    let up = up.and_then(|p| p["hz"].as_f64());
    c.check(
        "listen: Play after Stop starts the sound from its start (the sweep from 20 Hz again), with no sound named the \
         last one",
        up.zip(again).is_some_and(|(up, again)| (20.0..up).contains(&again)),
        &(up, again),
    );
    c.done();
}

#[test]
fn a_stream_that_stops_by_itself() {
    let mut c = testkit::checks();
    let (t, heard) = with_sound("stream ends", StandIn { ends_after: Some(4), ..StandIn::default() });
    ask(&t, "audio_play", json!({ "source": "pink", "versions": versions(json!([])) })).unwrap();
    let ended = t.events.wait_for("audio-state", testkit::seconds(5.0), |p| p["playing"] == false);
    let again = ask(&t, "audio_play", json!({}));
    c.check(
        "listen: a stream that stops by itself (the device unplugged) is closed by the poll, the page hears it stopped, \
         and the next Play opens a new one",
        ended.is_some() && again.is_ok() && heard.opens() == 2,
        &(ended, again, heard.opens()),
    );
    ask(&t, "audio_stop", json!({})).unwrap();
    let (t2, _) =
        with_sound("no device", StandIn { refuse: Some("No default output device".to_owned()), ..StandIn::default() });
    let refused = ask(&t2, "audio_play", json!({ "source": "music" }));
    c.check(
        "listen: a device that can't be opened is said in Listen's words, and nothing plays",
        refused.as_ref().err().map(String::as_str) == Some("Couldn't open playback device: No default output device")
            && t2.events.of("audio-state").is_empty(),
        &refused,
    );
    let no_file = ask(&t2, "audio_play", json!({ "source": "file" }));
    let no_source = ask(&with_sound("no source", StandIn::default()).0, "audio_play", json!({}));
    c.check(
        "listen: Play of your audio file with none read, or with no sound chosen, is a page's mistake in plain words",
        no_file.as_ref().err().map(String::as_str) == Some("Missing file")
            && no_source.as_ref().err().map(String::as_str) == Some("Missing source"),
        &(no_file, no_source),
    );
    c.done();
}

#[test]
fn levels_and_the_selected_eq() {
    let mut c = testkit::checks();
    let (t, _) = with_sound("levels", StandIn::default());
    let boost = json!([{ "type": "PK", "freq": 1000, "gain": 6, "q": 1 }]);
    let set = |same: bool| {
        ask(&t, "audio_play", json!({ "source": "pink", "versions": versions(boost.clone()), "same_level": same }))
            .unwrap_or_default()
    };
    let matched = set(true);
    let plain = set(false);
    c.check(
        "listen: each version's level (its button's tooltip): without Same level each is turned down by its own highest \
         boost, EQ off at 0 dB; with it EQ off is turned down too, to the boosted EQ's loudness",
        level(&plain, "off") == Some(0.0)
            && level(&plain, "sel").is_some_and(|d| (d + 6.0).abs() < 0.05)
            && level(&matched, "off").is_some_and(|d| d < -1.0)
            && level(&matched, "sel").is_some_and(|d| (d + 6.0).abs() < 0.05),
        &(&matched, &plain),
    );
    let edited = studio::eq::call(
        &t.studio,
        "eq_edit",
        json!({ "filters": [{ "type": "PK", "freq": 1000, "gain": 3, "q": 1 }, { "type": "PK", "freq": 4000, "gain": 9, "q": 2, "enabled": false }] }),
    );
    let after = ask(&t, "audio_set", json!({})).unwrap_or_default();
    c.check(
        "listen: what plays follows the EQ as you edit it: the Selected EQ takes the edit's switched-on filters",
        edited.is_ok_and(|e| e["live"].is_null()) && level(&after, "sel").is_some_and(|d| (d + 3.0).abs() < 0.05),
        &after,
    );
    ask(&t, "audio_stop", json!({})).unwrap();
    c.done();
}

/// One filter at 1 kHz with this gain.
fn peak(gain: i32) -> serde_json::Value {
    json!([{ "type": "PK", "freq": 1000, "gain": gain, "q": 1 }])
}

#[test]
fn an_edit_before_the_first_play() {
    let mut c = testkit::checks();
    let (t, _) = with_sound("edit before play", StandIn::default());
    ask(&t, "audio_set", json!({ "versions": versions(peak(6)), "chosen": "sel", "same_level": false })).unwrap();
    ask(&t, "eq_edit", json!({ "filters": peak(3) })).unwrap();
    let played = ask(&t, "audio_play", json!({ "source": "pink" })).unwrap_or_default();
    ask(&t, "audio_stop", json!({})).unwrap();
    c.check(
        "listen: an edit made before the first Play is what the first Play plays",
        level(&played, "sel").is_some_and(|d| (d + 3.0).abs() < 0.05),
        &played,
    );
    let (t, _) = with_sound("versions at play", StandIn::default());
    let more = |sel, other| {
        json!([{ "key": "off", "filters": [] }, { "key": "sel", "filters": peak(sel) },
               { "key": "eq2", "filters": peak(other) }])
    };
    ask(&t, "audio_set", json!({ "versions": versions(peak(6)), "same_level": false })).unwrap();
    ask(&t, "audio_play", json!({ "source": "pink", "versions": more(6, 9) })).unwrap();
    ask(&t, "eq_edit", json!({ "filters": peak(3) })).unwrap();
    let after = ask(&t, "audio_set", json!({})).unwrap_or_default();
    ask(&t, "audio_stop", json!({})).unwrap();
    c.check(
        "listen: an edit after the first Play changes the Selected EQ among the versions Play named, not those set \
         before it",
        level(&after, "sel").is_some_and(|d| (d + 3.0).abs() < 0.05)
            && level(&after, "eq2").is_some_and(|d| (d + 9.0).abs() < 0.05),
        &after,
    );
    c.done();
}

/// A WAV file of `seconds` at 48 kHz, mono, 16 bits: a square wave of 1 kHz this high (0: silence).
fn wav(seconds: u32, height: i16) -> Vec<u8> {
    let rate = 48000u32;
    let data = rate * seconds * 2;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for i in 0..rate * seconds {
        let v = if i % 48 < 24 { height } else { -height };
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}

#[test]
fn your_audio_file() {
    let mut c = testkit::checks();
    let (t, heard) = with_sound("audio file", StandIn::default());
    let good = t.folder.join("Two seconds.wav");
    let bad = t.folder.join("bad.wav");
    files::write_atomic(&good, &wav(2, 0)).unwrap();
    files::write_atomic(&bad, b"not a sound").unwrap();
    let read = ask(&t, "audio_open_file", json!({ "path": good.to_string_lossy() }));
    let refused = ask(&t, "audio_open_file", json!({ "path": bad.to_string_lossy() }));
    let missing = ask(&t, "audio_open_file", json!({ "path": 5 }));
    c.check(
        "listen: your audio file read says its length (\"<name> (N s, loops)\"); one that can't be read says so in \
         Listen's words",
        read == Ok(
            json!({ "name": "Two seconds.wav", "words": "Two seconds.wav (2 s, loops)", "read": true, "seconds": 2.0 }),
        ) && refused
            == Ok(json!({ "name": "bad.wav", "words": "Couldn't read bad.wav. Use an MP3, FLAC, WAV, or OGG file.",
                              "read": false, "seconds": null }))
            && missing.as_ref().err().map(String::as_str) == Some("Missing path"),
        &(&read, &refused, &missing),
    );
    let played = ask(&t, "audio_play", json!({ "source": "file", "versions": versions(json!([])) }));
    c.check(
        "listen: your audio file plays once read",
        played.is_ok() && heard.wait_for_blocks(2, testkit::seconds(5.0)),
        &played,
    );
    ask(&t, "audio_stop", json!({})).unwrap();
    c.done();
}

#[test]
fn your_audio_file_chosen_before_it_is_read() {
    // (Listen opened with "Your audio file…" kept as its sound: the card's settings come first, the file after)
    let mut c = testkit::checks();
    let settings = json!({ "source": "file", "versions": versions(peak(6)), "chosen": "sel", "volume": -60,
                           "same_level": false });
    // (half of full scale at -60 dB is 0.0005: at the engine's own -24 dB it would be 0.03, with no version 0)
    let as_set = |heard: &audio::device::Heard, levels: &serde_json::Value| {
        heard.wait_for_blocks(5, testkit::seconds(5.0))
            && (0.0002..0.001).contains(&heard.loudest())
            && level(levels, "sel").is_some_and(|d| (d + 6.0).abs() < 0.05)
    };
    let (t, heard) = with_sound("file chosen first", StandIn::default());
    let good = t.folder.join("Two seconds.wav").to_string_lossy().into_owned();
    files::write_atomic(std::path::Path::new(&good), &wav(2, 16384)).unwrap();
    let early = ask(&t, "audio_set", settings.clone());
    let unread = ask(&t, "audio_play", json!({}));
    let read = ask(&t, "audio_open_file", json!({ "path": good }));
    let played = ask(&t, "audio_play", json!({})).unwrap_or_default();
    c.check(
        "listen: your audio file chosen as the sound before one is read: the volume, the version heard, Same level and \
         the versions set with it are kept, and Play (which first asks for a file) plays the file as they say",
        early.is_ok()
            && unread.as_ref().err().map(String::as_str) == Some("Missing file")
            && read.as_ref().is_ok_and(|r| r["read"] == true)
            && as_set(&heard, &played),
        &(&early, &unread, &read, &played, heard.loudest()),
    );
    ask(&t, "audio_stop", json!({})).unwrap();

    let (t, heard) = with_sound("file chosen after a bad one", StandIn::default());
    let bad = t.folder.join("bad.wav");
    files::write_atomic(&bad, b"not a sound").unwrap();
    ask(&t, "audio_open_file", json!({ "path": bad.to_string_lossy() })).unwrap();
    let set = ask(&t, "audio_set", settings);
    ask(&t, "audio_open_file", json!({ "path": good })).unwrap();
    let played = ask(&t, "audio_play", json!({})).unwrap_or_default();
    c.check(
        "listen: the same after a file that couldn't be read: the settings with your audio file are taken, and the next \
         file plays as they say",
        set.is_ok() && as_set(&heard, &played),
        &(&set, &played, heard.loudest()),
    );
    ask(&t, "audio_stop", json!({})).unwrap();

    let (t, _) = with_sound("file chosen while a tone plays", StandIn::default());
    let marks = || t.events.of("audio-marker").iter().map(|p| p["hz"].clone()).collect::<Vec<_>>();
    ask(&t, "audio_play", json!({ "source": "tone", "tone_hz": 1000 })).unwrap();
    let tone = t.events.wait_for("audio-marker", testkit::seconds(5.0), |p| p["hz"] == 1000.0).is_some();
    let chosen = ask(&t, "audio_set", json!({ "source": "file" }));
    ask(&t, "audio_open_file", json!({ "path": good })).unwrap();
    let file = t.events.wait_for("audio-marker", testkit::seconds(5.0), |p| p["hz"].is_null()).is_some();
    let playing = t.events.of("audio-state");
    c.check(
        "listen: your audio file chosen while another sound plays: that sound goes on until a file is read, then the \
         file plays",
        tone && chosen.is_ok() && file && playing == [json!({ "playing": true, "error": null })],
        &(chosen, marks(), playing),
    );
    ask(&t, "audio_stop", json!({})).unwrap();

    let (t, _) = with_sound("another sound chosen again", StandIn::default());
    ask(&t, "audio_set", json!({ "source": "file" })).unwrap();
    ask(&t, "audio_set", json!({ "source": "tone", "tone_hz": 500 })).unwrap();
    ask(&t, "audio_open_file", json!({ "path": good })).unwrap();
    ask(&t, "audio_play", json!({})).unwrap();
    let tone = t.events.wait_for("audio-marker", testkit::seconds(5.0), |p| p["hz"] == 500.0);
    c.check("listen: another sound chosen before the file is read stays the sound", tone.is_some(), &tone);
    ask(&t, "audio_stop", json!({})).unwrap();
    c.done();
}

struct Fixed;

impl PlayingEq for Fixed {
    fn device_eq(&self) -> Option<DeviceEq> {
        Some(DeviceEq { key: "k".into(), device: "d".into(), words: "w".into(), off_words: "o".into() })
    }
}

#[test]
fn the_playing_device_s_own_eq() {
    use switcher::devices::ACTIVE;
    use switcher::{Apo, Endpoint, StandIn as Devices, Switcher};
    let mut c = testkit::checks();
    let (t, _) = studio("device eq");
    let none = ask(&t, "audio_device_eq", json!({}));
    t.studio.put(Arc::new(DeviceEqs(Arc::new(Fixed))));
    let asked = ask(&t, "audio_device_eq", json!({}));
    c.check(
        "listen: the playing device's own EQ is asked of the switcher's owner (none without one)",
        none == Ok(json!(null)) && asked.as_ref().is_ok_and(|a| a["words"] == "w"),
        &(none, asked),
    );
    let conf = t.folder.join("apo").join("config");
    files::make_folder(&conf).unwrap();
    files::write_atomic(&conf.join("config.txt"), testkit::apo::CONFIG).unwrap();
    files::write_atomic(&conf.join("EarPods.txt"), testkit::apo::EARPODS).unwrap();
    let devices = Devices::new(vec![Endpoint::new("{5}", "Headset", "EarPods", ACTIVE, true)], Some("{5}"));
    let mut sw =
        Switcher::new(&t.folder.join("settings.json"), Apo::new(Some(conf.clone()), None), Box::new(devices)).unwrap();
    let key = sw.playing_key().map(str::to_owned).unwrap_or_default();
    let pid = sw.import_profile(&conf.join("EarPods.txt"), Some("Bass boost")).unwrap();
    sw.add_to_device(&key, &pid, true, None, false).unwrap();
    let not_in_apo = studio::listen::device_eq_of(&sw);
    sw.add_to_apo(false).unwrap();
    let on = studio::listen::device_eq_of(&sw);
    sw.on_onoff();
    let off_for_now = studio::listen::device_eq_of(&sw);
    let device = switcher::shown(sw.playing().1);
    // (Equalizer APO on another device only: the EQ chosen here can't play)
    sw.on_onoff();
    let settings = sw.path().to_owned();
    drop(sw);
    let devices = Devices::new(vec![Endpoint::new("{5}", "Headset", "EarPods", ACTIVE, false)], Some("{5}"));
    let sw = Switcher::new(&settings, Apo::new(Some(conf.clone()), None), Box::new(devices)).unwrap();
    let not_on_device = (sw.eq_name(&key), studio::listen::device_eq_of(&sw));
    c.check(
        "listen: the warning of the playing device's own EQ, in today's words, only while it is on and APO's \
         config.txt has AutoEQ Studio's line and APO is on the device (not while it is off for now)",
        not_in_apo.is_none()
            && on.as_ref().is_some_and(|d| {
                d.key == key
                    && d.words
                        == format!(
                            "{device} has “Bass boost” active, which also affects the sound you hear in Listen. \
                             Disable it while comparing."
                        )
                    && d.off_words == format!("Turned off EQ for {device}. Re-enable it in Devices or the system tray.")
            })
            && off_for_now.is_none()
            && not_on_device == (Some("Bass boost".to_owned()), None),
        &(not_in_apo, on, off_for_now, not_on_device),
    );
    c.done();
}
