//! Windows' own text reader (Windows.Media.Ocr) for the tracer's axis labels, as 1.7.17's ui\ocr.py used it (spike
//! S4: the same words with the same boxes on every picture 1.7.17's tracer gave it).
//!
//! - `Reader<E>`: ocr.words' rules over one engine: one read at a time, a picture under 40 px padded with its edge
//!   colour, RGB given as BGRA. It answers base's `TextReader`. The app makes one and shares it (an Arc): its lock is
//!   what keeps one read at a time; a second reader would make a second engine, which reads at the same time.
//! - `Windows`: the engine that is Windows' own reader, made at the first read and kept; asked again while Windows
//!   has none. Its errors are in the words 1.7.17 showed.
//!
//! A read waits for Windows (0.5 to 40 ms measured, more for a large part): never on a window's thread. Nothing needs
//! setting up on the tracer's worker threads (the windows crate starts COM there by itself).

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

pub use base::text_reader::{ReadError, TextReader, Word};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapBufferAccessMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::core::{Error, GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface};

/// ocr.py's words when Windows has no text reader for the languages of your profile.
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

/// ocr.words: the rules around each read.
pub struct Reader<E: Engine> {
    engine: E,
    // (an engine of Windows does one read at a time: a second one at the same time, from another thread, fails with
    // "Another RecognizeAsync operation is already running!": measured from Python and from Rust)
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
        fits(rgb, w, h, 3)?;
        if w == 0 || h == 0 {
            // (no pixel, no word; the tracer never asks: its parts are 8 px or more)
            return Ok(Vec::new());
        }
        let (bgra, pw, ph) = padded_bgra(rgb, w, h)?;
        let _one = self.one.lock().unwrap_or_else(PoisonError::into_inner);
        self.engine.read(&bgra, pw, ph)
    }
}

/// Ok when a picture of w x h pixels, `per_pixel` bytes each, has exactly the bytes given; else the error in words.
fn fits(bytes: &[u8], w: usize, h: usize, per_pixel: usize) -> Result<(), ReadError> {
    if w.checked_mul(h).and_then(|n| n.checked_mul(per_pixel)) == Some(bytes.len()) {
        return Ok(());
    }
    let wanted = (w as u128)
        .checked_mul(h as u128)
        .and_then(|n| n.checked_mul(per_pixel as u128))
        .map_or_else(|| format!("{w} x {h} x {per_pixel}"), |n| n.to_string());
    Err(ReadError::Failed(format!("a picture of {w} x {h} pixels has {wanted} bytes, not {}", bytes.len())))
}

/// The reader the app uses: Windows' own, with the languages of your profile.
pub fn windows_reader() -> Reader<Windows> {
    Reader::new(Windows::new())
}

/// An RGB picture of w x h pixels as Windows takes it: BGRA with alpha 255, at least `SMALLEST` pixels each way. The
/// rows and columns added go at the bottom and the right and repeat the last ones (NumPy's pad, mode "edge", as ocr.py
/// pads), so the words' boxes stay where they were. An error when the bytes don't fill the size exactly, or when
/// there is no pixel to repeat.
pub fn padded_bgra(rgb: &[u8], w: usize, h: usize) -> Result<(Vec<u8>, usize, usize), ReadError> {
    fits(rgb, w, h, 3)?;
    if w == 0 || h == 0 {
        return Err(ReadError::Failed(format!("a picture of {w} x {h} pixels has no pixel to pad with")));
    }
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
    Ok((out.into_flattened(), pw, ph))
}

/// Windows' reader (ocr.py's _get_engine and _read). Making an engine takes under a millisecond (measured).
pub struct Windows {
    made: Mutex<Option<OcrEngine>>,
    // (None: the languages of your profile, the app's way; a tag: one language, for a check of the words said when
    // Windows has no reader for it)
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

