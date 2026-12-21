//! The clipboard: a picture (Make an EQ's Ctrl+V, the tracer's paste, the wait for a picture from a website), a copied
//! picture file, and text (Copy puts an EQ there as Equalizer APO's text).
//!
//! `Clipboard` is what the rest of the app asks; `Windows` is the real one and `StandIn` keeps the clipboard in memory
//! for tests. The clipboard is shared by every program and every Windows desktop of your session: the tests never
//! read or write it. `Windows` refuses every call while the tests' guard is on.
//!
//! The wait for a picture (picture_wait.py, TR-1110 and 1111): `PictureWait` hears every new copy by any program (a
//! picture that was there before does not count), reads the clipboard SETTLE after it, and tries again up to
//! SETTLE_TRIES times while the clipboard says "picture" but gives none yet; a picture smaller than MIN_SIZE (a copied
//! icon) or text does not count. A copied picture file counts too, only a file of this PC. Stopping it waits for no
//! read, and at most READS_AT_ONCE reads are under way.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, RemoveClipboardFormatListener,
    SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::System::StationsAndDesktops::GetProcessWindowStation;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW,
    HWND_MESSAGE, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, TranslateMessage,
    WINDOW_EX_STYLE, WM_CLIPBOARDUPDATE, WM_CLOSE, WM_DESTROY, WNDCLASSEXW, WS_OVERLAPPED,
};
use windows::core::{PCWSTR, w};

/// After a new copy, before the read (the other program can still hold the clipboard).
pub const SETTLE: Duration = Duration::from_millis(150);
/// Reads while the clipboard says "picture" but gives none (it can come late).
pub const SETTLE_TRIES: u32 = 5;
/// A smaller picture is not a graph (a copied icon): (width, height) in pixels.
pub const MIN_SIZE: (u32, u32) = (300, 200);
/// The picture files the tracer opens (trace_window.py IMAGE_SUFFIXES), and the JPEG ones among them.
pub const IMAGE_SUFFIXES: [&str; 9] = [".png", ".jpg", ".jpeg", ".jfif", ".webp", ".bmp", ".gif", ".tif", ".tiff"];
pub const JPEG_SUFFIXES: [&str; 3] = [".jpg", ".jpeg", ".jfif"];

/// A picture's data on the clipboard, as the bytes of a file that the tracer's picture reader opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Data {
    /// A PNG file (the format "PNG" that browsers and Office put there).
    Png(Vec<u8>),
    /// A BMP file: Windows' bitmap (CF_DIBV5 or CF_DIB) with a file header put in front.
    Bmp(Vec<u8>),
}

impl Data {
    pub fn bytes(&self) -> &[u8] {
        match self {
            Data::Png(b) | Data::Bmp(b) => b,
        }
    }

    /// Its width and height from its header, without reading the picture; None when the header is not whole.
    pub fn size(&self) -> Option<(u32, u32)> {
        match self {
            Data::Png(b) => {
                if b.get(..8)? != b"\x89PNG\r\n\x1a\n" {
                    return None;
                }
                let w = u32::from_be_bytes(b.get(16..20)?.try_into().ok()?);
                let h = u32::from_be_bytes(b.get(20..24)?.try_into().ok()?);
                Some((w, h))
            }
            Data::Bmp(b) => {
                let w = i32::from_le_bytes(b.get(18..22)?.try_into().ok()?);
                let h = i32::from_le_bytes(b.get(22..26)?.try_into().ok()?);
                Some((w.unsigned_abs(), h.unsigned_abs()))
            }
        }
    }
}

/// A Windows bitmap (CF_DIB or CF_DIBV5: its header, colours and pixels) as a BMP file: BITMAPFILEHEADER in front,
/// whose pixel offset counts the header, the 3 colour masks a BITMAPINFOHEADER with BI_BITFIELDS has after it, and
/// the colour table. None when the header is not whole.
pub fn bmp_file(dib: &[u8]) -> Option<Vec<u8>> {
    let header = u32::from_le_bytes(dib.get(..4)?.try_into().ok()?) as usize;
    if header < 40 || dib.len() < header {
        return None;
    }
    let bits = u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?) as usize;
    let compression = u32::from_le_bytes(dib.get(16..20)?.try_into().ok()?);
    let used = u32::from_le_bytes(dib.get(32..36)?.try_into().ok()?) as usize;
    // (BI_BITFIELDS 3, BI_ALPHABITFIELDS 6: masks after a 40-byte header; the larger headers hold them inside)
    let masks = match (header, compression) {
        (40, 3) => 12,
        (40, 6) => 16,
        _ => 0,
    };
    let colours = if used > 0 {
        used.min(1 << 16)
    } else if bits <= 8 {
        1 << bits
    } else {
        0
    };
    let offset = 14 + header + masks + colours * 4;
    let size = 14 + dib.len();
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&u32::try_from(size).ok()?.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&u32::try_from(offset).ok()?.to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}

