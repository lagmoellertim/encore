//! Near-voice check on the pitch path: bleed from the speakers must not reach
//! scoring, while a singer over that bleed keeps their voiced hops.

use encore_audio::input::{read_audio_file, MicProcessor};
use encore_audio::sim_room::{push_song_output, use_test_ring, RoomConfig, SimRoom, BLOCK};
use encore_audio::voice::protect::publish_output_level;
use std::path::Path;
use std::sync::atomic::AtomicU32;
use std::sync::Arc;

const SR: u32 = 48_000;
/// Singer level at the mic relative to the fixture (the bleed reaches the mic at about the fixture's level).
const SINGER_GAIN: f32 = 3.0;
/// Bleed-only lead-in before the singer starts (two seconds: the program starts after its silence).
const LEAD_IN_SAMPLES: usize = 96_000;

fn fixture() -> Vec<f32> {
    fixture_named("score_offline_fixture.wav")
}

fn fixture_named(name: &str) -> Vec<f32> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let (samples, sr, channels) = read_audio_file(path.to_str().unwrap()).expect("read fixture");
    assert_eq!(sr, SR);
    samples
        .chunks_exact(channels.max(1))
        .map(|f| f[0])
        .collect()
}

/// Runs the speakers (the fixture at 0.5, optionally a sung voice) through a room at -6 dB and
/// returns how many pitch hops reached scoring.
/// Timestamps (ms) of the pitch hops that reached scoring.
fn hops_to_scoring(song: &[f32], sung: Option<&[f32]>, play_song: bool, publish: bool) -> Vec<f64> {
    use_test_ring();
    let config = RoomConfig {
        coupling_db: -6.0,
        delay_ms: 15.0,
        tail_ms: 50.0,
        drift_ppm: 0.0,
        ir_path: None,
    };
    let mut room = SimRoom::new(&config, SR).expect("room");
    let (tx, rx) = crossbeam_channel::unbounded();
    let mut processor = MicProcessor::new(SR, 1, 0, 1.0, Some(tx));
    processor.set_timestamp_enabled(true);
    let out_level = Arc::new(AtomicU32::new(0));
    processor.set_output_level(Arc::clone(&out_level));

    let chunk = 480; // 10 ms
    let total = (4.0 * SR as f32) as usize;
    let mut stereo = [0.0f32; BLOCK * 2];
    let mut bleed = [0.0f32; BLOCK];
    let mut mic = [0.0f32; BLOCK];
    let mut cursor = 0usize;
    let mut pos = 0usize;
    while pos < total {
        let n = chunk.min(total - pos);
        for i in 0..n {
            let s = if play_song {
                0.5 * song[(cursor + i) % song.len()]
            } else {
                0.0
            };
            stereo[2 * i] = s;
            stereo[2 * i + 1] = s;
        }
        push_song_output(&stereo[..2 * n], 2, SR);
        if publish {
            publish_output_level(&out_level, &stereo[..2 * n]);
        }
        bleed[..n].fill(0.0);
        room.add_room(&mut bleed[..n]);
        for i in 0..n {
            // The singer is +12 dB over the bleed at the mic, as a singer holding the mic is.
            // A bleed-only lead-in of one second, as a song's intro: the near-voice check learns the
            // coupling there before anyone sings.
            let singing = !play_song || pos + i >= LEAD_IN_SAMPLES;
            let voice = match sung {
                Some(v) if singing => SINGER_GAIN * v[(cursor + i) % v.len()],
                _ => 0.0,
            };
            mic[i] = voice + bleed[i];
        }
        processor.process_block(&mic[..n]);
        cursor = (cursor + n) % song.len();
        pos += n;
    }
    // Every hop is sent; only the ones carrying a pitch go to scoring.
    rx.try_iter()
        .filter_map(|h: encore_audio::PitchHop| h.pitch.and_then(|p| p.timestamp_ms))
        .collect()
}

#[test]
fn bleed_alone_sends_no_hop_to_scoring() {
    let sent = hops_to_scoring(&fixture(), None, true, true).len();
    assert_eq!(sent, 0, "speaker bleed alone sent {sent} hops to scoring");
}

#[test]
fn silent_output_lets_every_hop_score() {
    let dry = hops_to_scoring(&fixture(), Some(&fixture()), false, true).len();
    assert!(
        dry > 100,
        "a sung fixture with nothing playing should score every voiced hop, got {dry}"
    );
}

#[test]
fn sung_over_bleed_keeps_98_percent_of_voiced_hops() {
    // The shorter synthesized voice keeps the singer clear of soft clipping at +12 dB over the bleed.
    let voice = fixture_named("synthesized_test.wav");
    // Denominator: the same mixed signal with the output level not published, so every voiced hop
    // passes and the count isolates what the near-voice check drops.
    let lead_in_ms = LEAD_IN_SAMPLES as f64 * 1000.0 / SR as f64;
    let after = |v: Vec<f64>| v.into_iter().filter(|&t| t >= lead_in_ms).count();
    // The speakers play the steady score fixture; the singer is the synthesized voice.
    // Quieter program, so the singer's +12 dB over the bleed stays inside the linear range.
    let program: Vec<f32> = fixture().iter().map(|x| 0.2 * x).collect();
    let voiced = after(hops_to_scoring(&program, Some(&voice), true, false));
    let over_bleed = after(hops_to_scoring(&program, Some(&voice), true, true));
    assert!(voiced > 0);
    let kept = over_bleed as f64 / voiced as f64;
    assert!(
        kept >= 0.98,
        "singer over bleed kept {:.1} % of voiced hops ({over_bleed} of {voiced})",
        kept * 100.0
    );
}
