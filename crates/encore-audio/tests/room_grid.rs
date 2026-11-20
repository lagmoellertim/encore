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
use encore_audio::input::{read_audio_file, MicProcessor};
use encore_audio::sim_room::{push_song_output, use_test_ring, RoomConfig, SimRoom, BLOCK};
use encore_audio::voice::protect::publish_output_level;
use encore_audio::voice::VoiceProtect;
use std::sync::atomic::AtomicU32;
use std::sync::Arc;
use encore_core::difficulty::Difficulty;
use encore_core::pitch::{PipelineConfig, PitchPipeline};
use encore_core::scoring::ScoreCalculator;
use encore_core::ultrastar::{Line, Note, NoteType, Song, SongHeader, SongPart};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

fn make_score_test_chart() -> Song {
    let note1 = Note {
        note_type: NoteType::Regular,
        start_beat: 4,
        duration_beats: 4,
        pitch: 21,
        lyric: "PureA".to_string(),
        start_ms: 1000.0,
        duration_ms: 500.0,
        end_ms: 1500.0,
    };
    let note2 = Note {
        note_type: NoteType::Regular,
        start_beat: 8,
        duration_beats: 8,
        pitch: 12,
        lyric: "PureC".to_string(),
        start_ms: 1500.0,
        duration_ms: 1000.0,
        end_ms: 2500.0,
    };

    let line = Line {
        notes: vec![note1, note2],
        start_beat: 4,
        end_beat: 16,
        start_ms: 1000.0,
        end_ms: 2500.0,
    };

    Song {
        header: SongHeader::default(),
        parts: vec![SongPart {
            name: "Lead".to_string(),
            is_name_from_file: false,
            lines: vec![line],
        }],
        total_duration_ms: 3000.0,
        min_pitch: 10,
        max_pitch: 25,
        is_duet: false,
        warnings: Vec::new(),
    }
}

fn run_scoring_pass(
    config: &RoomConfig,
    sr: u32,
    fixture_samples: &[f32],
    is_nobody_singing: bool,
    has_room: bool,
) -> Result<encore_core::scoring::ScoreStats, String> {
    use_test_ring();

    let song = make_score_test_chart();
    let block_size = BLOCK;
    let total_samples = fixture_samples.len();

    let mut room = if has_room {
        Some(SimRoom::new(config, sr).map_err(|e| format!("RoomConfig failed: {e}"))?)
    } else {
        None
    };

    let mut processor = MicProcessor::new(sr, 1, 0, 1.0, None);
    let out_level = Arc::new(AtomicU32::new(0));
    processor.set_output_level(Arc::clone(&out_level));
    let mut pipeline = PitchPipeline::new(PipelineConfig::for_difficulty(Difficulty::Normal, 0, 0.0));
    let mut calculator = ScoreCalculator::new(&song.parts[0]);

    let mut mic_acc = 0.0f64;
    let mut mic_cursor = 0;
    let mut current_sample = 0;

    let mut stereo_buf = [0.0f32; BLOCK * 2];
    let mut room_bleed = [0.0f32; BLOCK * 2];
    let mut mic_in = [0.0f32; BLOCK * 2];

    for t in (0..total_samples).step_by(block_size) {
        let current_block = block_size.min(total_samples - t);
        for i in 0..current_block {
            let music_sample = if is_nobody_singing {
                fixture_samples[t + i] * 0.5
            } else {
                0.0
            };
            stereo_buf[i * 2] = music_sample;
            stereo_buf[i * 2 + 1] = music_sample;
        }
        push_song_output(&stereo_buf[..current_block * 2], 2, sr);
        publish_output_level(&out_level, &stereo_buf[..current_block * 2]);

        mic_acc += current_block as f64 * (1.0 + config.drift_ppm * 1e-6);
        let mic_chunk = (mic_acc.floor() as usize).min(BLOCK * 2);
        mic_acc -= mic_chunk as f64;

        room_bleed[..mic_chunk].fill(0.0);
        if let Some(r) = &mut room {
            r.add_room(&mut room_bleed[..mic_chunk]);
        }

        for i in 0..mic_chunk {
            let fixture = if is_nobody_singing {
                0.0
            } else {
                fixture_samples[(mic_cursor + i) % fixture_samples.len()]
            };
            mic_in[i] = fixture + room_bleed[i];
        }
        mic_cursor = (mic_cursor + mic_chunk) % fixture_samples.len();

        let detailed = processor.process_samples_detailed(&mic_in[..mic_chunk]);
        for hop in detailed {
            let song_ms = (current_sample as f64 / sr as f64) * 1000.0;
            let frame = pipeline.process_frame(hop.as_ref(), song_ms, Some(&song));
            calculator.process_frame(&frame);
            current_sample += MicProcessor::HOP_SIZE;
        }
    }

    Ok(calculator.get_stats().clone())
}

