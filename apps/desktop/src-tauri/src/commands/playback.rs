use crate::error::AppError;
use crate::state::AppState;
use karaoke_audio::{MediaPlaybackManager, PlaybackState, UiSoundKind};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_specta::Event;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct MediaSessionInfo {
    pub video_stream_url: Option<String>,
    pub duration_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct RuntimeFlags {
    pub headless: bool,
    pub muted: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn start_media_playback_inner(
    app: &AppHandle,
    state: &AppState,
    backing_path: String,
    vocals_path: Option<String>,
    video_path_or_url: Option<String>,
    videogap_ms: Option<f64>,
    initial_vocal_volume: Option<f32>,
    start_ms: Option<f64>,
    pitch_shift_semitones: Option<i32>,
) -> Result<MediaSessionInfo, AppError> {
    let mut player_lock = state.media_player.lock().await;
    if let Some(mut old) = player_lock.take() {
        old.stop().await;
    }

    let resolved_video_path = video_path_or_url.map(|v| {
        let is_stream = v.starts_with("rtsp://")
            || v.starts_with("rtmp://")
            || v.starts_with("srt://")
            || v.starts_with("http://")
            || v.starts_with("https://");
        if !is_stream && !v.starts_with('/') {
            if let Some(parent) = Path::new(&backing_path).parent() {
                let candidate = parent.join(&v);
                if candidate.is_file() {
                    return candidate.to_string_lossy().to_string();
                }
            }
        }
        v
    });

    let is_muted = std::env::var("AURA_MUTE").map(|v| v == "1" || v == "true").unwrap_or(false)
        || std::env::args().any(|a| a == "--no-audio" || a == "--mute");

    let manager = MediaPlaybackManager::start_full(
        Arc::clone(&state.audio_engine),
        backing_path,
        vocals_path,
        resolved_video_path,
        videogap_ms,
        initial_vocal_volume.unwrap_or(if is_muted { 0.0 } else { 0.5 }),
        start_ms.unwrap_or(0.0),
        pitch_shift_semitones,
    )
    .await
    .map_err(|e| AppError::internal(format!("Failed to start media playback: {:#}", e)))?;

    let video_stream_url = manager.video_stream_url();
    let state_init = manager.state();
    let duration_ms = state_init.duration_ms;

    *player_lock = Some(manager);
    drop(player_lock);

    let player_arc = Arc::clone(&state.media_player);
    let app_handle = app.clone();

    tokio::spawn(async move {
        let mut interval = tokio::time::interval(tokio::time::Duration::from_millis(40));
        loop {
            interval.tick().await;
            let lock = player_arc.lock().await;
            if let Some(player) = lock.as_ref() {
                let s = player.state();
                let _ = s.emit(&app_handle);
                if s.finished {
                    break;
                }
            } else {
                break;
            }
        }
    });

    Ok(MediaSessionInfo {
        video_stream_url,
        duration_ms,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn start_media_playback(
    app: AppHandle,
    state: State<'_, AppState>,
    backing_path: String,
    vocals_path: Option<String>,
    video_path_or_url: Option<String>,
    videogap_ms: Option<f64>,
    initial_vocal_volume: Option<f32>,
    start_ms: Option<f64>,
    pitch_shift_semitones: Option<i32>,
) -> Result<MediaSessionInfo, AppError> {
    start_media_playback_inner(
        &app,
        &state,
        backing_path,
        vocals_path,
        video_path_or_url,
        videogap_ms,
        initial_vocal_volume,
        start_ms,
        pitch_shift_semitones,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn pause_media_playback(state: State<'_, AppState>) -> Result<(), AppError> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.pause();
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn resume_media_playback(state: State<'_, AppState>) -> Result<(), AppError> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.play();
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn seek_media_playback(state: State<'_, AppState>, position_ms: f64) -> Result<(), AppError> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.seek(position_ms).await.map_err(|e| AppError::internal(e.to_string()))?;
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn stop_media_playback(state: State<'_, AppState>) -> Result<(), AppError> {
    let mut lock = state.media_player.lock().await;
    if let Some(mut player) = lock.take() {
        player.stop().await;
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn get_runtime_flags() -> RuntimeFlags {
    let is_headless = crate::window::is_headless();
    let is_muted = std::env::args().any(|a| a == "--no-audio" || a == "--mute")
        || std::env::var("AURA_MUTE").map(|v| v == "1" || v == "true").unwrap_or(false);

    RuntimeFlags {
        headless: is_headless,
        muted: is_muted,
    }
}

// `async` keeps it off the main thread, because it can decode a whole song.
#[tauri::command(async)]
#[specta::specta]
pub fn preview_play(
    state: State<'_, AppState>,
    audio_path: String,
    vocals_path: Option<String>,
    start_ms: Option<f64>,
    key_shift: Option<i32>,
) -> Result<(), AppError> {
    let key = key_shift.unwrap_or(0);
    if !(-6..=6).contains(&key) {
        return Err(AppError::invalid_argument(format!(
            "key_shift must be between -6 and +6 semitones, got {}",
            key
        )));
    }
    state
        .audio_engine
        .preview_play(audio_path, vocals_path, start_ms, key_shift)
        .map_err(|e| AppError::internal(e.to_string()))
}

// `async` for the same reason as `preview_play`.
#[tauri::command(async)]
#[specta::specta]
pub fn preview_set_key(
    state: State<'_, AppState>,
    key_shift: i32,
) -> Result<(), AppError> {
    if !(-6..=6).contains(&key_shift) {
        return Err(AppError::invalid_argument(format!(
            "key_shift must be between -6 and +6 semitones, got {}",
            key_shift
        )));
    }
    state
        .audio_engine
        .preview_set_key(key_shift)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn preview_stop(state: State<'_, AppState>) -> Result<(), AppError> {
    state.audio_engine.preview_stop();
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn ui_sound(state: State<'_, AppState>, kind: UiSoundKind) -> Result<(), AppError> {
    state.audio_engine.play_ui_sound(kind);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_media_master_volume(state: State<'_, AppState>, volume: f32) -> Result<(), AppError> {
    state.audio_engine.set_master_gain(volume);
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.set_master_gain(volume);
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_media_vocal_volume(state: State<'_, AppState>, volume: f32) -> Result<(), AppError> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.set_vocal_volume(volume);
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn get_media_playback_state(state: State<'_, AppState>) -> Result<Option<PlaybackState>, AppError> {
    let lock = state.media_player.lock().await;
    Ok(lock.as_ref().map(|p| p.state()))
}
