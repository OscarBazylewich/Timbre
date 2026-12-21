//! Reading and writing the app's files (app\textfile.py): text the way different Windows PCs and programs write it,
//! JSON, and writes that never leave a half-written file behind.
//!
//! Every file the app writes goes through here (the rules crate fails on a write anywhere else), so that each one is
//! whole or not at all, and so the tests' write guard (guard.rs) sees each one before it happens. A save is a
//! temporary file "<file>.<process>-<thread>.tmp" beside the file, put on the disk (fsync), then renamed over it: a
//! crash or a power cut leaves the old file or the new one. Windows refuses the rename while another program reads
//! the file, so it is tried again for about a second (40 tries, 25 ms apart). Whether a save could be done can be
//! asked before it, without writing anything (replaceable, may_add): Load a backup asks it of every file first.
//!
//! A read-only file is never removed or replaced, as Windows refused 1.7.17's Python (os.remove, os.replace onto
//! it), with Python 3.14's words: "[WinError 5] Access is denied: '<file>'" ("'<from>' -> '<to>'" for a rename onto
//! it). A save onto one gives up after its tries, as 1.7.17's did; its words name the file itself, not its temporary
//! file as 1.7.17's did (a difference the owner hears about at X3). Renaming a read-only file itself is allowed, also
//! to its own name in other capitals.
//!
//! Encodings read: UTF-8 (with or without the byte-order mark Notepad adds), UTF-16 (Notepad's "Unicode", with its
//! mark, or without: many zero bytes), else Windows-1252 (rust\curves's decode, the same rules).

use std::cell::Cell;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use crate::pyjson::{self, Style, Value};
use crate::{guard, log, words};

/// The largest file read as a curve or an EQ file you chose (the largest real ones are under 1 MB): a file of
/// gigabytes chosen under "All files" was read whole, and the app froze or ran out of memory.
pub const TEXT_LIMIT: usize = 20_000_000;

/// Tries of a rename that Windows refuses while someone reads the file, 25 ms apart.
pub const RETRIES: usize = 40;
const RETRY_WAIT: Duration = Duration::from_millis(25);

// ---------------------------------------------------------------- reading

/// Bytes to text: UTF-16 with or without its mark, UTF-8 with or without its mark, else Windows-1252.
pub fn decode(raw: &[u8]) -> String {
    curves::text::decode(raw)
}

/// A file's text, in any of those encodings.
pub fn read(path: &Path) -> io::Result<String> {
    Ok(decode(&fs::read(path)?))
}

/// A file's text for a file you chose: one over `most` bytes is refused with its words.
pub fn read_limited(path: &Path, most: usize) -> io::Result<String> {
    let mut raw = Vec::new();
    File::open(path)?.take(most as u64 + 1).read_to_end(&mut raw)?;
    if raw.len() > most {
        return Err(io::Error::other(format!(
            "the file is larger than {} MB, so it isn't a curve or an EQ file",
            most / 1_000_000
        )));
    }
    Ok(decode(&raw))
}

/// Frequency-response text with decimal points and no semicolons ("20,5;85,3" as Excel and REW write it on a PC set
/// to a European language reads as "20.5<tab>85.3"); lines that aren't numbers stay as they are.
pub fn normalize_fr(text: &str) -> String {
    curves::text::fix_decimal_commas(text)
}

/// A frequency-response file's text: within TEXT_LIMIT, decimal commas and semicolons made points and tabs.
pub fn read_fr(path: &Path) -> io::Result<String> {
    Ok(normalize_fr(&read_limited(path, TEXT_LIMIT)?))
}

/// The encodings the app writes text in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    /// UTF-8 with the byte-order mark.
    Utf8Sig,
    /// UTF-16 with its mark, little end first (Python's "utf-16").
    Utf16,
    Cp1252,
    Latin1,
    Ascii,
}

impl Encoding {
    /// Python's name for it, for messages.
    pub fn name(self) -> &'static str {
        match self {
            Encoding::Utf8 => "utf-8",
            Encoding::Utf8Sig => "utf-8-sig",
            Encoding::Utf16 => "utf-16",
            Encoding::Cp1252 => "cp1252",
            Encoding::Latin1 => "latin-1",
            Encoding::Ascii => "ascii",
        }
    }
}

