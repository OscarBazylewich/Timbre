//! Use on device, Update a profile and the live edit of an applied EQ (EQ-USE-01 to 07, EQ-LIVE-01 to 05;
//! ui\eq_page_result.py's _fill_use_menu, use_on, update_profile, _on_sentences and ui\eq_page_handles.py's
//! sync_applied, _write_applied, undo_applied, applied_now). For W7.
//!
//! The EQ shown and the page's name for it (eq_edit's `id`, and `shown` here): the page names each EQ it shows, the
//! same name each time it shows it again, so the live edit knows which EQ an edit is of:
//! - an EQ by hand begun from a profile is "profile:<profile id>:<the page's own number>": its edits go into that
//!   profile while a device has it on (not when its file had items an EQ here can't show: it stays as it is);
//! - a calculated result shown again from its own filters (its edits gone) adds "#<n>", counting its showings: the
//!   profile Use on device put it into still follows it, but the changes written before are no longer its to undo.
//!
//! The live edit (EQ-LIVE-01): the EQ shown is in a profile that a device has on (Use on device or an Update row put
//! it there, or it is an EQ by hand begun from that profile): each edit goes into the profile's file (at most every
//! PACE, the newest one always), so the device plays it as you edit. Before the first write, an edit whose filters are,
//! in any order, the ones the EQ had when it was shown or applied writes nothing (Sort, a value put back): the file
//! keeps its notes and its own pre-amp. Undo changes puts the profile's file back byte for byte (the page puts back
//! the filters it had then). An edit with no EQ named (the Guide's demo) writes nothing. An edit that waited for its
//! turn answers through the event live-edit when its write fails: no answer of eq_edit is left to say it.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base::pyjson::Value;
use serde::{Deserialize, Serialize};
use switcher::Switcher;
use switcher::profile_update::{Restore, Update};
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event};
use crate::devices::profile_line;
use crate::eq::{Edit, LiveWrite, NumbersArgs, Studio, lock, words};
use crate::shell::{ShellPart, emit, shell};

// ---------------------------------------------------------------- the words

/// Names in a sentence: "A", "A and B", "A, B, and C".
pub fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// The device names a menu's on words give before "and N more devices" (the menu stays narrow).
pub const NAMES_SHOWN: usize = 1;
/// The device names of each group in the message after Update.
pub const MESSAGE_NAMES: usize = 3;

/// Devices in a few words: all of them when there are `shown` or fewer, else the first `shown` and "1 more device" /
/// "N more devices", in the same list ("A, B, C, and 9 more devices").
pub fn first_names(names: &[String], shown: usize) -> String {
    if names.len() <= shown {
        return and_list(names);
    }
    let more = names.len() - shown;
    let mut some = names[..shown].to_vec();
    some.push(format!("{more} more device{}", if more == 1 { "" } else { "s" }));
    and_list(&some)
}

/// Where a profile is switched on, for a menu's keys' column: "off", "on A", "on A and 2 more devices".
pub fn on_words(names: &[String]) -> String {
    if names.is_empty() { "off".to_owned() } else { format!("on {}", first_names(names, NAMES_SHOWN)) }
}

/// Sentences joined with one space: a part without its own end gets a period when another comes after it (many of
/// the owner's texts have none); the last stays as it is; empty parts are left out.
pub fn sentences(parts: &[&str]) -> String {
    let parts: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    let last = parts.len().saturating_sub(1);
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| if i == last || p.ends_with(['.', '!', '?']) { (*p).to_owned() } else { format!("{p}.") })
        .collect::<Vec<_>>()
        .join(" ")
}

/// APO's sentence when config.txt doesn't include AutoEQ Studio.
pub const NOT_LINKED: &str = "Equalizer APO isn't linked to AutoEQ Studio. Click Add AutoEQ Studio to APO in Devices.";

/// What the devices that have a profile on (`keys`) do after its update, a sentence for each group (_on_sentences):
/// the ones that use it immediately, the one with its EQ off to compare, the ones not connected, the ones without
/// Equalizer APO. When APO doesn't include the app (`unlinked`), that comes first and the others use it "after
/// that". `short`: each group's first 3 names and "and N more devices" (the message); else every name (tooltips).
pub fn on_sentences(sw: &Switcher, keys: &[String], unlinked: bool, short: bool) -> String {
    if keys.is_empty() {
        return String::new();
    }
    let off = sw.compare().map(|c| c.key.clone());
    let (mut now, mut comparing, mut away, mut no_apo) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in keys {
        let name = switcher::shown(sw.record(k));
        match sw.device(k) {
            _ if off.as_deref() == Some(k.as_str()) => comparing.push(name),
            Some(d) if d.connected() && !d.apo() => no_apo.push(name),
            Some(d) if d.connected() => now.push(name),
            _ => away.push(name),
        }
    }
    let names = |group: &[String]| if short { first_names(group, MESSAGE_NAMES) } else { and_list(group) };
    let mut out: Vec<String> = Vec::new();
    if unlinked {
        out.push(NOT_LINKED.to_owned());
    }
    if !now.is_empty() {
        let verb = if now.len() == 1 { "uses" } else { "use" };
        let when = if unlinked { "after that" } else { "immediately" };
        out.push(format!("{} {verb} the new EQ {when}.", names(&now)));
    }
    if !comparing.is_empty() {
        let one = comparing.len() == 1;
        let n = names(&comparing);
        out.push(format!(
            "{n} {} EQ bypassed for comparison. {n} {} the new EQ afterward.",
            if one { "has its" } else { "have their" },
            if one { "uses" } else { "use" }
        ));
    }
    if !away.is_empty() {
        let one = away.len() == 1;
        out.push(format!(
            "{} {} the new EQ {}when you connect {}",
            names(&away),
            if one { "uses" } else { "use" },
            if unlinked { "after that, " } else { "" },
            if one { "it" } else { "them" }
        ));
    }
    if !no_apo.is_empty() {
        out.push(format!("Equalizer APO isn't installed on {} (see Devices)", names(&no_apo)));
    }
    sentences(&out.iter().map(String::as_str).collect::<Vec<_>>())
}

