//! The rows of each source for the words typed (picker.py's app_rows, pc_rows and db_rows), and what they are made
//! from (`View`): the app's files, This PC's groups and the online rows, each with its rig tag.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use base::ntpath;
use base::words::{self, NaturalKey};
use databases::{Entry, Lists, Rows, name_form};
use indexmap::IndexMap;
use library::Group;
use rigs::{EntryRef, FoundGroup, Item, RigData, RigMap, Rigs, UnitConv};
use serde::{Deserialize, Serialize};
use store::Kind;
use store::inputs::{InputsState, device_name};
use ts_rs::TS;

use crate::ask::FindAsk;

/// Where a row comes from: In the app, This PC, Online databases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Src {
    App,
    Pc,
    Db,
}

/// A row of Find… before it is drawn (picker.py's row dicts).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub src: Src,
    /// What the window knows the row by (its Preview, its Use): "app:t:<file>", "app:m:<device>",
    /// "pc:<folder>|<name>", "db:<database>|<name>|<sub>".
    pub key: String,
    /// This PC's group or the online entry.
    pub id: Option<String>,
    pub name: String,
    pub sub: String,
    /// In use (a target) or with a file ticked (a measurement): "✓ " before its name.
    pub current: bool,
    /// The rig tag: "5128", "711?" (guessed), "" (unknown), "mixed".
    pub rig: String,
    /// "iem", "hp", "earbud", or "" when nothing says.
    pub form: String,
    /// The database's name (an online row, a This PC row in a database's downloads folder), else "app" or "pc".
    pub site: String,
    /// Of the other kind (Targets and measurements).
    pub other: bool,
    pub is_target: bool,
    /// A list-only database's entry: the address that opens it on its website.
    pub link: Option<String>,
    /// How the app knows the database's rig (an online measurement).
    pub how: String,
    /// The database's own conversions (an online measurement).
    pub convs: Vec<UnitConv>,
    /// A measurement in the app: its files, each with its tick.
    pub device: Option<Vec<(String, bool)>>,
    /// A target in the app: its file.
    pub file: Option<String>,
}

/// The rig words that never change while the app runs: each rig's name, how each database's rig is known, each
/// database's own conversions.
#[derive(Clone, Debug, PartialEq)]
pub struct RigWords {
    /// {rig key: its name} (RIGS).
    pub names: IndexMap<String, String>,
    /// {database (or "AutoEq (GitHub)|<source> · <form>"): how its rig is known} (the rig map's notes).
    pub notes: IndexMap<String, String>,
    /// {database: its own conversions} (rigdata.json's).
    pub convs: IndexMap<String, Vec<UnitConv>>,
}

impl RigWords {
    /// The app's: from the rigs crate's shipped data.
    pub fn shipped() -> RigWords {
        RigWords {
            names: rigs::rig_names(),
            notes: RigMap::shipped().site_notes(),
            convs: RigData::shipped().page_units(),
        }
    }
}

/// A database as This PC's rows need it: a file in its downloads folder says "downloaded from <it>".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteRef {
    pub name: String,
    pub short: String,
    /// What it measures: "iem", "hp", "earbud" or "".
    pub form: String,
    /// Its folder in the downloads folder.
    pub folder: String,
}

impl SiteRef {
    pub fn of(site: &databases::Site) -> SiteRef {
        SiteRef {
            name: site.name.clone(),
            short: site.short.clone(),
            form: databases::site_form(site).to_owned(),
            folder: databases::folder_name(&site.name, 110),
        }
    }
}

