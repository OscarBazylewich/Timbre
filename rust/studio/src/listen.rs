//! Listen (plan 2.6; service.py's /api/listen routes, listen.py's sound part): your EQs to compare, one list per IEM
//! or headphone; the sound (the test sounds or your audio file through each version's own filters: EQ off, the
//! Selected EQ, the EQs to compare); and the playing device's own EQ that Listen warns of.
//!
//! The sound is one engine and one output for the app (`Sound`). The Studio starts with the silent stand-in, which
//! opens no device: the app puts `Sound::new(Output::device())` at start (tests never do). While a stream is open, a
//! poll every 100 ms sends the graph's marker (`audio-marker`) and closes a stream that stopped by itself
//! (`audio-state`). Stop waits for its fade (up to about 0.28 s): never on the window's thread.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use audio::device::{FALLBACK_RATE, Output, StandIn};
use audio::engine::tone;
use audio::files::Choices;
use audio::{Engine, Frames, Kind as SoundKind, Source, Version, VersionLevel};
use base::pyjson::Value;
use eqtext::EqFilter;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{Edit, EditFollower, LiveWrite, Studio, args, lock, words};
use crate::eq_windows::send;

// ---------------------------------------------------------------- your EQs to compare

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct ListenArgs {
    /// The IEM or headphone (the measurement's device name).
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub device: Option<Value>,
    /// listen_save: the whole list as it now is.
    #[serde(default)]
    #[ts(optional, type = "Array<Record<string, unknown>>")]
    pub eqs: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct ListenList {
    /// Each EQ: key, name, note, filters, shown, color, added, and engine for a graphic EQ.
    #[ts(type = "Array<Record<string, unknown>>")]
    pub eqs: Vec<Value>,
    /// The most EQs a list holds.
    pub max: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct ListenSaved {
    #[ts(type = "Array<Record<string, unknown>>")]
    pub eqs: Vec<Value>,
}

/// An IEM's EQs to compare, each checked as a saved one is ("Missing device" when none is named).
pub fn listen_list(s: &Studio, a: ListenArgs) -> Result<ListenList, CmdError> {
    let device = args::text(a.device.as_ref(), "device")?;
    Ok(ListenList { eqs: s.store.listening.get(&device)?, max: store::listening::MAX_EQS })
}

/// An IEM's EQs to compare saved as the page now has them, checked and cleaned; the list as kept ("Limit of 12 EQs per
/// headphone or IEM reached. Remove one first.", "EQ list is missing").
pub fn listen_save(s: &Studio, a: ListenArgs) -> Result<ListenSaved, CmdError> {
    let device = args::text(a.device.as_ref(), "device")?;
    Ok(ListenSaved { eqs: s.store.listening.put(&device, a.eqs.as_ref().unwrap_or(&Value::Null))? })
}

// ---------------------------------------------------------------- the sound

/// Listen's sound, one for the app: the output, the engine (made at the card's rate at the first Play or file), the
/// versions as last set or edited, your audio file, and the choices of a file (a second chosen while one is read wins).
pub struct Sound {
    state: Mutex<Playing>,
    /// How often Stop was asked for: a Play that still makes its sound then doesn't start it.
    stops: AtomicU64,
    choices: Choices,
}

struct Playing {
    output: Output,
    engine: Option<Engine>,
    /// What was set before the engine was made (it is made at the first Play or file, as 1.7.17 asked the card's rate
    /// then), but the versions, which are only in `versions`: an edit of the EQ changes them there.
    waiting: Wanted,
    versions: Vec<Version>,
    file: Option<Arc<Frames>>,
    /// Your audio file is the sound chosen, but none is read yet: the next one read is set as the sound.
    file_waits: bool,
    polling: bool,
    /// The marker's frequency as last sent.
    marker: Option<f64>,
}

impl Sound {
    /// Listen's sound through this output: `Output::device()` in the app, `Output::stand_in` in tests.
    pub fn new(output: Output) -> Sound {
        Sound {
            stops: AtomicU64::new(0),
            state: Mutex::new(Playing {
                output,
                engine: None,
                waiting: Wanted::default(),
                versions: Vec::new(),
                file: None,
                file_waits: false,
                polling: false,
                marker: None,
            }),
            choices: Choices::default(),
        }
    }
}

/// The app's sound: the silent stand-in until the app puts the device's.
pub fn sound(s: &Studio) -> Arc<Sound> {
    s.part(|_| Sound::new(Output::stand_in(StandIn::default())))
}

/// What Play and the card's changes set, each part only when given.
#[derive(Clone, Debug, Default, PartialEq)]
struct Wanted {
    source: Option<SoundKind>,
    versions: Option<Vec<Version>>,
    chosen: Option<String>,
    volume: Option<f64>,
    same_level: Option<bool>,
    tone_hz: Option<f64>,
}

impl Wanted {
    /// `later` on top of this.
    fn and(self, later: Wanted) -> Wanted {
        Wanted {
            source: later.source.or(self.source),
            versions: later.versions.or(self.versions),
            chosen: later.chosen.or(self.chosen),
            volume: later.volume.or(self.volume),
            same_level: later.same_level.or(self.same_level),
            tone_hz: later.tone_hz.or(self.tone_hz),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct AudioArgs {
    /// The sound: music, pink, white, sweep, tone, or file (your audio file, read first with audio_open_file).
    #[serde(default)]
    #[ts(optional, type = "\"music\" | \"pink\" | \"white\" | \"sweep\" | \"tone\" | \"file\"")]
    pub source: Option<Value>,
    /// The versions to hear, in order: "off", "sel", then each EQ to compare's key, each with its filters.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<Version>>")]
    pub versions: Option<Value>,
    /// The version heard, by its key.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub chosen: Option<Value>,
    /// The volume in dB, -60 to 0.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub volume: Option<Value>,
    /// Same level.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub same_level: Option<Value>,
    /// The tone's frequency in Hz; one the sound card can't play is moved to the nearest it plays (`tone_hz` and
    /// `tone_top` of the answer).
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub tone_hz: Option<Value>,
}

fn wanted(a: AudioArgs) -> Result<Wanted, CmdError> {
    let missing = |field: &str| CmdError::Missing { field: field.to_owned() };
    let number = |v: Option<Value>| v.as_ref().and_then(eqset::py::as_f64).filter(|x| x.is_finite());
    let source = match a.source {
        None | Some(Value::Null) => None,
        Some(v) => Some(base::pyjson::from_value::<SoundKind>(v).map_err(|_| missing("source"))?),
    };
    let versions = match a.versions {
        None | Some(Value::Null) => None,
        Some(v) => Some(base::pyjson::from_value::<Vec<Version>>(v).map_err(|_| missing("versions"))?),
    };
    Ok(Wanted {
        source,
        versions,
        chosen: a.chosen.as_ref().and_then(Value::as_str).map(str::to_owned),
        volume: number(a.volume).map(|db| db.clamp(-60.0, 0.0)),
        same_level: a.same_level.as_ref().and_then(Value::as_bool),
        tone_hz: number(a.tone_hz).filter(|hz| *hz > 0.0),
    })
}

/// The levels of each version, as their buttons' tooltips say them ("Level -3.2 dB"), and the tone within what the
/// sound card plays, for the tone row.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Levels {
    pub levels: Vec<VersionLevel>,
    /// The tone's frequency as it plays, in Hz (1000 until one is set).
    pub tone_hz: f64,
    /// The highest tone the card plays, in Hz: half its rate less 1, at most 20000. From and To are used up to it (the
    /// slider moves between them). As for a card of 48 kHz until the first Play or file, which asks the card its rate;
    /// the same from then on.
    pub tone_top: f64,
}

/// A tone within what a card of this rate plays (listen.py's tone_range with From and To at their widest), and the
/// highest it plays.
fn tone_within(hz: f64, rate: f64) -> (f64, f64) {
    let (lowest, top) = tone::range(20.0, 20000.0, rate);
    (hz.clamp(lowest, top), top)
}

impl Playing {
    /// The engine, made at the card's rate (asked once) with what was set before it.
    fn engine(&mut self) -> &mut Engine {
        if self.engine.is_none() {
            let mut e = Engine::new(f64::from(self.output.rate()));
            e.set_versions(&self.versions);
            self.engine = Some(e);
            let waiting = std::mem::take(&mut self.waiting);
            self.change(waiting);
        }
        self.engine.as_mut().unwrap_or_else(|| unreachable!("made just above"))
    }

    /// The answer to the card: the levels (none before the first Play or file) and the tone.
    fn answer(&self) -> Levels {
        let (hz, rate, levels) = match &self.engine {
            Some(e) => (e.tone_hz(), e.rate(), e.levels()),
            None => (self.waiting.tone_hz.unwrap_or(1000.0), f64::from(FALLBACK_RATE), Vec::new()),
        };
        let (tone_hz, tone_top) = tone_within(hz, rate);
        Levels { levels, tone_hz, tone_top }
    }

    /// The sound chosen: as last played or set, or your audio file while it waits for one to be read.
    fn chosen_sound(&mut self) -> Option<SoundKind> {
        // (the engine first: made here, it takes what was set before it)
        let kind = self.engine().kind();
        if self.file_waits { Some(SoundKind::File) } else { kind }
    }

    /// A sound as the engine takes it (your audio file with none read: "Missing file").
    fn source(&self, kind: SoundKind) -> Result<Source, CmdError> {
        Ok(match kind {
            SoundKind::Music => Source::Music,
            SoundKind::Pink => Source::Pink,
            SoundKind::White => Source::White,
            SoundKind::Sweep => Source::Sweep,
            SoundKind::Tone => Source::Tone,
            SoundKind::File => {
                Source::File(self.file.clone().ok_or_else(|| CmdError::Missing { field: "file".to_owned() })?)
            }
        })
    }

    /// The card's changes, set on the engine (made when there is none). Your audio file chosen with none read yet
    /// waits for one, and the sound set before goes on; everything else is set now.
    fn change(&mut self, w: Wanted) {
        let source = w.source.map(|kind| self.source(kind));
        let waits = matches!(source, Some(Err(_)));
        self.set(w, source.and_then(Result::ok), false);
        self.file_waits |= waits;
    }

    /// What is wanted, with its sound as the engine takes it, set on the engine (made when there is none). The sound
    /// already set goes on where it is, unless `from_start` (Play: a sound starts from its start each time).
    fn set(&mut self, w: Wanted, source: Option<Source>, from_start: bool) {
        if let Some(v) = &w.versions {
            self.versions = v.clone();
        }
        let e = self.engine();
        if let Some(v) = &w.versions {
            e.set_versions(v);
        }
        if let Some(c) = &w.chosen {
            e.set_active(c);
        }
        if let Some(on) = w.same_level {
            e.set_level_match(on);
        }
        if let Some(db) = w.volume {
            e.set_volume_db(db);
        }
        if let Some(hz) = w.tone_hz {
            e.set_tone_hz(tone_within(hz, e.rate()).0);
        }
        if let Some(source) = source {
            let same = e.kind() == Some(source.kind())
                && match &source {
                    Source::File(f) => e.sound().is_some_and(|now| Arc::ptr_eq(now, f)),
                    _ => true,
                };
            if from_start || !same {
                e.set_source(source);
            }
            self.file_waits = false;
        }
    }
}

/// Play (Engine.start, set_source, set_versions): the card's settings set, the sound from its start (made the first
/// time it plays: the music takes a moment, and the page shows "In progress…"), then the stream opened ("Couldn't open
/// playback device: …"). With no sound named, the last one. Already playing: the changes are heard at the next block.
pub fn audio_play(s: &Studio, a: AudioArgs) -> Result<Levels, CmdError> {
    let mut w = wanted(a)?;
    let snd = sound(s);
    let stops = snd.stops.load(Ordering::SeqCst);
    let (started, poll, answer) = {
        let mut st = lock(&snd.state);
        if w.source.is_none() {
            w.source = st.chosen_sound();
        }
        let kind = w.source.ok_or_else(|| CmdError::Missing { field: "source".to_owned() })?;
        // (refused here, before anything is set)
        let source = st.source(kind)?;
        st.set(w, Some(source), true);
        let Playing { output, engine, .. } = &mut *st;
        let mut started = false;
        if let Some(e) = engine.as_mut().filter(|_| snd.stops.load(Ordering::SeqCst) == stops) {
            // (a stream that stopped by itself since the last poll is closed first: it would keep Play from opening one)
            if let Some(why) = output.poll(e) {
                base::log::say(&format!("Listen's sound stopped by itself: {why}"));
            }
            started = !output.playing();
            output.play(e).map_err(words)?;
        }
        let poll = !std::mem::replace(&mut st.polling, true);
        (started, poll, st.answer())
    };
    if started {
        send(&*s.emit, "audio-state", &AudioState { playing: true, error: None });
    }
    if poll && !poll_while_open(Arc::downgrade(&snd), s.emit.clone()) {
        lock(&snd.state).polling = false;
        base::log::say("Listen's poll couldn't start");
    }
    Ok(answer)
}

/// The card's changes while it plays or not (the engine's setters): the levels of each version (none before the first
/// Play or file) and the tone. Your audio file chosen with none read yet isn't refused: the page asks for a file (audio_open_file),
/// which is then the sound.
pub fn audio_set(s: &Studio, a: AudioArgs) -> Result<Levels, CmdError> {
    let mut w = wanted(a)?;
    let snd = sound(s);
    let mut st = lock(&snd.state);
    if st.engine.is_none() {
        if let Some(v) = w.versions.take() {
            st.versions = v;
        }
        let waiting = std::mem::take(&mut st.waiting);
        st.waiting = waiting.and(w);
        return Ok(st.answer());
    }
    st.change(w);
    Ok(st.answer())
}

/// Stop (Engine.stop): the fade over one block, its wait (at most 0.25 s) and 30 ms more, then the stream closed.
pub fn audio_stop(s: &Studio) {
    let snd = sound(s);
    snd.stops.fetch_add(1, Ordering::SeqCst);
    let (was, marker) = {
        let mut st = lock(&snd.state);
        let was = st.output.playing();
        let Playing { output, engine, .. } = &mut *st;
        if let Some(e) = engine.as_mut() {
            output.stop(e);
        }
        (was, st.marker.take())
    };
    if was {
        send(&*s.emit, "audio-state", &AudioState { playing: false, error: None });
    }
    if marker.is_some() {
        send(&*s.emit, "audio-marker", &Marker { hz: None });
    }
}

/// The poll while a stream is open (100 ms, with the marker's): the marker's frequency when it moved, Play's button
/// back when the stream stopped by itself (its reason to the log), changes that waited for room handed on. It ends
/// with the stream, or with the Studio. False: its thread couldn't start.
fn poll_while_open(snd: Weak<Sound>, emit: Arc<dyn crate::eq::Emitter>) -> bool {
    let started = std::thread::Builder::new().name("Listen's poll".to_owned()).spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(100));
            let Some(snd) = snd.upgrade() else { return };
            let mut st = lock(&snd.state);
            let mut ended = None;
            if st.output.playing() {
                let Playing { output, engine, .. } = &mut *st;
                if let Some(e) = engine.as_mut() {
                    ended = output.poll(e);
                    e.flush();
                }
            }
            let open = st.output.playing();
            let hz = if open { st.engine.as_ref().and_then(Engine::marker_hz) } else { None };
            let moved = hz != st.marker;
            st.marker = hz;
            if !open {
                st.polling = false;
            }
            drop(st);
            if let Some(why) = &ended {
                base::log::say(&format!("Listen's sound stopped by itself: {why}"));
                send(&*emit, "audio-state", &AudioState { playing: false, error: None });
            }
            if moved {
                send(&*emit, "audio-marker", &Marker { hz });
            }
            if !open {
                return;
            }
        }
    });
    started.is_ok()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct FileArgs {
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub path: Option<Value>,
}

/// Your audio file read: the row's line ("<name> (N s, loops)", or "Couldn't read <name>. Use an MP3, FLAC, WAV, or
/// OGG file."), whether it can play, and its seconds.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct AudioFile {
    pub name: String,
    pub words: String,
    pub read: bool,
    pub seconds: Option<f64>,
}

