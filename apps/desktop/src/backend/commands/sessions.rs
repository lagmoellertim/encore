//! Sessions (a party, a get-together): rounds finished while one runs join it on their own (SingSession::finish);
//! a name given on Results counts here.

use crate::error::AppError;
use crate::state::AppState;

/// A name given to a singer on Results: the round then counts for them, for the song's best score and in its session.
/// Returns whether the round belongs to a session.
pub fn round_name_singer(
    state: &AppState,
    round_id: String,
    mic_number: u32,
    name: String,
) -> Result<bool, AppError> {
    state
        .store
        .round_name_singer(&round_id, mic_number, &name)
        .map_err(|e| AppError::internal(e.to_string()))
}
