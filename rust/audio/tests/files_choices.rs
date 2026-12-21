//! Listen's file row (EW-L12, EW-L13): its words, the file chosen last winning over one still loading, and a
//! reading that panics taken as a reading that failed.

mod files_common;

use audio::files::{self, Choices};
use files_common::file;
use testkit::checks;

#[test]
fn the_file_row_s_words() {
    let mut c = checks();
    c.check(
        "listen: the file row says \"<name> (loading…)\" while the file is read",
        files::loading_words("song.flac") == "song.flac (loading…)",
        &files::loading_words("song.flac"),
    );
    // (Python's round(): half to even, so 2.5 s is "2 s" and 3.5 s "4 s")
    let said: Vec<String> =
        [(0, 48000.0), (71_999, 48000.0), (120_000, 48000.0), (168_000, 48000.0), (441_000, 44100.0)]
            .iter()
            .map(|&(frames, rate)| files::loaded_words("a.wav", frames, rate))
            .collect();
    c.check(
        "listen: a file read is \"<name> (N s, loops)\", N rounded as Python rounds (2.5 s is 2 s)",
        said == [
            "a.wav (0 s, loops)",
            "a.wav (1 s, loops)",
            "a.wav (2 s, loops)",
            "a.wav (4 s, loops)",
            "a.wav (10 s, loops)",
        ],
        &said,
    );
    c.check(
        "listen: a file that can't be read is \"Couldn't read <name>. Use an MP3, FLAC, WAV, or OGG file.\"",
        files::refused_words("notes.txt") == "Couldn't read notes.txt. Use an MP3, FLAC, WAV, or OGG file.",
        &files::refused_words("notes.txt"),
    );
}

#[test]
fn a_file_chosen_while_another_loads_wins() {
    let mut c = checks();
    let choices = Choices::default();
    let (stereo, mono) = (file("ogg-vorbis-44100-2.ogg"), file("wav-pcm24-48000-1.wav"));
    // (the first reading ends after the second choice: it is dropped, as 1.7.17's done() dropped it)
    let first = choices.choose();
    let second = choices.clone().choose();
    let dropped = first.read(&stereo, 48000);
    let kept = second.read(&mono, 48000);
    c.check(
        "listen: a second file chosen while one loads wins (the first one's reading is dropped)",
        dropped.is_none() && kept.as_ref().is_some_and(|k| k.name == "wav-pcm24-48000-1.wav"),
        &(dropped.map(|d| d.name), kept.as_ref().map(|k| &k.name)),
    );
    let frames = kept.as_ref().and_then(|k| k.sound.as_ref().ok()).map(|f| f.as_slice()).unwrap_or_default();
    c.check(
        "listen: a mono file plays in both ears, at the card's rate, and its row says its length",
        frames.len() == 36_000
            && frames.iter().all(|f| f[0] == f[1])
            && kept.as_ref().map(|k| k.words(48000.0)).as_deref() == Some("wav-pcm24-48000-1.wav (1 s, loops)"),
        &(frames.len(), kept.as_ref().map(|k| k.words(48000.0))),
    );
    // (a choice whose reading ends before the next choice keeps its result; resampled to a card at 44.1 kHz)
    let third = choices.choose();
    let read = third.read(&stereo, 44100);
    c.check(
        "listen: a file read with no other chosen meanwhile is used, at the card's rate",
        read.as_ref().is_some_and(|r| r.sound.as_ref().is_ok_and(|f| f.len() == 132_300))
            && read.as_ref().map(|r| r.words(44100.0)).as_deref() == Some("ogg-vorbis-44100-2.ogg (3 s, loops)"),
        &read.as_ref().map(|r| (r.words(44100.0), r.sound.as_ref().map(|f| f.len()))),
    );
    let text = choices.choose().read(&file("text.mp3"), 48000);
    c.check(
        "listen: a file that can't be read gives the row's words and the reason for the log",
        text.as_ref().is_some_and(|t| {
            t.sound.is_err() && t.words(48000.0) == "Couldn't read text.mp3. Use an MP3, FLAC, WAV, or OGG file."
        }),
        &text.map(|t| (t.words(48000.0), t.sound.err())),
    );
}

/// A WAVEX file of `channels` 16-bit channels at 8 kHz, its channel mask 0, holding 4 silent frames.
fn wavex(channels: u16) -> Vec<u8> {
    let block = channels * 2;
    let data = vec![0u8; 4 * usize::from(block)];
    // (PCM's sub-format: KSDATAFORMAT_SUBTYPE_PCM)
    let pcm = [1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71];
    let mut fmt = Vec::new();
    fmt.extend([0xFFFEu16, channels].iter().flat_map(|v| v.to_le_bytes()));
    fmt.extend([8000u32, 8000 * u32::from(block)].iter().flat_map(|v| v.to_le_bytes()));
    fmt.extend([block, 16, 22, 16].iter().flat_map(|v| v.to_le_bytes()));
    fmt.extend(0u32.to_le_bytes().iter().chain(&pcm));
    let body = [b"WAVEfmt ".as_slice(), &(fmt.len() as u32).to_le_bytes(), &fmt, b"data"].concat();
    let body = [body.as_slice(), &(data.len() as u32).to_le_bytes(), &data].concat();
    [b"RIFF".as_slice(), &(body.len() as u32).to_le_bytes(), &body].concat()
}

#[test]
fn a_reading_that_stops_with_a_panic_is_a_file_that_couldn_t_be_read() {
    // (symphonia 0.6.1 stops on a WAVEX file of 32 channels or more where overflow checks are on, as in every test
    // build: "attempt to shift left with overflow", spike S3; without them it refuses the file. Either way the row
    // says "Couldn't read …" and the app goes on)
    let mut c = checks();
    let folder = testkit::session().folder("a WAVEX file of 32 channels");
    let path = folder.join("32 channels.wav");
    base::files::write_atomic(&path, &wavex(32)).expect("the test file written");
    let read = Choices::default().choose().read(&path, 48000);
    let why = read.as_ref().and_then(|r| r.sound.as_ref().err()).cloned().unwrap_or_default();
    c.check(
        "listen: a reading that stops with a panic is a file that couldn't be read, and the app goes on",
        read.as_ref()
            .is_some_and(|r| r.words(48000.0) == "Couldn't read 32 channels.wav. Use an MP3, FLAC, WAV, or OGG file.")
            && (!cfg!(debug_assertions) || why.starts_with("the reading stopped: attempt to shift left with overflow")),
        &why,
    );
}
