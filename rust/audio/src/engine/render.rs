//! The audio side: what makes each block of sound on the sound card's thread (ui\audio.py's Engine.render). It
//! never waits on a lock, and it neither allocates nor frees memory (Windows' heap takes a lock inside): the engine
//! prepares every change whole on its own thread and hands it over through a queue that never waits (ring.rs), and the
//! renderer hands back, through another, everything it lets go, for the engine to free. The volume, the tone's
//! frequency and Stop's fade-out are plain atomic numbers that it reads at each block.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::filters::{self, Section, State};
use super::ring::{Reader, Writer};
use super::{Change, Frames, Kind, Shared, VersionSet};

/// The frames worked out at once (the renderer's own buffers; a longer block is made in parts, as one block).
pub(super) const PART: usize = 256;

/// A version as the renderer plays it.
#[derive(Default)]
pub(super) struct Slot {
    pub id: u32,
    /// its filters' number (a version whose filters changed gets a new one)
    pub generation: u64,
    pub sections: Vec<Section>,
    pub states: Vec<State>,
    /// its gain when chosen (linear)
    pub gain: f64,
    /// its gain at the end of the last block (where the next one starts)
    pub now: f64,
    /// a version that changed or went: heard until the end of the next block, then silent
    pub fading: bool,
    /// false: an empty place (a version taken from here), or a fading version that went silent
    pub alive: bool,
}

/// The renderer: the sound card's thread calls `render` for each block. Made by the `Engine`, which keeps it (and
/// renders with it) while no sound card plays.
pub struct Renderer {
    pub(super) rate: f64,
    pub(super) shared: Arc<Shared>,
    pub(super) changes: Reader<Box<Change>>,
    pub(super) back: Writer<Box<Change>>,
    pub(super) slots: Vec<Slot>,
    pub(super) active: u32,
    pub(super) kind: Option<Kind>,
    pub(super) source: Option<Arc<Frames>>,
    pub(super) serial: u64,
    /// where the source is (its next frame)
    pub(super) pos: usize,
    /// frames played since the source was set (where the sweep is)
    pub(super) played: u64,
    pub(super) tone_phase: f64,
    pub(super) tone_level: f64,
    /// the volume as applied at the end of the last block (None: just started, no glide)
    pub(super) volume_now: Option<f64>,
    pub(super) buffers: Box<Buffers>,
}

/// The renderer's working buffers, made with it (by the engine).
pub(super) struct Buffers {
    pub source: [[f64; 2]; PART],
    pub mixed: [[f64; 2]; PART],
}

/// NumPy's linspace(0, 1, n)[i]: where frame i of a block is between the block's start and its end.
#[inline]
fn ramp(i: usize, n: usize) -> f64 {
    if n < 2 {
        0.0
    } else if i + 1 == n {
        1.0
    } else {
        i as f64 * (1.0 / (n - 1) as f64)
    }
}

impl Renderer {
    /// The next block of sound into `out`: stereo frames, left and right in turn (as the sound card takes them). The
    /// source goes through every version's filters; each version's gain glides over the block from where it was to
    /// where it should be (chosen: its gain; not chosen, changed or gone: 0); then the volume glides the same way.
    pub fn render(&mut self, out: &mut [f32]) {
        self.take_changes();
        let n = out.len() / 2;
        // (a block of no frames changes nothing: no glide jumps to its end; 1.7.17 stopped with an error on one)
        if n == 0 {
            return;
        }
        let tone_hz = f64::from_bits(self.shared.tone_hz.load(Ordering::Relaxed));
        let step = 2.0 * std::f64::consts::PI * tone_hz / self.rate;
        let (phase, level) = (self.tone_phase, self.tone_level);
        let fade_in = 0.01 * self.rate;
        let mute = self.shared.mute.load(Ordering::Acquire);
        let volume_db = f64::from_bits(self.shared.volume_db.load(Ordering::Relaxed));
        let volume = if mute { 0.0 } else { 10f64.powf(volume_db / 20.0) };
        let was = self.volume_now.unwrap_or(volume);
        let len = self.source.as_ref().map_or(0, |s| s.len());
        let mut start = 0;
        while start < n {
            let part = PART.min(n - start);
            let buffers = &mut *self.buffers;
            // the source (the tone made here: it fades in over 10 ms from where its level was, its phase goes on)
            for (j, x) in buffers.source.iter_mut().take(part).enumerate() {
                let k = (start + j) as f64;
                *x = match (self.kind, &self.source) {
                    (Some(Kind::Tone), _) => {
                        let lvl = level + (0.2 - level) * ((k + 1.0) / fade_in).min(1.0);
                        let v = f64::from((lvl * (phase + step * (k + 1.0)).sin()) as f32);
                        [v, v]
                    }
                    (_, Some(frames)) if len > 0 => {
                        let [l, r] = frames.get((self.pos + start + j) % len).copied().unwrap_or([0.0; 2]);
                        [f64::from(l), f64::from(r)]
                    }
                    _ => [0.0; 2],
                };
            }
            // every version through its filters all the time (a silent one too: a switch is instant), each heard at
            // its gain
            buffers.mixed.iter_mut().take(part).for_each(|m| *m = [0.0; 2]);
            for slot in self.slots.iter_mut().filter(|s| s.alive) {
                let want = if !slot.fading && slot.id == self.active { slot.gain } else { 0.0 };
                let (a, b) = (slot.now, want);
                let heard = a != 0.0 || b != 0.0;
                for (j, (x, m)) in buffers.source.iter().zip(buffers.mixed.iter_mut()).take(part).enumerate() {
                    let g = a + (b - a) * ramp(start + j, n);
                    for ear in 0..2 {
                        let y = filters::run(&slot.sections, &mut slot.states, ear, x[ear]);
                        if heard {
                            m[ear] += y * g;
                        }
                    }
                }
            }
            // the volume, last
            for (j, (m, o)) in buffers.mixed.iter().zip(out[2 * start..].as_chunks_mut::<2>().0).take(part).enumerate()
            {
                let v = was + (volume - was) * ramp(start + j, n);
                o[0] = (m[0] * v) as f32;
                o[1] = (m[1] * v) as f32;
            }
            start += part;
        }
        for slot in self.slots.iter_mut().filter(|s| s.alive) {
            slot.now = if !slot.fading && slot.id == self.active { slot.gain } else { 0.0 };
            // (faded out: gone; its memory goes back to the engine with the next change of versions)
            if slot.fading && slot.now == 0.0 {
                slot.alive = false;
            }
        }
        if self.kind == Some(Kind::Tone) {
            let last = n as f64;
            self.tone_phase = (phase + step * last).rem_euclid(2.0 * std::f64::consts::PI);
            self.tone_level = level + (0.2 - level) * (last / fade_in).min(1.0);
        }
        if len > 0 && self.kind != Some(Kind::Tone) {
            self.pos = (self.pos + n) % len;
        }
        self.played += n as u64;
        self.shared.publish_position(self.serial, self.played);
        self.volume_now = Some(volume);
        if mute {
            self.shared.faded.store(true, Ordering::Release);
        }
    }

