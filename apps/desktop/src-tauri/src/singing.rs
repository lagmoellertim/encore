use crate::error::AppError;
use crate::mics::MicRegistry;
use encore_audio::{AudioEngine, PitchHop};
use encore_core::difficulty::Difficulty;
use encore_core::pitch::{PipelineConfig, PitchPipeline, ProcessedPitchFrame};
use encore_core::scoring::{BestLineInfo, CreditSpan, LineRating, ScoreCalculator, ScoreStats};
use encore_core::ultrastar::{Song, SongPart};
use encore_store::Store;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::AppHandle;
use tauri_specta::Event;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Singer {
    Anonymous,
    Named {
        name: String,
        profile_id: Option<String>,
        is_guest: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct SingSlotConfig {
    pub mic_number: u32,
    pub part_index: usize,
    pub difficulty: Difficulty,
    pub singer: Singer,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "sing_frame")]
pub struct SingFrameEvent {
    pub mic_number: u32,
    pub frame: ProcessedPitchFrame,
    /// What this frame earned on its note, in song time. The highway fills only these spans.
    pub credit: Option<CreditSpan>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "sing_score")]
pub struct SingScoreEvent {
    pub mic_number: u32,
    pub score: u32,
    pub combo: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "sing_line_end")]
pub struct SingLineEndEvent {
    pub mic_number: u32,
    pub part_index: usize,
    pub line_index: usize,
    pub hit_ratio: f32,
    pub rating: Option<LineRating>,
    pub silent: bool,
    /// The line had golden notes and all were sung perfectly: a Perfect line pops the singer's box in gold.
    pub golden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SingSlotResult {
    pub singer: Singer,
    pub mic_number: u32,
    pub part_index: usize,
    pub difficulty: Difficulty,
    pub stats: ScoreStats,
    pub best_line: Option<BestLineInfo>,
    pub received_frames: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SingSessionResult {
    pub id: String,
    pub song_id: String,
    pub key_shift: i32,
    pub slots: Vec<SingSlotResult>,
}

struct SlotRuntime {
    config: SingSlotConfig,
    pipeline: PitchPipeline,
    scorer: ScoreCalculator,
    received_frames: bool,
    last_emitted_score_time: Option<std::time::Instant>,
    last_emitted_score: u32,
    last_emitted_combo: u32,
    /// Set by a restart: hops from before it (song time still where the song was) are dropped until the mic's
    /// time is back near the start, so they can't move the new scorer's furthest point ahead.
    restarted_at_ms: Option<f64>,
}

/// How far past the restart point a hop may be and still count as after the restart (mic latency and a slow seek).
const RESTART_SLACK_MS: f64 = 1500.0;

/// A hop from before a restart: its song time is still well past where the song started again. Scoring it would
/// move the fresh scorer's furthest point there, and nothing sung before it would count.
fn is_stale_after_restart(restarted_at_ms: f64, song_ms: f64) -> bool {
    song_ms > restarted_at_ms + RESTART_SLACK_MS
}

/// Where a hop goes on the song clock. A live mic hands over several hops at once, and with many
/// mics their processing falls behind. Taking the song position when a hop is processed gave the
/// hops of one chunk the same time (each after the first earned nothing) and put more than
/// `MAX_FRAME_GAP_MS` between chunks (the first earned nothing either), so a note sung on pitch,
/// with the trail on it, could earn nothing and stay unfilled (issue #2). The hop's capture time
/// places it where it was sung.
fn hop_song_ms(hop: &PitchHop, position_ms: f64, now: std::time::Instant) -> f64 {
    if let Some(ms) = hop.timestamp_ms {
        return ms;
    }
    match hop.captured_at {
        Some(at) => {
            (position_ms - now.saturating_duration_since(at).as_secs_f64() * 1000.0).max(0.0)
        }
        None => position_ms,
    }
}

fn transpose_song(mut song: Song, key_shift: i32) -> Song {
    if key_shift != 0 {
        for part in &mut song.parts {
            for line in &mut part.lines {
                for note in &mut line.notes {
                    note.pitch += key_shift;
                }
            }
        }
        song.min_pitch += key_shift;
        song.max_pitch += key_shift;
    }
    song
}

pub struct SingSession {
    song_id: String,
    #[allow(dead_code)] // Retained alongside transposed_song for mid-session re-transposition.
    original_song: Song,
    transposed_song: Song,
    key_shift: i32,
    slots: HashMap<u32, SlotRuntime>,
    app_handle: AppHandle,
    audio_engine: Arc<AudioEngine>,
    result_id: Option<String>,
}

impl SingSession {
    pub fn new(
        song_id: String,
        song: Song,
        key_shift: i32,
        slot_configs: Vec<SingSlotConfig>,
        app_handle: AppHandle,
        audio_engine: Arc<AudioEngine>,
        registry: &MicRegistry,
    ) -> Self {
        let transposed_song = transpose_song(song.clone(), key_shift);
        let mut slots = HashMap::new();

        for config in slot_configs {
            let base_latency = registry
                .get_mic_latency(config.mic_number)
                .map(|lat| lat as f64)
                .unwrap_or(45.0);
            let pipeline_config =
                PipelineConfig::for_difficulty(config.difficulty, config.part_index, base_latency);

            let part = transposed_song
                .parts
                .get(config.part_index)
                .cloned()
                .unwrap_or_else(|| SongPart {
                    name: format!("Part {}", config.part_index + 1),
                    is_name_from_file: false,
                    lines: Vec::new(),
                });

            let scorer = ScoreCalculator::new(&part);
            let pipeline = PitchPipeline::new(pipeline_config);

            slots.insert(
                config.mic_number,
                SlotRuntime {
                    config,
                    pipeline,
                    scorer,
                    received_frames: false,
                    last_emitted_score_time: None,
                    last_emitted_score: 0,
                    last_emitted_combo: 0,
                    restarted_at_ms: None,
                },
            );
        }

        Self {
            song_id,
            original_song: song,
            transposed_song,
            key_shift,
            slots,
            app_handle,
            audio_engine,
            result_id: None,
        }
    }

    /// Takes every analysed hop of a mic. A hop without a pitch that counts still makes a frame
    /// (not voicing), so the highway sees the singer stop and the scorer's clock moves on.
    pub fn process_mic_pitch(&mut self, mic_number: u32, hop: &PitchHop) {
        if let Some(slot) = self.slots.get_mut(&mic_number) {
            let song_ms = hop_song_ms(
                hop,
                self.audio_engine.song_position_ms().unwrap_or(0.0),
                std::time::Instant::now(),
            );
            if let Some(at) = slot.restarted_at_ms {
                if is_stale_after_restart(at, song_ms) {
                    return;
                }
                slot.restarted_at_ms = None;
            }
            if hop.pitch.is_some() {
                slot.received_frames = true;
            }
            let frame = slot.pipeline.process_frame_with_level(
                hop.pitch.as_ref(),
                hop.level,
                song_ms,
                Some(&self.transposed_song),
            );

            // Score first, so the frame carries what it earned
            let ended_lines = slot.scorer.process_frame(&frame);
            let _ = SingFrameEvent {
                mic_number,
                frame,
                credit: slot.scorer.last_credit(),
            }
            .emit(&self.app_handle);
            for ended in ended_lines {
                let line_event = SingLineEndEvent {
                    mic_number,
                    part_index: slot.config.part_index,
                    line_index: ended.line_index,
                    hit_ratio: ended.hit_ratio,
                    rating: ended.rating,
                    silent: ended.silent,
                    golden: ended.golden,
                };
                let _ = line_event.emit(&self.app_handle);
            }

            // Throttled score emission: ~15 Hz (66 ms), but ALWAYS emit on combo change
            let now = std::time::Instant::now();
            let current_combo = slot.scorer.combo;
            let current_score = (slot.scorer.score_accum.round() as u32).min(10000);
            let combo_changed = current_combo != slot.last_emitted_combo;
            let interval_elapsed = slot
                .last_emitted_score_time
                .map(|t| now.duration_since(t) >= std::time::Duration::from_millis(66))
                .unwrap_or(true);

            if combo_changed || (interval_elapsed && current_score != slot.last_emitted_score) {
                slot.last_emitted_score_time = Some(now);
                slot.last_emitted_score = current_score;
                slot.last_emitted_combo = current_combo;

                let score_event = SingScoreEvent {
                    mic_number,
                    score: current_score,
                    combo: current_combo,
                };
                let _ = score_event.emit(&self.app_handle);
            }
        }
    }

    pub fn seek(&mut self, song_position_ms: f64) {
        for slot in self.slots.values_mut() {
            let latency_ms = slot.pipeline.config.mic_latency_ms;
            let mic_local_ms = (song_position_ms - latency_ms).max(0.0);
            slot.scorer.seek(mic_local_ms);
            slot.pipeline.reset();
        }
    }

    pub fn set_key(&mut self, key_shift: i32) {
        self.key_shift = key_shift;
        self.transposed_song = transpose_song(self.original_song.clone(), key_shift);
        for slot in self.slots.values_mut() {
            slot.pipeline.reset();
        }
    }

    pub fn restart(&mut self) {
        self.result_id = None;
        for slot in self.slots.values_mut() {
            slot.pipeline.reset();
            let part = self
                .transposed_song
                .parts
                .get(slot.config.part_index)
                .cloned()
                .unwrap_or_else(|| SongPart {
                    name: format!("Part {}", slot.config.part_index + 1),
                    is_name_from_file: false,
                    lines: Vec::new(),
                });
            slot.scorer = ScoreCalculator::new(&part);
            slot.received_frames = false;
            slot.last_emitted_score_time = None;
            slot.last_emitted_score = 0;
            slot.last_emitted_combo = 0;
            slot.restarted_at_ms = Some(0.0);

            let score_event = SingScoreEvent {
                mic_number: slot.config.mic_number,
                score: 0,
                combo: 0,
            };
            let _ = score_event.emit(&self.app_handle);
        }
    }

    pub fn finish(
        &mut self,
        store: &Store,
        results_cache: &parking_lot::Mutex<HashMap<String, SingSessionResult>>,
    ) -> Result<String, AppError> {
        if let Some(ref id) = self.result_id {
            return Ok(id.clone());
        }

        let result_id = format!("result-{}", uuid::Uuid::new_v4());
        let now_sec = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;

        let mut slot_results = Vec::new();
        let mut scores_to_save = Vec::new();

        let mut mic_numbers: Vec<u32> = self.slots.keys().copied().collect();
        mic_numbers.sort_unstable();

        for mic_num in mic_numbers {
            if let Some(slot) = self.slots.get_mut(&mic_num) {
                let ended_lines = slot.scorer.settle_all();
                for ended in ended_lines {
                    let line_event = SingLineEndEvent {
                        mic_number: mic_num,
                        part_index: slot.config.part_index,
                        line_index: ended.line_index,
                        hit_ratio: ended.hit_ratio,
                        rating: ended.rating,
                        silent: ended.silent,
                        golden: ended.golden,
                    };
                    let _ = line_event.emit(&self.app_handle);
                }

                let stats = slot.scorer.get_stats();
                let best_line = slot.scorer.best_line();

                slot_results.push(SingSlotResult {
                    singer: slot.config.singer.clone(),
                    mic_number: mic_num,
                    part_index: slot.config.part_index,
                    difficulty: slot.config.difficulty,
                    stats: stats.clone(),
                    best_line,
                    received_frames: slot.received_frames,
                });

                if slot.received_frames {
                    let (singer_name, profile_id, is_guest) = match &slot.config.singer {
                        Singer::Named {
                            name,
                            profile_id,
                            is_guest,
                        } => (Some(name.clone()), profile_id.clone(), *is_guest),
                        Singer::Anonymous => (None, None, true),
                    };
                    scores_to_save.push(encore_store::ScoreRecord {
                        id: uuid::Uuid::new_v4().to_string(),
                        song_id: self.song_id.clone(),
                        played_at: now_sec,
                        mic_number: mic_num,
                        part: slot.config.part_index as u32,
                        singer_name,
                        profile_id,
                        is_guest,
                        difficulty: slot.config.difficulty.as_str().to_string(),
                        key_shift: self.key_shift,
                        score: stats.score,
                        notes_hit: stats.notes_hit,
                        notes_total: stats.notes_total,
                        golden_hit: stats.golden_hits,
                        golden_total: stats.golden_total,
                        rating: stats.rating.title().to_string(),
                    });
                }
            }
        }

        store
            .finish_sing_session(&self.song_id, self.key_shift, &scores_to_save)
            .map_err(|e| AppError::internal(format!("Failed to save session scores: {}", e)))?;

        // A running event collects the round, with everything its result has. The round stays saved for the
        // song either way, so a failure here is only logged.
        let event_round = encore_store::EventRoundInput {
            id: result_id.clone(),
            song_id: self.song_id.clone(),
            title: self.original_song.header.title.clone(),
            artist: self.original_song.header.artist.clone(),
            is_duet: self.original_song.is_duet,
            duration_ms: self.original_song.total_duration_ms.max(0.0).round() as u32,
            key_shift: self.key_shift,
            played_at: now_sec,
            scores: slot_results
                .iter()
                .filter(|s| s.received_frames)
                .map(|s| {
                    let (singer_name, profile_id) = match &s.singer {
                        Singer::Named {
                            name, profile_id, ..
                        } => (Some(name.clone()), profile_id.clone()),
                        Singer::Anonymous => (None, None),
                    };
                    encore_store::EventScore {
                        mic_number: s.mic_number,
                        part: s.part_index as u32,
                        singer_name,
                        profile_id,
                        difficulty: s.difficulty.as_str().to_string(),
                        score: s.stats.score,
                        notes_hit: s.stats.notes_hit,
                        notes_total: s.stats.notes_total,
                        golden_hit: s.stats.golden_hits,
                        golden_total: s.stats.golden_total,
                        max_combo: s.stats.max_combo,
                        accuracy: s.stats.accuracy as f64,
                        rating: s.stats.rating.title().to_string(),
                        best_line_text: s.best_line.as_ref().map(|b| b.text.clone()),
                        best_line_ratio: s.best_line.as_ref().map(|b| b.hit_ratio as f64),
                    }
                })
                .collect(),
        };
        if !event_round.scores.is_empty() {
            if let Err(e) = store.event_add_round(&event_round) {
                tracing::warn!("Failed to add the round to the event: {}", e);
            }
        }

        let session_result = SingSessionResult {
            id: result_id.clone(),
            song_id: self.song_id.clone(),
            key_shift: self.key_shift,
            slots: slot_results,
        };

        results_cache
            .lock()
            .insert(result_id.clone(), session_result);
        self.result_id = Some(result_id.clone());
        Ok(result_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use encore_core::ultrastar::SongHeader;
    use encore_core::{Line, Note, NoteType, PitchResult};

    #[test]
    fn test_hops_handed_over_together_keep_their_own_song_times() {
        // A live mic hands over a 128 ms chunk (12 hops) at once, 8 ms after it was captured. Each
        // hop sits where it was sung, a hop apart, not all at the position when processed.
        const HOP_MS: f64 = 512.0 / 48_000.0 * 1000.0;
        let now = std::time::Instant::now();
        let chunk_end = now - std::time::Duration::from_millis(8);
        let times: Vec<f64> = (0..12)
            .map(|i| {
                let hop = PitchHop {
                    pitch: None,
                    timestamp_ms: None,
                    captured_at: Some(
                        chunk_end
                            - std::time::Duration::from_secs_f64((11 - i) as f64 * HOP_MS / 1000.0),
                    ),
                    level: None,
                };
                hop_song_ms(&hop, 10_000.0, now)
            })
            .collect();
        for pair in times.windows(2) {
            assert!(
                (pair[1] - pair[0] - HOP_MS).abs() < 0.01,
                "a hop apart: {pair:?}"
            );
        }
        assert!((times[11] - (10_000.0 - 8.0)).abs() < 0.01);
        // Fake mics bring their own song time; a hop with neither takes the position.
        let fake = PitchHop {
            pitch: None,
            timestamp_ms: Some(1234.0),
            captured_at: Some(now),
            level: None,
        };
        assert_eq!(hop_song_ms(&fake, 10_000.0, now), 1234.0);
        let injected = PitchHop {
            pitch: None,
            timestamp_ms: None,
            captured_at: None,
            level: None,
        };
        assert_eq!(hop_song_ms(&injected, 10_000.0, now), 10_000.0);
    }

    #[test]
    fn test_a_long_note_sung_in_chunks_earns_all_of_it() {
        // A 5 s note sung on pitch by a mic that hands over 12 hops (128 ms) at a time. Placed by
        // capture time every hop earns; placed by when it was processed, almost nothing did.
        use encore_core::pitch::ActiveNoteRef;
        use encore_core::scoring::ScoreCalculator;
        use encore_core::ultrastar::SongPart;
        const HOP_MS: f64 = 512.0 / 48_000.0 * 1000.0;
        let note = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 40,
            pitch: 12,
            lyric: "Long".to_string(),
            start_ms: 1000.0,
            duration_ms: 5000.0,
            end_ms: 6000.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            is_name_from_file: false,
            lines: vec![Line {
                notes: vec![note.clone()],
                start_beat: 0,
                end_beat: 40,
                start_ms: 1000.0,
                end_ms: 6000.0,
            }],
        };
        let active = ActiveNoteRef {
            part_index: 0,
            line_index: 0,
            note_index: 0,
            note_type: NoteType::Regular,
            start_ms: 1000.0,
            end_ms: 6000.0,
            duration_ms: 5000.0,
            pitch: 12,
            lyric: "Long".to_string(),
        };
        let frame = |ms: f64| ProcessedPitchFrame {
            mic_local_ms: ms,
            song_ms: ms,
            is_voicing: true,
            is_hit: true,
            active_note: Some(active.clone()),
            projected_pitch: 12.0,
            display_pitch: 12.0,
            smoothed_pitch: 12.0,
            octave_offset: 48,
            raw_midi: 60.0,
            filtered_midi: 60.0,
            clarity: 0.9,
            rms: 0.1,
            glitch: None,
        };
        let sing = |by_capture: bool| {
            let mut scorer = ScoreCalculator::new(&part);
            let mut hop = 0usize;
            let mut chunk_end = 1000.0;
            while chunk_end < 6000.0 {
                chunk_end += 12.0 * HOP_MS;
                for i in 0..12 {
                    let captured = chunk_end - (11 - i) as f64 * HOP_MS;
                    // Processed 20 ms after the chunk ended, every hop of it at once.
                    let ms = if by_capture {
                        captured
                    } else {
                        chunk_end + 20.0
                    };
                    scorer.process_frame(&frame(ms.min(5999.0)));
                    hop += 1;
                }
            }
            assert!(hop > 400);
            scorer.notes[0].credited_ms
        };
        assert!(sing(true) > 4900.0, "by capture time: {}", sing(true));
        assert!(
            sing(false) < 100.0,
            "by processing time it earned {}",
            sing(false)
        );
    }

    #[test]
    fn test_hops_from_before_a_restart_are_stale() {
        // Paused at 2:00, Sing again: a hop still stamped 2:00 is from before the restart.
        assert!(is_stale_after_restart(0.0, 120_000.0));
        // Back at the start (with the mic's latency, or a slow seek): it counts.
        assert!(!is_stale_after_restart(0.0, 0.0));
        assert!(!is_stale_after_restart(0.0, 300.0));
        assert!(!is_stale_after_restart(0.0, RESTART_SLACK_MS));
        assert!(is_stale_after_restart(0.0, RESTART_SLACK_MS + 1.0));
    }

    #[test]
    fn test_key_shift_validation() {
        assert!(crate::commands::singing::validate_key_shift(0).is_ok());
        assert!(crate::commands::singing::validate_key_shift(6).is_ok());
        assert!(crate::commands::singing::validate_key_shift(-6).is_ok());

        let err_plus_7 = crate::commands::singing::validate_key_shift(7).unwrap_err();
        assert_eq!(err_plus_7.code, "invalid_argument");

        let err_minus_7 = crate::commands::singing::validate_key_shift(-7).unwrap_err();
        assert_eq!(err_minus_7.code, "invalid_argument");
    }

    #[test]
    fn test_set_key_mid_session_moves_scoring() {
        let note1 = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 4,
            pitch: 60,
            lyric: "La".to_string(),
            start_ms: 1000.0,
            end_ms: 2000.0,
            duration_ms: 1000.0,
        };
        let note2 = Note {
            note_type: NoteType::Regular,
            start_beat: 8,
            duration_beats: 4,
            pitch: 60,
            lyric: "Lu".to_string(),
            start_ms: 3000.0,
            end_ms: 4000.0,
            duration_ms: 1000.0,
        };
        let line1 = Line {
            start_beat: 0,
            end_beat: 4,
            notes: vec![note1],
            start_ms: 1000.0,
            end_ms: 2000.0,
        };
        let line2 = Line {
            start_beat: 8,
            end_beat: 12,
            notes: vec![note2],
            start_ms: 3000.0,
            end_ms: 4000.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            is_name_from_file: false,
            lines: vec![line1, line2],
        };
        let song = Song {
            header: SongHeader {
                bpm: 120.0,
                gap: 0.0,
                ..Default::default()
            },
            parts: vec![part.clone()],
            is_duet: false,
            min_pitch: 60,
            max_pitch: 60,
            total_duration_ms: 4000.0,
            warnings: Vec::new(),
        };

        let mut scorer = ScoreCalculator::new(&part);
        let config = PipelineConfig {
            part_index: 0,
            tolerance: 0.0,
            octave_tolerance: false,
            allow_onset_scoop: false,
            mic_latency_ms: 0.0,
        };
        let mut pipeline = PitchPipeline::new(config);

        // Frame during note 1: sing pitch 60 at original key 0
        let mut current_song = transpose_song(song.clone(), 0);
        let pitch_frame_1 = PitchResult {
            frequency: 261.63, // C4 = 60
            midi_note: 60.0,
            semitone: 60,
            cents_offset: 0.0,
            note_name: "C4".into(),
            clarity: 0.95,
            rms: 0.1,
            timestamp_ms: Some(1500.0),
        };
        let frame1 = pipeline.process(&pitch_frame_1, 1500.0, Some(&current_song));
        assert!(frame1.is_hit, "Note 1 should hit with pitch 60 at key 0");
        scorer.process_frame(&frame1);

        // Key shifted to +2 mid-session!
        current_song = transpose_song(song.clone(), 2);
        pipeline.reset();

        // Sing pitch 60 during note 2 (transposed to 62) -> should miss
        let pitch_frame_old = PitchResult {
            frequency: 261.63,
            midi_note: 60.0,
            semitone: 60,
            cents_offset: 0.0,
            note_name: "C4".into(),
            clarity: 0.95,
            rms: 0.1,
            timestamp_ms: Some(3500.0),
        };
        let frame_miss = pipeline.process(&pitch_frame_old, 3500.0, Some(&current_song));
        assert!(
            !frame_miss.is_hit,
            "Pitch 60 should miss when note was transposed to 62 (+2 shift)"
        );
        scorer.process_frame(&frame_miss);

        // Sing pitch 62 during note 2 -> should hit!
        let pitch_frame_transposed = PitchResult {
            frequency: 293.66, // D4 = 62
            midi_note: 62.0,
            semitone: 62,
            cents_offset: 0.0,
            note_name: "D4".into(),
            clarity: 0.95,
            rms: 0.1,
            timestamp_ms: Some(3600.0),
        };
        let frame_hit = pipeline.process(&pitch_frame_transposed, 3600.0, Some(&current_song));
        assert!(frame_hit.is_hit, "Pitch 62 should hit transposed note 2");
        scorer.process_frame(&frame_hit);
    }
}