/// Your audio file read whole at the card's rate (off the window's thread: a long file takes a moment). None: another
/// file was chosen meanwhile, and wins. While your audio file is the sound chosen, the new one is set as it, and plays
/// when a sound plays.
pub fn audio_open_file(s: &Studio, a: FileArgs) -> Result<Option<AudioFile>, CmdError> {
    let path = args::text(a.path.as_ref(), "path")?;
    let snd = sound(s);
    let choice = snd.choices.choose();
    let rate = lock(&snd.state).engine().rate();
    let Some(loaded) = choice.read(Path::new(&path), rate.round() as u32) else { return Ok(None) };
    let words = loaded.words(rate);
    match &loaded.sound {
        Ok(frames) => {
            let mut st = lock(&snd.state);
            if !choice.newest() {
                return Ok(None);
            }
            st.file = Some(frames.clone());
            if st.chosen_sound() == Some(SoundKind::File) {
                st.file_waits = false;
                st.engine().set_source(Source::File(frames.clone()));
            }
            Ok(Some(AudioFile { name: loaded.name, words, read: true, seconds: Some(frames.len() as f64 / rate) }))
        }
        // (only the reading's words: Loaded's Debug would print every frame)
        Err(why) => {
            base::log::say(&format!("Listen couldn't read {path}: {why}"));
            Ok(Some(AudioFile { name: loaded.name, words, read: false, seconds: None }))
        }
    }
}