/// What the clipboard holds that may be a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// A copied picture file of this PC, and whether it is a JPEG (by its name).
    File { path: String, jpeg: bool },
    /// Picture data.
    Data(Data),
}

/// The clipboard as the app asks it.
pub trait Clipboard: Send + Sync {
    /// Whether it says it holds a picture (Qt's hasImage: a bitmap in any of Windows' forms, or a PNG).
    fn has_picture(&self) -> bool;
    /// Its picture data, in the order Qt 6 reads it: a CF_DIBV5 that the program put there itself (not one Windows
    /// made from a CF_DIB: that loses the see-through parts), then PNG, then CF_DIB (from memory: Qt 6's
    /// qwindowsmimeimage.cpp).
    fn picture(&self) -> Option<Data>;
    /// The copied files' paths (CF_HDROP), as Windows gives them.
    fn files(&self) -> Vec<String>;
    /// Its text, line ends as "\n" (Qt's text from the clipboard, from memory: qwindowsmime.cpp).
    fn text(&self) -> Option<String>;
    /// `text` put there, in place of what it held, with Windows' line ends ("\r\n", as Qt's setText writes them, from
    /// memory: qwindowsmime.cpp).
    fn set_text(&self, text: &str) -> io::Result<()>;
    /// `changed` called after each new copy by any program, until the answer is dropped.
    fn listen(&self, changed: Box<dyn Fn() + Send + Sync>) -> io::Result<Listening>;
}

