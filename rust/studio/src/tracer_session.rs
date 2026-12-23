//! The tracer's session (ui\trace_window.py's TraceWindow without its controls): the picture and its tracer, the
//! website entry a picture came from, the loads and reads that run off the window's thread, the status line, and
//! what each step says. The page shows it (tracer_state.rs) and nothing more: its window is destroyed at a close, and
//! opened again it comes back as it was (TR-007), so no part of the session lives in the page.
//!
//! - A load of more than `SYNC_PIXELS` pixels, a label read and an automatic read each run on a thread of their own
//!   with a token; a newer picture or Remove image changes the token, and the late answer is dropped (TR-303, 1212).
//!   `wait` holds a page's question until one of them ends.
//! - The app tells each close of the window at once (`closed`): a picture that comes after it is the user's own, also
//!   one pasted on Make an EQ before the window opens again. A close while a picture loads counts as a close after it
//!   came (TR-108, 309).
//! - R26a's wait for a picture from a website uses `load_website` and `held`; Make an EQ's paste and drop use
//!   `load` with the entry kept (`Entry::Kept`).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use base::pyjson::{Dict, Value};
use base::text_reader::{ReadError, TextReader, Word};
use base::words;
use library::expanduser;
use tracer::auto::digits::DrawnNumbers;
use tracer::auto::read::{self as auto_read, AutoRead};
use tracer::auto::{Want, read_with};
use tracer::picture::{self, MAX_PIXELS, SYNC_PIXELS};
use tracer::save::Shows;
use tracer::{CANT_READ, Calib, LabelsRead, Mark, Refusal, Rgb, Setting, Tracer, ValueBox};

use crate::eq::{Studio, fault_words, lock};

/// The status line while a large picture loads.
pub const LOADING: &str = "Opening image…";
/// The website's picture that the tracer has already, again (TR-308).
pub const HAS_PICTURE: &str = "Image loaded";
/// Ctrl+V with no picture on the clipboard (TR-206).
pub const NO_CLIPBOARD: &str = "No image on clipboard. Copy a graph image first.";
pub const REMOVED: &str = "Image removed";
/// The name of the Guide's sample graph (GH-S06).
pub const SAMPLE_NAME: &str = "Sample graph";
/// The Guide's sample graph as python-final's trace_window.sample_image drew it (rust\tools\
/// record_tracer_fixtures.py recorded it as the tracer's own fixture; tests\trace_window holds the two alike).
pub const SAMPLE: &[u8] = include_bytes!("tracer_sample.png");

/// The bytes read of a picture file at most: a file of 256 MB of pixels, Qt's limit, is never larger than twice that.
const MOST_BYTES: u64 = 512 << 20;

type Open = dyn Fn(&[u8]) -> Result<Rgb, Refusal> + Send + Sync;
type Load = dyn Fn(&Tracer, Arc<Rgb>, &str, bool) -> Tracer + Send + Sync;
type Read = dyn Fn(&Rgb, bool, &str, Want) -> AutoRead + Send + Sync;

/// The session's slow steps: the tracer's own in the app, a test's stand-ins.
pub struct Steps {
    /// A picture file's bytes to pixels, scaled to 16 MP.
    pub open: Box<Open>,
    /// The axes found and the default values fitted, for a tracer with these values.
    pub load: Box<Load>,
    /// The automatic read of a website's picture.
    pub read: Box<Read>,
    /// The axis labels' text reader.
    pub reader: Arc<dyn TextReader>,
}

impl Steps {
    pub fn app(reader: Arc<dyn TextReader>, fonts: Option<PathBuf>) -> Steps {
        let drawn = DrawnNumbers::new(fonts);
        let labels = reader.clone();
        Steps {
            open: Box::new(|bytes| picture::read(bytes, MAX_PIXELS).map(|p| p.rgb)),
            load: Box::new(|base, rgb, name, jpeg| base.prepared(rgb, name, jpeg)),
            read: Box::new(move |rgb, jpeg, name, want| {
                read_with(rgb, &Labels(&*labels), jpeg, name, want, Some(&drawn))
            }),
            reader,
        }
    }
}

/// The text reader as the tracer takes one (its trait is on every sized TextReader).
struct Labels<'a>(&'a dyn TextReader);

impl TextReader for Labels<'_> {
    fn words(&self, rgb: &[u8], width: u32, height: u32) -> Result<Vec<Word>, ReadError> {
        self.0.words(rgb, width, height)
    }
}

/// Where a picture comes from: a file's or the clipboard's bytes, or pixels read already (the wait's).
pub enum Source {
    Bytes(Vec<u8>),
    Pixels(Rgb),
}

/// The website entry of a picture that comes.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// A picture of the user's.
    None,
    /// The entry of the picture before, kept for a better picture of the same graph (TR-207).
    Kept(Dict),
    /// The entry just chosen in Find….
    New(Dict),
    /// The Guide's sample graph, which closes with the Guide.
    Sample,
}

impl Entry {
    fn dict(self) -> Option<Dict> {
        match self {
            Entry::None | Entry::Sample => None,
            Entry::Kept(e) | Entry::New(e) => Some(e),
        }
    }
}

/// A curve as a file has it: its points, and the axes that made them Hz and dB (other axis values make another curve).
pub struct Written {
    pub ys: Vec<f64>,
    pub axes: Option<Calib>,
}

/// What a picture that can't be read says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The box "Can't read this image file. …".
    Say,
    /// The status line's "No image on clipboard. …".
    Clipboard,
}

/// The tracer's tools (2 Trace, Trace manually).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Trace,
    Draw,
    Erase,
    Pan,
}

impl Tool {
    pub fn key(self) -> &'static str {
        match self {
            Tool::Trace => "trace",
            Tool::Draw => "draw",
            Tool::Erase => "erase",
            Tool::Pan => "pan",
        }
    }

    pub fn of(key: &str) -> Option<Tool> {
        [Tool::Trace, Tool::Draw, Tool::Erase, Tool::Pan].into_iter().find(|t| t.key() == key)
    }
}

/// The work in the tracer that a new Use in Find… would replace (TR-1006), with the words the asking window says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Curve,
    Curves,
    Image,
}