/// Whether Equalizer APO doesn't include AutoEQ Studio (config.txt read once for a menu or a message; one that can't be
/// read just now says nothing, as in the device list).
fn unlinked(sw: &Switcher) -> bool {
    !sw.apo().includes_studio().unwrap_or(true)
}

// ---------------------------------------------------------------- the live edit's state

/// An EQ's filters as 1.7.17 compared them (filters_key: on or off, type, Hz, dB, Q): the same ones in another order
/// (after Sort) are the same EQ.
#[derive(Clone, Debug, PartialEq)]
struct Filters(Vec<(bool, String, [f64; 3])>);

impl Filters {
    fn new(mut all: Vec<(bool, String, [f64; 3])>) -> Filters {
        for (_, _, numbers) in &mut all {
            // (-0.0 sorts apart from 0.0, though they are equal)
            *numbers = numbers.map(|x| x + 0.0);
        }
        all.sort_by(|a, b| {
            let numbers = || a.2.iter().zip(&b.2).map(|(x, y)| x.total_cmp(y)).find(|o| o.is_ne());
            (a.0, &a.1).cmp(&(b.0, &b.1)).then_with(|| numbers().unwrap_or(Ordering::Equal))
        });
        Filters(all)
    }

    /// The filters as the page sends them.
    fn sent(filters: &[Value]) -> Filters {
        let number = |f: &Value, k: &str| f.get(k).and_then(eqset::py::as_f64).unwrap_or(f64::NAN);
        Filters::new(
            filters
                .iter()
                .map(|f| {
                    let kind = f.get("type").and_then(Value::as_str).unwrap_or("PK").to_owned();
                    let on = f.get("enabled") != Some(&Value::Bool(false));
                    (on, kind, ["freq", "gain", "q"].map(|k| number(f, k)))
                })
                .collect(),
        )
    }

    /// The filters eq_read_profile gives the page of a profile's text.
    fn read(eq: &eqtext::EqText) -> Filters {
        Filters::new(eq.filters.iter().map(|f| (f.enabled, f.kind.clone(), [f.freq, f.gain, f.q])).collect())
    }
}

/// A profile as it was when it was opened as an EQ by hand.
#[derive(Clone, Debug)]
struct Opened {
    filters: Filters,
    /// Its file had items an EQ here can't show: it stays as it is.
    left_out: bool,
}

/// The EQ shown that Use on device or an Update row put into a profile.
#[derive(Clone, Debug)]
struct Applied {
    id: String,
    pid: String,
}

/// The changes written so far for an EQ shown, with what Undo changes needs.
#[derive(Clone, Debug)]
struct Live {
    id: String,
    pid: String,
    /// The profile's name when they began (its last one, once it is deleted): what Undo changes says then.
    name: String,
    before: Update,
    /// The text written last.
    text: String,
    /// The filters the EQ had before them (what the page puts back).
    start: Option<Filters>,
}

/// How many Update messages' Undos are kept.
const UNDOS_KEPT: u64 = 50;

/// What Undo of an Update row's message needs.
#[derive(Clone, Debug)]
struct UpdateUndo {
    pid: String,
    before: Update,
    name: String,
}

/// The live edit's state, one for the app.
#[derive(Default)]
pub struct LiveState {
    applied: Option<Applied>,
    live: Option<Live>,
    updates: HashMap<u64, UpdateUndo>,
    next: u64,
    /// Each profile as it was when it was last opened as an EQ by hand (eq_read_profile; none: it couldn't be read).
    opened: HashMap<String, Option<Opened>>,
    /// What each EQ by hand began from (its profile's last opening, at its first edit).
    began: HashMap<String, Option<Opened>>,
    /// Each EQ's filters when it was applied, or shown again after another one: what its next edit is a change of
    /// (1.7.17's _calm). None here: those it began from.
    calm: HashMap<String, Filters>,
    /// The filters of the EQ edited or applied last, as it is on the page now.
    newest: Option<(String, Filters)>,
    /// The newest edit waiting for its turn, whether a timer waits for it, and when the last write was.
    pending: Option<Edit>,
    timer: bool,
    last: Option<Instant>,
}

