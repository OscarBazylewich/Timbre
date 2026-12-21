//! Save a backup and Load a backup (plan 2.7's backup_*; ui\settings_screen.py's make_backup and load_backup over the
//! backup crate): each runs off the window's thread (a backup can reach 500 MB unpacked). After a restore nothing is
//! saved before the app starts again: the switcher writes nothing more and the poll stops (the page's box says the
//! app will restart, then asks for the restart). For W3.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use backup::Yours;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event};
use crate::eq::{Studio, words};
use crate::shell::shell;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackupPath {
    pub path: String,
}

/// What Save a backup wrote, and the window's line for it (10 s).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct BackupSaved {
    #[serde(flatten)]
    pub made: backup::Made,
    /// "Saved N file(s) (M profile(s)) to <path>".
    pub words: String,
}

/// A backup read before its restore: its manifest, and the question.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct BackupRead {
    #[serde(flatten)]
    pub manifest: backup::Manifest,
    /// "Restore backup from <date> (N files, M profiles)?…".
    pub question: String,
}

/// What a restore did, and the box's words (which end "AutoEQ Studio will now restart.").
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct BackupRestored {
    #[serde(flatten)]
    pub restored: backup::Restored,
    pub words: String,
}

pub const COMMANDS: &[Command] = &[
    Command::new::<BackupPath, BackupSaved>("backup_save"),
    Command::new::<BackupPath, BackupRead>("backup_read"),
    Command::new::<BackupPath, BackupRestored>("backup_restore"),
];

pub const EVENTS: &[Event] = &[];

/// Where your things are, with Equalizer APO's profiles folder when APO is found.
fn yours(s: &Studio) -> Result<Yours, CmdError> {
    let apo = shell(s)?.with_sw(s, |sw| sw.apo().found().then(|| sw.apo().profiles()));
    Ok(Yours::of(&s.places, apo))
}

fn path_of(a: &BackupPath) -> Result<PathBuf, CmdError> {
    if a.path.is_empty() {
        return Err(CmdError::Missing { field: "path".to_owned() });
    }
    Ok(PathBuf::from(&a.path))
}

/// Save a backup (SH-SE-14, SW-111 to 113): everything of yours in one .zip; an error is the box "Backup"'s words.
pub fn backup_save(s: &Studio, a: BackupPath) -> Result<BackupSaved, CmdError> {
    let dest = path_of(&a)?;
    let made = backup::make(&dest, &yours(s)?, &*s.clock).map_err(|e| words(backup::words::couldnt_save(&e)))?;
    Ok(BackupSaved { words: backup::words::saved(&made, &dest), made })
}

/// A backup read before Load a backup's question (SW-114): one that isn't a backup, newer or damaged says why (the
/// box "Load a backup").
pub fn backup_read(_s: &Studio, a: BackupPath) -> Result<BackupRead, CmdError> {
    let src = path_of(&a)?;
    let manifest = backup::read(&src).map_err(|e| words(e.to_string()))?;
    Ok(BackupRead { question: backup::words::restore_question(&manifest), manifest })
}

/// Load a backup, after its question (SW-115, 116): Listen's sound stopped; every file read and checked before the
/// first write, how things are now kept first; then nothing more is saved before the restart (the switcher read-only,
/// the poll stopped). An error: "Couldn't restore backup: <error>".
pub fn backup_restore(s: &Studio, a: BackupPath) -> Result<BackupRestored, CmdError> {
    let part = shell(s)?;
    let src = path_of(&a)?;
    part.life.stop_sound();
    let restored = backup::restore(&src, &yours(s)?, None::<&Path>, &*s.clock)
        .map_err(|e| words(backup::words::couldnt_restore(&e)))?;
    part.stopped.store(true, Ordering::SeqCst);
    part.with_sw(s, switcher::Switcher::stop_writing);
    Ok(BackupRestored { words: backup::words::restored(&restored), restored })
}