/// What a drawing of Find… reads: the app's files with their rig tags, This PC's rows with theirs, the online rows,
/// whether each is still loading, every database, the downloads folder and the home (a path under it is shown as
/// "~\…"), and whether the app is offline.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub inputs: &'a InputsState,
    /// {file name in the app: rig tag} (rigs' inputs_rigs).
    pub app_rigs: &'a IndexMap<String, String>,
    pub pc: &'a [Group],
    /// Each This PC row's rig tag, in the same order (rigs' library_rigs).
    pub pc_rigs: &'a [String],
    /// This PC is still searched: "…" after its count.
    pub scanning: bool,
    pub online: &'a Arc<Vec<databases::Row>>,
    /// The online lists are loading.
    pub loading: bool,
    pub sites: &'a [SiteRef],
    pub downloads: &'a str,
    pub home: &'a str,
    pub offline: bool,
}

/// The rows of the online lists made for Find… (once per list, kind and tick).
struct Made {
    of: Arc<Vec<databases::Row>>,
    kind: Kind,
    any_kind: bool,
    /// (the words searched in lower case, the row), A to Z.
    rows: Arc<Vec<(String, Row)>>,
}

/// The online rows (the list they were made for) in A to Z order, by their places in it.
type Sorted = (Arc<Vec<databases::Row>>, Arc<Vec<usize>>);
/// This PC's rows (the list they were worked out for) and their rig tags.
type PcTags = (Arc<Vec<Group>>, Arc<Vec<String>>);

/// Find…'s state kept between drawings and between openings: the online rows A to Z and made into rows, once per
/// list (55,000 of them were made again at every key and each time Find… opened); This PC's rig tags, once per list.
pub struct Find {
    pub(crate) words: RigWords,
    online: Rows,
    sorted: Mutex<Option<Sorted>>,
    made: Mutex<Vec<Made>>,
    pc_tags: Mutex<Option<PcTags>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The rig tag of an online entry (the rig of its source, rigs' source_rig).
pub fn entry_rig(rigs: &Rigs) -> impl Fn(&Entry) -> String + '_ {
    |e| {
        let r = EntryRef { kind: &e.kind, name: &e.name, sub: &e.sub, site: &e.site, site_url: &e.site_url };
        rigs.source_rig(&Item::of_entry(&r)).tag()
    }
}

impl Find {
    pub fn new(words: RigWords) -> Find {
        Find {
            words,
            online: Rows::new(),
            sorted: Mutex::new(None),
            made: Mutex::new(Vec::new()),
            pc_tags: Mutex::new(None),
        }
    }

    /// The online rows with their rig tags, made once per list (off the window's thread: 55,000 of them).
    pub fn online(&self, lists: &Lists, rig: &dyn Fn(&Entry) -> String) -> Arc<Vec<databases::Row>> {
        self.online.of(lists, Some(rig))
    }