/// The encoding to write a file back in, so the program that wrote it still reads it: UTF-16 (with its mark),
/// UTF-8 with its mark, Windows-1252 for a file without a mark that isn't UTF-8 (Notepad's "ANSI": written back as
/// UTF-8, its accented letters, a device's name in config.txt, would change), else `default` (also for no file).
pub fn encoding_of(path: &Path, default: Encoding) -> Encoding {
    let mut raw = Vec::new();
    let read = File::open(path).and_then(|f| f.take(TEXT_LIMIT as u64).read_to_end(&mut raw));
    if read.is_err() {
        return default;
    }
    if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        Encoding::Utf16
    } else if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        Encoding::Utf8Sig
    } else if std::str::from_utf8(&raw).is_err() {
        Encoding::Cp1252
    } else {
        default
    }
}

// ---------------------------------------------------------------- text to bytes

/// How line ends are written (Python's newline argument of a file opened for text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Newline {
    /// Each "\n" written as "\r\n": Python's default on Windows (newline=None), so the app's JSON files with an
    /// indent have CRLF line ends.
    Crlf,
    /// The text as it is (newline="" or "\n").
    Keep,
    /// Each "\n" written as "\r".
    Cr,
}

/// What happens to a character the encoding has no byte for (Python's errors argument).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Errors {
    /// Refused: nothing is written.
    Strict,
    /// "?" in its place.
    Replace,
    /// "&#<number>;" in its place (XML's character reference).
    XmlCharRefReplace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextOptions {
    pub encoding: Encoding,
    pub newline: Newline,
    pub errors: Errors,
}

impl Default for TextOptions {
    /// textfile.write_atomic's defaults: UTF-8, CRLF line ends, refuse what can't be written.
    fn default() -> TextOptions {
        TextOptions { encoding: Encoding::Utf8, newline: Newline::Crlf, errors: Errors::Strict }
    }
}

/// Windows-1252's characters for the bytes 0x80 to 0x9F (0 where it has none).
const CP1252_80_9F: [u32; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017D, 0, 0,
    0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

fn single_byte(c: char, encoding: Encoding) -> Option<u8> {
    let cp = c as u32;
    match encoding {
        Encoding::Ascii => (cp < 0x80).then_some(cp as u8),
        Encoding::Latin1 => (cp < 0x100).then_some(cp as u8),
        _ => {
            if cp < 0x80 || (0xA0..0x100).contains(&cp) {
                Some(cp as u8)
            } else {
                CP1252_80_9F.iter().position(|&m| m == cp && m != 0).map(|i| 0x80 + i as u8)
            }
        }
    }
}

/// Text as the bytes a file opened for text with these options gets: line ends first, then the encoding.
pub fn encode(text: &str, opts: &TextOptions) -> io::Result<Vec<u8>> {
    let text = match opts.newline {
        Newline::Crlf => text.replace('\n', "\r\n"),
        Newline::Cr => text.replace('\n', "\r"),
        Newline::Keep => text.to_owned(),
    };
    Ok(match opts.encoding {
        Encoding::Utf8 => text.into_bytes(),
        Encoding::Utf8Sig => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
        Encoding::Utf16 => {
            let mut out = vec![0xFF, 0xFE];
            for unit in text.encode_utf16() {
                out.extend_from_slice(&unit.to_le_bytes());
            }
            out
        }
        enc => {
            let mut out = Vec::with_capacity(text.len());
            for (at, c) in text.chars().enumerate() {
                match (single_byte(c, enc), opts.errors) {
                    (Some(b), _) => out.push(b),
                    (None, Errors::Replace) => out.push(b'?'),
                    (None, Errors::XmlCharRefReplace) => out.extend_from_slice(format!("&#{};", c as u32).as_bytes()),
                    (None, Errors::Strict) => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("'{}' codec can't encode character {c:?} in position {at}", enc.name()),
                        ));
                    }
                }
            }
            out
        }
    })
}

// ---------------------------------------------------------------- writing

/// The test hooks of a save: a power cut before the rename and a move across drives. Each is set for one
/// folder, so tests side by side never meet each other's; while none is set, a save only reads one counter.
pub mod fault {
    use super::*;

    use std::sync::Arc;

    pub(super) static ACTIVE: AtomicUsize = AtomicUsize::new(0);
    /// (folder, the sizes of the temporary files each cut save had written when the cut came)
    type Sizes = Arc<Mutex<Vec<u64>>>;
    static CUT: Mutex<Vec<(PathBuf, Sizes)>> = Mutex::new(Vec::new());
    static OTHER_DRIVE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    /// While it lives, every save into `folder` (write_atomic, copy_atomic, and the copy of a move) fails just
    /// before its data is forced to the disk and renamed, as a power cut.
    pub struct Cut(PathBuf, Sizes);

