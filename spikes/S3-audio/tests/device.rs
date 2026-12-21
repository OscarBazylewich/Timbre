//! The playback device and its silent stand-in. The device itself is opened only by the ignored test, with silence,
//! when the owner says yes; every other test uses the stand-in, which reaches no device.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use s3_audio::device::{self, After, Render, Silent};

/// A renderer that writes silence and counts the frames and blocks it was asked for.
struct Silence {
    frames: Arc<AtomicU64>,
    blocks: u64,
}

impl Render for Silence {
    fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        self.frames.fetch_add((out.len() / 2) as u64, Ordering::Relaxed);
        self.blocks += 1;
    }
}

/// Waits until `frames` reaches `at_least`, at most `limit`.
fn wait_for(frames: &AtomicU64, at_least: u64, limit: Duration) -> bool {
    let start = Instant::now();
    while frames.load(Ordering::Relaxed) < at_least {
        if start.elapsed() > limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    true
}

#[test]
fn the_silent_stand_in_asks_for_blocks_and_gives_the_renderer_back() {
    let frames = Arc::new(AtomicU64::new(0));
    let sink = Silent::open(Silence { frames: Arc::clone(&frames), blocks: 0 }, 48000);
    // (blocks of 480 frames, one each 10 ms)
    assert!(wait_for(&frames, 3 * 480, Duration::from_secs(5)), "the stand-in asked for blocks");
    let back = sink.close().expect("the renderer back");
    assert!(back.blocks >= 3);
    assert_eq!(frames.load(Ordering::Relaxed), back.blocks * 480, "nothing asked after the close");
}

#[test]
#[ignore = "opens this PC's playback device, silence only: run with the owner's yes"]
fn the_default_device_opens_in_wasapi_shared_mode_plays_silence_and_closes() {
    assert_eq!(cpal::default_host().id(), cpal::HostId::Wasapi, "WASAPI (cpal opens it in shared mode only)");
    let rate = device::default_rate().expect("the default device's rate");
    let frames = Arc::new(AtomicU64::new(0));
    let playing = match device::open(Silence { frames: Arc::clone(&frames), blocks: 0 }, rate) {
        Ok(p) => p,
        Err((words, back)) => panic!("Couldn't open playback device: {words} (renderer back: {})", back.is_some()),
    };
    assert!(wait_for(&frames, u64::from(rate) / 5, Duration::from_secs(5)), "the device asked for 0.2 s of silence");
    assert_eq!(playing.state(), After::Fine);
    // (the renderer comes back only once cpal's thread has ended and let the callback go)
    let back = playing.close().expect("the renderer came back from the device's thread");
    assert!(back.blocks > 0);
    println!(
        "{rate} Hz, {} blocks, {} frames a block on average",
        back.blocks,
        frames.load(Ordering::Relaxed) / back.blocks
    );
}
