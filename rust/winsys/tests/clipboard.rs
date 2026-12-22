//! The clipboard (picture_wait.py's clipboard_picture, big_enough and the wait's reads; ui\trace_window.py's paste;
//! the Copy of an EQ): the rules on the stand-in clipboard. Your clipboard is never read or written: it is every
//! program's on your Windows sign-in, and the real one is refused while the tests' guard is on. (A clipboard of a
//! check's own would need a window station of its own, which Windows refuses to make for you: "Access is denied",
//! measured; the one it makes for a sign-in without a name is shared.)

use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use testkit::checks;
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GlobalFree, HGLOBAL};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Shell::HDROP;
use winsys::clipboard::{
    self, Clipboard, Data, Found, MIN_SIZE, OPEN_PAUSE, OPEN_TRIES, PictureWait, Reads, SETTLE, SETTLE_TRIES, StandIn,
    big_enough, bmp_file, clipboard_picture, dropped_files, global_bytes, open_tries, picture_files, picture_of,
    windows_line_ends,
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
    wait_with(cb, open)
}

/// As `wait_on`, with this reader.
fn wait_with(
    cb: &Arc<StandIn>,
    reads: impl Fn(Found) -> Option<((u32, u32), String)> + Send + Sync + 'static,
) -> (PictureWait, mpsc::Receiver<Got>) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let wait = PictureWait::start(
        cb.clone(),
        &Reads::default(),
        reads,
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
    // (its 6 reads waited for, however busy the PC; then two more SETTLEs for a 7th that must not come)
    let until = std::time::Instant::now() + testkit::seconds(1.0 + (SETTLE * (SETTLE_TRIES + 1)).as_secs_f64());
    while cb.reads() < 1 + SETTLE_TRIES && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(2));
    }
    let never = rx.recv_timeout(SETTLE * 2).ok();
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

/// Reads that stay until the test lets them go (a file on a drive that doesn't answer): how many began, whether they
/// may go, how many ended.
#[derive(Default)]
struct Held {
    now: Mutex<(usize, bool, usize)>,
    moved: Condvar,
}

impl Held {
    fn change(&self, f: impl FnOnce(&mut (usize, bool, usize))) {
        f(&mut self.now.lock().unwrap());
        self.moved.notify_all();
    }

    /// Waits until `f` holds, at most 5 s: whether it does.
    fn until(&self, f: impl Fn(&(usize, bool, usize)) -> bool) -> bool {
        let now = self.now.lock().unwrap();
        !self.moved.wait_timeout_while(now, testkit::seconds(5.0), |n| !f(n)).unwrap().1.timed_out()
    }

    /// (a read is let go by itself after 5 s: a stop that waits for it then fails its check, and never hangs)
    fn hold(&self) {
        self.change(|n| n.0 += 1);
        self.until(|n| n.1);
        self.change(|n| n.2 += 1);
    }

    fn ended(&self) -> usize {
        self.now.lock().unwrap().2
    }
}

#[test]
fn a_read_that_does_not_return() {
    let mut c = checks();
    let file = "C:\\a\\graph-800x600.png";
    let held_wait = || {
        let (cb, held) = (Arc::new(StandIn::new()), Arc::new(Held::default()));
        let in_read = held.clone();
        let (wait, rx) = wait_with(&cb, move |f| {
            in_read.hold();
            open(f)
        });
        cb.copy_files(&[file]);
        let began = held.until(|n| n.0 == 1);
        (cb, held, wait, rx, began)
    };
    let (cb, held, wait, rx, began) = held_wait();
    wait.stop();
    let (still_held, listeners) = (held.ended() == 0, cb.listeners());
    held.change(|n| n.1 = true);
    let ended = held.until(|n| n.2 == 1);
    // (the channel's other end went with the wait: nothing can come)
    let late = rx.recv_timeout(testkit::seconds(5.0));
    c.check(
        "clipboard: a wait stopped while a copied picture file is being read (its drive doesn't answer) stops at once, \
         and the picture that comes later is dropped",
        began && still_held && listeners == 0 && ended && late == Err(mpsc::RecvTimeoutError::Disconnected),
        &(began, still_held, listeners, ended, late),
    );
    // (a read that returns while its wait still runs)
    let (cb, held, _wait, rx, began) = held_wait();
    cb.copy_files(&["C:\\a\\icon-16x16.png"]);
    cb.copy_files(&["C:\\a\\second-640x480.png"]);
    held.change(|n| n.1 = true);
    let first = rx.recv_timeout(testkit::seconds(5.0)).ok().map(|(p, _)| p.1);
    c.check(
        "clipboard: a read that was slow still ends the wait with its picture, though something else was copied \
         meanwhile",
        began && first.as_deref() == Some(file),
        &(began, first),
    );
}

