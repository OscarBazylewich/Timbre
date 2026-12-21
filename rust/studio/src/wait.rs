//! The wait for a picture from a website (plan 2.8's wait_*; ui\picture_wait.py and eq_page_files.py's
//! trace_from_website): Find…'s Use, or a link of Other measurements, on an entry the app can't download opens it in
//! your browser, then the wait window "Image from the website" waits for the first new picture of its graph, which
//! goes to the tracer.
//!
//! While it waits (one wait at a time, 10 minutes at most):
//! - the clipboard (winsys's PictureWait): a new copy by any program, read 150 ms after it; a picture smaller than
//!   300 x 200 or text doesn't count; a copied picture file of this PC counts too;
//! - the Downloads folder (a website's Screenshot button saves there): one look each second, read only (`Look`: a file
//!   counts once two looks in a row give the same time and size, a JPEG once it has its end mark or after 5 looks, a
//!   file another program holds isn't a try, small or unreadable files are old after 5 tries, links aren't followed,
//!   errors say nothing). A test copy looks at no folder unless AUTOEQSTUDIO_DOWNLOADS names one;
//! - Paste the image (wait_paste): the clipboard's picture now, old or new, any size.
//!
//! Nothing waits for a look at the folder or a read of the clipboard: one that doesn't return (a network drive that is
//! away) leaves the other watch, Cancel and the time limit as they are. (Paste the image reads the clipboard itself: a
//! copied file on such a drive keeps its answer waiting, and nothing else.)
//!
//! The first picture ends the wait (everything stops first, so a late copy does nothing): it is kept for the tracer
//! (`take_picture`, the tracer's trace_load), the `wait` event tells the wait window and the asking window, and the app
//! flashes the tracer's taskbar button with a tray message when it isn't the active app (`Captured`).

use std::collections::HashMap;
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant, UNIX_EPOCH};

use base::pyjson::Value;
use base::words;
use databases::EntryInfo;
use serde::{Deserialize, Serialize};
use store::Kind;
use tracer::picture::{self, Picture};
use ts_rs::TS;
use winsys::clipboard::{Found, IMAGE_SUFFIXES, JPEG_SUFFIXES, PictureWait, Reads, big_enough, clipboard_picture};
use winsys::programs::{Target, open};

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{Emitter, Studio, lock};
use crate::eq_windows::send;

/// Looks that try to read a new file that isn't (yet) a picture.
pub const READ_TRIES: u32 = 5;
/// The characters of an entry's name or site in the wait's words: then "…" (the whole in a tooltip).
pub const NAME_MAX: usize = 80;
/// The most looks at the Downloads folder under way in the app, those of waits already over too: a folder that never
/// answers keeps its looks for good. A wait past them looks at the folder only once one of them returns. (1.7.17 let
/// them take every thread of the app's pool, one for each of the PC's CPU threads.)
pub const LOOKS_AT_ONCE: usize = 4;
/// Paste the image with no picture on the clipboard (the tracer's words).
pub const NO_IMAGE: &str = "No image on clipboard. Copy a graph image first.";
/// The asking window's line after the time limit (60 s there).
pub const TIMED_OUT: &str = "Timed out after 10 minutes without a screenshot. Select the entry again.";
/// Step 1's first sentence: a large browser window, and no window of the website in front of the graph.
pub const FRONT_WINDOW: &str = "Maximize your browser for better accuracy, and close any popups over the graph.";
/// Step 1 for an entry's own link (a share link isn't checked on each website), and for the database's page.
pub const NOT_SHOWN: &str = "If this entry isn't shown, select it from the site's list.";
pub const SELECT: &str = "Select this entry from the site's list.";
/// A target entry: the website changes a target with its settings, which the app doesn't read.
pub const TARGET_SETTINGS: &str = "Site target adjustments (like tilt or bass) are captured in the screenshot";

/// How often the wait looks at the Downloads folder, and when it stops (a test puts shorter ones with `Studio::put`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaitTimes {
    pub look: Duration,
    pub limit: Duration,
}

