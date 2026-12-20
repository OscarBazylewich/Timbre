//! The sound card's thread never waits (inventory 2 §4: 1.7.17's set_versions worked out filters and loudness while
//! holding the lock that the sound card's callback needed, so the sound could wait). Here the renderer runs on a
//! thread of its own, as on a sound card's, while the engine's side holds the engine's own lock the whole time and
//! changes everything the sound plays; every allocation and free on the renderer's thread is counted (Windows' heap
//! takes a lock inside). And the renderer's code holds no lock, wait, sleep or print.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use audio::engine::sounds::{self, Fixed};
use audio::{Engine, Source};
use common::{pk, rms_db, version};
use eqtext::EqFilter;
use testkit::checks;

/// The test binary's allocator: the system's, counting what the renderer's thread asks of it while it renders.
struct Counting;

thread_local! {
    static RENDERING: Cell<bool> = const { Cell::new(false) };
}
static ON_THE_SOUND_THREAD: AtomicUsize = AtomicUsize::new(0);

fn noted() {
    if RENDERING.try_with(Cell::get).unwrap_or(false) {
        ON_THE_SOUND_THREAD.fetch_add(1, Ordering::Relaxed);
    }
}

// SAFETY: each call is the system allocator's own, with the same arguments.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        noted();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        noted();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        noted();
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        noted();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// An EQ of n peaking filters around f (a new one at each step: each change crossfades).
fn eq(n: usize, f: f64, gain: f64) -> Vec<EqFilter> {
    (0..n).map(|i| pk(f * (1.5f64).powi(i as i32), gain - i as f64, 1.0 + i as f64 * 0.3)).collect()
}

#[test]
fn the_sound_card_s_thread_never_waits_and_never_allocates() {
    let mut c = checks();
    let rate = 48000.0;
    let engine = Arc::new(Mutex::new(Engine::new(rate)));
    let file = Arc::new(sounds::music_with(rate, &mut Fixed::default()));
    let renderer = {
        let mut e = engine.lock().expect("the engine");
        e.set_versions(&[version("off", &[]), version("sel", &eq(3, 200.0, 4.0))]);
        e.set_source(Source::Music);
        e.set_source(Source::Pink);
        e.set_source(Source::Sweep);
        e.set_active("sel");
        e.take_renderer()
    };
    let blocks = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicBool::new(false));
    let sound_card = {
        let (blocks, done) = (Arc::clone(&blocks), Arc::clone(&done));
        std::thread::spawn(move || {
            let mut r = renderer;
            let mut out = vec![0.0f32; 2 * 480];
            // (the count works: an allocation and its free made here on purpose are counted; then it starts again)
            RENDERING.with(|w| w.set(true));
            drop(std::hint::black_box(vec![0u8; 16]));
            RENDERING.with(|w| w.set(false));
            let planted = ON_THE_SOUND_THREAD.swap(0, Ordering::Relaxed);
            let deadline = Instant::now() + testkit::seconds(30.0);
            let mut after = 0;
            while after < 20 && Instant::now() < deadline {
                let finished = done.load(Ordering::Acquire);
                RENDERING.with(|w| w.set(true));
                r.render(&mut out);
                RENDERING.with(|w| w.set(false));
                blocks.fetch_add(1, Ordering::Release);
                after += usize::from(finished);
            }
            (r, out, planted)
        })
    };
    // (the engine's side: its lock held from here to the end, every kind of change made, a block apart)
    let mut e = engine.lock().expect("the engine");
    let wait_for_a_block = |since: usize| {
        let deadline = Instant::now() + testkit::seconds(30.0);
        while blocks.load(Ordering::Acquire) == since && Instant::now() < deadline {
            std::thread::yield_now();
        }
    };
    for i in 0..300 {
        let at = blocks.load(Ordering::Acquire);
        let n = 1 + i % 9;
        e.set_versions(&[
            version("off", &[]),
            version("sel", &eq(n, 100.0 + i as f64, 6.0)),
            version(&format!("pin{}", i % 5), &eq(2, 3000.0, -3.0)),
        ]);
        e.set_active(["off", "sel", "pin0", "pin1", "nothing"][i % 5]);
        e.set_level_match(i % 3 != 0);
        e.set_volume_db(-((i % 60) as f64));
        e.set_tone_hz(100.0 + 37.0 * i as f64);
        match i % 25 {
            0 => e.set_source(Source::Tone),
            5 => e.set_source(Source::Music),
            10 => e.set_source(Source::Pink),
            15 => e.set_source(Source::Sweep),
            20 => e.set_source(Source::File(Arc::clone(&file))),
            _ => {}
        }
        if i % 50 == 25 {
            e.fade_out();
        } else if i % 50 == 30 {
            e.stopped();
        }
        wait_for_a_block(at);
    }
    // (the last state: the chain's +6 dB at 1 kHz turned down by its boost, on a 1 kHz tone at full volume)
    e.set_versions(&[version("off", &[]), version("sel", &[pk(1000.0, 6.0, 1.0)])]);
    e.set_level_match(false);
    e.set_active("sel");
    e.set_volume_db(0.0);
    e.set_tone_hz(1000.0);
    e.set_source(Source::Tone);
    e.flush();
    done.store(true, Ordering::Release);
    let (renderer, last, planted) = sound_card.join().expect("the sound card's thread");
    e.give_back(renderer);
    let rendered = blocks.load(Ordering::Acquire);
    let heard = rms_db(last.iter().step_by(2).map(|v| f64::from(*v)));
    let counted = ON_THE_SOUND_THREAD.load(Ordering::Relaxed);
    c.check(
        "audio: the sound card's thread renders every block while the engine's own lock is held and everything it \
         plays changes (versions, the one heard, Same level, the volume, the tone, the sound, Stop's fade), never \
         allocating or freeing memory, and the last change is what it plays",
        planted == 2 && counted == 0 && rendered >= 320 && (heard + 16.99).abs() < 0.1,
        &(planted, counted, rendered, heard),
    );
}

