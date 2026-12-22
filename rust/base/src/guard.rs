//! The tests' write guard (the write part of what tests\helpers\guard.py did). Until a program says what it is,
//! base::files refuses every write: testkit turns the guard on in each test binary (at its first checks() or
//! session()), and the app calls `start()` as it starts: off in the app as you run it, on in a test copy
//! (AUTOEQSTUDIO_TEST_ROOTS, set by the e2e harness). So a test that writes before testkit set the guard up, or a
//! test binary whose tests never ask testkit, can't write anywhere: its write fails the test with "test guard:".
//!
//! While the guard is on, a write outside the allowed folders is refused before anything happens, with an error that
//! starts "test guard:", and a record of it is kept, so the test that tried still fails at its end even when the code
//! it ran swallowed the error. In a test binary the test kit also decides, through the `Stops` it installs, when a
//! refusal can't wait for a test's end (no test's checks are open to say it): the write then stops its thread too (a
//! panic), so its test fails there and then. Other parts refuse their own attempts the same way through `refuse`
//! (net's connections to hosts outside this PC; winsys's channel and registry writes).
//!
//! Folders are compared spelled the long way (Windows' TEMP is often written short, C:\Users\LONGNA~1\...) and in any
//! case, as Windows compares them; a file that doesn't exist yet counts by the folder it would go in.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

const UNSET: u8 = 0;
const OFF: u8 = 1;
const ON: u8 = 2;
const FILES: u8 = 3;

static STATE: AtomicU8 = AtomicU8::new(UNSET);
static ROOTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static BLOCKED: Mutex<Vec<Blocked>> = Mutex::new(Vec::new());
static REFUSALS: AtomicU64 = AtomicU64::new(0);
static STOPS: Mutex<Option<Stops>> = Mutex::new(None);

/// A write (or another attempt) the guard refused: the test that tried (its thread's name: cargo's test runner names
/// each test's thread after the test; a thread the test started has another name, or NO_TEST), what was refused, and
/// its number (refusals are numbered from 1 in the order they happen: see `refusals`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocked {
    pub test: String,
    pub what: String,
    pub number: u64,
}

/// The test kit's answer for a refusal, asked after it is kept: whether it also stops the thread that tried.
pub type Stops = fn(&Blocked) -> bool;

/// The name a refusal is kept under when the thread that tried has none (a thread a test or the code it ran started).
pub const NO_TEST: &str = "(a thread with no test's name)";

/// The variable a test copy of the app gets: the folders it may write in, separated by ";".
pub const TEST_ROOTS_VAR: &str = "AUTOEQSTUDIO_TEST_ROOTS";

/// The guard turned on, with these folders allowed (more can be added with `allow`). `stops`: the test kit's (a
/// program's start gives none: a refused write then only gets its error).
pub fn install(roots: &[&Path], stops: Option<Stops>) {
    for r in roots {
        allow(r);
    }
    if stops.is_some() {
        *STOPS.lock().unwrap_or_else(|e| e.into_inner()) = stops;
    }
    STATE.store(ON, Ordering::SeqCst);
}

/// The program's start (the app calls it first thing): the guard on with AUTOEQSTUDIO_TEST_ROOTS's folders when it
/// is set (a test copy; set but empty allows none), else off. A guard already on stays on. True when it is on.
pub fn start() -> bool {
    match std::env::var_os(TEST_ROOTS_VAR) {
        Some(value) => {
            let roots: Vec<PathBuf> =
                value.to_string_lossy().split(';').filter(|s| !s.trim().is_empty()).map(PathBuf::from).collect();
            install(&roots.iter().map(PathBuf::as_path).collect::<Vec<_>>(), None);
        }
        None => {
            let _ = STATE.compare_exchange(UNSET, OFF, Ordering::SeqCst, Ordering::SeqCst);
        }
    }
    is_on()
}

/// The app's try-out (app\src\try_it.rs): writes only under this folder, whatever the variables say, for as long as the
/// program runs. Nothing else is refused (`is_on` is false): the owner uses it, and no test reads its refusals.
pub fn keep_files_in(root: &Path) {
    let r = long_form(root);
    *ROOTS.lock().unwrap_or_else(|e| e.into_inner()) = vec![r];
    STATE.store(FILES, Ordering::SeqCst);
}

