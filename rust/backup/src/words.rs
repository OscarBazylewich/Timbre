//! The messages of your files' folder and of Backup (ui\your_files.py and Settings' backup boxes), in the owner's
//! words: "file" or "files" and "was" or "were" chosen by the count, and "(2), (3) …" when a renamed copy got (3) or
//! more (the owner decided this: not "file(s)", nor "were renamed with (2)" for any count).

use std::fmt::Display;
use std::path::Path;

use crate::{Made, Manifest, Moved, Restored};

/// The title of every box about your files' folder (the offer, Change…'s questions, refusals and messages).
pub const FILES_TITLE: &str = "Your AutoEQ Studio files";
/// The title of the box of a backup that couldn't be saved.
pub const BACKUP_TITLE: &str = "Backup";
/// The title of Load a backup's boxes (refusals, the question, the restored box).
pub const LOAD_TITLE: &str = "Load a backup";
/// The first line of the offer to move files from an older copy.
pub const STORED_IN: &str = "Your targets, measurements, and saved EQs are stored in:";
/// The second line of Change…'s question when there are files to move.
pub const MOVE_AND_RESTART: &str =
    "Existing files won't be overwritten. AutoEQ Studio will restart to apply the change.";
/// What the restored box adds when profiles' EQ files were left out because Equalizer APO isn't installed.
pub const NO_APO: &str = "\n\nProfile EQ files weren't restored because Equalizer APO isn't installed. Install \
                          Equalizer APO, then restore the backup again.";

/// "1 file", "2 files", "0 profiles": a count of 1 takes the word without its "s".
pub fn count(n: i64, word: &str) -> String {
    if n == 1 { format!("{n} {word}") } else { format!("{n} {word}s") }
}

/// "1 file", "2 files".
pub fn files(n: usize) -> String {
    count(n as i64, "file")
}

/// The message after a move: "Moved 3 files to <folder>." and, when files were kept beside others of their names,
/// "2 had duplicate names and were renamed with (2) to keep both copies." ("(2), (3) …" once a copy got (3)).
/// `root`: your files' folder the files went into (after Change… or "Select a different folder…", the new one).
pub fn moved_words(root: &Path, m: &Moved) -> String {
    let mut words = format!("Moved {} to {}.", files(m.moved), root.display());
    if m.renamed > 0 {
        let copies = if m.highest <= 2 { "(2)" } else { "(2), (3) …" };
        let was = if m.renamed == 1 { "was" } else { "were" };
        words.push_str(&format!(
            "\n\n{} had duplicate names and {was} renamed with {copies} to keep both copies.",
            m.renamed
        ));
    }
    words
}

/// The offer at Make an EQ's first opening (its first line is STORED_IN): your files' folder, the files found and
/// where.
pub fn offer(root: &Path, n: usize, places: &[String]) -> String {
    format!(
        "{}\n\nFound {} from a previous version in:\n{}\n\nMove them to the current folder? Existing files won't be \
         overwritten.",
        root.display(),
        files(n),
        places.join("\n")
    )
}

/// The offer's move that failed: the files left are offered again at the next start.
pub fn move_failed_at_start(e: &dyn Display) -> String {
    format!("Couldn't move all files ({e}). You'll be prompted for the remaining files next time AutoEQ Studio starts.")
}

/// Change…'s question when the folder now holds files (its second line is MOVE_AND_RESTART).
pub fn move_question(n: usize, folder: &Path) -> String {
    format!("Move {} to {}?", files(n), folder.display())
}

/// Change…'s question when the folder now holds none (Yes / No).
pub fn use_question(folder: &Path) -> String {
    format!("Use {} for your files? AutoEQ Studio will restart to apply the change.", folder.display())
}

/// Change…'s move that failed: the folder stays as it was.
pub fn move_failed_on_change(e: &dyn Display, old: &Path, new: &Path) -> String {
    format!(
        "Couldn't move all files ({e}). Still using {}; files already moved are in {}.",
        old.display(),
        new.display()
    )
}

/// The window's line after Save a backup (for 10 s).
pub fn saved(made: &Made, dest: &Path) -> String {
    format!(
        "Saved {} ({}) to {}",
        count(made.files as i64, "file"),
        count(made.profiles as i64, "profile"),
        dest.display()
    )
}

/// The box of a backup that couldn't be saved (BACKUP_TITLE).
pub fn couldnt_save(e: &dyn Display) -> String {
    format!("Couldn't save backup: {e}")
}

/// Load a backup's question (Yes / No).
pub fn restore_question(m: &Manifest) -> String {
    format!(
        "Restore backup from {} ({}, {})?\n\nThis replaces your current settings, History, profiles, and matching \
         files (other files are kept). Your current data is backed up first, then the app restarts.",
        m.made,
        count(m.files, "file"),
        count(m.profiles, "profile")
    )
}

/// The box after a restore, before the app starts again; it names Equalizer APO only when profiles' EQ files were
/// left out because APO isn't installed (1.7.17 named it for a profile left out for its Include: line too).
pub fn restored(r: &Restored) -> String {
    format!(
        "Restored {}. Your previous data was backed up to {}.{}\n\nAutoEQ Studio will now restart.",
        count(r.files as i64, "file"),
        r.kept,
        if r.no_apo.is_empty() { "" } else { NO_APO }
    )
}

/// The box of a restore that failed.
pub fn couldnt_restore(e: &dyn Display) -> String {
    format!("Couldn't restore backup: {e}")
}