/// Listening to the clipboard: it stops when dropped.
pub struct Listening(#[allow(dead_code)] Box<dyn Send>);

impl Listening {
    pub fn of(stops_when_dropped: impl Send + 'static) -> Listening {
        Listening(Box::new(stops_when_dropped))
    }
}

/// The copied picture files a picture can come from: files of this PC with a picture's name (IMAGE_SUFFIXES), and
/// whether each is a JPEG. Never a path on another computer: the clipboard is read by itself during the wait, and
/// such a path made Windows connect to that server with your login (1.7.17's finding).
pub fn picture_files(files: &[String]) -> Vec<(String, bool)> {
    files
        .iter()
        .filter(|p| from_a_drive(p))
        .filter_map(|p| {
            let ext = base::ntpath::splitext(p).1.to_lowercase();
            IMAGE_SUFFIXES.contains(&ext.as_str()).then(|| (p.clone(), JPEG_SUFFIXES.contains(&ext.as_str())))
        })
        .collect()
}

/// Whether a name starts with a drive letter, a colon and a slash either way (C:\ or C:/), as File Explorer copies a
/// file of this PC. Windows takes each / as \, so /\server\share and \/server/share are \\server\share, on another
/// computer, as are \??\UNC\server\share and \\?\UNC\server\share: only a name from a drive is taken.
fn from_a_drive(name: &str) -> bool {
    matches!(name.as_bytes(), [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic())
}

/// The clipboard's picture (picture_wait.py clipboard_picture): with `files`, a copied picture file first (the first
/// one `open` can read), then the picture data; `open` reads either into a picture. Its answer and whether it is a
/// JPEG. Without `files` (the tracer's own Ctrl+V), the picture data only.
pub fn clipboard_picture<P>(cb: &dyn Clipboard, files: bool, open: impl Fn(Found) -> Option<P>) -> Option<(P, bool)> {
    if files {
        for (path, jpeg) in picture_files(&cb.files()) {
            if let Some(p) = open(Found::File { path, jpeg }) {
                return Some((p, jpeg));
            }
        }
    }
    if cb.has_picture()
        && let Some(data) = cb.picture()
        && let Some(p) = open(Found::Data(data))
    {
        return Some((p, false));
    }
    None
}

/// Whether a picture of this size counts for the wait (picture_wait.py big_enough).
pub fn big_enough((w, h): (u32, u32)) -> bool {
    w >= MIN_SIZE.0 && h >= MIN_SIZE.1
}

/// The most reads of the clipboard under way over all waits that share a `Reads`, those of waits already over too: a
/// copied picture file on a drive that never answers keeps its read for good. A wait past them reads once one returns.
pub const READS_AT_ONCE: usize = 4;

/// The reads under way of the waits that share it (READS_AT_ONCE).
#[derive(Clone, Debug, Default)]
pub struct Reads(Arc<AtomicUsize>);

/// A read's place among READS_AT_ONCE, free again when it is dropped.
struct ReadPlace(Reads);

impl Reads {
    fn place(&self) -> Option<ReadPlace> {
        let more = |n| (n < READS_AT_ONCE).then_some(n + 1);
        self.0.try_update(Ordering::SeqCst, Ordering::SeqCst, more).ok().map(|_| ReadPlace(self.clone()))
    }
}

impl Drop for ReadPlace {
    fn drop(&mut self) {
        self.0.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// What the wait's watch is told: a new copy, the wait is over, or a read's answer: the picture (whether it is a JPEG),
/// or none and whether the clipboard says it holds one.
enum Heard<P> {
    Changed,
    Stop,
    Read(Option<(P, bool)>, bool),
}

/// One read of the clipboard on a thread of its own, its answer told to the watch (dropped when the wait is over).
/// False when none can start now.
fn read_apart<P: Send + 'static>(
    reads: &Reads,
    cb: &Arc<dyn Clipboard>,
    open: &Arc<impl Fn(Found) -> Option<P> + Send + Sync + 'static>,
    tell: &mpsc::Sender<Heard<P>>,
) -> bool {
    let Some(place) = reads.place() else { return false };
    let (cb, open, tell) = (cb.clone(), open.clone(), tell.clone());
    let started = std::thread::Builder::new().name("clipboard read".into()).spawn(move || {
        // (a fault in a read is a read with no picture: the wait goes on, and hears the next copy)
        let (got, says) = catch_unwind(AssertUnwindSafe(|| {
            let got = clipboard_picture(&*cb, true, &*open);
            let says = got.is_none() && cb.has_picture();
            (got, says)
        }))
        .unwrap_or((None, false));
        drop(place);
        let _ = tell.send(Heard::Read(got, says));
    });
    started.is_ok()
}

/// The wait's watch on the clipboard (TR-1110): on its own thread until a picture counts or it is stopped. It never
/// waits for a read: each is on a thread of its own, one at a time, as a copied picture file on a drive that doesn't
/// answer can keep its read for minutes.
pub struct PictureWait {
    tell_stop: Box<dyn Fn() + Send>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl PictureWait {
    /// Starts listening. `reads` counts the reads under way (the app's waits share one), `open` reads what the
    /// clipboard holds into a picture (the tracer's picture reader), `size` gives a picture's width and height, and
    /// `got` gets the first picture that counts and whether it is a JPEG, once; the watch then ends. A copy made before
    /// the start does not count; one made during a read is read after it.
    pub fn start<P: Send + 'static>(
        cb: Arc<dyn Clipboard>,
        reads: &Reads,
        open: impl Fn(Found) -> Option<P> + Send + Sync + 'static,
        size: impl Fn(&P) -> (u32, u32) + Send + 'static,
        got: impl FnOnce(P, bool) + Send + 'static,
    ) -> io::Result<PictureWait> {
        let (tell, heard) = mpsc::channel::<Heard<P>>();
        let from_listener = Mutex::new(tell.clone());
        let listening = cb.listen(Box::new(move || {
            let _ = from_listener.lock().unwrap_or_else(PoisonError::into_inner).send(Heard::Changed);
        }))?;
        let (reads, open, from_reads) = (reads.clone(), Arc::new(open), tell.clone());
        let thread = std::thread::Builder::new().name("clipboard wait".into()).spawn(move || {
            let _listening = listening;
            let mut due: Option<Instant> = None;
            let mut reading = false;
            let mut tries = 0;
            loop {
                let next = match due {
                    Some(at) if !reading => heard.recv_timeout(at.saturating_duration_since(Instant::now())),
                    _ => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
                };
                match next {
                    Ok(Heard::Changed) => {
                        tries = 0;
                        due = Some(Instant::now() + SETTLE);
                    }
                    Ok(Heard::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                    Ok(Heard::Read(Some((p, jpeg)), _)) if big_enough(size(&p)) => {
                        got(p, jpeg);
                        return;
                    }
                    Ok(Heard::Read(_, says)) => {
                        reading = false;
                        // (it says "picture" but gives none yet; a copy made meanwhile is due already)
                        if says && due.is_none() && tries < SETTLE_TRIES {
                            tries += 1;
                            due = Some(Instant::now() + SETTLE);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        reading = read_apart(&reads, &cb, &open, &from_reads);
                        // (no read can start now: asked again, not a try)
                        due = (!reading).then(|| Instant::now() + SETTLE);
                    }
                }
            }
        })?;
        let tell_stop = Box::new(move || {
            let _ = tell.send(Heard::Stop);
        });
        Ok(PictureWait { tell_stop, thread: Some(thread) })
    }

    /// Whether the watch still runs (no picture yet, not stopped).
    pub fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// Everything stopped, at once: a late copy does nothing, and a read under way isn't waited for (its answer is
    /// dropped when it comes).
    pub fn stop(mut self) {
        self.stop_now();
    }

    fn stop_now(&mut self) {
        (self.tell_stop)();
        if let Some(t) = self.thread.take()
            // (stopped from its own thread, by `got` say: that thread ends by itself once it returns, and a join
            // would wait for itself for ever)
            && t.thread().id() != std::thread::current().id()
        {
            let _ = t.join();
        }
    }
}

impl Drop for PictureWait {
    fn drop(&mut self) {
        self.stop_now();
    }
}

// ---------------------------------------------------------------- the stand-in

/// The clipboard in memory, for tests: what a program copies, and listeners told of each copy.
#[derive(Default)]
pub struct StandIn {
    inner: Arc<Mutex<Held>>,
}

#[derive(Default)]
struct Held {
    picture: Option<Data>,
    files: Vec<String>,
    text: Option<String>,
    /// Reads that give no picture while it says "picture" (a program that hands its picture late).
    late: u32,
    reads: u32,
    listeners: Vec<(u64, Arc<dyn Fn() + Send + Sync>)>,
    next: u64,
}

impl StandIn {
    pub fn new() -> StandIn {
        StandIn::default()
    }

    fn copy(&self, f: impl FnOnce(&mut Held)) {
        let listeners: Vec<_> = {
            let mut h = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            *h = Held { listeners: std::mem::take(&mut h.listeners), next: h.next, ..Held::default() };
            f(&mut h);
            h.listeners.iter().map(|(_, l)| l.clone()).collect()
        };
        for l in listeners {
            l();
        }
    }

    /// A program copies a picture (its data), handed only after `late` reads.
    pub fn copy_picture(&self, data: Data, late: u32) {
        self.copy(|h| {
            h.picture = Some(data);
            h.late = late;
        });
    }

    /// A program copies files.
    pub fn copy_files(&self, files: &[&str]) {
        self.copy(|h| h.files = files.iter().map(|f| (*f).to_owned()).collect());
    }

    /// A program copies text.
    pub fn copy_text(&self, text: &str) {
        self.copy(|h| h.text = Some(text.to_owned()));
    }

    /// The picture reads asked so far.
    pub fn reads(&self) -> u32 {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).reads
    }

    /// How many listen now.
    pub fn listeners(&self) -> usize {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).listeners.len()
    }
}

struct StandInListening {
    inner: Arc<Mutex<Held>>,
    id: u64,
}

impl Drop for StandInListening {
    fn drop(&mut self) {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).listeners.retain(|(i, _)| *i != self.id);
    }
}

impl Clipboard for StandIn {
    fn has_picture(&self) -> bool {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).picture.is_some()
    }

    fn picture(&self) -> Option<Data> {
        let mut h = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        h.reads += 1;
        if h.late > 0 {
            h.late -= 1;
            return None;
        }
        h.picture.clone()
    }

    fn files(&self) -> Vec<String> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).files.clone()
    }

    fn text(&self) -> Option<String> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).text.clone()
    }

    fn set_text(&self, text: &str) -> io::Result<()> {
        self.copy_text(text);
        Ok(())
    }

    fn listen(&self, changed: Box<dyn Fn() + Send + Sync>) -> io::Result<Listening> {
        let mut h = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        h.next += 1;
        let id = h.next;
        h.listeners.push((id, Arc::from(changed)));
        Ok(Listening::of(StandInListening { inner: self.inner.clone(), id }))
    }
}