impl Default for WaitTimes {
    fn default() -> WaitTimes {
        WaitTimes { look: Duration::from_secs(1), limit: Duration::from_secs(600) }
    }
}

// ---------------------------------------------------------------- what the app gives the wait

/// Windows' Downloads folder for the wait (base's System: winsys's WindowsSystem in the app; none until it is put).
pub struct WaitSystem(pub Arc<dyn base::places::System + Send + Sync>);

/// What the tracer holds of your work (its unit gives it with `Studio::put`): the curves you made and haven't added
/// (the automatic read's own don't count), and whether its picture was edited. A new picture would replace them.
pub trait TracerWork: Send + Sync {
    fn unadded_curves(&self) -> usize;
    fn changed_picture(&self) -> bool;
}

pub struct TracerHolds(pub Arc<dyn TracerWork>);

/// What the app does when a picture comes: when it isn't the active app, the tracer's taskbar button flashes and the
/// tray says "Graph screenshot captured" / "“<name>” is ready in the tracer" (the words given).
pub trait Captured: Send + Sync {
    fn captured(&self, title: &str, message: &str);
}

pub struct CapturedNotice(pub Arc<dyn Captured>);

/// One look at the Downloads folder (`Look::look`), and what makes the wait's looks: the folder itself unless a test
/// puts a slow one with `Studio::put`.
pub trait Looks: Send + Sync {
    fn look(&self, look: &mut Look, folder: &Path) -> Option<(Picture, bool)>;
}

pub struct WaitLooks(pub Arc<dyn Looks>);

struct Nothing;

impl TracerWork for Nothing {
    fn unadded_curves(&self) -> usize {
        0
    }
    fn changed_picture(&self) -> bool {
        false
    }
}

impl Captured for Nothing {
    fn captured(&self, _title: &str, _message: &str) {}
}

struct TheFolder;

impl Looks for TheFolder {
    fn look(&self, look: &mut Look, folder: &Path) -> Option<(Picture, bool)> {
        look.look(folder)
    }
}

// ---------------------------------------------------------------- an entry's words

/// An entry's words on one line (picture_wait.one_line): no format character (zero-width spaces and joiners,
/// direction marks and overrides, the word joiner and the isolates, the byte order mark: no width, so removed with no
/// space; U+2065 too), and each run of line ends, control characters and spaces one space, none at the ends. An
/// entry's words come from a website's list: a line end in a name made data lines in a traced file, and an override
/// showed the name in reverse.
pub fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if words::is_format(c) || ('\u{2060}'..='\u{206f}').contains(&c) {
            continue;
        }
        if words::is_space(c) || c <= '\u{1f}' || ('\u{7f}'..='\u{9f}').contains(&c) {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    out
}

/// An entry's words with NAME_MAX characters at most, then "…" (picture_wait.short_words).
pub fn short_words(text: &str) -> String {
    if words::char_len(text) <= NAME_MAX {
        text.to_owned()
    } else {
        format!("{}\u{2026}", words::cut(text, NAME_MAX).trim_end_matches(words::is_space))
    }
}

/// A label's words as a screen reader reads them in the window's description: its lines joined with a space, each
/// ending with a period when it has no end mark (picture_wait.spoken).
pub fn spoken(text: &str) -> String {
    text.split('\n')
        .map(words::strip)
        .filter(|s| !s.is_empty())
        .map(|s| if s.ends_with(['.', ':', '\u{2026}', '!', '?']) { s.to_owned() } else { format!("{s}.") })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The entry the wait is for, its words on one line each, and what the tracer adds it as.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct WaitEntry {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub sub: String,
    pub tag: String,
    pub site: String,
    pub site_url: String,
    pub link: Option<String>,
    pub site_page: bool,
    /// "target" or "measurement": Find…'s kind, else the entry's own.
    #[serde(rename = "as")]
    #[ts(rename = "as")]
    pub as_kind: String,
}

impl WaitEntry {
    pub fn of(e: EntryInfo, want: Option<&str>) -> WaitEntry {
        let kind = one_line(&e.kind);
        let as_kind = want
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| if kind.is_empty() { "measurement".to_owned() } else { kind.clone() });
        WaitEntry {
            id: one_line(&e.id),
            name: one_line(&e.name),
            sub: one_line(&e.sub),
            tag: one_line(&e.tag),
            site: one_line(&e.site),
            site_url: one_line(&e.site_url),
            link: e.link.map(|l| one_line(&l)),
            site_page: e.site_page,
            kind,
            as_kind,
        }
    }
}

