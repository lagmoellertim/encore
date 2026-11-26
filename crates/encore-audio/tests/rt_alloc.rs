//! The audio callback must not allocate or free audio buffers.
//!
//! A counting allocator records heap allocations, and frees of more than 1 MB, made on the test
//! thread while it renders, as the audio callback would.

use encore_audio::{
    open_audio_streams_from_raw, AudioEngine, RawSongAudio, SongSession, StreamingAudio,
};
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

// SAFETY: Delegates directly to `std::alloc::System`, which satisfies `GlobalAlloc`'s contract.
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

        let raw = RawSongAudio {
            sample_rate: SR,
            backing: Arc::new(sine(440.0, 6.0)),
            vocals: None,
        };
        let (b, v) = open_audio_streams_from_raw(&raw, 0, 0.0);
        let first = Arc::new(SongSession::new(b, v, 0.5, 0.0));
        wait_finished(&first);
        first.play();
        engine.attach_song(Arc::clone(&first));
        assert_eq!(
            render(&engine, 300.0),
            (0, 0),
            "round {round}: steady playback"
        );

        // Key change: the mixer ends up holding the only reference to the old key's audio.
        let (b, v) = open_audio_streams_from_raw(&raw, 3, first.get_position_ms());
        let retuned = Arc::new(first.with_audio(b, v));
        wait_finished(&retuned);
        drop(first);
        engine.attach_song(Arc::clone(&retuned));
        assert_eq!(
            render(&engine, 300.0),
            (0, 0),
            "round {round}: key-change crossfade"
        );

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

/// Feeds 10 s of mic audio through a `MicProcessor` with pitch detection on and a pitch sender
/// attached, in `chunk_frames`-frame callbacks. Returns (allocations made while processing, voiced hops).
fn mic_allocations(channels: usize, chunk_frames: usize, target_channel: u32) -> (usize, usize) {
    use encore_audio::input::{MicLiveStatus, MicProcessor};
    use std::sync::atomic::AtomicBool;

    let mono = sine(220.0, 10.0);
    let interleaved: Vec<f32> = mono
        .as_chunks::<2>()
        .0
        .iter()
        .flat_map(|f| (0..channels).map(move |c| f[0] * (1.0 - 0.1 * c as f32)))
        .collect();
    let (pitch_tx, pitch_rx) = crossbeam_channel::bounded(256);
    let mut processor = MicProcessor::with_options_and_tap(
        SR,
        channels,
        target_channel,
        1.0,
        Some(pitch_tx),
        Arc::new(AtomicBool::new(true)),
        Arc::new(MicLiveStatus::new()),
        Arc::new(parking_lot::RwLock::new(None)),
    );
    let chunk_len = chunk_frames * channels;
    // Warm-up: first-use setup may allocate once.
    processor.process_block(&interleaved[..chunk_len]);
    while pitch_rx.try_recv().is_ok() {}

    let mut voiced = 0;
    ALLOCS.with(|a| a.set(0));
    for chunk in interleaved[chunk_len..].chunks(chunk_len) {
        RENDERING.with(|r| r.set(true));
        voiced += processor
            .process_block(chunk)
            .iter()
            .filter(|h| h.is_some())
            .count();
        RENDERING.with(|r| r.set(false));
        // The pitch sender is drained on the test thread between callbacks, outside the counted region.
        while pitch_rx.try_recv().is_ok() {}
    }
    (ALLOCS.with(|a| a.get()), voiced)
}

#[test]
fn mic_callback_with_pitch_never_allocates() {
    for &chunk_frames in &[128usize, 256, 512] {
        for &(channels, target) in &[(1usize, 0u32), (4, 0), (4, 2)] {
            let (allocs, voiced) = mic_allocations(channels, chunk_frames, target);
            assert!(
                voiced > 0,
                "{channels}ch target {target}, {chunk_frames} frames: no voiced pitch results"
            );
            assert_eq!(
                allocs, 0,
                "{channels}ch target {target}, {chunk_frames} frames, pitch on"
            );
        }
    }
}

/// Eight voice slots summed into the bus allocate nothing while rendering, including after a detach.
#[test]
fn voice_bus_with_eight_slots_never_allocates() {
    use encore_audio::VoiceRing;

    let engine = AudioEngine::new_offline(SR, None);
    // Warm-up buffer, as above.
    render(&engine, 10.0);
    let mut rings = Vec::new();
    for _ in 0..8 {
        let ring = Arc::new(VoiceRing::new(16_384));
        ring.push(&sine(440.0, 0.25));
        assert!(
            engine.attach_voice(Arc::clone(&ring), SR, 1024).is_some(),
            "slot"
        );
        rings.push(ring);
    }
    assert_eq!(
        render(&engine, 100.0),
        (0, 0),
        "eight voice slots rendering"
    );
    for slot in 0..4 {
        engine.detach_voice(slot);
    }
    assert_eq!(render(&engine, 100.0), (0, 0), "voice slots fading out");
}