// ---------------------------------------------------------------- Windows' clipboard

/// Windows' clipboard (the program's window station's).
#[derive(Clone, Copy, Debug, Default)]
pub struct Windows;

/// Ok when the real clipboard may be used: in the app. While the tests' guard is on it is refused and recorded, so the
/// test fails, on every window station: a program can't make one of its own here, and the one Windows makes for a
/// program that asks without a name ("Service-0x0-…$") is shared by every such program of your sign-in (measured).
fn may_use(what: &str) -> io::Result<()> {
    if !base::guard::is_on() {
        return Ok(());
    }
    Err(base::guard::refuse(&format!(
        "{what} the clipboard, which every program of your sign-in shares (a test uses the stand-in)"
    )))
}

/// How many times the clipboard is tried, and the pause between two tries: another program may hold it a moment.
pub const OPEN_TRIES: u32 = 10;
pub const OPEN_PAUSE: Duration = Duration::from_millis(15);

/// `open` (Windows' OpenClipboard; a stand-in in the checks) tried up to `tries` times, `pause` apart. After the last
/// try: "the clipboard couldn't be opened", then Windows' words for its last refusal ("[WinError 5] Access is
/// denied") when it gave an error number.
pub fn open_tries(tries: u32, pause: Duration, mut open: impl FnMut() -> windows::core::Result<()>) -> io::Result<()> {
    let mut code = 0;
    for n in 0..tries {
        if n > 0 {
            std::thread::sleep(pause);
        }
        match open() {
            Ok(()) => return Ok(()),
            Err(e) => code = crate::win::code(&e).0 as i32,
        }
    }
    const WORDS: &str = "the clipboard couldn't be opened";
    Err(match code {
        0 => io::Error::other(WORDS),
        code => io::Error::new(
            io::Error::from_raw_os_error(code).kind(),
            format!("{WORDS}: {}", base::words::win_error(code)),
        ),
    })
}

