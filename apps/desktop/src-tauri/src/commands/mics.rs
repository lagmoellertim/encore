use crate::error::AppError;
use crate::state::AppState;
use crossbeam_channel::unbounded;
use karaoke_audio::{
    list_input_devices, start_mic_pitch_tracking_full, AudioDeviceInfo, ChannelRoute,
    PlayerPitchEvent,
};
use karaoke_core::PitchResult;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "mic_pitch_detected")]
pub struct MicPitchEvent {
    pub mic_id: String,
    pub pitch: PitchResult,
}

#[tauri::command]
#[specta::specta]
pub fn get_audio_devices() -> Result<Vec<AudioDeviceInfo>, AppError> {
    list_input_devices().map_err(|e| AppError::device(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn start_mic_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    mic_id: String,
    device_id: Option<String>,
    channel: Option<u32>,
    gain: Option<f32>,
) -> Result<u32, AppError> {
    static NEXT_STREAM_TOKEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let mut mics = state.active_mics.lock()?;

    if let Some((_, old)) = mics.remove(&mic_id) {
        old.stop();
    }

    let (tx, rx) = unbounded::<PitchResult>();
    let stream = start_mic_pitch_tracking_full(
        device_id.as_deref(),
        channel,
        gain,
        tx,
    )
    .map_err(|e| AppError::device(e.to_string()))?;
    let token = NEXT_STREAM_TOKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    mics.insert(mic_id.clone(), (token, stream));

    let app_clone = app.clone();
    let mic_id_clone = mic_id.clone();
    std::thread::spawn(move || {
        while let Ok(pitch) = rx.recv() {
            let event = MicPitchEvent {
                mic_id: mic_id_clone.clone(),
                pitch: pitch.clone(),
            };
            let _ = app_clone.emit("mic_pitch_detected", &event);
            if mic_id_clone == "mic-1" || mic_id_clone == "1" {
                let _ = app_clone.emit("player_pitch_detected", &PlayerPitchEvent { player: 1, pitch });
            } else if mic_id_clone == "mic-2" || mic_id_clone == "2" {
                let _ = app_clone.emit("player_pitch_detected", &PlayerPitchEvent { player: 2, pitch });
            }
        }
    });

    Ok(token)
}

/// Stops the stream for `mic_id`. With a `token`, only the stream that start returned it for
/// is stopped, so a late cleanup from a screen that is leaving can't close the next screen's stream.
#[tauri::command]
#[specta::specta]
pub fn stop_mic_stream(state: State<'_, AppState>, mic_id: String, token: Option<u32>) -> Result<(), AppError> {
    let mut mics = state.active_mics.lock()?;
    let matches = match (mics.get(&mic_id), token) {
        (Some((current, _)), Some(t)) => *current == t,
        (Some(_), None) => true,
        (None, _) => false,
    };
    if matches {
        if let Some((_, stream)) = mics.remove(&mic_id) {
            stream.stop();
        }
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn start_player_mic(
    app: AppHandle,
    state: State<'_, AppState>,
    player: u8,
    device_id: Option<String>,
    device_name: Option<String>,
    channel_route: Option<ChannelRoute>,
) -> Result<(), AppError> {
    let mic_id = format!("mic-{}", player);
    let channel = match channel_route {
        Some(ChannelRoute::LeftOnly) => Some(1),
        Some(ChannelRoute::RightOnly) => Some(2),
        _ => Some(0),
    };
    let dev = device_id.or(device_name);
    start_mic_stream(app, state, mic_id, dev, channel, None).map(|_| ())
}

#[tauri::command]
#[specta::specta]
pub fn stop_player_mic(state: State<'_, AppState>, player: u8) -> Result<(), AppError> {
    stop_mic_stream(state, format!("mic-{}", player), None)
}

#[tauri::command]
#[specta::specta]
pub fn stop_all_mics(state: State<'_, AppState>) -> Result<(), AppError> {
    let mut mics = state.active_mics.lock()?;
    for (_, (_, stream)) in mics.drain() {
        stream.stop();
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn start_microphone(
    app: AppHandle,
    state: State<'_, AppState>,
    device_id: Option<String>,
    device_name: Option<String>,
) -> Result<(), AppError> {
    let dev = device_id.or(device_name);
    start_player_mic(app, state, 1, dev, None, None)
}

#[tauri::command]
#[specta::specta]
pub fn stop_microphone(state: State<'_, AppState>) -> Result<(), AppError> {
    stop_player_mic(state, 1)
}