/// The wait window's words (picture_wait.PictureWait.__init__): its title, the heading with the entry's name, where
/// the entry opened, the two steps, the target's note, where it watches, the folder, and all of them for a screen
/// reader. A name or site longer than NAME_MAX is cut with "…" (whole in its tooltip); the page cuts a word wider
/// than the line too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct WaitWindow {
    pub entry: WaitEntry,
    pub title: String,
    pub heading: String,
    pub name_tip: Option<String>,
    pub intro: String,
    pub site_tip: Option<String>,
    pub steps: Vec<String>,
    pub target_note: Option<String>,
    pub watches: String,
    /// The Downloads folder it looks at (none: the clipboard only).
    pub folder: Option<String>,
    pub description: String,
}

/// The two steps (picture_wait.steps).
pub fn steps(site_page: bool, folder: bool) -> Vec<String> {
    let copy = "Press Win+Shift+S and drag over the graph";
    vec![
        format!("{FRONT_WINDOW} {}", if site_page { SELECT } else { NOT_SHOWN }),
        if folder {
            format!("{copy}\nOr click Screenshot on the site to save it to Downloads")
        } else {
            copy.to_owned()
        },
    ]
}

/// The gray line over the folder (picture_wait.where_text).
pub fn watches(folder: bool) -> &'static str {
    if folder {
        "Auto-imports the next image from your clipboard or Downloads (watches only this folder):"
    } else {
        "Auto-imports the next image copied to your clipboard"
    }
}

impl WaitWindow {
    pub fn of(entry: WaitEntry, folder: Option<&Path>) -> WaitWindow {
        let shown = short_words(&entry.name);
        let heading = format!("Waiting for a graph screenshot of \u{201c}{shown}\u{201d}\u{2026}");
        let site = if entry.site.is_empty() {
            "the website".to_owned()
        } else {
            format!("\u{201c}{}\u{201d}", short_words(&entry.site))
        };
        let intro = if entry.site_page {
            format!("Opened {site}. Capture this entry's graph:")
        } else {
            format!("Opened on {site}. Capture its graph:")
        };
        let folder = folder.map(|f| base::ntpath::normpath(&f.to_string_lossy()));
        let steps = steps(entry.site_page, folder.is_some());
        let target_note = (entry.kind == "target").then(|| TARGET_SETTINGS.to_owned());
        let watches = watches(folder.is_some()).to_owned();
        let mut said = vec![spoken(&heading), spoken(&intro)];
        said.extend(steps.iter().enumerate().map(|(n, s)| format!("{}. {}", n + 1, spoken(s))));
        said.extend(target_note.as_deref().map(spoken));
        said.push(spoken(&watches));
        said.extend(folder.clone());
        WaitWindow {
            name_tip: (shown != entry.name).then(|| entry.name.clone()),
            site_tip: (!entry.site.is_empty() && short_words(&entry.site) != entry.site).then(|| entry.site.clone()),
            entry,
            title: "Image from the website".to_owned(),
            heading,
            intro,
            steps,
            target_note,
            watches,
            folder,
            description: said.join(" "),
        }
    }
}

// ---------------------------------------------------------------- the Downloads folder

/// A file's time (nanoseconds since 1970) and size, as a look notes it.
pub type Stamp = (i128, u64);

/// One entry of a folder as a look sees it: its name, whether it is a file of the folder itself (a link, even with a
/// picture's name, isn't), and its stamp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub file: bool,
    pub stamp: Stamp,
}

/// The picture files among these entries, by name (a picture's suffix, any case).
pub fn pictures_in(listed: impl IntoIterator<Item = Listed>) -> HashMap<String, Stamp> {
    listed
        .into_iter()
        .filter(|l| l.file && IMAGE_SUFFIXES.iter().any(|s| words::lower(&l.name).ends_with(s)))
        .map(|l| (l.name, l.stamp))
        .collect()
}

