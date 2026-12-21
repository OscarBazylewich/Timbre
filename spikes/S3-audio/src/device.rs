//! The playback device: Windows' default output device, opened through cpal in WASAPI shared mode (cpal's only
//! WASAPI mode), 2 channels of 32-bit float at the device's own rate, as 1.7.17 asked PortAudio for them. Windows'
//! audio engine turns them into what the device takes (cpal asks for AUTOCONVERTPCM).
//!
//! The renderer (rust\audio's Renderer in the app; anything that fills blocks here) moves into the device's thread
//! when the stream opens and comes back when it closes: a guard around it sends it back when cpal drops the callback,
//! which happens on the device's thread after its last block, or on the caller's thread when the open fails. So the
//! callback never waits on a lock and the renderer is never lost.
//!
//! `Silent` is the stand-in for tests: the same open and close, a thread of its own that asks for a block every
//! 10 ms and throws the sound away. Nothing reaches a device.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// What makes the sound: each block, stereo, left and right in turn. It runs on the device's thread, so it must not
/// wait on a lock or allocate (rust\audio's Renderer keeps both rules).
pub trait Render: Send + 'static {
    fn render(&mut self, out: &mut [f32]);
}

/// The rate when the device can't be asked (1.7.17's card_rate gave the same).
pub const FALLBACK_RATE: u32 = 48000;

/// How long Windows may take to hand over the device before the open gives up (cpal waits forever without one).
const ACTIVATION_WAIT: Duration = Duration::from_secs(5);

/// What happened to a stream after it opened, for the app's poll (`state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Fine,
    /// Windows' default device changed (cpal says StreamInvalidated): the stream goes on as Windows routes it
    DefaultChanged,
    /// the device went away or failed: its sound has stopped
    Failed,
}

/// The default output device's own rate (its mix format's), or why it can't be asked.
pub fn default_rate() -> Result<u32, String> {
    let device = cpal::default_host().default_output_device().ok_or_else(no_device)?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    Ok(config.sample_rate())
}

/// The words after "Couldn't open playback device: " when Windows has no default output device (a new text: 1.7.17
/// showed PortAudio's "Error querying device -1").
fn no_device() -> String {
    "No default output device".to_owned()
}

/// Gives the renderer back when the callback that owns it is dropped.
struct HandBack<R: Render> {
    renderer: Option<R>,
    back: SyncSender<R>,
}

impl<R: Render> Drop for HandBack<R> {
    fn drop(&mut self) {
        if let Some(r) = self.renderer.take() {
            // (a channel of one place, made before the stream: sending neither waits nor allocates)
            let _ = self.back.send(r);
        }
    }
}

/// A playing stream on the default device.
pub struct Playing<R: Render> {
    stream: Option<cpal::Stream>,
    back: Receiver<R>,
    after: Arc<AtomicU8>,
    pub rate: u32,
}

/// Opens the default device at `rate` with `renderer` making each block, and starts it. On a failure the renderer
/// comes back with the words (1.7.17's box: "Couldn't open playback device: {words}").
pub fn open<R: Render>(renderer: R, rate: u32) -> Result<Playing<R>, (String, Option<R>)> {
    let (tx, rx) = sync_channel(1);
    let mut guard = HandBack { renderer: Some(renderer), back: tx };
    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        return Err((no_device(), guard.renderer.take()));
    };
    let config = cpal::StreamConfig { channels: 2, sample_rate: rate, buffer_size: cpal::BufferSize::Default };
    let after = Arc::new(AtomicU8::new(After::Fine as u8));
    let told = Arc::clone(&after);
    let built = device.build_output_stream::<f32, _, _>(
        config,
        move |out: &mut [f32], _| {
            if let Some(r) = guard.renderer.as_mut() {
                r.render(out);
            }
        },
        move |e: cpal::Error| {
            let now =
                if e.kind() == cpal::ErrorKind::StreamInvalidated { After::DefaultChanged } else { After::Failed };
            // (a failure is never overwritten by a later default change)
            let _ = told.fetch_max(now as u8, Ordering::Relaxed);
        },
        Some(ACTIVATION_WAIT),
    );
    let stream = match built {
        Ok(s) => s,
        Err(e) => return Err((e.to_string(), rx.try_recv().ok())),
    };
    if let Err(e) = stream.play() {
        drop(stream);
        return Err((e.to_string(), rx.try_recv().ok()));
    }
    Ok(Playing { stream: Some(stream), back: rx, after, rate })
}

impl<R: Render> Playing<R> {
    /// What happened to the stream since it opened.
    pub fn state(&self) -> After {
        match self.after.load(Ordering::Relaxed) {
            0 => After::Fine,
            1 => After::DefaultChanged,
            _ => After::Failed,
        }
    }

    /// Stops and closes the stream (cpal's thread ends first), and gives the renderer back.
    pub fn close(mut self) -> Option<R> {
        drop(self.stream.take());
        self.back.recv_timeout(Duration::from_secs(1)).ok()
    }
}

/// The stand-in for tests: no device, a thread that asks for a block of `rate / 100` frames every 10 ms.
pub struct Silent<R: Render> {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<R>>,
    pub rate: u32,
}

impl<R: Render> Silent<R> {
    pub fn open(mut renderer: R, rate: u32) -> Silent<R> {
        let stop = Arc::new(AtomicBool::new(false));
        let asked = Arc::clone(&stop);
        let frames = (rate as usize / 100).max(1);
        let thread = std::thread::spawn(move || {
            let mut out = vec![0f32; frames * 2];
            while !asked.load(Ordering::Acquire) {
                renderer.render(&mut out);
                std::thread::sleep(Duration::from_millis(10));
            }
            renderer
        });
        Silent { stop, thread: Some(thread), rate }
    }

    pub fn close(mut self) -> Option<R> {
        self.stop.store(true, Ordering::Release);
        self.thread.take().and_then(|t| t.join().ok())
    }
}
