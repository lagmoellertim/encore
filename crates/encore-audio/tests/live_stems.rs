//! Live stems tests (bd-p3.15.13, doc-37 decisions 9 and 17).
//!
//! Verifies:
//! 1. A live buffer read back while written gives the same samples as the finished files,
//!    from any start position.
//! 2. A buffer that runs dry switches to the full mix once and stays on it to the end.

use encore_audio::{AudioEngine, LiveStems, StreamingAudio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

const SR: u32 = 44_100;

fn sine_interleaved(freq: f32, amp: f32, frames: usize, sr: u32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let v = (i as f32 * freq * std::f32::consts::TAU / sr as f32).sin() * amp;
        out.push(v);
        out.push(v);
    }
    out
}

#[test]
fn test_live_buffer_read_back_matches_finished_from_any_start_position() {
    let total_frames = SR as usize * 3; // 3 seconds of audio
    let inst_ref = sine_interleaved(330.0, 0.4, total_frames, SR);
    let voc_ref = sine_interleaved(440.0, 0.6, total_frames, SR);

    // Verify reading from various start positions concurrently while writing chunks
    let start_positions = [0usize, 1000, 5000, 22050, 44100];
    let chunk_size = 2048usize;

    for &start_pos in &start_positions {
        let live_test = LiveStems::new(
            total_frames,
            SR,
            StreamingAudio {
                sample_rate: SR,
                samples: Arc::new(parking_lot::RwLock::new(vec![0.0; total_frames * 2])),
                decoded_frames: Arc::new(AtomicUsize::new(total_frames)),
                is_finished: Arc::new(AtomicBool::new(true)),
                total_frames: Arc::new(AtomicUsize::new(total_frames)),
            },
        );

        let live_writer = live_test.clone();
        let inst_clone = inst_ref.clone();
        let voc_clone = voc_ref.clone();

        let writer_handle = std::thread::spawn(move || {
            let mut offset = 0;
            while offset < total_frames {
                let n = (total_frames - offset).min(chunk_size);
                let inst_chunk = &inst_clone[offset * 2..(offset + n) * 2];
                let voc_chunk = &voc_clone[offset * 2..(offset + n) * 2];
                live_writer.append_chunk(voc_chunk, inst_chunk);
                offset += n;
                std::thread::yield_now();
            }
            live_writer.finish();
        });

        // Reader starts from `start_pos`
        let mut read_frame = start_pos;
        let mut read_inst = Vec::with_capacity((total_frames - start_pos) * 2);
        let mut read_voc = Vec::with_capacity((total_frames - start_pos) * 2);

        while read_frame < total_frames {
            let available = live_test.instrumental.decoded_frames.load(Ordering::Acquire);
            if available > read_frame {
                let count = available - read_frame;
                {
                    let lock_i = live_test.instrumental.samples.read();
                    read_inst.extend_from_slice(&lock_i[read_frame * 2..(read_frame + count) * 2]);
                }
                {
                    let lock_v = live_test.vocals.samples.read();
                    read_voc.extend_from_slice(&lock_v[read_frame * 2..(read_frame + count) * 2]);
                }
                read_frame += count;
            } else if live_test.is_finished.load(Ordering::Acquire) {
                break;
            } else {
                std::thread::yield_now();
            }
        }

        writer_handle.join().expect("writer finished");

        assert_eq!(read_frame, total_frames);
        let expected_inst = &inst_ref[start_pos * 2..];
        let expected_voc = &voc_ref[start_pos * 2..];
        assert_eq!(
            read_inst, expected_inst,
            "instrumental samples from start_pos {} must match finished reference",
            start_pos
        );
        assert_eq!(
            read_voc, expected_voc,
            "vocal samples from start_pos {} must match finished reference",
            start_pos
        );
    }
}

