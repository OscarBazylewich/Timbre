//! A profile's EQ updated in place, and Undo of it (app\switcher\core.py's update_profile, restore_profile and
//! _save_or_put_back): Use on device › Update a profile, and a profile's EQ changed live from Make an EQ. Its name, its
//! file's name, the devices that have it and where it is on stay, and Equalizer APO reads its file again, so they hear
//! it at once. Every read comes before the first write, so a refusal changes nothing; a save that fails puts the file
//! and the record back. Undo puts the file back byte for byte, with the record's fields as they were, but only while
//! the file is still what the update wrote: a change made since by another program is never lost.

use std::io;
use std::path::Path;

use base::files;
use base::pyjson::{Dict, Value};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::profiles::{Error, read_eq};
use crate::py::{Call, worded};
use crate::state::{Switcher, Told, What};

/// The fields of a profile's record that an update changes, and its Undo puts back.
const UPDATED: [&str; 5] = ["filters", "preamp", "graphic", "changed", "source"];

/// What Undo of an update needs: update_profile's answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Update {
    /// The profile's file before the update; none when it had none (Undo removes the file then).
    pub raw: Option<Vec<u8>>,
    /// What the update wrote: Undo acts only while the file is still this.
    pub written: Vec<u8>,
    /// The updated fields of the record as they were (those it had).
    #[ts(type = "Record<string, unknown>")]
    pub rec: Value,
}

/// What Undo of an update did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Restore {
    Done,
    /// The profile was deleted meanwhile.
    Deleted,
    /// Its file isn't what the update wrote (another program changed it): left as it is.
    Changed,
}

impl Restore {
    /// What Make an EQ says when Undo of Update can't be done, for the profile of this name (none when it was done).
    pub fn words(self, name: &str) -> Option<String> {
        match self {
            Restore::Done => None,
            Restore::Deleted => Some(format!("Can't undo: “{name}” was deleted from Profiles")),
            Restore::Changed => Some(format!("Can't undo: “{name}” was modified externally after the update")),
        }
    }
}

/// A file's bytes, or none when it isn't there.
fn bytes_if_there(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(worded(Call::Open, path)(e)),
    }
}

impl Switcher {
    /// A profile's record to change (none when it has none, or an empty one).
    fn profile_record_mut(&mut self, pid: &str) -> Option<&mut Dict> {
        match self.profiles_mut().get_mut(pid) {
            Some(Value::Dict(p)) if !p.is_empty() => Some(p),
            _ => None,
        }
    }

    /// The settings saved after a profile's file was written (an update, its Undo); when the save fails, the profile's
    /// record (`kept`) and its file (`raw`: its bytes before, none: it had no file) as they were, then the error:
    /// else its devices would play the new file while the settings on the disk said the old one.
    fn save_or_put_back(&mut self, pid: &str, kept: Dict, file: &Path, raw: Option<&[u8]>) -> io::Result<()> {
        let Err(e) = self.save() else { return Ok(()) };
        if let Some(Value::Dict(p)) = self.profiles_mut().get_mut(pid) {
            *p = kept;
        }
        let _ = match raw {
            None => files::remove_file(file),
            Some(b) => files::write_atomic(file, b),
        };
        Err(e)
    }

    /// A profile's EQ replaced by the EQ file at `path` (a result of Make an EQ, or its EQ by hand begun from it).
    /// `source`: the profile's new "From" file (none: it stays). Returns what Undo needs. A profile that is gone: "This
    /// profile no longer exists"; refused without APO's config folder (as an import is), while read-only, and for a
    /// file a profile can't hold (eqfile's words).
    pub fn update_profile(&mut self, pid: &str, path: &Path, source: Option<&str>) -> Result<Update, Error> {
        let Some(name) = self.profile_file(pid) else {
            return Err(io::Error::other("This profile no longer exists").into());
        };
        if self.apo.config.is_none() {
            // (the profiles folder would be relative: 1.7.17 wrote the profile's file in the folder the app was
            // started from)
            return Err(
                io::Error::other("Equalizer APO isn't installed. Install it to import and save profiles.").into()
            );
        }
        self.require_writable()?;
        let (raw, info) = read_eq(path)?;
        let file = self.apo.profiles().join(&name);
        // (a profile whose file is gone: the update makes it again, and Undo removes it)
        let old = bytes_if_there(&file)?;
        let kept = self.profile_record_mut(pid).map(|p| p.clone()).unwrap_or_default();
        let rec: Dict = UPDATED.iter().filter_map(|k| kept.get(*k).map(|v| ((*k).to_owned(), v.clone()))).collect();
        let folder = self.apo.profiles();
        files::make_folder(&folder).map_err(worded(Call::Windows, &folder))?;
        files::write_atomic(&file, &raw).map_err(worded(Call::Windows, &file))?;
        let stamp = self.clock.now().minute_stamp();
        if let Some(p) = self.profile_record_mut(pid) {
            p.insert("filters".to_owned(), Value::Int(info.filters as i64));
            p.insert("preamp".to_owned(), Value::Float(info.preamp));
            p.insert("graphic".to_owned(), Value::Bool(info.graphic));
            p.insert("changed".to_owned(), Value::Str(stamp));
            if let Some(source) = source.filter(|s| !s.is_empty()) {
                p.insert("source".to_owned(), Value::from(source));
            }
        }
        self.save_or_put_back(pid, kept, &file, old.as_deref())?;
        self.apply(false);
        self.tell(Told::new(What::Profiles));
        Ok(Update { raw: old, written: raw, rec: Value::Dict(rec) })
    }

    /// Undo of update_profile: the profile's file byte for byte and its record's fields as they were. Deleted: the
    /// profile is gone; Changed: its file isn't what the update wrote (left as it is, so that other change isn't
    /// lost). Refused while read-only.
    pub fn restore_profile(&mut self, pid: &str, before: &Update) -> io::Result<Restore> {
        let Some(name) = self.profile_file(pid) else { return Ok(Restore::Deleted) };
        self.require_writable()?;
        let file = self.apo.profiles().join(&name);
        let now = bytes_if_there(&file)?;
        if now.as_deref() != Some(before.written.as_slice()) {
            return Ok(Restore::Changed);
        }
        let kept = self.profile_record_mut(pid).map(|p| p.clone()).unwrap_or_default();
        match &before.raw {
            None => files::remove_file(&file).map_err(worded(Call::Windows, &file))?,
            Some(raw) => files::write_atomic(&file, raw).map_err(worded(Call::Windows, &file))?,
        }
        let was = before.rec.as_dict();
        if let Some(p) = self.profile_record_mut(pid) {
            for k in UPDATED {
                match was.and_then(|r| r.get(k)) {
                    Some(v) => {
                        p.insert(k.to_owned(), v.clone());
                    }
                    None => {
                        p.shift_remove(k);
                    }
                }
            }
        }
        self.save_or_put_back(pid, kept, &file, now.as_deref())?;
        self.apply(false);
        self.tell(Told::new(What::Profiles));
        Ok(Restore::Done)
    }
}
