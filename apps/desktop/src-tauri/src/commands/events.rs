//! Events (a party, a get-together): start one, see it while it runs, end it, look back on it. Rounds finished
//! while one runs join it on their own (SingSession::finish).

use crate::error::AppError;
use crate::state::AppState;
use encore_store::{EventDetail, EventRecord};
use tauri::State;

fn internal(e: encore_store::StoreError) -> AppError {
    AppError::internal(e.to_string())
}

/// Starts an event; refused while another runs or without a name.
#[tauri::command]
#[specta::specta]
pub fn event_start(state: State<'_, AppState>, name: String) -> Result<EventRecord, AppError> {
    state
        .store
        .event_start(&name)
        .map_err(|e| AppError::invalid_argument(e.to_string()))
}

/// The event running now, if any.
#[tauri::command]
#[specta::specta]
pub fn event_active(state: State<'_, AppState>) -> Result<Option<EventRecord>, AppError> {
    state.store.event_active().map_err(internal)
}

/// Every event, the newest first.
#[tauri::command]
#[specta::specta]
pub fn event_list(state: State<'_, AppState>) -> Result<Vec<EventRecord>, AppError> {
    state.store.event_list().map_err(internal)
}

/// An event with all its rounds and scores.
#[tauri::command]
#[specta::specta]
pub fn event_detail(state: State<'_, AppState>, id: String) -> Result<EventDetail, AppError> {
    state
        .store
        .event_detail(&id)
        .map_err(internal)?
        .ok_or_else(|| AppError::not_found(format!("Event '{}' not found", id)))
}

#[tauri::command]
#[specta::specta]
pub fn event_end(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.store.event_end(&id).map_err(internal)
}

#[tauri::command]
#[specta::specta]
pub fn event_rename(state: State<'_, AppState>, id: String, name: String) -> Result<(), AppError> {
    state
        .store
        .event_rename(&id, &name)
        .map_err(|e| AppError::invalid_argument(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn event_delete(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.store.event_delete(&id).map_err(internal)
}

/// A name given to a singer on Results: the round then counts for them in its event. Returns whether the round
/// belongs to an event.
#[tauri::command]
#[specta::specta]
pub fn event_name_singer(
    state: State<'_, AppState>,
    round_id: String,
    mic_number: u32,
    name: String,
) -> Result<bool, AppError> {
    state
        .store
        .event_name_singer(&round_id, mic_number, &name)
        .map_err(internal)
}
