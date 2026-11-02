use crate::error::AppError;
use crate::library::scan::{scan_folder_recursive, SongSummary};
use crate::paths::{get_config_file_path, get_default_user_library_dir};
use crate::state::AppState;
use karaoke_core::{decode_song_bytes, parse_ultrastar_txt, Song};
use std::path::PathBuf;
use tauri::State;

pub fn load_saved_library_paths() -> Vec<PathBuf> {
    #[cfg(debug_assertions)]
    if let Ok(dir) = std::env::var("AURA_LIBRARY_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return vec![PathBuf::from(trimmed)];
        }
    }

    let config_file = get_config_file_path();
    if config_file.exists() {
        if let Ok(content) = std::fs::read_to_string(&config_file) {
            if let Ok(paths) = serde_json::from_str::<Vec<String>>(&content) {
                let valid: Vec<PathBuf> = paths
                    .into_iter()
                    .filter(|s| !s.trim().is_empty())
                    .map(PathBuf::from)
                    .collect();
                if !valid.is_empty() {
                    return valid;
                }
            }
        }
    }
    vec![get_default_user_library_dir()]
}

pub fn save_library_paths(paths: &[PathBuf]) {
    #[cfg(debug_assertions)]
    if std::env::var("AURA_LIBRARY_DIR").is_ok() {
        return;
    }

    let strings: Vec<String> = paths.iter().map(|p| p.to_string_lossy().to_string()).collect();
    if let Ok(json) = serde_json::to_string_pretty(&strings) {
        let _ = std::fs::write(get_config_file_path(), json);
    }
}

#[tauri::command]
#[specta::specta]
pub fn open_folder_dialog(app: tauri::AppHandle) -> Result<Option<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    let folder = app.dialog().file().blocking_pick_folder();
    Ok(folder.map(|p| p.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn get_library_folders(state: State<'_, AppState>) -> Result<Vec<String>, AppError> {
    let paths = state.library_paths.lock()?;
    Ok(paths.iter().map(|p| p.to_string_lossy().to_string()).collect())
}

#[tauri::command]
#[specta::specta]
pub fn add_library_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<Vec<SongSummary>, AppError> {
    let mut paths = state.library_paths.lock()?;
    let path_buf = PathBuf::from(&folder_path);

    if !path_buf.exists() {
        return Err(AppError::not_found(format!("Directory '{}' does not exist", folder_path)));
    }

    if !paths.contains(&path_buf) {
        paths.push(path_buf);
        save_library_paths(&paths);
    }

    let mut results = Vec::new();
    for p in paths.iter() {
        scan_folder_recursive(p, &mut results);
    }
    Ok(results)
}

#[tauri::command]
#[specta::specta]
pub fn remove_library_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<Vec<SongSummary>, AppError> {
    let mut paths = state.library_paths.lock()?;
    paths.retain(|p| p.to_string_lossy() != folder_path);
    save_library_paths(&paths);

    let mut results = Vec::new();
    for p in paths.iter() {
        scan_folder_recursive(p, &mut results);
    }
    Ok(results)
}

#[tauri::command]
#[specta::specta]
pub fn scan_library(
    state: State<'_, AppState>,
    library_dir: Option<String>,
) -> Result<Vec<SongSummary>, AppError> {
    let mut results = Vec::new();

    if let Some(p) = library_dir {
        let dir = PathBuf::from(p);
        scan_folder_recursive(&dir, &mut results);
        return Ok(results);
    }

    let paths = state.library_paths.lock()?;
    for dir in paths.iter() {
        if !dir.exists() {
            let _ = std::fs::create_dir_all(dir);
        }
        scan_folder_recursive(dir, &mut results);
    }

    Ok(results)
}

#[tauri::command]
#[specta::specta]
pub fn get_media_base64(file_path: String) -> Result<String, AppError> {
    let path = PathBuf::from(&file_path);
    if !path.exists() {
        return Err(AppError::not_found(format!("File '{}' not found", file_path)));
    }

    let bytes = std::fs::read(&path)
        .map_err(|e| AppError::io(format!("Failed to read file {}: {}", file_path, e)))?;

    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mime = match ext.as_str() {
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" | "aac" => "audio/mp4",
        "flac" => "audio/flac",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    };

    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    let b64 = STANDARD.encode(&bytes);

    Ok(format!("data:{};base64,{}", mime, b64))
}

#[tauri::command]
#[specta::specta]
pub fn load_song_file(file_path: String) -> Result<Song, AppError> {
    let bytes = std::fs::read(&file_path)
        .map_err(|e| AppError::io(format!("Failed to read song file {}: {}", file_path, e)))?;
    let content = decode_song_bytes(&bytes);
    parse_ultrastar_txt(&content).map_err(|e| AppError::parse(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn parse_ultrastar_raw(content: String) -> Result<Song, AppError> {
    parse_ultrastar_txt(&content).map_err(|e| AppError::parse(e.to_string()))
}
