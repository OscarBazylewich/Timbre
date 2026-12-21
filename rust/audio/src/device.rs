//! Listen's sound card: Windows' default output device, opened through cpal in WASAPI shared mode (cpal's only WASAPI
//! mode), 2 channels of 32-bit float at the engine's rate, as 1.7.17 asked PortAudio for them (EW-A01). Windows' audio
//! engine turns them into what the device takes (cpal asks for AUTOCONVERTPCM). Spike S3 read cpal's code for each
//! choice here (spikes\S3-audio\DECISION.md); no test opens the device.
//!
//! - Every cpal call runs on a thread of the `Output`'s own: cpal makes its caller's COM single-threaded for good,
//!   which would break a thread of Tauri's pool or one winsys uses for COM.
//! - The engine's renderer moves into the device's thread when the stream opens and comes back when it closes: a
//!   guard around it hands it back when cpal lets the callback go, after its last block, or at once when the open
//!   fails. So the callback never waits on a lock and the renderer is never lost.
//! - What happens to a stream while it plays (Windows' default device changed, the device gone) is one atomic number
//!   that cpal's error callback and the guard write and the app's poll reads (`Output::poll`).
//! - The silent stand-in (`StandIn`) takes the device's place in tests and test builds: the same opens, blocks and
//!   closes, through the same code, on a thread that throws the sound away. Nothing reaches a device.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SendError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::ErrorKind;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::files::panic_words;
use crate::{Engine, Renderer};

/// The card's rate when the device can't be asked (1.7.17's card_rate gave the same).
pub const FALLBACK_RATE: u32 = 48000;

/// How long Windows may take to hand over the device before the open gives up (cpal waits forever without one).
const ACTIVATION_WAIT: Duration = Duration::from_secs(5);

/// Stop's longest wait for the faded block (1.7.17's), then the 30 ms more it waited before closing the stream.
const FADE_WAIT: Duration = Duration::from_millis(250);
const AFTER_FADE: Duration = Duration::from_millis(30);

/// How long a close waits for the renderer to come back from the device's thread; past it, the engine makes a new one
/// at the next Play.
const HAND_BACK_WAIT: Duration = Duration::from_secs(1);

/// The stand-in's clock: a block of a hundredth of a second every 10 ms.
const STAND_IN_PERIOD: Duration = Duration::from_millis(10);

/// The words after "Couldn't open playback device: " when the device's thread isn't there to ask (it couldn't be
/// started): never seen on a working PC.
const NO_THREAD: &str = "the sound card's thread isn't running";

/// A stream's state, in the atomic number (`tell`): it only goes up, and a failure is never overwritten.
const FINE: u8 = 0;
/// Windows' default device changed (cpal says StreamInvalidated): the stream plays on as Windows routes it, and the
/// next Play opens the new default (plan 6.2: not followed while playing, as today).
const DEFAULT_CHANGED: u8 = 1;
/// The stream's thread let the renderer go by itself: its sound has stopped.
const ENDED: u8 = 2;
/// A failure cpal told: FAILED + the kind's place in `KINDS`. Its sound has stopped, or will.
const FAILED: u8 = 3;

/// cpal's kinds of error, by their place in the stream's state.
const KINDS: [ErrorKind; 14] = [
    ErrorKind::DeviceBusy,
    ErrorKind::DeviceChanged,
    ErrorKind::DeviceNotAvailable,
    ErrorKind::HostUnavailable,
    ErrorKind::InvalidInput,
    ErrorKind::PermissionDenied,
    ErrorKind::RealtimeDenied,
    ErrorKind::ResourceExhausted,
    ErrorKind::StreamInvalidated,
    ErrorKind::UnsupportedConfig,
    ErrorKind::UnsupportedOperation,
    ErrorKind::Xrun,
    ErrorKind::BackendError,
    ErrorKind::Other,
];

/// What an error cpal tells a stream means for its sound (None: nothing, it plays on). cpal 0.18.2's WASAPI output
/// tells StreamInvalidated when Windows' default device changes and another is there, DeviceNotAvailable when none
/// is left, and any other kind just before its thread ends.
fn told_of(kind: ErrorKind) -> Option<u8> {
    match kind {
        ErrorKind::StreamInvalidated => Some(DEFAULT_CHANGED),
        ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => None,
        kind => Some(FAILED + KINDS.iter().position(|k| *k == kind).unwrap_or(KINDS.len() - 1) as u8),
    }
}

