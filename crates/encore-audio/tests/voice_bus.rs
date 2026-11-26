//! The voice bus: a slot's signal reaches the output at the bus gain, attach
//! and detach fade without clicks, and the bus holds eight slots.

use encore_audio::{AudioEngine, VoiceRing};
use std::sync::Arc;

const SR: u32 = 48_000;
const BLOCK: usize = 256;

fn render_block(engine: &AudioEngine) -> Vec<f32> {
    let mut buf = vec![0.0f32; BLOCK * 2];
    engine.render_samples(&mut buf);
    buf
}

/// A mic that feeds its ring as the output reads it (a steady mic, not a one-second backlog: a
/// backlog is skipped, see `DriftResampler::pull`).
struct Mic {
    next: usize,
    freq: f32,
    amp: f32,
}

impl Mic {
    fn new(freq: f32, amp: f32) -> Self {
        Self { next: 0, freq, amp }
    }

    fn feed(&mut self, ring: &VoiceRing, frames: usize) {
        let block: Vec<f32> = (self.next..self.next + frames)
            .flat_map(|i| {
                let v = (i as f32 * self.freq * std::f32::consts::TAU / SR as f32).sin() * self.amp;
                [v, v]
            })
            .collect();
        self.next += frames;
        ring.push(&block);
    }
}

/// Feeds one block from the mic, then renders one block.
fn fed_block(engine: &AudioEngine, ring: &VoiceRing, mic: &mut Mic) -> Vec<f32> {
    mic.feed(ring, BLOCK);
    render_block(engine)
}

fn left(samples: &[f32]) -> Vec<f32> {
    samples.as_chunks::<2>().0.iter().map(|f| f[0]).collect()
}

#[test]
fn slot_sine_reaches_output_at_bus_gain() {
    let engine = AudioEngine::new_offline(SR, None);
    let ring = Arc::new(VoiceRing::new(65_536));
    let mut mic = Mic::new(1000.0, 0.5);
    mic.feed(&ring, 1024);
    engine
        .attach_voice(Arc::clone(&ring), SR, 1024)
        .expect("a free slot");
    engine.set_voice_gain(0.5);

    let mut out = Vec::new();
    for _ in 0..40 {
        out.extend(fed_block(&engine, &ring, &mut mic));
    }
    // Past the 20 ms fade-in and the limiter's lookahead, the sine's peak is its amplitude times the bus gain.
    let settled = &left(&out)[6_000..];
    let peak = settled.iter().fold(0f32, |m, s| m.max(s.abs()));
    assert!(
        (peak - 0.25).abs() < 0.01,
        "peak {peak}, expected 0.25 (0.5 sine at bus gain 0.5)"
    );
}

#[test]
fn attach_and_detach_fade_without_clicks() {
    let engine = AudioEngine::new_offline(SR, None);
    let ring = Arc::new(VoiceRing::new(65_536));
    let mut mic = Mic::new(1000.0, 0.5);
    mic.feed(&ring, 1024);

    let mut out = Vec::new();
    for _ in 0..4 {
        out.extend(render_block(&engine));
    }
    let slot = engine
        .attach_voice(Arc::clone(&ring), SR, 1024)
        .expect("a free slot");
    for _ in 0..20 {
        out.extend(fed_block(&engine, &ring, &mut mic));
    }
    engine.detach_voice(slot);
    for _ in 0..20 {
        out.extend(fed_block(&engine, &ring, &mut mic));
    }

    let samples = left(&out);
    // A 1 kHz, 0.5 sine's largest second difference is about 0.009; a click is far larger.
    let worst = samples
        .windows(3)
        .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
        .fold(0f32, f32::max);
    assert!(worst < 0.02, "second difference {worst} is a click");
    assert!(
        samples[samples.len() - BLOCK..].iter().all(|&s| s == 0.0),
        "output not silent after the detach fade"
    );
    assert_eq!(
        engine.debug_state().voice_bus.live_slots,
        0,
        "detached slot is freed after its fade"
    );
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
    assert!(
        engine
            .attach_voice(Arc::new(VoiceRing::new(4_096)), SR, 1024)
            .is_none(),
        "a ninth slot is refused"
    );
    assert_eq!(engine.debug_state().voice_bus.live_slots, 8);
}

