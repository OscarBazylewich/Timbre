//! Reading with little memory left, under this binary's own cap (tests\common\capped.rs): a sound too big for the
//! memory left is a reading failure, as 1.7.17's MemoryError was ("Couldn't read <name>. …" on Listen's file row),
//! never the end of the program; and a damaged length makes no room past what the file can hold.

mod common;

use common::capped::{self, Capped};
use common::file;
use s3_audio::files::{self, NOT_ENOUGH_MEMORY, OPUS_WAY};

#[global_allocator]
static MEMORY: Capped = Capped;

/// A PCM WAV file (8-bit samples are unsigned, 16-bit signed): a saw of `frames` frames.
fn wav(rate: u32, bits: u16, frames: usize) -> Vec<u8> {
    let width = usize::from(bits / 8);
    let data = frames * width;
    let mut b = [b"RIFF".as_slice(), &(36 + data as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes()].concat();
    // (PCM, 1 channel, the rate, bytes a second, bytes a frame, bits)
    b.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
    b.extend(rate.to_le_bytes().into_iter().chain((rate * u32::from(bits / 8)).to_le_bytes()));
    b.extend([bits / 8, bits].iter().flat_map(|v| v.to_le_bytes()));
    b.extend(b"data".iter().copied().chain((data as u32).to_le_bytes()));
    b.extend((0..frames).flat_map(|i| {
        let v = (i % 200) as u8;
        if width == 1 { vec![v] } else { (i16::from(v) * 100 - 10_000).to_le_bytes().to_vec() }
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
    let bytes = wav(8000, 8, 2_000_000);
    needs_more_than("decoding", 8 << 20, 24 << 20, || {
        files::decode_bytes(bytes.clone(), Some("wav"), OPUS_WAY).map(|s| s.frames.len())
    });
    // 200,000 frames at 8,000 Hz (1.6 MB decoded) are 1,200,000 at 48 kHz (9.6 MB): the result's room fails
    let bytes = wav(8000, 16, 200_000);
    needs_more_than("resampling", 6 << 20, 24 << 20, || {
        files::decode_bytes(bytes.clone(), Some("wav"), OPUS_WAY)
            .and_then(|s| files::to_rate(&s, 48000))
            .map(|f| f.len())
    });
    // 3 s of Opus (144,000 frames, 1.15 MB)
    let opus = std::fs::read(file("opus-48000-2.opus")).unwrap();
    needs_more_than("decoding Opus", 512 << 10, 4 << 20, || {
        files::decode_bytes(opus.clone(), Some("opus"), OPUS_WAY).map(|s| s.frames.len())
    });
    // the same sound at the card's own rate, handed on as a copy
    let sound = files::decode(&file("opus-48000-2.opus")).unwrap();
    needs_more_than("the copy at the card's rate", 512 << 10, 4 << 20, || {
        files::to_rate(&sound, 48000).map(|f| f.len())
    });
}

#[test]
fn a_damaged_length_makes_no_room_past_what_the_file_can_hold() {
    // (room for the length the file states is made before the first packet; a damaged length states hundreds of
    // millions of frames, and room for 2^26 of them (512 MB) was asked for. The reading is capped at 64 MB, so a
    // larger ask is refused and only counted)
    let _one = capped::one_at_a_time();
    let read = |bytes: Vec<u8>, extension| {
        capped::largest_asked();
        let sound = capped::budget(64 << 20, || files::decode_bytes(bytes, Some(extension), OPUS_WAY)).unwrap();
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
