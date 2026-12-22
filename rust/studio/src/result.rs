//! Your result (plan 2.5): Save filters, Copy and the Saved EQs folder (R25, service.py's export, text and open), and
//! the rows of Use on device with Update a profile and Undo changes of an applied EQ (live.rs: R26b's).

use base::pyjson::Value;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use winsys::programs::{self, Target};

use crate::contract::{CmdError, Command, Event};
use crate::eq::{Studio, args, words};
use crate::history::HistAdded;

/// The EQ to copy or save: its filters (switched-off ones too) and pre-amp, with Make an EQ's settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct CopyArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>")]
    pub filters: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub preamp: Option<Value>,
    /// The History entry kept with the Copy (none: History's own Copy, which adds nothing).
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub entry: Option<Value>,
}

/// What Copy put on the clipboard: Equalizer APO's text and the pre-amp in it, and the History entry kept.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Copied {
    pub apo: String,
    pub preamp: f64,
    pub history: Option<HistAdded>,
    /// History's words when it couldn't keep the entry: the text is copied all the same, and the page says
    /// "Couldn't add EQ to History: <words>" for 8 s (EQ-HIST-07).
    pub history_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct ExportArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>")]
    pub filters: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub preamp: Option<Value>,
    /// The File name.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
    /// The file types (none: those ticked in Settings › Saved files).
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<exports::Format>>")]
    pub formats: Option<Value>,
    /// Write over files of those names in Saved EQs (asked first).
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub replace: Option<Value>,
}

/// Save filters' answer: the files of those names already in Saved EQs (nothing written; the page asks), or each
/// format's file written, the pre-amp in them and the notes of the files.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(untagged)]
pub enum Exported {
    Exists { exists: Vec<String> },
    Written { written: indexmap::IndexMap<exports::Format, String>, preamp: f64, notes: Vec<String> },
}

/// One of the app's folders to open: "output" (Saved EQs) or "downloads".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct OpenFolderArgs {
    #[serde(default)]
    #[ts(optional, type = "\"output\" | \"downloads\"")]
    pub what: Option<Value>,
}

pub const COMMANDS: &[Command] = &[
    Command::new::<CopyArgs, Copied>("eq_copy"),
    Command::new::<ExportArgs, Exported>("eq_export"),
    Command::new::<OpenFolderArgs, ()>("eq_open_folder"),
    crate::live::EQ_USE_MENU,
    crate::live::EQ_USE_ON_DEVICE,
    crate::live::EQ_UPDATE_PROFILE,
    crate::live::EQ_RESTORE_PROFILE,
    crate::live::EQ_LIVE_UNDO,
];

pub const EVENTS: &[Event] = &[crate::live::LIVE_EDIT];

/// Equalizer APO's text of these filters and the pre-amp in it (service.text): what Copy, Use on device, Update a
/// profile and the live edit write (BE-SAVE-16).
pub fn apo_text(
    s: &Studio,
    settings: Option<&Value>,
    filters: Option<&Value>,
    preamp: Option<&Value>,
) -> Result<(String, f64), CmdError> {
    let cfg = s.cfg_from(settings)?;
    let filters = exports::filters_from(filters)?;
    let pre = exports::preamp_value(exports::clean_preamp(preamp)?)?;
    Ok((exports::apo_text(&cfg, &filters, pre, &mut Vec::new()), pre))
}

/// Copy: the filters as Equalizer APO text on the clipboard, kept in History with the entry the page sends.
pub fn eq_copy(s: &Studio, a: CopyArgs) -> Result<Copied, CmdError> {
    let (apo, preamp) = apo_text(s, a.settings.as_ref(), a.filters.as_ref(), a.preamp.as_ref())?;
    s.clipboard.set_text(&apo).map_err(|e| words(e.to_string()))?;
    let (history, history_error) = match &a.entry {
        Some(entry @ Value::Dict(_)) => match crate::history::added(s, entry) {
            Ok(kept) => (Some(kept), None),
            Err(e) => (None, Some(e.to_string())),
        },
        _ => (None, None),
    };
    Ok(Copied { apo, preamp, history, history_error })
}

/// Save filters (/api/export): each format into Saved EQs, in one step each; files of those names there already are
/// only replaced with "replace" (else their names, and nothing written: BE-SAVE-02).
pub fn eq_export(s: &Studio, a: ExportArgs) -> Result<Exported, CmdError> {
    let cfg = s.cfg_from(a.settings.as_ref())?;
    let filters = exports::filters_from(a.filters.as_ref())?;
    let preamp = exports::clean_preamp(a.preamp.as_ref())?;
    let name = args::text(a.name.as_ref(), "name")?;
    let out = &s.places.saved_eqs;
    if !args::on(a.replace.as_ref()) {
        let there = exports::files_to_replace(&cfg, &name, a.formats.as_ref(), out, Some(&filters))?;
        if !there.is_empty() {
            return Ok(Exported::Exists { exists: there });
        }
    }
    let mut notes = Vec::new();
    let written = exports::write(&cfg, &filters, preamp, &name, a.formats.as_ref(), out, &mut notes)?;
    Ok(Exported::Written {
        written: written.files.into_iter().map(|(f, p)| (f, p.to_string_lossy().into_owned())).collect(),
        preamp: written.preamp,
        notes,
    })
}

/// One of the app's folders opened in File Explorer, made when missing (/api/open): only Saved EQs and the downloads,
/// as opening anything else could start a program (BE-SAFE-05).
pub fn eq_open_folder(s: &Studio, a: OpenFolderArgs) -> Result<(), CmdError> {
    let folder = match a.what.as_ref().and_then(Value::as_str) {
        Some("output") => &s.places.saved_eqs,
        Some("downloads") => &s.places.downloads,
        _ => return Err(words("Cannot open folder: not an AutoEQ Studio folder")),
    };
    base::files::make_folder(folder)
        .map_err(|e| words(base::words::os_words(&e, base::words::Call::Windows, folder)))?;
    programs::open(&*s.shell, &Target::Folder(folder.clone())).map_err(|e| words(e.to_string()))
}