/// The picture files of the folder (picture_wait.folder_pictures), read only, never through a link; None with no
/// folder, a folder that isn't there or a look that failed (not known: not "no files", which would make every old
/// file new).
pub fn folder_pictures(folder: &Path) -> Option<HashMap<String, Stamp>> {
    if folder.as_os_str().is_empty() {
        return None;
    }
    let mut listed = Vec::new();
    for e in std::fs::read_dir(folder).ok()? {
        let e = e.ok()?;
        // (the entry's own type and times: a link's, not its target's)
        let file = e.file_type().ok()?.is_file();
        let meta = e.metadata().ok()?;
        let at = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        listed.push(Listed {
            name: e.file_name().to_string_lossy().into_owned(),
            file,
            stamp: (i128::try_from(at).unwrap_or(i128::MAX), meta.len()),
        });
    }
    Some(pictures_in(listed))
}

/// A file read for a look: its bytes, or why not: another program holds it (not a try), or it is no picture.
enum FileRead {
    Held,
    Bytes(Vec<u8>),
}

/// A picture file's bytes, read only and at most the tracer's limit (a larger file is no picture a look reads).
fn read_file(path: &Path) -> FileRead {
    let Ok(file) = std::fs::File::open(path) else { return FileRead::Held };
    let mut bytes = Vec::new();
    match file.take(picture::LIMIT + 1).read_to_end(&mut bytes) {
        Ok(_) => FileRead::Bytes(bytes),
        Err(_) => FileRead::Held,
    }
}

/// The picture of a file's bytes, if any.
pub fn picture_of(bytes: &[u8]) -> Option<Picture> {
    if bytes.len() as u64 > picture::LIMIT {
        return None;
    }
    picture::read(bytes, picture::MAX_PIXELS).ok()
}

fn size_of(p: &Picture) -> (u32, u32) {
    (p.header.width, p.header.height)
}

/// The looks at the folder (picture_wait.new_picture's three lists): the files that don't count (None until a look
/// succeeds: nothing is new before), the new files at the last look, and each file's reads that gave no picture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub old: Option<HashMap<String, Stamp>>,
    pub pending: HashMap<String, Stamp>,
    pub tries: HashMap<String, u32>,
}

impl Look {
    /// A look with the old files listed now (the wait's first look).
    pub fn at(folder: &Path) -> Look {
        Look { old: folder_pictures(folder), ..Look::default() }
    }

    /// A look of the wait: the old files listed until a look succeeds in that, then `new_picture`.
    pub fn look(&mut self, folder: &Path) -> Option<(Picture, bool)> {
        if self.old.is_none() {
            self.old = folder_pictures(folder);
            return None;
        }
        self.new_picture(folder)
    }

    /// One look at the folder: the first new picture that counts, and whether it is a JPEG (by its name).
    pub fn new_picture(&mut self, folder: &Path) -> Option<(Picture, bool)> {
        self.after(folder, folder_pictures(folder))
    }

