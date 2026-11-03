use crate::error::AppError;
use crate::singing::{SingSession, SingSlotConfig};
use crate::state::AppState;
use karaoke_core::Song;
use std::sync::Arc;
use tauri::{AppHandle, State};

#[tauri::command]
#[specta::specta]
pub async fn sing_session_start(
    app: AppHandle,
    state: State<'_, AppState>,
    song: Song,
    slots: Vec<SingSlotConfig>,
) -> Result<(), AppError> {
    let session = SingSession::new(
        song,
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
pub async fn sing_session_stop(
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.mic_registry.set_pitch_callback(None);
    *state.sing_session.lock() = None;
    Ok(())
}
