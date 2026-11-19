//! 81-room grid offline simulation (doc-35, component 5).
//!
//! Runs the voice path with simulated room offline on 81 rooms:
//! - Coupling: -20 dB, -6 dB, +6 dB
//! - Delay: 5 ms, 15 ms, 40 ms
//! - Tail: 50 ms, 150 ms, 400 ms
//! - Drift: 0 ppm, -300 ppm, +300 ppm
//! At Singers 100% (+12 dB) with sung fixture, ensuring no sustained howl,
//! bounded over 30 s, failures name the room, runtime < 60 s.

use encore_audio::dsp::{soft_clip, voice_volume_to_gain};
use encore_audio::input::read_audio_file;
use encore_audio::sim_room::{push_song_output, use_test_ring, RoomConfig, SimRoom, BLOCK};
use encore_audio::voice::VoiceProtect;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

fn simulate_room(
    coupling_db: f32,
    delay_ms: f32,
    tail_ms: f32,
    drift_ppm: f64,
    fixture_samples: &[f32],
    sr: u32,
    duration_secs: f32,
) -> Result<(), String> {
    use_test_ring();

    let config = RoomConfig {
        coupling_db,
        delay_ms,
        tail_ms,
        drift_ppm,
        ir_path: None,
    };

    let mut room = SimRoom::new(&config, sr).map_err(|e| {
        format!("RoomConfig failed for coupling={coupling_db}, delay={delay_ms}, tail={tail_ms}, drift={drift_ppm}: {e}")
    })?;

    let mut protect = VoiceProtect::new(sr);
    let voice_gain = voice_volume_to_gain(1.0); // 4.0 (+12 dB)

    let total_samples = (duration_secs * sr as f32).round() as usize;
    let block_size = BLOCK;
    let mut max_level_30s = 0.0f32;
    let final_10s_start = total_samples.saturating_sub(10 * sr as usize);
    let mut max_level_final_10s = 0.0f32;
    let mut cursor = 0;

    let mut room_bleed = [0.0f32; BLOCK];
    let mut stereo_buf = [0.0f32; BLOCK * 2];

    for t in (0..total_samples).step_by(block_size) {
        let current_block = block_size.min(total_samples - t);
        room_bleed[..current_block].fill(0.0);
        room.add_room(&mut room_bleed[..current_block]);

        for i in 0..current_block {
            let singer = fixture_samples[(cursor + i) % fixture_samples.len()];
            let mic_in = singer + room_bleed[i];
            let send_raw = protect.process_sample(mic_in, true) * voice_gain;
            let send_clipped = soft_clip(send_raw);

            stereo_buf[i * 2] = send_clipped;
            stereo_buf[i * 2 + 1] = send_clipped;

            let abs_send = send_raw.abs();
            if abs_send > max_level_30s {
                max_level_30s = abs_send;
            }
            if t + i >= final_10s_start && abs_send > max_level_final_10s {
                max_level_final_10s = abs_send;
            }
        }

        cursor = (cursor + current_block) % fixture_samples.len();
        push_song_output(&stereo_buf[..current_block * 2], 2, sr);
    }

    if !max_level_30s.is_finite() || max_level_30s >= 50.0 || max_level_final_10s >= 20.0 {
        return Err(format!(
            "Room failed (sustained howl or unbounded): coupling={coupling_db}dB, delay={delay_ms}ms, tail={tail_ms}ms, drift={drift_ppm}ppm: max_30s={max_level_30s}, max_final_10s={max_level_final_10s}"
        ));
    }

    Ok(())
}

#[test]
fn test_81_room_grid_no_sustained_howl_bounded_30_s() {
    let start_time = Instant::now();

    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture_path = manifest_dir.join("tests/fixtures/score_offline_fixture.wav");
    let (samples, sr, channels) = read_audio_file(fixture_path.to_str().unwrap()).expect("read fixture");
    let ch = channels.max(1);
    let mono_fixture: Vec<f32> = samples.chunks_exact(ch).map(|f| f[0]).collect();

    let couplings = [-20.0f32, -6.0f32, 6.0f32];
    let delays = [5.0f32, 15.0f32, 40.0f32];
    let tails = [50.0f32, 150.0f32, 400.0f32];
    let drifts = [0.0f64, -300.0f64, 300.0f64];

    let mut grid = Vec::new();
    for &coupling in &couplings {
        for &delay in &delays {
            for &tail in &tails {
                for &drift in &drifts {
                    grid.push((coupling, delay, tail, drift));
                }
            }
        }
    }
    assert_eq!(grid.len(), 81, "Must test exactly 81 room combinations");

    let num_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(8)
        .min(16);

    let next_idx = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());

    std::thread::scope(|s| {
        for _ in 0..num_threads {
            s.spawn(|| {
                loop {
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    if idx >= grid.len() {
                        break;
                    }
                    let (coupling, delay, tail, drift) = grid[idx];
                    if let Err(err) = simulate_room(
                        coupling,
                        delay,
                        tail,
                        drift,
                        &mono_fixture,
                        sr,
                        30.0,
                    ) {
                        failures.lock().unwrap().push(err);
                    }
                }
            });
        }
    });

    let failed_list = failures.into_inner().unwrap();
    if !failed_list.is_empty() {
        panic!(
            "{} out of 81 rooms failed:\n{}",
            failed_list.len(),
            failed_list.join("\n")
        );
    }

    let elapsed = start_time.elapsed();
    eprintln!("81 room grid completed in {:.2?} (target < 60s)", elapsed);
    assert!(
        elapsed.as_secs() < 60,
        "Suite took {:?}, must complete in < 60 s",
        elapsed
    );
}