/// The marker on Make an EQ's graph: the frequency a tone or the sweep plays, or none.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Marker {
    pub hz: Option<f64>,
}

/// The sound started or stopped (by Stop, or by itself: the device unplugged).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct AudioState {
    pub playing: bool,
    pub error: Option<String>,
}

// ---------------------------------------------------------------- the Selected EQ follows each edit (EW-L16)

/// Listen's Selected EQ ("sel") plays the EQ shown as it is edited (a handle dragged, a box): its filters crossfade
/// at the next block. Nothing to say back to eq_edit.
pub struct SelectedFollows;

/// A filter of the page's list as Listen plays it (one without its numbers is left out).
fn eq_filter(f: &Value) -> Option<EqFilter> {
    let num = |k: &str| f.get(k).and_then(eqset::py::as_f64);
    Some(EqFilter {
        kind: f.get("type").and_then(Value::as_str).unwrap_or("PK").to_owned(),
        freq: num("freq")?,
        gain: num("gain")?,
        q: num("q")?,
        enabled: f.get("enabled") != Some(&Value::Bool(false)),
    })
}

impl EditFollower for SelectedFollows {
    fn edited(&self, studio: &Studio, edit: &Edit) -> Option<LiveWrite> {
        let snd = sound(studio);
        let mut st = lock(&snd.state);
        let at = st.versions.iter().position(|v| v.key == "sel")?;
        st.versions[at].filters = edit.filters.iter().filter_map(eq_filter).collect();
        let versions = st.versions.clone();
        if let Some(e) = st.engine.as_mut() {
            e.set_versions(&versions);
        }
        None
    }
}

