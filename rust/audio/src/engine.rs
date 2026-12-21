//! Listen's sound engine (ui\audio.py's Engine and the sound part of ui\listen.py), in two sides:
//!
//! - the `Engine`, on the app's own threads (a command's): the versions (EQ off, the Selected EQ, the EQs to compare)
//!   with their filters and levels, the version chosen, Same level, the volume, the tone's frequency, the sound
//!   playing, the made sounds kept, and the marker frequency. Every change is worked out whole here (the filters'
//!   biquads, the loudness of each version, the gains);
//! - the `Renderer`, on the sound card's thread: the next block of sound from the changes it was handed. It never
//!   waits on a lock, and neither allocates nor frees memory (render.rs).
//!
//! Between them: a queue each way that never waits (ring.rs): the changes go to the renderer, and come back with
//! what the renderer let go, to be freed here. The volume, the tone's frequency and Stop's fade-out are atomic
//! numbers. While no sound card plays, the engine keeps the renderer and hands it each change at once, so
//! `Engine::render` makes the same sound without a card (the checks) through the same code.
//!
//! What it plays (1.7.17's rules): every version through its own filters all the time, so a switch is instant and
//! fades over one block; a version whose filters change crossfades from its old filters to its new ones over one
//! block (with its filters' state when it has as many); Same level puts every version at the same loudness (eqtext's
//! measure: A-weighted pink noise, of the filters the card plays: the owner, 2026-12-21), then one shared cut so none
//! can clip, and without it each version is turned down by its own highest boost; the volume (-60 to 0 dB) comes last
//! and glides over one block.

mod filters;
mod render;
mod ring;
pub mod sounds;
pub mod tone;

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use eqtext::{EqFilter, Levels, listen_levels};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use filters::{Section, filter, sections};
pub use render::Renderer;
use render::{Buffers, PART, Slot};
use ring::{Reader, Writer, ring};

/// A sound's frames at the engine's rate: [left, right] each.
pub type Frames = Vec<[f32; 2]>;

/// Listen's sounds, by the words the settings keep ("listen": {"src": …}).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Music,
    Pink,
    White,
    Sweep,
    Tone,
    File,
}

/// A sound to play: one of the app's (made at the engine's rate the first time, then kept) or your audio file's
/// frames (already at the engine's rate).
#[derive(Clone, Debug)]
pub enum Source {
    Music,
    Pink,
    White,
    Sweep,
    Tone,
    File(Arc<Frames>),
}

impl Source {
    pub fn kind(&self) -> Kind {
        match self {
            Source::Music => Kind::Music,
            Source::Pink => Kind::Pink,
            Source::White => Kind::White,
            Source::Sweep => Kind::Sweep,
            Source::Tone => Kind::Tone,
            Source::File(_) => Kind::File,
        }
    }
}

/// A version to hear: its key ("off", "sel", an EQ to compare's) and its filters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Version {
    pub key: String,
    pub filters: Vec<EqFilter>,
}

/// A version's level: the gain it plays at, in dB (its button's tooltip: "Level -3.2 dB").
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct VersionLevel {
    pub key: String,
    pub db: f64,
}

/// The numbers both sides read without a lock.
pub(crate) struct Shared {
    volume_db: AtomicU64,
    tone_hz: AtomicU64,
    /// Stop's fade-out asked: the volume goes to 0 over the next block
    mute: AtomicBool,
    /// a block faded out since then
    faded: AtomicBool,
    /// the source's number (high 16 bits) and the frames played since it was set (low 48 bits)
    position: AtomicU64,
}

const PLAYED_BITS: u32 = 48;

impl Shared {
    fn new(volume_db: f64, tone_hz: f64) -> Shared {
        Shared {
            volume_db: AtomicU64::new(volume_db.to_bits()),
            tone_hz: AtomicU64::new(tone_hz.to_bits()),
            mute: AtomicBool::new(false),
            faded: AtomicBool::new(false),
            position: AtomicU64::new(0),
        }
    }

    fn publish_position(&self, serial: u64, played: u64) {
        let packed = (serial << PLAYED_BITS) | (played & ((1 << PLAYED_BITS) - 1));
        self.position.store(packed, Ordering::Release);
    }

    /// The frames played of the source with this number (0 when the renderer hasn't started it yet).
    fn played(&self, serial: u64) -> u64 {
        let packed = self.position.load(Ordering::Acquire);
        if packed >> PLAYED_BITS == serial & 0xFFFF { packed & ((1 << PLAYED_BITS) - 1) } else { 0 }
    }
}

