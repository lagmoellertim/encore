//! The audio callback must not allocate or free audio buffers (bd-p2.33, doc-10 rule 8).
//!
//! A counting allocator records heap allocations, and frees of more than 1 MB, made on the test
//! thread while it renders, as the audio callback would.

use karaoke_audio::{open_audio_streams_from_raw, AudioEngine, RawSongAudio, SongSession, StreamingAudio};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

struct Counting;

thread_local! {
    static RENDERING: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static BIG_FREES: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = RENDERING.try_with(|r| {
            if r.get() {
                let _ = ALLOCS.try_with(|a| a.set(a.get() + 1));
            }
        });
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let _ = RENDERING.try_with(|r| {
            if r.get() && layout.size() > (1 << 20) {
                let _ = BIG_FREES.try_with(|a| a.set(a.get() + 1));
            }
        });
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const SR: u32 = 48_000;

fn sine(freq: f32, seconds: f32) -> Vec<f32> {
    let frames = (seconds * SR as f32) as usize;
    (0..frames)
        .flat_map(|i| {
            let v = (i as f32 * freq * std::f32::consts::TAU / SR as f32).sin() * 0.5;
            [v, v]
        })
        .collect()
}

fn stream(samples: Vec<f32>) -> StreamingAudio {
    let frames = samples.len() / 2;
    StreamingAudio {
        sample_rate: SR,
        samples: Arc::new(parking_lot::RwLock::new(samples)),
        decoded_frames: Arc::new(AtomicUsize::new(frames)),
        is_finished: Arc::new(AtomicBool::new(true)),
        total_frames: Arc::new(AtomicUsize::new(frames)),
    }
}

fn wait_finished(s: &SongSession) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !s.backing.is_finished.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Renders `ms` in 256-frame buffers; returns (allocations, big frees) made while rendering.
fn render(engine: &AudioEngine, ms: f32) -> (usize, usize) {
    let mut buf = vec![0.0f32; 512];
    ALLOCS.with(|a| a.set(0));
    BIG_FREES.with(|a| a.set(0));
    for _ in 0..((ms / 1000.0 * SR as f32) as usize / 256) {
        RENDERING.with(|r| r.set(true));
        engine.render_samples(&mut buf);
        RENDERING.with(|r| r.set(false));
    }
    (ALLOCS.with(|a| a.get()), BIG_FREES.with(|a| a.get()))
}

#[test]
fn callback_never_allocates_or_frees_audio() {
    for round in 0..5 {
        let engine = AudioEngine::new_offline(SR, None);
        // Warm-up buffer: first-use setup (ramps, scratch space) may allocate once.
        render(&engine, 10.0);

        let raw = RawSongAudio { sample_rate: SR, backing: Arc::new(sine(440.0, 6.0)), vocals: None };
        let (b, v) = open_audio_streams_from_raw(&raw, 0, 0.0);
        let first = Arc::new(SongSession::new(b, v, 0.5, 0.0));
        wait_finished(&first);
        first.play();
        engine.attach_song(Arc::clone(&first));
        assert_eq!(render(&engine, 300.0), (0, 0), "round {round}: steady playback");

        // Key change: the mixer ends up holding the only reference to the old key's audio.
        let (b, v) = open_audio_streams_from_raw(&raw, 3, first.get_position_ms());
        let retuned = Arc::new(first.with_audio(b, v));
        wait_finished(&retuned);
        drop(first);
        engine.attach_song(Arc::clone(&retuned));
        assert_eq!(render(&engine, 300.0), (0, 0), "round {round}: key-change crossfade");

        // Song switch, then stop.
        let other = Arc::new(SongSession::new(stream(sine(330.0, 3.0)), None, 0.5, 0.0));
        other.play();
        drop(retuned);
        engine.attach_song(Arc::clone(&other));
        assert_eq!(render(&engine, 100.0), (0, 0), "round {round}: song switch");
        other.pause();
        engine.detach_song();
        drop(other);
        assert_eq!(render(&engine, 100.0), (0, 0), "round {round}: stop");
    }
}