    /// The changes the engine sent, in order, each handed back once applied (only while there is room to hand it
    /// back: one that waits is applied at the next block).
    pub(super) fn take_changes(&mut self) {
        while self.back.has_room() {
            let Some(mut change) = self.changes.pop() else { break };
            self.apply(&mut change);
            // (room was there, and only this side writes: the change can't come back here)
            let _ = self.back.push(change);
        }
    }

    fn apply(&mut self, change: &mut Change) {
        match change {
            Change::Versions(set) => self.take_versions(set),
            Change::Gains(gains) => {
                for slot in self.slots.iter_mut().filter(|s| s.alive && !s.fading) {
                    if let Some(&(_, gain)) = gains.iter().find(|(id, _)| *id == slot.id) {
                        slot.gain = gain;
                    }
                }
            }
            Change::Active(id) => self.active = *id,
            Change::Source { kind, frames, serial } => {
                std::mem::swap(&mut self.source, frames);
                self.kind = *kind;
                self.serial = *serial;
                self.pos = 0;
                self.played = 0;
                self.shared.publish_position(self.serial, 0);
            }
        }
    }

    /// The new versions, in their order: one whose filters didn't change goes on as it is; a changed one starts from
    /// its new filters (with its filters' state when it has as many) while the old one fades over the next block; a
    /// version that went fades too (1.7.17's set_versions). The new list is the one the engine made with room for
    /// all of them; the old list goes back to the engine with what it still holds.
    fn take_versions(&mut self, set: &mut VersionSet) {
        let mut old = std::mem::replace(&mut self.slots, std::mem::take(&mut set.slots));
        for spec in &mut set.specs {
            let found = old.iter().position(|s| s.alive && !s.fading && s.id == spec.id);
            let mut slot = match found {
                Some(i) if old[i].generation == spec.generation => std::mem::take(&mut old[i]),
                _ => {
                    let Some(mut fresh) = spec.fresh.take() else { continue };
                    if let Some(i) = found
                        && old[i].states.len() == fresh.states.len()
                    {
                        fresh.states.copy_from_slice(&old[i].states);
                    }
                    fresh
                }
            };
            slot.gain = spec.gain;
            self.keep(slot, &mut old);
        }
        // (heard still: a version fading from the change before this block, and the versions changed or gone)
        for fading in [true, false] {
            for i in 0..old.len() {
                if old[i].alive && old[i].fading == fading && old[i].now != 0.0 {
                    let mut slot = std::mem::take(&mut old[i]);
                    slot.fading = true;
                    self.keep(slot, &mut old);
                }
            }
        }
        set.slots = old;
    }

    /// A slot into the list, inside the room the engine made for it. The engine makes room for every new version and
    /// more fading ones than there can be (only the version heard last fades); were there more, the slot would go,
    /// silent, into the empty place its taking left in the old list, which goes back to the engine: nothing is
    /// allocated or freed here.
    fn keep(&mut self, mut slot: Slot, old: &mut [Slot]) {
        if self.slots.len() < self.slots.capacity() {
            self.slots.push(slot);
        } else if let Some(place) = old.iter_mut().find(|s| !s.alive && s.sections.capacity() == 0) {
            slot.alive = false;
            *place = slot;
        }
    }
}