/// The clipboard open until dropped.
struct Open;

impl Open {
    fn new(owner: Option<HWND>) -> io::Result<Open> {
        // SAFETY: plain call; closed by Drop.
        open_tries(OPEN_TRIES, OPEN_PAUSE, || unsafe { OpenClipboard(owner) }).map(|()| Open)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: this program opened the clipboard.
        let _ = unsafe { CloseClipboard() };
    }
}

/// The bytes of a clipboard format as Windows holds them.
fn bytes_of(format: u32) -> Option<Vec<u8>> {
    // SAFETY: the clipboard is open; the handle is Windows' memory, which stays the clipboard's.
    global_bytes(HGLOBAL(unsafe { GetClipboardData(format) }.ok()?.0))
}

/// The whole of a block of Windows' memory (a clipboard format's data), copied under its lock; None when it can't
/// be locked.
pub fn global_bytes(global: HGLOBAL) -> Option<Vec<u8>> {
    // SAFETY: Windows checks the handle; the memory is read only while it is locked, and not freed here.
    unsafe {
        let size = GlobalSize(global);
        let at = GlobalLock(global);
        if at.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts(at.cast::<u8>(), size).to_vec();
        let _ = GlobalUnlock(global);
        Some(out)
    }
}

fn png_format() -> u32 {
    // SAFETY: plain call; Windows gives every program the same number for the same name.
    unsafe { RegisterClipboardFormatW(w!("PNG")) }
}

fn available(format: u32) -> bool {
    // SAFETY: plain call.
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// The formats the open clipboard lists, in Windows' order: those the program gave first, then those Windows can
/// make from them.
fn listed_formats() -> Vec<u32> {
    let mut out = Vec::new();
    let mut format = 0;
    loop {
        // SAFETY: the clipboard is open.
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            return out;
        }
        out.push(format);
    }
}

