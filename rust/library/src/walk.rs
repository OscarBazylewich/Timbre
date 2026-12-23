//! The walk through a folder (library.py's _walk): the curve files under it, in the order 1.7.17 met them.

use std::collections::HashSet;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base::{places, words};
use store::inputs::EXTS;

/// Folders deeper than this under a searched folder aren't gone into.
pub const MAX_DEPTH: usize = 16;

/// Folders never gone into, by name in any case: tools' and Windows' own, caches and temporary files.
pub const SKIP_DIRS: &[&str] = &[
    ".venv",
    "venv",
    "env",
    "node_modules",
    ".git",
    ".svn",
    "__pycache__",
    "site-packages",
    "appdata",
    "$recycle.bin",
    "system volume information",
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "recovery",
    "msocache",
    ".cache",
    "cache",
    "temp",
    "tmp",
    "$windows.~bt",
    "$winreagent",
];

/// The file attributes of a file that isn't on this PC (OneDrive's online-only files): recall on open, recall on data
/// access, offline. Reading such a file downloads it.
pub const CLOUD_ONLY: u32 = 0x40000 | 0x400000 | 0x1000;

/// Whether a file with these attributes is online only.
pub fn cloud_only(attributes: u32) -> bool {
    attributes & CLOUD_ONLY != 0
}

/// A curve file the walk met: its path as the walk spelled it, its time as Python's st_mtime (seconds since 1970)
/// and its size.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub path: String,
    pub mtime: f64,
    pub size: u64,
}

/// What the walk tells, one file at a time.
#[derive(Clone, Debug, PartialEq)]
pub enum Walked {
    /// An online-only file: counted, never read.
    Cloud,
    /// A curve file to read (counted as seen).
    File(Found),
    /// A curve file whose name Windows holds as no text (a lone UTF-16 half): counted as seen, but it can't be shown or
    /// used by its name, so it is left out.
    Unnamed,
}

/// st_mtime as Python gives it on Windows: the whole seconds rounded down and the nanoseconds after them (never
/// negative) added as floats (CPython's FILE_TIME_to_time_t_nsec and fill_time), so a time before 1970 too: -0.3 s
/// is -1 + 0.7, -0.29999999999999993.
fn py_time(t: SystemTime) -> f64 {
    let (secs, nanos) = match t.duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as i64, d.subsec_nanos()),
        Err(e) => {
            let before = e.duration();
            match before.subsec_nanos() {
                0 => (-(before.as_secs() as i64), 0),
                n => (-(before.as_secs() as i64) - 1, 1_000_000_000 - n),
            }
        }
    };
    secs as f64 + f64::from(nanos) * 1e-9
}

/// A downloads folder of another copy of Timbre (a test copy, an unzipped one) or of AutoEQ Local: online
/// databases' entries, not your own curves (beside it, 1.7.17's app\eq\databases.py, AutoEQ Local's
/// app\databases.py, or the new app's exe, by its own name or as cargo builds it: run from its folder, a copy keeps
/// its downloads beside the exe).
fn app_downloads(parent: &Path, name: &str) -> bool {
    words::lower(name) == "downloads"
        && [
            parent.join("app").join("eq").join("databases.py"),
            parent.join("app").join("databases.py"),
            parent.join(format!("{}.exe", places::NAME)),
            parent.join(format!("{}.exe", places::OLD_NAME)),
            parent.join("autoeq-studio.exe"),
        ]
        .iter()
        .any(|p| p.is_file())
}

fn is_curve_name(name: &str) -> bool {
    let low = words::lower(name);
    EXTS.iter().any(|e| low.ends_with(e))
}

/// Every curve file under `root`, told to `f` as the walk meets them: depth first, a folder's later subfolders before
/// its earlier ones (1.7.17's stack), never into a folder of `skip` (normcase'd paths), SKIP_DIRS, a "." folder,
/// another copy's downloads, a link or a junction (junctions back to the folder above made 1.7.17's search go round,
/// 3^16 folders; a file link to \\server\share made it open a network path). A folder that can't be read, and a file
/// whose details can't be, is passed over.
pub fn walk(root: &str, skip: &HashSet<String>, f: &mut dyn FnMut(Walked)) {
    walk_as_if(root, skip, &|_, attributes| attributes, f)
}

/// walk, with each file's attributes as `attributes(name, Windows' attributes)` gives them: a test can't make a file
/// online only, so it gives such attributes to files of its own.
pub fn walk_as_if(
    root: &str,
    skip: &HashSet<String>,
    attributes: &dyn Fn(&str, u32) -> u32,
    f: &mut dyn FnMut(Walked),
) {
    let mut stack: Vec<(PathBuf, usize)> = vec![(PathBuf::from(root), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if skip.contains(&words::normcase(&dir.to_string_lossy())) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        let entries: Vec<fs::DirEntry> = entries.flatten().collect();
        for e in entries {
            let Ok(kind) = e.file_type() else { continue };
            // (Windows counts a junction as a link too: neither is followed)
            if kind.is_symlink() {
                continue;
            }
            let name = e.file_name();
            let name = name.to_string_lossy();
            if kind.is_dir() {
                if depth < MAX_DEPTH
                    && !SKIP_DIRS.contains(&words::lower(&name).as_str())
                    && !name.starts_with('.')
                    && !app_downloads(&dir, &name)
                {
                    stack.push((e.path(), depth + 1));
                }
                continue;
            }
            if !is_curve_name(&name) {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            if cloud_only(attributes(&name, meta.file_attributes())) {
                f(Walked::Cloud);
                continue;
            }
            let Ok(modified) = meta.modified() else { continue };
            match e.path().into_os_string().into_string() {
                Ok(path) => f(Walked::File(Found { path, mtime: py_time(modified), size: meta.len() })),
                Err(_) => f(Walked::Unnamed),
            }
        }
    }
}
