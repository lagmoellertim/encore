//! Settings › About: What's new, Licences and Credits (`crate::about`).

use crate::about::{self, AboutInfo, AboutState, Credits, Licences};
use tauri::{AppHandle, Manager, State};

/// The version, the version Encore was just updated from (if it was), and the notes of every release.
#[tauri::command]
#[specta::specta]
pub fn about_info(app: AppHandle, state: State<'_, AboutState>) -> AboutInfo {
    about::about_info(
        &app.package_info().version.to_string(),
        state.updated_from.clone(),
    )
}

/// Every component Encore is built from, by licence, with the licence texts.
#[tauri::command]
#[specta::specta]
pub fn about_licences(app: AppHandle) -> Licences {
    about::licences(app.path().resource_dir().ok().as_deref())
}

#[tauri::command]
#[specta::specta]
pub fn about_credits() -> Credits {
    about::credits()
}
