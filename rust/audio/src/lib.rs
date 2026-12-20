//! AutoEQ Studio's audio: Listen's sound, as the Python app 1.7.17 made it (ui\audio.py and the sound part of
//! ui\listen.py).
//!
//! - `engine`: the test sounds (Music (short loop), Pink noise, White noise, the sweep, the tone), each version
//!   (EQ off, the Selected EQ, the EQs to compare) through its own filters all the time, the switch's fade, a changed
//!   version's crossfade, Same level, the volume's glide and the marker frequency. Its `Renderer` makes the sound on
//!   the sound card's thread and never waits on a lock there; `Engine::render` makes it without a sound card.

pub mod engine;

pub use engine::{Engine, Frames, Kind, Renderer, Source, Version, VersionLevel};
