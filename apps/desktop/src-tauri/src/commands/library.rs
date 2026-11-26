use crate::error::AppError;
use crate::library::scan::{collect_scanned_files, parse_song_file_for_rescan};
use crate::paths::get_default_user_library_dir;
use crate::state::AppState;
use encore_core::Song;
use encore_store::{
    execute_rescan, LibraryPositionArgs, LibraryQueryArgs, LibraryQueryResult, LibrarySection,
    LibrarySectionArgs, RescanResult, ShelfInfo, SongDetail, SongSummary,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::State;
use tauri_specta::Event;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "library_scan_progress")]
pub struct LibraryScanProgressEvent {
    pub found: u32,
    pub total: Option<u32>,
    pub done: bool,
}

pub fn load_saved_library_paths(store: &encore_store::Store) -> Vec<PathBuf> {
    #[cfg(debug_assertions)]
    if let Ok(dir) = std::env::var("ENCORE_LIBRARY_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            let now = chrono::Utc::now().timestamp();
            let _ = store.add_library_folder(&p.to_string_lossy(), now);
            return vec![p];
        }
    }

    if let Ok(folders) = store.get_library_folders() {
        if !folders.is_empty() {
            return folders.into_iter().map(|f| PathBuf::from(f.path)).collect();
        }
    }

    let default_dir = get_default_user_library_dir();
    let now = chrono::Utc::now().timestamp();
    let _ = store.add_library_folder(&default_dir.to_string_lossy(), now);
    vec![default_dir]
}

pub fn execute_library_scan(
    app: &tauri::AppHandle,
    state: &AppState,
    single_dir: Option<String>,
) -> Result<RescanResult, AppError> {
    let paths: Vec<PathBuf> = if let Some(dir) = single_dir {
        vec![PathBuf::from(dir)]
    } else {
        state.library_paths.lock()?.clone()
    };

    let mut scanned_files = Vec::new();
    for p in &paths {
        if p.exists() {
            scanned_files.extend(collect_scanned_files(p));
        }
    }

    let total = scanned_files.len() as u32;
    let _ = (LibraryScanProgressEvent {
        found: 0,
        total: Some(total),
        done: false,
    })
    .emit(app);

    let now = chrono::Utc::now().timestamp();
    let rescan_res = execute_rescan(
        &state.store,
        &scanned_files,
        now,
        parse_song_file_for_rescan,
    )
    .map_err(|e| AppError::internal(e.to_string()))?;

    let found = (rescan_res.unchanged + rescan_res.edited_in_place + rescan_res.new_songs) as u32;
    let _ = (LibraryScanProgressEvent {
        found,
        total: Some(total),
        done: true,
    })
    .emit(app);

    Ok(rescan_res)
}

pub async fn run_background_scan(app: tauri::AppHandle) {
    use tauri::Manager;
    let state = app.state::<AppState>();
    tracing::info!("Starting background library scan...");
    match execute_library_scan(&app, &state, None) {
        Ok(res) => {
            tracing::info!(
                "Background library scan completed: {} songs scanned ({} new, {} unchanged)",
                res.new_songs + res.unchanged + res.edited_in_place,
                res.new_songs,
                res.unchanged
            );
        }
        Err(err) => {
            tracing::error!("Background library scan failed: {}", err);
        }
    }
}

