//! History (plan 2.5's hist_*, service.py's history routes): past EQs in data\eq\history.json, for Your result and
//! the History window.

use std::fs::File;
use std::io::Read;

use base::pyjson::Value;
use base::words::{Call, os_words};
use serde::{Deserialize, Serialize};
use store::StoreError;
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{Studio, args, words};

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct HistEntries {
    #[ts(type = "Array<Record<string, unknown>>")]
    pub entries: Vec<Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct HistAddArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub entry: Option<Value>,
}

/// An add's answer: the entry as kept and every entry's key in order (the whole History, 1 to 2 MB, isn't sent back:
/// BE-HIST-11).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct HistAdded {
    #[ts(type = "Record<string, unknown>")]
    pub entry: Value,
    pub keys: Vec<String>,
}

/// The entries to remove by their keys ("names", or one "name"), or all of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct HistRemoveArgs {
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub names: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub all: Option<Value>,
}

/// History's Undo: the entries just removed, as they were.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct HistRestoreArgs {
    #[serde(default)]
    #[ts(optional, type = "Array<Record<string, unknown>>")]
    pub entries: Option<Value>,
}

pub const COMMANDS: &[Command] = &[
    Command::new::<NoArgs, HistEntries>("hist_list"),
    Command::new::<HistAddArgs, HistAdded>("hist_add"),
    Command::new::<HistRemoveArgs, HistEntries>("hist_remove"),
    Command::new::<HistRestoreArgs, HistEntries>("hist_restore"),
];

pub const EVENTS: &[Event] = &[];

/// History's failure in 1.7.17's words. A history.json that can't be read (a folder of that name, a file another
/// program holds) is said as Python's open() said it, "[Errno 13] Permission denied: '…\\history.json'": store gives
/// Windows' own words without the file, and doesn't say whether the read or the write failed, so the file is tried
/// once more here.
pub(crate) fn failed(s: &Studio, e: StoreError) -> CmdError {
    if let StoreError::Io(io) = &e
        && io.raw_os_error().is_some()
    {
        let path = s.places.eq_data.join("history.json");
        // (a file that isn't there was read as an empty History: the write failed)
        if path.exists()
            && let Err(read) = File::open(&path).and_then(|mut f| f.read(&mut [0u8; 1]))
            && read.raw_os_error().is_some()
        {
            return words(os_words(&read, Call::Open, &path));
        }
    }
    e.into()
}

/// Every entry, oldest first.
pub fn hist_list(s: &Studio) -> Result<HistEntries, CmdError> {
    let entries = s.store.history.entries();
    s.keep_set_aside();
    Ok(HistEntries { entries: entries.map_err(|e| failed(s, e))? })
}

/// An entry added (the same EQ again updates its entry): it as kept, and the keys.
pub(crate) fn added(s: &Studio, entry: &Value) -> Result<HistAdded, CmdError> {
    let items = s.store.history.add(entry);
    s.keep_set_aside();
    let items = items.map_err(|e| failed(s, e))?;
    Ok(HistAdded { entry: items.last().cloned().unwrap_or_default(), keys: store::history::keys(&items) })
}

pub fn hist_add(s: &Studio, a: HistAddArgs) -> Result<HistAdded, CmdError> {
    added(s, &a.entry.unwrap_or_default())
}

/// Some entries removed, or all ("all": true): what is left.
pub fn hist_remove(s: &Studio, a: HistRemoveArgs) -> Result<HistEntries, CmdError> {
    let keys =
        if a.all == Some(Value::Bool(true)) { None } else { Some(args::names(a.names.as_ref(), a.name.as_ref())?) };
    Ok(HistEntries { entries: s.store.history.remove(keys.as_deref()).map_err(|e| failed(s, e))? })
}

/// History's Undo: the entries removed a moment ago put back, each in its place by its time.
pub fn hist_restore(s: &Studio, a: HistRestoreArgs) -> Result<HistEntries, CmdError> {
    Ok(HistEntries { entries: s.store.history.restore(&a.entries.unwrap_or_default()).map_err(|e| failed(s, e))? })
}