impl LiveState {
    /// A profile opened as an EQ by hand: its file as it is now, read at this sample rate.
    pub(crate) fn opened(&mut self, pid: &str, bytes: Option<Vec<u8>>, rate: f64) {
        let opened = bytes.map(|b| {
            let eq = eqtext::read(&base::files::decode(&b), rate);
            Opened { filters: Filters::read(&eq), left_out: !eq.left_out.is_empty() }
        });
        self.opened.insert(pid.to_owned(), opened);
    }

    /// The EQ shown has these filters now. The one edited before it, if another: shown again it still has the filters
    /// it was left with (an EQ by hand keeps its edits), so its next edit is a change of those.
    fn has_now(&mut self, id: &str, filters: Filters) {
        if let Some((was, left)) = self.newest.replace((id.to_owned(), filters))
            && was != id
        {
            self.calm.insert(was, left);
        }
    }

    /// A profile of this name is being deleted: what an Undo says of it afterwards.
    pub(crate) fn deleted(&mut self, pid: &str, name: &str) {
        if let Some(live) = self.live.as_mut().filter(|l| l.pid == pid) {
            live.name = name.to_owned();
        }
        for u in self.updates.values_mut().filter(|u| u.pid == pid) {
            u.name = name.to_owned();
        }
    }

    /// The filters this EQ had when it was shown or applied (none: not known here).
    fn start_of(&self, id: &str) -> Option<&Filters> {
        self.calm.get(id).or_else(|| Some(&self.began.get(id)?.as_ref()?.filters))
    }

    /// The changes written for this EQ shown.
    fn live_of(&self, id: &str) -> Option<&Live> {
        self.live.as_ref().filter(|l| l.id == id)
    }

    /// Use on device or an Update row put the EQ shown (these filters) into this profile: from now on it follows the
    /// edits. `update`: an Update row wrote the file (what it returned, and the text): changes written before it stay
    /// undone by one Undo changes (applied_now).
    fn applied_now(&mut self, id: &str, pid: &str, filters: Filters, update: Option<(&Update, &str)>) {
        self.has_now(id, filters.clone());
        if let (Some(live), Some((before, text))) = (self.live.as_mut().filter(|l| l.id == id && l.pid == pid), update)
        {
            live.text = text.to_owned();
            live.before.written = before.written.clone();
            return;
        }
        let shown = self.live.as_ref().is_some_and(|l| l.id == id);
        if self.live.as_ref().is_some_and(|l| shown || l.pid == pid) {
            // (the EQ shown goes into another profile, which keeps the changes it got; or this profile gets another
            // EQ than the one whose changes it had: nothing of that to undo any more)
            self.live = None;
        }
        self.applied = Some(Applied { id: id.to_owned(), pid: pid.to_owned() });
        self.calm.insert(id.to_owned(), filters);
    }
}

/// The profile an EQ by hand began from, by the page's name for it ("profile:<id>:<n>").
pub fn profile_of(id: &str) -> Option<&str> {
    id.strip_prefix("profile:")?.split(':').next().filter(|p| !p.is_empty())
}

/// The EQ's name without its showing's number ("<EQ>#<n>": a calculated result shown again).
fn eq_of(id: &str) -> &str {
    id.split('#').next().unwrap_or(id)
}

/// Whether these are the filters of a result of the last run: a calculated result is shown again from its own filters,
/// so an edit that leaves it with them changed nothing.
fn a_results_own(s: &Studio, filters: &Filters) -> bool {
    let results = crate::run::run_state(s).result.map(|r| r.results).unwrap_or_default();
    results.iter().filter_map(|r| r.get("filters")?.as_list()).any(|own| Filters::sent(own) == *filters)
}

/// The EQ's text as Equalizer APO reads it (what Copy, Use on device, Update and the live edit write): the
/// switched-on filters, with the pre-amp of the EQ shown (minus its highest boost, as Make an EQ shows it). `cfg`: Make
/// an EQ's settings (the pre-amp is worked out at their Sample rate).
fn eq_text(s: &Studio, cfg: &Value, filters: &[Value], preamp: Option<f64>) -> Result<String, CmdError> {
    let on: Vec<Value> = filters.iter().filter(|f| f.get("enabled") != Some(&Value::Bool(false))).cloned().collect();
    let preamp = match preamp {
        Some(p) => p,
        None => {
            let numbers = s.eq_numbers(NumbersArgs {
                filters: Some(Value::List(on.clone())),
                settings: Some(cfg.clone()),
                ..NumbersArgs::default()
            })?;
            numbers.preamp_raw
        }
    };
    crate::result::apo_text(s, Some(cfg), Some(&Value::List(on)), Some(&Value::Float(preamp))).map(|(text, _)| text)
}

/// A random folder name's ending, as tempfile names its folders.
fn random_part() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("{:08x}", RandomState::new().hash_one(std::process::id()) as u32)
}

