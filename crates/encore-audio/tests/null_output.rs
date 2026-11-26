//! Muted runs (tests, the harness, `--mute`) open no output device at all: opening and
//! closing one is audible on many devices even when it plays silence. Its own test binary, because
//! it sets `ENCORE_MUTE` for the whole process.

use encore_audio::{AudioEngine, AudioOutputStatus, SongSession, StreamingAudio};
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::Arc;
use std::time::Duration;

#[test]
fn muted_engine_opens_no_device_but_keeps_time() {
    std::env::set_var("ENCORE_MUTE", "1");
    let engine = AudioEngine::new(None).expect("muted engine");
    assert_eq!(
        engine.debug_state().output_device.as_deref(),
        Some("Muted (no output device)"),
        "muted runs must not open the real output device"
    );

    let frames = 48_000 * 5;
    let backing = StreamingAudio {
        sample_rate: 48_000,
        samples: Arc::new(parking_lot::RwLock::new(vec![0.0f32; frames * 2])),
        decoded_frames: Arc::new(AtomicUsize::new(frames)),
        is_finished: Arc::new(AtomicBool::new(true)),
        total_frames: Arc::new(AtomicUsize::new(frames)),
    };
    let session = Arc::new(SongSession::new(backing, None, 0.0, 0.0));
    session.play();
    engine.attach_song(Arc::clone(&session));
    std::thread::sleep(Duration::from_millis(500));
    let pos = session.get_position_ms();
    assert!(
        (300.0..800.0).contains(&pos),
        "playback clock runs in real time while muted: {pos} ms after 500 ms"
    );

    // Output loss is still simulated, for the harness's output-loss checks.
    let events = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let seen = Arc::clone(&events);
    engine.on_output_state_changed(move |s| seen.lock().push(s));
    engine.simulate_output_loss(true);
    wait_for(|| events.lock().len() == 1);
    let held = session.get_position_ms();
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        (session.get_position_ms() - held).abs() < 1.0,
        "the clock stops while output is lost"
    );
    engine.simulate_output_loss(false);
    wait_for(|| events.lock().len() == 2);
    assert_eq!(
        *events.lock(),
        vec![AudioOutputStatus::Lost, AudioOutputStatus::Restored]
    );
}

fn wait_for(cond: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while !cond() {
        assert!(std::time::Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
}
