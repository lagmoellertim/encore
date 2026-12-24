use crate::error::AppError;
use crate::state::AppState;
use crate::backend::events::AppHandle;
pub fn latency_calibrate_start(
    state: &AppState,
    app: AppHandle,
    device_ids: Vec<String>,
) -> Result<(), AppError> {
    crate::calibration::manager().start_calibration(&state, app, device_ids)
}
pub fn latency_calibrate_cancel(state: &AppState) -> Result<(), AppError> {
    crate::calibration::manager().cancel_calibration(&state)
}
