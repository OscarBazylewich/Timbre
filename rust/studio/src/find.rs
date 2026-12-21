//! Find and Sources (plan 2.6; service.py's /api/db and /api/library routes, picker.py's drawing, sources_window.py's
//! rows): Find's list over the app, This PC and the online lists; This PC's search and the online lists started and
//! looked at; squig.link's list, the names of the databases you added and one entry for the wait; Sources' table.
//!
//! The lists and This PC's search run on threads of their own: the page hears of them through the `lists` and
//! `library` events (eq_windows::wire) and asks for rows again only when a count or change number moved.

use base::pyjson::{Dict, Value};
use databases::{AddedName, DirectoryItem, EntryInfo, ListsStatus, Site, SiteStatus, site_form};
use eqset::py;
use find::{Filters, FindAnswer, FindAsk, RigWords, SiteRef, Tab, View, commas};
use library::{LibraryStatus, expanduser, expandvars};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{Studio, args, words};

// ---------------------------------------------------------------- Find's list

/// One drawing of Find… (picker.py's state): the kind, the tab, the words typed, the filters and the ticks, what the
/// window shows of its own, and Make an EQ's settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct FindRowsArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "\"target\" | \"measurement\"")]
    pub kind: Option<Value>,
    #[serde(default)]
    #[ts(optional, as = "Option<Tab>")]
    pub tab: Option<Value>,
    /// What the search box holds.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub words: Option<Value>,
    #[serde(default)]
    #[ts(optional, as = "Option<Filters>")]
    pub filters: Option<Value>,
    /// Targets and measurements: the other kind listed too.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub any_kind: Option<Value>,
    /// The measurements in the app whose files show (Show files), by name.
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub expanded: Option<Value>,
    /// The rows whose curve is on the graph (Preview), by key.
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub previews: Option<Value>,
    /// The row whose Use is downloading, by key.
    #[serde(default)]
    #[ts(optional, type = "string | null")]
    pub busy: Option<Value>,
}

/// The texts of a list part (a value that isn't a list of texts: none).
fn texts(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_list)
        .map(|l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

/// Find…'s list for this ask (picker.py's render): every source searched, the tab's sections, the filters' lists with
/// their counts, the tabs' counts and the line under the filters; only the rows shown go to the page. The online rows
/// are made once per list (55,000 of them): the first drawing after the lists change takes longer.
pub fn find_rows(s: &Studio, a: FindRowsArgs) -> Result<FindAnswer, CmdError> {
    let kind = args::kind(a.kind.as_ref())?;
    let cfg = s.cfg_from(a.settings.as_ref())?;
    // (the filters read as a saved kind's are: a value of the wrong kind counts as none)
    let filters = match a.filters.as_ref() {
        Some(f @ Value::Dict(_)) => {
            Filters::saved(Some(&Value::Dict(Dict::from_iter([(kind.name().to_owned(), f.clone())]))), kind)
        }
        _ => Filters::default(),
    };
    let ask = FindAsk {
        kind,
        tab: a.tab.and_then(|t| base::pyjson::from_value(t).ok()).unwrap_or(Tab::All),
        words: a.words.as_ref().and_then(Value::as_str).unwrap_or("").to_owned(),
        filters,
        any_kind: args::on(a.any_kind.as_ref()),
        expanded: texts(a.expanded.as_ref()),
        previews: texts(a.previews.as_ref()),
        busy: a.busy.as_ref().and_then(Value::as_str).map(str::to_owned),
    };
    let inputs = s.inputs(&cfg)?;
    let find = s.part(|_| find::Find::new(RigWords::shipped()));
    let online = find.online(&s.lists, &find::entry_rig(&s.rigs));
    let items = s.library.items();
    let pc_rigs = find.pc_tags(&items, |g| s.rigs.library_rigs(g));
    let sites: Vec<SiteRef> = s.lists.all_sites().iter().map(SiteRef::of).collect();
    let downloads = s.places.downloads.to_string_lossy();
    let home = expanduser("~", &|n| s.places.var(n).map(str::to_owned));
    let view = View {
        inputs: &inputs.list,
        app_rigs: &inputs.rigs,
        pc: &items,
        pc_rigs: &pc_rigs,
        scanning: s.library.status().scanning,
        online: &online,
        loading: s.lists.status().loading,
        sites: &sites,
        downloads: &downloads,
        home: &home,
        offline: s.lists.net().offline(),
    };
    Ok(find.rows(&ask, &view))
}

// ---------------------------------------------------------------- This PC and the online lists

/// A search or a load started: Make an EQ's settings, and whether it runs again now (Search again, Update the lists).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct StartArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub force: Option<Value>,
}