    impl Cut {
        /// How many bytes each cut save's temporary file held when the cut came: all of its data, when nothing
        /// was left in a buffer.
        pub fn sizes(&self) -> Vec<u64> {
            self.1.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }
    }

    /// While it lives, a move of a file out of `folder` finds its rename refused, as one across drives: the move
    /// copies, then removes the source.
    pub struct OtherDrive(PathBuf);

    pub fn cut(folder: &Path) -> Cut {
        let sizes = Sizes::default();
        CUT.lock().unwrap_or_else(|e| e.into_inner()).push((folder.to_path_buf(), sizes.clone()));
        ACTIVE.fetch_add(1, Ordering::SeqCst);
        Cut(folder.to_path_buf(), sizes)
    }

    pub fn other_drive(folder: &Path) -> OtherDrive {
        OTHER_DRIVE.lock().unwrap_or_else(|e| e.into_inner()).push(folder.to_path_buf());
        ACTIVE.fetch_add(1, Ordering::SeqCst);
        OtherDrive(folder.to_path_buf())
    }

    impl Drop for Cut {
        fn drop(&mut self) {
            let mut l = CUT.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(i) = l.iter().position(|(f, s)| *f == self.0 && Arc::ptr_eq(s, &self.1)) {
                l.remove(i);
            }
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
        }
    }

    impl Drop for OtherDrive {
        fn drop(&mut self) {
            let mut l = OTHER_DRIVE.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(i) = l.iter().position(|f| *f == self.0) {
                l.remove(i);
            }
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// The power cut of a save to `path` whose temporary file holds `written` bytes, when one is set for its folder.
    pub(super) fn power_cut(path: &Path, written: u64) -> io::Result<()> {
        let cuts = CUT.lock().unwrap_or_else(|e| e.into_inner());
        match cuts.iter().find(|(f, _)| super::inside(path, f)) {
            Some((_, sizes)) => {
                sizes.lock().unwrap_or_else(|e| e.into_inner()).push(written);
                Err(io::Error::other("power cut (test)"))
            }
            None => Ok(()),
        }
    }

    pub(super) fn across_drives(path: &Path) -> bool {
        OTHER_DRIVE.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|f| super::inside(path, f))
    }
}

static NEXT_WRITER: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static WRITER: Cell<u64> = const { Cell::new(0) };
}

/// "<path>.<process>-<thread>.tmp": each writer its own, so two at once never mix.
fn temporary(path: &Path) -> PathBuf {
    let thread = WRITER.with(|w| {
        if w.get() == 0 {
            w.set(NEXT_WRITER.fetch_add(1, Ordering::Relaxed));
        }
        w.get()
    });
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{}-{thread}.tmp", std::process::id()));
    PathBuf::from(name)
}

/// A refusal Windows gives while another program has the file open (access denied, sharing or lock violation):
/// what Python saw as PermissionError.
fn refused(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// Whether a file (not a folder) carries the read-only mark.
fn read_only(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| !m.is_dir() && m.permissions().readonly())
}

/// Windows' refusal of a read-only file in Python 3.14's words, as 1.7.17 showed them (measured on this PC,
/// 2026-12-20): os.remove's "[WinError 5] Access is denied: '<file>'", os.replace's "… '<from>' -> '<to>'".
fn read_only_refusal(paths: &[&Path]) -> io::Error {
    let shown: Vec<String> = paths.iter().map(|p| words::repr(&p.to_string_lossy())).collect();
    io::Error::new(io::ErrorKind::PermissionDenied, format!("[WinError 5] Access is denied: {}", shown.join(" -> ")))
}

/// One rename onto `dst` (os.replace). Windows refuses a read-only `dst` with error 5, but lets a file be renamed onto
/// itself (its own name in other capitals, or a hard link of it), read-only or not, for Rust as for Python (measured
/// with Rust 1.100.1 and Python 3.14.7, 2026-12-20): so the refusal is known only after the try, and is then said in
/// Python's words naming `shown`.
fn rename_onto(src: &Path, dst: &Path, shown: &[&Path]) -> io::Result<()> {
    fs::rename(src, dst)
        .map_err(|e| if e.raw_os_error() == Some(5) && read_only(dst) { read_only_refusal(shown) } else { e })
}