#[test]
fn a_copy_made_during_a_read() {
    let mut c = checks();
    let (cb, held) = (Arc::new(StandIn::new()), Arc::new(Held::default()));
    let in_read = held.clone();
    let (_wait, rx) = wait_with(&cb, move |f| {
        in_read.hold();
        open(f)
    });
    cb.copy_files(&["C:\\a\\icon-16x16.png"]);
    let began = held.until(|n| n.0 == 1);
    cb.copy_files(&["C:\\a\\graph-640x480.png"]);
    held.change(|n| n.1 = true);
    let got = rx.recv_timeout(testkit::seconds(5.0)).ok().map(|(p, _)| p.0);
    c.check(
        "clipboard: a picture copied while another copy is still being read is read after it",
        began && got == Some((640, 480)) && held.ended() == 2,
        &(began, got, held.ended()),
    );
    // (a fault in the reader of a picture: that copy gives none, and the next one is read)
    let cb = Arc::new(StandIn::new());
    let (_wait, rx) = wait_with(&cb, |f| {
        assert!(!format!("{f:?}").contains("broken"), "a fault of the test's reader");
        open(f)
    });
    cb.copy_files(&["C:\\a\\broken-800x600.png"]);
    let none = rx.recv_timeout(SETTLE * 2);
    cb.copy_files(&["C:\\a\\graph-640x480.png"]);
    let next = rx.recv_timeout(testkit::seconds(5.0)).ok().map(|(p, _)| p.0);
    c.check(
        "clipboard: a fault while a copied picture is read doesn't stop the wait: the next copy is read",
        none == Err(mpsc::RecvTimeoutError::Timeout) && next == Some((640, 480)),
        &(none, next),
    );
}

#[test]
fn a_wait_dropped_from_its_own_answer() {
    let mut c = checks();
    // (the app keeps the wait in its state and clears it when the picture comes: from the wait's own thread)
    let cb = Arc::new(StandIn::new());
    let slot: Arc<Mutex<Option<PictureWait>>> = Arc::new(Mutex::new(None));
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let cleared = slot.clone();
    let wait = PictureWait::start(
        cb.clone(),
        &Reads::default(),
        open,
        |p: &((u32, u32), String)| p.0,
        move |p, _| {
            let taken = cleared.lock().map(|mut s| s.take()).ok().flatten();
            let had = taken.is_some();
            drop(taken);
            let _ = tx.lock().map(|t| t.send((p.0, had)));
        },
    )
    .expect("the wait starts");
    if let Ok(mut s) = slot.lock() {
        *s = Some(wait);
    }
    cb.copy_picture(Data::Png(png(800, 600)), 0);
    let answered = rx.recv_timeout(testkit::seconds(2.0)).ok();
    let until = std::time::Instant::now() + testkit::seconds(2.0);
    while cb.listeners() > 0 && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(2));
    }
    let listeners = cb.listeners();
    c.check(
        "clipboard: a wait dropped from its own answer (the app clearing it when the picture comes) ends without \
         waiting for itself, and stops listening",
        answered == Some(((800, 600), true)) && listeners == 0,
        &(answered, listeners),
    );
}

#[test]
fn a_picture_on_another_computer_is_not_read_during_the_wait() {
    let mut c = checks();
    let cb = StandIn::new();
    // (each a name Windows opens on the computer "attacker": the two halves of \\ mixed, and the long and device forms)
    cb.copy_files(&[
        "\\\\attacker\\share\\graph-800x600.png",
        "//attacker/share/graph-800x600.png",
        "/\\attacker\\share\\graph-800x600.png",
        "\\/attacker/share/graph-800x600.png",
        "\\??\\UNC\\attacker\\share\\graph-800x600.png",
        "\\\\?\\UNC\\attacker\\share\\graph-800x600.png",
        "\\\\.\\UNC\\attacker\\share\\graph-800x600.png",
        "//?/UNC/attacker/share/graph-800x600.png",
    ]);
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
        "e:/d/fwd.png",
        // (names without their drive: Windows reads them from the folder or the drive it is on at the moment)
        "relative\\r.png",
        "r.png",
        "\\root\\r.png",
        "/root/r.png",
        "C:drive-relative.png",
        "1:\\no-drive\\r.png",
        // (Windows' long and device forms, of a drive too)
        "\\??\\C:\\long\\r.png",
        "\\\\?\\C:\\long\\r.png",
        "\\\\.\\C:\\device\\r.png",
    ]
    .map(String::from)
    .to_vec();
    let kept = picture_files(&files);
    c.check(
        "clipboard: of the copied files, only pictures of this PC count, named from their drive (C:\\ or C:/); the \
         tracer's picture names, any case, each said JPEG by its name",
        kept == [
            ("C:\\a\\graph-400x300.png".to_owned(), false),
            ("D:\\b\\shot-500x400.JFIF".to_owned(), true),
            ("C:\\c\\x.webp".to_owned(), false),
            ("C:\\c\\y.tiff".to_owned(), false),
            ("e:/d/fwd.png".to_owned(), false),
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

/// `f` given a block of Windows' memory of the check's own holding `bytes` (as a program hands the clipboard its
/// data; the clipboard itself is never touched), freed after.
fn with_memory<R>(bytes: &[u8], f: impl FnOnce(HGLOBAL) -> R) -> R {
    unsafe {
        let global = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).expect("memory");
        let at = GlobalLock(global);
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast::<u8>(), bytes.len());
        let _ = GlobalUnlock(global);
        let got = f(global);
        let _ = GlobalFree(Some(global));
        got
    }
}

