use serde::{Deserialize, Serialize};

pub use karaoke_core::Difficulty;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ConfirmButton {
    Auto,
    Bottom,
    Right,
}

impl Default for ConfirmButton {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum LaneMode {
    Part,
    Mic,
}

impl Default for LaneMode {
    fn default() -> Self {
        Self::Part
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "settings_changed")]
#[serde(default)]
pub struct Settings {
    pub default_latency_ms: i64,
    pub default_difficulty: Difficulty,
    pub video_default: bool,
    pub reduce_motion: bool,
    pub confirm_button: ConfirmButton,
    pub ui_sfx_volume: f32,
    pub ui_sfx_muted: bool,
    pub line_ratings: bool,
    pub count_in_beats: u32,
    pub music_volume: f32,
    pub guide_vocal_volume: f32,
    pub lane_mode: LaneMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_latency_ms: 45,
            default_difficulty: Difficulty::Normal,
            video_default: true,
            reduce_motion: false,
            confirm_button: ConfirmButton::Auto,
            ui_sfx_volume: 0.8,
            ui_sfx_muted: false,
            line_ratings: true,
            count_in_beats: 4,
            music_volume: 1.0,
            guide_vocal_volume: 0.5,
            lane_mode: LaneMode::Part,
        }
    }
}

impl Settings {
    pub fn apply_patch(&mut self, patch: SettingsPatch) {
        if let Some(v) = patch.default_latency_ms {
            self.default_latency_ms = v;
        }
        if let Some(v) = patch.default_difficulty {
            self.default_difficulty = v;
        }
        if let Some(v) = patch.video_default {
            self.video_default = v;
        }
        if let Some(v) = patch.reduce_motion {
            self.reduce_motion = v;
        }
        if let Some(v) = patch.confirm_button {
            self.confirm_button = v;
        }
        if let Some(v) = patch.ui_sfx_volume {
            self.ui_sfx_volume = v;
        }
        if let Some(v) = patch.ui_sfx_muted {
            self.ui_sfx_muted = v;
        }
        if let Some(v) = patch.line_ratings {
            self.line_ratings = v;
        }
        if let Some(v) = patch.count_in_beats {
            self.count_in_beats = v;
        }
        if let Some(v) = patch.music_volume {
            self.music_volume = v;
        }
        if let Some(v) = patch.guide_vocal_volume {
            self.guide_vocal_volume = v;
        }
        if let Some(v) = patch.lane_mode {
            self.lane_mode = v;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, Default)]
pub struct SettingsPatch {
    pub default_latency_ms: Option<i64>,
    pub default_difficulty: Option<Difficulty>,
    pub video_default: Option<bool>,
    pub reduce_motion: Option<bool>,
    pub confirm_button: Option<ConfirmButton>,
    pub ui_sfx_volume: Option<f32>,
    pub ui_sfx_muted: Option<bool>,
    pub line_ratings: Option<bool>,
    pub count_in_beats: Option<u32>,
    pub music_volume: Option<f32>,
    pub guide_vocal_volume: Option<f32>,
    pub lane_mode: Option<LaneMode>,
}

impl SettingsPatch {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(lat) = self.default_latency_ms {
            if !(-500..=1000).contains(&lat) {
                return Err(format!("default_latency_ms out of range (-500..=1000): {lat}"));
            }
        }
        if let Some(vol) = self.ui_sfx_volume {
            if !(0.0..=1.0).contains(&vol) || vol.is_nan() {
                return Err(format!("ui_sfx_volume out of range (0.0..=1.0): {vol}"));
            }
        }
        if let Some(vol) = self.music_volume {
            if !(0.0..=1.0).contains(&vol) || vol.is_nan() {
                return Err(format!("music_volume out of range (0.0..=1.0): {vol}"));
            }
        }
        if let Some(vol) = self.guide_vocal_volume {
            if !(0.0..=1.0).contains(&vol) || vol.is_nan() {
                return Err(format!("guide_vocal_volume out of range (0.0..=1.0): {vol}"));
            }
        }
        if let Some(beats) = self.count_in_beats {
            if beats > 16 {
                return Err(format!("count_in_beats out of range (0..=16): {beats}"));
            }
        }
        Ok(())
    }
}