/// One file removed (os.remove): a read-only one refused, as Windows refused Python (Rust's own remove_file takes the
/// mark off and removes it: measured with Rust 1.100.1, 2026-12-20).
fn remove_one(path: &Path) -> io::Result<()> {
    if read_only(path) {
        return Err(read_only_refusal(&[path]));
    }
    fs::remove_file(path)
}

/// The temporary file renamed onto `path`: `tries` tries while Windows refuses, then once more. A read-only `path`'s
/// refusal names `path` alone (see the note at the top).
fn rename_with_retries(tmp: &Path, path: &Path, tries: usize) -> io::Result<()> {
    for _ in 0..tries {
        match rename_onto(tmp, path, &[path]) {
            Ok(()) => return Ok(()),
            Err(e) if refused(&e) => std::thread::sleep(RETRY_WAIT),
            Err(e) => return Err(e),
        }
    }
    rename_onto(tmp, path, &[path])
}

/// A file this module made, taken back when what it was made for failed: the temporary file of a save, or a move's
/// copy. A read-only one is made writable first (a copy keeps its source's mark): it was never yours.
fn take_back(made: &Path) {
    if let Ok(meta) = fs::metadata(made) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            // (Windows: this only clears the read-only mark)
            perms.set_readonly(false);
            let _ = fs::set_permissions(made, perms);
        }
    }
    let _ = fs::remove_file(made);
}

/// Bytes written in one step: a temporary file beside `path`, on the disk, then renamed over it. After a crash or
/// a power cut the file is the old one or the new one, never empty or half written; a failure leaves no temporary
/// file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    guard::check(path, "write")?;
    let tmp = temporary(path);
    let done = (|| {
        let mut f = OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
        f.write_all(bytes)?;
        if fault::ACTIVE.load(Ordering::SeqCst) > 0 {
            fault::power_cut(path, f.metadata()?.len())?;
        }
        f.sync_all()?;
        drop(f);
        rename_with_retries(&tmp, path, RETRIES)
    })();
    if done.is_err() {
        take_back(&tmp);
    }
    done
}

/// Text written in one step (textfile.write_atomic with its encoding, newline and errors).
pub fn write_text(path: &Path, text: &str, opts: &TextOptions) -> io::Result<()> {
    let bytes = encode(text, opts)?;
    write_atomic(path, &bytes)
}

/// A value saved as JSON (textfile.write_json): its folder made if needed, json.dumps' text with this indent,
/// UTF-8, CRLF line ends. A cache that couldn't be saved is simply not kept: the caller ignores the error then.
pub fn write_json(path: &Path, value: &Value, indent: Option<usize>) -> io::Result<()> {
    if let Some(folder) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        make_folder(folder)?;
    }
    let style = Style { indent, ..Style::COMPACT };
    write_text(path, &pyjson::dumps(value, &style), &TextOptions::default())
}

/// A file copied in one step: its bytes streamed into a temporary file beside `dst` (any size), on the disk, its
/// times and read-only mark kept, then renamed onto `dst`. `tries`: renames tried while a reader holds `dst`
/// (RETRIES as a rule; 0 gives up at once, for a file in use that may stay as it is).
pub fn copy_atomic(src: &Path, dst: &Path, tries: usize) -> io::Result<()> {
    guard::check(dst, "copy")?;
    let tmp = temporary(dst);
    let done = (|| {
        let mut from = File::open(src)?;
        let meta = from.metadata()?;
        let mut to = OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = from.read(&mut buf)?;
            if n == 0 {
                break;
            }
            to.write_all(&buf[..n])?;
        }
        if fault::ACTIVE.load(Ordering::SeqCst) > 0 {
            fault::power_cut(dst, to.metadata()?.len())?;
        }
        to.sync_all()?;
        to.set_times(fs::FileTimes::new().set_accessed(meta.accessed()?).set_modified(meta.modified()?))?;
        drop(to);
        if meta.permissions().readonly() {
            let mut perms = fs::metadata(&tmp)?.permissions();
            perms.set_readonly(true);
            fs::set_permissions(&tmp, perms)?;
        }
        rename_with_retries(&tmp, dst, tries)
    })();
    if done.is_err() {
        take_back(&tmp);
    }
    done
}

