//! Timbre's backup and your files' folder. It replaces app\backup.py, app\userfiles.py, paths.first_start and
//! the words of ui\your_files.py and of Settings' backup boxes:
//!
//! - `make`: Save a backup: everything of yours in one .zip (format 1), written as "<file>.part", put on the disk, then
//!   renamed, so a power cut leaves the old file or the new one.
//! - `restore`: Load a backup: a backup's manifest read and checked, then every file of it read and checked before
//!   the first write (the limits refuse a zip bomb), and its place on this PC with it (a drive that isn't there, a
//!   read-only file there, one another program holds open, a folder you may not add to: refused, nothing written), how
//!   things are now kept first as another backup, and the files put in place under names Windows takes that can't
//!   reach outside your folders; your files' folder stays this PC's and the profiles lose the file they were made from.
//! - `userfiles`: your targets, measurements and saved EQs moved from where older copies kept them, or to a folder
//!   you choose: a move never replaces a file, the same file is never removed by another path, the records of where
//!   files came from are merged (ours first); and why a folder can't hold your files.
//! - `first_start`: a new copy, or a new folder for your files, gets the sample IEM and target and the database lists
//!   from the program's first-start folder, each folder whole or not at all.
//! - `words`: the messages of these, in the owner's words ("1 file", "2 files", "was" or "were", "(2), (3) …").
//!
//! Every file is written through base (whole or not at all; the tests' write guard sees each write), into the folders
//! the caller gives: the places worked out at start, or a test's own stand-in folders.
//!
//! Differences from 1.7.17, each a fault of 1.7.17's that this app doesn't repeat:
//! - a file dated before 1980 or after 2107 goes into a backup with the nearest date a .zip can hold (1.7.17's Save a
//!   backup stopped with an error no box showed);
//! - a backup's settings.json saved with a byte-order mark or as UTF-16 gets this PC's folder for your files and loses
//!   its profiles' sources like any other (1.7.17 restored it as it was, and this app reads such a file);
//! - after a restore, the line "Profile EQ files weren't restored because Equalizer APO isn't installed" shows only
//!   when Equalizer APO isn't installed (1.7.17 said it for a profile left out for an Include: line too);
//! - a folder link inside your folders (a junction) is neither backed up nor moved, nor walked into: 1.7.17 walked
//!   into a junction, so a move took the files out of the folder it led to;
//! - when the merged record of where your files came from can't be saved, the older copy's record stays for the next
//!   start (1.7.17 removed it anyway, and the records were lost);
//! - a backup holding a file and a folder whose names differ only in capitals ("x" and "X/y.txt": one name to
//!   Windows) is refused as damaged; one whose file can't be written at its place on this PC is refused with the words
//!   its write gives: a drive that isn't there (an unplugged USB disk, an offline network drive), a folder there, a
//!   file where its folder goes, a read-only file, a file another program holds open (as Excel holds a .csv), a folder
//!   this Windows user may not add to (Equalizer APO's, when its installer didn't let every user write there). Nothing
//!   is written in any of these cases (1.7.17 wrote the copy kept before the restore, settings.json and the files
//!   before it, then stopped with an error);
//! - a backup's names holding < > " | ? *, a part longer than Windows takes (255 UTF-16 units: an emoji counts 2), or
//!   a name or its place on this PC longer than LONGEST_PATH (32,000 characters), are left out, as Windows' device
//!   names always were (1.7.17 wrote the copy kept first, settings.json and the files before such a name, then stopped
//!   with an error);
//! - a backup made by hand with very deep names is checked in memory and time in step with its size (1.7.17 kept every
//!   folder of every name as a text of its own to find a name that is a file and a folder too: 258 MB for one name
//!   16,000 folders deep, so a backup of a few MB could take all the PC's memory after the Yes).
//!
//! And one this app can't do the same: a backup packed another way than deflate (bzip2, LZMA; made by another
//! program: 1.7.17's own never are) is refused, as no backup when its manifest is packed so, else as damaged. The .zip
//! library takes deflate only (plan 1.3).