    /// This PC's rig tags, worked out by `tags` (rigs' library_rigs) once per list of This PC.
    pub fn pc_tags(
        &self,
        items: &Arc<Vec<Group>>,
        tags: impl FnOnce(&[FoundGroup<'_>]) -> Vec<String>,
    ) -> Arc<Vec<String>> {
        let mut kept = lock(&self.pc_tags);
        if let Some((of, t)) = kept.as_ref()
            && Arc::ptr_eq(of, items)
        {
            return t.clone();
        }
        let groups: Vec<FoundGroup<'_>> = items
            .iter()
            .map(|g| FoundGroup {
                kind: g.kind.name(),
                name: &g.name,
                files: &g.files,
                folder: Some(Path::new(&g.folder)),
            })
            .collect();
        let t = Arc::new(tags(&groups));
        *kept = Some((items.clone(), t.clone()));
        t
    }

    /// The online rows A to Z (numbers as numbers), nameless ones last, then by their sub-line: once per list.
    fn sorted(&self, online: &Arc<Vec<databases::Row>>) -> Arc<Vec<usize>> {
        let mut kept = lock(&self.sorted);
        if let Some((of, order)) = kept.as_ref()
            && Arc::ptr_eq(of, online)
        {
            return order.clone();
        }
        let mut keyed: Vec<((bool, NaturalKey, String), usize)> = online
            .iter()
            .enumerate()
            .map(|(i, r)| ((words::strip(&r.name).is_empty(), NaturalKey::new(&r.name), words::casefold(&r.sub)), i))
            .collect();
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        let order = Arc::new(keyed.into_iter().map(|(_, i)| i).collect::<Vec<_>>());
        *kept = Some((online.clone(), order.clone()));
        order
    }

    /// The online rows of this kind (and the other with the tick), made once per list.
    fn made(&self, online: &Arc<Vec<databases::Row>>, kind: Kind, any_kind: bool) -> Arc<Vec<(String, Row)>> {
        {
            let mut made = lock(&self.made);
            // (rows of an older list: let go)
            made.retain(|m| Arc::ptr_eq(&m.of, online));
            if let Some(m) = made.iter().find(|m| m.kind == kind && m.any_kind == any_kind) {
                return m.rows.clone();
            }
        }
        let order = self.sorted(online);
        let (notes, convs) = (&self.words.notes, &self.words.convs);
        let rows: Vec<(String, Row)> = order
            .iter()
            .map(|&i| &online[i])
            .filter(|it| any_kind || (it.kind == "t") == (kind == Kind::Target))
            .map(|it| {
                let is_t = it.kind == "t";
                let unit = format!("{}|{}", it.site, it.sub);
                let how = if is_t {
                    String::new()
                } else {
                    notes
                        .get(&unit)
                        .filter(|n| !n.is_empty())
                        .or_else(|| notes.get(&it.site))
                        .cloned()
                        .unwrap_or_default()
                };
                let convs = if is_t {
                    Vec::new()
                } else {
                    convs
                        .get(&unit)
                        .filter(|c| !c.is_empty())
                        .or_else(|| convs.get(&it.site))
                        .cloned()
                        .unwrap_or_default()
                };
                let hay = words::lower(&format!("{} {} {}", it.name, it.sub, it.site));
                let row = Row {
                    src: Src::Db,
                    key: format!("db:{}|{}|{}", it.site, it.name, it.sub),
                    id: Some(it.id.clone()),
                    name: it.name.clone(),
                    sub: format!("{} · {}", it.sub, it.site),
                    current: false,
                    rig: it.rig.clone(),
                    form: it.form.clone(),
                    site: it.site.clone(),
                    other: is_t != (kind == Kind::Target),
                    is_target: is_t,
                    link: it.link.clone().filter(|l| !l.is_empty()),
                    how,
                    convs,
                    device: None,
                    file: None,
                };
                (hay, row)
            })
            .collect();
        let rows = Arc::new(rows);
        lock(&self.made).push(Made { of: online.clone(), kind, any_kind, rows: rows.clone() });
        rows
    }
}

/// Every typed word is in the text.
fn hit(hay: &str, ws: &[String]) -> bool {
    ws.iter().all(|w| hay.contains(w.as_str()))
}

/// Whether an entry is of the model typed itself: the words typed, run together, are the last words of its name,
/// anything in brackets left out ("hd 600" is "Sennheiser HD600"; a pad "(… HD600 Pads)", "HD424 (600 Ohm)" and "HD600 S"
/// are others). `typed`: the letters and digits typed, in lower case. Read from the name's end without making a text:
/// asked of up to 55,000 names at a key.
fn is_model(name: &str, typed: &[char]) -> bool {
    let mut left = typed.iter().rev();
    let mut open = 0usize;
    for ch in name.chars().rev() {
        let inside = open > 0;
        match ch {
            ')' => open += 1,
            '(' => open = open.saturating_sub(1),
            _ => {}
        }
        if inside {
            continue;
        }
        let whole = left.len() == 0;
        if !ch.is_alphanumeric() {
            // (the words typed are over at a word's start)
            if whole {
                return true;
            }
        } else if whole || !left.next().is_some_and(|t| ch.to_lowercase().eq([*t])) {
            return false;
        }
    }
    left.len() == 0
}

/// The app's measurements as devices (the page's groups): each device's files A to Z, the devices A to Z.
pub(crate) fn devices(inputs: &InputsState) -> Vec<(String, Vec<(String, bool)>)> {
    let mut files: Vec<(String, bool)> = inputs.measurements.iter().map(|m| (m.name.clone(), m.included)).collect();
    files.sort_by_cached_key(|(n, _)| NaturalKey::new(n));
    let mut out: Vec<(String, Vec<(String, bool)>)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for f in files {
        let dev = device_name(std::slice::from_ref(&f.0));
        let i = *at.entry(dev.clone()).or_insert_with(|| {
            out.push((dev, Vec::new()));
            out.len() - 1
        });
        out[i].1.push(f);
    }
    out.sort_by_cached_key(|(d, _)| NaturalKey::new(d));
    out
}

impl Find {
    /// The online rows for the words (their places in `made`): with words typed, the model typed itself first (the
    /// owner, 2026-12-22: Enter takes the first row), then the names that start with the first word, each part still A
    /// to Z.
    pub(crate) fn db_rows(
        &self,
        ask: &FindAsk,
        view: &View<'_>,
        ws: &[String],
    ) -> (Arc<Vec<(String, Row)>>, Vec<usize>) {
        let made = self.made(view.online, ask.kind, ask.any_kind);
        let mut out: Vec<usize> = (0..made.len()).filter(|&i| hit(&made[i].0, ws)).collect();
        if let Some(first) = ws.first() {
            let typed: Vec<char> = ws.iter().flat_map(|w| w.chars()).filter(|c| c.is_alphanumeric()).collect();
            // (three lists, not a sort: a letter typed finds nearly every row)
            let mut parts: [Vec<usize>; 3] = Default::default();
            for i in out {
                let (hay, row) = &made[i];
                let part = if !typed.is_empty() && is_model(&row.name, &typed) {
                    0
                } else if hay.starts_with(first.as_str()) {
                    1
                } else {
                    2
                };
                parts[part].push(i);
            }
            out = parts.concat();
        }
        (made, out)
    }
}

fn app_rig(view: &View<'_>, n: &str) -> String {
    view.app_rigs.get(n).cloned().unwrap_or_default()
}

/// The rig of a set of files: theirs when they agree; the same rig with "?" when they differ only by a guess; else
/// "mixed".
fn device_rig(view: &View<'_>, files: &[(String, bool)]) -> String {
    let mut rs: Vec<String> = Vec::new();
    for (n, _) in files {
        let r = app_rig(view, n);
        if !rs.contains(&r) {
            rs.push(r);
        }
    }
    match rs.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, ..] => {
            let bare = first.replace('?', "");
            if rs.iter().all(|r| r.replace('?', "") == bare) { format!("{bare}?") } else { "mixed".to_owned() }
        }
    }
}

pub(crate) fn app_rows(ask: &FindAsk, view: &View<'_>, ws: &[String]) -> Vec<Row> {
    let inp = view.inputs;
    let mut out: Vec<Row> = Vec::new();
    if ask.kind == Kind::Target {
        for n in &inp.targets {
            if !hit(&words::lower(n), ws) {
                continue;
            }
            let current = *n == inp.active_target;
            out.push(Row {
                src: Src::App,
                key: format!("app:t:{n}"),
                id: None,
                name: ntpath::splitext(n).0.to_owned(),
                sub: if current { "your target" } else { "saved" }.to_owned(),
                current,
                rig: app_rig(view, n),
                form: name_form(n).to_owned(),
                site: "app".to_owned(),
                other: false,
                is_target: false,
                link: None,
                how: String::new(),
                convs: Vec::new(),
                device: None,
                file: Some(n.clone()),
            });
        }
    } else {
        for (name, files) in devices(inp) {
            let each: Vec<String> = files.iter().map(|(f, _)| words::lower(f)).collect();
            let hay = format!("{} {}", words::lower(&name), each.join(" "));
            if !hit(&hay, ws) {
                continue;
            }
            let (n, on) = (files.len(), files.iter().filter(|(_, ticked)| *ticked).count());
            let selected = match on {
                0 => String::new(),
                _ if on == n => " · all selected".to_owned(),
                _ => format!(" · {on} selected"),
            };
            out.push(Row {
                src: Src::App,
                key: format!("app:m:{name}"),
                id: None,
                sub: format!("{n} file{}{selected}", if n > 1 { "s" } else { "" }),
                current: on > 0,
                rig: device_rig(view, &files),
                form: name_form(&name).to_owned(),
                name,
                site: "app".to_owned(),
                other: false,
                is_target: false,
                link: None,
                how: String::new(),
                convs: Vec::new(),
                device: Some(files),
                file: None,
            });
        }
    }
    out.sort_by_cached_key(|r| NaturalKey::new(&r.name));
    out
}

/// The database whose downloads folder a folder is in (by the folder's first part there), if any.
fn site_of_folder<'a>(view: &View<'a>, p: &str) -> Option<&'a SiteRef> {
    let dl = words::lower(view.downloads);
    if dl.is_empty() || !words::lower(p).starts_with(&dl) {
        return None;
    }
    let name = first_part(p, dl.chars().count());
    view.sites.iter().find(|s| s.folder == name)
}