/// A file moved: a rename on the same drive (one step), else a whole copy, then the source removed. A source that
/// can't be removed (held by another program, or read-only) leaves the move failed as a whole: the copy is taken back,
/// so the file is never there twice. (1.7.17 left a read-only file's copy there: it tried to remove the copy, read-only
/// as its source, and Windows refused.)
pub fn move_file(src: &Path, dst: &Path) -> io::Result<()> {
    guard::check(src, "move")?;
    guard::check(dst, "move")?;
    let renamed = if fault::ACTIVE.load(Ordering::SeqCst) > 0 && fault::across_drives(src) {
        Err(io::Error::from_raw_os_error(17)) // (ERROR_NOT_SAME_DEVICE)
    } else {
        rename_onto(src, dst, &[src, dst])
    };
    let Err(e) = renamed else { return Ok(()) };
    if !src.is_file() {
        return Err(e);
    }
    let had = dst.exists();
    copy_atomic(src, dst, RETRIES)?;
    if let Err(e) = remove_one(src) {
        if !had {
            take_back(dst);
        }
        return Err(e);
    }
    Ok(())
}

/// One rename onto `dst`, replacing it (os.replace: no retries); a read-only `dst` is refused, unless it is `src`
/// itself (its name in other capitals, or a hard link of it).
pub fn replace(src: &Path, dst: &Path) -> io::Result<()> {
    guard::check(src, "rename")?;
    guard::check(dst, "rename")?;
    rename_onto(src, dst, &[src, dst])
}

/// Whether a save (write_atomic, copy_atomic) could put its file in place of what is at `path` now, asked of Windows
/// without changing anything, in the words the save ends with. A read-only file is refused as the save refuses it. A
/// file another program holds open without letting others delete it (Excel holds a .csv so) is asked again as the
/// save tries again, for about a second, then refused with Windows' answer to the save's rename, "Access is denied"
/// (error 5: this question gets error 32 there; measured with Rust 1.100.1, 2026-12-21). A folder is refused at once,
/// as its rename is. Ok when nothing is there.
pub fn replaceable(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        return Err(io::Error::from_raw_os_error(5));
    }
    if read_only(path) {
        return Err(read_only_refusal(&[path]));
    }
    let mut opts = OpenOptions::new();
    // (DELETE, which the rename onto the file needs, with every sharing: only another program's hold refuses it)
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.access_mode(0x0001_0000).share_mode(0x7);
    }
    #[cfg(not(windows))]
    opts.read(true);
    let ask = || match opts.open(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    for _ in 0..RETRIES {
        match ask() {
            Err(e) if refused(&e) => std::thread::sleep(RETRY_WAIT),
            asked => return asked,
        }
    }
    ask().map_err(|e| if refused(&e) { io::Error::from_raw_os_error(5) } else { e })
}

/// What a save adds to a folder: its file (its temporary file first), or a folder (make_folder's first new one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Add {
    File,
    Folder,
}

/// Whether this Windows user may add a file or a folder to the folder `dir` now, asked of Windows without adding one,
/// in the words the save ends with. Refused when the folder's permissions don't let this user add one, "Access is
/// denied" (error 5: Equalizer APO's folder, when its installer didn't let every user write in it). A file is also
/// refused while another program holds the folder open without letting others write in it, as the save's rename
/// into the folder is (error 32), after asking again for about a second as the save tries again; a folder can still
/// be made then (measured with Rust 1.100.1, 2026-12-21). Ok when the folder isn't there.
pub fn may_add(dir: &Path, what: Add) -> io::Result<()> {
    let mut opts = OpenOptions::new();
    // (FILE_ADD_FILE or FILE_ADD_SUBDIRECTORY, with every sharing; FILE_FLAG_BACKUP_SEMANTICS: Windows opens a folder
    // only with it)
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let access = match what {
            Add::File => 0x2,
            Add::Folder => 0x4,
        };
        opts.access_mode(access).share_mode(0x7).custom_flags(0x0200_0000);
    }
    #[cfg(not(windows))]
    opts.read(true);
    let ask = || match opts.open(dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    let held = |e: &io::Error| e.raw_os_error() == Some(32);
    if what == Add::Folder {
        return ask().or_else(|e| if held(&e) { Ok(()) } else { Err(e) });
    }
    for _ in 0..RETRIES {
        match ask() {
            Err(e) if held(&e) => std::thread::sleep(RETRY_WAIT),
            asked => return asked,
        }
    }
    ask()
}

/// A folder made with the folders above it; nothing when it is there already (os.makedirs(..., exist_ok=True)).
pub fn make_folder(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        return Ok(());
    }
    guard::check(path, "make a folder")?;
    fs::create_dir_all(path)
}

