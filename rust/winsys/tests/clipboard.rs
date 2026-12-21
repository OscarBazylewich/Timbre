//! The clipboard (picture_wait.py's clipboard_picture, big_enough and the wait's reads; ui\trace_window.py's paste;
//! the Copy of an EQ): the rules on the stand-in clipboard. Your clipboard is never read or written: it is every
//! program's on your Windows sign-in, and the real one is refused while the tests' guard is on. (A clipboard of a
//! check's own would need a window station of its own, which Windows refuses to make for you: "Access is denied",
//! measured; the one it makes for a sign-in without a name is shared.)

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use testkit::checks;
use winsys::clipboard::{
    self, Clipboard, Data, Found, MIN_SIZE, PictureWait, SETTLE, SETTLE_TRIES, StandIn, big_enough, bmp_file,
    clipboard_picture, picture_files, windows_line_ends,
};

/// Windows' bitmap of w x h pixels, 24 bits, rows from the bottom (CF_DIB: a 40-byte header, then the pixels).
fn dib(w: u32, h: u32) -> Vec<u8> {
    let row = (w * 3).div_ceil(4) * 4;
    let mut out = Vec::new();
    for v in [40u32, w, h] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    out.resize(40 + (row * h) as usize, 200);
    out
}

/// Windows' bitmap with a version 5 header (CF_DIBV5: 124 bytes, colour masks with alpha), 32 bits.
fn dibv5(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [124u32, w, h] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&[0; 20]);
    for mask in [0x00FF_0000u32, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000] {
        out.extend_from_slice(&mask.to_le_bytes());
    }
    out.resize(124, 0);
    out.resize(124 + (w * h * 4) as usize, 255);
    out
}

/// The first bytes of a PNG file of w x h pixels (its signature and header: what Data::size reads).
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    out.extend_from_slice(&w.to_be_bytes());
    out.extend_from_slice(&h.to_be_bytes());
    out.extend_from_slice(&[8, 2, 0, 0, 0]);
    out
}

/// A stand-in reader of what the clipboard holds: a picture's size from its data's header, or from a file's name
/// ("graph-400x300.png"); a file whose name has no size can't be read.
fn open(found: Found) -> Option<((u32, u32), String)> {
    match found {
        Found::Data(d) => d.size().map(|s| (s, "data".to_owned())),
        Found::File { path, .. } => {
            let name = base::ntpath::basename(&path);
            let size = name.split(['-', '.']).nth(1)?;
            let (w, h) = size.split_once('x')?;
            Some(((w.parse().ok()?, h.parse().ok()?), path))
        }
    }
}

/// A picture as `open` reads it (its size, and where it came from), and whether it is a JPEG.
type Got = (((u32, u32), String), bool);

/// A wait on the stand-in clipboard: what it got, by a channel.
fn wait_on(cb: &Arc<StandIn>) -> (PictureWait, mpsc::Receiver<Got>) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let wait = PictureWait::start(
        cb.clone(),
        open,
        |p: &((u32, u32), String)| p.0,
        move |p, jpeg| {
            let _ = tx.lock().map(|t| t.send((p, jpeg)));
        },
    )
    .expect("the wait starts");
    (wait, rx)
}