impl Held {
    pub fn words(self) -> &'static str {
        match self {
            Held::Curve => {
                "The tracer has a curve you haven't added. Add it or click Remove image in the tracer, then select this \
                 entry again."
            }
            Held::Curves => {
                "The tracer has curves you haven't added. Add them or click Remove image in the tracer, then select \
                 this entry again."
            }
            Held::Image => {
                "The tracer has an edited image. Click Remove image in the tracer, then select this entry again."
            }
        }
    }
}

/// One end of the range to save as users_work compares it: a number, or a text that isn't one as it is.
type RangeEnd = Result<f64, String>;

fn range_end(text: &str) -> RangeEnd {
    eqset::py::float_of(&words::strip(text).replace(',', ".")).ok_or_else(|| text.to_owned())
}

/// 3 Save's values before the user's first change of each (users_work: a value typed back is no change).
#[derive(Clone, Debug, Default, PartialEq)]
struct Edited {
    name: Option<String>,
    ppo: Option<i64>,
    range: Option<(RangeEnd, RangeEnd)>,
    shows: Option<(Shows, String)>,
}

/// The tracer's values and settings as the Guide found them (trace_keep).
struct Kept {
    tracer: Tracer,
    tab: usize,
    /// "The graph shows": the sample graph opens as a measurement (select_shows).
    shows: Shows,
    /// The closes of the window (Session's `closes`) then: more now, and the Guide went with its window.
    closes: u64,
}

/// A picture ready to go into the window: its mark, and its tracer (or why its axes stopped the reader).
struct Ready {
    mark: Mark,
    tracer: Result<Tracer, String>,
}

/// An automatic read's answer (or the fault that stopped it), with the entry it was for.
struct Answered {
    token: u64,
    read: Result<AutoRead, String>,
    entry: Dict,
}

pub(crate) struct Inner {
    pub t: Tracer,
    /// Each change of the session: a page drops an answer older than the one it shows.
    pub rev: u64,
    /// The number of the picture in sight (0: none); a new number is a picture to ask for (trace_picture).
    pub picture: u64,
    pictures: u64,
    /// Each change of a curve's points.
    pub traces: u64,
    load: u64,
    pub loading: bool,
    /// The pictures being read while another one loads: its answer waits until they are known to be pictures.
    opening: usize,
    graph: u64,
    pub reading_graph: bool,
    pub reading_labels: bool,
    late: Option<Answered>,
    entry: Option<Dict>,
    added: bool,
    /// Each curve as an add or Save .txt wrote it. (Copies, not a mark on the curve: a curve changed after it, and one
    /// that Undo brings back to it, tell themselves apart, and Add as target writes one curve only.)
    written: Vec<Written>,
    read_ok: Option<bool>,
    read_target: bool,
    auto_note: String,
    auto_line: bool,
    mark: Option<Mark>,
    /// The closes of the window (Session's `closes`) when the picture was asked for: more now, and it was closed since.
    closes: u64,
    renamed: bool,
    edited: Edited,
    sample: bool,
    kept: Option<Kept>,
    pub status: String,
    said: String,
    /// The status line says that a value box just left moved to its limit ("Adjusted to …").
    adjusted: bool,
    status_kept: String,
    pub tab: usize,
    pub tool: Tool,
    pub shows: Shows,
    /// "Target of the graph": the file's name (None: none chosen).
    pub comp: Option<String>,
    /// The app's targets, A to Z by the names shown.
    pub targets: Vec<String>,
    /// "Added …" or "Saved …", kept until something is needed or changes.
    saved: Option<String>,
    /// Message boxes titled "Trace" that no answer has taken to the page yet.
    boxes: Vec<String>,
    /// Your user folder.
    pub home: String,
    /// The app's log.
    pub log: String,
}

impl Inner {
    fn new() -> Inner {
        Inner {
            t: Tracer::new(),
            rev: 1,
            picture: 0,
            pictures: 0,
            traces: 1,
            load: 0,
            loading: false,
            opening: 0,
            graph: 0,
            reading_graph: false,
            reading_labels: false,
            late: None,
            entry: None,
            added: false,
            written: Vec::new(),
            read_ok: None,
            read_target: false,
            auto_note: String::new(),
            auto_line: false,
            mark: None,
            closes: 0,
            renamed: false,
            edited: Edited::default(),
            sample: false,
            kept: None,
            status: String::new(),
            said: String::new(),
            adjusted: false,
            status_kept: String::new(),
            tab: 0,
            tool: Tool::Trace,
            shows: Shows::Measurement,
            comp: None,
            targets: Vec::new(),
            saved: None,
            boxes: Vec::new(),
            home: String::new(),
            log: String::new(),
        }
    }

    /// The picture, the side and Guide take no input: a picture loads or the automatic read runs.
    pub fn busy(&self) -> bool {
        self.loading || self.reading_graph
    }

    // ------------------------------------------------------------ the status line

