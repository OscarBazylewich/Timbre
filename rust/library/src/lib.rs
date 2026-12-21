//! AutoEQ Studio's This PC (app\eq\library.py): the frequency-response files found in your folders, for Find…, Other
//! measurements and Sources.
//!
//! - The folders: your Downloads, Documents, Desktop and Music (and OneDrive's Documents and Desktop), or the folders
//!   chosen in Sources, plus the app's Targets and Measurements. The search runs on a thread of its own; which of the
//!   folders exist is looked at there too (a network folder that doesn't answer never holds a window).
//! - The walk (`walk`): .txt, .csv, .tsv and .frd files, at most 16 folders deep; never into a link or a junction,
//!   hidden "." folders, system and tool folders, the program's and the app's own folders, or another copy's
//!   downloads folder. OneDrive's online-only files are counted, never read (reading one downloads it).
//! - A file counts (`sniff`) when it holds at least 32 rising frequency/value rows covering 100 Hz to 8 kHz and is 3
//!   MB at most. The same test tells a download whole (`points`, for databases' download).
//! - The groups (`group`): a device's channel and seating files in one folder are one row ("GATe Wide L1" … "R5"),
//!   each a target or a measurement by its folder or name, with an id that stays the same through every search.
//! - The cache (`cache`): cache\library.json, so a file of the same time and size isn't read again, in 1.7.17's form
//!   (each reads the other's).
//! - `Library`: the list in use, the search (not again for the same folders within a minute unless asked), and the
//!   app's two folders searched again at once after a change of yours (`refresh_app`).

mod cache;
mod group;
mod py;
mod search;
mod sniff;
mod walk;

pub use cache::{CacheEntry, cache_value, good_cache};
pub use group::{AppFolders, Group, group, guess_kind, sort};
pub use py::{expanduser, expandvars};
pub use search::{
    Folders, Library, LibraryNews, LibraryStatus, NOT_IN_LIST, RESCAN_AFTER, Step, Vars, asked_for, default_folders,
    usual_folders,
};
pub use sniff::{MAX_BYTES, Sniff, points, sniff, sniff_text};
pub use walk::{CLOUD_ONLY, Found, MAX_DEPTH, SKIP_DIRS, Walked, cloud_only, walk, walk_as_if};