#[test]
fn the_waits_reads_of_the_clipboard() {
    let mut c = checks();
    // (a picture there before the wait starts)
    let cb = Arc::new(StandIn::new());
    cb.copy_picture(Data::Png(png(800, 600)), 0);
    let (wait, rx) = wait_on(&cb);
    let old = rx.recv_timeout(SETTLE * 2).ok();
    let reads_old = cb.reads();
    cb.copy_text("Preamp: -3 dB");
    let text = rx.recv_timeout(SETTLE * 2).ok();
    let running = wait.running();
    cb.copy_picture(Data::Bmp(bmp_file(&dib(400, 300)).unwrap_or_default()), 0);
    let new = rx.recv_timeout(testkit::seconds(2.0)).ok();
    // (one picture only: the next copy goes unheard, and the listener goes with the wait)
    cb.copy_picture(Data::Png(png(800, 600)), 0);
    let again = rx.recv_timeout(SETTLE * 2).ok();
    wait.stop();
    let listeners_after = cb.listeners();
    c.check(
        "clipboard: in the wait, a picture that was on the clipboard before it began does not count, nor does new \
         text; a new picture copied by any program does, once (the clipboard half of test_old_picture_does_not_end_\
         wait, test_text_does_not_end_wait and test_new_picture_ends_wait)",
        old.is_none()
            && reads_old == 0
            && text.is_none()
            && running
            && new == Some((((400, 300), "data".to_owned()), false))
            && again.is_none()
            && listeners_after == 0,
        &(old, reads_old, text, new, again, listeners_after),
    );

    // (a program that hands its picture only at the third read, then one that never does)
    let cb = Arc::new(StandIn::new());
    let (wait, rx) = wait_on(&cb);
    cb.copy_picture(Data::Png(png(800, 600)), 2);
    let late = rx.recv_timeout(testkit::seconds(3.0)).ok();
    let late_reads = cb.reads();
    drop(wait);
    let cb = Arc::new(StandIn::new());
    let (_wait, rx) = wait_on(&cb);
    cb.copy_picture(Data::Png(png(800, 600)), 99);
    let never = rx.recv_timeout(SETTLE * (SETTLE_TRIES + 3)).ok();
    let never_reads = cb.reads();
    c.check(
        "clipboard: a clipboard that gives its picture only at the third read ends the wait (150 ms after the copy, \
         then up to 5 more reads while it says “picture” and gives none; the clipboard half of \
         test_clipboard_that_gives_its_picture_late)",
        late == Some((((800, 600), "data".to_owned()), false))
            && late_reads == 3
            && never.is_none()
            && never_reads == 1 + SETTLE_TRIES
            && SETTLE == Duration::from_millis(150),
        &(late, late_reads, never, never_reads),
    );

    // (a picture too small to be a graph, then a copied picture file)
    let cb = Arc::new(StandIn::new());
    let (wait, rx) = wait_on(&cb);
    cb.copy_picture(Data::Png(png(299, 600)), 0);
    let small = rx.recv_timeout(SETTLE * 2).ok();
    cb.copy_files(&["C:\\Users\\Me\\Pictures\\graph-640x480.JPG"]);
    let file = rx.recv_timeout(testkit::seconds(2.0)).ok();
    drop(wait);
    c.check(
        "clipboard: a picture smaller than 300 x 200 (a copied icon) does not count; a picture file copied in File \
         Explorer (its name on the clipboard) does, a .JPG one read as JPEG (the clipboard half of \
         test_copied_picture_file)",
        small.is_none()
            && file == Some((((640, 480), "C:\\Users\\Me\\Pictures\\graph-640x480.JPG".to_owned()), true))
            && MIN_SIZE == (300, 200)
            && big_enough((300, 200))
            && !big_enough((300, 199)),
        &(small, file),
    );
}

#[test]
fn a_picture_on_another_computer_is_not_read_during_the_wait() {
    let mut c = checks();
    let cb = StandIn::new();
    cb.copy_files(&["\\\\attacker\\share\\graph-800x600.png", "//attacker/share/graph-800x600.png"]);
    let opened = Mutex::new(Vec::new());
    let got = clipboard_picture(&cb, true, |f| {
        opened.lock().map(|mut o| o.push(format!("{f:?}"))).ok();
        open(f)
    });
    let opened = opened.into_inner().unwrap_or_default();
    c.check(
        "wait: a picture file on another computer in the clipboard is not opened",
        got.is_none() && !opened.iter().any(|a| a.contains("attacker")),
        &(got, opened),
    );
}