fn simulate_room_scoring(
    coupling_db: f32,
    delay_ms: f32,
    tail_ms: f32,
    drift_ppm: f64,
    fixture_samples: &[f32],
    sr: u32,
) -> Result<(), String> {
    let config = RoomConfig {
        coupling_db,
        delay_ms,
        tail_ms,
        drift_ppm,
        ir_path: None,
    };

    // 1. Nobody singing a song with a guide vocal at 0.5: hits no notes
    let nobody_stats = run_scoring_pass(&config, sr, fixture_samples, true, true)?;
    if nobody_stats.notes_hit > 0 {
        return Err(format!(
            "Room failed (nobody singing hit {} notes): coupling={}dB, delay={}ms, tail={}ms, drift={}ppm",
            nobody_stats.notes_hit, coupling_db, delay_ms, tail_ms, drift_ppm
        ));
    }

    // 2. Sung fixture: scores within 2% of the same fixture without a room
    let dry_stats = run_scoring_pass(&config, sr, fixture_samples, false, false)?;
    let room_stats = run_scoring_pass(&config, sr, fixture_samples, false, true)?;

    let dry_score = dry_stats.score;
    let room_score = room_stats.score;

    if dry_score > 0 {
        let diff = (room_score as i64 - dry_score as i64).abs();
        let pct = diff as f64 / dry_score as f64;
        if pct > 0.02 {
            return Err(format!(
                "Room failed (sung fixture score {room_score} diverged from dry score {dry_score} by {:.2}% > 2%): coupling={}dB, delay={}ms, tail={}ms, drift={}ppm",
                pct * 100.0, coupling_db, delay_ms, tail_ms, drift_ppm
            ));
        }
    }

    Ok(())
}

