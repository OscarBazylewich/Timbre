//! Which rig each database, and each AutoEq source, measures on (app\eq\rigmap.py), as AutoEQ Local's
//! app\tools\build_rig_map.py worked it out from the measurements themselves: each database's models compared with
//! the same models from sources whose rig is certain. A database entry's rig is asked here first; without an answer
//! here it is what the source states or the usual rig for that kind of database (tags.rs).
//!
//! data\rigmap.json is app\eq\rigmap.json byte for byte: {"units": {unit key: {"name", "rig" ("unknown" when it
//! matches none of the four), "confidence" ("high", "medium", "low", or "stated": the source says it), "models" (the
//! models shared with sources of a known rig), "wins" (the share of them that match this rig best), "loose" (its
//! measurements agree less with the rig than two measurements on one rig do), "mixed" and "entries" (entries with a
//! rig of their own), "source" (where a stated rig is said)}}. A unit is a database (its address as norm_url gives
//! it) or, for AutoEq, one source's measurements of one form ("autoeq|oratory1990|in-ear").

use std::sync::{Arc, OnceLock};

use base::pyjson::{self, Value};
use base::words;
use eqset::py::{str_of, truthy};
use indexmap::IndexMap;

use crate::py;
use crate::tags::{Item, Rig, autoeq_source, is_rig};

/// rigmap.json as the app ships it.
pub const SHIPPED: &str = include_str!("../data/rigmap.json");

/// One database's (or AutoEq source's) entry of the map.
#[derive(Clone, Debug, PartialEq)]
struct Unit {
    /// Its name as the page names the database (the unit's key when it has none).
    name: String,
    rig: Option<String>,
    confidence: Option<String>,
    /// The models it shares with sources of a known rig (0 when not given).
    models: Value,
    /// The share of those that match its rig best.
    wins: Value,
    loose: bool,
    mixed: bool,
    /// Where the source states its rig.
    source: Option<String>,
    /// Entries with a rig of their own: {entry's name: rig}.
    entries: IndexMap<String, Value>,
}

/// The rig map: rigmap.json read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RigMap {
    units: IndexMap<String, Unit>,
}

impl RigMap {
    /// The map the app ships, read once.
    pub fn shipped() -> Arc<RigMap> {
        static MAP: OnceLock<Arc<RigMap>> = OnceLock::new();
        MAP.get_or_init(|| Arc::new(RigMap::from_text(SHIPPED))).clone()
    }

    /// A map from rigmap.json's text; one that can't be read is empty (as 1.7.17 read it: textfile.read_json's
    /// default).
    pub fn from_text(text: &str) -> RigMap {
        pyjson::loads(text).map(|v| RigMap::from_value(&v)).unwrap_or_default()
    }

    /// A map from rigmap.json's value: its "units" (a unit that isn't an object counts as none).
    pub fn from_value(v: &Value) -> RigMap {
        let mut units = IndexMap::new();
        for (key, u) in v.get("units").and_then(Value::as_dict).into_iter().flatten() {
            let Some(d) = u.as_dict() else { continue };
            let text = |k: &str| match d.get(k) {
                None | Some(Value::Null) => None,
                Some(Value::Str(s)) => Some(s.clone()),
                Some(other) => Some(str_of(other)),
            };
            units.insert(
                key.clone(),
                Unit {
                    name: d.get("name").map_or_else(|| key.clone(), py::json_key),
                    rig: text("rig"),
                    confidence: text("confidence"),
                    models: d.get("models").cloned().unwrap_or(Value::Int(0)),
                    wins: d.get("wins").cloned().unwrap_or(Value::Int(0)),
                    loose: d.get("loose").is_some_and(truthy),
                    mixed: d.get("mixed").is_some_and(truthy),
                    source: d.get("source").filter(|s| truthy(s)).map(str_of),
                    entries: d.get("entries").and_then(Value::as_dict).cloned().unwrap_or_default(),
                },
            );
        }
        RigMap { units }
    }

    /// Whether the map has this unit.
    pub fn has_unit(&self, key: &str) -> bool {
        self.units.contains_key(key)
    }

    /// The rig of a database entry (or a recorded source) as worked out from its database's measurements, or None
    /// when the map has nothing useful on it: a stated rig comes from the source itself, and a weak result isn't
    /// used. An entry with a rig of its own has that one, sure (none when the app doesn't know it).
    pub fn lookup(&self, it: &Item<'_>) -> Option<Rig> {
        let u = self.units.get(&unit_key(it))?;
        if matches!(u.confidence.as_deref(), None | Some("stated") | Some("low")) {
            return None;
        }
        if let Some(one) = it.name.and_then(|n| u.entries.get(n)).filter(|v| truthy(v)) {
            return Some(match one.as_str() {
                Some(rig) if is_rig(rig) => Rig::new(rig, true),
                _ => Rig::unknown(),
            });
        }
        if u.rig.as_deref() == Some("unknown") {
            return Some(Rig::unknown());
        }
        Some(Rig { key: u.rig.clone(), sure: u.confidence.as_deref() == Some("high") })
    }

    /// {database name, or "AutoEq (GitHub)|<source> · <form>": how its rig was worked out}: the words of the rig
    /// tags' tooltips. A weak result gives no words.
    pub fn site_notes(&self) -> IndexMap<String, String> {
        let mut out = IndexMap::new();
        for (key, u) in &self.units {
            let confidence = u.confidence.as_deref();
            if matches!(confidence, None | Some("low")) {
                continue;
            }
            let text = if confidence == Some("stated") {
                format!("from source{}", u.source.as_ref().map_or(String::new(), |s| format!(" ({s})")))
            } else if u.rig.as_deref() == Some("unknown") {
                format!("matches none of the 4 known rigs: {}", note(u))
            } else {
                format!("{}{}", note(u), if confidence == Some("high") { "" } else { ". Low confidence" })
            };
            let name = match key.strip_prefix("autoeq|") {
                Some(rest) => {
                    let (src, form) = rest.split_once('|').unwrap_or((rest, ""));
                    format!("AutoEq (GitHub)|{src} · {form}")
                }
                None => u.name.clone(),
            };
            out.insert(name, text);
        }
        out
    }
}

/// How a rig was worked out from the measurements. (Each part ends without a period: the parts join with ". ".)
fn note(u: &Unit) -> String {
    let models = str_of(&u.models);
    let share = py::round_whole(&py::times_100(&u.wins));
    let mut base = format!("estimated from {models} shared models ({share}% match this rig)");
    if u.loose {
        base.push_str(". Weaker match than same-rig measurements (likely a clone or different rig)");
    }
    if u.mixed {
        base.push_str(". Some measurements match another rig and are labeled individually");
    }
    base
}

/// The unit of a database entry or a recorded source: its database's address (norm_url), or for AutoEq its source
/// and form, "autoeq|<source>|<form>".
pub fn unit_key(it: &Item<'_>) -> String {
    let url = it.site_url.unwrap_or("");
    if url.contains("jaakkopasanen/AutoEq") {
        let (src, form) = autoeq_source(it.sub.unwrap_or(""));
        return format!("autoeq|{src}|{form}");
    }
    norm_url(url)
}

/// An address as the app compares two of them (databases.norm_url): white space off both ends, no "/" at the end,
/// in lower case.
pub fn norm_url(u: &str) -> String {
    words::lower(words::strip(u).trim_end_matches('/'))
}
