//! Spike S4: Windows' text reader (Windows.Media.Ocr) from Rust, as 1.7.17's tracer uses it (app\ui\ocr.py): the
//! words in an RGB picture, each with its box in the picture's pixels (DECISION.md).
//!
//! - `Reader<E>`: ocr.words' rules over one engine: one read at a time, a picture under 40 px padded with its edge
//!   colour, RGB given as BGRA. It answers base's `TextReader`, as rust\winsys will.
//! - `Windows`: the engine that is Windows' own reader (made at the first read and kept; asked again while Windows
//!   has none), and its errors in the words 1.7.17 showed. `windows_reader()` is the two together.
//! - `region`: the tracer's read_region (trace_core.py) with SciPy's zoom of order 1, byte for byte. It is R20's; it
//!   is here to show that the parts 1.7.17 gave the reader are made again exactly, so the words are the same.

pub mod region;
mod winrt;

use std::sync::{Mutex, PoisonError};

pub use base::text_reader::{ReadError, TextReader, Word};
pub use winrt::{Windows, python_words, word_of};

/// ocr.py's words when Windows has no text reader for the languages of the user's profile.
pub const UNAVAILABLE: &str = "Windows OCR unavailable. In Windows Settings > Time & language > Language, add English \
                               with Optical character recognition.";

/// The fewest pixels a side is given to Windows with. Windows refuses no smaller picture, but read no word in one
/// (measured: the sample graph's "90" label, 36 x 24 px, read as nothing; padded to 40 x 40, read as "90").
pub const SMALLEST: usize = 40;

/// What reads one picture: Windows' reader, or a stand-in in tests.
pub trait Engine: Send + Sync {
    /// The words of a BGRA picture (4 bytes a pixel, alpha 255, rows from the top), in the engine's order (Windows:
    /// line by line, then word by word), white space off each word's ends, words of only white space left out.
    /// `Reader` never calls it twice at the same time.
    fn read(&self, bgra: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError>;
}

/// ocr.words: the rules around each read. The app makes one and shares it (an Arc): its lock is what keeps one read
/// at a time.
pub struct Reader<E: Engine> {
    engine: E,
    // (an engine of Windows does one read at a time: a second one at the same time, from another thread, fails with
    // "Another RecognizeAsync operation is already running!": measured from Python and from here)
    one: Mutex<()>,
}

impl<E: Engine> Reader<E> {
    pub fn new(engine: E) -> Self {
        Reader { engine, one: Mutex::new(()) }
    }

    pub fn engine(&self) -> &E {
        &self.engine
    }
}

impl<E: Engine> TextReader for Reader<E> {
    fn words(&self, rgb: &[u8], width: u32, height: u32) -> Result<Vec<Word>, ReadError> {
        let (w, h) = (width as usize, height as usize);
        if w.checked_mul(h).and_then(|n| n.checked_mul(3)) != Some(rgb.len()) {
            return Err(ReadError::Failed(format!(
                "a picture of {w} x {h} pixels has {} bytes, not {}",
                w as u128 * h as u128 * 3,
                rgb.len()
            )));
        }
        if w == 0 || h == 0 {
            // (no pixel, no word; the tracer never asks: its parts are 8 px or more)
            return Ok(Vec::new());
        }
        let (bgra, pw, ph) = padded_bgra(rgb, w, h);
        let _one = self.one.lock().unwrap_or_else(PoisonError::into_inner);
        self.engine.read(&bgra, pw, ph)
    }
}

/// The reader the app uses: Windows' own, with the user's languages.
pub fn windows_reader() -> Reader<Windows> {
    Reader::new(Windows::new())
}

/// An RGB picture of w x h pixels (each at least 1) as Windows takes it: BGRA with alpha 255, at least `SMALLEST`
/// pixels each way. The rows and columns added go at the bottom and the right and repeat the last ones (NumPy's pad,
/// mode "edge", as ocr.py pads), so the words' boxes stay where they were.
pub fn padded_bgra(rgb: &[u8], w: usize, h: usize) -> (Vec<u8>, usize, usize) {
    let (pw, ph) = (w.max(SMALLEST), h.max(SMALLEST));
    let mut out = vec![[0u8; 4]; pw * ph];
    for (y, line) in out.chunks_exact_mut(pw).enumerate() {
        let row = rgb[y.min(h - 1) * w * 3..][..w * 3].as_chunks::<3>().0;
        for (to, [r, g, b]) in line.iter_mut().zip(row) {
            *to = [*b, *g, *r, 255];
        }
        let [r, g, b] = row[w - 1];
        line[w..].fill([b, g, r, 255]);
    }
    (out.into_flattened(), pw, ph)
}
