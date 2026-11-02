use karaoke_core::{decode_song_bytes, parse_ultrastar_txt};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct SongSummary {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub bpm: f64,
    pub duration_ms: f64,
    pub cover: Option<String>,
    pub video: Option<String>,
    pub mp3: Option<String>,
    pub vocals: Option<String>,
    pub preview_mp3: Option<String>,
    pub preview_start_ms: Option<f64>,
    pub genre: Option<String>,
    pub year: Option<u32>,
    pub language: Option<String>,
    #[specta(type = u32)]
    pub note_count: usize,
    pub has_golden_notes: bool,
    pub is_duet: bool,
    pub p1_name: Option<String>,
    pub p2_name: Option<String>,
}

pub fn scan_folder_recursive(dir: &Path, results: &mut Vec<SongSummary>) {
    let mut txt_path = None;

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                scan_folder_recursive(&p, results);
            } else if p.extension().and_then(|s| s.to_str()) == Some("txt") {
                txt_path = Some(p);
            }
        }
    }

    if let Some(ref path) = txt_path {
        if let Ok(raw_bytes) = std::fs::read(path) {
            let content = decode_song_bytes(&raw_bytes);
            if let Ok(song) = parse_ultrastar_txt(&content) {
                let parent = path.parent().unwrap_or(dir);

                let cover = resolve_media_file(
                    parent,
                    song.header.cover.as_deref().or(song.header.background.as_deref()),
                    &["jpg", "jpeg", "png", "webp"],
                );

                let video = resolve_media_file(
                    parent,
                    song.header.video.as_deref(),
                    &["mp4", "webm", "mkv", "avi", "mov"],
                );

                let vocals = resolve_vocal_file(parent, song.header.vocals.as_deref());
                let mp3 = resolve_backing_file(
                    parent,
                    if song.header.mp3.is_empty() { None } else { Some(&song.header.mp3) },
                    vocals.is_some(),
                );

                let preview_mp3 = resolve_full_audio_file(
                    parent,
                    if song.header.mp3.is_empty() { None } else { Some(&song.header.mp3) },
                );

                let preview_start_ms = if let Some(start_sec) = song.header.start {
                    Some((start_sec * 1000.0).max(0.0))
                } else if let Some(first_line) = song.lines.first() {
                    if let Some(first_note) = first_line.notes.first() {
                        let note_ms = song.beat_to_ms(first_note.start_beat);
                        Some((note_ms - 1500.0).max(0.0))
                    } else {
                        None
                    }
                } else {
                    None
                };

                let note_count: usize = song.lines.iter().map(|l| l.notes.len()).sum();
                let has_golden_notes = song
                    .lines
                    .iter()
                    .any(|l| l.notes.iter().any(|n| n.note_type.is_golden()));

                results.push(SongSummary {
                    id: format!("{:x}", md5_digest(path.to_string_lossy().as_bytes())),
                    path: path.to_string_lossy().to_string(),
                    title: song.header.title,
                    artist: song.header.artist,
                    bpm: song.header.bpm,
                    duration_ms: song.total_duration_ms,
                    cover,
                    video,
                    mp3,
                    vocals,
                    preview_mp3,
                    preview_start_ms,
                    genre: song.header.genre,
                    year: song.header.year,
                    language: song.header.language,
                    note_count,
                    has_golden_notes,
                    is_duet: song.is_duet,
                    p1_name: song.header.p1_name,
                    p2_name: song.header.p2_name,
                });
            }
        }
    }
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
    if let Some(name) = specified {
        if let Some(matched) = resolve_path_case_insensitive(parent, name) {
            return Some(matched.to_string_lossy().to_string());
        }
    }

    for ext in ["wav", "mp3", "ogg", "m4a", "flac"] {
        if let Some(matched) = resolve_path_case_insensitive(parent, &format!("vocals.{}", ext)) {
            return Some(matched.to_string_lossy().to_string());
        }
    }

    None
}

pub fn resolve_backing_file(parent: &Path, specified: Option<&str>, has_vocal_stem: bool) -> Option<String> {
    if has_vocal_stem {
        for ext in ["wav", "mp3", "ogg", "m4a", "flac"] {
            if let Some(matched) = resolve_path_case_insensitive(parent, &format!("instrumental.{}", ext)) {
                return Some(matched.to_string_lossy().to_string());
            }
        }
    }

    resolve_media_file(parent, specified, &["mp3", "ogg", "m4a", "wav", "flac", "aac"])
}

pub fn resolve_full_audio_file(parent: &Path, specified: Option<&str>) -> Option<String> {
    if let Some(name) = specified {
        let name_lower = name.to_lowercase();
        if !name_lower.is_empty()
            && !name_lower.contains("instrumental")
            && !name_lower.contains("backing")
        {
            if let Some(matched) = resolve_path_case_insensitive(parent, name) {
                return Some(matched.to_string_lossy().to_string());
            }
        }
    }

    for base in ["full", "original", "song", "audio", "main"] {
        for ext in ["mp3", "ogg", "m4a", "wav", "flac", "aac"] {
            if let Some(matched) = resolve_path_case_insensitive(parent, &format!("{}.{}", base, ext)) {
                return Some(matched.to_string_lossy().to_string());
            }
        }
    }

    if let Ok(entries) = std::fs::read_dir(parent) {
        for entry in entries.flatten() {
            let p = entry.path();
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
    }

    None
}

pub fn resolve_media_file(parent: &Path, specified: Option<&str>, valid_extensions: &[&str]) -> Option<String> {
    if let Some(name) = specified {
        if let Some(matched) = resolve_path_case_insensitive(parent, name) {
            return Some(matched.to_string_lossy().to_string());
        }
    }

    if let Ok(entries) = std::fs::read_dir(parent) {
        let mut candidates = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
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
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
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
    }

    None
}

fn md5_digest(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_path_case_insensitive() {
        let temp_dir = std::env::temp_dir().join(format!("aura_test_case_{}", std::process::id()));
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
}