/// The stream's state raised to `now`, unless it says the sound stopped already (the first reason is kept).
fn tell(state: &AtomicU8, now: u8) {
    let _ = state.try_update(Ordering::AcqRel, Ordering::Acquire, |was| (was < ENDED && now > was).then_some(now));
}

/// Why a stream's sound stopped, for the log: cpal's own sentence for its error, else that its thread ended.
fn why(state: u8) -> String {
    match usize::from(state).checked_sub(usize::from(FAILED)).and_then(|i| KINDS.get(i)) {
        Some(kind) => kind.to_string(),
        None => "the playback stream ended".to_owned(),
    }
}

/// Gives the renderer back when the callback that owns it is let go (and marks the stream's sound as stopped).
struct HandBack {
    renderer: Option<Renderer>,
    back: SyncSender<Renderer>,
    state: Arc<AtomicU8>,
}

impl HandBack {
    fn render(&mut self, out: &mut [f32]) {
        if let Some(r) = self.renderer.as_mut() {
            r.render(out);
        }
    }
}

impl Drop for HandBack {
    fn drop(&mut self) {
        tell(&self.state, ENDED);
        if let Some(r) = self.renderer.take() {
            // (a channel of one place, made for this stream: sending neither waits nor allocates)
            let _ = self.back.try_send(r);
        }
    }
}

/// An open stream, on the device's thread.
enum Stream {
    Device(cpal::Stream),
    StandIn { stop: Arc<AtomicBool>, thread: JoinHandle<()> },
}

impl Stream {
    /// The stream stopped and its thread ended: the renderer is on its way back then.
    fn end(self) {
        match self {
            Stream::Device(stream) => drop(stream),
            Stream::StandIn { stop, thread } => {
                stop.store(true, Ordering::Release);
                let _ = thread.join();
            }
        }
    }
}

/// Where the sound goes.
enum Sink {
    Device,
    StandIn(StandIn),
}

impl Sink {
    fn rate(&self) -> Result<u32, String> {
        match self {
            Sink::Device => {
                // (cpal 0.18.2 gives this ask no time limit: it waits as long as Windows takes to hand the device over)
                let device = cpal::default_host().default_output_device().ok_or_else(no_device)?;
                Ok(device.default_output_config().map_err(|e| e.to_string())?.sample_rate())
            }
            Sink::StandIn(script) => {
                script.heard.rate_asks.fetch_add(1, Ordering::Relaxed);
                script.rate.clone()
            }
        }
    }

    /// A stream opened at `rate` and started, its callback holding `guard` (dropped on a failure, which hands the
    /// renderer back).
    fn open(&self, guard: HandBack, rate: u32) -> Result<Stream, String> {
        match self {
            Sink::Device => open_device(guard, rate),
            Sink::StandIn(script) => open_stand_in(script, guard, rate),
        }
    }
}

/// The words after "Couldn't open playback device: " when Windows has no default output device (a new text: 1.7.17
/// showed PortAudio's "Error querying device -1").
fn no_device() -> String {
    "No default output device".to_owned()
}

fn open_device(mut guard: HandBack, rate: u32) -> Result<Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or_else(no_device)?;
    let config = cpal::StreamConfig { channels: 2, sample_rate: rate, buffer_size: cpal::BufferSize::Default };
    let state = Arc::clone(&guard.state);
    let stream = device
        .build_output_stream::<f32, _, _>(
            config,
            move |out: &mut [f32], _| guard.render(out),
            // (on cpal's thread: only the atomic number)
            move |e: cpal::Error| {
                if let Some(now) = told_of(e.kind()) {
                    tell(&state, now);
                }
            },
            Some(ACTIVATION_WAIT),
        )
        .map_err(|e| e.to_string())?;
    // (a stream that won't start is dropped here: cpal's thread ends and the guard hands the renderer back)
    stream.play().map_err(|e| e.to_string())?;
    Ok(Stream::Device(stream))
}