    /// The engine, made now if there is none yet. While Windows has none, each read asks again, as ocr.py does: a
    /// language added meanwhile counts at the next read.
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
        let (Ok(w), Ok(h)) = (i32::try_from(width), i32::try_from(height)) else {
            return Err(ReadError::Failed(format!("a picture of {width} x {height} pixels is too large")));
        };
        fits(bgra, width, height, 4)?;
        if width == 0 || height == 0 {
            return Ok(Vec::new());
        }
        let engine = self.engine()?;
        let bitmap = bitmap_of(bgra, w, h)?;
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

// Windows' IMemoryBufferByteAccess (MemoryBuffer.h): the bytes behind a locked bitmap. Declared here as the windows
// crate declares it (its Win32_System_WinRT part), so the picture goes into Windows' bitmap with no stream of
// Windows.Storage (which the rules keep to the file savers) and no more parts of the windows crate.
#[repr(transparent)]
#[derive(Clone)]
struct ByteAccess(IUnknown);

#[repr(C)]
struct ByteAccessVtbl {
    base: IUnknown_Vtbl,
    get_buffer: unsafe extern "system" fn(*mut c_void, *mut *mut u8, *mut u32) -> HRESULT,
}

// SAFETY: MemoryBuffer.h's interface: its id, and IUnknown's three methods then GetBuffer.
unsafe impl Interface for ByteAccess {
    type Vtable = ByteAccessVtbl;
    const IID: GUID = GUID::from_u128(0x5b0d3235_4dba_4d44_865e_8f1d0e4fd04d);
}

/// A BGRA picture (w x h, at least 1 each, rows from the top) as Windows' bitmap: its rows copied in at the bitmap's
/// own row stride.
fn bitmap_of(bgra: &[u8], w: i32, h: i32) -> Result<SoftwareBitmap, ReadError> {
    let bitmap = SoftwareBitmap::Create(BitmapPixelFormat::Bgra8, w, h).map_err(failed)?;
    let locked = bitmap.LockBuffer(BitmapBufferAccessMode::Write).map_err(failed)?;
    let plane = locked.GetPlaneDescription(0).map_err(failed)?;
    let reference = locked.CreateReference().map_err(failed)?;
    let access: ByteAccess = reference.cast().map_err(failed)?;
    let (mut at, mut capacity) = (std::ptr::null_mut(), 0u32);
    // SAFETY: a live interface of Windows' own; it writes the two values the call is given.
    unsafe { (access.vtable().get_buffer)(access.as_raw(), &mut at, &mut capacity) }.ok().map_err(failed)?;
    let (start, stride, row) = (plane.StartIndex as usize, plane.Stride as usize, w as usize * 4);
    if at.is_null()
        || plane.StartIndex < 0
        || plane.Stride < 0
        || stride < row
        || start + stride * (h as usize - 1) + row > capacity as usize
    {
        return Err(ReadError::Failed(format!(
            "Windows' bitmap of {w} x {h} pixels has {capacity} bytes from {start}, {stride} a row"
        )));
    }
    // SAFETY: the bitmap's bytes, `capacity` of them, Windows' until `reference` is closed below; only this code
    // holds them meanwhile.
    let bytes = unsafe { std::slice::from_raw_parts_mut(at, capacity as usize) };
    for (y, from) in bgra.chunks_exact(row).enumerate() {
        bytes[start + y * stride..][..row].copy_from_slice(from);
    }
    // (the bitmap is read only once both are closed: Windows' rule for a locked bitmap)
    reference.Close().map_err(failed)?;
    locked.Close().map_err(failed)?;
    Ok(bitmap)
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

/// A Windows error in the words 1.7.17 showed for it (Python's OSError from the winrt packages): "[WinError
/// -2147024809] Image dimensions are too large! Check MaxImageDimension for maximum allowed image dimensions.".
pub fn python_words(e: &Error) -> String {
    format!("[WinError {}] {}", e.code().0, e.message())
}