    /// One look, the folder's pictures as `now` lists them (None: the look failed, which changes nothing).
    pub fn after(&mut self, folder: &Path, now: Option<HashMap<String, Stamp>>) -> Option<(Picture, bool)> {
        let (Some(now), Some(old)) = (now, self.old.as_mut()) else { return None };
        let mut ready = Vec::new();
        for (name, stamp) in &now {
            if old.get(name) == Some(stamp) {
                self.pending.remove(name);
                continue;
            }
            // (two looks in a row gave the same: complete)
            if self.pending.get(name) == Some(stamp) && stamp.1 > 0 {
                ready.push((stamp.0, name.clone()));
            } else {
                self.pending.insert(name.clone(), *stamp);
                // (it changed: a new try)
                self.tries.remove(name);
            }
        }
        self.pending.retain(|n, _| now.contains_key(n));
        ready.sort();
        for (_, name) in ready.into_iter().rev() {
            let path = folder.join(&name);
            // (held by another program: read again at the next look, not a try)
            let FileRead::Bytes(bytes) = read_file(&path) else { continue };
            let jpeg = JPEG_SUFFIXES.contains(&words::lower(base::ntpath::splitext(&name).1).as_str());
            let tries = self.tries.entry(name.clone()).or_insert(0);
            *tries += 1;
            let tries = *tries;
            let pic = picture_of(&bytes);
            // (a JPEG with no end mark isn't complete: a program still writes it; after READ_TRIES looks it is taken
            // as it is)
            let whole = !jpeg || tries >= READ_TRIES || bytes.ends_with(&[0xFF, 0xD9]);
            let small = pic.as_ref().is_some_and(|p| !big_enough(size_of(p)));
            if let Some(p) = pic.filter(|p| big_enough(size_of(p)) && whole) {
                self.tries.remove(&name);
                return Some((p, jpeg));
            }
            // (a small picture, or not a picture: old from now on)
            if small || tries >= READ_TRIES {
                if let Some(stamp) = self.pending.remove(&name) {
                    old.insert(name.clone(), stamp);
                }
                self.tries.remove(&name);
            }
        }
        None
    }
}

// ---------------------------------------------------------------- the wait

/// The wait running: its number, what it is for, who asked, the clipboard's watch, and its timer (the turns to look at
/// the folder and the time limit). Let go, everything stops: no watch of the clipboard, no turn, no time limit. A look
/// or a read of the clipboard under way isn't waited for: its answer comes to a timer or a watch that is gone.
struct Running {
    number: u64,
    entry: WaitEntry,
    from: String,
    timer: mpsc::Sender<Tell>,
    _clip: Option<PictureWait>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.timer.send(Tell::Stop);
    }
}

/// What a wait's timer is told: the wait is over, or a look came back with its lists and the new picture, if any.
enum Tell {
    Stop,
    Looked(Box<Look>, Option<(Picture, bool)>),
}

/// A picture the wait got, for the tracer: the entry, the window that asked, the picture and whether it is a JPEG.
#[derive(Clone, Debug)]
pub struct WaitPicture {
    pub entry: WaitEntry,
    pub from: String,
    pub picture: Picture,
    pub jpeg: bool,
}

/// The wait's state, one for the app.
#[derive(Default)]
pub struct Waits {
    /// Held while a wait starts: two asks at once open the website once.
    starting: Mutex<()>,
    running: Mutex<Option<Running>>,
    got: Mutex<Option<WaitPicture>>,
    numbers: AtomicU64,
    /// The newest wait whose first look listed the folder's old files.
    listed: Mutex<u64>,
    listed_now: Condvar,
    /// The looks under way (LOOKS_AT_ONCE), and the reads of the clipboard (winsys's READS_AT_ONCE).
    looks: Arc<AtomicUsize>,
    reads: Reads,
}

fn waits(s: &Studio) -> Arc<Waits> {
    s.part(|_| Waits::default())
}

/// What the wait tells the wait window and the window that asked: a picture came (the tracer takes it), or the time
/// limit passed (the asking window's line says so for 60 s).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "got", rename_all = "snake_case")]
pub enum WaitNews {
    Picture { from: String, name: String },
    Timeout { from: String, words: String },
}

/// Everything the wait's threads need of the Studio.
#[derive(Clone)]
struct Ends {
    waits: Weak<Waits>,
    emit: Arc<dyn Emitter>,
    captured: Arc<dyn Captured>,
}

impl Ends {
    /// The first picture of wait `number`: the wait stopped, the picture kept for the tracer, both windows told, and
    /// the app's notice. A later one, or one of a wait already over, does nothing.
    fn take(&self, number: u64, picture: Picture, jpeg: bool) {
        let Some(waits) = self.waits.upgrade() else { return };
        let running = {
            let mut now = lock(&waits.running);
            if now.as_ref().map(|r| r.number) != Some(number) {
                return;
            }
            now.take()
        };
        let Some(running) = running else { return };
        let entry = running.entry.clone();
        let from = running.from.clone();
        drop(running);
        let name = entry.name.clone();
        *lock(&waits.got) = Some(WaitPicture { entry, from: from.clone(), picture, jpeg });
        send(&*self.emit, "wait", &WaitNews::Picture { from, name: name.clone() });
        self.captured.captured(
            winsys::tray::words::PICTURE_CAPTURED,
            &winsys::tray::words::ready_in_the_tracer(&short_words(&name)),
        );
    }

