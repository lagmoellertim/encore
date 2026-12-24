use crate::error::AppError;
use crate::mics::{FirstVoiceResult, Mic, MicColor, MicListenRequest};
use crate::state::AppState;
use encore_audio::AudioDeviceInfo;
pub fn mics_list(state: &AppState) -> Result<Vec<Mic>, AppError> {
    state.mic_registry.list_mics()
}
pub fn mic_add(
    state: &AppState,
    device_id: String,
    channel: u32,
    color: Option<MicColor>,
) -> Result<u32, AppError> {
    state.mic_registry.add_mic(device_id, channel, color)
}
pub fn mic_remove(state: &AppState, number: u32) -> Result<(), AppError> {
    state.mic_registry.remove_mic(number)
}
pub fn mic_set_gain(state: &AppState, number: u32, gain: f64) -> Result<(), AppError> {
    state.mic_registry.set_gain(number, gain)
}
pub fn mic_set_color(
    state: &AppState,
    number: u32,
    color: MicColor,
) -> Result<(), AppError> {
    state.mic_registry.set_color(number, color)
}
pub fn mic_set_input(
    state: &AppState,
    number: u32,
    device_id: String,
    channel: u32,
) -> Result<(), AppError> {
    state.mic_registry.set_input(number, device_id, channel)
}
pub fn device_set_latency(
    state: &AppState,
    device_id: String,
    ms: i64,
    calibrated: Option<bool>,
) -> Result<(), AppError> {
    state
        .mic_registry
        .set_device_latency(device_id, ms, calibrated)
}
pub fn device_get_latency(state: &AppState, device_id: String) -> Result<i64, AppError> {
    state.mic_registry.get_device_latency(&device_id)
}
pub fn mic_swap(state: &AppState, a: u32, b: u32) -> Result<(), AppError> {
    state.mic_registry.swap_mics(a, b)
}

/// The input devices the app already knows, without asking the hardware: answers at once.
/// `input_devices_changed` reports every later change.
pub fn input_devices_current(state: &AppState) -> Vec<AudioDeviceInfo> {
    state.mic_registry.input_devices()
}
pub async fn input_devices_list() -> Result<Vec<AudioDeviceInfo>, AppError> {
    tokio::task::spawn_blocking(encore_audio::list_input_devices)
        .await
        .map_err(|e| AppError::internal(e.to_string()))?
        .map_err(|e| AppError::device(e.to_string()))
}
pub async fn mics_listen(
    state: &AppState,
    request: MicListenRequest,
) -> Result<String, AppError> {
    let registry = state.mic_registry.clone();
    // Capture the page's lease generation before queuing the blocking work.
    let generation = registry.lease_generation();
    tokio::task::spawn_blocking(move || {
        registry.listen_for_generation(request, generation)
    })
    .await
    .map_err(|e| AppError::internal(e.to_string()))?
}
pub async fn mics_release(state: &AppState, lease_id: String) -> Result<(), AppError> {
    let registry = state.mic_registry.clone();
    tokio::task::spawn_blocking(move || registry.release(&lease_id))
        .await
        .map_err(|e| AppError::internal(e.to_string()))?
}
pub async fn mic_first_voice(
    state: &AppState,
    lease_id: String,
    timeout_ms: u64,
    exclude: Vec<u32>,
) -> Result<FirstVoiceResult, AppError> {
    // Waits up to `timeout_ms` for a voice. A sync command would run on the main thread and freeze
    // the whole app while it waits, so wait on a blocking worker instead.
    let registry = state.mic_registry.clone();
    tokio::task::spawn_blocking(move || {
        registry.first_voice(&lease_id, timeout_ms, &exclude)
    })
    .await
    .map_err(|e| AppError::internal(format!("first voice task failed: {e}")))?
}