/// A file removed (os.remove); a read-only one is refused.
pub fn remove_file(path: &Path) -> io::Result<()> {
    guard::check(path, "remove")?;
    remove_one(path)
}

/// A folder removed with everything in it, read-only files and folders too (git marks its object files read-only,
/// and Windows won't remove those as they are).
pub fn remove_tree(path: &Path) -> io::Result<()> {
    guard::check(path, "remove")?;
    if fs::remove_dir_all(path).is_ok() || !path.exists() {
        return Ok(());
    }
    clear_read_only(path);
    fs::remove_dir_all(path)
}

fn clear_read_only(path: &Path) {
    if let Ok(meta) = fs::symlink_metadata(path) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            // (Windows: this only clears the read-only mark)
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
        if meta.is_dir() {
            for entry in fs::read_dir(path).into_iter().flatten().flatten() {
                clear_read_only(&entry.path());
            }
        }
    }
}

/// A file opened to add to its end, made when missing (the log: the one file only ever added to).
pub fn open_append(path: &Path) -> io::Result<File> {
    guard::check(path, "append")?;
    OpenOptions::new().append(true).create(true).open(path)
}

/// Bytes added to a file's end (made when missing).
pub fn append(path: &Path, bytes: &[u8]) -> io::Result<()> {
    open_append(path)?.write_all(bytes)
}

/// A file held open with no sharing at all, made when missing: another program can't open it until this one lets
/// go (or ends), so the file says that its owner still runs.
pub fn open_exclusive(path: &Path) -> io::Result<File> {
    guard::check(path, "write")?;
    let mut opts = OpenOptions::new();
    opts.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut opts, 0);
    opts.open(path)
}

/// A file's read-only mark set or cleared.
pub fn set_read_only(path: &Path, on: bool) -> io::Result<()> {
    guard::check(path, "change the read-only mark of")?;
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_readonly(on);
    fs::set_permissions(path, perms)
}

/// A file's or a folder's times set (os.utime: when it was last read and last changed).
pub fn set_times(path: &Path, accessed: SystemTime, modified: SystemTime) -> io::Result<()> {
    guard::check(path, "change the times of")?;
    let mut opts = OpenOptions::new();
    opts.write(true);
    // (FILE_FLAG_BACKUP_SEMANTICS: Windows opens a folder only with it)
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut opts, 0x0200_0000);
    opts.open(path)?.set_times(fs::FileTimes::new().set_accessed(accessed).set_modified(modified))
}

// ---------------------------------------------------------------- places and names

/// os.path.splitroot on Windows (Python 3.14's, which looks at UTF-16 units): (drive or share, root, the rest) of a
/// path with "\" only. "\\server\share", "\\?\UNC\server\share" and "\\.\device" are drives; "X:" is one when the
/// second unit is ":".
fn splitroot(p: &str) -> (&str, &str, &str) {
    if let Some(after) = p.strip_prefix('\\') {
        if !after.starts_with('\\') {
            return ("", &p[..1], after);
        }
        let start = if p.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("\\\\?\\UNC\\")) { 8 } else { 2 };
        let Some(server_end) = p[start..].find('\\').map(|i| start + i) else {
            return (p, "", "");
        };
        let Some(share_end) = p[server_end + 1..].find('\\').map(|i| server_end + 1 + i) else {
            return (p, "", "");
        };
        return (&p[..share_end], &p[share_end..share_end + 1], &p[share_end + 1..]);
    }
    let mut chars = p.chars();
    if let (Some(first), Some(':')) = (chars.next(), chars.next())
        && first.len_utf16() == 1
        && first != '\0'
    {
        let drive = first.len_utf8() + 1;
        return match p[drive..].strip_prefix('\\') {
            Some(rest) => (&p[..drive], &p[drive..drive + 1], rest),
            None => (&p[..drive], "", &p[drive..]),
        };
    }
    ("", "", p)
}

/// os.path.normpath on Windows: "/" made "\", empty and "." parts left out, each ".." taking the part before it
/// away (a ".." at a root goes; one with nothing before it on a path without a root stays), no "\" at the end (but a
/// root's), "." for nothing at all.
fn normpath(path: &str) -> String {
    let path = path.replace('/', "\\");
    let (drive, root, rest) = splitroot(&path);
    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            ".." if parts.is_empty() && !root.is_empty() => {}
            _ => parts.push(part),
        }
    }
    if drive.is_empty() && root.is_empty() && parts.is_empty() {
        return ".".to_owned();
    }
    format!("{drive}{root}{}", parts.join("\\"))
}

