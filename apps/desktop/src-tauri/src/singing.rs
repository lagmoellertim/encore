use crate::error::AppError;
use crate::mics::MicRegistry;
use karaoke_audio::AudioEngine;
use karaoke_core::difficulty::Difficulty;
use karaoke_core::pitch::{PipelineConfig, PitchPipeline, ProcessedPitchFrame};
use karaoke_core::scoring::{BestLineInfo, ScoreCalculator, ScoreStats};
use karaoke_core::ultrastar::{Song, SongPart};
use karaoke_core::PitchResult;
use karaoke_store::Store;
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
    #[allow(dead_code)]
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
            let latency_ms = registry
                .get_mic_latency(config.mic_number)
                .map(|lat| lat as f64)
                .unwrap_or(45.0);

            let pipeline_config = PipelineConfig::for_difficulty(
                config.difficulty,
                config.part_index,
                latency_ms,
            );

            let part = transposed_song
                .parts
                .get(config.part_index)
                .cloned()
                .unwrap_or_else(|| SongPart {
                    name: format!("Part {}", config.part_index + 1),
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

    pub fn process_mic_pitch(&mut self, mic_number: u32, pitch: &PitchResult) {
        if let Some(slot) = self.slots.get_mut(&mic_number) {
            slot.received_frames = true;
            let song_ms = pitch.timestamp_ms.unwrap_or_else(|| {
                self.audio_engine.song_position_ms().unwrap_or(0.0)
            });
            let frame = slot.pipeline.process(pitch, song_ms, Some(&self.transposed_song));

            // Emit frame event
            let frame_event = SingFrameEvent {
                mic_number,
                frame: frame.clone(),
            };
            let _ = frame_event.emit(&self.app_handle);

            // Process scorer and get finished lines
            let ended_lines = slot.scorer.process_frame(&frame);
            for (line_index, hit_ratio) in ended_lines {
                let line_event = SingLineEndEvent {
                    mic_number,
                    part_index: slot.config.part_index,
                    line_index,
                    hit_ratio,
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
                    lines: Vec::new(),
                });
            slot.scorer = ScoreCalculator::new(&part);
            slot.received_frames = false;
            slot.last_emitted_score_time = None;
            slot.last_emitted_score = 0;
            slot.last_emitted_combo = 0;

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
                for (line_index, hit_ratio) in ended_lines {
                    let line_event = SingLineEndEvent {
                        mic_number: mic_num,
                        part_index: slot.config.part_index,
                        line_index,
                        hit_ratio,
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
                    if let Singer::Named { ref name, ref profile_id, is_guest } = slot.config.singer {
                        scores_to_save.push(karaoke_store::ScoreRecord {
                            id: uuid::Uuid::new_v4().to_string(),
                            song_id: self.song_id.clone(),
                            played_at: now_sec,
                            mic_number: mic_num,
                            part: slot.config.part_index as u32,
                            singer_name: Some(name.clone()),
                            profile_id: profile_id.clone(),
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
        }

        store
            .finish_sing_session(&self.song_id, self.key_shift, &scores_to_save)
            .map_err(|e| AppError::internal(format!("Failed to save session scores: {}", e)))?;

        let session_result = SingSessionResult {
            id: result_id.clone(),
            song_id: self.song_id.clone(),
            key_shift: self.key_shift,
            slots: slot_results,
        };

        results_cache.lock().insert(result_id.clone(), session_result);
        self.result_id = Some(result_id.clone());
        Ok(result_id)
    }
}