    /// Wait `number` has listed the folder's old files.
    fn listed(&self, number: u64) {
        if let Some(waits) = self.waits.upgrade() {
            let mut listed = lock(&waits.listed);
            *listed = number.max(*listed);
            waits.listed_now.notify_all();
        }
    }

    /// The time limit of wait `number` passed: it stops, and the asking window says so.
    fn time_up(&self, number: u64) {
        let Some(waits) = self.waits.upgrade() else { return };
        let running = {
            let mut now = lock(&waits.running);
            if now.as_ref().map(|r| r.number) != Some(number) {
                return;
            }
            now.take()
        };
        if let Some(running) = running {
            let from = running.from.clone();
            drop(running);
            send(&*self.emit, "wait", &WaitNews::Timeout { from, words: TIMED_OUT.to_owned() });
        }
    }
}

/// A picture of what the clipboard holds: a copied file's (read only) or the data's.
fn clipboard_open(found: Found) -> Option<Picture> {
    match found {
        Found::File { path, .. } => match read_file(Path::new(&path)) {
            FileRead::Bytes(b) => picture_of(&b),
            FileRead::Held => None,
        },
        Found::Data(d) => picture_of(d.bytes()),
    }
}

/// A look's place among LOOKS_AT_ONCE, free again when the look ends.
struct Place(Arc<AtomicUsize>);

