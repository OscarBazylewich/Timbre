//! This PC's list in use and its searches (library.py's start_scan, _scan, refresh_app, status and item).

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use base::clock::Clock;
use base::places::Places;
use base::pyjson::Value;
use base::{files, log, ntpath, words};
use indexmap::IndexMap;
use serde::Serialize;
use ts_rs::TS;

use crate::cache::{CacheEntry, cache_value, good_cache};
use crate::group::{AppFolders, Group, group, sort};
use crate::py::{expanduser, expandvars};
use crate::sniff::{Sniff, sniff};
use crate::walk::{Walked, walk};

/// Seconds: the same folders aren't searched again within this unless asked (Search again). Find… asks each time it
/// opens; a search that had just ended was done again, and the list drawn again after it.
pub const RESCAN_AFTER: f64 = 60.0;

/// The words when a row of This PC is no longer in the list.
pub const NOT_IN_LIST: &str =
    "File not in the This PC list. Run Search again in Find… › Sources… › This PC, then retry.";

/// Progress is told at most this often while a search runs.
const TELL_EVERY: Duration = Duration::from_millis(200);

/// How the search reads a variable of the process (as Windows' os.environ: its name in any case): the folders chosen
/// in Sources may name one ("%USERPROFILE%\Music"), and the usual folders are under the home and OneDrive's folder.
/// The app gives base::places' copy (Places::var), never std::env; a test gives its stand-ins, so no test reads your
/// folders.
pub type Vars = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Where This PC's search reads and writes, and what it never goes into.
#[derive(Clone, Debug, PartialEq)]
pub struct Folders {
    /// Your Targets and Measurements.
    pub app: AppFolders,
    /// cache\library.json.
    pub cache: PathBuf,
    /// The folders never gone into, normcase'd as the walk compares them.
    pub skip: HashSet<String>,
}

impl Folders {
    /// The app's places: never into the program's own folders (output, data, .venv, app, presets, releases, downloads,
    /// runtime), Saved EQs (filter files), the downloads (the online databases' entries, found under Online databases;
    /// with every database downloaded they were about 95,000 files, each Find… went through them all and listed them
    /// twice), the data and the caches.
    pub fn of(places: &Places) -> Folders {
        let program = places.program.to_string_lossy();
        let mut skip: HashSet<String> =
            ["output", "data", ".venv", "app", "presets", "releases", "downloads", "runtime"]
                .iter()
                .map(|d| words::normcase(&ntpath::join(&program, d)))
                .collect();
        for p in [&places.saved_eqs, &places.downloads, &places.data, &places.cache] {
            skip.insert(words::normcase(&p.to_string_lossy()));
        }
        Folders {
            app: AppFolders { targets: places.targets.clone(), measurements: places.measurements.clone() },
            cache: places.cache.join("library.json"),
            skip,
        }
    }
}

/// The search's state (Sources' counts, Find…'s "…" after This PC's count): searching or not, the files seen, the
/// curves found, the online-only files, the folders searched, when the last search ended (seconds since 1970), its
/// error, and the rows in the list. `app_changes` goes up when the app's folders were searched again; `changes` each
/// time the list changes (Find… asks for its rows again only then).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct LibraryStatus {
    pub scanning: bool,
    pub seen: u64,
    pub found: u64,
    pub cloud: u64,
    pub folders: Vec<String>,
    pub finished: Option<f64>,
    pub error: String,
    pub count: usize,
    pub app_changes: u64,
    pub changes: u64,
}

/// What the page is told when This PC's search moves (the `library` event): the counts, never the rows.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct LibraryNews {
    pub scanning: bool,
    pub seen: u64,
    pub found: u64,
    pub cloud: u64,
    pub finished: Option<f64>,
    pub error: String,
    pub count: usize,
    pub app_changes: u64,
    pub changes: u64,
}

/// Where a search has got to, for a test that looks or changes something there: the search has looked at which of
/// its folders exist; the search of your folders, or of the app's folders again, has read every folder and not yet
/// kept its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Looked,
    SearchRead,
    RefreshRead,
}

type Listener = dyn Fn(&LibraryNews) + Send + Sync;
type Hook = dyn Fn(Step) + Send + Sync;