/// A list of copied files as File Explorer puts it on the clipboard (CF_HDROP: DROPFILES, its names from byte 20, each
/// ended by a 0, the list by one more), wide (UTF-16) or ANSI.
fn drop_files(paths: &[&str], wide: bool) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [20u32, 0, 0, 0, u32::from(wide)] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for p in paths {
        if wide {
            p.encode_utf16().chain([0]).for_each(|u| out.extend_from_slice(&u.to_le_bytes()));
        } else {
            out.extend(p.bytes().chain([0]));
        }
    }
    out.extend_from_slice(if wide { &[0, 0] } else { &[0] });
    out
}

#[test]
fn windows_reads_of_copied_files_and_picture_data() {
    let mut c = checks();
    let wide =
        ["C:\\Users\\Me\\Pictures\\graph-640x480.JPG", "D:\\Mes images\\Écran ✓\\shot.png", "\\\\server\\s\\z.png"];
    let read_wide = with_memory(&drop_files(&wide, true), |m| dropped_files(HDROP(m.0)));
    let read_ansi =
        with_memory(&drop_files(&["C:\\a\\graph.png", "C:\\a\\notes.txt"], false), |m| dropped_files(HDROP(m.0)));
    c.check(
        "clipboard: copied files are read as Windows lists them (CF_HDROP with wide or ANSI names, through Windows' \
         DragQueryFileW), and of them only pictures of this PC count",
        read_wide == wide
            && read_ansi == ["C:\\a\\graph.png", "C:\\a\\notes.txt"]
            && picture_files(&read_wide) == [(wide[0].to_owned(), true), (wide[1].to_owned(), false)],
        &(read_wide, read_ansi),
    );

    let block: Vec<u8> = (0..=255u8).cycle().take(5000).collect();
    let whole = with_memory(&block, global_bytes);
    // (CF_DIB 8, CF_DIBV5 17, CF_BITMAP 2; "PNG" is a number Windows gives each sign-in)
    let png_id = 0xC0DE;
    let read = |f: u32| match f {
        17 => Some(dibv5(5, 4)),
        8 => Some(dib(3, 2)),
        f if f == png_id => Some(png(640, 480)),
        _ => None,
    };
    let size = |d: Option<Data>| d.map(|d| (matches!(d, Data::Png(_)), d.size()));
    let own_v5 = size(picture_of(&[17, png_id, 8], png_id, read));
    let made_v5 = size(picture_of(&[8, png_id, 17], png_id, read));
    let no_png = size(picture_of(&[8, 17], png_id, read));
    let any_bitmap = size(picture_of(&[2, 8, 17], png_id, read));
    let none = picture_of(&[1], png_id, |_| None);
    c.check(
        "clipboard: picture data is read whole from Windows' memory, and taken in Qt 6's order: the program's own \
         CF_DIBV5 first (not one Windows made from a CF_DIB), then PNG, then CF_DIB",
        whole.as_deref() == Some(block.as_slice())
            && own_v5 == Some((false, Some((5, 4))))
            && made_v5 == Some((true, Some((640, 480))))
            && no_png == Some((false, Some((3, 2))))
            && any_bitmap == Some((false, Some((3, 2))))
            && none.is_none(),
        &(whole.map(|w| w.len()), own_v5, made_v5, no_png, any_bitmap),
    );
}

#[test]
fn the_clipboard_held_by_another_program() {
    let mut c = checks();
    // (a stand-in for Windows' OpenClipboard, which says "Access is denied" while another program holds the clipboard)
    let denied = || windows::core::Error::from_hresult(ERROR_ACCESS_DENIED.to_hresult());
    let mut held_tries = 0;
    let held = open_tries(OPEN_TRIES, Duration::ZERO, || {
        held_tries += 1;
        Err(denied())
    });
    let mut freed_tries = 0;
    let freed = open_tries(OPEN_TRIES, Duration::ZERO, || {
        freed_tries += 1;
        if freed_tries < 3 { Err(denied()) } else { Ok(()) }
    });
    let unnumbered = open_tries(OPEN_TRIES, Duration::ZERO, || Err(windows::core::Error::empty()));
    let words = |r: &std::io::Result<()>| r.as_ref().err().map(ToString::to_string);
    let (held, unnumbered) = (words(&held), words(&unnumbered));
    c.check(
        "clipboard: the clipboard held by another program is tried 10 times, 15 ms apart; after the last try the error \
         says “the clipboard couldn't be opened”, then Windows' words when it gave its error's number",
        held.as_deref() == Some(format!("the clipboard couldn't be opened: {}", base::words::win_error(5)).as_str())
            && held.as_deref().is_some_and(|w| w.starts_with("the clipboard couldn't be opened: [WinError 5] "))
            && held_tries == 10
            && freed.is_ok()
            && freed_tries == 3
            && unnumbered.as_deref() == Some("the clipboard couldn't be opened")
            && (OPEN_TRIES, OPEN_PAUSE) == (10, Duration::from_millis(15)),
        &(held, held_tries, freed_tries, unnumbered),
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