/// Writes under this folder allowed too.
pub fn allow(root: &Path) {
    let r = long_form(root);
    let mut roots = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
    if !roots.contains(&r) {
        roots.push(r);
    }
}

/// `f` run with writes under `root` allowed for that time only (testkit's sweep of finished sessions' folders in
/// TEMP); a folder allowed before stays allowed.
pub fn allowed_while<T>(root: &Path, f: impl FnOnce() -> T) -> T {
    let r = long_form(root);
    let added = {
        let mut roots = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
        let new = !roots.contains(&r);
        if new {
            roots.push(r.clone());
        }
        new
    };
    let out = f();
    if added {
        ROOTS.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| *x != r);
    }
    out
}

pub fn is_on() -> bool {
    STATE.load(Ordering::SeqCst) == ON
}

/// A path spelled the long way (C:\Users\LONGNA~1 as C:\Users\Long Name), its case as Windows has it: the deepest
/// part that exists resolved by Windows (short names, links), the rest added as written. A path Windows reads as a
/// device (\\.\nul: on this PC "nul" in any folder, on some Windows NUL.txt too) stays one.
pub fn long_path(path: &Path) -> PathBuf {
    spelled(path, plain)
}

/// long_path, the final path that Windows gives of the deepest part that exists written by `write`.
fn spelled(path: &Path, write: fn(PathBuf) -> PathBuf) -> PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut base = full.as_path();
    let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
    let resolved = loop {
        if let Ok(p) = std::fs::canonicalize(base) {
            break write(p);
        }
        match (base.parent(), base.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name);
                base = parent;
            }
            _ => break base.to_path_buf(),
        }
    };
    let mut out = resolved;
    for name in rest.iter().rev() {
        out.push(name);
    }
    out
}

/// Windows' final path of a file (\\?\C:\x, \\?\UNC\server\share\x) spelled plainly when Windows reads the plain
/// spelling as the same file, as Python's os.path.realpath decides (1.7.17's guard compared that). dunce's rule alone
/// kept \\?\ before a name such as NUL.txt, COM1.txt or lpt1 (some Windows read its plain spelling as a device) and
/// before a path past 260 characters: so such a file in a test session was refused once it existed, though its save
/// had passed. A plain spelling that reaches anything else keeps \\?\: used as a path, it still names the file.
fn plain(verbatim: PathBuf) -> PathBuf {
    let simple = dunce::simplified(&verbatim);
    if simple != verbatim.as_path() {
        return simple.to_path_buf();
    }
    let spelled = without_mark(verbatim.clone());
    match std::fs::canonicalize(&spelled) {
        Ok(again) if again == verbatim => spelled,
        _ => verbatim,
    }
}

/// Windows' final path of a file without its \\?\ (\\?\C:\x as C:\x, \\?\UNC\server\share\x as
/// \\server\share\x): where the file is, to be compared and never opened (a real file named nul, made through \\?\,
/// is C:\x\nul here, which Windows opens as the device). Any other path stays as it is.
fn without_mark(verbatim: PathBuf) -> PathBuf {
    let text = verbatim.to_string_lossy();
    let spelled = match (text.strip_prefix(r"\\?\UNC\"), text.strip_prefix(r"\\?\")) {
        (Some(share), _) => Some(PathBuf::from(format!(r"\\{share}"))),
        (None, Some(local)) if local.as_bytes().get(1..3) == Some(b":\\") => Some(PathBuf::from(local)),
        _ => None,
    };
    spelled.unwrap_or_else(|| verbatim.clone())
}

/// long_path as os.path.normcase writes it (Windows' lower case, "\" between its parts): how the guard compares
/// paths (Windows ignores case), as tests\helpers\guard.py did. For comparing only: a file that exists is written
/// without \\?\ whatever its name, so one named nul counts by the folder it is in once it exists, as before; the
/// name nul alone is still the device (\\.\nul), in no folder.
pub fn long_form(path: &Path) -> String {
    crate::words::normcase(&spelled(path, without_mark).to_string_lossy())
}

fn allowed(full: &str) -> bool {
    ROOTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|r| full == r || full.starts_with(&format!("{}\\", r.trim_end_matches('\\'))))
}