/// `MicProcessor` with pitch detection and voice send (HPF + gate + ring) allocates nothing in `process_block`.
#[test]
fn mic_callback_with_pitch_and_voice_send_never_allocates() {
    use encore_audio::input::{MicLiveStatus, MicProcessor, VOICE_RING_CAPACITY};
    use encore_audio::VoiceRing;
    use std::sync::atomic::AtomicU32;

    for &chunk_frames in &[128usize, 256, 512] {
        let mono = sine(220.0, 2.0);
        let samples: Vec<f32> = mono.as_chunks::<2>().0.iter().map(|f| f[0]).collect();
        let (pitch_tx, pitch_rx) = crossbeam_channel::bounded(256);
        let ring = Arc::new(VoiceRing::new(VOICE_RING_CAPACITY));
        let mut processor = MicProcessor::with_voice_send(
            SR,
            1,
            0,
            Arc::new(AtomicU32::new(1.0f32.to_bits())),
            Some(pitch_tx),
            Arc::new(AtomicBool::new(true)),
            Arc::new(MicLiveStatus::new()),
            Arc::new(parking_lot::RwLock::new(None)),
            Some(Arc::clone(&ring)),
        );
        processor.process_block(&samples[..chunk_frames]);
        while pitch_rx.try_recv().is_ok() {}
        while ring.pop().is_some() {}

        ALLOCS.with(|a| a.set(0));
        for chunk in samples[chunk_frames..].chunks(chunk_frames) {
            RENDERING.with(|r| r.set(true));
            processor.process_block(chunk);
            RENDERING.with(|r| r.set(false));
            while pitch_rx.try_recv().is_ok() {}
            while ring.pop().is_some() {}
        }
        assert_eq!(
            ALLOCS.with(|a| a.get()),
            0,
            "{chunk_frames} frames with pitch + voice send allocated"
        );
    }
}

/// The cpal callback runs only the voice send stage and hands each chunk to the pitch thread
/// through a pool of buffers allocated up front (pitch detection runs off the callback).
#[test]
fn voice_send_stage_and_pitch_handoff_never_allocate() {
    use encore_audio::input::{VoiceSendStage, VOICE_RING_CAPACITY};
    use encore_audio::VoiceRing;
    use std::sync::atomic::AtomicU32;

    for &(channels, target) in &[(1usize, 0u32), (2, 1), (3, 0)] {
        let mono = sine(220.0, 1.0);
        let samples: Vec<f32> = mono
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|f| std::iter::repeat_n(f[0], channels))
            .collect();
        let ring = Arc::new(VoiceRing::new(VOICE_RING_CAPACITY));
        let mut stage = VoiceSendStage::new(
            SR,
            channels,
            target,
            Arc::new(AtomicU32::new(1.0f32.to_bits())),
            Arc::clone(&ring),
            Arc::new(AtomicBool::new(true)),
        );
        let (free_tx, free_rx) = crossbeam_channel::bounded::<Vec<f32>>(4);
        let (work_tx, work_rx) = crossbeam_channel::bounded::<(Vec<f32>, std::time::Instant)>(4);
        for _ in 0..4 {
            free_tx.try_send(Vec::with_capacity(8192)).unwrap();
        }

        ALLOCS.with(|a| a.set(0));
        for chunk in samples.chunks(128 * channels) {
            RENDERING.with(|r| r.set(true));
            stage.process(chunk);
            let captured = std::time::Instant::now();
            if let Ok(mut buf) = free_rx.try_recv() {
                buf.clear();
                buf.extend_from_slice(chunk);
                if let Err(e) = work_tx.try_send((buf, captured)) {
                    let _ = free_tx.try_send(e.into_inner().0);
                }
            }
            RENDERING.with(|r| r.set(false));
            // The pitch thread's side: take the chunk and give the buffer back.
            while let Ok((buf, _)) = work_rx.try_recv() {
                let _ = free_tx.try_send(buf);
            }
            while ring.pop().is_some() {}
        }
        assert_eq!(
            ALLOCS.with(|a| a.get()),
            0,
            "{channels} channels: voice send stage + hand-off allocated"
        );
    }
}
