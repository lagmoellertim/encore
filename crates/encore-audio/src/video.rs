//! Finding FFmpeg, and the decoder of the graphics chip it uses. The Sing screen decodes the videos itself.

use std::path::PathBuf;

#[cfg(target_os = "windows")]
pub const FFMPEG_BIN_NAME: &str = "ffmpeg.exe";
#[cfg(not(target_os = "windows"))]
pub const FFMPEG_BIN_NAME: &str = "ffmpeg";

/// Resolves the FFmpeg executable path in priority order:
/// 1. `ENCORE_FFMPEG` environment variable
/// 2. Binary adjacent to the running executable (for future bundled sidecar)
/// 3. System `PATH`
pub fn ffmpeg_path() -> Option<PathBuf> {
    // 1. ENCORE_FFMPEG environment variable
    if let Ok(env_path) = std::env::var("ENCORE_FFMPEG") {
        let p = PathBuf::from(env_path);
        if p.is_file() {
            return Some(p);
        }
    }

    // 2. Binary adjacent to the running executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let next_to_exe = parent.join(FFMPEG_BIN_NAME);
            if next_to_exe.is_file() {
                return Some(next_to_exe);
            }
        }
    }

    // 3. Search system PATH
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(FFMPEG_BIN_NAME);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

/// Returns the platform-specific hardware acceleration decoder name.
pub fn os_hwaccel_name() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    return Some("videotoolbox");
    #[cfg(target_os = "windows")]
    return Some("d3d11va");
    #[cfg(target_os = "linux")]
    return Some("vaapi");
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    return None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_os_hwaccel_name() {
        let hwaccel = os_hwaccel_name();
        #[cfg(target_os = "macos")]
        assert_eq!(hwaccel, Some("videotoolbox"));
        #[cfg(target_os = "windows")]
        assert_eq!(hwaccel, Some("d3d11va"));
        #[cfg(target_os = "linux")]
        assert_eq!(hwaccel, Some("vaapi"));
    }

    #[test]
    fn test_ffmpeg_path_env_override() {
        let temp_dir = std::env::temp_dir();
        let dummy_path = temp_dir.join("test_dummy_ffmpeg_probe");
        let _ = std::fs::write(&dummy_path, b"dummy ffmpeg binary");

        std::env::set_var("ENCORE_FFMPEG", dummy_path.to_string_lossy().to_string());
        let resolved = ffmpeg_path();
        assert_eq!(resolved, Some(dummy_path.clone()));

        std::env::remove_var("ENCORE_FFMPEG");
        let _ = std::fs::remove_file(dummy_path);
    }
}