/// Windows' full path of a path (GetFullPathNameW, which Python's abspath asks: it also tidies a \\?\ path, its
/// trailing dots and spaces, where std::path::absolute leaves such a path as it is). None: Windows can't say (a path
/// with a NUL character).
#[cfg(windows)]
fn full_path_name(path: &str) -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFullPathNameW(name: *const u16, size: u32, buffer: *mut u16, file_part: *mut *mut u16) -> u32;
    }
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    if wide[..wide.len() - 1].contains(&0) {
        return None;
    }
    let mut buffer = vec![0u16; 512];
    loop {
        // SAFETY: `wide` ends in a 0, the buffer holds as many units as said, and no file part is asked for.
        let n =
            unsafe { GetFullPathNameW(wide.as_ptr(), buffer.len() as u32, buffer.as_mut_ptr(), std::ptr::null_mut()) }
                as usize;
        match n {
            0 => return None,
            // (the length without its 0 when it fit; the room needed, with its 0, when it didn't)
            n if n < buffer.len() => return Some(String::from_utf16_lossy(&buffer[..n])),
            n => buffer.resize(n, 0),
        }
    }
}

#[cfg(not(windows))]
fn full_path_name(path: &str) -> Option<String> {
    std::path::absolute(path).ok().map(|f| f.to_string_lossy().into_owned())
}

/// os.path.normcase(os.path.abspath(p)): abspath is Windows' full path of normpath's (so "C:\inputs\" is
/// "C:\inputs", as Python has it; Windows alone keeps the "\" at the end).
fn absolute_normcase(p: &Path) -> String {
    let norm = normpath(&p.to_string_lossy());
    words::normcase(&full_path_name(&norm).unwrap_or(norm))
}

/// Whether `path` is this folder or somewhere in it (not a folder beside it whose name starts the same:
/// "inputs2"). The paths are compared as text, made absolute, in any case as os.path.normcase has it.
pub fn inside(path: &Path, folder: &Path) -> bool {
    let (p, f) = (absolute_normcase(path), absolute_normcase(folder));
    p == f || p.starts_with(&format!("{}\\", f.trim_end_matches('\\')))
}

const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "COM¹", "COM²", "COM³", "LPT¹",
    "LPT²", "LPT³",
];

/// What a cut name may not end in: "…A (" of "…A (2)", a dash or a comma left alone.
const CUT_END: &[char] = &[' ', '.', '-', ',', '(', '['];

/// A reserved device name, also as "CON .txt" or "CON.anything" (Windows takes those as the console too).
fn reserved(name: &str) -> bool {
    let first = name.split('.').next().unwrap_or("").trim_end_matches(' ');
    RESERVED.contains(&words::upper(first).as_str())
}

/// A short extension at the name's end: a period, a letter, then up to 4 letters or digits (".txt", ".json"; not
/// ".1 - best fit").
fn extension(chars: &[char]) -> Option<usize> {
    let dot = chars.iter().rposition(|&c| c == '.')?;
    let ext = &chars[dot + 1..];
    let ok = (1..=5).contains(&ext.len())
        && ext[0].is_ascii_alphabetic()
        && ext[1..].iter().all(char::is_ascii_alphanumeric);
    ok.then_some(dot)
}

fn cut_to(chars: &[char], room: usize) -> String {
    let s: String = chars[..room.min(chars.len())].iter().collect();
    s.trim_end_matches(CUT_END).to_owned()
}