/// The code of one of the engine's files, before its tests and without its comments (they say "lock" and "wait" in
/// their reasons).
fn code_of(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("engine").join(file);
    let text = base::files::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let before_tests = text.split("#[cfg(test)]").next().unwrap_or_default();
    before_tests.lines().map(|l| l.split("//").next().unwrap_or_default()).collect::<Vec<_>>().join("\n")
}

const BLOCKING: [&str; 12] =
    ["Mutex", "RwLock", "Condvar", "Barrier", "lock(", "park(", "sleep(", "recv(", "join(", "wait(", "print", "Once"];
const ALLOCATING: [&str; 13] = [
    "Box::new",
    "Vec::new",
    "vec!",
    "with_capacity",
    "to_vec",
    "to_owned",
    "to_string",
    "String",
    "format!",
    "collect",
    ".clone()",
    "Arc::new",
    "Arc::clone",
];

fn found_in<'a>(code: &str, words: &[&'a str]) -> Vec<&'a str> {
    words.iter().copied().filter(|w| code.contains(w)).collect()
}

#[test]
fn the_renderer_s_code_holds_no_lock_and_no_wait() {
    let mut c = checks();
    // (the renderer's code: render.rs whole, and ring.rs's and filters.rs's, whose queue ends and filters it runs)
    let mut found = Vec::new();
    for file in ["render.rs", "ring.rs", "filters.rs"] {
        let code = code_of(file);
        found.extend(found_in(&code, &BLOCKING).into_iter().map(|w| format!("{file}: {w}")));
        if file == "render.rs" {
            found.extend(found_in(&code, &ALLOCATING).into_iter().map(|w| format!("{file}: {w}")));
        }
    }
    let planted = "let m = Mutex::new(Vec::new()); m.lock(); // a comment";
    let caught = (found_in(planted, &BLOCKING), found_in(planted, &ALLOCATING));
    c.check(
        "audio: the renderer's code holds no lock and never waits, sleeps or prints, and render.rs allocates nothing",
        found.is_empty()
            && code_of("render.rs").contains("fn render")
            && caught == (vec!["Mutex", "lock("], vec!["Vec::new"]),
        &(found, caught),
    );
}
