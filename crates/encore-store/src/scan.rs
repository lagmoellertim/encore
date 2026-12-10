use crate::{ParsedSongData, ScannedFileInfo};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// macOS metadata, not song files: the `._name` AppleDouble files a Mac writes next to every file it
/// copies to a drive without its file system (exFAT, FAT, network shares), and the `__MACOSX` folder
/// of a zip made on a Mac. Read as songs, a `._song.txt` is a broken song and a `._song.mp3` could be
/// taken for its audio.
pub fn is_mac_metadata(path: &Path) -> bool {
    path.file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|name| name.starts_with("._") || name == "__MACOSX")
}

/// Recursively collect all `.txt` files in a folder into `ScannedFileInfo` items (skipping macOS
/// metadata, see [`is_mac_metadata`]).
pub fn collect_scanned_files(dir: &Path) -> Vec<ScannedFileInfo> {
    let mut files = Vec::new();
    collect_scanned_files_inner(dir, dir, &mut files);
    files
}

fn collect_scanned_files_inner(root: &Path, dir: &Path, out: &mut Vec<ScannedFileInfo>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if is_mac_metadata(&p) {
                continue;
            }
            if p.is_dir() {
                collect_scanned_files_inner(root, &p, out);
            } else if p.extension().and_then(|s| s.to_str()) == Some("txt") {
                let mtime = p
                    .metadata()
                    .and_then(|m| m.modified())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).map_err(std::io::Error::other))
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);

                let folder = p.parent().unwrap_or(root).to_string_lossy().to_string();
                out.push(ScannedFileInfo {
                    path: p.to_string_lossy().to_string(),
                    folder,
                    mtime,
                });
            }
        }
    }
}

pub struct FolderEntries {
    pub entries: Vec<PathBuf>,
}

impl FolderEntries {
    pub fn read(dir: &Path) -> Self {
        let mut entries = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if !is_mac_metadata(&p) {
                    entries.push(p);
                }
            }
        }
        Self { entries }
    }

    pub fn find_exact_or_case_insensitive(&self, parent: &Path, rel: &str) -> Option<String> {
        let normalized = rel.trim().trim_matches('"').replace('\\', "/");
        if normalized.is_empty() {
            return None;
        }
        let direct = parent.join(&normalized);
        if direct.is_file() {
            return Some(direct.to_string_lossy().to_string());
        }
        if !normalized.contains('/') {
            let lower = normalized.to_lowercase();
            for p in &self.entries {
                if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                    if name.eq_ignore_ascii_case(&lower) && p.is_file() {
                        return Some(p.to_string_lossy().to_string());
                    }
                }
            }
        } else if let Some(p) = resolve_path_case_insensitive(parent, &normalized) {
            return Some(p.to_string_lossy().to_string());
        }
        None
    }

    pub fn resolve_vocal_file(&self, parent: &Path, specified: Option<&str>) -> Option<String> {
        if let Some(name) = specified {
            if let Some(matched) = self.find_exact_or_case_insensitive(parent, name) {
                return Some(matched);
            }
        }
        for ext in ["wav", "mp3", "ogg", "m4a", "flac"] {
            let target = format!("vocals.{}", ext);
            if let Some(matched) = self.find_exact_or_case_insensitive(parent, &target) {
                return Some(matched);
            }
        }
        None
    }

    pub fn resolve_backing_file(
        &self,
        parent: &Path,
        specified: Option<&str>,
        has_vocal_stem: bool,
    ) -> Option<String> {
        if has_vocal_stem {
            for ext in ["wav", "mp3", "ogg", "m4a", "flac"] {
                let target = format!("instrumental.{}", ext);
                if let Some(matched) = self.find_exact_or_case_insensitive(parent, &target) {
                    return Some(matched);
                }
            }
        }
        self.resolve_media_file(
            parent,
            specified,
            &["mp3", "ogg", "m4a", "wav", "flac", "aac"],
        )
    }

    pub fn resolve_full_audio_file(
        &self,
        parent: &Path,
        specified: Option<&str>,
    ) -> Option<String> {
        if let Some(name) = specified {
            let name_lower = name.to_lowercase();
            if !name_lower.is_empty()
                && !name_lower.contains("instrumental")
                && !name_lower.contains("backing")
            {
                if let Some(matched) = self.find_exact_or_case_insensitive(parent, name) {
                    return Some(matched);
                }
            }
        }

        for base in ["full", "original", "song", "audio", "main"] {
            for ext in ["mp3", "ogg", "m4a", "wav", "flac", "aac"] {
                let target = format!("{}.{}", base, ext);
                if let Some(matched) = self.find_exact_or_case_insensitive(parent, &target) {
                    return Some(matched);
                }
            }
        }

        for p in &self.entries {
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    let ext_lower = ext.to_lowercase();
                    if ["mp3", "ogg", "m4a", "wav", "flac", "aac"].contains(&ext_lower.as_str()) {
                        let fname = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        if !fname.contains("instrumental")
                            && !fname.contains("backing")
                            && !fname.contains("vocals")
                        {
                            return Some(p.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }

        None
    }

    pub fn resolve_media_file(
        &self,
        parent: &Path,
        specified: Option<&str>,
        valid_extensions: &[&str],
    ) -> Option<String> {
        if let Some(name) = specified {
            if let Some(matched) = self.find_exact_or_case_insensitive(parent, name) {
                return Some(matched);
            }
        }

        let mut candidates = Vec::new();
        for p in &self.entries {
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    let ext_lower = ext.to_lowercase();
                    if valid_extensions.contains(&ext_lower.as_str()) {
                        candidates.push(p);
                    }
                }
            }
        }

        if !candidates.is_empty() {
            candidates.sort_by_key(|p| {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if name.contains("cover") || name.contains("folder") || name.contains("[co]") {
                    0
                } else if name.contains("bg") || name.contains("background") {
                    1
                } else {
                    2
                }
            });
            return Some(candidates[0].to_string_lossy().to_string());
        }

        None
    }
}