/// A change for the renderer, made whole by the engine. It comes back once applied, holding what the renderer let go.
pub(crate) enum Change {
    Versions(VersionSet),
    /// (version id, gain) of every version
    Gains(Vec<(u32, f64)>),
    Active(u32),
    Source {
        kind: Option<Kind>,
        frames: Option<Arc<Frames>>,
        serial: u64,
    },
}

pub(crate) struct VersionSet {
    specs: Vec<Spec>,
    /// the renderer's new list, empty, with room for every version and the fading ones; the old list comes back here
    slots: Vec<Slot>,
}

/// A version as the renderer is to play it.
pub(crate) struct Spec {
    id: u32,
    generation: u64,
    gain: f64,
    /// the version made anew (for a changed version, and for one the renderer doesn't have)
    fresh: Option<Slot>,
}

/// A version as the engine keeps it.
#[derive(Clone)]
struct Kept {
    key: String,
    id: u32,
    filters: Vec<EqFilter>,
    generation: u64,
    sections: Vec<Section>,
    levels: Levels,
    gain_db: f64,
}

impl Kept {
    fn gain(&self) -> f64 {
        10f64.powf(self.gain_db / 20.0)
    }

    fn slot(&self) -> Slot {
        Slot {
            id: self.id,
            generation: self.generation,
            sections: self.sections.clone(),
            states: vec![[[0.0; 2]; 2]; self.sections.len()],
            gain: self.gain(),
            now: 0.0,
            fading: false,
            alive: true,
        }
    }
}

/// The room for changes waiting for the renderer (it takes them at each block; a page sends at most one edit every
/// 30 ms, so the queue holds seconds of changes).
const QUEUE: usize = 256;
/// The renderer's room for versions fading out, past the new versions (only the version heard last can be fading).
const FADING_ROOM: usize = 4;

/// The sounds made at the engine's rate, kept (1.7.17 kept them for the page's life).
#[derive(Default)]
struct Made {
    music: Option<Arc<Frames>>,
    pink: Option<Arc<Frames>>,
    white: Option<Arc<Frames>>,
    sweep: Option<Arc<Frames>>,
}

/// Listen's engine: see the module's words.
pub struct Engine {
    rate: f64,
    shared: Arc<Shared>,
    changes: Writer<Box<Change>>,
    back: Reader<Box<Change>>,
    /// changes the queue had no room for (a sound card that stopped asking for blocks), sent first next time
    waiting: VecDeque<Box<Change>>,
    /// the renderer, while no sound card plays it
    renderer: Option<Renderer>,
    keys: Vec<String>,
    versions: Vec<Kept>,
    generation: u64,
    active: String,
    level_match: bool,
    volume_db: f64,
    tone_hz: f64,
    kind: Option<Kind>,
    frames: Option<Arc<Frames>>,
    serial: u64,
    made: Made,
}

impl Engine {
    /// An engine at the sound card's rate (48 kHz when the rate given isn't one): no versions yet, EQ off chosen, Same
    /// level on, the volume at -24 dB, the tone at 1 kHz, no sound.
    pub fn new(rate: f64) -> Engine {
        let rate = if rate.is_finite() && rate > 0.0 { rate } else { 48000.0 };
        let (changes, _) = ring(2);
        let (_, back) = ring(2);
        let mut engine = Engine {
            rate,
            shared: Arc::new(Shared::new(-24.0, 1000.0)),
            changes,
            back,
            waiting: VecDeque::new(),
            renderer: None,
            keys: Vec::new(),
            versions: Vec::new(),
            generation: 0,
            active: "off".to_owned(),
            level_match: true,
            volume_db: -24.0,
            tone_hz: 1000.0,
            kind: None,
            frames: None,
            serial: 0,
            made: Made::default(),
        };
        let renderer = engine.new_renderer();
        engine.renderer = Some(renderer);
        engine
    }

    /// The sound card's rate everything is made at.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// The versions to hear, in order. A version whose filters are the same as before plays on as it is; a changed
    /// one crossfades to its new filters over the next block; one that went fades out.
    pub fn set_versions(&mut self, versions: &[Version]) {
        let mut kept = Vec::with_capacity(versions.len());
        for v in versions {
            let id = self.id_of(&v.key);
            let before = self.versions.iter().find(|k| k.id == id && filters::same(&k.filters, &v.filters));
            let k = match before {
                Some(k) => k.clone(),
                None => {
                    self.generation += 1;
                    Kept {
                        key: v.key.clone(),
                        id,
                        filters: v.filters.clone(),
                        generation: self.generation,
                        sections: sections(&v.filters, self.rate),
                        levels: listen_levels(&filters::heard(&v.filters, self.rate), self.rate),
                        gain_db: 0.0,
                    }
                }
            };
            kept.push(k);
        }
        self.versions = kept;
        self.update_gains();
        let specs = self
            .versions
            .iter()
            .map(|k| Spec { id: k.id, generation: k.generation, gain: k.gain(), fresh: Some(k.slot()) })
            .collect();
        let slots = Vec::with_capacity(self.versions.len() + FADING_ROOM);
        self.send(Change::Versions(VersionSet { specs, slots }));
    }