#[tauri::command]
#[specta::specta]
pub fn library_query(
    state: State<'_, AppState>,
    args: LibraryQueryArgs,
) -> Result<LibraryQueryResult, AppError> {
    state
        .store
        .library_query(&args)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn library_shelves(state: State<'_, AppState>) -> Result<Vec<ShelfInfo>, AppError> {
    state
        .store
        .library_shelves()
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn library_letters(
    state: State<'_, AppState>,
    shelf: String,
    sort: String,
) -> Result<Vec<String>, AppError> {
    state
        .store
        .library_letters(&shelf, &sort)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn library_sections(
    state: State<'_, AppState>,
    args: LibrarySectionArgs,
) -> Result<Vec<LibrarySection>, AppError> {
    state
        .store
        .library_sections(&args)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn library_song_position(
    state: State<'_, AppState>,
    args: LibraryPositionArgs,
) -> Result<Option<u32>, AppError> {
    state
        .store
        .library_song_position(&args)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn library_random_song(
    state: State<'_, AppState>,
    shelf: String,
    current_song_id: Option<String>,
) -> Result<Option<String>, AppError> {
    state
        .store
        .library_random_song(&shelf, current_song_id.as_deref())
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn library_song(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<SongDetail>, AppError> {
    state
        .store
        .library_song(&id)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn favorite_set(state: State<'_, AppState>, song_id: String, on: bool) -> Result<(), AppError> {
    state
        .store
        .favorite_set(&song_id, on)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn open_folder_dialog(app: tauri::AppHandle) -> Result<Option<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    // Sync commands run on the main thread; on macOS the native panel needs
    // that thread, so a blocking pick deadlocks. Use the callback API instead.
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |p| {
        let _ = tx.send(p);
    });
    let folder = rx.await.map_err(|e| AppError::internal(e.to_string()))?;
    Ok(folder.map(|p| p.to_string()))
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct LibraryFolderInfo {
    pub path: String,
    pub song_count: u32,
    pub is_default: bool,
}

#[tauri::command]
#[specta::specta]
pub fn get_library_folders(state: State<'_, AppState>) -> Result<Vec<LibraryFolderInfo>, AppError> {
    let folders = state
        .store
        .get_library_folders()
        .map_err(|e| AppError::internal(e.to_string()))?;

    let default_dir = get_default_user_library_dir();
    let default_str = default_dir.to_string_lossy().to_string();
    let default_norm = default_str.trim_end_matches(['/', '\\']);
    let default_canon = std::fs::canonicalize(&default_dir).ok();

    let mut result = Vec::new();
    for f in folders {
        let f_norm = f.path.trim_end_matches(['/', '\\']);
        let is_default = f_norm == default_norm
            || (default_canon.is_some() && std::fs::canonicalize(&f.path).ok() == default_canon);

        let song_count = state
            .store
            .count_songs_in_folder(&f.path)
            .map_err(|e| AppError::internal(e.to_string()))?;

        result.push(LibraryFolderInfo {
            path: f.path,
            song_count,
            is_default,
        });
    }
    Ok(result)
}

#[tauri::command]
#[specta::specta]
pub fn add_library_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<Vec<SongSummary>, AppError> {
    use tauri::Manager;
    let path = PathBuf::from(&folder_path);
    if !path.exists() {
        return Err(AppError::not_found(format!(
            "Directory '{}' does not exist",
            folder_path
        )));
    }

    let existing_folders = state
        .store
        .get_library_folders()
        .map_err(|e| AppError::internal(e.to_string()))?;

    let norm_path = folder_path.trim_end_matches(['/', '\\']);
    let canon_path = std::fs::canonicalize(&path).ok();
    let is_duplicate = existing_folders.iter().any(|f| {
        let f_norm = f.path.trim_end_matches(['/', '\\']);
        f_norm == norm_path
            || (canon_path.is_some() && std::fs::canonicalize(&f.path).ok() == canon_path)
    });

    if is_duplicate {
        return Err(AppError::invalid_argument(format!(
            "Folder '{}' is already in your library",
            folder_path
        )));
    }

    let now = chrono::Utc::now().timestamp();
    state
        .store
        .add_library_folder(&folder_path, now)
        .map_err(|e| AppError::internal(e.to_string()))?;

    let _ = app.asset_protocol_scope().allow_directory(&path, true);

    {
        let mut paths = state.library_paths.lock()?;
        if !paths.contains(&path) {
            paths.push(path);
        }
    }

    scan_library(app, state, None)
}

#[tauri::command]
#[specta::specta]
pub fn remove_library_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<Vec<SongSummary>, AppError> {
    use tauri::Manager;
    let path = PathBuf::from(&folder_path);
    state
        .store
        .remove_library_folder(&folder_path)
        .map_err(|e| AppError::internal(e.to_string()))?;

    let _ = app.asset_protocol_scope().forbid_directory(&path, true);

    {
        let mut paths = state.library_paths.lock()?;
        paths.retain(|p| p != &path);
    }

    scan_library(app, state, None)
}

#[tauri::command]
#[specta::specta]
pub fn scan_library(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    library_dir: Option<String>,
) -> Result<Vec<SongSummary>, AppError> {
    let _ = execute_library_scan(&app, &state, library_dir)?;
    let query_res = state
        .store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: None,
            offset: 0,
            limit: 10000,
        })
        .map_err(|e| AppError::internal(e.to_string()))?;
    Ok(query_res.songs)
}

// `async` so reading the file runs off the main thread: the Library calls it on every focus.
#[tauri::command(async)]
#[specta::specta]
pub fn load_song_file(file_path: String) -> Result<Song, AppError> {
    let (song, _) =
        encore_core::ultrastar::import(&file_path).map_err(|e| AppError::parse(e.to_string()))?;
    Ok(song)
}

/// The song's difficulty, 1–5, rated from its notes (0 when it has none). See `encore_core::song_difficulty`.
// `async` so reading the file runs off the main thread: the Library calls it on every focus.
#[tauri::command(async)]
#[specta::specta]
pub fn song_difficulty(file_path: String) -> Result<u8, AppError> {
    let (song, _) =
        encore_core::ultrastar::import(&file_path).map_err(|e| AppError::parse(e.to_string()))?;
    Ok(encore_core::song_difficulty(&song))
}

#[tauri::command]
#[specta::specta]
pub fn parse_ultrastar_raw(content: String) -> Result<Song, AppError> {
    let (song, _) = encore_core::ultrastar::parse_from_str(&content)
        .map_err(|e| AppError::parse(e.to_string()))?;
    Ok(song)
}