/// Parse a song file for rescan matching, returning `ParsedSongData` with resolved media paths and broken reason.
pub fn parse_song_file_for_rescan(txt_path: &str) -> Result<ParsedSongData, String> {
    let path = Path::new(txt_path);
    let parent = path.parent().unwrap_or(path);

    let (song, warnings) = match encore_core::ultrastar::import(path) {
        Ok(res) => res,
        Err(err) => {
            let data = ParsedSongData {
                notes_fingerprint: format!("broken_{}", txt_path),
                meta_key: String::new(),
                title: path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Broken Song")
                    .to_string(),
                artist: "Unknown Artist".to_string(),
                year: None,
                genre: None,
                language: None,
                edition: None,
                duration_ms: 0.0,
                parts: 1,
                is_duet: false,
                has_video: false,
                has_golden: false,
                has_vocals_stem: false,
                preview_start_ms: None,
                cover_path: None,
                audio_path: String::new(),
                video_path: None,
                broken_reason: Some(format!("Parse error: {}", err)),
                lyrics: String::new(),
                creator: None,
                p1_name: None,
                p2_name: None,
                screen_color: None,
                sort_title: "broken song".to_string(),
                sort_artist: "unknown artist".to_string(),
            };
            return Ok(data);
        }
    };

    let folder = FolderEntries::read(parent);

    let cover = folder.resolve_media_file(
        parent,
        song.header
            .cover
            .as_deref()
            .or(song.header.background.as_deref()),
        &["jpg", "jpeg", "png", "webp"],
    );

    let video = folder.resolve_media_file(
        parent,
        song.header.video.as_deref(),
        &["mp4", "webm", "mkv", "avi", "mov"],
    );

    let vocals = folder.resolve_vocal_file(parent, song.header.vocals.as_deref());
    let audio = folder
        .resolve_full_audio_file(
            parent,
            if song.header.mp3.is_empty() {
                None
            } else {
                Some(&song.header.mp3)
            },
        )
        .or_else(|| {
            folder.resolve_backing_file(
                parent,
                if song.header.mp3.is_empty() {
                    None
                } else {
                    Some(&song.header.mp3)
                },
                vocals.is_some(),
            )
        });

    let (audio_path, broken_reason) = match audio {
        Some(a) => (a, None),
        None => (String::new(), Some("Missing audio file".to_string())),
    };

    let mut parsed = ParsedSongData::from_core_song(&song, audio_path, cover, video);
    if broken_reason.is_some() {
        parsed.broken_reason = broken_reason;
    } else if !warnings.is_empty() && parsed.broken_reason.is_none() {
        // Song is playable, but warnings exist
    }
    Ok(parsed)
}

