//! The tests' write guard (the write part of what tests\helpers\guard.py did). Until a program says what it is,
//! base::files refuses every write: testkit turns the guard on in each test binary (at its first checks() or
//! session()), and the app calls `start()` as it starts: off in the app as you run it, on in a test copy
//! (AUTOEQSTUDIO_TEST_ROOTS, set by the e2e harness). So a test that writes before testkit set the guard up, or a
//! test binary whose tests never ask testkit, can't write anywhere: its write fails the test with "test guard:".
//!
//! While the guard is on, a write outside the allowed folders is refused before anything happens, with an error that
//! starts "test guard:", and a record of it is kept, so the test that tried still fails at its end even when the code
//! it ran swallowed the error.
//!
//! Folders are compared spelled the long way (Windows' TEMP is often written short, C:\Users\LONGNA~1\...) and in any
//! case, as Windows compares them; a file that doesn't exist yet counts by the folder it would go in.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

const UNSET: u8 = 0;
const OFF: u8 = 1;
const ON: u8 = 2;

static STATE: AtomicU8 = AtomicU8::new(UNSET);
static ROOTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static BLOCKED: Mutex<Vec<Blocked>> = Mutex::new(Vec::new());

/// A write the guard refused: the test that tried (its thread's name: cargo's test runner names each test's thread
/// after the test; a thread the test started has another name, or NO_TEST) and what was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocked {
    pub test: String,
    pub what: String,
}

/// The name a refusal is kept under when the thread that tried has none (a thread a test or the code it ran started).
pub const NO_TEST: &str = "(a thread with no test's name)";

/// The variable a test copy of the app gets: the folders it may write in, separated by ";".
pub const TEST_ROOTS_VAR: &str = "AUTOEQSTUDIO_TEST_ROOTS";

/// The guard turned on, with these folders allowed (more can be added with `allow`).
pub fn install(roots: &[&Path]) {
    for r in roots {
        allow(r);
    }
    STATE.store(ON, Ordering::SeqCst);
}

/// The program's start (the app calls it first thing): the guard on with AUTOEQSTUDIO_TEST_ROOTS's folders when it
/// is set (a test copy; set but empty allows none), else off. A guard already on stays on. True when it is on.
pub fn start() -> bool {
    match std::env::var_os(TEST_ROOTS_VAR) {
        Some(value) => {
            let roots: Vec<PathBuf> = value
                .to_string_lossy()
                .split(';')
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .collect();
            install(&roots.iter().map(PathBuf::as_path).collect::<Vec<_>>());
        }
        None => {
            let _ = STATE.compare_exchange(UNSET, OFF, Ordering::SeqCst, Ordering::SeqCst);
        }
    }
    is_on()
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
        ROOTS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|x| *x != r);
    }
    out
}

pub fn is_on() -> bool {
    STATE.load(Ordering::SeqCst) == ON
}

/// A path spelled the long way (C:\Users\LONGNA~1 as C:\Users\Long Name), its case as Windows has it: the deepest
/// part that exists resolved by Windows (short names, links), the rest added as written.
pub fn long_path(path: &Path) -> PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut base = full.as_path();
    let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
    let resolved = loop {
        if let Ok(p) = dunce::canonicalize(base) {
            break p;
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

/// long_path as os.path.normcase writes it (Windows' lower case, "\" between its parts): how the guard compares
/// paths (Windows ignores case), as tests\helpers\guard.py did.
pub fn long_form(path: &Path) -> String {
    crate::words::normcase(&long_path(path).to_string_lossy())
}

fn allowed(full: &str) -> bool {
    ROOTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|r| full == r || full.starts_with(&format!("{}\\", r.trim_end_matches('\\'))))
}

fn record(why: &str) {
    let test = std::thread::current().name().unwrap_or(NO_TEST).to_owned();
    BLOCKED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(Blocked {
            test,
            what: why.to_owned(),
        });
}

/// Nothing when the guard is off or the path is in an allowed folder; else the refusal, recorded with its test.
/// Before the guard is set up at all, the write stops its thread (a panic, so the test fails even when the code it
/// ran would swallow an error).
pub(crate) fn check(path: &Path, what: &str) -> io::Result<()> {
    let low = path.to_string_lossy().to_lowercase().replace('/', "\\");
    // (not files on a disk: nowhere, the console, a pipe between processes)
    if matches!(
        low.as_str(),
        "nul" | "con" | "conout$" | "conin$" | "\\\\.\\nul"
    ) || low.starts_with("\\\\.\\pipe\\")
    {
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
    let why = format!(
        "a write outside the test folders ({what}: {})",
        path.display()
    );
    record(&why);
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("test guard: {why}"),
    ))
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
