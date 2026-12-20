//! Spike S8 (plan 3.3): a picture read as 1.7.17's tracer reads it with Qt 6.11, using the image crate 0.25.10.
//! DECISION.md says what was tried, the numbers and the rules R20 follows; tests\against_qt.rs checks every
//! recorded case (qt\records.json, recorded by record_pictures.py).

pub mod qt;
pub mod read;

pub use read::{CANT_READ, MAX_PIXELS, Picture, QtFormat, Refusal, name_and_jpeg, read, scaled_size};

/// 1.7.17's same-picture mark (trace_window.picture_mark): the size and two checksums of the RGB bytes, CRC-32
/// and Adler-32, as Python's zlib gives them.
pub fn picture_mark(p: &Picture) -> (usize, usize, u32, u32) {
    let mut adler = adler2::Adler32::new();
    adler.write_slice(&p.rgb);
    (p.width, p.height, crc32fast::hash(&p.rgb), adler.checksum())
}
