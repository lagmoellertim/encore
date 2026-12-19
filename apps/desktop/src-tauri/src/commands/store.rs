use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::error::AppError;
use crate::state::AppState;
use encore_plugins::{
    DownloadJob, SourceInfo, StoreCover, StoreSearchResult, StoreShelfData, StoreSong,
};

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "store_sources_changed")]
pub struct StoreSourcesChangedEvent {
    pub sources: Vec<SourceInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "store_covers")]
pub struct StoreCoversEvent {
    pub covers: Vec<StoreCover>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "downloads_changed")]
pub struct DownloadsChangedEvent {
    pub jobs: Vec<DownloadJob>,
}

#[derive(
    Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type, tauri_specta::Event,
)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "song_added")]
pub struct SongAddedEvent {
    pub song_id: String,
    pub title: String,
    pub job_id: String,
    pub pending_id: String,
}

pub fn emit_store_sources_changed(app: &AppHandle, state: &AppState) {
    let sources = state.source_manager.ready_sources();
    let _ = (StoreSourcesChangedEvent { sources }).emit(app);
}

pub fn emit_downloads_changed(app: &AppHandle, jobs: Vec<DownloadJob>) {
    let _ = (DownloadsChangedEvent { jobs }).emit(app);
}

pub async fn ensure_sources_started(app: &AppHandle, state: &AppState) {
    let sources: Vec<String> = state
        .plugin_host
        .list()
        .into_iter()
        .filter(|p| {
            p.source.is_some()
                && matches!(
                    p.state,
                    encore_plugins::PluginStatus::Ready | encore_plugins::PluginStatus::Running
                )
        })
        .map(|p| p.id)
        .collect();

    // Side by side, each announced once it's up: a first start can take minutes (a Python plugin compiling its
    // packages), and the other sources shouldn't wait for it.
    let mut starts = tokio::task::JoinSet::new();
    for id in sources {
        let host = std::sync::Arc::clone(&state.plugin_host);
        starts.spawn(async move { host.ensure_started(&id).await });
    }
    while starts.join_next().await.is_some() {
        emit_store_sources_changed(app, state);
    }

    emit_store_sources_changed(app, state);
}

#[tauri::command]
#[specta::specta]
pub fn store_sources(state: State<'_, AppState>) -> Result<Vec<SourceInfo>, AppError> {
    Ok(state.source_manager.ready_sources())
}

#[tauri::command]
#[specta::specta]
pub async fn store_shelf(
    app: AppHandle,
    state: State<'_, AppState>,
    sort: String,
    cursor: Option<String>,
) -> Result<StoreShelfData, AppError> {
    let app_handle = app.clone();
    let cb = move |covers: Vec<StoreCover>| {
        let formatted = covers
            .into_iter()
            .map(|mut c| {
                c.cover = crate::commands::plugins::path_to_asset_url(&c.cover);
                c
            })
            .collect();
        let _ = (StoreCoversEvent { covers: formatted }).emit(&app_handle);
    };

    let shelf_data = state
        .source_manager
        .shelf(&sort, cursor.as_deref(), Some(cb))
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;

    state.cache_store_songs(&shelf_data.songs);

    Ok(shelf_data)
}

#[tauri::command]
#[specta::specta]
pub async fn store_search(
    app: AppHandle,
    state: State<'_, AppState>,
    query: String,
    cursor: Option<String>,
    exclude_in_library: Option<bool>,
) -> Result<StoreSearchResult, AppError> {
    let app_handle = app.clone();
    let cb = move |covers: Vec<StoreCover>| {
        let formatted = covers
            .into_iter()
            .map(|mut c| {
                c.cover = crate::commands::plugins::path_to_asset_url(&c.cover);
                c
            })
            .collect();
        let _ = (StoreCoversEvent { covers: formatted }).emit(&app_handle);
    };

    let search_res = state
        .source_manager
        .search_excluding(
            Some(&query),
            cursor.as_deref(),
            Some(30),
            exclude_in_library.unwrap_or(false),
            Some(cb),
        )
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;

    state.cache_store_songs(&search_res.songs);

    Ok(search_res)
}