/// A file name Windows accepts (textfile.safe_name): no \ / : * ? " < > | or control characters, no format
/// characters (a right-to-left override showed a file's name reversed), no trailing dots or spaces, not a reserved
/// device name ("_" in front then), and at most `max_len` characters (code points). A name that is too long keeps
/// its start, and with `keep_ext` its extension; a cut name never ends in " (" or " -"; a name of only brackets or
/// dashes gets the fallback.
pub fn safe_name(name: &str, fallback: &str, max_len: usize, keep_ext: bool) -> String {
    let cleaned: String = name
        .chars()
        .filter(|&c| !words::is_format(c))
        .map(|c| if "<>:\"/\\|?*".contains(c) || (c as u32) < 0x20 { '_' } else { c })
        .collect();
    let mut name = words::strip(&cleaned).trim_end_matches(['.', ' ']).to_owned();
    if reserved(&name) {
        name.insert(0, '_');
    }
    let chars: Vec<char> = name.chars().collect();
    if chars.len() > max_len {
        let ext: String = match extension(&chars).filter(|_| keep_ext) {
            Some(dot) if dot > 0 && chars.len() - dot < max_len => chars[dot..].iter().collect(),
            _ => String::new(),
        };
        let room = max_len - ext.chars().count();
        let mut cut = cut_to(&chars, room);
        if cut.is_empty() {
            let fb: Vec<char> = if fallback.is_empty() { "file" } else { fallback }.chars().collect();
            cut = cut_to(&fb, room);
        }
        if reserved(&format!("{cut}{ext}")) {
            let under: Vec<char> = std::iter::once('_').chain(cut.chars()).collect();
            cut = cut_to(&under, room);
        }
        name = format!("{cut}{ext}");
    }
    if name.is_empty() { fallback.to_owned() } else { name }
}

// ---------------------------------------------------------------- JSON files of yours

/// A JSON file's value, or None when it is missing or can't be read (a cache that can be made again).
pub fn read_json(path: &Path) -> Option<Value> {
    pyjson::loads(&read(path).ok()?).ok()
}

/// The kind a data file of yours holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    List,
    Dict,
}

impl Kind {
    fn empty(self) -> Value {
        match self {
            Kind::List => Value::List(Vec::new()),
            Kind::Dict => Value::Dict(pyjson::Dict::new()),
        }
    }

    fn holds(self, v: &Value) -> bool {
        matches!((self, v), (Kind::List, Value::List(_)) | (Kind::Dict, Value::Dict(_)))
    }
}

/// A data file of yours that is written back whole (History, EQs to compare): its value, or an empty one when it
/// isn't there. One that isn't of its kind (a hand edit gone wrong, a cut-off copy) is set aside as <file>.bad
/// instead of being written over; one another program has open right now is an error, so nothing is written over
/// it either.
pub fn read_json_kept(path: &Path, kind: Kind) -> io::Result<Value> {
    if !path.exists() {
        return Ok(kind.empty());
    }
    let text = read(path)?;
    match pyjson::loads(&text) {
        Ok(v) if kind.holds(&v) => Ok(v),
        _ => {
            set_aside(path)?;
            Ok(kind.empty())
        }
    }
}

/// (file, copy) of each set_aside until taken.
static SET_ASIDE: Mutex<Vec<(PathBuf, PathBuf)>> = Mutex::new(Vec::new());

/// A file that can't be read, kept beside it as <file>.bad (<file>.2.bad … when there is one already: an earlier
/// copy is never replaced), said in the log and kept to be said once. Returns where it went.
pub fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let mut bad = PathBuf::from(format!("{}.bad", path.display()));
    let mut n = 2;
    while bad.exists() {
        bad = PathBuf::from(format!("{}.{n}.bad", path.display()));
        n += 1;
    }
    replace(path, &bad)?;
    log::say(&set_aside_log_line(path, &bad));
    SET_ASIDE.lock().unwrap_or_else(|e| e.into_inner()).push((path.to_path_buf(), bad.clone()));
    Ok(bad)
}

/// The log's line of one set_aside.
pub fn set_aside_log_line(path: &Path, bad: &Path) -> String {
    format!("{} couldn't be read: it is kept as {} and a new one is started.", path.display(), bad.display())
}

/// The words of one set_aside for the person (the EQ part's files; the switcher's settings have their own).
pub fn set_aside_words(path: &Path, bad: &Path) -> String {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("Couldn't read {}. Backed up as {} and created a new file.", name(path), name(bad))
}

/// The (file, copy) pairs set aside since they were last taken.
pub fn take_set_aside_files() -> Vec<(PathBuf, PathBuf)> {
    std::mem::take(&mut *SET_ASIDE.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The pairs of the files inside one folder only, the others left to be taken (tests side by side each take only
/// their own).
pub fn take_set_aside_files_under(folder: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut all = SET_ASIDE.lock().unwrap_or_else(|e| e.into_inner());
    let (mine, others): (Vec<_>, Vec<_>) = all.drain(..).partition(|(p, _)| inside(p, folder));
    *all = others;
    mine
}

/// What set_aside said since it was last asked, as one text ("" when nothing).
pub fn take_set_aside() -> String {
    let words: Vec<String> = take_set_aside_files().iter().map(|(p, b)| set_aside_words(p, b)).collect();
    words.join(" ")
}
