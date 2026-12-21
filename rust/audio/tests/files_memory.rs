//! Reading with little memory left, under this binary's own cap (files_common\capped.rs): a sound too big for the
//! memory left is a reading failure, as 1.7.17's MemoryError was ("Couldn't read <name>. …" on Listen's file row),
//! never the end of the program; a damaged length or channel count makes no room past what the file can hold; and a
//! sound already at the card's rate is handed on, not copied (spike S3's checks, ported).

mod files_common;

use audio::files::{self, NOT_ENOUGH_MEMORY};
use files_common::capped::{self, Capped};
use files_common::file;

#[global_allocator]
static MEMORY: Capped = Capped;

/// A PCM WAV file (8-bit samples are unsigned, 16-bit signed): a saw of `frames` frames in each channel.
fn wav(rate: u32, bits: u16, channels: u16, frames: usize) -> Vec<u8> {
    let frame = channels * bits / 8;
    let data = frames * usize::from(frame);
    let mut b = [b"RIFF".as_slice(), &(36 + data as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes()].concat();
    // (PCM, the channels, the rate, bytes a second, bytes a frame, bits)
    b.extend([1u16, channels].iter().flat_map(|v| v.to_le_bytes()));
    b.extend(rate.to_le_bytes().into_iter().chain((rate * u32::from(frame)).to_le_bytes()));
    b.extend([frame, bits].iter().flat_map(|v| v.to_le_bytes()));
    b.extend(b"data".iter().copied().chain((data as u32).to_le_bytes()));
    b.extend((0..frames * usize::from(channels)).flat_map(|i| {
        let v = (i / usize::from(channels) % 200) as u8;
        if bits == 8 { vec![v] } else { (i16::from(v) * 100 - 10_000).to_le_bytes().to_vec() }
    }));
    b
}

/// `read` with `little` bytes more than are held is "not enough memory"; with `enough`, it reads (the file's bytes
/// are made before, and each try copies them).
fn needs_more_than(what: &str, little: usize, enough: usize, read: impl Fn() -> Result<usize, String>) {
    assert_eq!(capped::budget(little, &read), Err(NOT_ENOUGH_MEMORY.to_owned()), "{what} in {little} bytes");
    assert!(capped::budget(enough, &read).is_ok(), "{what} in {enough} bytes");
}

#[test]
fn a_sound_too_big_for_the_memory_left_is_a_reading_failure_not_the_end() {
    let _one = capped::one_at_a_time();
    // 2,000,000 frames of 8 bits (2 MB in the file, 16 MB decoded): growing the decoded sound fails
    let bytes = wav(8000, 8, 1, 2_000_000);
    needs_more_than("decoding", 8 << 20, 24 << 20, || {
        files::decode_bytes(bytes.clone(), Some("wav")).map(|s| s.frames.len())
    });
    // the same in stereo, music's usual case, which takes another way through the decoding: 1,000,000 frames (2 MB in
    // the file, 8 MB decoded)
    let bytes = wav(8000, 8, 2, 1_000_000);
    needs_more_than("decoding stereo", 4 << 20, 16 << 20, || {
        files::decode_bytes(bytes.clone(), Some("wav")).map(|s| s.frames.len())
    });
    // 200,000 frames at 8,000 Hz (1.6 MB decoded) are 1,200,000 at 48 kHz (9.6 MB): the result's room fails
    let bytes = wav(8000, 16, 1, 200_000);
    needs_more_than("resampling", 6 << 20, 24 << 20, || {
        files::decode_bytes(bytes.clone(), Some("wav")).and_then(|s| files::to_rate(s, 48000)).map(|f| f.len())
    });
    // 3 s of Opus (144,000 frames, 1.15 MB)
    let opus = std::fs::read(file("opus-48000-2.opus")).unwrap();
    needs_more_than("decoding Opus", 512 << 10, 4 << 20, || {
        files::decode_bytes(opus.clone(), Some("opus")).map(|s| s.frames.len())
    });
}

#[test]
fn a_sound_at_the_cards_rate_is_handed_on_not_copied() {
    // (spike S3 copied it: 13 ms and 115 MB more for 5 minutes. The same sound comes back, in the same memory, in far
    // less room than a copy's 1.15 MB: 64 KB leaves the test harness's own threads room)
    let _one = capped::one_at_a_time();
    let sound = files::decode(&file("opus-48000-2.opus")).unwrap();
    let (frames, at) = (sound.frames.len(), sound.frames.as_ptr() as usize);
    let start = capped::held();
    capped::peak_held();
    let got = capped::budget(64 << 10, || files::to_rate(sound, 48000)).expect("in 64 KB more");
    let more = capped::peak_held() - start;
    assert_eq!((got.len(), got.as_ptr() as usize), (frames, at), "the same frames in the same memory");
    assert!(frames * 8 > 1 << 20 && more < 64 << 10, "{more} bytes more held at once");
}

#[test]
fn a_damaged_channel_count_makes_no_room_for_its_channels() {
    // (an AIFF header stating 65,535 channels, the most its 16 bits hold: symphonia's decoder makes room for 1,152
    // frames of every channel before reading any sound, 75 MB in all for this file's 8-bit samples (604 MB for 64-bit
    // ones), in an allocation for each channel. More than 1,024 channels is refused before the decoder is made)
    let _one = capped::one_at_a_time();
    let mut bytes = std::fs::read(file("aiff-s8-8000-1.aiff")).unwrap();
    let comm = bytes.windows(4).position(|w| w == b"COMM").expect("the COMM chunk");
    bytes[comm + 8..comm + 10].copy_from_slice(&65535u16.to_be_bytes());
    let start = capped::held();
    capped::peak_held();
    let got = files::decode_bytes(bytes, Some("aiff"));
    let more = capped::peak_held() - start;
    assert!(got.is_err() && more < 1 << 20, "{:?}, {more} bytes more held at once", got.map(|s| s.frames.len()));
}

#[test]
fn a_damaged_length_makes_no_room_past_what_the_file_can_hold() {
    // (room for the length the file states is made before the first packet; a damaged length states hundreds of
    // millions of frames, and room for 2^26 of them (512 MB) was asked for. The reading is capped at 64 MB, so a
    // larger ask is refused and only counted)
    let _one = capped::one_at_a_time();
    let read = |bytes: Vec<u8>, extension| {
        capped::largest_asked();
        let sound = capped::budget(64 << 20, || files::decode_bytes(bytes, Some(extension))).unwrap();
        (sound.frames.len(), capped::largest_asked())
    };
    let wav = std::fs::read(file("wav-pcm16-44100-2.wav")).unwrap();
    let flac = std::fs::read(file("flac-16-44100-2.flac")).unwrap();
    // a right length: room for the sound once (8 bytes a frame), the largest thing asked for
    assert_eq!(read(wav.clone(), "wav"), (44_100, 44_100 * 8), "WAV");
    assert_eq!(read(flac.clone(), "flac"), (66_150, 66_150 * 8), "FLAC");
    // a WAV data length of 0x7FFFFFFF (536,870,911 frames of 16-bit stereo, 2.1 GB) in a file of 176 KB, and a FLAC
    // length (STREAMINFO's total, file bytes 21 to 25) 4,278,190,080 frames too long: the sound grows as read
    assert_eq!(&wav[36..40], b"data", "the data chunk's place in this file");
    let mut damaged = wav;
    damaged[40..44].copy_from_slice(&0x7FFF_FFFFu32.to_le_bytes());
    let (frames, largest) = read(damaged, "wav");
    assert!(frames == 44_100 && largest < 2 * 44_100 * 8, "WAV: {frames} frames, {largest} bytes asked for at once");
    let mut damaged = flac;
    damaged[22] = 0xFF;
    let (frames, largest) = read(damaged, "flac");
    assert!(frames == 66_150 && largest < 2 * 66_150 * 8, "FLAC: {frames} frames, {largest} bytes asked for at once");
}