fn open_stand_in(script: &StandIn, mut guard: HandBack, rate: u32) -> Result<Stream, String> {
    script.heard.opens.fetch_add(1, Ordering::Relaxed);
    if let Some(words) = &script.refuse {
        return Err(words.clone());
    }
    let stop = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&stop);
    let script = script.clone();
    let frames = (rate as usize / 100).max(1);
    let thread = thread::Builder::new()
        .name("audio stand-in".to_owned())
        .spawn(move || {
            let mut out = vec![0f32; frames * 2];
            let mut blocks = 0u64;
            while !asked.load(Ordering::Acquire) {
                // (as cpal tells them: the same meaning through the same mapping)
                if script.default_changes_after == Some(blocks) {
                    tell(&guard.state, told_of(ErrorKind::StreamInvalidated).unwrap_or(FINE));
                }
                if script.ends_after == Some(blocks) {
                    tell(&guard.state, told_of(ErrorKind::DeviceNotAvailable).unwrap_or(ENDED));
                    break;
                }
                if !script.stalls {
                    // (cpal fills each block with silence before the callback, so do we)
                    out.fill(0.0);
                    guard.render(&mut out);
                    script.heard.block(&out);
                    blocks += 1;
                }
                thread::sleep(STAND_IN_PERIOD);
            }
            drop(guard);
            script.heard.stream_ended();
        })
        .map_err(|e| e.to_string())?;
    Ok(Stream::StandIn { stop, thread })
}

/// What the device's thread is asked.
enum Ask {
    Rate(SyncSender<Result<u32, String>>),
    Open { renderer: Renderer, rate: u32, answer: SyncSender<Opened> },
    Close(SyncSender<Option<Renderer>>),
}

/// An open's answer.
enum Opened {
    /// the stream's state
    Playing(Arc<AtomicU8>),
    /// the failure's words, and the renderer back
    Refused(String, Option<Renderer>),
}

/// The device's thread: every cpal call, and the stream open now with the channel its renderer comes back by.
fn serve(sink: Sink, asks: Receiver<Ask>) {
    let mut open: Option<(Stream, Receiver<Renderer>)> = None;
    while let Ok(ask) = asks.recv() {
        match ask {
            Ask::Rate(answer) => {
                let rate = catch_unwind(AssertUnwindSafe(|| sink.rate()))
                    .unwrap_or_else(|stop| Err(panic_words(stop.as_ref())));
                let _ = answer.send(rate);
            }
            Ask::Open { renderer, rate, answer } => {
                // (never two streams: one left open is ended first)
                if let Some((stream, _)) = open.take() {
                    stream.end();
                }
                let (back, came_back) = sync_channel(1);
                let state = Arc::new(AtomicU8::new(FINE));
                let guard = HandBack { renderer: Some(renderer), back, state: Arc::clone(&state) };
                // (a panic in cpal drops the guard as it unwinds, which hands the renderer back too)
                let opened = match catch_unwind(AssertUnwindSafe(|| sink.open(guard, rate))) {
                    Ok(Ok(stream)) => {
                        open = Some((stream, came_back));
                        Opened::Playing(state)
                    }
                    Ok(Err(words)) => Opened::Refused(words, came_back.try_recv().ok()),
                    Err(stop) => Opened::Refused(panic_words(stop.as_ref()), came_back.try_recv().ok()),
                };
                let _ = answer.send(opened);
            }
            Ask::Close(answer) => {
                let back = open.take().and_then(|(stream, came_back)| {
                    stream.end();
                    came_back.recv_timeout(HAND_BACK_WAIT).ok()
                });
                let _ = answer.send(back);
            }
        }
    }
    if let Some((stream, _)) = open.take() {
        stream.end();
    }
}

/// Listen's output: Windows' default device (`device`) or the silent stand-in (`stand_in`), each on a thread of its
/// own, and the stream playing now. The engine stays the caller's: Play takes its renderer, Stop and a failure give it
/// back.
pub struct Output {
    asks: Option<Sender<Ask>>,
    thread: Option<JoinHandle<()>>,
    rate: Option<u32>,
    playing: Option<Arc<AtomicU8>>,
}

impl Output {
    /// Windows' default output device, through cpal.
    pub fn device() -> Output {
        Output::with(Sink::Device)
    }

    /// The silent stand-in, which opens no device and makes no sound (tests, and test builds of the app).
    pub fn stand_in(script: StandIn) -> Output {
        Output::with(Sink::StandIn(script))
    }

    fn with(sink: Sink) -> Output {
        let (asks, asked) = channel();
        let thread = thread::Builder::new().name("audio device".to_owned()).spawn(move || serve(sink, asked)).ok();
        Output { asks: Some(asks), thread, rate: None, playing: None }
    }