fn record(why: &str) -> Blocked {
    let blocked = Blocked {
        test: std::thread::current().name().unwrap_or(NO_TEST).to_owned(),
        what: why.to_owned(),
        number: REFUSALS.fetch_add(1, Ordering::SeqCst) + 1,
    };
    BLOCKED.lock().unwrap_or_else(|e| e.into_inner()).push(blocked.clone());
    blocked
}

/// A path that names no file on a disk: nowhere (nul), the console, or a pipe between processes (\\.\pipe\<name>,
/// one name: Windows reads a ".." after \\.\pipe\ as a step up, so \\.\pipe\..\C:\x is the file C:\x).
fn not_a_file(path: &Path) -> bool {
    let low = path.to_string_lossy().to_lowercase().replace('/', "\\");
    if matches!(low.as_str(), "nul" | "con" | "conout$" | "conin$" | "\\\\.\\nul") {
        return true;
    }
    // (a name of dots and spaces only is no name: Windows drops trailing dots and spaces, and reads ".." as a step up)
    low.strip_prefix("\\\\.\\pipe\\")
        .is_some_and(|name| !name.contains('\\') && !name.chars().all(|c| c == '.' || c == ' '))
}

/// Nothing when the guard is off or the path is in an allowed folder; else the refusal, recorded with its test.
/// Before the guard is set up at all, the write stops its thread (a panic, so the test fails even when the code it
/// ran would swallow an error), and so it does when the test kit's `Stops` says no test's checks will say it.
pub(crate) fn check(path: &Path, what: &str) -> io::Result<()> {
    if not_a_file(path) {
        return Ok(());
    }
    match STATE.load(Ordering::SeqCst) {
        OFF => return Ok(()),
        UNSET => {
            let why = format!(
                "a write before the write guard was set up ({what}: {}): a test asks testkit::checks() or \
                 testkit::session() first, a program calls base::guard::start() as it starts",
                path.display()
            );
            record(&why);
            panic!("test guard: {why}");
        }
        _ => {}
    }
    if allowed(&long_form(path)) {
        return Ok(());
    }
    if STATE.load(Ordering::SeqCst) == FILES {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "This try-out version saves only in its own folder",
        ));
    }
    Err(refuse(&format!("a write outside the test folders ({what}: {})", path.display())))
}

/// An attempt the guard refuses, recorded as a refused write is: kept with the test that tried, so that test fails
/// at its end even when the code it ran swallowed the error; and when the test kit says no test's checks are open
/// to say it, the thread that tried stops there and then. For what the guard keeps from tests besides files, each
/// refused by the one part that does it: net's connection to a host outside this PC, winsys's single-instance
/// channel or registry write. `why` says what was tried, in plain words ("a connection to a host outside this PC
/// (example.com)"). Returns the error to give back ("test guard: <why>"). Called only while the guard is on (is_on).
pub fn refuse(why: &str) -> io::Error {
    let blocked = record(why);
    let stops = *STOPS.lock().unwrap_or_else(|e| e.into_inner());
    if stops.is_some_and(|stops| stops(&blocked)) {
        panic!("test guard: {why} (no test's checks are open to say it at their end, so it stops here)");
    }
    io::Error::new(io::ErrorKind::PermissionDenied, format!("test guard: {why}"))
}

/// How many refusals there have been so far (the number of the last one).
pub fn refusals() -> u64 {
    REFUSALS.load(Ordering::SeqCst)
}

/// Every refusal so far.
pub fn blocked() -> Vec<Blocked> {
    BLOCKED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The refusals of one test (by its thread's name), taken out of the record.
pub fn take_blocked(test: &str) -> Vec<Blocked> {
    take_blocked_if(|b| b.test == test)
}

/// The refusals `mine` picks, taken out of the record (the others stay for their tests).
pub fn take_blocked_if(mine: impl Fn(&Blocked) -> bool) -> Vec<Blocked> {
    let mut all = BLOCKED.lock().unwrap_or_else(|e| e.into_inner());
    let (taken, others): (Vec<_>, Vec<_>) = all.drain(..).partition(|b| mine(b));
    *all = others;
    taken
}