struct State {
    scanning: bool,
    seen: u64,
    found: u64,
    cloud: u64,
    folders: Vec<String>,
    finished: Option<f64>,
    error: String,
    items: Arc<Vec<Group>>,
    by_id: HashMap<String, usize>,
    app_changes: u64,
    /// The refreshes of the app's folders asked for, and the newest that kept its rows.
    app_asked: u64,
    app_shown: u64,
    /// The folders of the last search asked for (the same within RESCAN_AFTER aren't searched again).
    asked: Option<Vec<String>>,
    changes: u64,
    /// The last search's cache lines, kept for refresh_app.
    sniffed: Arc<HashMap<String, CacheEntry>>,
}

/// This PC: the list in use and its searches; one for the app, shared by every window (a test makes its own).
pub struct Library {
    folders: Folders,
    vars: Vars,
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
    listeners: Mutex<Vec<Arc<Listener>>>,
    hook: Mutex<Option<Arc<Hook>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The words of a fault of the code (a panic), as the error of what failed.
fn fault_words(fault: &(dyn std::any::Any + Send)) -> String {
    fault
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| fault.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_else(|| "a fault of the code".to_owned())
}

/// The usual folders: the home's Downloads, Documents, Desktop and Music, and OneDrive's Documents and Desktop (each
/// once), whether they exist or not.
pub fn usual_folders(vars: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let home = expanduser("~", vars);
    let mut out: Vec<String> =
        ["Downloads", "Documents", "Desktop", "Music"].iter().map(|d| ntpath::join(&home, d)).collect();
    if let Some(od) = vars("OneDrive").filter(|v| !v.is_empty()) {
        out.extend(["Documents", "Desktop"].iter().map(|d| ntpath::join(&od, d)));
    }
    let mut seen = HashSet::new();
    out.retain(|f| seen.insert(f.clone()));
    out
}

/// The usual folders that exist (Sources shows them when you chose none).
pub fn default_folders(vars: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    usual_folders(vars).into_iter().filter(|f| Path::new(f).is_dir()).collect()
}

/// The folders a search of these settings (Make an EQ's) looks in, not yet looked at: the folders chosen in Sources
/// (library.folders, each with "~" and its variables made whole), or the usual ones.
pub fn asked_for(cfg: &Value, vars: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let chosen: Vec<String> = cfg
        .get("library")
        .and_then(|l| l.get("folders"))
        .and_then(Value::as_list)
        .map(|l| {
            l.iter()
                .filter_map(Value::as_str)
                .map(words::strip)
                .filter(|f| !f.is_empty())
                .map(|f| expandvars(&expanduser(f, vars), vars))
                .collect()
        })
        .unwrap_or_default();
    if chosen.is_empty() { usual_folders(vars) } else { chosen }
}

impl Library {
    pub fn new(folders: Folders, vars: Vars, clock: Arc<dyn Clock>) -> Arc<Library> {
        Arc::new(Library {
            folders,
            vars,
            clock,
            state: Mutex::new(State {
                scanning: false,
                seen: 0,
                found: 0,
                cloud: 0,
                folders: Vec::new(),
                finished: None,
                error: String::new(),
                items: Arc::new(Vec::new()),
                by_id: HashMap::new(),
                app_changes: 0,
                app_asked: 0,
                app_shown: 0,
                asked: None,
                changes: 0,
                sniffed: Arc::new(HashMap::new()),
            }),
            listeners: Mutex::new(Vec::new()),
            hook: Mutex::new(None),
        })
    }

    pub fn folders(&self) -> &Folders {
        &self.folders
    }

    /// `f` called each time the search moves: it starts, it has seen more files (at most every 0.2 s), it ends, the
    /// app's folders were searched again.
    pub fn on_change(&self, f: impl Fn(&LibraryNews) + Send + Sync + 'static) {
        lock(&self.listeners).push(Arc::new(f));
    }

    /// For tests: `f` called at each Step of a search, on the search's thread.
    pub fn at_each_step(&self, f: impl Fn(Step) + Send + Sync + 'static) {
        *lock(&self.hook) = Some(Arc::new(f));
    }

    fn step(&self, s: Step) {
        let hook = lock(&self.hook).clone();
        if let Some(h) = hook {
            h(s);
        }
    }

    fn news(st: &State) -> LibraryNews {
        LibraryNews {
            scanning: st.scanning,
            seen: st.seen,
            found: st.found,
            cloud: st.cloud,
            finished: st.finished,
            error: st.error.clone(),
            count: st.items.len(),
            app_changes: st.app_changes,
            changes: st.changes,
        }
    }

