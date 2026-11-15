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
    patch
        .validate()
        .map_err(AppError::invalid_argument)?;

    // Apply audio engine bus adjustments
    if patch.ui_sfx_volume.is_some() {
        state
            .audio_engine
            .set_ui_sound_config(patch.ui_sfx_volume);
    }
    if let Some(vol) = patch.music_volume {
        // The music bus only. Setting the master as well squared the music level during a song,
        // turned UI sounds down with it, and undid a muted run (ENCORE_MUTE).
        state.audio_engine.set_music_gain(vol);
    }
    if let Some(mode) = patch.window_mode {
        crate::window::apply_window_mode(&app, mode);
    }

    let updated = state
        .store
        .update_settings(&patch)
        .map_err(|e| AppError::internal(e.to_string()))?;

    let _ = updated.emit(&app);

    Ok(updated)
}
