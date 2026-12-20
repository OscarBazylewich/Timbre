//! The online lists in use (databases.py's state, refresh_now, start_refresh, status, assign_ids, set_items): every
//! database's list, from the copy kept on this PC while it is recent (3 days) and of this reading version, else
//! downloaded again; 10 databases at a time; a database whose list fails keeps its older one, and its error is said
//! in Sources. The lists load on a thread of their own: a refresh asked for while one runs runs right after it, with
//! the newer settings; one asked within 30 minutes of the last, for the same databases, with no errors (or offline),
//! is skipped. Each entry gets an id that stays the same through every refresh.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use base::clock::Clock;
use base::pyjson::{Dict, Value};
use net::Net;
use serde::Serialize;
use ts_rs::TS;

use crate::lists_autoeq::read_autoeq;
use crate::lists_cache::{LIST_VERSION, entry_base, load_cache, number, save_cache};
use crate::lists_only::{Marks, entry_link, site_targets};
use crate::lists_py::{ListError, truthy};
use crate::lists_read::read_graph_site;
use crate::lists_sites::Site;

/// Seconds a list is kept before it is downloaded again.
pub const MAX_AGE: f64 = 3.0 * 24.0 * 3600.0;
/// Seconds after a refresh within which another for the same databases is skipped (unless forced).
pub const RECHECK: f64 = 30.0 * 60.0;
/// Databases whose lists load at the same time.
pub const AT_A_TIME: usize = 10;

/// Where the lists are kept on this PC (the cache folder: installed, %LOCALAPPDATA%\AutoEQ Studio\cache).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListFiles {
    /// databases.json: every database's list.
    pub lists: PathBuf,
    /// squigsites.json: squig.link's list of databases.
    pub directory: PathBuf,
    /// list_only.json: the databases that refused a download, with when.
    pub marks: PathBuf,
}

impl ListFiles {
    pub fn in_folder(cache: &Path) -> ListFiles {
        ListFiles {
            lists: cache.join("databases.json"),
            directory: cache.join("squigsites.json"),
            marks: cache.join("list_only.json"),
        }
    }
}

/// Where an entry's file is on its database: a graph site's file name ("<file> L.txt" …, with its own numbered
/// samples, or a set of files averaged together) or AutoEq's address of its CSV.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ref {
    pub file: Option<String>,
    pub url: Option<String>,
    pub files: Option<Vec<String>>,
    pub samples: Option<i64>,
}

/// An entry of a database's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Its id: the same through every refresh (Use buttons, History and the list-only marks find it by it).
    pub id: String,
    /// The id's first part, kept with the entry in the lists file.
    pub h: String,
    /// "measurement" or "target".
    pub kind: String,
    pub name: String,
    /// What Find… shows under the name: the brand, AutoEq's "source · form", a target's group.
    pub sub: String,
    /// The database's short name (AutoEq: the measurement's source).
    pub tag: String,
    pub reference: Option<Ref>,
    /// For a database that is list only: the address that opens the entry on its website.
    pub link: Option<String>,
    /// The database's name and address.
    pub site: String,
    pub site_url: String,
    /// Another entry of its database has its name: its files get names of their own.
    pub dup: bool,
    /// A device type the lists file gave it ("iem", "hp", "earbud"), if any.
    pub form: Option<String>,
}

impl Entry {
    /// An entry of a list's record for this database (its link left out: the lists give it from the marks).
    pub(crate) fn of_item(it: &Dict, site: &Site) -> Entry {
        let words = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let reference = it.get("ref").and_then(Value::as_dict).map(|r| Ref {
            file: r.get("file").and_then(Value::as_str).map(str::to_owned),
            url: r.get("url").and_then(Value::as_str).map(str::to_owned),
            files: r
                .get("files")
                .and_then(Value::as_list)
                .map(|l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect()),
            samples: match r.get("samples") {
                Some(Value::Int(n)) => Some(*n),
                Some(Value::Bool(b)) => Some(i64::from(*b)),
                Some(Value::BigInt(t)) => Some(if t.starts_with('-') { i64::MIN } else { i64::MAX }),
                _ => None,
            },
        });
        Entry {
            id: String::new(),
            h: words("h"),
            kind: words("kind"),
            name: words("name"),
            sub: words("sub"),
            tag: words("tag"),
            reference,
            link: None,
            site: site.name.clone(),
            site_url: site.url.clone(),
            dup: it.get("dup").is_some_and(truthy),
            form: it.get("form").and_then(Value::as_str).map(str::to_owned),
        }
    }

