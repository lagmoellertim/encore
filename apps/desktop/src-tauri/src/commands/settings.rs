use crate::error::AppError;
use crate::state::AppState;
use encore_store::{Settings, SettingsPatch};
use tauri::{AppHandle, State};
use tauri_specta::Event;

#[tauri::command]
#[specta::specta]
pub fn settings_get(state: State<'_, AppState>) -> Result<Settings, AppError> {
    state
        .store
        .get_settings()
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn settings_update(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<Settings, AppError> {
    patch.validate().map_err(AppError::invalid_argument)?;

    // Apply audio engine bus adjustments
    // Volumes are slider positions; the engine takes linear gains (see `volume_to_gain`).
    if let Some(vol) = patch.ui_sfx_volume {
        state
            .audio_engine
            .set_ui_sound_config(Some(encore_audio::volume_to_gain(vol)));
    }
    if let Some(vol) = patch.music_volume {
        // The music bus only (songs and previews). Setting the master as well squared the music
        // level during a song, turned UI sounds down with it, and undid a muted run (ENCORE_MUTE).
        state
            .audio_engine
            .set_music_gain(encore_audio::volume_to_gain(vol));
    }
    if let Some(vol) = patch.preview_volume {
        state
            .audio_engine
            .set_preview_gain(encore_audio::preview_volume_to_gain(vol));
    }
    if let Some(vol) = patch.voice_volume {
        state
            .audio_engine
            .set_voice_gain(encore_audio::voice_volume_to_gain(vol));
    }
    if let Some(mode) = patch.window_mode {
        crate::window::apply_window_mode(&app, mode);
    }

    let updated = state
        .store
        .update_settings(&patch)
        .map_err(|e| AppError::internal(e.to_string()))?;

    if patch.stems_model.is_some()
        || patch.stems_mode.is_some()
        || patch.stems_live.is_some()
        || patch.stems_pause_on_battery.is_some()
        || patch.stems_run_on.is_some()
        || patch.stems_speed.is_some()
    {
        state.stems_service.notify_settings_changed();
        state.stems_controller.notify_changed();
    }

    let _ = updated.emit(&app);

    Ok(updated)
}
