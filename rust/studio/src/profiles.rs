//! Profiles (plan 2.7's sw_* of the profiles table; ui\profiles_screen.py's reads and acts): the table in today's
//! words, Import EQ files (for a device too: the first switched on), Rename, Delete. For W2.

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::devices::{profile_line, sorted_profiles};
use crate::eq::{Studio, lock, words};
use crate::shell::shell;

/// A row of the profiles table (A to Z, numbers as numbers).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct ProfileRow {
    pub id: String,
    pub name: String,
    /// "<n> filters, pre-amp <dB> dB" + "  (file missing)".
    pub eq: String,
    /// The devices that have it, joined by ", ", or "–".
    pub used_by: String,
    /// The file it was made from: its name (the cell), and its whole path (the tooltip).
    pub from: String,
    pub from_path: String,
    /// Delete…'s question.
    pub delete_question: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ImportArgs {
    pub paths: Vec<String>,
    /// Import for a device (Devices › Add a profile › Import EQ files…): the files go on it, the first switched on.
    #[serde(default)]
    #[ts(optional)]
    pub device: Option<String>,
}

/// What Import did: the new profiles' ids, and each file refused ("<file>: <reason>") with the box's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Imported {
    pub ids: Vec<String>,
    pub refused: Vec<String>,
    /// The warning "Import EQ files": the refusals, a blank line between (none when none was refused).
    pub words: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RenameProfile {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProfileId {
    pub id: String,
}

pub const COMMANDS: &[Command] = &[
    Command::new::<NoArgs, Vec<ProfileRow>>("sw_profiles"),
    Command::new::<ImportArgs, Imported>("sw_import_profiles"),
    Command::new::<RenameProfile, bool>("sw_rename_profile"),
    Command::new::<ProfileId, ()>("sw_delete_profile"),
];

pub const EVENTS: &[Event] = &[];

/// The profiles table (SH-PR-02 to 05).
pub fn sw_profiles(s: &Studio) -> Result<Vec<ProfileRow>, CmdError> {
    Ok(shell(s)?.with_sw(s, |sw| {
        sorted_profiles(sw, sw.profiles().keys().cloned())
            .into_iter()
            .filter_map(|(id, _)| {
                let p = sw.profile(&id)?;
                let missing = if sw.profile_missing(&id) { "  (file missing)" } else { "" };
                let used = sw.used_by(&id);
                let source = p.source.clone().unwrap_or_default();
                let also = if used.is_empty() {
                    String::new()
                } else {
                    format!("\n\nThis also removes it from {}.", used.join(", "))
                };
                Some(ProfileRow {
                    eq: format!("{}{missing}", profile_line(&p, false)),
                    used_by: if used.is_empty() { "–".to_owned() } else { used.join(", ") },
                    from: base::ntpath::basename(&source).to_owned(),
                    from_path: source,
                    delete_question: format!("Delete “{}” and its file?{also}", p.name),
                    name: p.name,
                    id,
                })
            })
            .collect()
    }))
}

/// Import EQ files (SH-PR-10, 11, SH-DV-19): each file a profile (a copy in APO's "AutoEQ Studio\profiles", a name no
/// other profile has); for a device, the files go on it, the first switched on (which ends its EQ off for now).
pub fn sw_import_profiles(s: &Studio, a: ImportArgs) -> Result<Imported, CmdError> {
    Ok(shell(s)?.with_sw(s, |sw| {
        let (mut ids, mut refused) = (Vec::new(), Vec::new());
        for path in &a.paths {
            match sw.import_profile(Path::new(path), None) {
                Ok(id) => ids.push(id),
                Err(e) => refused.push(format!("{}: {e}", base::ntpath::basename(path))),
            }
        }
        if let Some(key) = &a.device {
            for (i, id) in ids.iter().enumerate() {
                if let Err(e) = sw.add_to_device(key, id, i == 0, None, false) {
                    base::log::say(&format!("An imported profile couldn't be added to its device: {e}"));
                }
            }
        }
        let words = (!refused.is_empty()).then(|| refused.join("\n\n"));
        Imported { ids, refused, words }
    }))
}

/// Rename a profile: its name everywhere (80 characters at most, made unique), its file in APO's profiles folder and
/// the file it came from too. False: refused (an empty name, a profile gone), and the table puts the row back.
pub fn sw_rename_profile(s: &Studio, a: RenameProfile) -> Result<bool, CmdError> {
    shell(s)?.with_sw(s, |sw| sw.rename_profile(&a.id, &a.name)).map_err(|e| words(e.to_string()))
}

/// Delete a profile (after its question): off every device, its file deleted. An Undo of Make an EQ's that can't be
/// done any more says its name.
pub fn sw_delete_profile(s: &Studio, a: ProfileId) -> Result<(), CmdError> {
    let part = shell(s)?;
    // (the live edit's state first, then the switcher, as everywhere)
    let mut live = lock(&part.live);
    part.with_sw(s, |sw| {
        if let Some(name) = sw.profile_name(&a.id) {
            live.deleted(&a.id, &name);
        }
        sw.remove_profile(&a.id)
    })
    .map_err(|e| words(e.to_string()))
}