/// This PC's search started on a thread of its own (not again for the same folders within a minute unless forced),
/// and where it is.
pub fn lib_scan(s: &Studio, a: StartArgs) -> Result<LibraryStatus, CmdError> {
    let cfg = s.cfg_from(a.settings.as_ref())?;
    s.library.start_scan(&cfg, args::on(a.force.as_ref()));
    Ok(s.library.status())
}

pub fn lib_status(s: &Studio) -> LibraryStatus {
    s.library.status()
}

/// The online lists loading on a thread of their own (not again within 30 minutes for the same databases unless
/// forced), and their state.
pub fn db_refresh(s: &Studio, a: StartArgs) -> Result<ListsStatus, CmdError> {
    let cfg = s.cfg_from(a.settings.as_ref())?;
    s.lists.start_refresh(&cfg, args::on(a.force.as_ref()));
    Ok(s.lists.status())
}

pub fn db_status(s: &Studio) -> ListsStatus {
    s.lists.status()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct DirectoryArgs {
    /// Fetched now, not the copy kept for 3 days.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub refresh: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Directory {
    pub items: Vec<DirectoryItem>,
}

/// squig.link's list of databases, to add one from (it can wait on the network up to 20 s: off the window's thread).
pub fn db_directory(s: &Studio, a: DirectoryArgs) -> Directory {
    Directory { items: s.lists.directory(args::on(a.refresh.as_ref())) }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct AddedArgs {
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub urls: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct AddedNames {
    /// [address, its name and group], in the order asked.
    pub sites: Vec<(String, AddedName)>,
}

/// The name and group of each address you added (from squig.link's saved list; no internet); a part that isn't
/// text is left out.
pub fn db_added(s: &Studio, a: AddedArgs) -> AddedNames {
    AddedNames { sites: s.lists.added_names(&texts(a.urls.as_ref())) }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct EntryArgs {
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub id: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct EntryAnswer {
    pub entry: EntryInfo,
}

/// One database entry by its id, from the lists in memory (no internet): its names, tag, website and link, and
/// whether that link is only the database's page (the wait then says to select the entry). An id that isn't there,
/// or isn't text, has the words that say to update the lists.
pub fn db_entry(s: &Studio, a: EntryArgs) -> Result<EntryAnswer, CmdError> {
    let id = a.id.as_ref().and_then(Value::as_str).unwrap_or("");
    s.lists.entry_info(id).map(|entry| EntryAnswer { entry }).map_err(words)
}

// ---------------------------------------------------------------- Sources' table

/// A change in Sources, made to the settings sent (the page keeps and saves the answer's settings).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum SourcesChange {
    /// Ticks: these databases on or off (a group's tick: every database it shows).
    Turn { urls: Vec<String>, on: bool },
    /// Add a database: a web address typed or chosen in squig.link's list.
    Add { url: String },
    /// A database you added, off the list (its ✕).
    Remove { url: String },
    /// Undo of a removal: back in its place, on or off as it was.
    PutBack { url: String, at: usize, off: bool },
    /// Add a folder…: the folder chosen, at the end of the list ("", none chosen: nothing).
    AddFolder { folder: String },
    /// A folder's ✕ (old settings can list a folder twice: one copy goes).
    RemoveFolder { folder: String },
    /// Undo of a folder's removal: back in its place, unless added again meanwhile.
    PutBackFolder { folder: String, at: usize, copies: usize },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct SourcesArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    /// The search box's words ("Search databases…").
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub search: Option<Value>,
    /// Which databases show: all, those on, those off.
    #[serde(default)]
    #[ts(optional, type = "\"all\" | \"on\" | \"off\"")]
    pub show: Option<Value>,
    #[serde(default)]
    #[ts(optional, as = "Option<SourcesChange>")]
    pub change: Option<Value>,
}

/// A folder to search, as saved (a path with %VAR% or ~ kept), and the curve files This PC's search found in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct FolderRow {
    pub path: String,
    pub curves: usize,
}

/// A database's row: its tick, name and address; Type and Rig; its Curves cell ("1,930", "1,204 · from image", "off",
/// "loading…", "failed to load" with the error as its tooltip, or empty); whether it's one you added (its ✕).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct DatabaseRow {
    pub name: String,
    pub url: String,
    pub on: bool,
    /// What it measures: Find's Type words ("IEM", "Headphone", "Earbud"), "" when not known.
    #[serde(rename = "type")]
    pub form: String,
    /// The rig its measurements use ("5128", "711"), "" when not known.
    pub rig: String,
    pub curves: String,
    pub error: Option<String>,
    pub extra: bool,
}

/// A group's heading row: its title, "N of M on · <curves>", its tick (all on, none, or some: "mixed").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct DatabaseGroup {
    pub key: String,
    pub title: String,
    pub line: String,
    #[ts(type = "\"on\" | \"off\" | \"mixed\"")]
    pub tick: &'static str,
    pub rows: Vec<DatabaseRow>,
}

/// Sources' table and lines, after the change asked for.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct SourcesView {
    /// The settings with the change made (as sent without one).
    #[ts(type = "Record<string, unknown>")]
    pub settings: Value,
    /// A change refused, in a bubble at its button ("Database already added").
    pub refused: Option<String>,
    /// The window's line after a change ("Database added. Loading list…", "Removed “<name>”").
    pub said: Option<String>,
    /// The change that undoes this one (a removal's Undo in the window's line).
    pub undo: Option<SourcesChange>,
    pub folders: Vec<FolderRow>,
    /// Where Add a folder…'s dialog starts: the last folder of the list, %VAR% and ~ made whole, else your home.
    pub folder_start: String,
    /// The empty list's words ("No folders added, so Downloads, Documents, Desktop and Music are searched").
    pub folders_empty: String,
    /// The gray line of This PC's search ("Searching… 12 curve files", "212 curve files in Downloads, …").
    pub search_line: String,
    pub groups: Vec<DatabaseGroup>,
    /// Nothing to show: "No matches. …" or "No databases yet. …".
    pub nothing: Option<String>,
    /// "In progress…" while the lists load, else "N on · N curves".
    pub db_line: String,
}