/// `run(path)` with the EQ's text in a file of its own for a moment, named after the EQ (80 characters at most):
/// a profile is made from a file (_with_temp_file). The file is written with its own CRLF, and removed after.
fn with_temp_file<T>(s: &Studio, text: &str, name: &str, run: impl FnOnce(&Path) -> T) -> Result<T, CmdError> {
    let folder = s.places.temp.join(format!("autoeq-studio-{}", random_part()));
    let path = folder.join(format!("{}.txt", base::files::safe_name(name, "EQ", 80, false)));
    let fail = |e: std::io::Error| words(base::words::os_words(&e, base::words::Call::Windows, &path));
    base::files::make_folder(&folder).map_err(fail)?;
    base::files::write_atomic(&path, text.as_bytes()).map_err(fail)?;
    let out = run(&path);
    let _ = base::files::remove_tree(&folder);
    Ok(out)
}

/// What the live edit says after an edit (eq_edit's `live`): its first write's message, and whether Undo changes
/// shows.
fn said(say: Option<String>, undo: bool) -> Option<LiveWrite> {
    Some(LiveWrite { say, undo })
}

/// The shortest time between two live writes of an EQ (EQ-LIVE-01: at most every 200 ms): the page sends an edit at
/// every step of a drag. An EQ's first write goes at once; a later edit within this time waits, and the newest one
/// waiting is written when it is over.
pub const PACE: Duration = Duration::from_millis(200);

/// live-edit: what a live write has to say that no eq_edit is left to answer: an edit that waited for its turn (the
/// last one of a drag) and couldn't be written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveSaid {
    /// The page's name for the EQ (eq_edit's `id`).
    pub id: String,
    /// "Couldn't update “<name>”: <error>" (the window's message, 6 s).
    pub words: String,
    /// Whether Undo changes shows for that EQ.
    pub undo: bool,
}

/// An edit of the EQ shown (sync_applied): written into the profile a device has on, at most every PACE.
pub(crate) fn edited(s: &Studio, part: &Arc<ShellPart>, edit: &Edit) -> Option<LiveWrite> {
    let id = edit.id.clone()?;
    let mut st = lock(&part.live);
    // (the last edit of another EQ, still waiting: written before this one)
    if st.pending.as_ref().is_some_and(|p| p.id.as_deref() != Some(id.as_str())) {
        flush(s, part, &mut st);
    }
    st.has_now(&id, Filters::sent(&edit.filters));
    let since = st.last.map(|at| at.elapsed());
    match since.filter(|since| *since < PACE && st.live_of(&id).is_some()) {
        Some(since) => {
            st.pending = Some(edit.clone());
            schedule(part, &mut st, PACE - since);
            said(None, true)
        }
        None => {
            st.pending = None;
            write(s, part, &mut st, edit)
        }
    }
}

/// The edit waiting written now; what it has to say (a write that failed: why) goes to the page at once, as the event
/// live-edit: no edit may come after it.
pub(crate) fn flush(s: &Studio, part: &ShellPart, st: &mut LiveState) {
    let Some(p) = st.pending.take() else { return };
    if let Some(LiveWrite { say: Some(words), undo }) = write(s, part, st, &p) {
        emit(s, LIVE_EDIT.name, &LiveSaid { id: p.id.unwrap_or_default(), words, undo });
    }
}

/// The edit waiting written once `wait` is over (one timer at a time).
fn schedule(part: &Arc<ShellPart>, st: &mut LiveState, wait: Duration) {
    if st.timer {
        return;
    }
    let part = part.clone();
    let started = std::thread::Builder::new().name("live edit".to_owned()).spawn(move || {
        std::thread::sleep(wait);
        let Some(s) = part.studio.upgrade() else { return };
        let mut st = lock(&part.live);
        st.timer = false;
        flush(&s, &part, &mut st);
    });
    st.timer = started.is_ok();
}

