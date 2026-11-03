use crate::mics::MicRegistry;
use karaoke_audio::AudioEngine;
use karaoke_core::pitch::{PipelineConfig, PitchPipeline, ProcessedPitchFrame};
use karaoke_core::ultrastar::Song;
use karaoke_core::PitchResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::AppHandle;
use tauri_specta::Event;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct SingSlotConfig {
    pub mic_number: u32,
    pub part_index: usize,
    pub difficulty: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "sing_frame")]
pub struct SingFrameEvent {
    pub mic_number: u32,
    pub frame: ProcessedPitchFrame,
}

pub struct SingSession {
    song: Song,
    pipelines: HashMap<u32, PitchPipeline>,
    app_handle: AppHandle,
    audio_engine: Arc<AudioEngine>,
}

impl SingSession {
    pub fn new(
        song: Song,
        slots: Vec<SingSlotConfig>,
        app_handle: AppHandle,
        audio_engine: Arc<AudioEngine>,
        registry: &MicRegistry,
    ) -> Self {
        let mut pipelines = HashMap::new();

        for slot in slots {
            let latency_ms = registry
                .get_mic_latency(slot.mic_number)
                .map(|lat| lat as f64)
                .unwrap_or(45.0);

            let config = PipelineConfig::for_difficulty(
                slot.difficulty.as_deref().unwrap_or("normal"),
                slot.part_index,
                latency_ms,
            );

            pipelines.insert(slot.mic_number, PitchPipeline::new(config));
        }

        Self {
            song,
            pipelines,
            app_handle,
            audio_engine,
        }
    }

    pub fn process_mic_pitch(&mut self, mic_number: u32, pitch: &PitchResult) {
        if let Some(pipeline) = self.pipelines.get_mut(&mic_number) {
            let song_ms = self.audio_engine.song_position_ms().unwrap_or(0.0);
            let frame = pipeline.process(pitch, song_ms, Some(&self.song));
            let event = SingFrameEvent {
                mic_number,
                frame,
            };
            let _ = event.emit(&self.app_handle);
        }
    }
}