/// An address as Sources compares two (url_key): no spaces at its ends, no "/" at its end, lower case.
fn url_key(u: &str) -> String {
    base::words::lower(base::words::strip(u).trim_end_matches('/'))
}

fn web_address(u: &str) -> bool {
    let low = u.to_lowercase();
    low.starts_with("http://") || low.starts_with("https://")
}

/// The settings' databases part ({} when missing), made a dict.
fn databases_part(cfg: &mut Value) -> &mut Dict {
    if !matches!(cfg, Value::Dict(_)) {
        *cfg = Value::Dict(Dict::new());
    }
    let Value::Dict(d) = cfg else { unreachable!("made a dict just above") };
    let db = d.entry("databases".to_owned()).or_insert_with(|| Value::Dict(Dict::new()));
    if !matches!(db, Value::Dict(_)) {
        *db = Value::Dict(Dict::new());
    }
    let Value::Dict(db) = db else { unreachable!("made a dict just above") };
    db
}

/// A list of texts of the settings' databases part.
fn db_list(cfg: &Value, key: &str) -> Vec<String> {
    texts(py::get_path(cfg, &format!("databases.{key}")))
}

fn set_db_list(cfg: &mut Value, key: &str, list: Vec<String>) {
    databases_part(cfg).insert(key.to_owned(), Value::List(list.into_iter().map(Value::from).collect()));
}

/// The folders to search as saved (library.folders).
fn folder_list(cfg: &Value) -> Vec<String> {
    texts(py::get_path(cfg, "library.folders"))
}

fn set_folder_list(cfg: &mut Value, list: Vec<String>) {
    py::set_path(cfg, "library.folders", Value::List(list.into_iter().map(Value::from).collect()));
}

/// A folder as saved with its ~ and %VAR% made whole.
fn whole(s: &Studio, path: &str) -> String {
    let vars = |n: &str| s.places.var(n).map(str::to_owned);
    expandvars(&expanduser(path, &vars), &vars)
}