    fn wait_words(&self) -> &'static str {
        if self.loading {
            LOADING
        } else if self.reading_graph {
            auto_read::READING
        } else {
            ""
        }
    }

    /// A message about a step that ended; the words of a wait that goes on follow it (TR-802).
    fn say(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let wait = self.wait_words();
        let join = if wait.is_empty() {
            ""
        } else if text.ends_with('.') {
            " "
        } else {
            " · "
        };
        self.said = format!("{text}{join}{wait}");
        self.status = self.said.clone();
        self.adjusted = false;
    }

    /// A step's message goes from the status line: behind a message box or a question (TR-803), or at the user's next
    /// step (`next_step`). Words that tell what to do, as a failed read's, stay.
    fn drop_said(&mut self) {
        if self.status == self.said {
            self.status = self.wait_words().to_owned();
        }
    }

    /// A step with no words of its own: those of the step before went with what they said ("Curve cleared" stayed after
    /// Undo). Only "Adjusted to …" stays for one step more: the click that leaves the value box is that step itself.
    fn next_step(&mut self) {
        if !std::mem::take(&mut self.adjusted) {
            self.drop_said();
        }
    }

    /// Another tab shows.
    pub fn show_tab(&mut self, tab: usize) {
        if tab != self.tab {
            self.next_step();
            self.tab = tab;
        }
    }

    fn say_in_box(&mut self, text: String) {
        self.drop_said();
        self.boxes.push(text);
    }

    fn cant_read(&mut self, how: Unread) {
        match how {
            Unread::Say => self.say_in_box(CANT_READ.to_owned()),
            Unread::Clipboard => self.say(NO_CLIPBOARD),
        }
    }

    pub fn take_boxes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.boxes)
    }

    /// The words of before a load that is dropped; a step's message doesn't come back (TR-311, 804).
    fn status_after_load(&mut self) {
        self.status =
            if self.reading_graph { auto_read::READING.to_owned() } else { std::mem::take(&mut self.status_kept) };
    }

    // ------------------------------------------------------------ the user's work

    fn shows_value(&self) -> (Shows, String) {
        let comp = if self.shows.from_target() { self.comp.clone().unwrap_or_default() } else { String::new() };
        (self.shows, comp)
    }

    fn range_value(&self) -> (RangeEnd, RangeEnd) {
        (range_end(&self.t.v.fmin), range_end(&self.t.v.fmax))
    }

    /// The user changed the picture's curves, axes or 3 Save's values since it came (users_work).
    pub fn users_work(&self) -> bool {
        let (t, e) = (&self.t, &self.edited);
        !t.undo_stack.is_empty()
            || !t.redo_stack.is_empty()
            || self.renamed
            || t.typed.d
            || t.typed.f
            || t.moved.d
            || t.moved.f
            || e.name.as_ref().is_some_and(|n| *n != t.v.name)
            || e.ppo.is_some_and(|p| p != t.v.ppo)
            || e.range.as_ref().is_some_and(|r| *r != self.range_value())
            || e.shows.as_ref().is_some_and(|s| *s != self.shows_value())
    }

    /// The curves with points that the user traced or changed and didn't add (unadded_curves): the automatic read's
    /// own, unchanged, don't count, nor do the Guide's on its sample graph.
    fn unadded_curves(&self) -> usize {
        if self.added || self.not_users_curves() {
            return 0;
        }
        self.t.curves.iter().filter(|c| c.has_data()).count()
    }

    /// The website's picture that the tracer has already, not added yet: the same one again changes nothing (TR-308).
    fn has_websites(&self, mark: Mark) -> bool {
        self.entry.is_some()
            && self.t.has_image()
            && self.mark == Some(mark)
            && !self.added
            && (self.read_ok.is_some() || self.reading_graph)
    }

    /// The curves are the Guide's on its sample graph, or the automatic read's with nothing changed.
    fn not_users_curves(&self) -> bool {
        self.sample || (self.entry.is_some() && self.read_ok.is_some() && !self.users_work())
    }

    /// The curves of the user's that another picture would lose: with points, or an axis scale, that no add and no
    /// Save .txt wrote. (Not `unadded_curves`, Find…'s: there one add of any curve is enough, and a saved file counts
    /// as nothing.)
    fn unsaved_curves(&self) -> usize {
        if self.not_users_curves() {
            return 0;
        }
        let axes = self.t.calib();
        let written = |ys: &[f64]| {
            self.written.iter().any(|w| {
                w.axes == axes
                    && w.ys.len() == ys.len()
                    && w.ys.iter().zip(ys).all(|(a, b)| a == b || a.is_nan() && b.is_nan())
            })
        };
        self.t.curves.iter().filter(|c| c.has_data() && !c.target && !written(&c.ys)).count()
    }

    /// A picture with no curve that the user changed (changed_picture); a website's only after its read.
    fn changed_picture(&self) -> bool {
        self.t.has_image()
            && !self.t.curves.iter().any(|c| c.has_data())
            && !(self.entry.is_some() && self.read_ok.is_none())
            && self.users_work()
    }

    // ------------------------------------------------------------ after a change

    /// A curve whose name box you went to is the selected one; "Added …" stays, as nothing of the curves changed.
    pub fn select_curve(&mut self, i: usize) {
        self.t.select_curve(i);
        self.traces += 1;
    }

    /// After a trace or an edit: the notes and the picture follow the curves.
    fn changed(&mut self) {
        self.saved = None;
        self.traces += 1;
    }

    fn picture_number(&mut self) {
        self.pictures += 1;
        self.picture = self.pictures;
    }

    /// The app's own choice in "The graph shows" when it knows the type of the picture (select_shows): a target line
    /// for an entry from Find a target or a read of a target line alone, a measurement for any other picture from a
    /// website, with no "Target of the graph". The user's own picture keeps the choice, but not a target line.
    fn select_shows(&mut self) {
        let wanted = self.entry.as_ref().and_then(|e| e.get("as")).and_then(Value::as_str);
        let as_target = wanted == Some("target") || (self.read_target && wanted != Some("measurement"));
        if self.entry.is_some() {
            self.comp = None;
        }
        self.shows = match (as_target, self.entry.is_some(), self.shows) {
            (true, _, _) => Shows::Target,
            (false, true, _) | (false, false, Shows::Target) => Shows::Measurement,
            (false, false, Shows::TargetDifference) => Shows::Difference,
            (false, false, mine) => mine,
        };
    }

    /// 3 Save's note: what is needed first, else what was added or saved last, else what happened to the website's
    /// target line, else the automatic read's words. ("Added …" goes for good once something is needed.)
    pub fn save_note(&mut self) -> String {
        if let Some(need) = self.t.save_need() {
            self.saved = None;
            return need;
        }
        if let Some(saved) = &self.saved {
            return saved.clone();
        }
        self.t
            .edited_line_words()
            .unwrap_or_else(|| auto_read::auto_words(&self.auto_note, self.shows.as_target(), self.auto_line))
    }

    // ------------------------------------------------------------ the entry

    /// A picture from a website is named "<entry name> (<tag>)" (TR-1203).
    fn entry_name(e: &Dict) -> String {
        let part = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or_default();
        if part("tag").is_empty() { part("name").to_owned() } else { format!("{} ({})", part("name"), part("tag")) }
    }

    /// The end of a traced file's first line that names the website and the entry's link.
    pub fn source_note(&self) -> String {
        let part = |k: &str| self.entry.as_ref().and_then(|e| e.get(k)).and_then(Value::as_str);
        tracer::save::source_note(part("site"), part("link"))
    }

    /// An add's source record, under `name` (None: the entry's own name): Rig change then knows the file's rig.
    pub fn source_record(&self, name: Option<&str>) -> Option<Value> {
        let e = self.entry.as_ref()?;
        e.get("site_url").and_then(Value::as_str).filter(|u| !u.is_empty())?;
        let mut record: Dict = e.iter().filter(|(k, _)| *k != "as").map(|(k, v)| (k.clone(), v.clone())).collect();
        if let Some(name) = name {
            record.insert("name".to_owned(), Value::from(name.to_owned()));
        }
        Some(Value::Dict(record))
    }
}

