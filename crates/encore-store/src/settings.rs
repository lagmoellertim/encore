use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum ConfirmButton {
    #[default]
    Auto,
    Bottom,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum LaneMode {
    #[default]
    Part,
    Mic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum WindowMode {
    #[default]
    Windowed,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum StemsMode {
    Off,
    #[default]
    PickedAndNew,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum StemsRunOn {
    #[default]
    Best,
    Processor,
    GraphicsCard,
    AiAccelerator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum StemsSpeed {
    Slow,
    #[default]
    Balanced,
    Fast,
}

/// The preview volume to start with: about 13 dB under the song while singing (see preview_volume_to_gain).
pub const DEFAULT_PREVIEW_VOLUME: f32 = 0.6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct Settings {
    pub video_default: bool,
    pub reduce_motion: bool,
    pub confirm_button: ConfirmButton,
    pub ui_sfx_volume: f32,
    pub line_ratings: bool,
    pub music_volume: f32,
    /// How loud songs play while choosing one (Library and Get Ready previews), 0 to 1: quieter than singing by
    /// default, so picking a song doesn't jump in at full volume.
    pub preview_volume: f32,
    pub guide_vocal_volume: f32,
    pub voice_volume: f32,
    pub lane_mode: LaneMode,
    pub window_mode: WindowMode,
    /// `Fullscreen` as a borderless window over the whole display (macOS). Not a `WindowMode` of its own: a version
    /// that doesn't know a mode can't read the settings and falls back to the defaults for all of them.
    #[specta(skip)]
    pub window_borderless: bool,
    pub stems_model: Option<String>,
    pub stems_mode: StemsMode,
    pub stems_live: bool,
    pub stems_pause_on_battery: bool,
    pub stems_run_on: StemsRunOn,
    pub stems_speed: StemsSpeed,
    /// The folder each file-picker caller's last pick was in, by caller ("library", "plugin"; doc-39).
    pub picker_last: BTreeMap<String, String>,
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
            preview_volume: DEFAULT_PREVIEW_VOLUME,
            guide_vocal_volume: 0.5,
            voice_volume: 0.5,
            lane_mode: LaneMode::Part,
            window_mode: WindowMode::Windowed,
            window_borderless: false,
            stems_model: None,
            stems_mode: StemsMode::PickedAndNew,
            stems_live: false,
            stems_pause_on_battery: true,
            stems_run_on: StemsRunOn::Best,
            stems_speed: StemsSpeed::Balanced,
            picker_last: BTreeMap::new(),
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
        if let Some(v) = patch.preview_volume {
            self.preview_volume = v;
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
        if let Some(v) = patch.window_borderless {
            self.window_borderless = v;
        }
        if let Some(v) = patch.stems_model {
            self.stems_model = v;
        }
        if let Some(v) = patch.stems_mode {
            self.stems_mode = v;
        }
        if let Some(v) = patch.stems_live {
            self.stems_live = v;
        }
        if let Some(v) = patch.stems_pause_on_battery {
            self.stems_pause_on_battery = v;
        }
        if let Some(v) = patch.stems_run_on {
            self.stems_run_on = v;
        }
        if let Some(v) = patch.stems_speed {
            self.stems_speed = v;
        }
        if let Some(v) = patch.picker_last {
            self.picker_last.extend(v);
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
    pub preview_volume: Option<f32>,
    pub guide_vocal_volume: Option<f32>,
    pub voice_volume: Option<f32>,
    pub lane_mode: Option<LaneMode>,
    pub window_mode: Option<WindowMode>,
    #[serde(default)]
    #[specta(skip)]
    pub window_borderless: Option<bool>,
    /// `None` leaves `stems_model` unchanged; `Some(None)` clears it; `Some(Some(id))` sets it.
    pub stems_model: Option<Option<String>>,
    pub stems_mode: Option<StemsMode>,
    pub stems_live: Option<bool>,
    pub stems_pause_on_battery: Option<bool>,
    pub stems_run_on: Option<StemsRunOn>,
    pub stems_speed: Option<StemsSpeed>,
    /// Merged into `picker_last` by key.
    pub picker_last: Option<BTreeMap<String, String>>,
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
        if let Some(vol) = self.preview_volume {
            if !(0.0..=1.0).contains(&vol) || vol.is_nan() {
                return Err(format!("preview_volume out of range (0.0..=1.0): {vol}"));
            }
        }
        if let Some(vol) = self.guide_vocal_volume {
            if !(0.0..=1.0).contains(&vol) || vol.is_nan() {
                return Err(format!(
                    "guide_vocal_volume out of range (0.0..=1.0): {vol}"
                ));
            }
        }
        if let Some(Some(ref model_id)) = self.stems_model {
            if model_id.trim().is_empty() {
                return Err("stems_model must not be empty".to_string());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_last_patch_merges_by_key() {
        let mut s = Settings::default();
        s.apply_patch(SettingsPatch {
            picker_last: Some(BTreeMap::from([("library".into(), "/a".into())])),
            ..Default::default()
        });
        s.apply_patch(SettingsPatch {
            picker_last: Some(BTreeMap::from([("plugin".into(), "/b".into())])),
            ..Default::default()
        });
        assert_eq!(s.picker_last.len(), 2);
        assert_eq!(s.picker_last["library"], "/a");
    }
}
