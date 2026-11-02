use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static APP_DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// The one app data folder every subsystem uses (UI sound overrides, debug captures,
/// library folders). Same location as Tauri's `app_data_dir()`: `<data dir>/<identifier>`.
/// Debug builds: `AURA_DATA_DIR` overrides it.
pub fn resolve_app_data_dir(identifier: &str) -> PathBuf {
    #[cfg(debug_assertions)]
    if let Ok(custom) = std::env::var("AURA_DATA_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::data_dir()
        .map(|d| d.join(identifier))
        .unwrap_or_else(|| PathBuf::from(identifier))
}

pub fn init_app_data_dir(identifier: &str) -> &'static Path {
    APP_DATA_DIR.get_or_init(|| resolve_app_data_dir(identifier))
}

pub fn app_data_dir() -> &'static Path {
    APP_DATA_DIR.get_or_init(|| resolve_app_data_dir("com.aurakaraoke.app"))
}

pub fn get_default_user_library_dir() -> PathBuf {
    if let Some(audio) = dirs::audio_dir() {
        audio.join("AuraKaraoke")
    } else if let Some(doc) = dirs::document_dir() {
        doc.join("AuraKaraoke").join("songs")
    } else if let Some(home) = dirs::home_dir() {
        home.join("AuraKaraoke").join("songs")
    } else {
        PathBuf::from("AuraKaraoke_Songs")
    }
}

pub fn get_config_file_path() -> PathBuf {
    let app_dir = app_data_dir();
    let _ = std::fs::create_dir_all(app_dir);
    app_dir.join("library_folders.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_app_data_dir() {
        let dir = resolve_app_data_dir("com.test.app");
        assert!(dir.to_string_lossy().contains("com.test.app"));
    }

    #[test]
    fn test_get_default_user_library_dir() {
        let lib_dir = get_default_user_library_dir();
        assert!(lib_dir.to_string_lossy().contains("AuraKaraoke"));
    }
}
