#![cfg(debug_assertions)]

use crate::commands::mics::MicPitchEvent;
use crate::error::AppError;
use crate::library::scan::scan_folder_recursive;
use crate::paths::app_data_dir;
use crate::state::AppState;
use karaoke_audio::{PlaybackState, PlayerPitchEvent};
use karaoke_core::PitchResult;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};

pub fn get_debug_dir() -> Result<PathBuf, AppError> {
    let debug_dir = app_data_dir().join("debug");
    std::fs::create_dir_all(&debug_dir).map_err(|e| AppError::io(e.to_string()))?;
    Ok(debug_dir)
}

#[tauri::command]
#[specta::specta]
pub fn record_voice_debug_sample(duration_seconds: Option<f32>) -> Result<String, AppError> {
    let dur = duration_seconds.unwrap_or(5.0);
    let debug_dir = get_debug_dir()?;
    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let path = debug_dir.join(format!("debug_singing_{}.wav", timestamp));
    let path_str = path.to_string_lossy().to_string();
    karaoke_audio::start_voice_debug_recording(dur, &path_str)
        .map_err(|e| AppError::internal(e.to_string()))?;
    Ok(path_str)
}

#[tauri::command]
#[specta::specta]
pub fn save_pitch_debug_trace(trace_json: String) -> Result<String, AppError> {
    let debug_dir = get_debug_dir()?;
    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let path = debug_dir.join(format!("debug_pitch_trace_{}.json", timestamp));
    std::fs::write(&path, trace_json).map_err(|e| AppError::io(e.to_string()))?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
#[specta::specta]
pub fn debug_console(level: String, message: String, stack: Option<String>) {
    let msg = match stack {
        Some(s) if !s.trim().is_empty() => format!("{}\n{}", message, s),
        _ => message,
    };
    match level.to_lowercase().as_str() {
        "error" => tracing::error!(target: "webview", "{}", msg),
        "warn" | "warning" => tracing::warn!(target: "webview", "{}", msg),
        "info" => tracing::info!(target: "webview", "{}", msg),
        "debug" => tracing::debug!(target: "webview", "{}", msg),
        _ => tracing::info!(target: "webview", "{}", msg),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct DebugState {
    pub active_mics: Vec<String>,
    pub playback_state: Option<PlaybackState>,
    pub library_paths: Vec<String>,
    #[specta(type = u32)]
    pub library_song_count: usize,
    pub audio_engine: karaoke_audio::AudioEngineState,
}

#[tauri::command]
#[specta::specta]
pub async fn debug_state(state: State<'_, AppState>) -> Result<DebugState, AppError> {
    let mics = state
        .active_mics
        .lock()?
        .keys()
        .cloned()
        .collect();

    let playback_state = {
        let player = state.media_player.lock().await;
        player.as_ref().map(|p| p.state())
    };

    let paths = state
        .library_paths
        .lock()?
        .clone();

    let mut scanned_songs = Vec::new();
    for p in &paths {
        scan_folder_recursive(p, &mut scanned_songs);
    }

    let library_paths = paths.iter().map(|p| p.to_string_lossy().to_string()).collect();

    Ok(DebugState {
        active_mics: mics,
        playback_state,
        library_paths,
        library_song_count: scanned_songs.len(),
        audio_engine: state.audio_engine.debug_state(),
    })
}

#[tauri::command]
#[specta::specta]
pub fn debug_inject_pitch(
    app: AppHandle,
    mic_id: String,
    midi: f32,
    clarity: Option<f32>,
    rms: Option<f32>,
) -> Result<(), AppError> {
    let clarity = clarity.unwrap_or(0.9);
    let rms = rms.unwrap_or(0.1);
    let frequency = karaoke_core::midi_to_frequency(midi);
    let semitone = midi.round() as i32;
    let cents_offset = (midi - semitone as f32) * 100.0;
    let note_name = karaoke_core::midi_to_note_name(semitone);

    let pitch = PitchResult {
        frequency,
        clarity,
        rms,
        midi_note: midi,
        semitone,
        cents_offset,
        note_name,
    };

    let event = MicPitchEvent {
        mic_id: mic_id.clone(),
        pitch: pitch.clone(),
    };

    let _ = app.emit("mic_pitch_detected", &event);

    if mic_id == "mic-1" || mic_id == "1" {
        let _ = app.emit("player_pitch_detected", &PlayerPitchEvent { player: 1, pitch: pitch.clone() });
    } else if mic_id == "mic-2" || mic_id == "2" {
        let _ = app.emit("player_pitch_detected", &PlayerPitchEvent { player: 2, pitch: pitch.clone() });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tracing_init_and_debug_console() {
        let env_filter = tracing_subscriber::EnvFilter::new("info,aura_karaoke=debug,aura=debug,webview=debug");
        let _ = tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_writer(std::io::stderr)
            .try_init();

        tracing::warn!("Sample rust warning message");
        debug_console("error".to_string(), "Sample webview error message".to_string(), Some("at test:1:1".to_string()));
    }
}
