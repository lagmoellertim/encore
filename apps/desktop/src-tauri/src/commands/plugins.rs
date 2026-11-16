use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::error::AppError;
use crate::state::AppState;
use encore_plugins::{OptionSpec, OptionsError, PluginInfo};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct InspectZipResult {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub homepage: Option<String>,
    pub icon: Option<String>,
    pub options: Vec<OptionSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "plugins_changed")]
pub struct PluginsChangedEvent {
    pub plugins: Vec<PluginInfo>,
}

pub fn path_to_asset_url(path_str: &str) -> String {
    if path_str.starts_with("asset://")
        || path_str.starts_with("http://")
        || path_str.starts_with("https://")
    {
        return path_str.to_string();
    }

    let clean = path_str.strip_prefix("file://").unwrap_or(path_str);
    let mut out = String::with_capacity(clean.len() * 3);
    for b in clean.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b'~' {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }

    #[cfg(windows)]
    {
        format!("http://asset.localhost/{out}")
    }
    #[cfg(not(windows))]
    {
        format!("asset://localhost/{out}")
    }
}

pub fn format_plugin_icon(info: &mut PluginInfo) {
    if let Some(ref path) = info.icon {
        info.icon = Some(path_to_asset_url(path));
    }
}

pub fn emit_plugins_changed(app: &AppHandle, state: &AppState) {
    let mut list = state.plugin_host.list();
    for item in &mut list {
        format_plugin_icon(item);
    }
    let _ = (PluginsChangedEvent { plugins: list }).emit(app);
}

#[tauri::command]
#[specta::specta]
pub fn plugins_list(state: State<'_, AppState>) -> Result<Vec<PluginInfo>, AppError> {
    let mut list = state.plugin_host.list();
    for item in &mut list {
        format_plugin_icon(item);
    }
    Ok(list)
}

#[tauri::command]
#[specta::specta]
pub async fn plugins_rescan(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<PluginInfo>, AppError> {
    state
        .plugin_host
        .rescan()
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;

    let mut list = state.plugin_host.list();
    for item in &mut list {
        format_plugin_icon(item);
    }

    emit_plugins_changed(&app, &state);

    Ok(list)
}

#[tauri::command]
#[specta::specta]
pub fn plugins_inspect_zip(
    path: String,
    state: State<'_, AppState>,
) -> Result<InspectZipResult, AppError> {
    let p = std::path::Path::new(&path);
    let info = state
        .plugin_host
        .inspect_zip(p)
        .map_err(|e| AppError::invalid_argument(e.to_string()))?;

    let icon_url = info
        .icon_path
        .map(|ip| path_to_asset_url(&ip.to_string_lossy()));

    Ok(InspectZipResult {
        id: info.manifest.plugin.id,
        name: info.manifest.plugin.name,
        version: info.manifest.plugin.version.to_string(),
        description: info.manifest.plugin.description,
        homepage: info.manifest.plugin.homepage,
        icon: icon_url,
        options: info.manifest.options,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn plugins_install(
    app: AppHandle,
    path: String,
    state: State<'_, AppState>,
) -> Result<PluginInfo, AppError> {
    let p = std::path::Path::new(&path);
    let mut info = state
        .plugin_host
        .install_zip(p)
        .await
        .map_err(|e| AppError::invalid_argument(e.to_string()))?;

    format_plugin_icon(&mut info);
    emit_plugins_changed(&app, &state);

    Ok(info)
}

#[tauri::command]
#[specta::specta]
pub async fn plugins_remove(
    app: AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state
        .plugin_host
        .remove(&id)
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;

    emit_plugins_changed(&app, &state);

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn plugins_set_enabled(
    app: AppHandle,
    id: String,
    on: bool,
    state: State<'_, AppState>,
) -> Result<PluginInfo, AppError> {
    let mut info = state
        .plugin_host
        .set_enabled(&id, on)
        .await
        .map_err(|e| AppError::invalid_argument(e.to_string()))?;

    format_plugin_icon(&mut info);
    emit_plugins_changed(&app, &state);
    // Turning a song source on or off changes the ready sources, whether or not its process starts now.
    crate::commands::store::emit_store_sources_changed(&app, &state);

    Ok(info)
}

#[tauri::command]
#[specta::specta]
pub fn plugins_options_get(
    id: String,
    state: State<'_, AppState>,
) -> Result<HashMap<String, serde_json::Value>, AppError> {
    state
        .plugin_host
        .options(&id)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn plugins_options_set(
    id: String,
    values: HashMap<String, serde_json::Value>,
    state: State<'_, AppState>,
) -> Result<Option<OptionsError>, AppError> {
    match state.plugin_host.set_options(&id, &values).await {
        Ok(()) => Ok(None),
        Err(e) => Ok(Some(e)),
    }
}

#[tauri::command]
#[specta::specta]
pub fn plugins_open_folder(_app: AppHandle) -> Result<(), AppError> {
    let folder = crate::paths::plugins_root();
    if !folder.exists() {
        let _ = std::fs::create_dir_all(folder);
    }
    tauri_plugin_opener::open_path(folder, None::<&str>)
        .map_err(|e| AppError::internal(e.to_string()))?;
    Ok(())
}

/// Install plugin: the system file dialog, filtered to zips (doc-32). None when cancelled.
#[tauri::command]
#[specta::specta]
pub async fn plugins_pick_zip(app: AppHandle) -> Result<Option<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    // As open_folder_dialog: the callback API, so the native panel can use the main thread on macOS.
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Plugin", &["zip"])
        .pick_file(move |p| {
            let _ = tx.send(p);
        });
    let picked = rx.await.map_err(|e| AppError::internal(e.to_string()))?;
    Ok(picked.map(|p| p.to_string()))
}