/// The clipboard's picture data from the formats it lists (`listed`, in Windows' order) in Qt 6's order: a CF_DIBV5
/// listed before CF_DIB (the program's own, not one Windows made from a CF_DIB, which loses the see-through parts),
/// then PNG (`png`: the number Windows gives the format "PNG"), then CF_DIB, which Windows makes from any bitmap.
/// `read` gives a format's bytes.
pub fn picture_of(listed: &[u32], png: u32, read: impl Fn(u32) -> Option<Vec<u8>>) -> Option<Data> {
    let (dib, dibv5) = (u32::from(CF_DIB.0), u32::from(CF_DIBV5.0));
    if listed.iter().find(|&&f| f == dib || f == dibv5) == Some(&dibv5)
        && let Some(bmp) = read(dibv5).and_then(|d| bmp_file(&d))
    {
        return Some(Data::Bmp(bmp));
    }
    if listed.contains(&png)
        && let Some(bytes) = read(png)
    {
        return Some(Data::Png(bytes));
    }
    read(dib).and_then(|d| bmp_file(&d)).map(Data::Bmp)
}

/// The paths of copied files (CF_HDROP: a DROPFILES block of wide or ANSI names) as Windows reads them
/// (DragQueryFileW).
pub fn dropped_files(drop: HDROP) -> Vec<String> {
    // SAFETY: Windows checks the handle and reads the block; it is not freed here (its owner frees it).
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        (0..count)
            .filter_map(|i| {
                let n = DragQueryFileW(drop, i, None) as usize;
                let mut buf = vec![0u16; n + 1];
                let got = DragQueryFileW(drop, i, Some(&mut buf)) as usize;
                (got > 0).then(|| String::from_utf16_lossy(&buf[..got]))
            })
            .collect()
    }
}

/// Text in Windows' line ends: each "\n" not already after "\r" gets one.
pub fn windows_line_ends(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 16);
    let mut previous = '\0';
    for c in text.chars() {
        if c == '\n' && previous != '\r' {
            out.push('\r');
        }
        out.push(c);
        previous = c;
    }
    out
}

/// A message-only window for the clipboard (its owner when writing; the listener's window), on this thread.
fn message_window(proc_: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>) -> io::Result<HWND> {
    let class = if proc_.is_some() { w!("AutoEQStudioClipboardListener") } else { w!("AutoEQStudioClipboardOwner") };
    // SAFETY: plain calls; the class is registered once per program (a second registration fails, the first serves).
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).map(|m| m.into()).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc_.unwrap_or(DefWindowProcW_)),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            PCWSTR::null(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance),
            None,
        )
        .map_err(|e| crate::win::io_error(&e))
    }
}

