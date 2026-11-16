#![cfg(debug_assertions)]

use crate::error::AppError;
use crate::mics::MicPitchEvent;
use crate::paths::app_data_dir;
use crate::state::AppState;
use encore_audio::PlaybackState;
use encore_core::PitchResult;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, State};
use tauri_specta::Event;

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
    encore_audio::start_voice_debug_recording(dur, &path_str)
        .map_err(|e| AppError::internal(e.to_string()))?;
    Ok(path_str)
}

#[tauri::command]
#[specta::specta]
pub fn record_output_sample(
    duration_seconds: Option<f32>,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let dur = duration_seconds.unwrap_or(5.0);
    let debug_dir = get_debug_dir()?;
    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let path = debug_dir.join(format!("debug_output_{}.wav", timestamp));
    let path_str = path.to_string_lossy().to_string();
    state
        .audio_engine
        .write_output_debug_wav(dur, &path_str)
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
#[serde(rename_all = "camelCase")]
pub struct DebugSourceInfo {
    pub id: String,
    pub name: String,
    pub sorts: Vec<String>,
    pub ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readiness: Option<encore_plugins::PluginReadiness>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct DebugState {
    pub active_mics: Vec<String>,
    pub playback_state: Option<PlaybackState>,
    pub library_paths: Vec<String>,
    #[specta(type = u32)]
    pub library_song_count: usize,
    pub audio_engine: encore_audio::AudioEngineState,
    pub plugins: Vec<encore_plugins::PluginInfo>,
    pub sources: Vec<DebugSourceInfo>,
    pub jobs: Vec<encore_plugins::DownloadJob>,
}

#[tauri::command]
#[specta::specta]
pub async fn debug_state(state: State<'_, AppState>) -> Result<DebugState, AppError> {
    let mics = state.mic_registry.active_mic_numbers();

    let playback_state = {
        let player = state.media_player.lock().await;
        player.as_ref().map(|p| p.state())
    };

    let paths = state
        .library_paths
        .lock()?
        .clone();

    let query_res = state
        .store
        .library_query(&encore_store::LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: None,
            offset: 0,
            limit: 1,
        })
        .map_err(|e| AppError::internal(e.to_string()))?;

    let library_paths = paths.iter().map(|p| p.to_string_lossy().to_string()).collect();

    let mut plugins = state.plugin_host.list();
    for p in &mut plugins {
        crate::commands::plugins::format_plugin_icon(p);
    }

    let sources = state
        .plugin_host
        .list()
        .into_iter()
        .filter(|p| p.source.is_some())
        .map(|p| {
            let is_ready = matches!(
                p.state,
                encore_plugins::PluginStatus::Ready | encore_plugins::PluginStatus::Running
            ) && p.readiness.as_ref().map_or(false, |r| r.ready);
            DebugSourceInfo {
                id: p.id,
                name: p.name,
                sorts: p.source.map(|s| s.sorts).unwrap_or_default(),
                ready: is_ready,
                readiness: p.readiness,
            }
        })
        .collect();

    let jobs = state.download_manager.list();

    Ok(DebugState {
        active_mics: mics,
        playback_state,
        library_paths,
        library_song_count: query_res.total as usize,
        audio_engine: state.audio_engine.debug_state(),
        plugins,
        sources,
        jobs,
    })
}

#[tauri::command]
#[specta::specta]
pub fn debug_inject_pitch(
    app: AppHandle,
    state: State<'_, AppState>,
    mic: u32,
    midi: f32,
    clarity: Option<f32>,
    rms: Option<f32>,
) -> Result<(), AppError> {
    let clarity = clarity.unwrap_or(0.9);
    let rms = rms.unwrap_or(0.1);
    let frequency = encore_core::midi_to_frequency(midi);
    let semitone = midi.round() as i32;
    let cents_offset = (midi - semitone as f32) * 100.0;
    let note_name = encore_core::pitch::note_name_static(semitone);

    let pitch = PitchResult {
        frequency,
        clarity,
        rms,
        midi_note: midi,
        semitone,
        cents_offset,
        note_name,
        timestamp_ms: None,
    };

    let event = MicPitchEvent {
        number: mic,
        pitch: pitch.clone(),
    };

    let _ = event.emit(&app);
    state.mic_registry.dispatch_pitch(mic, &pitch);

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn debug_pad(
    app: AppHandle,
    button: crate::gamepad::PadButton,
    hold_ms: Option<u64>,
) -> Result<(), AppError> {
    let _ = (crate::gamepad::PadDevicesEvent {
            connected: vec![crate::gamepad::PadDeviceInfo {
                id: "debug-pad".to_string(),
                family: crate::gamepad::PadFamily::Generic,
                name: "Debug Gamepad".to_string(),
            }],
        }).emit(&app);

    let hold = hold_ms.unwrap_or(50);
    let _ = (crate::gamepad::PadInputEvent {
            button,
            pressed: true,
            value: 1.0,
            family: crate::gamepad::PadFamily::Generic,
        }).emit(&app);

    if hold > 0 {
        tokio::time::sleep(std::time::Duration::from_millis(hold)).await;
        let _ = (crate::gamepad::PadInputEvent {
                button,
                pressed: false,
                value: 0.0,
                family: crate::gamepad::PadFamily::Generic,
            }).emit(&app);
    }

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn debug_rewind_fake_mics() -> Result<(), AppError> {
    encore_audio::input::rewind_fake_mics();
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn debug_simulate_output_loss(state: State<'_, AppState>, lost: bool) -> Result<(), AppError> {
    state.audio_engine.simulate_output_loss(lost);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn debug_plugin_request(
    id: String,
    method: String,
    params: Option<serde_json::Value>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, AppError> {
    state
        .plugin_host
        .request(&id, &method, params.unwrap_or(serde_json::Value::Null), None)
        .await
        .map_err(|e| AppError::internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tracing_init_and_debug_console() {
        let env_filter = tracing_subscriber::EnvFilter::new("info,encore=debug,webview=debug");
        let _ = tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_writer(std::io::stderr)
            .try_init();

        tracing::warn!("Sample rust warning message");
        debug_console("error".to_string(), "Sample webview error message".to_string(), Some("at test:1:1".to_string()));
    }
}
