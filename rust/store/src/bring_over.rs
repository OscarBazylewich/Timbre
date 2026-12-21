//! Your AutoEQ Local files brought into AutoEQ Studio, once (app\eq\bring_over.py): its database lists and timing
//! (data\cache\), your targets and measurements (inputs\target and inputs\measurement, into Targets and
//! Measurements), your saved EQs (output\, into Saved EQs), its downloads, its record of where files came from
//! (inputs\sources.json, merged into the app's: the app's own records first), and last its History, EQs to compare
//! and Make an EQ settings (data\, into data\eq\).
//!
//! Only at Make an EQ's first opening (the EQ part has no settings.json yet), only in a copy that isn't installed
//! (an installed copy starts fresh: the owner's choice, 2026-10-11) and never when only the data folder is moved
//! (AUTOEQSTUDIO_DATA alone, a test: the files would land in the real main folder). Copied, never moved, each file
//! whole or not at all; a file already there is kept; no folder link is followed (a junction back to a folder above
//! made the walk go round). The settings go last because they mark it done: a bring-over cut halfway is finished at
//! the next start. Left behind: the logs and the rig builds' download cache (AutoEQ Local's build tools').

use std::io;
use std::path::{Path, PathBuf};

use base::files::{self, RETRIES};
use base::places::Places;
use base::pyjson::Value;
use base::words::{Call, worded};

/// The cache files that come along (timing.json: how long runs took on this PC, for the time estimates).
pub const CACHE_FILES: [&str; 4] = ["databases.json", "squigsites.json", "library.json", "timing.json"];
/// The data files, the settings last.
const DATA_FILES: [&str; 3] = ["history.json", "listen.json", "settings.json"];

/// Where AutoEQ Local's files go in this app.
#[derive(Clone, Debug, PartialEq)]
pub struct Destinations {
    /// data\eq: History, EQs to compare and the settings (whose being there says it is done).
    pub eq_data: PathBuf,
    pub cache: PathBuf,
    pub sources: PathBuf,
    /// (AutoEQ Local's folder below its main folder, this app's folder).
    pub folders: Vec<(&'static str, PathBuf)>,
}

impl Destinations {
    pub fn of(places: &Places) -> Destinations {
        Destinations {
            eq_data: places.eq_data.clone(),
            cache: places.cache.clone(),
            sources: places.sources.clone(),
            folders: vec![
                (r"inputs\target", places.targets.clone()),
                (r"inputs\measurement", places.measurements.clone()),
                ("output", places.saved_eqs.clone()),
                ("downloads", places.downloads.clone()),
            ],
        }
    }

    fn settings(&self) -> PathBuf {
        self.eq_data.join("settings.json")
    }
}

/// Whether there is something to bring and nothing of this app's yet (bring_over.needed).
pub fn needed(places: &Places) -> bool {
    places.bring_over_allowed() && places.autoeq_local().is_some() && !places.eq_settings.exists()
}

/// The status line after a bring-over (12 s on the page).
pub fn imported_words(n: usize) -> String {
    format!("Imported {n} files from AutoEQ Local. Your original AutoEQ Local files were kept.")
}

/// AutoEQ Local's files brought over from where the places find it (bring_over.bring_over()): the files copied, none
/// when there is nothing to bring or the app has its own settings already.
pub fn bring_over(places: &Places) -> io::Result<Vec<PathBuf>> {
    match places.autoeq_local() {
        Some(source) => bring_over_from(&source, &Destinations::of(places)),
        None => Ok(Vec::new()),
    }
}

/// A file copied whole when it is there and nothing is at its place yet (bring_over._copy_file).
fn copy_file(src: &Path, dst: &Path, done: &mut Vec<PathBuf>) -> io::Result<()> {
    if src.is_file() && !dst.exists() {
        if let Some(folder) = dst.parent() {
            files::make_folder(folder).map_err(worded(Call::Windows, folder))?;
        }
        files::copy_atomic(src, dst, RETRIES).map_err(worded(Call::Windows, dst))?;
        done.push(dst.to_path_buf());
    }
    Ok(())
}

/// A folder's files copied below `to`, folder by folder as os.walk goes (a folder's files, then each of its folders
/// in turn); a folder link or junction is not gone into.
fn copy_tree(from: &Path, to: &Path, done: &mut Vec<PathBuf>) -> io::Result<()> {
    let Ok(entries) = std::fs::read_dir(from) else { return Ok(()) };
    let (mut folders, mut names) = (Vec::new(), Vec::new());
    for entry in entries.flatten() {
        let path = entry.path();
        // (is_dir follows a link, as Python's scandir sorted them; a link to a folder is then left out)
        if path.is_dir() {
            if !entry.file_type().is_ok_and(|t| t.is_symlink()) {
                folders.push(entry.file_name());
            }
        } else {
            names.push(entry.file_name());
        }
    }
    for n in names {
        copy_file(&from.join(&n), &to.join(&n), done)?;
    }
    for f in folders {
        copy_tree(&from.join(&f), &to.join(&f), done)?;
    }
    Ok(())
}

/// AutoEQ Local's record of where files came from added to the app's for the files it has none of (its own first);
/// written (and counted as done) only when something was added. A file of either that can't be read: nothing.
pub fn merge_sources(theirs: &Path, ours: &Path, done: &mut Vec<PathBuf>) {
    let read = |p: &Path| files::read_json(p).unwrap_or(Value::Dict(Default::default()));
    let (Value::Dict(theirs), Value::Dict(mut merged)) = (read(theirs), read(ours)) else { return };
    let new: Vec<(String, Value)> = theirs.into_iter().filter(|(k, _)| !merged.contains_key(k)).collect();
    if new.is_empty() {
        return;
    }
    merged.extend(new);
    // (as 1.7.17: a record that couldn't be saved is not kept, and the file still counts as brought)
    let _ = files::write_json(ours, &Value::Dict(merged), Some(1));
    done.push(ours.to_path_buf());
}

/// AutoEQ Local's files brought over from `source` (its main folder) to `to`: the files copied, in the order they
/// were, none when this app has its own settings already.
pub fn bring_over_from(source: &Path, to: &Destinations) -> io::Result<Vec<PathBuf>> {
    let mut done = Vec::new();
    if to.settings().exists() {
        return Ok(done);
    }
    let data = source.join("data");
    for n in CACHE_FILES {
        copy_file(&data.join("cache").join(n), &to.cache.join(n), &mut done)?;
    }
    for (name, dst) in &to.folders {
        copy_tree(&source.join(name), dst, &mut done)?;
    }
    let theirs = source.join("inputs").join("sources.json");
    if theirs.is_file() {
        if to.sources.exists() {
            merge_sources(&theirs, &to.sources, &mut done);
        } else {
            copy_file(&theirs, &to.sources, &mut done)?;
        }
    }
    // (the settings last: they mark it done)
    for n in DATA_FILES {
        copy_file(&data.join(n), &to.eq_data.join(n), &mut done)?;
    }
    Ok(done)
}