/// The first folder of a path after its first `n` characters and a separator.
fn first_part(p: &str, n: usize) -> String {
    let rest: String = p.chars().skip(n + 1).collect();
    rest.replace('/', "\\").split('\\').next().unwrap_or("").to_owned()
}

/// A folder as This PC's rows show it: "downloaded from <database>" in the downloads folder, "~\…" under your home,
/// else the whole path.
fn short_path(view: &View<'_>, p: &str) -> String {
    let low = words::lower(p);
    let dl = view.downloads;
    if !dl.is_empty() && low.starts_with(&words::lower(dl)) {
        return format!("downloaded from {}", first_part(p, dl.chars().count()));
    }
    let home = view.home;
    if !home.is_empty() && low.starts_with(&words::lower(home)) {
        return format!("~{}", p.chars().skip(home.chars().count()).collect::<String>());
    }
    p.to_owned()
}

pub(crate) fn pc_rows(ask: &FindAsk, view: &View<'_>, ws: &[String]) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for (i, g) in view.pc.iter().enumerate() {
        if g.in_app || !(ask.any_kind || g.kind == ask.kind) {
            continue;
        }
        if !hit(&words::lower(&format!("{} {}", g.name, g.folder)), ws) {
            continue;
        }
        let site = site_of_folder(view, &g.folder);
        let is_t = g.kind == Kind::Target;
        let what = if is_t {
            "target".to_owned()
        } else if g.files.len() > 1 {
            format!("{} files", g.files.len())
        } else {
            "measurement".to_owned()
        };
        let site_form = site.map_or("", |s| s.form.as_str());
        let form = if is_t {
            Some(name_form(&g.name)).filter(|f| !f.is_empty()).unwrap_or(site_form)
        } else {
            Some(site_form).filter(|f| !f.is_empty()).unwrap_or_else(|| name_form(&g.name))
        };
        out.push(Row {
            src: Src::Pc,
            key: format!("pc:{}|{}", g.folder, g.name),
            id: Some(g.id.clone()),
            name: g.name.clone(),
            sub: format!("{what} · {}", short_path(view, &g.folder)),
            current: false,
            rig: view.pc_rigs.get(i).cloned().unwrap_or_default(),
            form: form.to_owned(),
            site: site.map_or_else(|| "pc".to_owned(), |s| s.short.clone()),
            other: g.kind != ask.kind,
            is_target: is_t,
            link: None,
            how: String::new(),
            convs: Vec::new(),
            device: None,
            file: None,
        });
    }
    out.sort_by_cached_key(|r| (NaturalKey::new(&r.name), NaturalKey::new(&r.sub)));
    out
}
