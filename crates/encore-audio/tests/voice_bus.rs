//! The voice bus (doc-35, component 2): a slot's signal reaches the output at the bus gain, attach
//! and detach fade without clicks, and the bus holds eight slots.

use encore_audio::{AudioEngine, VoiceRing};
use std::sync::Arc;

const SR: u32 = 48_000;
const BLOCK: usize = 256;

/// Interleaved stereo sine at `freq` Hz.
fn tone(freq: f32, amp: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .flat_map(|i| {
            let v = (i as f32 * freq * std::f32::consts::TAU / SR as f32).sin() * amp;
            [v, v]
        })
        .collect()
}

fn render_block(engine: &AudioEngine) -> Vec<f32> {
    let mut buf = vec![0.0f32; BLOCK * 2];
    engine.render_samples(&mut buf);
    buf
}

fn left(samples: &[f32]) -> Vec<f32> {
    samples.chunks_exact(2).map(|f| f[0]).collect()
}

#[test]
fn slot_sine_reaches_output_at_bus_gain() {
    let engine = AudioEngine::new_offline(SR, None);
    let ring = Arc::new(VoiceRing::new(65_536));
    ring.push(&tone(1000.0, 0.5, 48_000));
    engine.attach_voice(Arc::clone(&ring), SR, 1024).expect("a free slot");
    engine.set_voice_gain(0.5);

    let mut out = Vec::new();
    for _ in 0..40 {
        out.extend(render_block(&engine));
    }
    // Past the 20 ms fade-in and the limiter's lookahead, the sine's peak is its amplitude times the bus gain.
    let settled = &left(&out)[6_000..];
    let peak = settled.iter().fold(0f32, |m, s| m.max(s.abs()));
    assert!((peak - 0.25).abs() < 0.01, "peak {peak}, expected 0.25 (0.5 sine at bus gain 0.5)");
}

#[test]
fn attach_and_detach_fade_without_clicks() {
    let engine = AudioEngine::new_offline(SR, None);
    let ring = Arc::new(VoiceRing::new(65_536));
    ring.push(&tone(1000.0, 0.5, 48_000));

    let mut out = Vec::new();
    for _ in 0..4 {
        out.extend(render_block(&engine));
    }
    let slot = engine.attach_voice(Arc::clone(&ring), SR, 1024).expect("a free slot");
    for _ in 0..20 {
        out.extend(render_block(&engine));
    }
    engine.detach_voice(slot);
    for _ in 0..20 {
        out.extend(render_block(&engine));
    }

    let samples = left(&out);
    // A 1 kHz, 0.5 sine's largest second difference is about 0.009; a click is far larger.
    let worst = samples.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).fold(0f32, f32::max);
    assert!(worst < 0.02, "second difference {worst} is a click");
    assert!(samples[samples.len() - BLOCK..].iter().all(|&s| s == 0.0), "output not silent after the detach fade");
    assert_eq!(engine.debug_state().voice_bus.live_slots, 0, "detached slot is freed after its fade");
}

#[test]
fn the_bus_holds_eight_slots_and_no_more() {
    let engine = AudioEngine::new_offline(SR, None);
    let mut slots = Vec::new();
    for _ in 0..8 {
        let ring = Arc::new(VoiceRing::new(4_096));
        slots.push(engine.attach_voice(ring, SR, 1024));
    }
    assert!(slots.iter().all(|s| s.is_some()), "eight slots attach");
    assert!(engine.attach_voice(Arc::new(VoiceRing::new(4_096)), SR, 1024).is_none(), "a ninth slot is refused");
    assert_eq!(engine.debug_state().voice_bus.live_slots, 8);
}
