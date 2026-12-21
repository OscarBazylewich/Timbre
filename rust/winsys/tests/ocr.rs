//! Windows' text reader (spike S4's checks of the reader's own rules: ui\ocr.py's words): one read at a time, a small
//! picture padded, Python's strip, the words when Windows has no reader, Windows' side limit. The live checks need
//! Windows' text reader and say they are skipped, with the reason, where Windows has none; they read pictures drawn
//! here with Windows' Arial, and compare texts, as boxes may differ on another Windows.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use testkit::checks;
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontW, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY, HGDIOBJ, SelectObject,
    SetBkColor, SetTextColor, TextOutW,
};
use winsys::ocr::{
    Engine, ReadError, Reader, SMALLEST, TextReader, UNAVAILABLE, Windows, Word, padded_bgra, windows_reader, word_of,
};

const ALREADY_RUNNING: &str = "[WinError -2147467260] Another RecognizeAsync operation is already running!";

/// A stand-in for Windows' reader: a read takes a while and fails, as Windows' does, when another one runs at the
/// same time; it keeps the pictures it was given.
#[derive(Default)]
struct StandIn {
    now: AtomicUsize,
    most: AtomicUsize,
    given: Mutex<Vec<(Vec<u8>, usize, usize)>>,
}

impl Engine for StandIn {
    fn read(&self, bgra: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError> {
        let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        // (the time of a read: without the reader's lock the other threads, let go together, come in meanwhile)
        std::thread::sleep(Duration::from_millis(10));
        self.given.lock().unwrap_or_else(PoisonError::into_inner).push((bgra.to_vec(), width, height));
        self.now.fetch_sub(1, Ordering::SeqCst);
        if now > 1 {
            return Err(ReadError::Failed(ALREADY_RUNNING.to_owned()));
        }
        Ok(vec![Word { text: "90".to_owned(), x0: 0.0, y0: 0.0, x1: 10.0, y1: 10.0 }])
    }
}

/// `n` threads let go together, each giving `rgb` to `reader`: what each got.
fn at_once(
    reader: Arc<dyn TextReader>,
    rgb: Arc<Vec<u8>>,
    w: u32,
    h: u32,
    n: usize,
) -> Vec<Result<Vec<Word>, ReadError>> {
    let gate = Arc::new(Barrier::new(n));
    let threads: Vec<_> = (0..n)
        .map(|_| {
            let (gate, reader, rgb) = (gate.clone(), reader.clone(), rgb.clone());
            std::thread::spawn(move || {
                gate.wait();
                reader.words(&rgb, w, h)
            })
        })
        .collect();
    threads.into_iter().map(|t| t.join().expect("a reading thread")).collect()
}

#[test]
fn one_read_at_a_time() {
    let mut c = checks();
    let reader = Arc::new(Reader::new(StandIn::default()));
    let res = at_once(reader.clone(), Arc::new(vec![255; 80 * 60 * 3]), 80, 60, 6);
    let lengths: Vec<_> = res.iter().map(|r| r.as_ref().map(Vec::len)).collect();
    let most = reader.engine().most.load(Ordering::SeqCst);
    c.check(
        "trace: reads of the text reader from 6 threads at the same time run one after the other (no read fails \
         because a different read runs)",
        lengths.iter().all(|r| *r == Ok(1)) && most == 1,
        &(lengths, most),
    );
}

#[test]
fn a_small_picture_is_padded_with_its_edge_colour() {
    let mut c = checks();
    let reader = Reader::new(StandIn::default());
    // (3 x 2 pixels, each its own colour: pixel i is (i, 100 + i, 200 + i))
    let rgb: Vec<u8> = (0..6u8).flat_map(|i| [i, 100 + i, 200 + i]).collect();
    let _ = reader.words(&rgb, 3, 2);
    let wide: Vec<u8> = (0..50 * 30).flat_map(|i| [(i % 251) as u8, 7, 9]).collect();
    let _ = reader.words(&wide, 50, 30);
    let given = reader.engine().given.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let edge = |x: usize, y: usize| {
        let i = (y.min(1) * 3 + x.min(2)) as u8;
        [200 + i, 100 + i, i, 255]
    };
    let want: Vec<u8> = (0..40).flat_map(|y| (0..40).flat_map(move |x| edge(x, y))).collect();
    let wide_want = padded_bgra(&wide, 50, 30).expect("a picture whose bytes fill its size");
    c.check(
        "reader: a picture under 40 px goes to Windows 40 px high and wide, the rows added below repeating the last \
         row and the columns added at the right the last column (NumPy's pad, mode edge, as ocr.words), as BGRA with \
         alpha 255",
        given.len() == 2 && given[0] == (want, SMALLEST, SMALLEST) && given[1].1 == 50 && given[1].2 == 40,
        &given.iter().map(|g| (g.1, g.2)).collect::<Vec<_>>(),
    );
    let bottom_row_repeats = (30..40).all(|y| wide_want.0[y * 200..(y + 1) * 200] == wide_want.0[29 * 200..30 * 200]);
    c.check(
        "reader: a picture 50 px wide and 30 high gets 10 rows below, each the last row again; its width stays",
        given.get(1) == Some(&wide_want) && bottom_row_repeats,
        &(wide_want.1, wide_want.2),
    );
}

#[test]
fn words_as_ocr_py_keeps_them() {
    let mut c = checks();
    let w = word_of("\u{1f} 90\u{3000}\n", 1.1, 2.2, 3.3, 4.4);
    let box_python = (
        f64::from(1.1f32),
        f64::from(2.2f32),
        f64::from(1.1f32) + f64::from(3.3f32),
        f64::from(2.2f32) + f64::from(4.4f32),
    );
    c.check(
        "reader: a word loses the white space at its ends as Python's strip() takes it off (a unit separator, an \
         ideographic space, a line feed), and its box adds Windows' 32-bit numbers as Python's 64-bit ones",
        w.as_ref().map(|w| (w.text.as_str(), (w.x0, w.y0, w.x1, w.y1))) == Some(("90", box_python)),
        &w,
    );
    c.check(
        "reader: a word of only white space (a no-break space, a space, a line feed) is left out",
        word_of("\u{a0} \n", 0.0, 0.0, 1.0, 1.0).is_none(),
        &word_of("\u{a0} \n", 0.0, 0.0, 1.0, 1.0),
    );
    let reader = Reader::new(StandIn::default());
    let short = reader.words(&[0; 10], 2, 2);
    let none = reader.words(&[], 0, 0);
    c.check(
        "reader: a picture whose bytes don't fill its size is refused in words (no crash); one of no pixels has no words",
        matches!(&short, Err(ReadError::Failed(s)) if s == "a picture of 2 x 2 pixels has 12 bytes, not 10")
            && none == Ok(Vec::new()),
        &(&short, &none),
    );
}

#[test]
fn a_picture_the_reader_can_t_take_is_refused_in_words() {
    let mut c = checks();
    let words = |r: Result<(), ReadError>| match r {
        Err(ReadError::Failed(w)) => w,
        other => format!("{other:?}"),
    };
    let padded = |rgb: &[u8], w: usize, h: usize| words(padded_bgra(rgb, w, h).map(|_| ()));
    let got = [
        padded(&[], 0, 5),
        padded(&[], 5, 0),
        padded(&[0; 10], 2, 2),
        padded(&[0; 13], 2, 2),
        padded(&[0; 3], usize::MAX, 2),
    ];
    // (Windows' reader for a language Windows has no reader for: a size error comes before Windows is asked at all)
    let windows = Windows::for_language("qaa");
    let read = [
        words(windows.read(&[0; 10], 2, 2).map(|_| ())),
        words(windows.read(&[0; 4], i32::MAX as usize, i32::MAX as usize).map(|_| ())),
        words(windows.read(&[0; 4], usize::MAX, 1).map(|_| ())),
    ];
    c.check(
        "reader: a picture of no pixel, or whose bytes don't fill its size, is refused in words by the padding and by \
         Windows' reader (no crash, no size too large to count), before Windows is asked",
        got == [
            "a picture of 0 x 5 pixels has no pixel to pad with",
            "a picture of 5 x 0 pixels has no pixel to pad with",
            "a picture of 2 x 2 pixels has 12 bytes, not 10",
            "a picture of 2 x 2 pixels has 12 bytes, not 13",
            "a picture of 18446744073709551615 x 2 pixels has 110680464442257309690 bytes, not 3",
        ] && read
            == [
                "a picture of 2 x 2 pixels has 16 bytes, not 10",
                "a picture of 2147483647 x 2147483647 pixels has 18446744056529682436 bytes, not 4",
                "a picture of 18446744073709551615 x 1 pixels is too large",
            ]
            && windows.asked() == 0,
        &(got, read, windows.asked()),
    );
}

#[test]
fn no_text_reader_for_the_language() {
    const NAME: &str = "reader: with no text reader for the language (\"qaa\", kept for private use: Windows has none), \
                        each read says ocr.py's words \"Windows OCR unavailable. In Windows Settings > …\", and asks \
                        Windows again at the next read";
    let mut c = checks();
    let reader = Reader::new(Windows::for_language("qaa"));
    let first = reader.words(&[255; 50 * 50 * 3], 50, 50);
    if let Err(ReadError::Failed(why)) = &first {
        return c.skipped(&format!("Windows' text reader isn't part of this Windows ({why})"), &[NAME]);
    }
    let second = reader.words(&[255; 50 * 50 * 3], 50, 50);
    let said = Err(ReadError::Unavailable(UNAVAILABLE.to_owned()));
    c.check(
        NAME,
        first == said
            && second == said
            && reader.engine().asked() == 2
            && UNAVAILABLE
                == "Windows OCR unavailable. In Windows Settings > Time & language > Language, add English with \
                    Optical character recognition.",
        &(&first, &second, reader.engine().asked()),
    );
}

/// The process's one reader (as the app has one), and whether Windows has one here: Err holds why not.
fn reader() -> Result<&'static Reader<Windows>, String> {
    static READER: OnceLock<Result<Reader<Windows>, String>> = OnceLock::new();
    READER
        .get_or_init(|| {
            let r = windows_reader();
            match r.engine().engine() {
                Ok(_) => Ok(r),
                Err(ReadError::Unavailable(words)) => Err(format!("Windows has no text reader here ({words})")),
                Err(ReadError::Failed(words)) => Err(format!("Windows' text reader didn't start here ({words})")),
            }
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Lines of black words drawn with Windows' Arial on white, `px` high, one under the other: the RGB picture, its
/// width and height. (A picture of the program's own: nothing shows.)
fn drawn(lines: &[&str], px: i32, w: u32, h: u32) -> Vec<u8> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    unsafe {
        let dib = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).expect("a picture");
        std::ptr::write_bytes(bits.cast::<u8>(), 255, (w * h * 4) as usize);
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, HGDIOBJ(dib.0));
        let font = CreateFontW(
            -px,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            FONT_CHARSET(0),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            // (ANTIALIASED_QUALITY: smooth letters, as a graph's labels are)
            FONT_QUALITY(4),
            0,
            windows::core::w!("Arial"),
        );
        let old_font = SelectObject(dc, HGDIOBJ(font.0));
        SetTextColor(dc, COLORREF(0));
        SetBkColor(dc, COLORREF(0x00FF_FFFF));
        for (i, line) in lines.iter().enumerate() {
            let units: Vec<u16> = line.encode_utf16().collect();
            let _ = TextOutW(dc, 10, 10 + i as i32 * px * 2, &units);
        }
        SelectObject(dc, old_font);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let rgb = std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize)
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|[b, g, r, _]| [*r, *g, *b])
            .collect();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        rgb
    }
}

