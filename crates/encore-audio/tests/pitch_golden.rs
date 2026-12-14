use encore_audio::input::{read_audio_file, write_wav_file, MicProcessor};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GoldenFrame {
    pub frame: usize,
    pub voiced: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midi: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub freq: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clarity: Option<f32>,
}

fn generate_synthesized_fixture(path: &Path) -> anyhow::Result<()> {
    let sample_rate = 48000u32;
    let mut samples: Vec<f32> = Vec::new();

    // 1. Silence gap (0.5 s)
    samples.extend(vec![0.0f32; (sample_rate as f32 * 0.5) as usize]);

    // 2. Pure tone A4 (440.0 Hz, MIDI 69.0) for 1.0 s
    let a4_samples = (sample_rate as f32 * 1.0) as usize;
    for i in 0..a4_samples {
        let t = i as f32 / sample_rate as f32;
        samples.push(0.25 * (2.0 * PI * 440.0 * t).sin());
    }

    // 3. Pure tone C4 (261.6256 Hz, MIDI 60.0) for 1.0 s
    let c4_samples = (sample_rate as f32 * 1.0) as usize;
    for i in 0..c4_samples {
        let t = i as f32 / sample_rate as f32;
        samples.push(0.25 * (2.0 * PI * 261.625_58 * t).sin());
    }

    // 4. Slow glide over two octaves: C3 (130.8128 Hz) to C5 (523.2511 Hz) for 2.0 s
    let glide_duration = 2.0f32;
    let glide_samples = (sample_rate as f32 * glide_duration) as usize;
    let f0 = 130.81278f32;
    let f1 = 523.25113f32;
    for i in 0..glide_samples {
        let t = i as f32 / sample_rate as f32;
        // Phase integral: phi(t) = 2*pi * (f0 * t + ((f1 - f0) / (2 * T)) * t^2)
        let phi = 2.0 * PI * (f0 * t + ((f1 - f0) / (2.0 * glide_duration)) * t * t);
        samples.push(0.25 * phi.sin());
    }

    // 5. Silence gap (0.5 s)
    samples.extend(vec![0.0f32; (sample_rate as f32 * 0.5) as usize]);

    // 6. Vibrato (1.5 s): Center A3 (220.0 Hz), rate 5.5 Hz, depth 1.0 semitone
    let vib_samples = (sample_rate as f32 * 1.5) as usize;
    let center_freq = 220.0f32;
    let vib_rate = 5.5f32;
    let mut phase = 0.0f32;
    for i in 0..vib_samples {
        let t = i as f32 / sample_rate as f32;
        let instant_freq = center_freq * 2.0f32.powf((2.0 * PI * vib_rate * t).sin() / 12.0);
        phase += 2.0 * PI * instant_freq / sample_rate as f32;
        samples.push(0.25 * phase.sin());
    }

    // 7. Low "breath" burst below 75 Hz: 50.0 Hz with Hann envelope for 0.5 s
    let breath_samples = (sample_rate as f32 * 0.5) as usize;
    for i in 0..breath_samples {
        let t = i as f32 / sample_rate as f32;
        let hann = 0.5 * (1.0 - (2.0 * PI * t / 0.5).cos());
        samples.push(0.4 * (2.0 * PI * 50.0 * t).sin() * hann);
    }

    // 8. Silence gap (0.5 s)
    samples.extend(vec![0.0f32; (sample_rate as f32 * 0.5) as usize]);

    write_wav_file(path.to_str().unwrap(), &samples, sample_rate)?;
    Ok(())
}