#[test]
fn the_pictures_the_clipboard_gives() {
    let mut c = checks();
    let files: Vec<String> = [
        "C:\\a\\graph-400x300.png",
        "C:\\a\\notes.txt",
        "D:\\b\\shot-500x400.JFIF",
        "C:\\c\\x.webp",
        "C:\\c\\y.tiff",
        "\\\\server\\s\\z.png",
        "C:\\c\\no-suffix",
    ]
    .map(String::from)
    .to_vec();
    let kept = picture_files(&files);
    c.check(
        "clipboard: of the copied files, only pictures of this PC count (the tracer's picture names, any case), \
         each said JPEG by its name",
        kept == [
            ("C:\\a\\graph-400x300.png".to_owned(), false),
            ("D:\\b\\shot-500x400.JFIF".to_owned(), true),
            ("C:\\c\\x.webp".to_owned(), false),
            ("C:\\c\\y.tiff".to_owned(), false),
        ],
        &kept,
    );
    let cb = StandIn::new();
    cb.copy_files(&["C:\\a\\unreadable.png", "C:\\a\\graph-400x300.png"]);
    let file_first = clipboard_picture(&cb, true, open).map(|(p, _)| p.1);
    let cb = StandIn::new();
    cb.copy_picture(Data::Png(png(800, 600)), 0);
    let data = clipboard_picture(&cb, true, open).map(|(p, j)| (p.0, j));
    let cb = StandIn::new();
    cb.copy_files(&["C:\\a\\graph-400x300.png"]);
    let tracer_paste = clipboard_picture(&cb, false, open);
    c.check(
        "clipboard: a copied picture file is taken first (the first one that opens), then the picture's data; the \
         tracer's own Ctrl+V takes the picture's data only, not a copied file",
        file_first.as_deref() == Some("C:\\a\\graph-400x300.png")
            && data == Some(((800, 600), false))
            && tracer_paste.is_none(),
        &(file_first, data, tracer_paste),
    );
    let bmp = bmp_file(&dib(3, 2)).unwrap_or_default();
    let v5 = bmp_file(&dibv5(5, 4)).unwrap_or_default();
    let mut eight = dib(2, 2);
    eight[14] = 8;
    let paletted = bmp_file(&eight).unwrap_or_default();
    let offset = |b: &[u8]| u32::from_le_bytes([b[10], b[11], b[12], b[13]]);
    c.check(
        "clipboard: Windows' bitmap becomes a BMP file: “BM”, its whole size, and the pixels' offset past the header, \
         the masks and the colour table; a header that isn't whole is none",
        bmp[..2] == *b"BM"
            && u32::from_le_bytes([bmp[2], bmp[3], bmp[4], bmp[5]]) as usize == bmp.len()
            && offset(&bmp) == 54
            && offset(&v5) == 14 + 124
            && offset(&paletted) == 54 + 256 * 4
            && Data::Bmp(bmp.clone()).size() == Some((3, 2))
            && Data::Png(png(640, 480)).size() == Some((640, 480))
            && Data::Png(b"not a png".to_vec()).size().is_none()
            && bmp_file(&[40, 0, 0]).is_none(),
        &(offset(&bmp), offset(&v5), offset(&paletted)),
    );
    c.check(
        "clipboard: Copy's text gets Windows' line ends as Qt's setText wrote them (\\n becomes \\r\\n; one already \
         \\r\\n stays)",
        windows_line_ends("Preamp: -3 dB\nFilter 1: ON\r\nFilter 2: ON\n")
            == "Preamp: -3 dB\r\nFilter 1: ON\r\nFilter 2: ON\r\n",
        &(),
    );
}

#[test]
fn your_clipboard_is_refused_while_the_guard_is_on() {
    let mut c = checks();
    // (listening reads nothing: the one call a slip here could make is harmless)
    let refused = clipboard::Windows.listen(Box::new(|| {})).is_err();
    let blocked = base::guard::take_blocked(std::thread::current().name().unwrap_or_default());
    c.check(
        "clipboard: while the tests' guard is on, your clipboard (window station WinSta0's) is refused before Windows \
         is asked, and recorded so the test that tried fails",
        refused && blocked.len() == 1 && clipboard::window_station().eq_ignore_ascii_case("WinSta0"),
        &(refused, blocked.len(), clipboard::window_station()),
    );
}