/// An entry's words on one line each, with no format character (picture_wait.one_line): a line end in a list's name
/// made data lines in a traced file, and a right-to-left override showed the name in reverse.
pub fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().filter(|&c| !words::is_format(c) && !('\u{2060}'..='\u{206F}').contains(&c)) {
        let space = words::is_space(c) || c.is_control();
        if !space {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    words::strip(&out).to_owned()
}

fn clean_entry(e: Dict) -> Dict {
    e.into_iter()
        .map(|(k, v)| match v {
            Value::Str(s) => (k, Value::Str(one_line(&s))),
            other => (k, other),
        })
        .collect()
}

fn cant_open(why: &str) -> String {
    format!("Couldn't open image ({why})")
}

/// A step run so that a fault of the code becomes its words; the fault itself goes to the log.
fn caught<T>(what: &str, step: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(step)).map_err(|fault| {
        let said = fault_words(&*fault);
        base::log::say(&format!("{what}: {said}"));
        said
    })
}

/// The tracer's one session, kept in the Studio (`Session::of`) while the app runs.
pub struct Session {
    inner: Mutex<Inner>,
    /// How often the window was closed. (Beside `inner`: the window's thread counts a close and never waits for a step.)
    closes: AtomicU64,
    moved: Condvar,
    steps: Steps,
    log: PathBuf,
}

impl Session {
    /// `log`: the app's log, which the message about a graph with no axes names; `home`: where Open image starts.
    pub fn new(steps: Steps, log: PathBuf, home: String) -> Session {
        let inner = Inner { home, log: log.display().to_string(), ..Inner::new() };
        Session { inner: Mutex::new(inner), closes: AtomicU64::new(0), moved: Condvar::new(), steps, log }
    }

    /// The Studio's session, made at the first ask with Windows' text reader (a test puts its own first).
    pub fn of(studio: &Studio) -> Arc<Session> {
        studio.part(|s| {
            let reader = Arc::new(winsys::ocr::windows_reader());
            let home = expanduser("~", &|n| s.places.var(n).map(str::to_owned));
            Session::new(Steps::app(reader, s.places.fonts.clone()), s.places.log.clone(), home)
        })
    }