    /// The version heard, by its key (a key that isn't a version's: none heard). The switch fades over one block.
    pub fn set_active(&mut self, key: &str) {
        self.active = key.to_owned();
        let id = self.id_of(key);
        self.send(Change::Active(id));
    }

    pub fn active(&self) -> &str {
        &self.active
    }

    /// Same level on or off: every version's gain worked out again (the one heard glides to its new gain).
    pub fn set_level_match(&mut self, on: bool) {
        self.level_match = on;
        self.update_gains();
        let gains = self.versions.iter().map(|k| (k.id, k.gain())).collect();
        self.send(Change::Gains(gains));
    }

    pub fn level_match(&self) -> bool {
        self.level_match
    }

    /// The volume in dB (Listen's slider: -60 to 0), applied last; a change glides over one block.
    pub fn set_volume_db(&mut self, db: f64) {
        self.volume_db = db;
        self.shared.volume_db.store(db.to_bits(), Ordering::Relaxed);
    }

    pub fn volume_db(&self) -> f64 {
        self.volume_db
    }

    /// The tone's frequency, followed from the next block on, without a click (its phase goes on).
    pub fn set_tone_hz(&mut self, hz: f64) {
        self.tone_hz = hz;
        self.shared.tone_hz.store(hz.to_bits(), Ordering::Relaxed);
    }

    pub fn tone_hz(&self) -> f64 {
        self.tone_hz
    }

    /// The sound to play, from its start, at the next block (with no fade, as in 1.7.17). The app's sounds are made
    /// the first time they are asked for, at the engine's rate, and kept.
    pub fn set_source(&mut self, source: Source) {
        let rate = self.rate;
        let made = |place: &mut Option<Arc<Frames>>, make: &dyn Fn() -> Frames| {
            Some(Arc::clone(place.get_or_insert_with(|| Arc::new(make()))))
        };
        let frames = match &source {
            Source::Music => made(&mut self.made.music, &|| sounds::music(rate)),
            Source::Pink => made(&mut self.made.pink, &|| sounds::noise(rate, true)),
            Source::White => made(&mut self.made.white, &|| sounds::noise(rate, false)),
            Source::Sweep => made(&mut self.made.sweep, &|| sounds::sweep(rate)),
            Source::Tone => None,
            Source::File(frames) => Some(Arc::clone(frames)),
        };
        self.kind = Some(source.kind());
        self.frames = frames.clone();
        self.serial = (self.serial + 1) & 0xFFFF;
        self.send(Change::Source { kind: self.kind, frames, serial: self.serial });
    }

    /// The sound set to play (None before the first).
    pub fn kind(&self) -> Option<Kind> {
        self.kind
    }

    /// The frames of the sound set to play (None for the tone, and before the first sound).
    pub fn sound(&self) -> Option<&Arc<Frames>> {
        self.frames.as_ref()
    }

    /// Each version's level: the gain it plays at, in dB.
    pub fn levels(&self) -> Vec<VersionLevel> {
        self.versions.iter().map(|k| VersionLevel { key: k.key.clone(), db: k.gain_db }).collect()
    }

    /// The frequency playing, for the graph's marker: the tone's, or where the sweep is (None in its silence and for
    /// the other sounds). Whether anything plays is the caller's to know.
    pub fn marker_hz(&self) -> Option<f64> {
        match self.kind {
            Some(Kind::Tone) => Some(self.tone_hz),
            Some(Kind::Sweep) => sounds::sweep_hz(self.shared.played(self.serial), self.rate),
            _ => None,
        }
    }

    /// The next frames of sound without a sound card (for checks). While a sound card has the renderer, silence.
    pub fn render(&mut self, frames: usize) -> Frames {
        let mut out = vec![[0.0f32; 2]; frames];
        if let Some(r) = self.renderer.as_mut() {
            r.render(out.as_flattened_mut());
        }
        self.collect();
        out
    }

    /// How many versions are still fading out (none after the block that faded them).
    pub fn fading(&self) -> usize {
        self.renderer.as_ref().map_or(0, |r| r.slots.iter().filter(|s| s.alive && s.fading).count())
    }

