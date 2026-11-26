use crate::error::AppError;
use crate::mics::{FirstVoiceResult, Mic, MicColor, MicListenRequest};
use crate::state::AppState;
use encore_audio::AudioDeviceInfo;
use tauri::State;

#[tauri::command]
#[specta::specta]
pub fn mics_list(state: State<'_, AppState>) -> Result<Vec<Mic>, AppError> {
    state.mic_registry.list_mics()
}

#[tauri::command]
#[specta::specta]
pub fn mic_add(
    state: State<'_, AppState>,
    device_id: String,
    channel: u32,
    color: Option<MicColor>,
) -> Result<u32, AppError> {
    state.mic_registry.add_mic(device_id, channel, color)
}

#[tauri::command]
#[specta::specta]
pub fn mic_remove(state: State<'_, AppState>, number: u32) -> Result<(), AppError> {
    state.mic_registry.remove_mic(number)
}

#[tauri::command]
#[specta::specta]
pub fn mic_set_gain(state: State<'_, AppState>, number: u32, gain: f64) -> Result<(), AppError> {
    state.mic_registry.set_gain(number, gain)
}

#[tauri::command]
#[specta::specta]
pub fn mic_set_color(
    state: State<'_, AppState>,
    number: u32,
    color: MicColor,
) -> Result<(), AppError> {
    state.mic_registry.set_color(number, color)
}

#[tauri::command]
#[specta::specta]
pub fn mic_set_input(
    state: State<'_, AppState>,
    number: u32,
    device_id: String,
    channel: u32,
) -> Result<(), AppError> {
    state.mic_registry.set_input(number, device_id, channel)
}

#[tauri::command]
#[specta::specta]
pub fn device_set_latency(
    state: State<'_, AppState>,
    device_id: String,
    ms: i64,
    calibrated: Option<bool>,
) -> Result<(), AppError> {
    state
        .mic_registry
        .set_device_latency(device_id, ms, calibrated)
}

#[tauri::command]
#[specta::specta]
pub fn device_get_latency(state: State<'_, AppState>, device_id: String) -> Result<i64, AppError> {
    state.mic_registry.get_device_latency(&device_id)
}

#[tauri::command]
#[specta::specta]
pub fn mic_swap(state: State<'_, AppState>, a: u32, b: u32) -> Result<(), AppError> {
    state.mic_registry.swap_mics(a, b)
}

#[tauri::command]
#[specta::specta]
pub fn input_devices_list() -> Result<Vec<AudioDeviceInfo>, AppError> {
    encore_audio::list_input_devices().map_err(|e| AppError::device(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn mics_listen(
    state: State<'_, AppState>,
    request: MicListenRequest,
) -> Result<String, AppError> {
    state.mic_registry.listen(request)
}

#[tauri::command]
#[specta::specta]
pub fn mics_release(state: State<'_, AppState>, lease_id: String) -> Result<(), AppError> {
    state.mic_registry.release(&lease_id)
}

#[tauri::command]
#[specta::specta]
pub async fn mic_first_voice(
    state: State<'_, AppState>,
    lease_id: String,
    timeout_ms: u64,
    exclude: Vec<u32>,
) -> Result<FirstVoiceResult, AppError> {
    // Waits up to `timeout_ms` for a voice. A sync command would run on the main thread and freeze
    // the whole app while it waits, so wait on a blocking worker instead.
    let registry = state.mic_registry.clone();
    tauri::async_runtime::spawn_blocking(move || {
        registry.first_voice(&lease_id, timeout_ms, &exclude)
    })
    .await
    .map_err(|e| AppError::internal(format!("first voice task failed: {e}")))?
}