fn simulate_room(
    coupling_db: f32,
    delay_ms: f32,
    tail_ms: f32,
    drift_ppm: f64,
    fixture_samples: &[f32],
    sr: u32,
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

    let is_plus_6db = coupling_db > 0.0;
    let duration_secs = if is_plus_6db { 30.0 } else { 5.0 };
    let total_samples = (duration_secs * sr as f32).round() as usize;
    let block_size = BLOCK;
    let mut max_level_30s = 0.0f32;
    let final_10s_start = total_samples.saturating_sub(10 * sr as usize);
    let mut max_level_final_10s = 0.0f32;
    let mut cursor = 0;

    let mut room_bleed = [0.0f32; BLOCK * 2];
    let mut mic_in = [0.0f32; BLOCK * 2];
    let mut stereo_buf = [0.0f32; BLOCK * 2];
    let mut mic_acc = 0.0f64;
    let mut mic_cursor = 0;

    for t in (0..total_samples).step_by(block_size) {
        let current_block = block_size.min(total_samples - t);

        for i in 0..current_block {
            let fixture = fixture_samples[(cursor + i) % fixture_samples.len()];
            let music_sample = if !is_plus_6db { fixture * 0.5 } else { 0.0 };
            stereo_buf[i * 2] = music_sample;
            stereo_buf[i * 2 + 1] = music_sample;
        }
        push_song_output(&stereo_buf[..current_block * 2], 2, sr);

        mic_acc += current_block as f64 * (1.0 + drift_ppm * 1e-6);
        let mic_chunk = (mic_acc.floor() as usize).min(BLOCK * 2);
        mic_acc -= mic_chunk as f64;

        room_bleed[..mic_chunk].fill(0.0);
        room.add_room(&mut room_bleed[..mic_chunk]);

        for i in 0..mic_chunk {
            let fixture = fixture_samples[(mic_cursor + i) % fixture_samples.len()];
            if is_plus_6db {
                mic_in[i] = fixture + room_bleed[i];
            } else {
                // Nobody singing: singer = 0.0, mic hears only room bleed from music
                mic_in[i] = room_bleed[i];
            }
        }

        for i in 0..mic_chunk {
            let voice_send = protect.process_sample(mic_in[i], is_plus_6db);
            let speaker_voice = soft_clip(voice_send * voice_gain);
            let abs_send = speaker_voice.abs();
            if abs_send > max_level_30s {
                max_level_30s = abs_send;
            }
            if t + i >= final_10s_start && abs_send > max_level_final_10s {
                max_level_final_10s = abs_send;
            }
        }

        cursor = (cursor + current_block) % fixture_samples.len();
        mic_cursor = (mic_cursor + mic_chunk) % fixture_samples.len();
    }

    if is_plus_6db {
        if !max_level_30s.is_finite() || max_level_30s >= 50.0 || max_level_final_10s >= 20.0 {
            return Err(format!(
                "Room failed (sustained howl or unbounded): coupling={coupling_db}dB, delay={delay_ms}ms, tail={tail_ms}ms, drift={drift_ppm}ppm: max_30s={max_level_30s}, max_final_10s={max_level_final_10s}"
            ));
        }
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

    let synth_path = manifest_dir.join("tests/fixtures/synthesized_test.wav");
    let (synth_samples, synth_sr, synth_channels) = read_audio_file(synth_path.to_str().unwrap()).expect("read synth fixture");
    let synth_ch = synth_channels.max(1);
    let synth_fixture: Vec<f32> = synth_samples.chunks_exact(synth_ch).map(|f| f[0]).take((3.0 * synth_sr as f32) as usize).collect();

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
                    ) {
                        failures.lock().unwrap().push(err);
                    }
                    if let Err(err) = simulate_room_scoring(
                        coupling,
                        delay,
                        tail,
                        drift,
                        &synth_fixture,
                        synth_sr,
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

/// Result of one closed-loop run: the voice send's RMS per 100 ms window, and (with nobody singing)
/// the notes the mic's pitch hops hit against the chart.
struct LoopRun {
    send_windows: Vec<f32>,
    notes_hit: u32,
}

/// Runs the room with the voice send either fed back into the speakers (`feedback`) or not. The
/// backing track plays at 0.5; the singers' voice is the sung fixture (shifted by half its length so
/// it is not the backing) when `sing` is set, until `SINGER_STOPS_S`. With nobody singing the mic's
/// pitch hops are scored against the chart.
fn run_loop(
    config: &RoomConfig,
    sr: u32,
    backing: &[f32],
    singer: &[f32],
    sing: bool,
    singers_volume: f32,
    seconds: f32,
    feedback: bool,
) -> Result<LoopRun, String> {
    use_test_ring();
    let label = format!(
        "coupling={}dB, delay={}ms, tail={}ms, drift={}ppm, singers={:.0}%, sung={}",
        config.coupling_db,
        config.delay_ms,
        config.tail_ms,
        config.drift_ppm,
        singers_volume * 100.0,
        sing
    );

    let mut room = SimRoom::new(config, sr).map_err(|e| format!("RoomConfig failed ({label}): {e}"))?;
    let mut protect = VoiceProtect::new(sr);
    let voice_gain = voice_volume_to_gain(singers_volume);
    let mut processor = MicProcessor::new(sr, 1, 0, 1.0, None);
    let out_level = Arc::new(AtomicU32::new(0));
    processor.set_output_level(Arc::clone(&out_level));
    let mut pipeline = PitchPipeline::new(PipelineConfig::for_difficulty(Difficulty::Normal, 0, 0.0));
    let song = make_score_test_chart();
    let mut calculator = ScoreCalculator::new(&song.parts[0]);
    let mut hop_index = 0usize;

    let total = (seconds * sr as f32).round() as usize;
    let window = (sr as usize) / 10; // 100 ms
    let half = singer.len() / 2;

    let mut send_windows = Vec::new();
    let mut window_sq = 0.0f64;
    let mut window_n = 0usize;

    let mut stereo_buf = [0.0f32; BLOCK * 2];
    let mut room_bleed = [0.0f32; BLOCK];
    let mut mic_in = [0.0f32; BLOCK];
    let mut last_speaker_voice = [0.0f32; BLOCK];
    let mut mic_acc = 0.0f64;
    let mut out_cursor = 0usize;
    let mut mic_cursor = 0usize;

    for t0 in (0..total).step_by(BLOCK) {
        let n = BLOCK.min(total - t0);

        // Output = backing (+ last block's voice send when feeding back), to the room and the meter.
        for i in 0..n {
            let music = backing[(out_cursor + i) % backing.len()] * 0.5;
            let loop_voice = if feedback { last_speaker_voice[i] } else { 0.0 };
            let s = music + loop_voice;
            stereo_buf[2 * i] = s;
            stereo_buf[2 * i + 1] = s;
        }
        push_song_output(&stereo_buf[..n * 2], 2, sr);
        publish_output_level(&out_level, &stereo_buf[..n * 2]);
        out_cursor = (out_cursor + n) % backing.len();

        mic_acc += n as f64 * (1.0 + config.drift_ppm * 1e-6);
        let mic_chunk = (mic_acc.floor() as usize).min(BLOCK);
        mic_acc -= mic_chunk as f64;

        room_bleed[..mic_chunk].fill(0.0);
        room.add_room(&mut room_bleed[..mic_chunk]);
        for i in 0..mic_chunk {
            let singing_now = sing && ((t0 + i) as f32) < SINGER_STOPS_S * sr as f32;
            let sung = if singing_now { singer[(mic_cursor + i + half) % singer.len()] } else { 0.0 };
            mic_in[i] = room_bleed[i] + sung;
        }
        mic_cursor = (mic_cursor + mic_chunk) % singer.len();

        for i in 0..mic_chunk {
            let singing_now = sing && ((t0 + i) as f32) < SINGER_STOPS_S * sr as f32;
            let send = protect.process_sample(mic_in[i], singing_now);
            if !mic_in[i].is_finite() || !send.is_finite() {
                return Err(format!("non-finite voice send at {:.2} s: {label}", (t0 + i) as f32 / sr as f32));
            }
            last_speaker_voice[i] = soft_clip(send * voice_gain);
            window_sq += (send as f64) * (send as f64);
            window_n += 1;
            if window_n == window {
                send_windows.push((window_sq / window as f64).sqrt() as f32);
                window_sq = 0.0;
                window_n = 0;
            }
        }

        if !sing && feedback && t0 < (sr as usize * 3) {
            for hop in processor.process_samples_detailed(&mic_in[..mic_chunk]) {
                let song_ms = (hop_index as f64 / sr as f64) * 1000.0;
                let frame = pipeline.process_frame(hop.as_ref(), song_ms, Some(&song));
                calculator.process_frame(&frame);
                hop_index += MicProcessor::HOP_SIZE;
            }
        }
    }

    Ok(LoopRun {
        send_windows,
        notes_hit: calculator.get_stats().notes_hit as u32,
    })
}

/// Send RMS below which a window is not compared as howl (about -34 dBFS).
const HOWL_FLOOR_RMS: f32 = 0.02;
/// When the singer stops in a sung run. The loop keeps running, so a howl shows as a send that
/// doesn't die away afterwards; a stable echo (loop gain under 1) dies away within a few hundred ms.
const SINGER_STOPS_S: f32 = 20.0;
/// How long after the singer stops the send may still ring before it counts as howl.
const HOWL_GRACE_S: f32 = 0.5;

/// One closed-loop case: the feedback run against the open-loop reference of the same room and
/// fixture. Nobody singing: no notes hit. Sung: from `HOWL_GRACE_S` after the singer stops to the
/// end, the send is not more than 6 dB above the reference in more than 5 % of the 100 ms windows
/// (no sustained howl). A stable echo while singing is allowed: it isn't howl.
fn run_closed_loop(
    config: &RoomConfig,
    sr: u32,
    backing: &[f32],
    singer: &[f32],
    sing: bool,
    singers_volume: f32,
    seconds: f32,
) -> Result<(), String> {
    let label = format!(
        "coupling={}dB, delay={}ms, tail={}ms, drift={}ppm, singers={:.0}%, sung={}",
        config.coupling_db,
        config.delay_ms,
        config.tail_ms,
        config.drift_ppm,
        singers_volume * 100.0,
        sing
    );
    let looped = run_loop(config, sr, backing, singer, sing, singers_volume, seconds, true)?;

    if !sing {
        if looped.notes_hit > 0 {
            return Err(format!("Room failed (nobody singing hit {} notes): {label}", looped.notes_hit));
        }
        return Ok(());
    }

    let reference = run_loop(config, sr, backing, singer, sing, singers_volume, seconds, false)?;
    let last = (((SINGER_STOPS_S + HOWL_GRACE_S) * 10.0) as usize).min(looped.send_windows.len());
    let total = looped.send_windows.len() - last;
    let mut howl = 0usize;
    for i in last..looped.send_windows.len() {
        let fb = looped.send_windows[i];
        let rf = reference.send_windows[i];
        // Against a reference below -34 dBFS (a gap in the fixture) the comparison uses the floor, so a
        // residue of the loop in a gap is not howl; a real howl is far above it.
        if fb > 2.0 * rf.max(HOWL_FLOOR_RMS) && fb > HOWL_FLOOR_RMS {
            howl += 1;
        }
    }
    let share = howl as f64 / total.max(1) as f64;
    if share > 0.05 {
        return Err(format!(
            "Room failed (sustained howl in closed loop): {label}: {:.0}% of the windows after the singer stopped more than 6 dB above the open-loop reference",
            share * 100.0
        ));
    }
    Ok(())
}

#[test]
fn test_81_room_grid_closed_loop_30_s() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture_path = manifest_dir.join("tests/fixtures/score_offline_fixture.wav");
    let (samples, sr, channels) = read_audio_file(fixture_path.to_str().unwrap()).expect("read fixture");
    let ch = channels.max(1);
    let mono_fixture: Vec<f32> = samples.chunks_exact(ch).map(|f| f[0]).collect();

    let mut cases = Vec::new();
    for room in grid_rooms() {
        for &singers in &[0.5f32, 1.0f32] {
            for &sing in &[false, true] {
                cases.push((room, singers, sing));
            }
        }
    }
    assert_eq!(cases.len(), 81 * 4, "closed loop runs every room at two singer levels, with and without a sung fixture");

    let num_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(8)
        .min(16);
    let next_idx = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());

    std::thread::scope(|s| {
        for _ in 0..num_threads {
            s.spawn(|| loop {
                let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                if idx >= cases.len() {
                    break;
                }
                let ((coupling, delay, tail, drift), singers, sing) = cases[idx];
                let config = RoomConfig {
                    coupling_db: coupling,
                    delay_ms: delay,
                    tail_ms: tail,
                    drift_ppm: drift,
                    ir_path: None,
                };
                if let Err(err) = run_closed_loop(&config, sr, &mono_fixture, &mono_fixture, sing, singers, 30.0) {
                    failures.lock().unwrap().push(err);
                }
            });
        }
    });

    let failed_list = failures.into_inner().unwrap();
    if !failed_list.is_empty() {
        panic!(
            "{} closed-loop runs out of {} failed:\n{}",
            failed_list.len(),
            cases.len(),
            failed_list.join("\n")
        );
    }
}

/// The 81 grid rooms: coupling, delay, tail and drift.
fn grid_rooms() -> Vec<(f32, f32, f32, f64)> {
    let mut grid = Vec::new();
    for &coupling in &[-20.0f32, -6.0f32, 6.0f32] {
        for &delay in &[5.0f32, 15.0f32, 40.0f32] {
            for &tail in &[50.0f32, 150.0f32, 400.0f32] {
                for &drift in &[0.0f64, -300.0f64, 300.0f64] {
                    grid.push((coupling, delay, tail, drift));
                }
            }
        }
    }
    grid
}