#[tauri::command(async)]
#[specta::specta]
pub async fn store_preview_play(
    state: State<'_, AppState>,
    source_id: String,
    result_id: String,
) -> Result<(), AppError> {
    if state.sing_session.lock().is_some() {
        return Err(AppError::internal("Cannot preview while singing"));
    }

    let generation = state.audio_engine.reserve_preview();
    let sample_url = state
        .source_manager
        .get_sample_url(&source_id, &result_id)
        .or_else(|| {
            // hasPreview describes the whole group, not just its top-ranked version.
            state
                .find_cached_song(&source_id, &result_id)?
                .versions
                .iter()
                .find_map(|v| {
                    state
                        .source_manager
                        .get_sample_url(&source_id, &v.result_id)
                })
        })
        .or_else(|| {
            #[cfg(debug_assertions)]
            if source_id == "fake-source" {
                let plugin_dir = crate::paths::plugins_root().join("fake-source");
                let p = plugin_dir.join("sample.wav");
                if p.is_file() {
                    return Some(format!("file://{}", p.to_string_lossy()));
                }
            }
            None
        });

    if let Some(url) = sample_url {
        if let Some(cached_file) = state.source_manager.covers().fetch_sample(&url).await {
            let path = cached_file.to_string_lossy().to_string();
            // Samples play at the level of the songs: measured on their first play.
            let loudness = std::sync::Arc::clone(&state.loudness);
            let clip = path.clone();
            let gain = tokio::task::spawn_blocking(move || loudness.gain_for_clip(&clip))
                .await
                .unwrap_or(encore_audio::loudness::UNMEASURED_SONG_GAIN);
            if state.sing_session.lock().is_some() {
                return Err(AppError::internal("Cannot preview while singing"));
            }
            return state
                .audio_engine
                .play_reserved_preview_with_gain(generation, path, None, None, None, None, gain)
                .map_err(|e| AppError::internal(e.to_string()));
        }
    }

    Err(AppError::internal("Preview unavailable"))
}

#[tauri::command]
#[specta::specta]
pub async fn downloads_start(
    state: State<'_, AppState>,
    source_id: String,
    result_id: String,
) -> Result<String, AppError> {
    let song = state
        .find_cached_song(&source_id, &result_id)
        .unwrap_or_else(|| {
            let source_name = state
                .plugin_host
                .list()
                .into_iter()
                .find(|p| p.id == source_id)
                .map(|p| p.name)
                .unwrap_or_else(|| source_id.clone());

            StoreSong {
                key: format!("{}:{}", source_id, result_id),
                source_id: source_id.clone(),
                source_name,
                title: result_id.clone(),
                artist: String::new(),
                cover: None,
                color: "#3a3430".to_string(),
                genre: None,
                year: None,
                edition: None,
                golden_notes: None,
                languages: None,
                creator: None,
                rating: None,
                views: None,
                duet: None,
                duration_ms: None,
                has_video: None,
                has_preview: false,
                versions: vec![encore_plugins::StoreVersion {
                    result_id: result_id.clone(),
                    creator: None,
                    edition: None,
                    golden_notes: None,
                    rating: None,
                    views: None,
                }],
                in_library: None,
                added_at: None,
            }
        });

    let job_id = state.download_manager.start(song, Some(result_id));
    Ok(job_id)
}

#[tauri::command]
#[specta::specta]
pub async fn downloads_cancel(state: State<'_, AppState>, id: String) -> Result<bool, AppError> {
    Ok(state.download_manager.cancel(&id).await)
}

#[tauri::command]
#[specta::specta]
pub async fn downloads_retry(state: State<'_, AppState>, id: String) -> Result<bool, AppError> {
    Ok(state.download_manager.retry(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn downloads_remove(state: State<'_, AppState>, id: String) -> Result<bool, AppError> {
    Ok(state.download_manager.remove(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn downloads_clear_finished(state: State<'_, AppState>) -> Result<(), AppError> {
    state.download_manager.clear_finished();
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn downloads_list(state: State<'_, AppState>) -> Result<Vec<DownloadJob>, AppError> {
    Ok(state.download_manager.list())
}
