//! Other measurements of this model (plan 2.6's cmp_*, service.py's compare routes): the model and the target's rig
//! the window opens with, the search (downloads 6 at a time, ranked for your target), and an average of some of the
//! measurements found, saved and put in use.
//!
//! A search runs on the caller's thread (the app's, never the window's) with a stop flag of its own: a newer search or
//! the window's closing (`cmp_stop`) sets it, and the older search's answer is dropped (none), also when it ends after
//! its downloads, by its number.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use base::pyjson::Value;
use compare::{Answer, Ask, Average, Compare, CompareError, Query, World};
use serde::{Deserialize, Serialize};
use store::Kind;
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event};
use crate::eq::{Studio, WithSettings, args, lock, stem_of, words};
use crate::files::FilesUsed;

/// Other measurements' state, one for the app: the last comparison (for an average) and the search running.
#[derive(Default)]
pub struct Others {
    pub compare: Compare,
    search: Mutex<Search>,
}

/// The newest search: its number and stop flag.
#[derive(Default)]
struct Search {
    number: u64,
    stop: Arc<AtomicBool>,
}

fn others(s: &Studio) -> Arc<Others> {
    s.part(|_| Others::default())
}

/// The model and the target's rig the window opens with: the measurement in use's device without its channel and
/// seating words, the target, its rig and how that was known, the rigs' names.
pub fn cmp_query(s: &Studio, a: WithSettings) -> Result<Query, CmdError> {
    let cfg = s.cfg_from(a.settings.as_ref())?;
    let st = s.inputs(&cfg)?.list;
    Ok(Compare::query(&s.rigs, &st.device, &st.active_target))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct SearchArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    /// The model typed ("" or not text: the measurement in use's).
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub query: Option<Value>,
    /// The target's rig as chosen: "" for Automatic, "none", or a rig's key.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub rig: Option<Value>,
    /// The window's own first search.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub auto: Option<Value>,
}

/// A search (service.compare_run): every measurement of the model, downloaded and ranked for your target; refused
/// while the online lists load (the window waits on exactly those words and asks again). None: a newer search or the
/// window's closing dropped it.
pub fn cmp_search(s: &Studio, a: SearchArgs) -> Result<Option<Answer>, CmdError> {
    let cfg = s.cfg_from(a.settings.as_ref())?;
    let st = s.inputs(&cfg)?.list;
    let part = others(s);
    let (number, stop) = {
        let mut now = lock(&part.search);
        now.stop.store(true, Ordering::SeqCst);
        now.number += 1;
        now.stop = Arc::new(AtomicBool::new(false));
        (now.number, now.stop.clone())
    };
    let items = s.library.items();
    let world = World { downloads: &s.downloads, pc: &items, rigs: &s.rigs };
    let ask = Ask {
        query: a.query.as_ref().and_then(Value::as_str).unwrap_or(""),
        device: &st.device,
        target: &st.active_target,
        rig: a.rig.as_ref().and_then(Value::as_str).filter(|r| !r.is_empty()),
        auto: args::on(a.auto.as_ref()),
    };
    let found = part.compare.search(&world, &cfg, &ask, &stop);
    let newest = lock(&part.search).number == number && !stop.load(Ordering::SeqCst);
    match found {
        _ if !newest => Ok(None),
        Ok(answer) => Ok(Some(answer)),
        Err(CompareError::Stopped) => Ok(None),
        Err(CompareError::Words(w)) => Err(words(w)),
    }
}

/// The search running stopped and its answer dropped: Other measurements closed (the app calls it as the window goes).
pub fn cmp_stop(s: &Studio) {
    let part = others(s);
    let mut now = lock(&part.search);
    now.stop.store(true, Ordering::SeqCst);
    now.number += 1;
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct AverageArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    /// The ticked measurements of the last search, by their hashes.
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub keys: Option<Value>,
    /// The model searched ("" or none: "Average").
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
}

/// An average of some of the last search's measurements (service.compare_average): two or more of one known rig,
/// saved into Measurements and put in use as Use does ("Select measurements to average", "Select at least 2
/// measurements", "Only measurements from the same known rig can be averaged").
pub fn cmp_average(s: &Studio, a: AverageArgs) -> Result<FilesUsed, CmdError> {
    let cfg = s.cfg_from(a.settings.as_ref())?;
    let keys: Option<Vec<String>> = match a.keys.as_ref() {
        Some(Value::List(l)) if l.iter().all(|k| matches!(k, Value::Str(_))) => {
            Some(l.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        }
        _ => None,
    };
    let name = a.name.as_ref().and_then(Value::as_str);
    let avg = others(s).compare.average(keys.as_deref(), name).map_err(words)?;
    save_average(s, cfg, &avg)
}

/// An average saved into Measurements with its record (a different file of its name is kept: this one becomes "…
/// (2)"), the only measurement in use, the settings saved and This PC's list following; the answer as a Use's, whose
/// Undo removes the file only when it is new.
pub fn save_average(s: &Studio, mut cfg: Value, avg: &Average) -> Result<FilesUsed, CmdError> {
    let before = cfg.get("files").cloned().unwrap_or_default();
    let added = avg.save(&s.store.inputs, &s.store.sources)?;
    s.store.inputs.use_only(&mut cfg, &added.names).map_err(|e| words(e.to_string()))?;
    s.save_settings(&cfg)?;
    s.library.refresh_app();
    let first = added.names.first().cloned().unwrap_or_default();
    Ok(FilesUsed {
        kind: Kind::Measurement,
        name: stem_of(std::path::Path::new(&first)),
        names: added.names,
        created: added.created,
        before,
        inputs: s.inputs(&cfg)?,
        settings: cfg,
    })
}

pub const COMMANDS: &[Command] = &[
    Command::new::<WithSettings, Query>("cmp_query"),
    Command::new::<SearchArgs, Option<Answer>>("cmp_search"),
    Command::new::<AverageArgs, FilesUsed>("cmp_average"),
];

pub const EVENTS: &[Event] = &[];