// ---------------------------------------------------------------- the playing device's own EQ (EW-L03, 04)

/// The playing device's own EQ while it is on: its words on Listen's warning bar, and the line Disable it says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct DeviceEq {
    /// The device's key (Disable it: sw_set_active with no profile).
    pub key: String,
    pub device: String,
    /// "<device> has “<profile>” active, which also affects the sound you hear in Listen. Disable it while comparing."
    pub words: String,
    /// "Turned off EQ for <device>. Re-enable it in Devices or the system tray." (the main window's line, 8 s)
    pub off_words: String,
}

/// render_device_eq: the playing device's EQ, unless it's off for now (the on/off hotkey) or can't play (APO's
/// config.txt has no AutoEQ Studio line, or APO isn't on the device).
pub fn device_eq_of(sw: &switcher::Switcher) -> Option<DeviceEq> {
    let (key, rec) = sw.playing();
    let (key, rec) = (key?, rec?);
    if sw.compare().is_some_and(|c| c.key == key) {
        return None;
    }
    let name = rec.get("active").and_then(Value::as_str).and_then(|pid| sw.profile_name(pid))?;
    if name.is_empty() || !sw.apo().includes_studio().unwrap_or(false) || sw.eq_blocked(key) {
        return None;
    }
    let device = switcher::shown(Some(rec));
    Some(DeviceEq {
        key: key.to_owned(),
        words: format!(
            "{device} has \u{201c}{name}\u{201d} active, which also affects the sound you hear in Listen. Disable it \
             while comparing."
        ),
        off_words: format!("Turned off EQ for {device}. Re-enable it in Devices or the system tray."),
        device,
    })
}