impl Place {
    fn take(looks: &Arc<AtomicUsize>) -> Option<Place> {
        let more = |n| (n < LOOKS_AT_ONCE).then_some(n + 1);
        looks.try_update(Ordering::SeqCst, Ordering::SeqCst, more).ok().map(|_| Place(looks.clone()))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The wait's looks at the folder: where, by whom, and the places they share with other waits' looks.
struct Folder {
    path: PathBuf,
    looks: Arc<dyn Looks>,
    places: Arc<AtomicUsize>,
}

impl Folder {
    /// One look on a thread of its own, its answer told to the timer. Gives the lists back when none can start now.
    fn look(&self, look: Look, tell: &mpsc::Sender<Tell>) -> Option<Look> {
        let Some(place) = Place::take(&self.places) else { return Some(look) };
        let (at, folder, tell) = (self.looks.clone(), self.path.clone(), tell.clone());
        // (given once the thread runs: one that can't be started would take the lists with it)
        let (give, given) = mpsc::channel::<Look>();
        let started = std::thread::Builder::new().name("picture wait's look".to_owned()).spawn(move || {
            let _place = place;
            let Ok(mut look) = given.recv() else { return };
            // (a fault in a look is a look with no picture, as in 1.7.17: the next one still comes)
            let got = catch_unwind(AssertUnwindSafe(|| at.look(&mut look, &folder))).unwrap_or_default();
            let _ = tell.send(Tell::Looked(Box::new(look), got));
        });
        match started {
            Ok(_) => give.send(look).err().map(|e| e.0),
            Err(_) => Some(look),
        }
    }
}

/// The wait's timer, on a thread of its own: the first look at once (it lists the old files, again at each look until
/// one succeeds), then one each `look` after the last one's answer, never two at once; and the time limit, which waits
/// for no look.
fn timer(
    ends: Ends,
    number: u64,
    folder: Option<Folder>,
    times: WaitTimes,
    tell: mpsc::Sender<Tell>,
    told: mpsc::Receiver<Tell>,
) {
    let end = Instant::now() + times.limit;
    let mut next = Instant::now();
    // (none: a look is under way with them)
    let mut lists = Some(Look::default());
    loop {
        let until = if folder.is_some() && lists.is_some() { next.min(end) } else { end };
        match told.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(Tell::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(Tell::Looked(_, Some((p, jpeg)))) => {
                ends.take(number, p, jpeg);
                return;
            }
            Ok(Tell::Looked(look, None)) => {
                if look.old.is_some() {
                    ends.listed(number);
                }
                lists = Some(*look);
                next = Instant::now() + times.look;
            }
            Err(RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                if now >= end {
                    ends.time_up(number);
                    return;
                }
                if now >= next
                    && let Some(folder) = &folder
                    && let Some(look) = lists.take()
                {
                    lists = folder.look(look, &tell);
                    next = now + times.look;
                }
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct WaitArgs {
    /// The database entry.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub id: Option<Value>,
    /// The add Find… is for ("target" or "measurement"); none: the entry's own kind.
    #[serde(default, rename = "as")]
    #[ts(optional, rename = "as", type = "\"target\" | \"measurement\"")]
    pub as_kind: Option<Value>,
    /// The window that asked (its label: "find", "others"), which the wait is over and which hears of its end.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub from: Option<Value>,
}

/// wait_start's answer: the wait window to open, or the open one to bring to the front, or why none starts: words for
/// the asking window's line, or for a bubble near it ("do this first").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "then", rename_all = "snake_case")]
pub enum WaitStart {
    Started { window: Box<WaitWindow> },
    Already,
    Line { words: String },
    Bubble { words: String },
}

/// The tracer's work that a new picture would replace, in words (none: there is none).
pub fn tracer_work_words(unadded: usize, changed_picture: bool) -> Option<&'static str> {
    match (unadded, changed_picture) {
        (1, _) => Some(
            "The tracer has a curve you haven't added. Add it or click Remove image in the tracer, then select this \
             entry again.",
        ),
        (0, false) => None,
        (0, true) => {
            Some("The tracer has an edited image. Click Remove image in the tracer, then select this entry again.")
        }
        _ => Some(
            "The tracer has curves you haven't added. Add them or click Remove image in the tracer, then select this \
             entry again.",
        ),
    }
}

/// The trace from a website (trace_from_website): the entry from the lists in memory, its link opened in your browser,
/// then the wait. One wait at a time; no link, offline, the tracer holding your work or a link Windows can't open:
/// nothing starts, and the words say why.
pub fn wait_start(s: &Studio, a: WaitArgs) -> Result<WaitStart, CmdError> {
    let w = waits(s);
    let _one = lock(&w.starting);
    if lock(&w.running).is_some() {
        return Ok(WaitStart::Already);
    }
    let id = a.id.as_ref().and_then(Value::as_str).unwrap_or("");
    let entry = match s.lists.entry_info(id) {
        Ok(e) => WaitEntry::of(e, a.as_kind.as_ref().and_then(Value::as_str).and_then(Kind::parse).map(Kind::name)),
        Err(said) => return Ok(WaitStart::Bubble { words: said }),
    };
    let Some(link) = entry.link.clone().filter(|l| !l.is_empty()) else {
        return Ok(WaitStart::Line { words: "No website link found for this entry".to_owned() });
    };
    if s.lists.net().offline() {
        return Ok(WaitStart::Line { words: "Offline: untick Offline in Settings to open this entry".to_owned() });
    }
    let tracer = s.part(|_| TracerHolds(Arc::new(Nothing))).0.clone();
    if let Some(said) = tracer_work_words(tracer.unadded_curves(), tracer.changed_picture()) {
        return Ok(WaitStart::Bubble { words: said.to_owned() });
    }
    if open(&*s.shell, &Target::Web(link)).is_err() {
        return Ok(WaitStart::Line { words: "Couldn't open the website for this entry".to_owned() });
    }
    let system = s.part(|_| WaitSystem(Arc::new(base::places::Silent))).0.clone();
    let folder = s.places.wait_downloads(&*system);
    let window = WaitWindow::of(entry.clone(), folder.as_deref());
    let from = a.from.as_ref().and_then(Value::as_str).unwrap_or("").to_owned();
    start(s, &w, entry, from, folder);
    Ok(WaitStart::Started { window: Box::new(window) })
}

/// The wait's watches started (the clipboard's at once: a copy made before doesn't count).
fn start(s: &Studio, w: &Arc<Waits>, entry: WaitEntry, from: String, folder: Option<PathBuf>) {
    let number = w.numbers.fetch_add(1, Ordering::SeqCst) + 1;
    // (a picture of an earlier wait that the tracer never took)
    *lock(&w.got) = None;
    let ends = Ends {
        waits: Arc::downgrade(w),
        emit: s.emit.clone(),
        captured: s.part(|_| CapturedNotice(Arc::new(Nothing))).0.clone(),
    };
    let mut running = lock(&w.running);
    let clip_ends = ends.clone();
    // (a clipboard that can't be listened to: no message, the folder and Paste the image still work)
    let clip = PictureWait::start(s.clipboard.clone(), &w.reads, clipboard_open, size_of, move |p, jpeg| {
        clip_ends.take(number, p, jpeg)
    })
    .ok();
    let times = *s.part(|_| WaitTimes::default());
    let folder = folder.map(|path| Folder {
        path,
        looks: s.part(|_| WaitLooks(Arc::new(TheFolder))).0.clone(),
        places: w.looks.clone(),
    });
    let (tell, told) = mpsc::channel();
    let to_timer = tell.clone();
    let started = std::thread::Builder::new()
        .name("picture wait".to_owned())
        .spawn(move || timer(ends, number, folder, times, to_timer, told));
    if let Err(e) = started {
        base::log::say(&format!("The wait for a picture has no look at Downloads and no time limit: {e}"));
    }
    *running = Some(Running { number, entry, from, timer: tell, _clip: clip });
}

/// Paste the image (Enter, Ctrl+V): the picture on the clipboard now, old or new, any size, ends the wait; with none,
/// the words under the window's text (no wait running: nothing to do).
pub fn wait_paste(s: &Studio) -> Result<(), CmdError> {
    let w = waits(s);
    let Some(number) = lock(&w.running).as_ref().map(|r| r.number) else { return Ok(()) };
    match clipboard_picture(&*s.clipboard, true, clipboard_open) {
        Some((p, jpeg)) => {
            let ends = Ends {
                waits: Arc::downgrade(&w),
                emit: s.emit.clone(),
                captured: s.part(|_| CapturedNotice(Arc::new(Nothing))).0.clone(),
            };
            ends.take(number, p, jpeg);
            Ok(())
        }
        None => Err(crate::eq::words(NO_IMAGE)),
    }
}

/// Cancel, Esc or the title bar's ✕: everything stopped, a late picture does nothing. It waits for no look at the
/// Downloads folder and no read of the clipboard.
pub fn wait_cancel(s: &Studio) {
    let running = lock(&waits(s).running).take();
    // (once the lock is let go: the clipboard's watch may be about to ask for it)
    drop(running);
}

/// Whether a wait runs (its window is open).
pub fn waiting(s: &Studio) -> bool {
    lock(&waits(s).running).is_some()
}

/// Waits until the wait running has listed the Downloads folder's old files (its first look that succeeded), at most
/// `limit`: whether it has. A file written after that is new (a test's start).
pub fn listed_old_files(s: &Studio, limit: Duration) -> bool {
    let w = waits(s);
    let Some(number) = lock(&w.running).as_ref().map(|r| r.number) else { return false };
    let listed = lock(&w.listed);
    let (listed, _) =
        w.listed_now.wait_timeout_while(listed, limit, |n| *n < number).unwrap_or_else(PoisonError::into_inner);
    *listed >= number
}

/// The picture the last wait got, taken once (the tracer's trace_load of a website's picture).
pub fn take_picture(s: &Studio) -> Option<WaitPicture> {
    lock(&waits(s).got).take()
}

pub const COMMANDS: &[Command] = &[
    Command::new::<WaitArgs, WaitStart>("wait_start"),
    Command::new::<NoArgs, ()>("wait_paste"),
    Command::new::<NoArgs, ()>("wait_cancel"),
];

pub const EVENTS: &[Event] = &[Event::new::<WaitNews>("wait")];
