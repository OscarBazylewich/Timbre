//! What the tracer asks of a text reader: the words in a picture, each with its box (ui\ocr.py's words). winsys
//! answers it with Windows' own reader (Windows.Media.Ocr); tests give a stand-in that knows the true words.

/// A word read in a picture, its box in the picture's pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// Why no words came back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// Windows can't read text here (no text reader language installed): the words to show, and the tracer asks for
    /// the values instead.
    Unavailable(String),
    /// The read itself failed.
    Failed(String),
}

pub trait TextReader: Send + Sync {
    /// The words in an RGB picture: `width` × `height` pixels, 3 bytes each, rows from the top. It blocks while it
    /// reads (call it off the window's thread); one read at a time.
    fn words(&self, rgb: &[u8], width: u32, height: u32) -> Result<Vec<Word>, ReadError>;
}