/// What Listen asks of the switcher: the playing device's own EQ (its owner gives it with `Studio::put`, from
/// `device_eq_of` on the switcher; without it, none).
pub trait PlayingEq: Send + Sync {
    fn device_eq(&self) -> Option<DeviceEq>;
}

/// The switcher as Listen asks it, kept in the Studio.
pub struct DeviceEqs(pub Arc<dyn PlayingEq>);

struct NoSwitcher;

impl PlayingEq for NoSwitcher {
    fn device_eq(&self) -> Option<DeviceEq> {
        None
    }
}

pub fn audio_device_eq(s: &Studio) -> Option<DeviceEq> {
    s.part(|_| DeviceEqs(Arc::new(NoSwitcher))).0.device_eq()
}

pub const COMMANDS: &[Command] = &[
    Command::new::<ListenArgs, ListenList>("listen_list"),
    Command::new::<ListenArgs, ListenSaved>("listen_save"),
    Command::new::<AudioArgs, Levels>("audio_play"),
    Command::new::<AudioArgs, Levels>("audio_set"),
    Command::new::<NoArgs, ()>("audio_stop"),
    Command::new::<FileArgs, Option<AudioFile>>("audio_open_file"),
    Command::new::<NoArgs, Option<DeviceEq>>("audio_device_eq"),
];

pub const EVENTS: &[Event] = &[Event::new::<Marker>("audio-marker"), Event::new::<AudioState>("audio-state")];