    /// Stop's fade-out: the volume goes to 0 over the next block (`faded` says when it has).
    pub fn fade_out(&self) {
        self.shared.faded.store(false, Ordering::Release);
        self.shared.mute.store(true, Ordering::Release);
    }

    /// Whether a block faded out since `fade_out`.
    pub fn faded(&self) -> bool {
        self.shared.faded.load(Ordering::Acquire)
    }

    /// The renderer, for a sound card's thread to call. When it never came back from the last sound card (that one
    /// failed), a new one is made from the engine's state, and that one gets the changes from now on.
    pub fn take_renderer(&mut self) -> Renderer {
        match self.renderer.take() {
            Some(r) => r,
            None => self.new_renderer(),
        }
    }

    /// The renderer back from the sound card, once its sound stopped; then what Stop resets (`stopped`).
    pub fn give_back(&mut self, renderer: Renderer) {
        self.renderer = Some(renderer);
        self.flush();
        self.stopped();
    }

    /// What Stop resets once the sound stopped: the tone fades in again at the next Play, the volume starts there
    /// without a glide, and the fade-out ends.
    pub fn stopped(&mut self) {
        if let Some(r) = self.renderer.as_mut() {
            r.tone_level = 0.0;
            r.volume_now = None;
        }
        self.shared.mute.store(false, Ordering::Release);
        self.shared.faded.store(false, Ordering::Release);
    }

    /// The id of a version's key (the same for the engine's life).
    fn id_of(&mut self, key: &str) -> u32 {
        let at = self.keys.iter().position(|k| k == key).unwrap_or_else(|| {
            self.keys.push(key.to_owned());
            self.keys.len() - 1
        });
        at as u32
    }

    /// Every version's gain (1.7.17's _update_gains): with Same level, each at the same loudness, then one shared cut
    /// so that none can clip; without, each turned down by its own highest boost.
    fn update_gains(&mut self) {
        let cut = self.versions.iter().map(|k| k.levels.loud - k.levels.peak).fold(f64::INFINITY, f64::min);
        for k in &mut self.versions {
            k.gain_db = if self.level_match { -k.levels.loud + cut } else { -k.levels.peak };
        }
    }

    /// A change to the renderer: through the queue, in order, after any that waited; at once when the engine has the
    /// renderer. When as many changes wait as the queue holds (a sound card that stopped asking for blocks), the older
    /// ones of the same kind go: each kind of change is whole in itself, so the newest of each gives the same sound.
    fn send(&mut self, change: Change) {
        if self.waiting.len() >= QUEUE {
            let kind = std::mem::discriminant(&change);
            self.waiting.retain(|c| std::mem::discriminant(&**c) != kind);
        }
        self.waiting.push_back(Box::new(change));
        self.flush();
    }

    /// How many changes wait for room in the queue (for checks).
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Changes that waited for room in the queue handed to the renderer, and what it handed back freed. Each change
    /// does this; a caller that stops making changes while a sound card plays calls it now and then (the marker's
    /// poll), so that no change waits for the next one.
    pub fn flush(&mut self) {
        loop {
            self.collect();
            while let Some(c) = self.waiting.pop_front() {
                if let Err(c) = self.changes.push(c) {
                    self.waiting.push_front(c);
                    break;
                }
            }
            match self.renderer.as_mut() {
                Some(r) => r.take_changes(),
                None => break,
            }
            if self.waiting.is_empty() {
                self.collect();
                break;
            }
        }
    }

    /// What the renderer handed back, freed here.
    fn collect(&mut self) {
        while let Some(change) = self.back.pop() {
            drop(change);
        }
    }

    /// A renderer made from the engine's state, with queues of its own (the engine's ends replaced).
    fn new_renderer(&mut self) -> Renderer {
        let (changes, from_engine) = ring(QUEUE);
        let (to_engine, back) = ring(QUEUE);
        self.changes = changes;
        self.back = back;
        self.waiting.clear();
        self.shared = Arc::new(Shared::new(self.volume_db, self.tone_hz));
        let mut slots = Vec::with_capacity(self.versions.len() + FADING_ROOM);
        slots.extend(self.versions.iter().map(Kept::slot));
        let active = self.id_of(&self.active.clone());
        Renderer {
            rate: self.rate,
            shared: Arc::clone(&self.shared),
            changes: from_engine,
            back: to_engine,
            slots,
            active,
            kind: self.kind,
            source: self.frames.clone(),
            serial: self.serial,
            pos: 0,
            played: 0,
            tone_phase: 0.0,
            tone_level: 0.0,
            volume_now: None,
            buffers: Box::new(Buffers { source: [[0.0; 2]; PART], mixed: [[0.0; 2]; PART] }),
        }
    }
}