#[test]
fn test_buffer_runs_dry_switches_to_full_mix_once_and_stays_to_end() {
    let engine = AudioEngine::new(None).expect("engine");

    let total_frames = SR as usize * 2; // 2 seconds
    let full_mix_freq = 1000.0f32;
    let stems_freq = 440.0f32;

    let full_mix_samples = sine_interleaved(full_mix_freq, 0.5, total_frames, SR);
    let full_mix = StreamingAudio {
        sample_rate: SR,
        samples: Arc::new(parking_lot::RwLock::new(full_mix_samples.clone())),
        decoded_frames: Arc::new(AtomicUsize::new(total_frames)),
        is_finished: Arc::new(AtomicBool::new(true)),
        total_frames: Arc::new(AtomicUsize::new(total_frames)),
    };

    let live = LiveStems::new(total_frames, SR, full_mix);

    // Write only 100 ms of stems audio (4410 frames) and leave is_finished = false
    let initial_frames = (0.10 * SR as f64) as usize;
    let stems_inst = sine_interleaved(stems_freq, 0.5, initial_frames, SR);
    let stems_voc = sine_interleaved(stems_freq, 0.5, initial_frames, SR);
    live.append_chunk(&stems_voc, &stems_inst);

    // Initial state: not fallen back, ready for playback
    assert!(!live.has_fallen_back.load(Ordering::Relaxed));
    assert!(live.is_ready_for_playback(initial_frames));

    // Create session and attach
    let session = live.create_session(0.0, 0.0);
    session.play();
    engine.attach_song(Arc::clone(&session));

    // Render audio in blocks of 256 frames
    let block_size = 256usize;
    let mut rendered = Vec::new();
    let mut buf = vec![0.0f32; block_size * 2];

    // Render 500 ms (around 22,050 frames)
    let render_frames = (0.50 * SR as f64) as usize;
    let mut done = 0;
    while done < render_frames {
        let n = block_size.min(render_frames - done);
        engine.render_samples(&mut buf[..n * 2]);
        rendered.extend_from_slice(&buf[..n * 2]);
        done += n;
    }

    // 1. Buffer ran dry: session and live stream must report has_fallen_back = true
    assert!(
        live.has_fallen_back.load(Ordering::Relaxed),
        "live stream must have fallen back to full mix when dry"
    );

    // 2. Frequency check:
    // Before 80 ms (~3500 frames), the signal is 440 Hz (live stems).
    // After 200 ms (~8820 frames), the crossfade is complete and the signal is 1000 Hz (full mix).
    // Check zero-crossing rate or cycle length around 300 ms to confirm 1000 Hz
    // 1000 Hz at 44.1 kHz has period ~44.1 samples
    let sample_at_300ms = (0.30 * SR as f64) as usize;
    let window = &rendered[sample_at_300ms * 2..(sample_at_300ms + 441) * 2];
    let zero_crossings = window
        .chunks_exact(2)
        .zip(window.chunks_exact(2).skip(1))
        .filter(|(a, b)| (a[0] <= 0.0 && b[0] > 0.0) || (a[0] >= 0.0 && b[0] < 0.0))
        .count();
    // In 441 samples (10 ms) of 1000 Hz, there should be ~20 zero crossings
    assert!(
        (18..=22).contains(&zero_crossings),
        "audio after fallback should have ~20 zero crossings in 10 ms (1000 Hz), got {}",
        zero_crossings
    );

    // 3. Now append more stems in the background to simulate split catching up later
    let extra_stems = sine_interleaved(stems_freq, 0.5, total_frames - initial_frames, SR);
    live.append_chunk(&extra_stems, &extra_stems);
    live.finish();

    // Render another 300 ms (up to 800 ms)
    let extra_frames = (0.30 * SR as f64) as usize;
    let mut done_extra = 0;
    let mut after_extra = Vec::new();
    while done_extra < extra_frames {
        let n = block_size.min(extra_frames - done_extra);
        engine.render_samples(&mut buf[..n * 2]);
        after_extra.extend_from_slice(&buf[..n * 2]);
        done_extra += n;
    }

    // It MUST STAY on full mix (1000 Hz) to the end: never switch back!
    let window_later = &after_extra[..441 * 2];
    let zero_crossings_later = window_later
        .chunks_exact(2)
        .zip(window_later.chunks_exact(2).skip(1))
        .filter(|(a, b)| (a[0] <= 0.0 && b[0] > 0.0) || (a[0] >= 0.0 && b[0] < 0.0))
        .count();
    assert!(
        (18..=22).contains(&zero_crossings_later),
        "audio after background finish must stay on full mix (1000 Hz), got {}",
        zero_crossings_later
    );
}