/// An edit written into the profile a device has on (_write_applied).
fn write(s: &Studio, part: &ShellPart, st: &mut LiveState, edit: &Edit) -> Option<LiveWrite> {
    let id = edit.id.as_deref()?;
    // (a calculated result shown again from its own filters: what was written before is no longer its to undo)
    if st.live.as_ref().is_some_and(|l| l.id != id && eq_of(&l.id) == eq_of(id) && !id.starts_with("profile:")) {
        st.live = None;
    }
    let undo_shows = st.live_of(id).is_some();
    let pid = match &st.applied {
        Some(a) if eq_of(&a.id) == eq_of(id) => a.pid.clone(),
        _ => {
            let pid = profile_of(id)?.to_owned();
            let opened = st.opened.get(&pid).cloned().flatten();
            // (its file had items an EQ here can't show: it stays as it is)
            if st.began.entry(id.to_owned()).or_insert(opened).as_ref().is_some_and(|o| o.left_out) {
                return said(None, undo_shows);
            }
            pid
        }
    };
    let start = st.start_of(id).cloned();
    let (on, name, file) = part.with_sw(s, |sw| {
        let p = sw.profile(&pid);
        let file = p.as_ref().map(|p| sw.apo().profiles().join(&p.file));
        (sw.on_for(&pid), p.map(|p| p.name), file)
    });
    let (Some(name), Some(file)) = (name, file) else { return said(None, undo_shows) };
    if on.is_empty() || st.live.as_ref().is_some_and(|l| l.id == id && l.pid != pid) {
        return said(None, undo_shows);
    }
    let now = Filters::sent(&edit.filters);
    if !undo_shows && start.as_ref().map_or_else(|| a_results_own(s, &now), |start| *start == now) {
        return said(None, false);
    }
    // (the pre-amp follows the filters, as Make an EQ shows it: minus their highest boost, at the saved Sample rate)
    let cfg = match s.load_settings() {
        Ok(cfg) => cfg,
        Err(e) => return said(Some(format!("Couldn't update “{name}”: {e}")), undo_shows),
    };
    let text = eq_text(s, &cfg, &edit.filters, None).ok()?;
    if st.live_of(id).is_some_and(|l| l.text == text) {
        return said(None, true);
    }
    if !undo_shows && std::fs::read(&file).ok().as_deref() == Some(text.as_bytes()) {
        return said(None, false);
    }
    let name_for_file = if name.is_empty() { "EQ".to_owned() } else { name.clone() };
    let wrote =
        with_temp_file(s, &text, &name_for_file, |path| part.with_sw(s, |sw| sw.update_profile(&pid, path, None)));
    let before = match wrote {
        Ok(Ok(before)) => before,
        Ok(Err(e)) => return said(Some(format!("Couldn't update “{name}”: {e}")), undo_shows),
        Err(e) => return said(Some(format!("Couldn't update “{name}”: {e}")), undo_shows),
    };
    st.last = Some(Instant::now());
    // (an Update row's message: its Undo still puts back the EQ before it)
    for u in st.updates.values_mut().filter(|u| u.pid == pid) {
        u.before.written = before.written.clone();
    }
    if let Some(live) = st.live.as_mut().filter(|l| l.id == id) {
        live.text = text;
        live.before.written = before.written;
        return said(None, true);
    }
    let mut before = before;
    if let Some(old) = st.live.as_ref().filter(|old| old.pid == pid && start.is_some() && old.start == start) {
        // (the same profile opened a second time, edited in the first: one Undo changes for the two, to the file
        // that both began from)
        before.raw = old.before.raw.clone();
        before.rec = old.before.rec.clone();
    }
    st.live = Some(Live { id: id.to_owned(), pid: pid.clone(), name: name.clone(), before, text, start });
    let who = part.with_sw(s, |sw| on_sentences(sw, &on, unlinked(sw), true));
    let first = format!("“{name}” updates live as you edit");
    said(Some(sentences(&[&first, &who, "Click Undo changes to restore the previous EQ."])), true)
}

// ---------------------------------------------------------------- Use on device's menu

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UseMenuArgs {
    /// The page's name for the EQ shown (none: no EQ yet).
    #[serde(default)]
    #[ts(optional)]
    pub shown: Option<String>,
    /// The profile the EQ by hand began from (none: its name says it, or it began from none).
    #[serde(default)]
    #[ts(optional)]
    pub profile: Option<String>,
    /// What that profile's file has that the EQ can't show (its row is off then).
    #[serde(default)]
    pub left_out: Vec<String>,
}

/// A device's row: its name (the page cuts a long one in its middle, its tooltip whole) and where it is ("active",
/// "connected", "not connected") in the keys' column.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct DeviceChoice {
    pub key: String,
    pub name: String,
    pub place: String,
}

/// A row that puts the EQ shown into a profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct UpdateRow {
    pub id: String,
    pub name: String,
    /// The row's words: "Update “<name>”" (the EQ by hand's own row) or the name (Update a profile's rows).
    pub text: String,
    /// Where it is on, in the keys' column ("off", "on A and 2 more devices"), and those devices' names.
    pub place: String,
    pub on_names: Vec<String>,
    pub enabled: bool,
    /// Its tooltip, and the tooltip when the page cut the name (it names the profile then).
    pub tip: String,
    pub tip_cut: String,
}

/// Use on device's menu, made as it opens (EQ-USE-01, 02, 04, 05).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct UseMenu {
    /// The one row that can't be used, alone: "Calculate first", "Equalizer APO not installed (see Devices)".
    pub note: Option<String>,
    /// The EQ by hand's own profile: its row first, then a separator.
    pub own: Option<UpdateRow>,
    /// The device rows (connected ones; all of them when none is connected), then the submenu "Other devices".
    pub devices: Vec<DeviceChoice>,
    pub other_devices: Vec<DeviceChoice>,
    /// "No playback devices" (off), when none.
    pub no_devices: bool,
    /// Update a profile: the profiles that are on first (the device rows' order), a separator, the others A to Z.
    /// Both empty: no submenu (no profiles, or the feature hidden).
    pub update_on: Vec<UpdateRow>,
    pub update_others: Vec<UpdateRow>,
}