    /// (A window closed while the Guide showed took the Guide with it, and its page may not have said so: the tracer is
    /// then put back first, whatever is asked.)
    pub(crate) fn lock(&self) -> MutexGuard<'_, Inner> {
        let mut s = lock(&self.inner);
        if s.kept.as_ref().is_some_and(|k| k.closes != self.closes()) {
            s.rev += 1;
            s.put_back();
        }
        s
    }

    /// A change of the session: `f` makes it, then a page that waits hears of it.
    pub(crate) fn change<T>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        self.change_after(|_| false, f)
    }

    /// The same, once `waits` no longer holds.
    fn change_after<T>(&self, waits: impl Fn(&Inner) -> bool, f: impl FnOnce(&mut Inner) -> T) -> T {
        let out = {
            let mut s = self.moved.wait_while(self.lock(), |s| waits(s)).unwrap_or_else(|e| e.into_inner());
            s.rev += 1;
            f(&mut s)
        };
        self.moved.notify_all();
        out
    }

    fn thread(self: &Arc<Self>, name: &str, work: impl FnOnce(&Arc<Session>) + Send + 'static) {
        let me = self.clone();
        let made = std::thread::Builder::new().name(name.to_owned()).spawn(move || work(&me));
        // (Windows gives a thread, or the whole app is out of memory)
        made.unwrap_or_else(|e| panic!("{name}: {e}"));
    }

    /// Until the session changes from `rev`, or `limit` passed: true when it changed.
    pub fn wait(&self, rev: u64, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        let mut s = self.lock();
        while s.rev == rev {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            s = self.moved.wait_timeout(s, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        true
    }

    /// Until no picture loads and no read runs, or `limit` passed: true when all is still.
    pub fn settled(&self, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        loop {
            let rev = {
                let s = self.lock();
                if !s.busy() && !s.reading_labels {
                    return true;
                }
                s.rev
            };
            if !self.wait(rev, end.saturating_duration_since(Instant::now())) {
                return false;
            }
        }
    }

    // ------------------------------------------------------------ what other parts ask (R26a's wait, Make an EQ)

    /// The work in the tracer that a new Use would replace: Find… says its words and starts nothing (TR-1006, 1007).
    pub fn held(&self) -> Option<Held> {
        let s = self.lock();
        match s.unadded_curves() {
            0 => s.changed_picture().then_some(Held::Image),
            1 => Some(Held::Curve),
            _ => Some(Held::Curves),
        }
    }

    /// A website's picture with the entry it was asked for (db_entry's, with "as" from Find…): its automatic read
    /// starts once it is loaded. The caller then opens the tracer's window.
    pub fn load_website(self: &Arc<Self>, rgb: Rgb, jpeg: bool, entry: Dict) {
        self.load(Source::Pixels(rgb), "", jpeg, Entry::New(entry), Unread::Say);
    }

    /// Ctrl+V with no picture on the clipboard.
    pub fn nothing_pasted(&self) {
        self.change(|s| s.say(NO_CLIPBOARD));
    }

    /// The name of the website entry the picture has, with its tag (None: a picture of the user's).
    pub fn entry_name(&self) -> Option<String> {
        self.lock().entry.as_ref().map(Inner::entry_name)
    }

    /// The entry that a picture pasted or dropped now keeps (kept_entry): the automatic read of the picture before wasn't
    /// OK, nothing was added from it, and the window wasn't closed since.
    pub fn kept_entry(&self) -> Entry {
        let s = self.lock();
        match &s.entry {
            Some(e) if !s.added && s.read_ok == Some(false) && s.closes == self.closes() => Entry::Kept(e.clone()),
            _ => Entry::None,
        }
    }

    fn closes(&self) -> u64 {
        self.closes.load(Ordering::SeqCst)
    }

    // ------------------------------------------------------------ a load

    /// Whether a picture of the user's would take the place of curves that no add and no Save .txt wrote: the page then
    /// asks first. (Not while another picture loads, which takes their place already, nor for what replaces nothing:
    /// bytes of no picture, and the website's picture again.)
    fn would_lose_curves(&self, bytes: &[u8]) -> bool {
        let (lose, website) = {
            let s = self.lock();
            (!s.loading && s.unsaved_curves() > 0, s.entry.is_some())
        };
        if !lose || picture::header(bytes).is_none() {
            return false;
        }
        if website && let Ok(Ok(rgb)) = self.opened_picture(Source::Bytes(bytes.to_vec())) {
            let mark = rgb.mark();
            return !self.lock().has_websites(mark);
        }
        true
    }

    /// A picture file by its path, as Open image and a drop give it. True: nothing is loaded, the page asks "Replace
    /// this image and its traced curves?" first and sends the step again with its answer (`yes`).
    pub fn load_file(self: &Arc<Self>, path: &str, entry: Entry, yes: bool) -> bool {
        let closes = self.closes();
        let read = || -> std::io::Result<Vec<u8>> {
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(path)?.take(MOST_BYTES + 1).read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        // (a file longer than any picture the tracer opens is refused by the reader too: its pixels are past the limit)
        match read() {
            Ok(bytes) if bytes.len() as u64 <= MOST_BYTES => {
                if !yes && self.would_lose_curves(&bytes) {
                    self.change(Inner::drop_said);
                    return true;
                }
                let (name, jpeg) = picture::name_and_jpeg(path);
                self.load_asked(Source::Bytes(bytes), &name, jpeg, entry, Unread::Say, closes);
            }
            _ => self.change(|s| s.say_in_box(CANT_READ.to_owned())),
        }
        false
    }

    /// The clipboard's picture data; true as in `load_file`.
    pub fn load_pasted(self: &Arc<Self>, bytes: Vec<u8>, entry: Entry, yes: bool) -> bool {
        let ask = !yes && self.would_lose_curves(&bytes);
        if ask {
            self.change(Inner::drop_said);
        } else {
            self.load(Source::Bytes(bytes), tracer::core_axes::NO_NAME, false, entry, Unread::Clipboard);
        }
        ask
    }

    /// A picture into the tracer (load_image). One of `SYNC_PIXELS` pixels or fewer is there when this returns; a
    /// larger one loads on a thread, and the picture before stays in sight until it comes.
    pub fn load(self: &Arc<Self>, source: Source, name: &str, jpeg: bool, entry: Entry, unread: Unread) {
        self.load_asked(source, name, jpeg, entry, unread, self.closes());
    }

    /// `closes`: the window's closes when the picture was asked for.
    fn load_asked(self: &Arc<Self>, source: Source, name: &str, jpeg: bool, entry: Entry, unread: Unread, closes: u64) {
        let pixels = match &source {
            Source::Bytes(b) => picture::header(b).map_or(0, |h| u64::from(h.width) * u64::from(h.height)),
            Source::Pixels(p) => (p.width * p.height) as u64,
        };
        let entry = match entry {
            Entry::New(e) => Entry::New(clean_entry(e)),
            other => other,
        };
        let shown = match &entry {
            Entry::None | Entry::Sample => name.to_owned(),
            Entry::Kept(e) | Entry::New(e) => Inner::entry_name(e),
        };
        let large = pixels > SYNC_PIXELS as u64;
        let during = {
            let mut s = self.lock();
            s.opening += usize::from(s.loading);
            s.loading
        };
        if large && !during {
            let (token, base) = self.change(|s| s.begin_wait());
            return self.thread("tracer load", move |me| match me.opened_picture(source) {
                Ok(Ok(rgb)) => {
                    let ready = me.ready(rgb, &base, &shown, jpeg);
                    me.loaded(token, ready, entry, closes);
                }
                Ok(Err(_)) => me.unread(token, unread),
                Err(fault) => me.loaded(token, Err(fault), entry, closes),
            });
        }
        // (read before it takes the place of a picture that loads: a file that turns out to be none stops nothing)
        let opened = self.opened_picture(source);
        let begun = self.change(|s| {
            s.opening -= usize::from(during);
            match &opened {
                Ok(Ok(_)) if large => return Some(s.begin_wait()),
                Ok(Ok(_)) => return Some(s.begin_load()),
                Ok(Err(_)) => s.cant_read(unread),
                Err(fault) => s.say_in_box(cant_open(fault)),
            }
            None
        });
        let (Ok(Ok(rgb)), Some((token, base))) = (opened, begun) else { return };
        let finish = move |me: &Arc<Self>| {
            let ready = me.ready(rgb, &base, &shown, jpeg);
            me.loaded(token, ready, entry, closes);
        };
        if large { self.thread("tracer load", finish) } else { finish(self) }
    }

    fn opened_picture(&self, source: Source) -> Result<Result<Rgb, Refusal>, String> {
        match source {
            Source::Pixels(rgb) => Ok(Ok(rgb)),
            Source::Bytes(b) => caught("The tracer's picture", || (self.steps.open)(&b)),
        }
    }

    /// The slow part of a load (trace_window.prepared): the same-picture mark, the axes and the default values.
    fn ready(&self, rgb: Rgb, base: &Tracer, name: &str, jpeg: bool) -> Result<Ready, String> {
        let mark = caught("The tracer's picture", || rgb.mark())?;
        let tracer = caught("The tracer's axes", || (self.steps.load)(base, Arc::new(rgb), name, jpeg));
        Ok(Ready { mark, tracer })
    }

    /// A load on a thread ends with a picture that can't be read: said, and nothing else changes.
    fn unread(self: &Arc<Self>, token: u64, how: Unread) {
        self.change(|s| {
            if token != s.load {
                return;
            }
            s.loading = false;
            s.status_after_load();
            s.cant_read(how);
            self.take_late(s);
        });
    }

    /// A load's answer into the window, unless a newer picture or Remove image came after it; then an automatic read
    /// that ended meanwhile, if its picture stays (TR-310).
    fn loaded(self: &Arc<Self>, token: u64, ready: Result<Ready, String>, entry: Entry, closes: u64) {
        self.change_after(
            |s| s.opening > 0 && token == s.load,
            |s| {
                if token != s.load {
                    return;
                }
                s.loading = false;
                match ready {
                    Err(e) => {
                        s.status.clear();
                        s.say_in_box(cant_open(&e));
                    }
                    Ok(ready) => self.take_picture(s, ready, entry, closes),
                }
                self.take_late(s);
            },
        );
    }

    fn take_picture(self: &Arc<Self>, s: &mut Inner, ready: Ready, entry: Entry, closes: u64) {
        if !matches!(entry, Entry::New(_)) && s.has_websites(ready.mark) {
            return s.say(HAS_PICTURE);
        }
        s.mark = Some(ready.mark);
        s.sample = entry == Entry::Sample;
        s.entry = entry.dict();
        s.read_target = false;
        s.select_shows();
        s.added = false;
        s.written.clear();
        s.read_ok = None;
        (s.auto_note, s.auto_line) = (String::new(), false);
        s.closes = closes;
        s.renamed = false;
        s.edited = Edited::default();
        // (an automatic read of the picture before is dropped)
        s.graph += 1;
        s.reading_graph = false;
        s.reading_labels = false;
        s.status.clear();
        match ready.tracer {
            Ok(t) => s.t.take(t),
            Err(e) => {
                s.t.unload();
                s.picture = 0;
                s.changed();
                let log = self.log.display();
                return s.say_in_box(format!(
                    "Couldn't detect graph axes ({e}). Send the image and {log} to report this issue."
                ));
            }
        }
        s.picture_number();
        s.tab = 0;
        s.changed();
        if s.entry.is_none() { self.start_labels(s) } else { self.start_read(s) }
    }

    /// The Guide's sample graph, as a picture of the user's with no wait (GH-S06), after `keep`. Only into a tracer
    /// with no picture: one of the user's that came meanwhile, or still loads, stays.
    pub fn load_sample(self: &Arc<Self>) {
        let free = |s: &Inner| s.kept.is_some() && !s.t.has_image() && !s.busy();
        let base = {
            let s = self.lock();
            if !free(&s) {
                return;
            }
            s.values()
        };
        let Ok(Ok(rgb)) = self.opened_picture(Source::Bytes(SAMPLE.to_vec())) else { return };
        let Ok(ready) = self.ready(rgb, &base, SAMPLE_NAME, false) else { return };
        self.change(|s| {
            if free(s) {
                self.take_picture(s, ready, Entry::Sample, self.closes());
            }
        });
    }

    /// The sample graph's two curves traced for the Guide's steps, once; no other picture is ever traced by it.
    pub fn trace_sample(&self) {
        self.change(|s| {
            if s.sample && !s.busy() && !s.t.curves.iter().any(|c| c.has_data()) {
                s.t.auto_trace();
                s.t.auto_trace();
                s.changed();
            }
        });
    }

    // ------------------------------------------------------------ the axis labels

    /// The axis labels read on a thread; the values are filled in after (read_labels).
    fn start_labels(self: &Arc<Self>, s: &mut Inner) {
        let Some(job) = s.t.start_label_read() else { return };
        s.t.axis_note = job.reading_note.clone();
        s.reading_labels = true;
        self.thread("tracer labels", move |me| {
            let wanted = || me.lock().t.label_token == job.token;
            let read = caught("The axis labels", || job.read(&Labels(&*me.steps.reader), &wanted));
            me.labels_read(job.token, &job.before, read);
        });
    }

    fn labels_read(&self, token: u64, before: &str, read: Result<Result<LabelsRead, ReadError>, String>) {
        self.change(|s| {
            if token != s.t.label_token {
                return;
            }
            s.reading_labels = false;
            match read {
                Ok(Ok(found)) => s.t.use_labels(&found, before),
                Ok(Err(ReadError::Unavailable(why) | ReadError::Failed(why))) | Err(why) => {
                    s.t.labels_unread(token, before, &why)
                }
            };
        });
    }

    // ------------------------------------------------------------ the automatic read

    /// The automatic read of the website's picture on a thread (read_graph); its checks say which tab shows.
    fn start_read(self: &Arc<Self>, s: &mut Inner) {
        let (Some(rgb), Some(entry)) = (s.t.px.clone(), s.entry.clone()) else { return };
        let (jpeg, name) = (s.t.ta.jpeg, Inner::entry_name(&entry));
        s.graph += 1;
        let token = s.graph;
        // (a label read still running is dropped)
        s.t.label_token += 1;
        s.reading_labels = false;
        s.reading_graph = true;
        s.status = auto_read::READING.to_owned();
        self.thread("tracer read", move |me| {
            let want = Want::of_kind(entry.get("kind").and_then(Value::as_str));
            let read = caught("The automatic read", || (me.steps.read)(&rgb, jpeg, &name, want));
            me.change(|s| {
                if token == s.graph {
                    s.late = Some(Answered { token, read, entry });
                    me.take_late(s);
                }
            });
        });
    }

    /// An automatic read's answer into the window; while a picture loads it waits for the load's end.
    fn take_late(self: &Arc<Self>, s: &mut Inner) {
        if s.loading {
            return;
        }
        let Some(a) = s.late.take().filter(|a| a.token == s.graph) else { return };
        s.reading_graph = false;
        match a.read {
            Ok(r) => self.take_read(s, r, &a.entry),
            Err(_) => {
                s.read_ok = Some(false);
                s.tab = 0;
                s.status = auto_read::read_error();
                self.start_labels(s);
            }
        }
    }

    fn take_read(self: &Arc<Self>, s: &mut Inner, r: AutoRead, entry: &Dict) {
        let part = |k: &str| entry.get(k).and_then(Value::as_str).unwrap_or_default();
        s.read_ok = Some(r.ok);
        s.read_target = r.target_only && r.ok;
        s.select_shows();
        if r.ok {
            s.auto_note = r.auto_note(part("name"), part("site"));
            s.auto_line = r.target.is_some();
        }
        s.tab = r.tab();
        s.status = r.status();
        let (note, labels) = (r.axes_note(), r.read_labels_after());
        s.t.take(r.into_tracer());
        if let Some(note) = note {
            (s.t.axis_note, s.t.detect_note) = (note.clone(), note);
        }
        // (the tracer has the part of the picture with the graph: the page asks for it)
        s.picture_number();
        s.changed();
        if labels {
            self.start_labels(s);
        }
    }

    /// The automatic read once more (trace_auto_read): only for a website's picture that nothing else works on.
    pub fn read_again(self: &Arc<Self>) {
        self.change(|s| {
            if !s.busy() {
                self.start_read(s);
            }
        });
    }

    // ------------------------------------------------------------ the window

    /// The tracer's window closed (closeEvent): the picture stays, with its entry for an add.
    pub fn closed(&self) {
        self.closes.fetch_add(1, Ordering::SeqCst);
    }

    /// A page of the tracer's window opened: a read that waited behind a question the window closed with goes in, and
    /// what a Guide of the page before kept comes back (a page made again has no Guide).
    pub fn opened(self: &Arc<Self>) {
        self.change(|s| {
            s.put_back();
            self.take_late(s);
        });
    }

    /// The picture's pixels for the page, 4 bytes each (red, green, blue, 255), rows from the top; None when another
    /// picture took its place meanwhile (the page's next state has its number).
    pub fn picture(&self, number: u64) -> Option<Vec<u8>> {
        let px = {
            let s = self.lock();
            if number == 0 || number != s.picture {
                return None;
            }
            s.t.px.clone()?
        };
        let mut out = vec![255u8; px.width * px.height * 4];
        for (to, from) in out.as_chunks_mut::<4>().0.iter_mut().zip(px.data.as_chunks::<3>().0) {
            to[..3].copy_from_slice(from);
        }
        Some(out)
    }

    /// The app's targets for "Target of the graph" (fill_comp, follow_targets): the same ones change nothing; a chosen
    /// one that is gone is no longer chosen.
    pub fn follow_targets(&self, mut targets: Vec<String>) {
        targets.sort_by(|a, b| {
            let key = |n: &str| words::NaturalKey::new(base::ntpath::splitext(n).0);
            key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
        });
        if self.lock().targets == targets {
            return;
        }
        self.change(|s| {
            s.targets = targets;
            if s.comp.as_ref().is_some_and(|c| !s.targets.contains(c)) {
                s.comp = None;
            }
        });
    }

    // ------------------------------------------------------------ the steps of the side and the picture

    /// A step of the user's on the picture or its settings; while a picture loads or the automatic read runs it does
    /// nothing (TR-301, 312).
    pub(crate) fn step(&self, f: impl FnOnce(&mut Inner)) {
        self.change(|s| {
            if !s.busy() {
                f(s);
            }
        });
    }

    /// Find axes again (TR-513): the lines on the grid again, then the labels read.
    pub fn detect(self: &Arc<Self>) {
        self.step(|s| {
            if !s.t.has_image() {
                return;
            }
            if let Err(e) = caught("The tracer's axes", || s.t.detect()) {
                return s.say_in_box(format!("Couldn't detect axes ({e})"));
            }
            s.t.typed = Default::default();
            s.t.fit_settings();
            self.start_labels(s);
        });
    }

    /// Read labels (TR-514).
    pub fn read_labels(self: &Arc<Self>) {
        self.step(|s| {
            s.t.typed = Default::default();
            self.start_labels(s);
        });
    }

    /// Remove image. The first ask (`answer` None) drops a picture that loads (the question is about the picture in
    /// sight); true: the page asks "Remove this image and its traced curves?" and sends the answer.
    pub fn remove_image(self: &Arc<Self>, answer: Option<bool>) -> bool {
        self.change(|s| {
            if s.loading {
                s.load += 1;
                s.loading = false;
                s.status_after_load();
            }
            if !s.t.has_image() {
                return false;
            }
            if answer == Some(false) {
                self.take_late(s);
                return false;
            }
            if answer.is_none() && s.t.curves.iter().any(|c| c.has_data()) {
                s.drop_said();
                return true;
            }
            s.remove();
            false
        })
    }

    // ------------------------------------------------------------ the Guide

    /// The tracer's values and settings, and its tab, kept for the end of the Guide (trace_keep).
    pub fn keep(&self) {
        self.change(|s| {
            s.kept = Some(Kept { tracer: s.values(), tab: s.tab, shows: s.shows, closes: self.closes() });
        });
    }

    /// The end of the Guide (trace_put_back).
    pub fn put_back(&self) {
        self.change(Inner::put_back);
    }
}

impl Inner {
    /// The sample graph goes, with the values of before it (a picture opened meanwhile stays), and the tab comes back.
    fn put_back(&mut self) {
        let Some(kept) = self.kept.take() else { return };
        if std::mem::take(&mut self.sample) {
            self.t.unload();
            (self.t.v, self.t.ta, self.shows) = (kept.tracer.v, kept.tracer.ta, kept.shows);
            self.graph += 1;
            (self.reading_graph, self.reading_labels) = (false, false);
            self.picture = 0;
            self.mark = None;
            self.changed();
            // (a picture that loads meanwhile says so on)
            self.status = self.wait_words().to_owned();
        }
        self.tab = kept.tab;
    }

    /// A tracer with this one's values and settings, and no picture.
    fn values(&self) -> Tracer {
        Tracer { v: self.t.v.clone(), ta: self.t.ta.clone(), ..Tracer::new() }
    }

    /// A load starts: the newest one wins. Its token, and a tracer with this one's values for the slow part.
    fn begin_load(&mut self) -> (u64, Tracer) {
        self.load += 1;
        if !self.loading {
            self.status_kept = if self.status == self.said { String::new() } else { self.status.clone() };
        }
        (self.load, self.values())
    }

    /// The same for a load on a thread: the status line says so until it ends.
    fn begin_wait(&mut self) -> (u64, Tracer) {
        let begun = self.begin_load();
        self.loading = true;
        self.status = LOADING.to_owned();
        begun
    }

    fn remove(&mut self) {
        self.entry = None;
        self.added = false;
        self.written.clear();
        self.read_ok = None;
        self.read_target = false;
        (self.auto_note, self.auto_line) = (String::new(), false);
        self.select_shows();
        self.mark = None;
        self.sample = false;
        self.renamed = false;
        self.edited = Edited::default();
        self.graph += 1;
        (self.reading_graph, self.reading_labels) = (false, false);
        self.late = None;
        self.t.remove_picture();
        self.picture = 0;
        self.changed();
        self.say(REMOVED);
    }

    // ------------------------------------------------------------ 1 Axes and 3 Save's values

    /// A value box typed in: the words of a value that isn't used, for the box's tooltip.
    pub fn typed(&mut self, key: ValueBox, text: &str) -> Option<String> {
        let before = self.range_value();
        match self.t.typed(key, text) {
            tracer::Typed::Bad(why) => Some(why),
            tracer::Typed::Used => {
                if matches!(key, ValueBox::Fmin | ValueBox::Fmax) {
                    self.edited.range.get_or_insert(before);
                }
                None
            }
        }
    }

    /// A value box left: a value past its limits goes to the limit, and the status line says so (TR-506).
    pub fn left(&mut self, key: ValueBox, text: &str) {
        let before = self.range_value();
        if let Some(adjusted) = self.t.left(key, text) {
            if matches!(key, ValueBox::Fmin | ValueBox::Fmax) {
                self.edited.range.get_or_insert(before);
            }
            self.say(&adjusted.said);
            self.adjusted = true;
        }
    }

    pub fn set_name(&mut self, name: &str) {
        self.edited.name.get_or_insert(self.t.v.name.clone());
        self.t.v.name = name.to_owned();
    }

    pub fn set_ppo(&mut self, ppo: i64) {
        self.edited.ppo.get_or_insert(self.t.v.ppo);
        self.t.v.ppo = ppo;
        self.t.mark_your_value(Setting::Ppo);
    }

    pub fn set_tol(&mut self, tol: i64) {
        self.t.v.tol = tol;
        self.t.mark_your_value(Setting::Tol);
    }

    pub fn set_dashed(&mut self, on: bool) {
        self.t.v.dashed = on;
        self.t.mark_your_value(Setting::Dashed);
    }

    /// The user's choice in "The graph shows" or "Target of the graph" (the same one again is no change).
    pub fn set_shows(&mut self, shows: Shows, comp: Option<String>) {
        let before = self.shows_value();
        (self.shows, self.comp) = (shows, comp);
        self.edited.shows.get_or_insert(before);
    }

    // ------------------------------------------------------------ 2 Trace

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.status.clear();
    }

    pub fn trace_at(&mut self, x: f64, y: f64) {
        let said = self.t.trace_at(x, y, None);
        self.say(&said);
        self.changed();
    }

    /// Draw: a piece through these points, which follow the last ones; `start`: a new drag, with its one Undo step.
    pub fn draw(&mut self, points: &[(f64, f64)], start: bool) {
        let Some(&first) = points.first() else { return };
        if self.t.curves.is_empty() {
            return;
        }
        if start {
            self.next_step();
            self.t.push_undo();
            self.t.draw_segment(first.0, first.1, first.0, first.1);
        }
        for w in points.windows(2) {
            self.t.draw_segment(w[0].0, w[0].1, w[1].0, w[1].1);
        }
        self.changed();
    }

    pub fn erase(&mut self, a: (f64, f64), b: (f64, f64)) {
        self.next_step();
        self.t.erase(a.0, a.1, b.0, b.1);
        self.changed();
    }

    pub fn auto_trace(&mut self) {
        let said = self.t.auto_trace();
        self.say(&said);
        self.changed();
    }

    pub fn add_curve(&mut self) {
        if self.t.has_image() {
            let said = self.t.add_curve();
            self.say(&said);
            self.changed();
        }
    }

    pub fn rename_curve(&mut self, i: usize, name: &str) {
        if self.t.rename_curve(i, name) {
            self.renamed = true;
        }
    }

    pub fn clear_curve(&mut self) {
        let said = self.t.clear();
        self.say(&said);
        self.changed();
    }

    /// A curve step with no words of its own (remove, select, Smooth, Undo, Redo).
    pub fn curve_step(&mut self, f: impl FnOnce(&mut Tracer)) {
        self.next_step();
        f(&mut self.t);
        self.changed();
    }

    // ------------------------------------------------------------ 3 Save

    /// `written`: the curves added.
    pub fn added(&mut self, note: String, written: Vec<Written>) {
        self.added = true;
        self.saved(note, written);
    }

    pub fn saved(&mut self, note: String, written: Vec<Written>) {
        self.written.extend(written);
        self.saved = Some(note);
    }

    /// A message box in answer to a step of the page (the add's, Save .txt…'s): the page shows it.
    pub fn boxed(&mut self, words: String) {
        self.say_in_box(words);
    }

    pub fn questioned(&mut self) {
        self.drop_said();
    }
}

#[cfg(test)]
mod tests {
    use base::text_reader::{ReadError, TextReader, Word};

    use super::*;

    struct NoReader;

    impl TextReader for NoReader {
        fn words(&self, _rgb: &[u8], _w: u32, _h: u32) -> Result<Vec<Word>, ReadError> {
            Err(ReadError::Unavailable("a stand-in".to_owned()))
        }
    }

    /// (Only a fault of the code stops the grid's search: here a picture with fewer pixels than its size says.)
    #[test]
    fn find_axes_again_that_fails_says_so_in_a_box() {
        let mut c = testkit::checks();
        let s = Arc::new(Session::new(Steps::app(Arc::new(NoReader), None), PathBuf::new(), String::new()));
        s.change(|s| {
            s.t.px = Some(Arc::new(Rgb::new(2, 2, vec![0; 12])));
            (s.t.width, s.t.height) = (40, 40);
            s.t.typed.d = true;
        });
        s.detect();
        let s = s.lock();
        c.check(
            "tracer: Find axes again that fails says “Couldn't detect axes” with its error in a box, and the typed \
             values stay (TR-513)",
            matches!(&s.boxes[..], [said] if said.starts_with("Couldn't detect axes (") && said.ends_with(')'))
                && s.t.typed.d
                && !s.busy(),
            &s.boxes,
        );
        c.done();
    }

    #[test]
    fn find_axes_again_lets_the_labels_write_over_typed_values() {
        let mut c = testkit::checks();
        let s = Arc::new(Session::new(Steps::app(Arc::new(NoReader), None), PathBuf::new(), String::new()));
        s.change(|s| {
            s.t.px = Some(Arc::new(Rgb::new(40, 40, vec![255; 4800])));
            (s.t.width, s.t.height) = (40, 40);
            (s.t.typed.d, s.t.typed.f) = (true, true);
        });
        s.detect();
        let s = s.lock();
        c.check(
            "tracer: after Find axes again, no value counts as typed by hand, so the labels read next fill all of them \
             in (TR-513)",
            s.boxes.is_empty() && !s.t.typed.d && !s.t.typed.f,
            &(&s.boxes, s.t.typed),
        );
        c.done();
    }
}
