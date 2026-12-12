use crate::error::AppError;
use crate::singing::{SingSession, SingSessionResult, SingSlotConfig};
use crate::state::AppState;
use encore_core::{compute_timeline, SingTimeline, Song};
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
    encore_audio::input::rewind_fake_mics();
    let timeline = compute_timeline(&song);

    state
        .store
        .save_song_key(&song_id, key_shift)
        .map_err(|e| AppError::internal(e.to_string()))?;

    state
        .stems_service
        .set_sing_on_screen(true, Some(song_id.clone()));

    let first_mic = slots.first().map(|s| s.mic_number).unwrap_or(1);
    let mic_latency = state
        .mic_registry
        .get_stream_input_latency(first_mic)
        .unwrap_or(0.0);
    let output_latency = state.audio_engine.output_latency_ms();
    let total_latency = mic_latency + output_latency;
    let output_device = state.audio_engine.output_device_name();
    tracing::info!(
        "Sing start latency: mic to speaker is {:.1} ms (mic {:.1} ms, output {:.1} ms on '{:?}')",
        total_latency,
        mic_latency,
        output_latency,
        output_device
    );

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
    let cb: crate::mics::PitchCallback = Arc::new(move |mic_num, pitch| {
        if let Some(ref mut session) = *session_arc.lock() {
            session.process_mic_pitch(mic_num, pitch);
        }
    });
    state.mic_registry.set_pitch_callback(Some(cb));

    Ok(timeline)
}

/// Takes the music and its video to `position_ms`. The audio moves at once and can't fail; only the video can, when
/// its ffmpeg can't be started again. That is logged, not returned: the scores must still follow the music. Returned,
/// it stopped Restart song before the scorers were reset, so the music started again with the scores at 0 and the old
/// scorers' furthest point still where the song was paused, and nothing sung before that point counted (issue #4).
async fn seek_player(state: &AppState, position_ms: f64) {
    let player_lock = state.media_player.lock().await;
    if let Some(player) = player_lock.as_ref() {
        if let Err(e) = player.seek(position_ms).await {
            tracing::warn!("The video could not follow the seek to {position_ms:.0} ms: {e:#}");
        }
    }
}

#[tauri::command]
#[specta::specta]
pub async fn sing_session_seek(
    state: State<'_, AppState>,
    position_ms: f64,
) -> Result<(), AppError> {
    seek_player(&state, position_ms).await;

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

    // Swap the transposed audio into the running player. Restarting the player gave the video a
    // new stream that the screen never connected to, so the picture froze for good.
    let mut player_lock = state.media_player.lock().await;
    if let Some(player) = player_lock.as_mut() {
        player
            .set_key(key_shift)
            .await
            .map_err(|e| AppError::internal(format!("Failed to change key: {:#}", e)))?;
    }

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn sing_session_finish(state: State<'_, AppState>) -> Result<String, AppError> {
    state.mic_registry.set_pitch_callback(None);
    state.stems_service.set_sing_on_screen(false, None);
    let mut session_guard = state.sing_session.lock();
    if let Some(ref mut session) = *session_guard {
        session.finish(&state.store, &state.session_results)
    } else {
        Err(AppError::invalid_argument("No active sing session"))
    }
}

#[tauri::command]
#[specta::specta]
pub async fn sing_session_stop(state: State<'_, AppState>) -> Result<(), AppError> {
    state.mic_registry.set_pitch_callback(None);
    state.stems_service.set_sing_on_screen(false, None);
    *state.sing_session.lock() = None;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn sing_session_restart(state: State<'_, AppState>) -> Result<(), AppError> {
    // The music goes back to the start first, and only then the scores: the mics keep sending while the pause menu is
    // open, stamped with the song's time. Reset first, a hop still stamped where the song was paused moved the new
    // scorers' furthest point there, and nothing sung before it counted.
    seek_player(&state, 0.0).await;

    let mut session_guard = state.sing_session.lock();
    if let Some(ref mut session) = *session_guard {
        encore_audio::input::rewind_fake_mics();
        session.restart();
        session.seek(0.0);
        Ok(())
    } else {
        Err(AppError::invalid_argument(
            "No active sing session to restart",
        ))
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
