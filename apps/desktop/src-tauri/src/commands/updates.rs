//! Settings › About: app updates (`crate::updates`).

use crate::error::AppError;
use crate::updates::{UpdateService, UpdateStatus};
use std::sync::Arc;
use tauri::{AppHandle, State};

#[tauri::command]
#[specta::specta]
pub fn updates_status(updates: State<'_, Arc<UpdateService>>) -> UpdateStatus {
    updates.status()
}

/// Asks GitHub for the latest release now. Refused for development copies.
#[tauri::command]
#[specta::specta]
pub async fn updates_check(
    app: AppHandle,
    updates: State<'_, Arc<UpdateService>>,
) -> Result<UpdateStatus, AppError> {
    let svc = Arc::clone(&updates);
    svc.check(&app).await.map_err(AppError::invalid_argument)
}

/// Downloads and installs the update the last check found: itself, or through Flatpak or Homebrew.
#[tauri::command]
#[specta::specta]
pub async fn updates_install(
    app: AppHandle,
    updates: State<'_, Arc<UpdateService>>,
) -> Result<UpdateStatus, AppError> {
    let svc = Arc::clone(&updates);
    svc.install(&app).await.map_err(AppError::invalid_argument)
}

/// Restarts into the installed update (a Flatpak copy started by Steam only quits).
#[tauri::command]
#[specta::specta]
pub async fn updates_restart(
    app: AppHandle,
    updates: State<'_, Arc<UpdateService>>,
) -> Result<(), AppError> {
    let svc = Arc::clone(&updates);
    svc.restart(&app).await.map_err(AppError::internal)
}

/// Opens the release page of the version found (or the latest release) in the browser.
#[tauri::command]
#[specta::specta]
pub fn updates_open_release_page(
    app: AppHandle,
    updates: State<'_, Arc<UpdateService>>,
) -> Result<(), AppError> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(updates.release_page_url(), None::<&str>)
        .map_err(|e| AppError::internal(e.to_string()))
}