fn update_row(sw: &Switcher, pid: &str, quoted: bool, own: Option<&UseMenuArgs>, unlinked: bool) -> Option<UpdateRow> {
    let p = sw.profile(pid)?;
    let keys = sw.on_for(pid);
    let on_names: Vec<String> = keys.iter().map(|k| switcher::shown(sw.record(k))).collect();
    let text = if quoted { format!("Update “{}”", p.name) } else { p.name.clone() };
    let protected = own.filter(|a| !a.left_out.is_empty());
    let (enabled, tip, tip_cut) = match protected {
        Some(a) => {
            let why = format!(
                "its file has unsupported items ({}). Click a device in this menu to save as a new profile.",
                a.left_out.join(" · ")
            );
            (false, format!("Can't update; {why}"), format!("Can't update “{}”: {why}", p.name))
        }
        None => {
            let who = on_sentences(sw, &keys, unlinked, false);
            let who = if who.is_empty() { "Not on any device.".to_owned() } else { who };
            let current = format!("Current: {}.", profile_line(&p, true));
            let cut = format!("Updates “{}” with this EQ.", p.name);
            (
                true,
                sentences(&["Updates this profile with this EQ.", &who, &current]),
                sentences(&[&cut, &who, &current]),
            )
        }
    };
    Some(UpdateRow {
        id: pid.to_owned(),
        name: p.name,
        text,
        place: on_words(&on_names),
        on_names,
        enabled,
        tip,
        tip_cut,
    })
}

/// The device rows' keys in Devices' order (connected ones, else all; the others apart, for Other devices), and the
/// profiles on for them in that order, each once (`own` left out: it has its own row) (use_menu_order).
fn menu_order(sw: &Switcher, own: Option<&str>) -> (Vec<String>, Vec<String>, Vec<String>) {
    let listed = sw.listed();
    let mut ids: Vec<String> = Vec::new();
    for key in &listed {
        let on = sw.device_record(key).and_then(|r| r.active);
        if let Some(on) =
            on.filter(|on| Some(on.as_str()) != own && sw.profiles().contains_key(on) && !ids.contains(on))
        {
            ids.push(on);
        }
    }
    let here: Vec<String> =
        listed.iter().filter(|k| sw.device(k).is_some_and(switcher::Device::connected)).cloned().collect();
    if here.is_empty() {
        return (listed, Vec::new(), ids);
    }
    let others = listed.into_iter().filter(|k| !here.contains(k)).collect();
    (here, others, ids)
}

fn device_choice(sw: &Switcher, key: &str) -> DeviceChoice {
    let place = if sw.playing_key() == Some(key) {
        "active"
    } else if sw.device(key).is_some_and(switcher::Device::connected) {
        "connected"
    } else {
        "not connected"
    };
    DeviceChoice { key: key.to_owned(), name: switcher::shown(sw.record(key)), place: place.to_owned() }
}

/// Use on device's menu (EQ-USE-01, 02, 04, 05), with config.txt read once for all its rows.
pub fn eq_use_menu(s: &Studio, a: UseMenuArgs) -> Result<UseMenu, CmdError> {
    let part = shell(s)?;
    let empty = UseMenu {
        note: None,
        own: None,
        devices: Vec::new(),
        other_devices: Vec::new(),
        no_devices: false,
        update_on: Vec::new(),
        update_others: Vec::new(),
    };
    if a.shown.is_none() {
        return Ok(UseMenu { note: Some("Calculate first".to_owned()), ..empty });
    }
    Ok(part.with_sw(s, |sw| {
        if !sw.apo().found() {
            return UseMenu { note: Some("Equalizer APO not installed (see Devices)".to_owned()), ..empty };
        }
        let own_id = a.profile.clone().or_else(|| a.shown.as_deref().and_then(profile_of).map(str::to_owned));
        let has_profiles = !sw.profiles().is_empty();
        let unlinked = has_profiles && unlinked(sw);
        let own = own_id.as_deref().filter(|p| sw.profiles().contains_key(*p));
        let own_row = own.and_then(|p| update_row(sw, p, true, Some(&a), unlinked));
        let (keys, others, ups) = menu_order(sw, own);
        let shows_update = crate::settings::features_of(sw.settings()).shown.iter().any(|k| k == "update_profile");
        let (mut update_on, mut update_others) = (Vec::new(), Vec::new());
        if has_profiles && shows_update {
            let first: Vec<String> = own.map(str::to_owned).into_iter().chain(ups).collect();
            for pid in &first {
                let mine = (Some(pid.as_str()) == own).then_some(&a);
                update_on.extend(update_row(sw, pid, false, mine, unlinked));
            }
            let rest =
                crate::devices::sorted_profiles(sw, sw.profiles().keys().filter(|p| !first.contains(p)).cloned());
            update_others.extend(rest.iter().filter_map(|(pid, _)| update_row(sw, pid, false, None, unlinked)));
        }
        UseMenu {
            note: None,
            own: own_row,
            no_devices: keys.is_empty(),
            devices: keys.iter().map(|k| device_choice(sw, k)).collect(),
            other_devices: others.iter().map(|k| device_choice(sw, k)).collect(),
            update_on,
            update_others,
        }
    }))
}