pub mod first_start;
pub mod make;
mod py;
pub mod restore;
pub mod userfiles;
pub mod words;

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use base::places::Places;

pub use make::{Made, default_name, make};
pub use restore::{Manifest, Restored, read, restore};
pub use userfiles::Moved;

/// The format a backup's manifest names: a backup of a newer format is refused.
pub const FORMAT: i64 = 1;
/// The app a backup is of, in its manifest: the app's name up to 1.7.17, kept so that each version reads the others'
/// backups.
pub const BACKUP_OF: &str = "AutoEQ Studio";
/// The main folder's data files a backup holds, below the data folder.
pub const DATA_FILES: [&str; 4] = ["settings.json", "eq/settings.json", "eq/history.json", "eq/listen.json"];
/// A backup's folders of your files (the names backups have always had: one made before the Targets, Measurements
/// and Saved EQs folders restores into them, and one made now into an older copy).
pub const FOLDERS: [&str; 2] = ["inputs", "output"];
/// A backup's folder of the profiles' EQ files (Equalizer APO's "Timbre\profiles").
pub const PROFILES: &str = "apo-profiles";
/// A backup's name of the record of where your files came from (data\eq\sources.json here).
pub const SOURCES: &str = "inputs/sources.json";
/// A backup's manifest.
pub const MANIFEST: &str = "backup.json";
/// The largest file of a backup, unpacked, in bytes (a zip bomb unpacked whole ran out of memory).
pub const MAX_FILE: u64 = 50_000_000;
/// The largest a backup's files may be together, unpacked, in bytes.
pub const MAX_TOTAL: u64 = 500_000_000;
/// The largest manifest read, in bytes.
pub const MAX_MANIFEST: u64 = 1_000_000;
/// The longest name of a backup's file, and the longest place on this PC it is written to, in UTF-16 units as Windows
/// counts: Windows takes a whole path of up to about 32,700 (32,698 on this PC's drive C:, measured with Rust 1.100.1,
/// 2026-12-21, where Microsoft's pages say about 32,767), and a save's temporary file is longer than the file. A
/// longer one is left out.
pub const LONGEST_PATH: usize = 32_000;

/// Where the things a backup holds are on this PC: the places worked out at start (or a test's), and Equalizer APO's
/// profiles folder when APO is found.
#[derive(Clone, Debug, PartialEq)]
pub struct Yours {
    /// The data folder: settings.json, eq\…, and backups\ for the copies kept before a restore.
    pub data: PathBuf,
    pub targets: PathBuf,
    pub measurements: PathBuf,
    pub saved_eqs: PathBuf,
    /// data\eq\sources.json: which database each of your files came from.
    pub sources: PathBuf,
    /// Equalizer APO's "Timbre\profiles" folder, None when APO isn't found.
    pub apo_profiles: Option<PathBuf>,
}

impl Yours {
    pub fn of(places: &Places, apo_profiles: Option<PathBuf>) -> Yours {
        Yours {
            data: places.data.clone(),
            targets: places.targets.clone(),
            measurements: places.measurements.clone(),
            saved_eqs: places.saved_eqs.clone(),
            sources: places.sources.clone(),
            apo_profiles,
        }
    }

    /// The main settings file, whose files_folder names this PC's folder for your files.
    pub fn settings(&self) -> PathBuf {
        self.data.join("settings.json")
    }

    /// (name in a backup, the folder it's in on this PC) for your files.
    pub(crate) fn folders(&self) -> [(&'static str, &Path); 3] {
        [("inputs/target", &self.targets), ("inputs/measurement", &self.measurements), ("output", &self.saved_eqs)]
    }
}

/// Why a backup couldn't be made, read or restored.
#[derive(Debug)]
pub enum Error {
    /// The app's own words: a file that isn't a backup, one from a newer Timbre, a damaged one.
    Words(String),
    /// A file that couldn't be read or written, in the words Python gave its OSError ("[Errno 13] Permission denied:
    /// '…'", "[WinError 32] The process cannot access the file …: '…'").
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Words(w) => f.write_str(w),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Error {
        Error::Io(e)
    }
}
