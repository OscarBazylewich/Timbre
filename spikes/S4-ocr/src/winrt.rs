//! Windows' own text reader through the windows crate: ocr.py's _get_engine and _read.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::core::{Error, HRESULT, HSTRING};

use crate::{Engine, ReadError, UNAVAILABLE, Word};

/// Windows' reader. Its engine is made at the first read and kept (making one takes under a millisecond, measured).
/// While Windows has no reader for the languages, each read asks again, as ocr.py does: a language added meanwhile
/// counts at the next read.
pub struct Windows {
    made: Mutex<Option<OcrEngine>>,
    // (None: the languages of the user's profile, the app's way; a tag: one language, for a check of the words said
    // when Windows has no reader for it)
    language: Option<HSTRING>,
    asked: AtomicUsize,
}

impl Windows {
    pub fn new() -> Self {
        Windows { made: Mutex::new(None), language: None, asked: AtomicUsize::new(0) }
    }

    /// A reader for one language (a BCP-47 tag such as "en-US"). Windows has none for most tags: then each read says
    /// UNAVAILABLE, as on a PC without a reader.
    pub fn for_language(tag: &str) -> Self {
        Windows { made: Mutex::new(None), language: Some(HSTRING::from(tag)), asked: AtomicUsize::new(0) }
    }

    /// How many times Windows was asked for an engine.
    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }

    /// The engine, made now if there is none yet.
    pub fn engine(&self) -> Result<OcrEngine, ReadError> {
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(engine) = made.as_ref() {
            return Ok(engine.clone());
        }
        self.asked.fetch_add(1, Ordering::SeqCst);
        let tried = match &self.language {
            None => OcrEngine::TryCreateFromUserProfileLanguages(),
            Some(tag) => Language::CreateLanguage(tag).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)),
        };
        match tried {
            Ok(engine) => {
                *made = Some(engine.clone());
                Ok(engine)
            }
            // (Windows answered no engine: no reader for these languages. The windows crate gives that as an error
            // with no code)
            Err(e) if e.code() == HRESULT(0) => Err(ReadError::Unavailable(UNAVAILABLE.to_owned())),
            // (any other error, Windows without the reader at all say: its words, as 1.7.17 said them. Read from
            // 1.7.17's code; no such PC was tried)
            Err(e) => Err(ReadError::Failed(python_words(&e))),
        }
    }

    /// The tag of the language the engine reads (made now if needed).
    pub fn language(&self) -> Result<String, ReadError> {
        let engine = self.engine()?;
        engine.RecognizerLanguage().and_then(|l| l.LanguageTag()).map(|t| t.to_string_lossy()).map_err(failed)
    }
}

impl Default for Windows {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine for Windows {
    fn read(&self, bgra: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError> {
        let engine = self.engine()?;
        let (Ok(w), Ok(h)) = (i32::try_from(width), i32::try_from(height)) else {
            return Err(ReadError::Failed(format!("a picture of {width} x {height} pixels is too large")));
        };
        let writer = DataWriter::new().map_err(failed)?;
        writer.WriteBytes(bgra).map_err(failed)?;
        let buffer = writer.DetachBuffer().map_err(failed)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w, h).map_err(failed)?;
        let result = engine.RecognizeAsync(&bitmap).and_then(|op| op.join()).map_err(failed)?;
        let mut out = Vec::new();
        for line in result.Lines().map_err(failed)? {
            for word in line.Words().map_err(failed)? {
                let text = word.Text().map_err(failed)?.to_string_lossy();
                let r = word.BoundingRect().map_err(failed)?;
                out.extend(word_of(&text, r.X, r.Y, r.Width, r.Height));
            }
        }
        Ok(out)
    }
}

/// A word as ocr.py keeps it: white space off its ends (Python's str.strip), none when nothing else is left; its box
/// from Windows' 32-bit floats, added as 64-bit floats, as Python added them.
pub fn word_of(text: &str, x: f32, y: f32, width: f32, height: f32) -> Option<Word> {
    let text = base::words::strip(text);
    if text.is_empty() {
        return None;
    }
    let (x, y) = (f64::from(x), f64::from(y));
    Some(Word { text: text.to_owned(), x0: x, y0: y, x1: x + f64::from(width), y1: y + f64::from(height) })
}

fn failed(e: Error) -> ReadError {
    ReadError::Failed(python_words(&e))
}

/// A Windows error in the words 1.7.17 showed for it (Python's OSError from the winrt packages): "[WinError -2147024809]
/// Image dimensions are too large! Check MaxImageDimension for maximum allowed image dimensions.".
pub fn python_words(e: &Error) -> String {
    format!("[WinError {}] {}", e.code().0, e.message())
}