/// One database of the table, before it is drawn (sources_window.py's rows).
struct Row {
    name: String,
    url: String,
    group: String,
    on: bool,
    builtin: bool,
    extra: bool,
    browse: bool,
    site: Site,
}

/// A database you added, for its row: named and grouped as the table has it, its rig from squig.link's saved list, as
/// Lists::added_site makes it. Not made by that one, which also puts the database in use (among the app's databases,
/// until it closes): only a load of the lists does that, so one switched off or not saved yet never is.
fn added_by_you(listed: &[DirectoryItem], name: &str, group: &str, url: &str) -> Site {
    let of_list = listed.iter().rfind(|d| url_key(&d.url) == url_key(url));
    let rig = match of_list.map(|d| d.kind.as_str()) {
        Some("5128") => (Some("5128".to_owned()), true),
        Some("IEMs") => (Some("711".to_owned()), false),
        _ => (None, false),
    };
    Site { group: group.to_owned(), rig: Some(rig), extra: true, ..Site::new(name, "", url) }
}

/// Every database of the table: the app's and squig.link's (on unless you switched it off, or off unless you switched
/// it on), then the ones you added that are loaded, then the ones you added that aren't (named from squig.link's saved
/// list, or by their address in Added by you; a web address only, each once).
fn rows(s: &Studio, cfg: &Value, status: &ListsStatus) -> Vec<Row> {
    let disabled = db_list(cfg, "disabled");
    let enabled = db_list(cfg, "enabled");
    let mut rows: Vec<Row> = s
        .lists
        .all_sites()
        .into_iter()
        .map(|site| Row {
            name: site.name.clone(),
            url: site.url.clone(),
            group: site.group.clone(),
            on: if site.on { !disabled.contains(&site.name) } else { enabled.contains(&site.name) },
            builtin: site.on,
            extra: false,
            browse: s.lists.list_only(&site),
            site,
        })
        .collect();
    let mine: Vec<String> = db_list(cfg, "extra").iter().map(|u| url_key(u)).collect();
    let listed = if mine.is_empty() { Vec::new() } else { s.lists.saved_directory() };
    let off: Vec<String> = db_list(cfg, "extra_off").iter().map(|u| url_key(u)).collect();
    // (one row for each address: one that squig.link's list names since it was added is a row above, and settings that
    // hold an address twice load it twice)
    let mut have: Vec<String> = rows.iter().map(|r| url_key(&r.url)).collect();
    for st in status.sites.iter().filter(|st| st.extra && mine.contains(&url_key(&st.url))) {
        if have.contains(&url_key(&st.url)) {
            continue;
        }
        have.push(url_key(&st.url));
        let group = if st.group.is_empty() { "added" } else { st.group.as_str() };
        rows.push(Row {
            name: st.name.clone(),
            url: st.url.clone(),
            group: group.to_owned(),
            on: !off.contains(&url_key(&st.url)),
            builtin: false,
            extra: true,
            browse: false,
            site: added_by_you(&listed, &st.name, group, &st.url),
        });
    }
    let rest: Vec<String> =
        db_list(cfg, "extra").into_iter().filter(|u| !have.contains(&url_key(u)) && web_address(u)).collect();
    let named = if rest.is_empty() { Vec::new() } else { s.lists.added_names(&rest) };
    for u in rest {
        if have.contains(&url_key(&u)) {
            continue;
        }
        have.push(url_key(&u));
        let (name, group) = named.iter().find(|(k, _)| *k == u).map_or_else(
            || (u.rsplit("://").next().unwrap_or(&u).trim_end_matches('/').to_owned(), "added".to_owned()),
            |(_, n)| (n.name.clone(), n.group.clone()),
        );
        rows.push(Row {
            on: !off.contains(&url_key(&u)),
            builtin: false,
            extra: true,
            browse: false,
            site: added_by_you(&listed, &name, &group, &u),
            name,
            group,
            url: u,
        });
    }
    rows
}

/// Find's Type words for what a database measures.
fn form_words(site: &Site) -> &'static str {
    match site_form(site) {
        "iem" => "IEM",
        "hp" => "Headphone",
        "earbud" => "Earbud",
        _ => "",
    }
}