// ---------------------------------------------------------------- Use on device, Update, their Undo

/// The EQ shown as the page sends it for Use on device: its filters (as edited) and pre-amp, the File name, Make an
/// EQ's settings, and the page's name for it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct UseArgs {
    /// The device's key.
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    #[ts(type = "Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>")]
    pub filters: Vec<Value>,
    /// The pre-amp shown (none: minus the highest boost).
    #[serde(default)]
    #[ts(optional)]
    pub preamp: Option<f64>,
    /// The File name (or the automatic name): the new profile's name.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    /// The page's name for the EQ shown (its edits then follow into the profile).
    #[serde(default)]
    #[ts(optional)]
    pub shown: Option<String>,
}

/// The EQ shown as the page sends it for Update a profile: the profile, the EQ's filters and pre-amp, the File name
/// (the profile's new From), Make an EQ's settings and the page's name for the EQ.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct UpdateArgs {
    /// The profile's id.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    #[ts(type = "Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>")]
    pub filters: Vec<Value>,
    #[serde(default)]
    #[ts(optional)]
    pub preamp: Option<f64>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional)]
    pub shown: Option<String>,
    /// The EQ by hand began from this profile (its From stays; none: its name says it).
    #[serde(default)]
    #[ts(optional)]
    pub own: Option<bool>,
}

/// What Use on device did: the message (10 s) and the new profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct UsedOn {
    pub words: String,
    pub id: String,
}

/// What Update did: the message, and its Undo's number (eq_restore_profile).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Updated {
    pub words: String,
    pub undo: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RestoreArgs {
    pub undo: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveUndoArgs {
    /// The page's name for the EQ shown.
    #[serde(default)]
    #[ts(optional)]
    pub shown: Option<String>,
}

/// What Undo changes did: its message, and whether the file went back (the page then puts back the filters the EQ
/// had when it was shown or applied).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct LiveUndone {
    pub words: String,
    pub done: bool,
}

/// A name of the page cut as a profile's name (80 characters at most); "EQ" when it is empty.
fn profile_name_of(name: &str) -> String {
    let name = base::words::cut(base::words::strip(name), 80);
    if name.is_empty() { "EQ".to_owned() } else { name.to_owned() }
}

/// Use on device (EQ-USE-03): the EQ as edited, with its pre-amp, becomes a new profile named by the File name, on
/// that device and switched on (its EQ off for now ends); then the EQ shown follows into it. An error is the box "Use
/// on device"'s words.
pub fn eq_use_on_device(s: &Studio, a: UseArgs) -> Result<UsedOn, CmdError> {
    let part = shell(s)?;
    let text = eq_text(s, &s.cfg_from(a.settings.as_ref())?, &a.filters, a.preamp)?;
    let name = profile_name_of(&a.name);
    let made = with_temp_file(s, &text, &name, |path| part.with_sw(s, |sw| sw.import_profile(path, Some(&name))))?;
    let pid = made.map_err(|e| words(e.to_string()))?;
    let words = part.with_sw(s, |sw| {
        sw.add_to_device(&a.device, &pid, true, None, false).map_err(|e| words(e.to_string()))?;
        let device = switcher::shown(sw.record(&a.device));
        // (an EQ that can't play says why. "Active" is only the device that plays, which this one needn't be)
        Ok::<String, CmdError>(if unlinked(sw) {
            format!("Added to {device}, but Equalizer APO isn't linked. Click Add AutoEQ Studio to APO in Devices.")
        } else if sw.device(&a.device).is_some_and(|d| !d.apo()) {
            format!("Added to {device}, but Equalizer APO isn't installed on it (see Devices).")
        } else {
            format!("“{}” is now the EQ for {device}.", sw.profile_name(&pid).unwrap_or_default())
        })
    })?;
    if let Some(id) = a.shown.as_deref() {
        let mut st = lock(&part.live);
        st.pending = None;
        st.applied_now(id, &pid, Filters::sent(&a.filters), None);
    }
    Ok(UsedOn { words, id: pid })
}

/// Update a profile (EQ-USE-06, 07): the EQ shown into a profile you have, with no question: its name, file name and
/// devices stay, and the devices that have it on hear it at once; its From becomes this EQ's File name (not for its
/// own EQ by hand). The message says what each device does, and its Undo puts the old file back. An error is the box
/// "Update the profile"'s words.
pub fn eq_update_profile(s: &Studio, a: UpdateArgs) -> Result<Updated, CmdError> {
    let part = shell(s)?;
    let pid = a.id.clone();
    let text = eq_text(s, &s.cfg_from(a.settings.as_ref())?, &a.filters, a.preamp)?;
    let name = part.with_sw(s, |sw| sw.profile_name(&pid)).unwrap_or_else(|| "EQ".to_owned());
    let own = a.own.unwrap_or_else(|| a.shown.as_deref().and_then(profile_of) == Some(pid.as_str()));
    let file_name = if own { name.clone() } else { profile_name_of(&a.name) };
    let wrote = with_temp_file(s, &text, &file_name, |path| {
        let source = (!own).then(|| switcher::py::abspath(path).to_string_lossy().into_owned());
        part.with_sw(s, |sw| sw.update_profile(&pid, path, source.as_deref()))
    })?;
    let before = wrote.map_err(|e| words(e.to_string()))?;
    let mut st = lock(&part.live);
    if let Some(id) = a.shown.as_deref() {
        // (the filters just written are newer than an edit waiting)
        st.pending = None;
        st.applied_now(id, &pid, Filters::sent(&a.filters), Some((&before, &text)));
    }
    st.next += 1;
    let undo = st.next;
    st.updates.insert(undo, UpdateUndo { pid: pid.clone(), before, name: name.clone() });
    // (a message's Undo shows for 20 s: older ones' files needn't be kept)
    st.updates.retain(|n, _| *n + UNDOS_KEPT > undo);
    drop(st);
    let who = part.with_sw(s, |sw| on_sentences(sw, &sw.on_for(&pid), unlinked(sw), true));
    let who = if who.is_empty() { "Not on any device.".to_owned() } else { who };
    Ok(Updated { words: format!("Updated “{name}”. {who}"), undo })
}