    /// The file name the lists know the entry by (its ref's "file").
    pub fn file(&self) -> Option<&str> {
        self.reference.as_ref().and_then(|r| r.file.as_deref())
    }

    /// The entry's ref as the lists file has it (for its id).
    pub fn ref_value(&self) -> Value {
        let Some(r) = &self.reference else { return Value::Null };
        let mut d = Dict::new();
        if let Some(f) = &r.file {
            d.insert("file".to_owned(), Value::from(f.as_str()));
        }
        if let Some(u) = &r.url {
            d.insert("url".to_owned(), Value::from(u.as_str()));
        }
        if let Some(fs) = &r.files {
            d.insert("files".to_owned(), Value::List(fs.iter().map(|f| Value::from(f.as_str())).collect()));
        }
        if let Some(n) = r.samples {
            d.insert("samples".to_owned(), Value::Int(n));
        }
        Value::Dict(d)
    }
}

/// Each entry's id (download and item find it by it): its first part, then "-2", "-3" … for a first part met
/// before. Entries of one database with the same kind and name are told apart ("dup": their files get their own
/// local names).
pub fn assign_ids(entries: &mut [Entry]) {
    let dup: Vec<bool> = {
        let mut names: HashMap<(&str, &str, &str), usize> = HashMap::new();
        for e in entries.iter() {
            *names.entry((e.site_url.as_str(), e.kind.as_str(), e.name.as_str())).or_default() += 1;
        }
        entries.iter().map(|e| names[&(e.site_url.as_str(), e.kind.as_str(), e.name.as_str())] > 1).collect()
    };
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (e, dup) in entries.iter_mut().zip(dup) {
        let base = if e.h.is_empty() {
            let mut item = Dict::new();
            item.insert("kind".to_owned(), Value::from(e.kind.as_str()));
            item.insert("name".to_owned(), Value::from(e.name.as_str()));
            item.insert("ref".to_owned(), e.ref_value());
            entry_base(&e.site_url, &Value::Dict(item))
        } else {
            e.h.clone()
        };
        let n = seen.entry(base.clone()).or_default();
        *n += 1;
        e.id = if *n == 1 { base } else { format!("{base}-{n}") };
        if dup {
            e.dup = true;
        }
    }
}

/// A database's line in Sources: its entry count, when its list was made, whether it is list only, and why its list
/// failed to load (the error's words; None when it didn't). A failure of the whole refresh is one line "all", with
/// no address.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct SiteStatus {
    pub name: String,
    pub url: String,
    pub count: usize,
    pub error: Option<String>,
    pub group: String,
    pub extra: bool,
    /// When its list was made (seconds since 1970).
    pub updated: Option<f64>,
    pub list_only: bool,
}

/// The lists' state (Sources, Find…, Other measurements): loading or not, each database's line, the count of
/// entries, when the last refresh ended, and a number that goes up each time the entries change (Find… asks for its
/// rows again only then).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct ListsStatus {
    pub loading: bool,
    pub sites: Vec<SiteStatus>,
    pub count: usize,
    pub updated: Option<f64>,
    pub changes: u64,
}

/// What the page is told when the lists change (the `lists` event): only the counts and the change number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
pub struct ListsNews {
    pub loading: bool,
    pub count: usize,
    pub changes: u64,
}

pub(crate) struct State {
    pub(crate) loading: bool,
    pub(crate) sites: Vec<SiteStatus>,
    pub(crate) items: Arc<Vec<Entry>>,
    pub(crate) by_id: HashMap<String, usize>,
    pub(crate) updated: Option<f64>,
    pub(crate) changes: u64,
    /// A refresh asked for while one ran: its settings and whether it was forced.
    pub(crate) again: Option<(Value, bool)>,
}

/// The databases' squig.link sites known from its saved list (looked up for every entry: the file is checked at
/// most every 5 s, and read again only when it changed).
#[derive(Default)]
pub(crate) struct DirIndex {
    pub(crate) checked: f64,
    pub(crate) mtime: Option<std::time::SystemTime>,
    pub(crate) sites: Vec<Site>,
    pub(crate) by_url: HashMap<String, Site>,
}

type Listener = dyn Fn(&ListsNews) + Send + Sync;