/// The change asked for, made to the settings: (refused words, the line's words, its Undo).
type Done = (Option<String>, Option<String>, Option<SourcesChange>);

fn change(s: &Studio, cfg: &mut Value, c: SourcesChange, status: &ListsStatus) -> Done {
    match c {
        SourcesChange::Turn { urls, on } => {
            let keys: Vec<String> = urls.iter().map(|u| url_key(u)).collect();
            for r in rows(s, cfg, status).into_iter().filter(|r| keys.contains(&url_key(&r.url))) {
                if r.extra {
                    // (a database you added stays in the list, switched off: only its ✕ removes it)
                    let mut kept: Vec<String> =
                        db_list(cfg, "extra_off").into_iter().filter(|u| url_key(u) != url_key(&r.url)).collect();
                    if !on {
                        kept.push(r.url.clone());
                    }
                    set_db_list(cfg, "extra_off", kept);
                } else {
                    let key = if r.builtin { "disabled" } else { "enabled" };
                    let mut names = db_list(cfg, key);
                    names.retain(|n| *n != r.name);
                    if on != r.builtin {
                        names.push(r.name.clone());
                    }
                    names.sort();
                    names.dedup();
                    set_db_list(cfg, key, names);
                }
            }
            (None, None, None)
        }
        SourcesChange::Add { url } => {
            let u = base::words::strip(&url).to_owned();
            if !(u.starts_with("http://") || u.starts_with("https://")) {
                return (Some("Enter a database URL starting with https:// or http://".to_owned()), None, None);
            }
            if rows(s, cfg, status).iter().any(|r| url_key(&r.url) == url_key(&u)) {
                return (Some("Database already added".to_owned()), None, None);
            }
            let mut extra = db_list(cfg, "extra");
            extra.push(u);
            set_db_list(cfg, "extra", extra);
            // (offline, the app loads no list: only "Database added")
            let said = if s.lists.net().offline() { "Database added" } else { "Database added. Loading list…" };
            (None, Some(said.to_owned()), None)
        }
        SourcesChange::Remove { url } => {
            let key = url_key(&url);
            let name = rows(s, cfg, status).into_iter().find(|r| url_key(&r.url) == key).map(|r| r.name);
            let extra = db_list(cfg, "extra");
            let Some(at) = extra.iter().position(|u| url_key(u) == key) else { return (None, None, None) };
            let off = db_list(cfg, "extra_off");
            let was_off = off.iter().any(|u| url_key(u) == key);
            set_db_list(cfg, "extra", extra.iter().filter(|u| url_key(u) != key).cloned().collect());
            set_db_list(cfg, "extra_off", off.into_iter().filter(|u| url_key(u) != key).collect());
            let undo = SourcesChange::PutBack { url: extra[at].clone(), at, off: was_off };
            (None, Some(format!("Removed \u{201c}{}\u{201d}", name.unwrap_or(url))), Some(undo))
        }
        SourcesChange::PutBack { url, at, off } => {
            let mut extra = db_list(cfg, "extra");
            // (added again meanwhile: nothing to put back)
            if !extra.iter().any(|u| url_key(u) == url_key(&url)) {
                extra.insert(at.min(extra.len()), url.clone());
                set_db_list(cfg, "extra", extra);
                if off {
                    let mut was = db_list(cfg, "extra_off");
                    was.push(url);
                    set_db_list(cfg, "extra_off", was);
                }
            }
            (None, None, None)
        }
        SourcesChange::AddFolder { folder } => {
            // (Windows' folder dialog cancelled gives no name, which normpath would make ".", the folder the app runs in)
            if base::words::strip(&folder).is_empty() {
                return (None, None, None);
            }
            let mut have = folder_list(cfg);
            let got = base::ntpath::normpath(&folder);
            let same = |p: &str| base::words::normcase(&base::ntpath::normpath(&whole(s, p)));
            if have.iter().any(|p| same(p) == same(&got)) {
                return (Some("Folder already added".to_owned()), None, None);
            }
            have.push(got);
            set_folder_list(cfg, have);
            (None, None, None)
        }
        SourcesChange::RemoveFolder { folder } => {
            let mut have = folder_list(cfg);
            let Some(at) = have.iter().position(|p| *p == folder) else { return (None, None, None) };
            let copies = have.iter().filter(|p| **p == folder).count();
            have.remove(at);
            set_folder_list(cfg, have);
            let name = folder.replace('\\', "/").trim_end_matches('/').rsplit('/').next().unwrap_or("").to_owned();
            let name = if name.is_empty() { folder.clone() } else { name };
            let undo = SourcesChange::PutBackFolder { folder, at, copies };
            (None, Some(format!("Removed \u{201c}{name}\u{201d}")), Some(undo))
        }
        SourcesChange::PutBackFolder { folder, at, copies } => {
            let mut have = folder_list(cfg);
            // (not when added again meanwhile)
            if have.iter().filter(|p| **p == folder).count() < copies {
                have.insert(at.min(have.len()), folder);
                set_folder_list(cfg, have);
            }
            (None, None, None)
        }
    }
}

