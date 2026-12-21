//! What Find… asks for (picker.py's state): the kind, the tab, the words, the filters and the ticks, and what the
//! window shows of its own (files shown, previews, the Use that downloads).

use base::pyjson::{Dict, Value};
use serde::{Deserialize, Serialize};
use store::Kind;
use ts_rs::TS;

/// A source tab: All, In the app, This PC, Online databases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    All,
    App,
    Pc,
    Db,
}

impl Tab {
    /// The tab's name as it shows.
    pub fn name(self) -> &'static str {
        match self {
            Tab::All => "All",
            Tab::App => "In the app",
            Tab::Pc => "This PC",
            Tab::Db => "Online databases",
        }
    }
}

/// The filters of one kind: Rig ("" any, "fits" the same rig as your target or changed for it, a rig's key, "-" not
/// known, "mixed"), Type ("" any, "iem", "hp", "earbud", "-" not known), Source ("" any, a database's short name), and
/// the ticks Known rig and Available to download.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Filters {
    pub rig: String,
    pub form: String,
    pub site: String,
    pub sure: bool,
    pub dl: bool,
}

/// The Sources an older version saved that the tabs do now ("In the app", "Your files on this PC").
const OWN_SOURCES: [&str; 2] = ["app", "pc"];

impl Filters {
    /// Whether any filter is on (Clear filters is on then).
    pub fn any(&self) -> bool {
        !self.rig.is_empty() || !self.form.is_empty() || !self.site.is_empty() || self.sure || self.dl
    }

    /// The filters of one kind as the setting "picker" keeps them ({"target": {…}, "measurement": {…}}), the
    /// missing ones none; a Source saved as "In the app" or "Your files on this PC" by an older version is dropped
    /// (a tab and a Source that disagreed gave an empty list). A value of another type counts as none.
    pub fn saved(picker: Option<&Value>, kind: Kind) -> Filters {
        let Some(d) = picker.and_then(|p| p.get(kind.name())).and_then(Value::as_dict) else {
            return Filters::default();
        };
        let text = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let tick = |k: &str| d.get(k).is_some_and(truthy);
        let mut f =
            Filters { rig: text("rig"), form: text("form"), site: text("site"), sure: tick("sure"), dl: tick("dl") };
        if OWN_SOURCES.contains(&f.site.as_str()) {
            f.site.clear();
        }
        f
    }

    /// The setting "picker" with this kind's filters set to these (written at each change), and the other kind's as
    /// Find… read them: each kind's five filters first, then any other keys it had, as it had them.
    pub fn keep(&self, picker: Option<&Value>, kind: Kind) -> Value {
        let mut out = Dict::new();
        for k in [Kind::Target, Kind::Measurement] {
            let saved: Dict =
                picker.and_then(|p| p.get(k.name())).and_then(Value::as_dict).cloned().unwrap_or_default();
            let mut d = Dict::new();
            for (key, none) in [
                ("rig", Value::from("")),
                ("form", Value::from("")),
                ("site", Value::from("")),
                ("sure", Value::Bool(false)),
                ("dl", Value::Bool(false)),
            ] {
                d.insert(key.to_owned(), saved.get(key).cloned().unwrap_or(none));
            }
            for (key, v) in &saved {
                d.entry(key.clone()).or_insert_with(|| v.clone());
            }
            if d.get("site").and_then(Value::as_str).is_some_and(|s| OWN_SOURCES.contains(&s)) {
                d.insert("site".to_owned(), Value::from(""));
            }
            if k == kind {
                d.insert("rig".to_owned(), Value::from(self.rig.as_str()));
                d.insert("form".to_owned(), Value::from(self.form.as_str()));
                d.insert("site".to_owned(), Value::from(self.site.as_str()));
                d.insert("sure".to_owned(), Value::Bool(self.sure));
                d.insert("dl".to_owned(), Value::Bool(self.dl));
            }
            out.insert(k.name().to_owned(), Value::Dict(d));
        }
        Value::Dict(out)
    }
}

/// Python's truth of a setting's value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::BigInt(_) => true,
        Value::Float(x) => *x != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::List(l) => !l.is_empty(),
        Value::Dict(d) => !d.is_empty(),
    }
}

/// One drawing of Find…'s list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct FindAsk {
    /// Find a target or Find a measurement.
    pub kind: Kind,
    pub tab: Tab,
    /// What the search box holds.
    pub words: String,
    pub filters: Filters,
    /// Targets and measurements: the other kind listed too (This PC and online).
    pub any_kind: bool,
    /// The measurements in the app whose files are shown under their rows (Show files), by name.
    #[serde(default)]
    pub expanded: Vec<String>,
    /// The rows whose curve is on the graph (Preview), by key: their button says Hide.
    #[serde(default)]
    pub previews: Vec<String>,
    /// The row whose Use is downloading, by key: its sub-line says "Downloading…" and every Use is off.
    #[serde(default)]
    pub busy: Option<String>,
}

impl FindAsk {
    /// A plain ask: this kind, All, no words, no filters.
    pub fn new(kind: Kind) -> FindAsk {
        FindAsk {
            kind,
            tab: Tab::All,
            words: String::new(),
            filters: Filters::default(),
            any_kind: false,
            expanded: Vec::new(),
            previews: Vec::new(),
            busy: None,
        }
    }
}