/// The online lists of the app: one, shared by every window (a test makes its own, with its own folder and a
/// stand-in for the internet).
pub struct Lists {
    pub(crate) files: ListFiles,
    pub(crate) net: Net,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) state: Mutex<State>,
    /// A refusal learned and the end of a refresh, one at a time: each reads the entries and the marks, then writes
    /// them; at the same time one would lose the other's links or mark.
    pub(crate) lists_lock: Mutex<()>,
    /// Each database's graph tool settings, from the lists as last loaded (each download needs its database's).
    pub(crate) confs: Mutex<HashMap<String, Value>>,
    /// The databases you added that are in use, by address (norm_url), in the order they were first added.
    pub(crate) added: Mutex<Vec<(String, Site)>>,
    pub(crate) index: Mutex<DirIndex>,
    /// When squig.link's list last failed to come.
    pub(crate) directory_failed: Mutex<f64>,
    pub(crate) marks: Mutex<Marks>,
    listeners: Mutex<Vec<Arc<Listener>>>,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The words of a fault of the code (a panic), which Sources shows as the error of what failed.
fn fault_words(fault: &(dyn std::any::Any + Send)) -> String {
    fault
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| fault.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default()
}

/// What one database's refresh got: its record as kept (recent), a new record, or the error that stopped it.
enum Got {
    Kept,
    New(Value),
    Failed(String),
}

impl Lists {
    pub fn new(files: ListFiles, net: Net, clock: Arc<dyn Clock>) -> Arc<Lists> {
        Arc::new(Lists {
            files,
            net,
            clock,
            state: Mutex::new(State {
                loading: false,
                sites: Vec::new(),
                items: Arc::new(Vec::new()),
                by_id: HashMap::new(),
                updated: None,
                changes: 0,
                again: None,
            }),
            lists_lock: Mutex::new(()),
            confs: Mutex::new(HashMap::new()),
            added: Mutex::new(Vec::new()),
            index: Mutex::new(DirIndex::default()),
            directory_failed: Mutex::new(0.0),
            marks: Mutex::new(Marks::default()),
            listeners: Mutex::new(Vec::new()),
        })
    }

    pub fn net(&self) -> &Net {
        &self.net
    }

    pub fn files(&self) -> &ListFiles {
        &self.files
    }

    /// Seconds since 1970 by the lists' clock.
    pub(crate) fn now(&self) -> f64 {
        self.clock.now().unix
    }

    /// `f` called each time the lists change: loading starts or ends, the entries change.
    pub fn on_change(&self, f: impl Fn(&ListsNews) + Send + Sync + 'static) {
        lock(&self.listeners).push(Arc::new(f));
    }

    pub(crate) fn tell(&self) {
        let news = {
            let st = lock(&self.state);
            ListsNews { loading: st.loading, count: st.items.len(), changes: st.changes }
        };
        let listeners: Vec<Arc<Listener>> = lock(&self.listeners).clone();
        for f in listeners {
            f(&news);
        }
    }

    pub fn status(&self) -> ListsStatus {
        let st = lock(&self.state);
        ListsStatus {
            loading: st.loading,
            sites: st.sites.clone(),
            count: st.items.len(),
            updated: st.updated,
            changes: st.changes,
        }
    }

    /// Every entry of every database in use (shared: the list is made again, never changed).
    pub fn items(&self) -> Arc<Vec<Entry>> {
        lock(&self.state).items.clone()
    }

    /// One entry by its id.
    pub fn entry(&self, id: &str) -> Option<Entry> {
        let st = lock(&self.state);
        st.by_id.get(id).and_then(|&i| st.items.get(i)).cloned()
    }

    /// A database's graph tool settings from the lists as last loaded (Null: its list had none; None: no list).
    pub fn conf(&self, site_url: &str) -> Option<Value> {
        lock(&self.confs).get(site_url).cloned()
    }

    /// The entries every search uses from now on; Find… asks for its rows again (its caller tells the listeners,
    /// once it holds no lock of the lists: a listener may ask the lists anything).
    pub(crate) fn set_items(&self, entries: Vec<Entry>) {
        let mut st = lock(&self.state);
        let mut by_id = HashMap::with_capacity(entries.len());
        for (i, e) in entries.iter().enumerate() {
            by_id.insert(e.id.clone(), i);
        }
        st.items = Arc::new(entries);
        st.by_id = by_id;
        st.changes += 1;
    }

    fn index_site(&self, site: &Site) -> Result<(Vec<Value>, Value), ListError> {
        if site.autoeq { read_autoeq(&self.net) } else { read_graph_site(&self.net, site) }
    }