/// "N curve files", "1 curve file".
fn files_words(n: u64, what: &str) -> String {
    format!("{n} {what} file{}", if n == 1 { "" } else { "s" })
}

/// A folder's last name ("C:\Users\me\Downloads" is "Downloads").
fn last_name(folder: &str) -> &str {
    folder.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(folder)
}

/// Sources' words for a list with nothing to show: `narrowed` by a search or by On or Off, or no databases at all
/// (only a copy of the app with no databases of its own).
pub fn nothing_words(narrowed: bool) -> &'static str {
    if narrowed {
        "No matches. Try a different search or select All."
    } else {
        "No databases yet. Click Add a database."
    }
}

/// The gray line of This PC's search (poll_lib).
pub fn search_line(st: &LibraryStatus) -> String {
    if !st.error.is_empty() && st.folders.is_empty() {
        return format!("Search failed: {}", st.error);
    }
    if st.scanning {
        return format!("Searching\u{2026} {}", files_words(st.found, "curve"));
    }
    if !st.error.is_empty() {
        return format!("Search interrupted: {}", st.error);
    }
    let where_ = st.folders.iter().map(|f| last_name(f)).collect::<Vec<_>>().join(", ");
    let mut line = format!("{} in {where_}", files_words(st.found, "curve"));
    if st.cloud > 0 {
        line.push_str(&format!(" ({} skipped; download to include)", files_words(st.cloud, "cloud-only OneDrive")));
    }
    line
}

/// The curve files This PC's search found under a folder (each file once, whatever group it is in).
fn curves_under(folder: &str, items: &[library::Group]) -> usize {
    let root = base::words::lower(base::ntpath::normpath(folder).trim_end_matches(['\\', '/']));
    items
        .iter()
        .flat_map(|g| g.files.iter())
        .filter(|f| {
            let f = base::words::lower(f);
            f.len() > root.len() && f.starts_with(&root) && matches!(f.as_bytes()[root.len()], b'\\' | b'/')
        })
        .count()
}

