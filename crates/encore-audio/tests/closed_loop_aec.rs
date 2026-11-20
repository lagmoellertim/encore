//! Closed-loop echo canceller regression (bd-p2.36.12).
//!
//! The live loop: the voice send goes to the voice bus, out of the speakers, back into the mic
//! and into the canceller's reference. Each block: pull the voice ring through a DriftResampler,
//! out = music + voice x voice_gain (clamped to +-1), push out into the ReferenceRing, mic =
//! coupling x out delayed 15 ms + 0.3 x coupling x out delayed 45 ms, then MicProcessor with AEC.
//! Every sample of the voice send must stay finite for 60 s.

use encore_audio::input::{MicLiveStatus, MicProcessor};
use encore_audio::voice::ring::{use_test_reference_ring, DriftResampler, ReferenceRing, VoiceRing, REFERENCE_RING_CAPACITY};
use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::Arc;

const SR: u32 = 44_100;
const BLOCK: usize = 128;

/// Runs the closed loop for `seconds` and returns the first non-finite voice-send sample, if any.
fn run_closed_loop(coupling: f32, voice_gain: f32, seconds: f32) -> Option<(usize, f32)> {
    let ref_ring = Arc::new(ReferenceRing::new(REFERENCE_RING_CAPACITY));
    use_test_reference_ring(Arc::clone(&ref_ring));
    let voice_ring = Arc::new(VoiceRing::new(8192));
    let mut proc = MicProcessor::with_voice_send_and_aec(
        SR,
        1,
        0,
        Arc::new(AtomicU32::new(1.0f32.to_bits())),
        None,
        Arc::new(AtomicBool::new(true)),
        Arc::new(MicLiveStatus::new()),
        Arc::new(RwLock::new(None)),
        Some(Arc::clone(&voice_ring)),
        Some(20.0),
        Some(Arc::clone(&ref_ring)),
    );
    let mut res = DriftResampler::new(SR, SR, 256);
    let delay = (0.015 * SR as f32) as usize;
    let mut hist = vec![0.0f32; SR as usize];
    let mut hpos = 0usize;
    let mut seed = 1u32;
    let mut voice = vec![0.0f32; 256];
    let blocks = (SR as f32 * seconds) as usize / BLOCK;
    for b in 0..blocks {
        let mut out = [0.0f32; BLOCK];
        let mut mic = [0.0f32; BLOCK];
        res.pull(&voice_ring, &mut voice[..2 * BLOCK]);
        for i in 0..BLOCK {
            let t = (b * BLOCK + i) as f32 / SR as f32;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = ((seed >> 9) as f32 / (1u32 << 23) as f32 - 1.0) * 0.05;
            let music = 0.2 * (2.0 * std::f32::consts::PI * 220.0 * t).sin()
                + 0.15 * (2.0 * std::f32::consts::PI * 330.0 * t).sin()
                + noise;
            let v = voice[2 * i] * voice_gain;
            out[i] = (music + v).clamp(-1.0, 1.0);
            hist[hpos] = out[i];
            let d = hist[(hpos + hist.len() - delay) % hist.len()];
            let d2 = hist[(hpos + hist.len() - delay * 3) % hist.len()];
            hpos = (hpos + 1) % hist.len();
            mic[i] = coupling * d + 0.3 * coupling * d2;
        }
        ref_ring.push_mono(&out, SR);
        proc.process_block(&mic);
        if let Some(i) = voice[..2 * BLOCK].iter().position(|x| !x.is_finite()) {
            return Some((b * BLOCK + i / 2, voice[i]));
        }
    }
    None
}

#[test]
fn closed_loop_stays_finite_for_60_s() {
    let cases = [(0.5f32, 0.5f32), (0.5, 4.0), (1.0, 0.5), (1.0, 4.0), (2.0, 0.5), (2.0, 4.0)];
    let mut failures = Vec::new();
    std::thread::scope(|s| {
        let handles: Vec<_> = cases
            .iter()
            .map(|&(c, g)| s.spawn(move || (c, g, run_closed_loop(c, g, 60.0))))
            .collect();
        for h in handles {
            let (c, g, result) = h.join().unwrap();
            if let Some((idx, x)) = result {
                failures.push(format!("coupling {c}, voice gain {g}: non-finite {x} at sample {idx}"));
            }
        }
    });
    assert!(failures.is_empty(), "closed loop went non-finite:\n{}", failures.join("\n"));
}