#[test]
fn pause_mutes_voice_bus_within_20_ms_and_resume_restores_it() {
    let engine = AudioEngine::new_offline(SR, None);
    let ring = Arc::new(VoiceRing::new(65_536));
    let mut mic = Mic::new(440.0, 0.5);
    mic.feed(&ring, 1024);
    engine
        .attach_voice(Arc::clone(&ring), SR, 1024)
        .expect("a free slot");
    engine.set_voice_gain(encore_audio::volume_to_gain(0.5));

    // Settle past attach fade-in
    for _ in 0..20 {
        let _ = fed_block(&engine, &ring, &mut mic);
    }
    let playing = engine.debug_state().voice_bus;
    assert!(
        playing.level_dbfs > -40.0,
        "expected audible voice bus, got {:.1} dBFS",
        playing.level_dbfs
    );
    assert!(playing.muted_reason.is_none());

    // Pause: must reach silence within 20 ms fade (960 frames at 48 kHz) plus the limiter lookahead (240 frames = 5 ms).
    engine.set_voice_paused(true);
    let mut fade_buf = vec![0.0f32; (960 + 240) * 2];
    mic.feed(&ring, 1200);
    engine.render_samples(&mut fade_buf);
    let after_pause = fed_block(&engine, &ring, &mut mic);
    assert!(
        after_pause.iter().all(|&s| s == 0.0),
        "voice bus must be silent after 20 ms pause fade"
    );
    let paused_state = engine.debug_state().voice_bus;
    assert_eq!(paused_state.muted_reason.as_deref(), Some("paused"));
    assert!(
        paused_state.level_dbfs <= -119.0,
        "expected silent level_dbfs, got {}",
        paused_state.level_dbfs
    );

    // Resume: voice returns smoothly
    engine.set_voice_paused(false);
    for _ in 0..20 {
        let _ = fed_block(&engine, &ring, &mut mic);
    }
    let resumed = engine.debug_state().voice_bus;
    assert!(resumed.muted_reason.is_none());
    assert!(
        (resumed.level_dbfs - playing.level_dbfs).abs() < 0.5,
        "resumed level {:.1} dBFS did not match playing level {:.1} dBFS",
        resumed.level_dbfs,
        playing.level_dbfs
    );
}

#[test]
fn mic_gain_scales_voice_send_4x_between_200_and_50_percent() {
    use encore_audio::input::{MicLiveStatus, MicProcessor};
    use std::sync::atomic::{AtomicBool, AtomicU32};

    let measure_rms = |gain: f32| -> f32 {
        let engine = AudioEngine::new_offline(SR, None);
        engine.set_voice_gain(encore_audio::volume_to_gain(0.5));
        let ring = Arc::new(VoiceRing::new(65_536));
        let mut proc = MicProcessor::with_voice_send(
            SR,
            1,
            0,
            Arc::new(AtomicU32::new(gain.to_bits())),
            None,
            Arc::new(AtomicBool::new(false)),
            Arc::new(MicLiveStatus::new()),
            Arc::new(parking_lot::RwLock::new(None)),
            Some(Arc::clone(&ring)),
        );
        // Feed 0.5 s of 440 Hz mono tone at 0.25 amplitude in 256-frame chunks.
        let mono: Vec<f32> = (0..24_000)
            .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / SR as f32).sin() * 0.25)
            .collect();
        engine
            .attach_voice(Arc::clone(&ring), SR, 512)
            .expect("slot");
        // The mic and the output run together, a block each, as they do live.
        for chunk in mono.chunks(256).take(94) {
            proc.process_block(chunk);
            let _ = render_block(&engine);
        }
        engine.debug_state().voice_bus.level_rms
    };

    let rms_200 = measure_rms(2.0);
    let rms_50 = measure_rms(0.5);
    let ratio = rms_200 / rms_50.max(1e-9);
    assert!(
        rms_50 > 0.001,
        "50% mic should be audible on bus, got rms {rms_50}"
    );
    assert!(
        (ratio - 4.0).abs() < 0.1,
        "200% vs 50% mic gain ratio was {ratio:.3}x (rms_200={rms_200:.5}, rms_50={rms_50:.5}), expected 4.0x"
    );
}
