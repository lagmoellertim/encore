use crate::error::AppError;
use crate::state::AppState;
use tauri::{AppHandle, State};

#[tauri::command(async)]
#[specta::specta]
pub fn latency_calibrate_start(
    state: State<'_, AppState>,
    app: AppHandle,
    device_ids: Vec<String>,
) -> Result<(), AppError> {
    crate::calibration::manager().start_calibration(&state, app, device_ids)
}

#[tauri::command(async)]
#[specta::specta]
pub fn latency_calibrate_cancel(state: State<'_, AppState>) -> Result<(), AppError> {
    crate::calibration::manager().cancel_calibration(&state)
}
