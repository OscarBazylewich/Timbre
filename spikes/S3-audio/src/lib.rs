//! Spike S3: Listen's audio files and the playback device, as rust\audio's R19 will build them (plan 3.3, S3;
//! DECISION.md has the numbers and the rules).
//!
//! - `files`: "Your audio file…" read whole as 1.7.17's ui\audio.read_file reads it: the first two channels (front
//!   left and right; mono in both ears), resampled to the sound card's rate. symphonia reads MP3, FLAC, WAV, Ogg
//!   Vorbis and AIFF; Opus comes out of symphonia's Ogg reader and is decoded by libopus (the opus crate;
//!   opus-decoder was measured too); rubato resamples.
//! - `device`: Windows' default playback device in WASAPI shared mode through cpal, and a silent stand-in with the
//!   same shape for tests. Nothing here makes a sound: the device is opened only by a test that is never run without
//!   the owner's yes, and it plays silence.

pub mod device;
pub mod files;
