use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static APP_DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
static APP_CACHE_DIR: OnceLock<PathBuf> = OnceLock::new();
static PLUGINS_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// The one app data folder every subsystem uses (UI sound overrides, debug captures,
/// library folders). Same location as Tauri's `app_data_dir()`: `<data dir>/<identifier>`.
/// Debug builds: `AURA_DATA_DIR` overrides it, and a run with `AURA_LIBRARY_DIR` alone gets a
/// throwaway folder, so test songs never reach the real library database.
pub fn resolve_app_data_dir(identifier: &str) -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(dir) = debug_data_dir_override(
        std::env::var("AURA_DATA_DIR").ok(),
        std::env::var("AURA_LIBRARY_DIR").ok(),
    ) {
        return dir;
    }
    dirs::data_dir()
        .map(|d| d.join(identifier))
        .unwrap_or_else(|| PathBuf::from(identifier))
}

#[cfg(debug_assertions)]
fn debug_data_dir_override(data_dir: Option<String>, library_dir: Option<String>) -> Option<PathBuf> {
    let set = |value: Option<String>| value.filter(|v| !v.trim().is_empty());
    if let Some(custom) = set(data_dir) {
        return Some(PathBuf::from(custom.trim()));
    }
    set(library_dir).map(|_| std::env::temp_dir().join(format!("aura-karaoke-{}", std::process::id())))
}

pub fn init_app_data_dir(identifier: &str) -> &'static Path {
    APP_DATA_DIR.get_or_init(|| resolve_app_data_dir(identifier))
}

pub fn app_data_dir() -> &'static Path {
    APP_DATA_DIR.get_or_init(|| resolve_app_data_dir("com.aurakaraoke.app"))
}

/// The cache folder for the app (`dirs::cache_dir()` plus identifier; on Windows its cache subfolder).
/// In debug builds, follows `AURA_DATA_DIR` as `<AURA_DATA_DIR>/cache`.
pub fn resolve_app_cache_dir(identifier: &str) -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(dir) = debug_data_dir_override(
        std::env::var("AURA_DATA_DIR").ok(),
        std::env::var("AURA_LIBRARY_DIR").ok(),
    ) {
        return dir.join("cache");
    }

    #[cfg(windows)]
    {
        dirs::cache_dir()
            .or_else(dirs::data_local_dir)
            .map(|d| d.join(identifier).join("cache"))
            .unwrap_or_else(|| PathBuf::from(identifier).join("cache"))
    }
    #[cfg(not(windows))]
    {
        dirs::cache_dir()
            .map(|d| d.join(identifier))
            .unwrap_or_else(|| PathBuf::from(identifier).join("cache"))
    }
}

pub fn init_app_cache_dir(identifier: &str) -> &'static Path {
    APP_CACHE_DIR.get_or_init(|| resolve_app_cache_dir(identifier))
}

pub fn app_cache_dir() -> &'static Path {
    APP_CACHE_DIR.get_or_init(|| resolve_app_cache_dir("com.aurakaraoke.app"))
}

/// The plugins root folder (<app_data_dir>/plugins, on Windows %LOCALAPPDATA%\com.aurakaraoke.app\plugins).
/// In debug builds, follows `AURA_DATA_DIR` as `<AURA_DATA_DIR>/plugins`.
pub fn resolve_plugins_root(identifier: &str) -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(dir) = debug_data_dir_override(
        std::env::var("AURA_DATA_DIR").ok(),
        std::env::var("AURA_LIBRARY_DIR").ok(),
    ) {
        return dir.join("plugins");
    }

    #[cfg(windows)]
    {
        dirs::data_local_dir()
            .or_else(dirs::cache_dir)
            .map(|d| d.join(identifier).join("plugins"))
            .unwrap_or_else(|| PathBuf::from(identifier).join("plugins"))
    }
    #[cfg(not(windows))]
    {
        resolve_app_data_dir(identifier).join("plugins")
    }
}

pub fn init_plugins_root(identifier: &str) -> &'static Path {
    PLUGINS_ROOT.get_or_init(|| resolve_plugins_root(identifier))
}

pub fn plugins_root() -> &'static Path {
    PLUGINS_ROOT.get_or_init(|| resolve_plugins_root("com.aurakaraoke.app"))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_app_data_dir() {
        let dir = resolve_app_data_dir("com.test.app");
        assert!(dir.to_string_lossy().contains("com.test.app"));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn test_library_override_never_uses_real_data_dir() {
        let isolated = debug_data_dir_override(None, Some("./target/test-songs".into())).unwrap();
        assert!(isolated.starts_with(std::env::temp_dir()));

        let explicit = debug_data_dir_override(Some("/tmp/custom".into()), Some("./songs".into()));
        assert_eq!(explicit, Some(PathBuf::from("/tmp/custom")));

        assert_eq!(debug_data_dir_override(None, None), None);
        assert_eq!(debug_data_dir_override(Some(" ".into()), Some(" ".into())), None);
    }

    #[test]
    fn test_resolve_app_cache_dir() {
        let dir = resolve_app_cache_dir("com.test.app");
        assert!(dir.to_string_lossy().contains("com.test.app"));
    }

    #[test]
    fn test_resolve_plugins_root() {
        let dir = resolve_plugins_root("com.test.app");
        assert!(dir.to_string_lossy().contains("com.test.app"));
        assert!(dir.to_string_lossy().contains("plugins"));
    }

    #[test]
    fn test_get_default_user_library_dir() {
        let lib_dir = get_default_user_library_dir();
        assert!(lib_dir.to_string_lossy().contains("AuraKaraoke"));
    }
}
