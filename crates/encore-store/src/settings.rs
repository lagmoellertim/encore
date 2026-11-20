use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum WindowMode {
    Windowed,
    Fullscreen,
}

impl Default for WindowMode {
    fn default() -> Self {
        Self::Windowed
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "settings_changed")]
#[serde(default)]
pub struct Settings {
    pub video_default: bool,
    pub reduce_motion: bool,
    pub confirm_button: ConfirmButton,
    pub ui_sfx_volume: f32,
    pub line_ratings: bool,
    pub music_volume: f32,
    pub guide_vocal_volume: f32,
    pub voice_volume: f32,
    pub lane_mode: LaneMode,
    pub window_mode: WindowMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            video_default: true,
            reduce_motion: false,
            confirm_button: ConfirmButton::Auto,
            ui_sfx_volume: 0.8,
            line_ratings: true,
            music_volume: 1.0,
            guide_vocal_volume: 0.5,
            voice_volume: 0.5,
            lane_mode: LaneMode::Part,
            window_mode: WindowMode::Windowed,
        }
    }
}

impl Settings {
    pub fn apply_patch(&mut self, patch: SettingsPatch) {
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
        if let Some(v) = patch.line_ratings {
            self.line_ratings = v;
        }
        if let Some(v) = patch.music_volume {
            self.music_volume = v;
        }
        if let Some(v) = patch.guide_vocal_volume {
            self.guide_vocal_volume = v;
        }
        if let Some(v) = patch.voice_volume {
            self.voice_volume = v;
        }
        if let Some(v) = patch.lane_mode {
            self.lane_mode = v;
        }
        if let Some(v) = patch.window_mode {
            self.window_mode = v;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, Default)]
pub struct SettingsPatch {
    pub video_default: Option<bool>,
    pub reduce_motion: Option<bool>,
    pub confirm_button: Option<ConfirmButton>,
    pub ui_sfx_volume: Option<f32>,
    pub line_ratings: Option<bool>,
    pub music_volume: Option<f32>,
    pub guide_vocal_volume: Option<f32>,
    pub voice_volume: Option<f32>,
    pub lane_mode: Option<LaneMode>,
    pub window_mode: Option<WindowMode>,
}

impl SettingsPatch {
    pub fn validate(&self) -> Result<(), String> {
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
        if let Some(vol) = self.voice_volume {
            if !(0.0..=1.0).contains(&vol) || vol.is_nan() {
                return Err(format!("voice_volume out of range (0.0..=1.0): {vol}"));
            }
        }
        Ok(())
    }
}