    fn tell(&self) {
        let news = Library::news(&lock(&self.state));
        let listeners: Vec<Arc<Listener>> = lock(&self.listeners).clone();
        for f in listeners {
            f(&news);
        }
    }

    pub fn status(&self) -> LibraryStatus {
        let st = lock(&self.state);
        LibraryStatus {
            scanning: st.scanning,
            seen: st.seen,
            found: st.found,
            cloud: st.cloud,
            folders: st.folders.clone(),
            finished: st.finished,
            error: st.error.clone(),
            count: st.items.len(),
            app_changes: st.app_changes,
            changes: st.changes,
        }
    }

    /// Every row of the list (shared: the list is made again, never changed).
    pub fn items(&self) -> Arc<Vec<Group>> {
        lock(&self.state).items.clone()
    }

    /// One row by its id, or the words that say it is no longer in the list.
    pub fn item(&self, id: &str) -> Result<Group, String> {
        let st = lock(&self.state);
        st.by_id.get(id).and_then(|&i| st.items.get(i)).cloned().ok_or_else(|| NOT_IN_LIST.to_owned())
    }

    /// The usual folders that exist, under this app's home.
    pub fn default_folders(&self) -> Vec<String> {
        default_folders(&*self.vars)
    }

    /// The folders a search of these settings looks in (asked_for).
    pub fn asked_for(&self, cfg: &Value) -> Vec<String> {
        asked_for(cfg, &*self.vars)
    }

    /// The rows become the list (under the lock).
    fn publish(st: &mut State, items: Vec<Group>) {
        st.by_id = items.iter().enumerate().map(|(i, g)| (g.id.clone(), i)).collect();
        st.items = Arc::new(items);
        st.changes += 1;
    }

    /// A search of the folders these settings ask for, in the background; false when none starts: one runs, or the
    /// same folders were searched within RESCAN_AFTER with no error and `force` isn't given.
    pub fn start_scan(self: &Arc<Self>, cfg: &Value, force: bool) -> bool {
        let asked = self.asked_for(cfg);
        {
            let mut st = lock(&self.state);
            if st.scanning {
                return false;
            }
            let recent = st.finished.is_some_and(|f| self.clock.now().unix - f < RESCAN_AFTER);
            if !force && recent && st.asked.as_ref() == Some(&asked) && st.error.is_empty() {
                return false;
            }
            st.scanning = true;
            st.seen = 0;
            st.found = 0;
            st.cloud = 0;
            st.asked = Some(asked.clone());
        }
        self.tell();
        let me = self.clone();
        let started =
            std::thread::Builder::new().name("This PC's search".to_owned()).spawn(move || me.scan_asked(asked));
        if started.is_err() {
            lock(&self.state).scanning = false;
        }
        started.is_ok()
    }

    /// The search itself, on its own thread: which folders exist is looked at here (a network folder that doesn't
    /// answer, or a disk asleep, took seconds, and the windows ask from their own thread).
    fn scan_asked(&self, asked: Vec<String>) {
        let folders: Vec<String> = asked.into_iter().filter(|f| Path::new(f).is_dir()).collect();
        lock(&self.state).folders = folders.clone();
        self.step(Step::Looked);
        self.scan(&folders);
    }

    /// The search of these folders and the app's two, in this thread (a search running is marked by start_scan).
    pub fn scan(&self, folders: &[String]) {
        let done = catch_unwind(AssertUnwindSafe(|| self.scan_folders(folders)));
        {
            let mut st = lock(&self.state);
            if let Err(fault) = done {
                st.error = fault_words(&*fault);
            }
            st.scanning = false;
        }
        self.tell();
    }

