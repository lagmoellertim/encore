use crate::error::AppError;
use crate::singing::{SingSession, SingSessionResult, SingSlotConfig};
use crate::state::AppState;
use karaoke_core::{compute_timeline, SingTimeline, Song};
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
) -> Result<SingTimeline, AppError> {
    karaoke_audio::input::rewind_fake_mics();
    let timeline = compute_timeline(&song);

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

    Ok(timeline)
}

#[tauri::command]
#[specta::specta]
pub async fn sing_session_seek(
    state: State<'_, AppState>,
    position_ms: f64,
) -> Result<(), AppError> {
    let player_lock = state.media_player.lock().await;
    if let Some(player) = player_lock.as_ref() {
        player.seek(position_ms).await.map_err(|e| AppError::internal(e.to_string()))?;
    }
    drop(player_lock);

    let mut session_guard = state.sing_session.lock();
    if let Some(ref mut session) = *session_guard {
        session.seek(position_ms);
    }
    Ok(())
}

pub fn validate_key_shift(key_shift: i32) -> Result<(), AppError> {
    if !(-6..=6).contains(&key_shift) {
        return Err(AppError::invalid_argument(format!(
            "key_shift {} is out of range (-6 to +6)",
            key_shift
        )));
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn sing_session_set_key(
    app: AppHandle,
    state: State<'_, AppState>,
    key_shift: i32,
) -> Result<(), AppError> {
    validate_key_shift(key_shift)?;

    {
        let mut session_guard = state.sing_session.lock();
        if let Some(ref mut session) = *session_guard {
            session.set_key(key_shift);
        } else {
            return Err(AppError::invalid_argument("No active sing session"));
        }
    }

    let playback_info = {
        let player_lock = state.media_player.lock().await;
        player_lock.as_ref().map(|p| {
            let params = p.params().clone();
            let st = p.state();
            (params, st.position_ms, st.vocal_volume)
        })
    };

    if let Some((params, current_ms, vocal_vol)) = playback_info {
        crate::commands::playback::start_media_playback_inner(
            &app,
            &state,
            params.backing_path,
            params.vocals_path,
            params.video_path_or_url,
            params.videogap_ms,
            Some(vocal_vol),
            Some(current_ms),
            Some(key_shift),
        )
        .await?;
    }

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