/// Sources' table after the change asked for (sources_window.py's rows and render): This PC's folders with their curve
/// files and the search's line; the databases in their groups, filtered by the search and All / On / Off; the lines.
pub fn sources_view(s: &Studio, a: SourcesArgs) -> Result<SourcesView, CmdError> {
    let mut cfg = s.cfg_from(a.settings.as_ref())?;
    let status = s.lists.status();
    let (refused, said, undo) = match a.change {
        None | Some(Value::Null) => (None, None, None),
        Some(c) => {
            let c: SourcesChange =
                base::pyjson::from_value(c).map_err(|_| CmdError::Missing { field: "change".to_owned() })?;
            change(s, &mut cfg, c, &status)
        }
    };
    let items = s.library.items();
    let folders: Vec<FolderRow> = folder_list(&cfg)
        .into_iter()
        .map(|path| FolderRow { curves: curves_under(&whole(s, base::words::strip(&path)), &items), path })
        .collect();
    let folder_start = whole(s, folders.last().map_or("~", |f| &f.path));
    let usual: Vec<String> = s.library.default_folders().iter().map(|f| last_name(f).to_owned()).collect();
    let usual = if usual.is_empty() {
        ["Downloads", "Documents", "Desktop", "Music"].map(str::to_owned).to_vec()
    } else {
        usual
    };
    let names = match usual.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => usual.join(""),
    };
    let search = base::words::lower(base::words::strip(a.search.as_ref().and_then(Value::as_str).unwrap_or("")));
    let show = a.show.as_ref().and_then(Value::as_str).filter(|w| ["on", "off"].contains(w)).unwrap_or("all");
    let all = rows(s, &cfg, &status);
    let by_url = |u: &str| -> Option<&SiteStatus> { status.sites.iter().find(|st| st.url == u) };
    let keys: Vec<&str> = databases::GROUPS.iter().map(|(k, _)| *k).collect();
    let mut groups = Vec::new();
    let mut total_on = 0;
    for (g, title) in databases::GROUPS {
        let members: Vec<&Row> = all
            .iter()
            .filter(|r| (if keys.contains(&r.group.as_str()) { r.group.as_str() } else { "added" }) == *g)
            .collect();
        if members.is_empty() {
            continue;
        }
        let on: Vec<&&Row> = members.iter().filter(|r| r.on).collect();
        total_on += on.len();
        let n: usize = on.iter().map(|r| by_url(&r.url).map_or(0, |st| st.count)).sum();
        let shown: Vec<&&Row> = members
            .iter()
            .filter(|r| search.is_empty() || base::words::lower(&r.name).contains(&search))
            .filter(|r| show == "all" || (show == "on") == r.on)
            .collect();
        if shown.is_empty() {
            continue;
        }
        let mut line = format!("{} of {} on", on.len(), members.len());
        if n > 0 {
            line.push_str(&format!(" \u{b7} {}", commas(n)));
        }
        let n_on = shown.iter().filter(|r| r.on).count();
        let rows = shown
            .iter()
            .map(|d| {
                let st = by_url(&d.url);
                let curves = match st {
                    _ if !d.on => "off".to_owned(),
                    None if status.loading => "loading\u{2026}".to_owned(),
                    None => String::new(),
                    Some(st) if st.error.is_some() => "failed to load".to_owned(),
                    Some(st) => {
                        let from_image = if d.browse || st.list_only { " \u{b7} from image" } else { "" };
                        format!("{}{from_image}", commas(st.count))
                    }
                };
                DatabaseRow {
                    name: d.name.clone(),
                    url: d.url.clone(),
                    on: d.on,
                    form: form_words(&d.site).to_owned(),
                    rig: d.site.rig.as_ref().and_then(|(k, _)| k.clone()).unwrap_or_default(),
                    curves,
                    error: st.and_then(|st| st.error.clone()).filter(|_| d.on),
                    extra: d.extra,
                }
            })
            .collect();
        groups.push(DatabaseGroup {
            key: (*g).to_owned(),
            title: (*title).to_owned(),
            line,
            tick: if n_on == shown.len() {
                "on"
            } else if n_on == 0 {
                "off"
            } else {
                "mixed"
            },
            rows,
        });
    }
    let nothing = groups.is_empty().then(|| nothing_words(!search.is_empty() || show != "all").to_owned());
    let db_line = if status.loading {
        "In progress\u{2026}".to_owned()
    } else {
        format!("{total_on} on \u{b7} {} curves", commas(status.count))
    };
    Ok(SourcesView {
        settings: cfg,
        refused,
        said,
        undo,
        folders,
        folder_start,
        folders_empty: format!("No folders added, so {names} are searched"),
        search_line: search_line(&s.library.status()),
        groups,
        nothing,
        db_line,
    })
}

pub const COMMANDS: &[Command] = &[
    Command::new::<FindRowsArgs, FindAnswer>("find_rows"),
    Command::new::<StartArgs, LibraryStatus>("lib_scan"),
    Command::new::<NoArgs, LibraryStatus>("lib_status"),
    Command::new::<StartArgs, ListsStatus>("db_refresh"),
    Command::new::<NoArgs, ListsStatus>("db_status"),
    Command::new::<DirectoryArgs, Directory>("db_directory"),
    Command::new::<AddedArgs, AddedNames>("db_added"),
    Command::new::<EntryArgs, EntryAnswer>("db_entry"),
    Command::new::<SourcesArgs, SourcesView>("sources_view"),
];

pub const EVENTS: &[Event] =
    &[Event::new::<databases::ListsNews>("lists"), Event::new::<library::LibraryNews>("library")];