fn texts(words: &[Word]) -> Vec<&str> {
    words.iter().map(|w| w.text.as_str()).collect()
}

#[test]
fn live_reads() {
    const SIX: &str = "reader: Windows' reader from 6 threads at once through the reader's lock: each read gives the \
                       labels' words (90 to 40 dB), none refused because another read runs";
    const ONCE: &str = "reader: Windows' engine is made at the first read and kept (Windows asked once for 6 reads)";
    const SIDE: &str = "reader: Windows refuses a side over 10,000 px (OcrEngine.MaxImageDimension) with its own words, \
                        given as 1.7.17 gave them; a side of 10,000 px is read";
    const HZ: &str = "reader: a row of frequency labels is read word by word (20 to 20k)";
    const ODD: &str = "reader: a picture whose rows aren't a round number of bytes (333 px wide) is read as drawn: its \
                       rows go into Windows' bitmap at the bitmap's own row length";
    let mut c = checks();
    let shared = match reader() {
        Ok(r) => r,
        Err(why) => return c.skipped(&why, &[SIX, ONCE, SIDE, HZ, ODD]),
    };
    let labels = ["90", "80", "70", "60", "50", "40"];
    let (w, h) = (120u32, 520u32);
    let rgb = Arc::new(drawn(&labels, 32, w, h));
    let own = Arc::new(Reader::new(Windows::new()));
    let got = at_once(own.clone(), rgb, w, h, 6);
    let first = got.first().cloned();
    c.check(
        SIX,
        first.as_ref().is_some_and(|f| f.as_ref().is_ok_and(|words| texts(words) == labels))
            && got.iter().all(|g| *g == first.clone().unwrap_or(Ok(Vec::new()))),
        &got.iter().map(|g| g.as_ref().map(|w| texts(w).join(" "))).collect::<Vec<_>>(),
    );
    c.check(ONCE, own.engine().asked() == 1, &own.engine().asked());

    let too_wide = shared.words(&vec![255; 10001 * 40 * 3], 10001, 40);
    let widest = shared.words(&vec![255; 10000 * 40 * 3], 10000, 40);
    c.check(
        SIDE,
        too_wide
            == Err(ReadError::Failed(
                "[WinError -2147024809] Image dimensions are too large! Check MaxImageDimension for maximum allowed \
                 image dimensions."
                    .to_owned(),
            ))
            && widest == Ok(Vec::new()),
        &(&too_wide, &widest),
    );

    let row = ["20", "50", "100", "200", "500", "1k", "2k", "5k", "10k", "20k"].join("     ");
    let (rw, rh) = (900u32, 60u32);
    let hz = shared.words(&drawn(&[&row], 24, rw, rh), rw, rh);
    c.check(
        HZ,
        hz.as_ref()
            .is_ok_and(|words| texts(words) == ["20", "50", "100", "200", "500", "1k", "2k", "5k", "10k", "20k"]),
        &hz.as_ref().map(|w| texts(w).join(" ")),
    );

    let (ow, oh) = (333u32, 77u32);
    let odd = shared.words(&drawn(&["1k     2k"], 19, ow, oh), ow, oh);
    c.check(
        ODD,
        odd.as_ref().is_ok_and(|words| texts(words) == ["1k", "2k"]),
        &odd.as_ref().map(|w| texts(w).join(" ")),
    );
}
