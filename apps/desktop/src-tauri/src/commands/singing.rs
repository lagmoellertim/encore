use crate::error::AppError;
use crate::singing::{SingSession, SingSessionResult, SingSlotConfig};
use crate::state::AppState;
use karaoke_core::Song;
use std::sync::Arc;
use tauri::{AppHandle, State};

#[tauri::command]
#[specta::specta]
pub async fn sing_session_start(
    app: AppHandle,
    state: State<'_, AppState>,
    song_id: String,
    song: Song,
    key_shift: i32,
    slots: Vec<SingSlotConfig>,
) -> Result<(), AppError> {
    karaoke_audio::input::rewind_fake_mics();
    let session = SingSession::new(
        song_id,
        song,
        key_shift,
        slots,
        app,
        Arc::clone(&state.audio_engine),
        &state.mic_registry,
    );

    *state.sing_session.lock() = Some(session);

    let session_arc = Arc::clone(&state.sing_session);
    let cb: Arc<dyn Fn(u32, &karaoke_core::PitchResult) + Send + Sync> = Arc::new(move |mic_num, pitch| {
        if let Some(ref mut session) = *session_arc.lock() {
            session.process_mic_pitch(mic_num, pitch);
        }
    });
    state.mic_registry.set_pitch_callback(Some(cb));

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn sing_session_finish(
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    state.mic_registry.set_pitch_callback(None);
    let mut session_guard = state.sing_session.lock();
    if let Some(ref mut session) = *session_guard {
        session.finish(&state.store, &state.session_results)
    } else {
        Err(AppError::invalid_argument("No active sing session"))
    }
}

#[tauri::command]
#[specta::specta]
pub async fn sing_session_stop(
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.mic_registry.set_pitch_callback(None);
    *state.sing_session.lock() = None;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn sing_session_restart(
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let mut session_guard = state.sing_session.lock();
    if let Some(ref mut session) = *session_guard {
        karaoke_audio::input::rewind_fake_mics();
        session.restart();
        Ok(())
    } else {
        Err(AppError::invalid_argument("No active sing session to restart"))
    }
}

#[tauri::command]
#[specta::specta]
pub async fn result_get(
    state: State<'_, AppState>,
    id: String,
) -> Result<SingSessionResult, AppError> {
    state
        .session_results
        .lock()
        .get(&id)
        .cloned()
        .ok_or_else(|| AppError::not_found(format!("Result '{}' not found", id)))
}