fn process_audio_frames(samples: &[f32], sample_rate: u32, chunk_size: usize) -> Vec<GoldenFrame> {
    // The highest mic gain the app allows (MIC_GAIN_MAX); the fixture was tuned for a hot input
    let mut processor = MicProcessor::new(sample_rate, 1, 0, 2.0, None);
    let mut all_frames = Vec::new();
    let mut frame_idx = 0;

    for chunk in samples.chunks(chunk_size) {
        let detailed = processor.process_samples_detailed(chunk);
        for hop in detailed {
            match hop {
                Some(res) => {
                    all_frames.push(GoldenFrame {
                        frame: frame_idx,
                        voiced: true,
                        midi: Some(((res.midi_note * 100.0).round()) / 100.0),
                        freq: Some(((res.frequency * 100.0).round()) / 100.0),
                        clarity: Some(((res.clarity * 100.0).round()) / 100.0),
                    });
                }
                None => {
                    all_frames.push(GoldenFrame {
                        frame: frame_idx,
                        voiced: false,
                        midi: None,
                        freq: None,
                        clarity: None,
                    });
                }
            }
            frame_idx += 1;
        }
    }

    all_frames
}

#[test]
fn pitch_golden() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixtures_dir = manifest_dir.join("tests").join("fixtures");
    std::fs::create_dir_all(&fixtures_dir).expect("Failed to create fixtures dir");

    let synth_wav = fixtures_dir.join("synthesized_test.wav");
    let synth_golden = fixtures_dir.join("synthesized_test.golden.json");

    if !synth_wav.exists() {
        println!("Synthesizing test fixture to {:?}", synth_wav);
        generate_synthesized_fixture(&synth_wav).expect("Failed to generate synthesized fixture");
    }

    // Load fixture
    let (samples, sample_rate, _channels) =
        read_audio_file(&synth_wav).expect("Failed to read synthesized fixture");

    // Process at 10 ms chunks (480 samples at 48kHz)
    let chunk_size = ((sample_rate as f32) * 0.010).round() as usize;
    let run_frames = process_audio_frames(&samples, sample_rate, chunk_size);

    assert!(
        !run_frames.is_empty(),
        "MicProcessor produced no frames from fixture"
    );

    let update_golden = std::env::var("UPDATE_GOLDEN").is_ok() || !synth_golden.exists();

    if update_golden {
        let json =
            serde_json::to_string_pretty(&run_frames).expect("Failed to serialize golden json");
        // Ends in a newline, as Prettier (format-check-web) wants it.
        std::fs::write(&synth_golden, json + "\n").expect("Failed to write golden json");
        println!(
            "Wrote updated golden baseline to {:?} ({} frames)",
            synth_golden,
            run_frames.len()
        );
    }

    // Load baseline and compare
    let baseline_str =
        std::fs::read_to_string(&synth_golden).expect("Failed to read golden baseline");
    let baseline_frames: Vec<GoldenFrame> =
        serde_json::from_str(&baseline_str).expect("Failed to parse golden baseline json");

    assert_eq!(
        run_frames.len(),
        baseline_frames.len(),
        "Frame count mismatch: run had {} frames, golden had {}",
        run_frames.len(),
        baseline_frames.len()
    );

    for (i, (actual, expected)) in run_frames.iter().zip(baseline_frames.iter()).enumerate() {
        assert_eq!(
            actual.voiced, expected.voiced,
            "Frame {} voiced mismatch: expected voiced={}, actual voiced={}",
            i, expected.voiced, actual.voiced
        );

        if actual.voiced {
            let actual_midi = actual.midi.expect("voiced frame missing midi");
            let expected_midi = expected.midi.expect("voiced golden frame missing midi");
            let diff = (actual_midi - expected_midi).abs();
            assert!(
                diff <= 0.05,
                "Frame {} pitch mismatch: expected MIDI {}, actual MIDI {}, diff {} > 0.05 semitones",
                i, expected_midi, actual_midi, diff
            );
        }
    }

    // Stability across 10 runs check
    println!("Checking stability across 10 runs...");
    for run in 1..=10 {
        let frames = process_audio_frames(&samples, sample_rate, chunk_size);
        assert_eq!(
            frames, baseline_frames,
            "Run {} diverged from golden baseline!",
            run
        );
    }
    println!("pitch_golden passed: 10/10 runs produced bit-identical output.");
}