#[allow(non_snake_case)]
unsafe extern "system" fn DefWindowProcW_(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: Windows' own handling.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe extern "system" fn listener_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CLIPBOARDUPDATE => {
            // SAFETY: the window's user data is the Box the listener's thread keeps until the window is gone.
            let told = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Box<dyn Fn() + Send + Sync>;
            if !told.is_null() {
                unsafe { (*told)() };
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            // SAFETY: the listener's own window, on its own thread.
            unsafe {
                let _ = RemoveClipboardFormatListener(hwnd);
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: plain call: the thread's loop ends.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // SAFETY: Windows' own handling of every other message.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Windows' clipboard listener: a message-only window on a thread of its own (AddClipboardFormatListener); its
/// window closed and its thread ended when dropped.
struct WindowsListening {
    hwnd: isize,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for WindowsListening {
    fn drop(&mut self) {
        // SAFETY: plain call to the listener's window.
        let _ = unsafe { PostMessageW(Some(HWND(self.hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        // (dropped from its own `changed`: as PictureWait's stop)
        if let Some(t) = self.thread.take()
            && t.thread().id() != std::thread::current().id()
        {
            let _ = t.join();
        }
    }
}

impl Clipboard for Windows {
    fn has_picture(&self) -> bool {
        if may_use("a read of").is_err() {
            return false;
        }
        [u32::from(CF_DIB.0), u32::from(CF_DIBV5.0), png_format()].into_iter().any(available)
    }

    fn picture(&self) -> Option<Data> {
        may_use("a read of").ok()?;
        let _open = Open::new(None).ok()?;
        picture_of(&listed_formats(), png_format(), bytes_of)
    }

    fn files(&self) -> Vec<String> {
        if may_use("a read of").is_err() || !available(u32::from(CF_HDROP.0)) {
            return Vec::new();
        }
        let Ok(_open) = Open::new(None) else { return Vec::new() };
        // SAFETY: the clipboard is open; its HDROP stays the clipboard's.
        match unsafe { GetClipboardData(u32::from(CF_HDROP.0)) } {
            Ok(handle) => dropped_files(HDROP(handle.0)),
            Err(_) => Vec::new(),
        }
    }

    fn text(&self) -> Option<String> {
        may_use("a read of").ok()?;
        if !available(u32::from(CF_UNICODETEXT.0)) {
            return None;
        }
        let _open = Open::new(None).ok()?;
        let bytes = bytes_of(u32::from(CF_UNICODETEXT.0))?;
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        Some(String::from_utf16_lossy(&units[..end]).replace("\r\n", "\n"))
    }

    fn set_text(&self, text: &str) -> io::Result<()> {
        may_use("a write to")?;
        let units: Vec<u16> = windows_line_ends(text).encode_utf16().chain([0]).collect();
        let owner = message_window(None).map_err(base::words::win_worded)?;
        let put = (|| -> io::Result<()> {
            let _open = Open::new(Some(owner))?;
            // SAFETY: the clipboard is open by this program; the memory is filled under its lock, then handed to
            // Windows, which owns it once SetClipboardData took it (freed here only when it didn't).
            unsafe {
                EmptyClipboard().map_err(|e| crate::win::io_error(&e))?;
                let global = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2).map_err(|e| crate::win::io_error(&e))?;
                let at = GlobalLock(global);
                if at.is_null() {
                    let _ = GlobalFree(Some(global));
                    return Err(io::Error::other("the clipboard's memory couldn't be locked"));
                }
                std::ptr::copy_nonoverlapping(units.as_ptr(), at.cast::<u16>(), units.len());
                let _ = GlobalUnlock(global);
                if let Err(e) = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(global.0))) {
                    let _ = GlobalFree(Some(global));
                    return Err(crate::win::io_error(&e));
                }
            }
            Ok(())
        })();
        // SAFETY: the window made above, on this thread.
        let _ = unsafe { DestroyWindow(owner) };
        // (Copy's box shows them: "[WinError 5] Access is denied", as 1.7.17's own boxes said a Windows error)
        put.map_err(base::words::win_worded)
    }

    fn listen(&self, changed: Box<dyn Fn() + Send + Sync>) -> io::Result<Listening> {
        may_use("listening to")?;
        let (made_tx, made_rx) = mpsc::channel::<io::Result<isize>>();
        let thread = std::thread::Builder::new().name("clipboard listener".into()).spawn(move || {
            let told: Box<Box<dyn Fn() + Send + Sync>> = Box::new(changed);
            let hwnd = match message_window(Some(listener_proc)) {
                Ok(h) => h,
                Err(e) => {
                    let _ = made_tx.send(Err(e));
                    return;
                }
            };
            // SAFETY: the Box outlives the window: the loop below ends only once the window is gone.
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, &*told as *const Box<dyn Fn() + Send + Sync> as isize) };
            // SAFETY: plain call on this thread's window.
            if let Err(e) = unsafe { AddClipboardFormatListener(hwnd) } {
                let _ = unsafe { DestroyWindow(hwnd) };
                let _ = made_tx.send(Err(crate::win::io_error(&e)));
                return;
            }
            let _ = made_tx.send(Ok(hwnd.0 as isize));
            let mut msg = MSG::default();
            // SAFETY: the usual message loop of this thread.
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            drop(told);
        })?;
        match made_rx.recv() {
            Ok(Ok(hwnd)) => Ok(Listening::of(WindowsListening { hwnd, thread: Some(thread) })),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(e) => Err(io::Error::other(e.to_string())),
        }
    }
}

/// The program's window station's name ("WinSta0" for the one you use), for the checks.
pub fn window_station() -> String {
    // SAFETY: plain call; the handle needs no closing.
    unsafe { GetProcessWindowStation() }.map(|s| crate::system::object_name(HANDLE(s.0))).unwrap_or_default()
}
