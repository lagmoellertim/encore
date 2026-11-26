use encore_audio::input::{read_audio_file, write_wav_file, MicProcessor};
use encore_core::difficulty::Difficulty;
use encore_core::pitch::{PipelineConfig, PitchPipeline};
use encore_core::scoring::ScoreCalculator;
use encore_core::ultrastar::{Line, Note, NoteType, Song, SongHeader, SongPart};
use std::f32::consts::PI;
use std::path::PathBuf;

fn midi_to_freq(midi: f32) -> f32 {
    440.0 * 2.0_f32.powf((midi - 69.0) / 12.0)
}

fn generate_synthetic_score_audio(sample_rate: u32) -> Vec<f32> {
    let total_seconds = 3.5;
    let total_samples = (total_seconds * sample_rate as f32).round() as usize;
    let mut samples = vec![0.0f32; total_samples];

    // 0.0 - 0.5s (0 - 24000): Silence
    // 0.5 - 1.5s (24000 - 72000): Note 1 (C4, MIDI 60) with +1.6 semitones error (MIDI 61.6)
    let n1_start = (0.5 * sample_rate as f32) as usize;
    let n1_end = (1.5 * sample_rate as f32) as usize;
    let freq1 = midi_to_freq(61.6);
    let mut phase = 0.0f32;
    for sample in &mut samples[n1_start..n1_end] {
        *sample = (phase * 2.0 * PI).sin() * 0.75;
        phase = (phase + freq1 / sample_rate as f32).fract();
    }

    // 1.5 - 2.0s (72000 - 96000): Silence

    // 2.0 - 3.0s (96000 - 144000): Note 2 (Golden, E4, MIDI 64)
    // 2.0 - 2.1s: onset scoop with +1.4 semitones error (MIDI 65.4)
    // 2.1 - 3.0s: exact pitch (MIDI 64.0)
    let n2_start = (2.0 * sample_rate as f32) as usize;
    let n2_scoop_end = (2.1 * sample_rate as f32) as usize;
    let n2_end = (3.0 * sample_rate as f32) as usize;

    let freq2_scoop = midi_to_freq(65.4);
    phase = 0.0f32;
    for sample in &mut samples[n2_start..n2_scoop_end] {
        *sample = (phase * 2.0 * PI).sin() * 0.75;
        phase = (phase + freq2_scoop / sample_rate as f32).fract();
    }

    let freq2_exact = midi_to_freq(64.0);
    for sample in &mut samples[n2_scoop_end..n2_end] {
        *sample = (phase * 2.0 * PI).sin() * 0.75;
        phase = (phase + freq2_exact / sample_rate as f32).fract();
    }

    samples
}

fn make_score_test_chart() -> Song {
    // Note 1: Regular C4 (mapped to relative pitch 12)
    let note1 = Note {
        note_type: NoteType::Regular,
        start_beat: 0,
        duration_beats: 4,
        pitch: 12,
        lyric: "Reg".to_string(),
        start_ms: 500.0,
        duration_ms: 1000.0,
        end_ms: 1500.0,
    };
    // Note 2: Golden E4 (mapped to relative pitch 16)
    let note2 = Note {
        note_type: NoteType::Golden,
        start_beat: 8,
        duration_beats: 4,
        pitch: 16,
        lyric: "Gold".to_string(),
        start_ms: 2000.0,
        duration_ms: 1000.0,
        end_ms: 3000.0,
    };

    let line1 = Line {
        notes: vec![note1],
        start_beat: 0,
        end_beat: 4,
        start_ms: 500.0,
        end_ms: 1500.0,
    };
    let line2 = Line {
        notes: vec![note2],
        start_beat: 8,
        end_beat: 12,
        start_ms: 2000.0,
        end_ms: 3000.0,
    };

    Song {
        header: SongHeader::default(),
        parts: vec![SongPart {
            name: "Lead".to_string(),
            is_name_from_file: false,
            lines: vec![line1, line2],
        }],
        total_duration_ms: 3500.0,
        min_pitch: 10,
        max_pitch: 20,
        is_duet: false,
        warnings: Vec::new(),
    }
}

