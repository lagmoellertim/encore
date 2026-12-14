use encore_audio::input::{read_audio_file, MicProcessor};
use encore_core::pitch::{PipelineConfig, PitchPipeline, ProcessedPitchFrame};
use encore_core::ultrastar::{Line, Note, NoteType, Song, SongHeader, SongPart};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PipelineGoldenTracePoint {
    pub frame: usize,
    pub song_ms: f64,
    pub is_voicing: bool,
    pub is_hit: bool,
    pub active_note_pitch: Option<i32>,
    pub display_pitch: f32,
    pub octave_offset: i32,
}

fn make_pipeline_golden_chart() -> Song {
    // Matches synthesized_test.wav sections:
    // 0.0 - 0.5s: Silence
    // 0.5 - 1.5s: A4 (MIDI 69.0)
    // 1.5 - 2.5s: C4 (MIDI 60.0)
    // 2.5 - 4.5s: Glide C3 to C5
    // 4.5 - 5.0s: Silence
    // 5.0 - 6.5s: Vibrato A3 (MIDI 57.0)
    // 6.5 - 7.0s: Breath burst (< 75 Hz)
    // 7.0 - 7.5s: Silence
    let note_a4 = Note {
        note_type: NoteType::Regular,
        start_beat: 0,
        duration_beats: 4,
        pitch: 21, // A4 mapped to chart pitch 21 (69 - 48 = 21)
        lyric: "PureA".to_string(),
        start_ms: 500.0,
        duration_ms: 1000.0,
        end_ms: 1500.0,
    };
    let note_c4 = Note {
        note_type: NoteType::Regular,
        start_beat: 4,
        duration_beats: 4,
        pitch: 12, // C4 mapped to chart pitch 12 (60 - 48 = 12)
        lyric: "PureC".to_string(),
        start_ms: 1500.0,
        duration_ms: 1000.0,
        end_ms: 2500.0,
    };
    let line = Line {
        notes: vec![note_a4, note_c4],
        start_beat: 0,
        end_beat: 8,
        start_ms: 500.0,
        end_ms: 2500.0,
    };
    Song {
        header: SongHeader::default(),
        parts: vec![SongPart {
            name: "Lead".to_string(),
            is_name_from_file: false,
            lines: vec![line],
        }],
        total_duration_ms: 8000.0,
        min_pitch: 0,
        max_pitch: 30,
        is_duet: false,
        warnings: Vec::new(),
    }
}

#[test]
fn test_pitch_pipeline_golden_run() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixtures_dir = manifest_dir.join("tests").join("fixtures");
    let synth_wav = fixtures_dir.join("synthesized_test.wav");
    let golden_json = fixtures_dir.join("pipeline_golden.json");

    assert!(
        synth_wav.exists(),
        "synthesized_test.wav fixture must exist"
    );

    let (samples, sample_rate, _channels) =
        read_audio_file(&synth_wav).expect("Failed to read synthesized fixture");

    let chunk_size = ((sample_rate as f32) * 0.010).round() as usize; // 10ms chunks
    let mut processor = MicProcessor::new(sample_rate, 1, 0, 2.5, None);

    let song = make_pipeline_golden_chart();
    let mut pipeline = PitchPipeline::new(PipelineConfig {
        mic_latency_ms: 0.0,
        octave_tolerance: true,
        tolerance: 1.0,
        allow_onset_scoop: true,
        part_index: 0,
    });

    let mut trace: Vec<PipelineGoldenTracePoint> = Vec::new();
    let mut frame_idx = 0;
    let mut current_sample = 0;

    for chunk in samples.chunks(chunk_size) {
        let detailed = processor.process_samples_detailed(chunk);
        for hop in detailed {
            let song_ms = (current_sample as f64 / sample_rate as f64) * 1000.0;
            let frame: ProcessedPitchFrame =
                pipeline.process_frame(hop.as_ref(), song_ms, Some(&song));

            trace.push(PipelineGoldenTracePoint {
                frame: frame_idx,
                song_ms: ((song_ms * 10.0).round()) / 10.0,
                is_voicing: frame.is_voicing,
                is_hit: frame.is_hit,
                active_note_pitch: frame.active_note.as_ref().map(|n| n.pitch),
                display_pitch: ((frame.display_pitch * 100.0).round()) / 100.0,
                octave_offset: frame.octave_offset,
            });

            frame_idx += 1;
            current_sample += MicProcessor::HOP_SIZE;
        }
    }

    assert!(!trace.is_empty());

    let update_golden = std::env::var("UPDATE_GOLDEN").is_ok() || !golden_json.exists();
    if update_golden {
        let json =
            serde_json::to_string_pretty(&trace).expect("Failed to serialize pipeline golden json");
        // Ends in a newline, as Prettier (format-check-web) wants it.
        std::fs::write(&golden_json, json + "\n").expect("Failed to write pipeline golden json");
        println!(
            "Wrote pipeline golden trace to {:?} ({} points)",
            golden_json,
            trace.len()
        );
    }

    let baseline_str =
        std::fs::read_to_string(&golden_json).expect("Failed to read pipeline golden baseline");
    let baseline: Vec<PipelineGoldenTracePoint> =
        serde_json::from_str(&baseline_str).expect("Failed to parse pipeline golden json");

    assert_eq!(trace.len(), baseline.len(), "Trace point count mismatch");

    for (i, (actual, expected)) in trace.iter().zip(baseline.iter()).enumerate() {
        assert_eq!(
            actual.is_voicing, expected.is_voicing,
            "Frame {} voicing mismatch",
            i
        );
        assert_eq!(actual.is_hit, expected.is_hit, "Frame {} hit mismatch", i);
        assert_eq!(
            actual.active_note_pitch, expected.active_note_pitch,
            "Frame {} active note mismatch",
            i
        );
        if actual.is_voicing {
            let diff = (actual.display_pitch - expected.display_pitch).abs();
            assert!(
                diff <= 0.05,
                "Frame {} display pitch mismatch: actual {}, expected {}",
                i,
                actual.display_pitch,
                expected.display_pitch
            );
        }
    }
}