    fn scan_folders(&self, folders: &[String]) {
        let cache = good_cache(&files::read_json(&self.folders.cache).unwrap_or(Value::Null));
        let changes = lock(&self.state).app_changes;
        let app = &self.folders.app;
        let mut roots: Vec<String> = folders.to_vec();
        roots.extend([&app.targets, &app.measurements].map(|p| p.to_string_lossy().into_owned()));
        let mut once = HashSet::new();
        roots.retain(|r| once.insert(r.clone()));
        let mut new_cache: IndexMap<String, CacheEntry> = IndexMap::new();
        let mut found: Vec<(String, Sniff)> = Vec::new();
        let mut done: HashSet<String> = HashSet::new();
        let mut told = Instant::now();
        for root in &roots {
            walk(root, &self.folders.skip, &mut |w| {
                {
                    let mut st = lock(&self.state);
                    match w {
                        Walked::Cloud => st.cloud += 1,
                        Walked::File(_) | Walked::Unnamed => st.seen += 1,
                    }
                }
                if let Walked::File(f) = w {
                    let key = words::normcase(&f.path);
                    if done.insert(key.clone()) {
                        let entry = match cache.get(&key).filter(|c| c.same(f.mtime, f.size)) {
                            Some(c) => c.clone(),
                            None => CacheEntry::fresh(f.mtime, f.size, sniff(Path::new(&f.path))),
                        };
                        if let Some(info) = entry.sniff() {
                            found.push((f.path, info));
                            lock(&self.state).found = found.len() as u64;
                        }
                        new_cache.insert(key, entry);
                    }
                }
                if told.elapsed() >= TELL_EVERY {
                    told = Instant::now();
                    self.tell();
                }
            });
        }
        let mut items = group(&found, app);
        // (a cache that can't be written is simply not kept: the next search reads the files again)
        let _ = files::write_json(&self.folders.cache, &cache_value(&new_cache), None);
        self.step(Step::SearchRead);
        let mut st = lock(&self.state);
        if st.app_changes != changes {
            // (a file of the app changed while this ran: refresh_app's rows of the app's folders are newer)
            items.retain(|g| !g.in_app);
            items.extend(st.items.iter().filter(|g| g.in_app).cloned());
            sort(&mut items);
        }
        st.sniffed = Arc::new(new_cache.into_iter().collect());
        Library::publish(&mut st, items);
        st.finished = Some(self.clock.now().unix);
        st.error.clear();
    }

    /// The app's own folders (Targets, Measurements) searched again at once, in the caller's thread, after a file was
    /// added, removed or moved there (the tracer, Add…, a drop, a paste, Use, an average, Delete…, Move, Undo): the
    /// list has the change when Other measurements or Find… opens, before the next search of This PC (a measurement
    /// just traced was missing from Other measurements for up to a minute; a deleted one was still offered). A file
    /// the last search read and that hasn't changed isn't read again. A search running meanwhile keeps these rows.
    /// Two at once: the one that started last keeps its rows, also when it ends first (it saw every change made
    /// before either started). No lock is held while the folders are read, so no caller waits for another. A problem
    /// never fails the change that called it: the list then waits for the next search.
    pub fn refresh_app(&self) {
        if let Err(fault) = catch_unwind(AssertUnwindSafe(|| self.refresh_folders())) {
            log::say(&format!("This PC: the app's folders couldn't be searched again: {}", fault_words(&*fault)));
        }
    }

    fn refresh_folders(&self) {
        let (mine_no, mut known) = {
            let mut st = lock(&self.state);
            st.app_asked += 1;
            (st.app_asked, st.sniffed.clone())
        };
        if known.is_empty() {
            // (no search since the app started: the last one's saved lines)
            let saved = good_cache(&files::read_json(&self.folders.cache).unwrap_or(Value::Null));
            known = Arc::new(saved.into_iter().collect());
        }
        let app = &self.folders.app;
        let mut found: Vec<(String, Sniff)> = Vec::new();
        let mut fresh: IndexMap<String, CacheEntry> = IndexMap::new();
        for root in [&app.targets, &app.measurements] {
            walk(&root.to_string_lossy(), &self.folders.skip, &mut |w| {
                let Walked::File(f) = w else { return };
                let key = words::normcase(&f.path);
                if fresh.contains_key(&key) {
                    return;
                }
                let entry = match known.get(&key).filter(|c| c.same(f.mtime, f.size)) {
                    Some(c) => c.clone(),
                    None => CacheEntry::fresh(f.mtime, f.size, sniff(Path::new(&f.path))),
                };
                if let Some(info) = entry.sniff() {
                    found.push((f.path, info));
                }
                fresh.insert(key, entry);
            });
        }
        let mine = group(&found, app);
        self.step(Step::RefreshRead);
        {
            let mut st = lock(&self.state);
            Arc::make_mut(&mut st.sniffed).extend(fresh);
            if mine_no < st.app_shown {
                // (one that started later kept its rows already: these are older)
                return;
            }
            st.app_shown = mine_no;
            let mut items: Vec<Group> = st.items.iter().filter(|g| !g.in_app).cloned().collect();
            items.extend(mine);
            sort(&mut items);
            Library::publish(&mut st, items);
            st.app_changes += 1;
        }
        self.tell();
    }
}