    /// The card's rate everything is made at (EW-A02): the default device's own, asked the first time (at the first
    /// Play or file, when the engine is made), 48 kHz when it can't be asked. The same answer after that, as 1.7.17
    /// asked once for its engine.
    pub fn rate(&mut self) -> u32 {
        let asks = &self.asks;
        *self.rate.get_or_insert_with(|| {
            let (answer, got) = sync_channel(1);
            let sent = asks.as_ref().is_some_and(|a| a.send(Ask::Rate(answer)).is_ok());
            sent.then(|| got.recv().ok()).flatten().and_then(Result::ok).unwrap_or(FALLBACK_RATE)
        })
    }

    /// Whether a stream is open (Play pressed, not stopped, not failed).
    pub fn playing(&self) -> bool {
        self.playing.is_some()
    }

    /// Play: the engine's sound on the device at the engine's rate. Already playing: nothing to do (the engine plays
    /// its new sound or version at its next block). A device that can't be opened gives Listen's box words,
    /// "Couldn't open playback device: <words>" (EW-L39), and the renderer goes back to the engine.
    pub fn play(&mut self, engine: &mut Engine) -> Result<(), String> {
        if self.playing.is_some() {
            return Ok(());
        }
        let renderer = engine.take_renderer();
        let rate = engine.rate().round() as u32;
        let (answer, got) = sync_channel(1);
        let ask = Ask::Open { renderer, rate, answer };
        let sent = match &self.asks {
            Some(asks) => asks.send(ask),
            None => Err(SendError(ask)),
        };
        let opened = match sent {
            Ok(()) => got.recv().unwrap_or_else(|_| Opened::Refused(NO_THREAD.to_owned(), None)),
            Err(SendError(Ask::Open { renderer, .. })) => Opened::Refused(NO_THREAD.to_owned(), Some(renderer)),
            Err(_) => Opened::Refused(NO_THREAD.to_owned(), None),
        };
        match opened {
            Opened::Playing(state) => {
                self.playing = Some(state);
                Ok(())
            }
            Opened::Refused(words, back) => {
                self.give_back(engine, back);
                Err(format!("Couldn't open playback device: {words}"))
            }
        }
    }

