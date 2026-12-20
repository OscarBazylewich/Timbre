//! One change of a file at a time (history.py's, listening.py's and rigs.py's locks): the commands run on several
//! threads at once, and two saves that each read the file, change it and write it back would lose one change. Each
//! file has its own lock, whichever value of this crate writes it.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use base::words;

type Lock = Arc<Mutex<()>>;

fn locks() -> &'static Mutex<HashMap<String, Lock>> {
    static LOCKS: OnceLock<Mutex<HashMap<String, Lock>>> = OnceLock::new();
    LOCKS.get_or_init(Default::default)
}

/// The lock of one file (by its path in any case, as Windows names files).
pub(crate) fn of(path: &Path) -> Lock {
    let key = words::normcase(&path.to_string_lossy());
    locks().lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_default().clone()
}

/// The file's lock held (a thread that stopped while holding it leaves the file as whole as any write does).
pub(crate) fn hold(lock: &Lock) -> MutexGuard<'_, ()> {
    lock.lock().unwrap_or_else(|e| e.into_inner())
}