    /// The lists of these databases loaded, in this thread: from the copy kept on this PC while it is recent and of
    /// this reading version (unless `force`), else downloaded, 10 at a time. The lists file is written again only
    /// when a list was downloaded or ids were worked out for entries saved without them (writing every list slowed
    /// the start).
    pub fn refresh_now(&self, sites: &[Site], force: bool) {
        let mut cache = load_cache(&self.files.lists);
        let now = self.now();
        let fresh = |c: &Value| {
            c.get("v").and_then(number) == Some(LIST_VERSION as f64)
                && c.get("time").and_then(number).is_some_and(|t| now - t < MAX_AGE)
        };
        let work: Vec<bool> = sites.iter().map(|s| force || !cache.get(&s.url).is_some_and(fresh)).collect();
        let got = self.ten_at_a_time(sites, &work);
        // (two databases of one address share one result, the last, as the lists of 1.7.17 did)
        let mut result_of: HashMap<&str, usize> = HashMap::new();
        for (i, s) in sites.iter().enumerate() {
            result_of.insert(s.url.as_str(), i);
        }
        let downloaded = result_of.values().any(|&i| matches!(got[i], Got::New(_)));
        let mut added = false;
        let one_at_a_time = lock(&self.lists_lock);
        let refusals = self.refusals();
        let mut status = Vec::with_capacity(sites.len());
        let mut entries: Vec<Entry> = Vec::new();
        let mut placed: Vec<String> = Vec::new();
        for site in sites {
            let i = result_of[site.url.as_str()];
            let lo = self.list_only_by(site, &refusals, now);
            if let Got::New(record) = &got[i]
                && !placed.contains(&site.url)
            {
                cache.insert(site.url.clone(), record.clone());
                placed.push(site.url.clone());
            }
            let error = match &got[i] {
                Got::Failed(words) => Some(words.clone()),
                _ => None,
            };
            let mut n = 0;
            let mut updated = None;
            if let Some(Value::Dict(record)) = cache.get_mut(&site.url) {
                updated = record.get("time").and_then(number);
                let conf = record.get("conf").cloned().unwrap_or(Value::Null);
                let first = entries.len();
                if let Some(Value::List(items)) = record.get_mut("items") {
                    for it in items.iter_mut() {
                        let Value::Dict(it) = it else { continue };
                        if !it.contains_key("h") {
                            let base = entry_base(&site.url, &Value::Dict(it.clone()));
                            it.insert("h".to_owned(), Value::Str(base));
                            added = true;
                        }
                        let mut e = Entry::of_item(it, site);
                        if lo {
                            e.link = Some(entry_link(&site.url, e.file(), Some(&conf)));
                        }
                        entries.push(e);
                        n += 1;
                    }
                }
                if lo {
                    let more = site_targets(site, &entries[first..], Some(&conf));
                    n += more.len();
                    entries.extend(more);
                }
            }
            status.push(SiteStatus {
                name: site.name.clone(),
                url: site.url.clone(),
                count: n,
                error,
                group: site.group.clone(),
                extra: site.extra,
                updated,
                list_only: lo,
            });
        }
        assign_ids(&mut entries);
        if downloaded || added {
            // (a lists file that can't be written simply isn't kept)
            let _ = save_cache(&self.files.lists, &cache);
        }
        *lock(&self.confs) =
            cache.iter().map(|(url, c)| (url.clone(), c.get("conf").cloned().unwrap_or(Value::Null))).collect();
        self.set_items(entries);
        {
            let mut st = lock(&self.state);
            st.loading = false;
            st.sites = status;
            st.updated = Some(self.now());
        }
        drop(one_at_a_time);
        self.tell();
    }

