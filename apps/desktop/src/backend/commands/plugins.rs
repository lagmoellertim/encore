use crate::backend::events::{AppEvent, AppHandle};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::error::AppError;
use crate::state::AppState;
use encore_plugins::{OptionSpec, OptionsError, PluginInfo};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InspectZipResult {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub homepage: Option<String>,
    pub icon: Option<String>,
    pub options: Vec<OptionSpec>,
}

pub async fn plugins_rescan(app: AppHandle, state: &AppState) -> Result<Vec<PluginInfo>, AppError> {
    state
        .plugin_host
        .rescan()
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;

    app.emit(AppEvent::PluginsChanged);

    Ok(state.plugin_host.list())
}
pub fn plugins_inspect_zip(path: String, state: &AppState) -> Result<InspectZipResult, AppError> {
    let p = std::path::Path::new(&path);
    let info = state
        .plugin_host
        .inspect_zip(p)
        .map_err(|e| AppError::invalid_argument(e.to_string()))?;

    Ok(InspectZipResult {
        id: info.manifest.plugin.id,
        name: info.manifest.plugin.name,
        version: info.manifest.plugin.version.to_string(),
        description: info.manifest.plugin.description,
        homepage: info.manifest.plugin.homepage,
        icon: info.icon_path.map(|p| p.to_string_lossy().into_owned()),
        options: info.manifest.options,
    })
}
pub async fn plugins_install(
    app: AppHandle,
    path: String,
    state: &AppState,
) -> Result<PluginInfo, AppError> {
    let p = std::path::Path::new(&path);
    let info = state
        .plugin_host
        .install_zip(p)
        .await
        .map_err(|e| AppError::invalid_argument(e.to_string()))?;

    app.emit(AppEvent::PluginsChanged);

    Ok(info)
}
pub async fn plugins_remove(app: AppHandle, id: String, state: &AppState) -> Result<(), AppError> {
    state
        .plugin_host
        .remove(&id)
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;

    app.emit(AppEvent::PluginsChanged);

    Ok(())
}
pub async fn plugins_set_enabled(
    app: AppHandle,
    id: String,
    on: bool,
    state: &AppState,
) -> Result<PluginInfo, AppError> {
    let info = state
        .plugin_host
        .set_enabled(&id, on)
        .await
        .map_err(|e| AppError::invalid_argument(e.to_string()))?;

    app.emit(AppEvent::PluginsChanged);
    // Turning a song source on or off changes the ready sources, whether or not its process starts now.
    crate::commands::store::emit_store_sources_changed(&app, state);

    Ok(info)
}
pub fn plugins_options_get(
    id: String,
    state: &AppState,
) -> Result<HashMap<String, serde_json::Value>, AppError> {
    state
        .plugin_host
        .options(&id)
        .map_err(|e| AppError::internal(e.to_string()))
}
pub async fn plugins_options_set(
    id: String,
    values: HashMap<String, serde_json::Value>,
    state: &AppState,
) -> Result<Option<OptionsError>, AppError> {
    match state.plugin_host.set_options(&id, &values).await {
        Ok(()) => Ok(None),
        Err(e) => Ok(Some(e)),
    }
}
