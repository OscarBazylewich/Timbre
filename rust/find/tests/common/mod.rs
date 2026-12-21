//! What Find…'s test files share: the recorded page state (rust/tools/record_library_fixtures.py's find.json: the
//! files in the app with their rigs, This PC's rows, the online rows, the rig words, the databases) made into what
//! Find… reads, and one Find… kept for the test binary (its rows made once per list, as in the app).
// (each test file uses its own part of these)
#![allow(dead_code)]

use std::path::Path;
use std::sync::{Arc, OnceLock};

use base::pyjson::Value;
use databases::Row;
use find::{Filters, Find, FindAsk, RigWords, SiteRef, Tab, View};
use indexmap::IndexMap;
use library::Group;
use rigs::UnitConv;
use store::Kind;
use store::inputs::{InputsState, MeasurementRow};

pub fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("find.json"))
}

pub fn part(key: &str) -> &'static Value {
    fx().get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))
}

pub fn list(v: &Value) -> &[Value] {
    v.as_list().expect("a list in the fixture")
}

pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("a text in the fixture, not {v:?}"))
}

fn texts(v: &Value) -> Vec<String> {
    list(v).iter().map(|t| text(t).to_owned()).collect()
}

fn opt_text(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or("").to_owned()
}

/// The page's state as recorded.
pub struct Data {
    pub inputs: InputsState,
    pub app_rigs: IndexMap<String, String>,
    pub pc: Vec<Group>,
    pub pc_rigs: Vec<String>,
    pub online: Arc<Vec<Row>>,
    pub sites: Vec<SiteRef>,
    pub downloads: String,
    pub home: String,
    pub words: RigWords,
    /// Nothing in the app, on this PC or online.
    pub empty_inputs: InputsState,
    pub empty_online: Arc<Vec<Row>>,
}

pub fn inputs_of(v: &Value) -> InputsState {
    InputsState {
        targets: texts(v.get("targets").expect("targets")),
        active_target: opt_text(v.get("active_target")),
        measurements: list(v.get("measurements").expect("measurements"))
            .iter()
            .map(|m| MeasurementRow {
                name: opt_text(m.get("name")),
                included: m.get("included").and_then(Value::as_bool).unwrap_or(false),
            })
            .collect(),
        device: opt_text(v.get("device")),
    }
}

pub fn group_of(v: &Value) -> Group {
    Group {
        id: opt_text(v.get("id")),
        name: opt_text(v.get("name")),
        folder: opt_text(v.get("folder")),
        kind: Kind::parse(&opt_text(v.get("kind"))).expect("a kind"),
        files: texts(v.get("files").expect("files")),
        points: v.get("points").and_then(Value::as_i64).unwrap_or(0) as u64,
        in_app: v.get("in_app").and_then(Value::as_bool).unwrap_or(false),
    }
}

pub fn row_of(v: &Value) -> Row {
    let [id, kind, name, sub, site, link, rig, form] = list(v) else { panic!("an online row") };
    Row {
        id: text(id).to_owned(),
        kind: text(kind).to_owned(),
        name: text(name).to_owned(),
        sub: text(sub).to_owned(),
        site: text(site).to_owned(),
        link: link.as_str().map(str::to_owned),
        rig: text(rig).to_owned(),
        form: text(form).to_owned(),
    }
}

/// The rig words as the page had them (meta's rigs, rig_notes, unit_convs).
pub fn words_of(meta: &Value) -> RigWords {
    let map = |k: &str| meta.get(k).and_then(Value::as_dict).expect("a part of meta");
    RigWords {
        names: map("rigs").iter().map(|(k, v)| (k.clone(), text(v).to_owned())).collect(),
        notes: map("rig_notes").iter().map(|(k, v)| (k.clone(), text(v).to_owned())).collect(),
        convs: map("unit_convs")
            .iter()
            .map(|(k, v)| {
                let convs = list(v)
                    .iter()
                    .map(|c| UnitConv {
                        from: opt_text(c.get("from")),
                        device: opt_text(c.get("device")),
                        models: c.get("models").and_then(Value::as_i64).unwrap_or(0),
                        error: c.get("error").and_then(Value::as_f64).unwrap_or(f64::NAN),
                        before: c.get("before").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    })
                    .collect();
                (k.clone(), convs)
            })
            .collect(),
    }
}

pub fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        let inputs = part("inputs");
        let meta = part("meta");
        let lib = list(part("library"));
        Data {
            inputs: inputs_of(inputs),
            app_rigs: inputs
                .get("rigs")
                .and_then(Value::as_dict)
                .map(|d| d.iter().map(|(k, v)| (k.clone(), text(v).to_owned())).collect())
                .unwrap_or_default(),
            pc: lib.iter().map(group_of).collect(),
            pc_rigs: lib.iter().map(|g| opt_text(g.get("rig"))).collect(),
            online: Arc::new(list(part("online")).iter().map(row_of).collect()),
            sites: list(meta.get("database_sites").expect("sites"))
                .iter()
                .map(|s| SiteRef {
                    name: opt_text(s.get("name")),
                    short: opt_text(s.get("short")),
                    form: opt_text(s.get("form")),
                    folder: opt_text(s.get("folder")),
                })
                .collect(),
            downloads: opt_text(meta.get("downloads_dir")),
            home: opt_text(meta.get("home")),
            words: words_of(meta),
            empty_inputs: InputsState {
                targets: Vec::new(),
                active_target: String::new(),
                measurements: Vec::new(),
                device: String::new(),
            },
            empty_online: Arc::new(Vec::new()),
        }
    })
}

/// The Find… of the test binary: its rows made once per list.
pub fn find() -> &'static Find {
    static FIND: OnceLock<Find> = OnceLock::new();
    FIND.get_or_init(|| Find::new(data().words.clone()))
}

/// What Find… reads: the recorded state (or nothing, `empty`), with these flags.
pub fn view<'a>(
    d: &'a Data,
    inputs: &'a InputsState,
    empty: bool,
    loading: bool,
    scanning: bool,
    offline: bool,
) -> View<'a> {
    View {
        inputs,
        app_rigs: &d.app_rigs,
        pc: if empty { &[] } else { &d.pc },
        pc_rigs: if empty { &[] } else { &d.pc_rigs },
        scanning,
        online: if empty { &d.empty_online } else { &d.online },
        loading,
        sites: &d.sites,
        downloads: &d.downloads,
        home: &d.home,
        offline,
    }
}

/// An ask of this kind with these words, on this tab.
pub fn ask(kind: Kind, tab: Tab, words: &str) -> FindAsk {
    FindAsk { tab, words: words.to_owned(), ..FindAsk::new(kind) }
}

pub fn with_filters(mut a: FindAsk, f: Filters) -> FindAsk {
    a.filters = f;
    a
}
