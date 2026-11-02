use crate::error::AppError;
use crate::state::AppState;
use karaoke_store::{Settings, SettingsPatch};
use tauri::{AppHandle, Emitter, State};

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
    if patch.ui_sfx_volume.is_some() || patch.ui_sfx_muted.is_some() {
        state
            .audio_engine
            .set_ui_sound_config(patch.ui_sfx_volume, patch.ui_sfx_muted);
    }
    if let Some(vol) = patch.music_volume {
        state.audio_engine.set_music_gain(vol);
        let player = state.media_player.lock().await;
        if let Some(p) = player.as_ref() {
            p.set_master_gain(vol);
        }
    }

    let updated = state
        .store
        .update_settings(&patch)
        .map_err(|e| AppError::internal(e.to_string()))?;

    let _ = app.emit("settings_changed", &updated);

    Ok(updated)
}