fn run_pipeline_for_difficulty(
    wav_path: &PathBuf,
    difficulty: Difficulty,
) -> (u32, encore_core::scoring::ScoreStats) {
    let (samples, sample_rate, _channels) =
        read_audio_file(wav_path).expect("Failed to read score offline fixture WAV");

    let chunk_size = ((sample_rate as f32) * 0.010).round() as usize; // 10ms chunks
    let mut processor = MicProcessor::new(sample_rate, 1, 0, 2.5, None);

    let song = make_score_test_chart();
    let mut pipeline = PitchPipeline::new(PipelineConfig::for_difficulty(difficulty, 0, 0.0));
    let mut calculator = ScoreCalculator::new(&song.parts[0]);

    let mut current_sample = 0;

    for chunk in samples.chunks(chunk_size) {
        let detailed = processor.process_samples_detailed(chunk);
        for hop in detailed {
            let song_ms = (current_sample as f64 / sample_rate as f64) * 1000.0;
            let frame = pipeline.process_frame(hop.as_ref(), song_ms, Some(&song));
            calculator.process_frame(&frame);
            current_sample += MicProcessor::HOP_SIZE;
        }
    }

    let stats = calculator.get_stats().clone();
    (stats.score, stats)
}

#[test]
fn test_offline_score_difficulty_spread() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixtures_dir = manifest_dir.join("tests").join("fixtures");
    let wav_path = fixtures_dir.join("score_offline_fixture.wav");

    // Synthesize fixture WAV if not present or regenerate
    let sample_rate = 48000;
    let synthetic_samples = generate_synthetic_score_audio(sample_rate);
    write_wav_file(wav_path.to_str().unwrap(), &synthetic_samples, sample_rate)
        .expect("Failed to write score offline fixture WAV");

    assert!(wav_path.exists(), "score_offline_fixture.wav must exist");

    let (easy_score, easy_stats) = run_pipeline_for_difficulty(&wav_path, Difficulty::Easy);
    let (normal_score, normal_stats) = run_pipeline_for_difficulty(&wav_path, Difficulty::Normal);
    let (hard_score, hard_stats) = run_pipeline_for_difficulty(&wav_path, Difficulty::Hard);

    println!(
        "Scores - Easy: {} (hit: {}/{}, gold: {}/{}), Normal: {} (hit: {}/{}, gold: {}/{}), Hard: {} (hit: {}/{}, gold: {}/{})",
        easy_score,
        easy_stats.regular_hits,
        easy_stats.regular_total,
        easy_stats.golden_hits,
        easy_stats.golden_total,
        normal_score,
        normal_stats.regular_hits,
        normal_stats.regular_total,
        normal_stats.golden_hits,
        normal_stats.golden_total,
        hard_score,
        hard_stats.regular_hits,
        hard_stats.regular_total,
        hard_stats.golden_hits,
        hard_stats.golden_total
    );

    // Assertions:
    // 1. Easy catches Note 1 (+1.6 semitones error is within tolerance 2.0) and Note 2 -> high score (> 9000)
    assert!(
        easy_score > 9000,
        "Easy score should be high (> 9000), got {}",
        easy_score
    );
    assert_eq!(
        easy_stats.regular_hits, 1,
        "Easy should hit regular note with +1.6st error"
    );

    // 2. Normal catches onset scoop of Note 1 (160ms) and all of Note 2 -> ~2400 points
    assert!(
        (2000..=3000).contains(&normal_score),
        "Normal score should be around 2000-3000 (regular onset scoop + golden note), got {}",
        normal_score
    );
    assert_eq!(
        normal_stats.regular_hits, 0,
        "Normal should not credit whole note hit (< 50% duration)"
    );

    // 3. Hard rejects regular note completely (0.0 tol + 1.0 scoop < 2.0 error) and only earns golden note (~1000)
    assert!(
        (800..=1200).contains(&hard_score),
        "Hard score should be around golden note points (~1000), got {}",
        hard_score
    );
    assert_eq!(
        hard_stats.regular_hits, 0,
        "Hard should reject regular note completely"
    );

    // 4. Stated requirement: Easy > Hard on the same audio, and monotonic difficulty progression
    assert!(
        easy_score > normal_score,
        "Easy score ({}) must be greater than Normal score ({})",
        easy_score,
        normal_score
    );
    assert!(
        normal_score > hard_score,
        "Normal score ({}) must be greater than Hard score ({})",
        normal_score,
        hard_score
    );
    assert!(
        easy_score > hard_score,
        "Easy score ({}) must be greater than Hard score ({}) on the same audio",
        easy_score,
        hard_score
    );
}
