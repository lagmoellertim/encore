//! Events (a party, a get-together): start one, see it while it runs, end it, look back on it. Rounds finished
//! while one runs join it on their own (SingSession::finish).

use crate::error::AppError;
use crate::state::AppState;

fn internal(e: encore_store::StoreError) -> AppError {
    AppError::internal(e.to_string())
}

/// A name given to a singer on Results: the round then counts for them in its event. Returns whether the round
/// belongs to an event.
pub fn event_name_singer(
    state: &AppState,
    round_id: String,
    mic_number: u32,
    name: String,
) -> Result<bool, AppError> {
    state
        .store
        .event_name_singer(&round_id, mic_number, &name)
        .map_err(internal)
}