pub fn resolve_path_case_insensitive(root: &Path, rel_path: &str) -> Option<PathBuf> {
    let normalized = rel_path.trim().trim_matches('"').replace('\\', "/");
    if normalized.is_empty() {
        return None;
    }

    let direct = root.join(&normalized);
    if direct.is_file() {
        return Some(direct);
    }

    let mut current = root.to_path_buf();
    for segment in normalized.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            current.pop();
            continue;
        }

        let entries = std::fs::read_dir(&current).ok()?;
        let mut matched = None;
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.eq_ignore_ascii_case(segment) {
                    matched = Some(entry.path());
                    break;
                }
            }
        }
        current = matched?;
    }

    if current.is_file() {
        Some(current)
    } else {
        None
    }
}

pub fn resolve_vocal_file(parent: &Path, specified: Option<&str>) -> Option<String> {
    FolderEntries::read(parent).resolve_vocal_file(parent, specified)
}

pub fn resolve_backing_file(
    parent: &Path,
    specified: Option<&str>,
    has_vocal_stem: bool,
) -> Option<String> {
    FolderEntries::read(parent).resolve_backing_file(parent, specified, has_vocal_stem)
}

pub fn resolve_full_audio_file(parent: &Path, specified: Option<&str>) -> Option<String> {
    FolderEntries::read(parent).resolve_full_audio_file(parent, specified)
}

pub fn resolve_media_file(
    parent: &Path,
    specified: Option<&str>,
    valid_extensions: &[&str],
) -> Option<String> {
    FolderEntries::read(parent).resolve_media_file(parent, specified, valid_extensions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_path_case_insensitive() {
        let temp_dir =
            std::env::temp_dir().join(format!("encore_test_case_{}", std::process::id()));
        let sub_dir = temp_dir.join("AudioSub");
        std::fs::create_dir_all(&sub_dir).unwrap();
        let target_file = sub_dir.join("MySongTrack.MP3");
        std::fs::write(&target_file, b"test content").unwrap();

        // Exact match
        assert!(resolve_path_case_insensitive(&temp_dir, "AudioSub/MySongTrack.MP3").is_some());

        // Different case with forward slashes
        assert!(resolve_path_case_insensitive(&temp_dir, "audiosub/mysongtrack.mp3").is_some());

        // Windows-style backslashes with mixed case
        assert!(resolve_path_case_insensitive(&temp_dir, "AudioSub\\mysongtrack.MP3").is_some());
        assert!(resolve_path_case_insensitive(&temp_dir, "AUDIOSUB\\MYSONGTRACK.mp3").is_some());

        // Non-existent file
        assert!(resolve_path_case_insensitive(&temp_dir, "audiosub/other.mp3").is_none());

        // Cleanup
        let _ = std::fs::remove_dir_all(temp_dir);
    }

    /// A Mac copies `._name` files next to every file on drives without its file system, and zips
    /// carry a `__MACOSX` folder: neither is a song, nor a song's audio.
    #[test]
    fn test_mac_metadata_is_not_scanned() {
        let root = tempfile::tempdir().unwrap();
        let song = root.path().join("Artist - Title");
        std::fs::create_dir_all(song.join("__MACOSX")).unwrap();
        std::fs::write(song.join("Artist - Title.txt"), b"#TITLE:Title").unwrap();
        std::fs::write(song.join("._Artist - Title.txt"), b"\0\x05\x16\x07").unwrap();
        std::fs::write(song.join("._Artist - Title.mp3"), b"\0\x05\x16\x07").unwrap();
        std::fs::write(song.join("__MACOSX").join("x.txt"), b"#TITLE:x").unwrap();

        let scanned = collect_scanned_files(root.path());
        assert_eq!(scanned.len(), 1, "{scanned:?}");
        assert!(scanned[0].path.ends_with("Artist - Title.txt"));
        assert!(!scanned[0].path.contains("._"));

        // The audio fallback (any audio file in the folder) doesn't take the `._` file.
        let entries = FolderEntries::read(&song);
        assert_eq!(entries.resolve_full_audio_file(&song, None), None);
    }
}