/// Undo of an Update (its message's Undo, Ctrl+Z): the profile's file back byte for byte, with its old counts and
/// From: "Restored previous EQ for “X”", "Can't undo: “X” was deleted from Profiles", "Can't undo: “X” was modified
/// externally after the update" (X: its name now, or the one it was deleted with). Changes written live before the
/// update stay undone by one Undo changes. An error (read-only settings) is the box "Update the profile"'s words.
pub fn eq_restore_profile(s: &Studio, a: RestoreArgs) -> Result<String, CmdError> {
    let part = shell(s)?;
    let mut st = lock(&part.live);
    flush(s, &part, &mut st);
    let Some(u) = st.updates.get(&a.undo).cloned() else {
        return Err(CmdError::Missing { field: "undo".to_owned() });
    };
    let (now, why) = part.with_sw(s, |sw| {
        let now = sw.profile_name(&u.pid).unwrap_or_else(|| u.name.clone());
        (now, sw.restore_profile(&u.pid, &u.before))
    });
    let why = why.map_err(|e| words(e.to_string()))?;
    st.updates.remove(&a.undo);
    if why == Restore::Done
        && let Some(live) = st.live.as_mut().filter(|l| l.pid == u.pid)
    {
        live.text = String::new();
        live.before.written = u.before.raw.clone().unwrap_or_default();
    }
    Ok(why.words(&now).unwrap_or_else(|| format!("Restored previous EQ for “{now}”")))
}

/// Undo changes (EQ-LIVE-03): the profile's file as it was before the first change written, byte for byte:
/// "Restored previous EQ for “X”", "Can't undo: “X” was deleted from Profiles", "Can't undo: “X” was modified
/// externally" (X: its name now, or the one it was deleted with: 1.7.17 said "EQ" then). An error is the box "Undo
/// changes"'s words.
pub fn eq_live_undo(s: &Studio, a: LiveUndoArgs) -> Result<LiveUndone, CmdError> {
    let part = shell(s)?;
    let mut st = lock(&part.live);
    st.pending = None;
    let Some(live) = a.shown.as_deref().and_then(|id| st.live_of(id)).cloned() else {
        return Ok(LiveUndone { words: String::new(), done: false });
    };
    let (name, why) = part.with_sw(s, |sw| {
        let name = sw.profile_name(&live.pid).unwrap_or_else(|| live.name.clone());
        (name, sw.restore_profile(&live.pid, &live.before))
    });
    let why = why.map_err(|e| words(e.to_string()))?;
    st.live = None;
    let words = match why {
        Restore::Done => format!("Restored previous EQ for “{name}”"),
        Restore::Deleted => format!("Can't undo: “{name}” was deleted from Profiles"),
        Restore::Changed => format!("Can't undo: “{name}” was modified externally"),
    };
    // (the page puts the filters back too: the next edit is a change of those)
    if why == Restore::Done {
        st.newest = live.start.map(|start| {
            st.calm.insert(live.id.clone(), start.clone());
            (live.id, start)
        });
    }
    Ok(LiveUndone { words, done: why == Restore::Done })
}

/// eq_use_menu, eq_use_on_device, eq_update_profile, eq_restore_profile, eq_live_undo and the event live-edit: rows of
/// result.rs's tables (Your result's part of the page).
pub const EQ_USE_MENU: Command = Command::new::<UseMenuArgs, UseMenu>("eq_use_menu");
pub const EQ_USE_ON_DEVICE: Command = Command::new::<UseArgs, UsedOn>("eq_use_on_device");
pub const EQ_UPDATE_PROFILE: Command = Command::new::<UpdateArgs, Updated>("eq_update_profile");
pub const EQ_RESTORE_PROFILE: Command = Command::new::<RestoreArgs, String>("eq_restore_profile");
pub const EQ_LIVE_UNDO: Command = Command::new::<LiveUndoArgs, LiveUndone>("eq_live_undo");
pub const LIVE_EDIT: Event = Event::new::<LiveSaid>("live-edit");