    /// Each database's refresh (those `work` names), 10 at a time; the others keep their recent list. A new list's
    /// time is when it came.
    fn ten_at_a_time(&self, sites: &[Site], work: &[bool]) -> Vec<Got> {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results: Mutex<Vec<Option<Got>>> = Mutex::new((0..sites.len()).map(|_| None).collect());
        let one = |i: usize| {
            if !work[i] {
                return Got::Kept;
            }
            // (a fault of the code while one database's answer is read is that database's error, as 1.7.17 caught
            // any error of one database: it keeps its older list, and the others load)
            let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.index_site(&sites[i])));
            match read {
                Ok(Ok((items, conf))) => {
                    let mut record = Dict::new();
                    record.insert("time".to_owned(), Value::Float(self.now()));
                    record.insert("items".to_owned(), Value::List(items));
                    record.insert("conf".to_owned(), conf);
                    record.insert("v".to_owned(), Value::Int(LIST_VERSION));
                    Got::New(Value::Dict(record))
                }
                Ok(Err(e)) => Got::Failed(e.0),
                Err(fault) => Got::Failed(fault_words(&*fault)),
            }
        };
        std::thread::scope(|scope| {
            for _ in 0..AT_A_TIME.min(sites.len()) {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        if i >= sites.len() {
                            break;
                        }
                        let got = one(i);
                        lock(&results)[i] = Some(got);
                    }
                });
            }
        });
        results.into_inner().unwrap_or_else(|e| e.into_inner()).into_iter().map(|g| g.unwrap_or(Got::Kept)).collect()
    }

    /// The lists loaded on a thread of their own (squig.link's list first: it can wait on the network, and the
    /// window mustn't). Not again when these databases' lists were loaded less than 30 minutes ago without errors
    /// (offline, errors are expected): each Find… asked, and loading 55,000 entries again held the window up. One asked
    /// for while the lists load runs right after (a database added meanwhile). True when a refresh starts now.
    pub fn start_refresh(self: &Arc<Self>, cfg: &Value, force: bool) -> bool {
        let mut urls: Vec<String> = self.sites_for(cfg).into_iter().map(|s| s.url).collect();
        urls.sort();
        {
            let mut st = lock(&self.state);
            if st.loading {
                st.again = Some((cfg.clone(), force));
                return false;
            }
            let mut have: Vec<String> = st.sites.iter().map(|s| s.url.clone()).collect();
            have.sort();
            let recent = st.updated.is_some_and(|u| self.now() - u < RECHECK);
            if !force && recent && have == urls && (self.net.offline() || !st.sites.iter().any(|s| s.error.is_some())) {
                return false;
            }
            st.loading = true;
        }
        self.tell();
        let me = Arc::clone(self);
        let cfg = cfg.clone();
        let started = std::thread::Builder::new().name("lists".to_owned()).spawn(move || me.run(cfg, force));
        if started.is_err() {
            lock(&self.state).loading = false;
            self.tell();
            return false;
        }
        true
    }

    /// The refresh thread's work, and the one asked for meanwhile after it.
    fn run(&self, mut cfg: Value, mut force: bool) {
        loop {
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // (squig.link's list: new databases join the next lists; offline, the saved one is used)
                let _ = self.directory(force);
                self.refresh_now(&self.sites_for(&cfg), force);
            }));
            if let Err(fault) = done {
                let mut st = lock(&self.state);
                st.loading = false;
                st.sites = vec![SiteStatus {
                    name: "all".to_owned(),
                    url: String::new(),
                    count: 0,
                    error: Some(fault_words(&*fault)),
                    group: String::new(),
                    extra: false,
                    updated: None,
                    list_only: false,
                }];
            }
            let again = {
                let mut st = lock(&self.state);
                match st.again.take() {
                    Some(next) => {
                        st.loading = true;
                        Some(next)
                    }
                    None => None,
                }
            };
            self.tell();
            let Some((next_cfg, next_force)) = again else { return };
            (cfg, force) = (next_cfg, next_force);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_refresh_after_failed_one() {
        let mut c = testkit::checks();
        // (tests\eq\test_databases.py's: nothing loaded for real, the stand-in answers nothing; the last refresh failed
        // a moment ago as a whole, a line "all" with no address)
        let folder = testkit::session().folder("after a failed one");
        let net = Net::with_fetcher("2.0.0", Arc::new(net::StandIn::new()));
        net.set_offline(false);
        let lists = Lists::new(ListFiles::in_folder(&folder), net, Arc::new(base::clock::SystemClock));
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        lists.on_change(move |news| {
            let _ = lock(&tx).send(news.loading);
        });
        {
            let mut st = lock(&lists.state);
            st.updated = Some(lists.now());
            st.sites = vec![SiteStatus {
                name: "all".to_owned(),
                url: String::new(),
                count: 0,
                error: Some("x".to_owned()),
                group: String::new(),
                extra: false,
                updated: None,
                list_only: false,
            }];
        }
        let began = lists.start_refresh(&Value::Dict(Dict::new()), false);
        let end = std::time::Instant::now() + testkit::seconds(10.0);
        while lists.status().loading && std::time::Instant::now() < end {
            let _ = rx.recv_timeout(end.saturating_duration_since(std::time::Instant::now()));
        }
        let st = lists.status();
        c.check(
            "databases: a refresh after a failed one isn't refused with \"Missing 'url'\"",
            began && !st.loading && st.sites.iter().all(|s| s.name != "all") && !st.sites.is_empty(),
            &st,
        );
    }
}
