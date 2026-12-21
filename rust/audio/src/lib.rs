//! AutoEQ Studio's audio: Listen's sound, as the Python app 1.7.17 made it (ui\audio.py and the sound part of
//! ui\listen.py).
//!
//! - `engine`: the test sounds (Music (short loop), Pink noise, White noise, the sweep, the tone), each version
//!   (EQ off, the Selected EQ, the EQs to compare) through its own filters all the time, the switch's fade, a changed
//!   version's crossfade, Same level, the volume's glide and the marker frequency. Its `Renderer` makes the sound on
//!   the sound card's thread and never waits on a lock there; `Engine::render` makes it without a sound card.
//! - `files`: "Your audio file…" read whole (MP3, FLAC, WAV, Ogg Vorbis, Opus, AIFF, CAF) as 1.7.17 read it, its
//!   front left and right at the card's rate, and the file row's choices and words.
//! - `device`: the sound card, Windows' default output device in WASAPI shared mode, opened on a thread of its own;
//!   Play, Stop's fade and close, a stream that stops by itself, and the silent stand-in that tests use.

pub mod device;
pub mod engine;
pub mod files;

pub use engine::{Engine, Frames, Kind, Renderer, Source, Version, VersionLevel};