    /// Stop (EW-A13): the volume fades to 0 over one block, the wait for that block (at most 0.25 s) and 30 ms more,
    /// then the stream closed and the renderer back with the engine, which resets what Stop resets. Not playing: only
    /// those resets, as 1.7.17's stop.
    pub fn stop(&mut self, engine: &mut Engine) {
        if self.playing.is_none() {
            engine.stopped();
            return;
        }
        engine.fade_out();
        let start = Instant::now();
        while !engine.faded() && !self.stopped_by_itself() && start.elapsed() < FADE_WAIT {
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(AFTER_FADE);
        self.close(engine);
    }

    /// The poll's look at the stream while it plays (with the marker's, 10 times a second): None while its sound goes
    /// on, a change of Windows' default device too (the next Play opens the new one). When its sound stopped by itself
    /// (the device unplugged or failing), the stream is closed as Stop closes it but without the fade, the renderer
    /// goes back to the engine, and the reason is given for the log (the page then shows Play again).
    pub fn poll(&mut self, engine: &mut Engine) -> Option<String> {
        let state = self.playing.as_ref()?.load(Ordering::Acquire);
        if state < ENDED {
            return None;
        }
        self.close(engine);
        Some(why(state))
    }

    fn stopped_by_itself(&self) -> bool {
        self.playing.as_ref().is_some_and(|s| s.load(Ordering::Acquire) >= ENDED)
    }

    fn close(&mut self, engine: &mut Engine) {
        self.playing = None;
        let (answer, got) = sync_channel(1);
        let sent = self.asks.as_ref().is_some_and(|a| a.send(Ask::Close(answer)).is_ok());
        let back = sent.then(|| got.recv().ok()).flatten().flatten();
        self.give_back(engine, back);
    }

    /// The renderer back with the engine (which does Stop's resets); when it never came back, only the resets: the
    /// engine makes a new renderer at the next Play.
    fn give_back(&self, engine: &mut Engine, back: Option<Renderer>) {
        match back {
            Some(r) => engine.give_back(r),
            None => engine.stopped(),
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // (the thread's asks end, so does its loop, which ends a stream left open)
        drop(self.asks.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The silent stand-in's script: what it answers, and what happens while it plays. Its stream is a thread of its own
/// that asks the renderer for a block of a hundredth of a second every 10 ms and throws the sound away.
#[derive(Clone, Debug)]
pub struct StandIn {
    /// the device's own rate, or the words of why it can't be asked
    pub rate: Result<u32, String>,
    /// every open fails with these words (as "No default output device")
    pub refuse: Option<String>,
    /// the stream stops by itself before this block, as when the device is unplugged (cpal's DeviceNotAvailable)
    pub ends_after: Option<u64>,
    /// Windows' default device changes before this block (cpal's StreamInvalidated): the stream plays on
    pub default_changes_after: Option<u64>,
    /// the stream asks for no block at all, as a device that stalls
    pub stalls: bool,
    /// what it did, for the checks
    pub heard: Arc<Heard>,
}

impl Default for StandIn {
    fn default() -> StandIn {
        StandIn {
            rate: Ok(FALLBACK_RATE),
            refuse: None,
            ends_after: None,
            default_changes_after: None,
            stalls: false,
            heard: Arc::default(),
        }
    }
}

/// What the stand-in did: the blocks it asked for and what was in them, its opens and asks.
#[derive(Debug, Default)]
pub struct Heard {
    blocks: Mutex<u64>,
    more: Condvar,
    ends: Mutex<u64>,
    gone: Condvar,
    block_frames: AtomicU64,
    last_peak: AtomicU32,
    last_end: AtomicU32,
    loudest: AtomicU32,
    rate_asks: AtomicU64,
    opens: AtomicU64,
}

impl Heard {
    fn block(&self, out: &[f32]) {
        let peak = out.iter().fold(0f32, |m, v| m.max(v.abs()));
        self.block_frames.store((out.len() / 2) as u64, Ordering::Relaxed);
        self.last_peak.store(peak.to_bits(), Ordering::Relaxed);
        let end = out.last_chunk::<2>().map_or(0.0, |[l, r]| l.abs().max(r.abs()));
        self.last_end.store(end.to_bits(), Ordering::Relaxed);
        let _ = self.loudest.try_update(Ordering::Relaxed, Ordering::Relaxed, |was| {
            (peak > f32::from_bits(was)).then_some(peak.to_bits())
        });
        *self.blocks.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.more.notify_all();
    }

    fn stream_ended(&self) {
        *self.ends.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.gone.notify_all();
    }

    /// The blocks asked for since the stand-in was made.
    pub fn blocks(&self) -> u64 {
        *self.blocks.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Waits until `n` blocks were asked for since the stand-in was made, at most `limit`: whether they were.
    pub fn wait_for_blocks(&self, n: u64, limit: Duration) -> bool {
        let blocks = self.blocks.lock().unwrap_or_else(|e| e.into_inner());
        let (blocks, _) = self.more.wait_timeout_while(blocks, limit, |b| *b < n).unwrap_or_else(|e| e.into_inner());
        *blocks >= n
    }

    /// Waits until `n` of its streams have ended (closed, or stopped by themselves), at most `limit`.
    pub fn wait_for_ends(&self, n: u64, limit: Duration) -> bool {
        let ends = self.ends.lock().unwrap_or_else(|e| e.into_inner());
        let (ends, _) = self.gone.wait_timeout_while(ends, limit, |e| *e < n).unwrap_or_else(|e| e.into_inner());
        *ends >= n
    }

    /// The frames of the last block.
    pub fn block_frames(&self) -> u64 {
        self.block_frames.load(Ordering::Relaxed)
    }

    /// The highest sample of the last block, either ear, as a magnitude.
    pub fn last_peak(&self) -> f32 {
        f32::from_bits(self.last_peak.load(Ordering::Relaxed))
    }

    /// The last frame of the last block, either ear, as a magnitude: 0 after a fade-out.
    pub fn last_end(&self) -> f32 {
        f32::from_bits(self.last_end.load(Ordering::Relaxed))
    }

    /// The highest sample of every block so far.
    pub fn loudest(&self) -> f32 {
        f32::from_bits(self.loudest.load(Ordering::Relaxed))
    }

    /// How many times the device's rate was asked.
    pub fn rate_asks(&self) -> u64 {
        self.rate_asks.load(Ordering::Relaxed)
    }

    /// How many streams were asked to open (refused ones too).
    pub fn opens(&self) -> u64 {
        self.opens.load(Ordering::Relaxed)
    }
}
