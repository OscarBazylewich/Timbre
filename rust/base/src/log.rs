//! The app's log, app.log in the data folder (start.py's open_log and _Stamped): all the app's own lines and its
//! errors go there, every line starting with the local time "YYYY-MM-DD HH:MM:SS  ". A log over 1,000,000 bytes when
//! the app starts becomes app.log.old (left as it is when another program holds it: this one just adds to it). Lines
//! end in CRLF, as Python's text mode wrote them on Windows. The log is the one file only ever added to, not saved
//! in one step: a crash can cut its last line, and nothing reads it back.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use crate::clock::Clock;
use crate::files;
use crate::words::{Call, worded};

/// The size above which the log is set aside as app.log.old when the app starts.
pub const ROTATE_ABOVE: u64 = 1_000_000;

pub struct Log {
    path: PathBuf,
    open: Mutex<(File, bool)>,
    clock: Arc<dyn Clock>,
}

impl Log {
    /// The log at `path` opened to add to: its folder made, and set aside as "<path>.old" first when over
    /// ROTATE_ABOVE bytes. An error has Python's words, the file named (the box of a failed start shows it).
    pub fn open(path: &Path, clock: Arc<dyn Clock>) -> io::Result<Log> {
        if let Some(folder) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            files::make_folder(folder).map_err(worded(Call::Windows, folder))?;
        }
        if std::fs::metadata(path).is_ok_and(|m| m.len() > ROTATE_ABOVE) {
            let old = PathBuf::from(format!("{}.old", path.display()));
            let _ = files::replace(path, &old);
        }
        let file = files::open_append(path).map_err(worded(Call::Open, path))?;
        Ok(Log { path: path.to_path_buf(), open: Mutex::new((file, true)), clock })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Text added as it comes (as print() wrote it): the time before the first characters of each line.
    pub fn write(&self, text: &str) -> io::Result<()> {
        let stamp = format!("{}  ", self.clock.now().stamp());
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        let (file, at_start) = &mut *open;
        let out = stamped(text, at_start, &stamp);
        file.write_all(out.replace('\n', "\r\n").as_bytes())
    }

    /// One line (print()'s line end added).
    pub fn line(&self, text: &str) -> io::Result<()> {
        self.write(&format!("{text}\n"))
    }
}

/// The text with the stamp before each line's first characters: at the very start, and after each "\n" that more
/// text follows. `at_start` carries over from one write to the next (a write that ended without "\n" continues its
/// line).
pub fn stamped(text: &str, at_start: &mut bool, stamp: &str) -> String {
    let mut out = String::with_capacity(text.len() + stamp.len());
    for piece in text.split_inclusive('\n') {
        if *at_start {
            out.push_str(stamp);
        }
        out.push_str(piece);
        *at_start = piece.ends_with('\n');
    }
    out
}

static APP_LOG: RwLock<Option<Arc<Log>>> = RwLock::new(None);

/// The app's log: what `say` writes to from then on.
pub fn install(log: Log) -> Arc<Log> {
    let log = Arc::new(log);
    *APP_LOG.write().unwrap_or_else(|e| e.into_inner()) = Some(log.clone());
    log
}

/// A line in the app's log; on the error output while no log is open (in tests, where cargo shows it with the test).
pub fn say(text: &str) {
    let log = APP_LOG.read().unwrap_or_else(|e| e.into_inner()).clone();
    match log {
        Some(log) => {
            let _ = log.line(text);
        }
        None => eprintln!("{text}"),
    }
}
