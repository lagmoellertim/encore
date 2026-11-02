use crossbeam_channel::unbounded;
use karaoke_audio::{
    list_input_devices, start_mic_pitch_tracking_full,
    AudioDeviceInfo, AudioEngine, ChannelRoute,
    MediaPlaybackManager, MicPitchStream, PlaybackState,
    PlayerPitchEvent, UiSoundKind,
};
use karaoke_core::{decode_song_bytes, parse_ultrastar_txt, PitchResult, Song};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaSessionInfo {
    pub video_stream_url: Option<String>,
    pub duration_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    pub note_count: usize,
    pub has_golden_notes: bool,
    pub is_duet: bool,
    pub p1_name: Option<String>,
    pub p2_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicPitchEvent {
    pub mic_id: String,
    pub pitch: PitchResult,
}

#[derive(Clone)]
pub struct AppState {
    /// Open mic streams by mic id, each with the token returned by the start that opened it.
    pub active_mics: Arc<Mutex<HashMap<String, (u64, MicPitchStream)>>>,
    pub library_paths: Arc<Mutex<Vec<PathBuf>>>,
    pub media_player: Arc<tokio::sync::Mutex<Option<MediaPlaybackManager>>>,
    pub audio_engine: Arc<AudioEngine>,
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

static APP_DATA_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The one app data folder every subsystem uses (UI sound overrides, debug captures,
/// library folders). Same location as Tauri's `app_data_dir()`: `<data dir>/<identifier>`.
/// Debug builds: `AURA_DATA_DIR` overrides it.
fn resolve_app_data_dir(identifier: &str) -> PathBuf {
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

fn app_data_dir() -> &'static Path {
    APP_DATA_DIR.get().expect("app data dir is resolved at the start of run()")
}

fn get_config_file_path() -> PathBuf {
    let app_dir = app_data_dir();
    let _ = std::fs::create_dir_all(app_dir);
    app_dir.join("library_folders.json")
}

fn load_saved_library_paths() -> Vec<PathBuf> {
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

fn save_library_paths(paths: &[PathBuf]) {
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
fn get_audio_devices() -> Result<Vec<AudioDeviceInfo>, String> {
    list_input_devices().map_err(|e| e.to_string())
}

#[tauri::command]
fn start_mic_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    mic_id: String,
    device_id: Option<String>,
    channel: Option<u32>,
    gain: Option<f32>,
) -> Result<u64, String> {
    static NEXT_STREAM_TOKEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let mut mics = state.active_mics.lock().map_err(|e| e.to_string())?;

    if let Some((_, old)) = mics.remove(&mic_id) {
        old.stop();
    }

    let (tx, rx) = unbounded::<PitchResult>();
    let stream = start_mic_pitch_tracking_full(
        device_id.as_deref(),
        channel,
        gain,
        tx,
    )
    .map_err(|e| e.to_string())?;
    let token = NEXT_STREAM_TOKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    mics.insert(mic_id.clone(), (token, stream));

    let app_clone = app.clone();
    let mic_id_clone = mic_id.clone();
    std::thread::spawn(move || {
        while let Ok(pitch) = rx.recv() {
            let event = MicPitchEvent {
                mic_id: mic_id_clone.clone(),
                pitch: pitch.clone(),
            };
            let _ = app_clone.emit("mic_pitch_detected", &event);
            if mic_id_clone == "mic-1" || mic_id_clone == "1" {
                let _ = app_clone.emit("player_pitch_detected", &PlayerPitchEvent { player: 1, pitch });
            } else if mic_id_clone == "mic-2" || mic_id_clone == "2" {
                let _ = app_clone.emit("player_pitch_detected", &PlayerPitchEvent { player: 2, pitch });
            }
        }
    });

    Ok(token)
}

/// Stops the stream for `mic_id`. With a `token`, only the stream that start returned it for
/// is stopped, so a late cleanup from a screen that is leaving can't close the next screen's stream.
#[tauri::command]
fn stop_mic_stream(state: State<'_, AppState>, mic_id: String, token: Option<u64>) -> Result<(), String> {
    let mut mics = state.active_mics.lock().map_err(|e| e.to_string())?;
    let matches = match (mics.get(&mic_id), token) {
        (Some((current, _)), Some(t)) => *current == t,
        (Some(_), None) => true,
        (None, _) => false,
    };
    if matches {
        if let Some((_, stream)) = mics.remove(&mic_id) {
            stream.stop();
        }
    }
    Ok(())
}

#[tauri::command]
fn start_player_mic(
    app: AppHandle,
    state: State<'_, AppState>,
    player: u8,
    device_id: Option<String>,
    device_name: Option<String>,
    channel_route: Option<ChannelRoute>,
) -> Result<(), String> {
    let mic_id = format!("mic-{}", player);
    let channel = match channel_route {
        Some(ChannelRoute::LeftOnly) => Some(1),
        Some(ChannelRoute::RightOnly) => Some(2),
        _ => Some(0),
    };
    let dev = device_id.or(device_name);
    start_mic_stream(app, state, mic_id, dev, channel, None).map(|_| ())
}

#[tauri::command]
fn stop_player_mic(state: State<'_, AppState>, player: u8) -> Result<(), String> {
    stop_mic_stream(state, format!("mic-{}", player), None)
}

#[tauri::command]
fn stop_all_mics(state: State<'_, AppState>) -> Result<(), String> {
    let mut mics = state.active_mics.lock().map_err(|e| e.to_string())?;
    for (_, (_, stream)) in mics.drain() {
        stream.stop();
    }
    Ok(())
}

#[tauri::command]
fn start_microphone(
    app: AppHandle,
    state: State<'_, AppState>,
    device_id: Option<String>,
    device_name: Option<String>,
) -> Result<(), String> {
    let dev = device_id.or(device_name);
    start_player_mic(app, state, 1, dev, None, None)
}

#[tauri::command]
fn stop_microphone(state: State<'_, AppState>) -> Result<(), String> {
    stop_player_mic(state, 1)
}

#[tauri::command]
fn open_folder_dialog(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let folder = app.dialog().file().blocking_pick_folder();
    Ok(folder.map(|p| p.to_string()))
}

#[tauri::command]
fn get_library_folders(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let paths = state.library_paths.lock().map_err(|e| e.to_string())?;
    Ok(paths.iter().map(|p| p.to_string_lossy().to_string()).collect())
}

#[tauri::command]
fn add_library_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<Vec<SongSummary>, String> {
    let mut paths = state.library_paths.lock().map_err(|e| e.to_string())?;
    let path_buf = PathBuf::from(&folder_path);

    if !path_buf.exists() {
        return Err(format!("Directory '{}' does not exist", folder_path));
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
fn remove_library_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<Vec<SongSummary>, String> {
    let mut paths = state.library_paths.lock().map_err(|e| e.to_string())?;
    paths.retain(|p| p.to_string_lossy() != folder_path);
    save_library_paths(&paths);

    let mut results = Vec::new();
    for p in paths.iter() {
        scan_folder_recursive(p, &mut results);
    }
    Ok(results)
}

#[tauri::command]
fn scan_library(
    state: State<'_, AppState>,
    library_dir: Option<String>,
) -> Result<Vec<SongSummary>, String> {
    let mut results = Vec::new();

    if let Some(p) = library_dir {
        let dir = PathBuf::from(p);
        scan_folder_recursive(&dir, &mut results);
        return Ok(results);
    }

    let paths = state.library_paths.lock().map_err(|e| e.to_string())?;
    for dir in paths.iter() {
        if !dir.exists() {
            let _ = std::fs::create_dir_all(dir);
        }
        scan_folder_recursive(dir, &mut results);
    }

    Ok(results)
}

/// Case-insensitively resolves a relative media path inside a root directory,
/// normalizing backslashes to forward slashes across segments.
pub fn resolve_path_case_insensitive(root: &Path, rel_path: &str) -> Option<PathBuf> {
    let normalized = rel_path.trim().trim_matches('"').replace('\\', "/");
    if normalized.is_empty() {
        return None;
    }

    // Direct check first (fast path)
    let direct = root.join(&normalized);
    if direct.is_file() {
        return Some(direct);
    }

    // Traverse directory structure case-insensitively for each segment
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

fn resolve_vocal_file(parent: &Path, specified: Option<&str>) -> Option<String> {
    // 1. If specified in #VOCALS tag, verify the file exists case-insensitively
    if let Some(name) = specified {
        if let Some(matched) = resolve_path_case_insensitive(parent, name) {
            return Some(matched.to_string_lossy().to_string());
        }
    }

    // 2. Otherwise check for an actual vocal stem file ONLY
    for ext in ["wav", "mp3", "ogg", "m4a", "flac"] {
        if let Some(matched) = resolve_path_case_insensitive(parent, &format!("vocals.{}", ext)) {
            return Some(matched.to_string_lossy().to_string());
        }
    }

    None
}

fn resolve_backing_file(parent: &Path, specified: Option<&str>, has_vocal_stem: bool) -> Option<String> {
    // If a dedicated vocal stem exists, check if an instrumental backing track exists
    if has_vocal_stem {
        for ext in ["wav", "mp3", "ogg", "m4a", "flac"] {
            if let Some(matched) = resolve_path_case_insensitive(parent, &format!("instrumental.{}", ext)) {
                return Some(matched.to_string_lossy().to_string());
            }
        }
    }

    // Otherwise use specified in header (#MP3: ...) or any audio file
    resolve_media_file(parent, specified, &["mp3", "ogg", "m4a", "wav", "flac", "aac"])
}

fn resolve_full_audio_file(parent: &Path, specified: Option<&str>) -> Option<String> {
    // 1. If specified in #MP3: header, check if that file exists and is NOT named instrumental/backing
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

    // 2. Look for common original/full audio filenames
    for base in ["full", "original", "song", "audio", "main"] {
        for ext in ["mp3", "ogg", "m4a", "wav", "flac", "aac"] {
            if let Some(matched) = resolve_path_case_insensitive(parent, &format!("{}.{}", base, ext)) {
                return Some(matched.to_string_lossy().to_string());
            }
        }
    }

    // 3. Scan directory for any audio file that is not instrumental, backing, or vocals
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

fn resolve_media_file(parent: &Path, specified: Option<&str>, valid_extensions: &[&str]) -> Option<String> {
    // 1. If specified in header, check directly / case-insensitively
    if let Some(name) = specified {
        if let Some(matched) = resolve_path_case_insensitive(parent, name) {
            return Some(matched.to_string_lossy().to_string());
        }
    }

    // 2. Scan folder for any file with matching extension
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

fn scan_folder_recursive(dir: &Path, results: &mut Vec<SongSummary>) {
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

fn md5_digest(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[tauri::command]
fn get_media_base64(file_path: String) -> Result<String, String> {
    let path = PathBuf::from(&file_path);
    if !path.exists() {
        return Err(format!("File '{}' not found", file_path));
    }

    let bytes = std::fs::read(&path)
        .map_err(|e| format!("Failed to read file {}: {}", file_path, e))?;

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
fn load_song_file(file_path: String) -> Result<Song, String> {
    let bytes = std::fs::read(&file_path)
        .map_err(|e| format!("Failed to read song file {}: {}", file_path, e))?;
    let content = decode_song_bytes(&bytes);
    parse_ultrastar_txt(&content).map_err(|e| e.to_string())
}

#[tauri::command]
fn parse_ultrastar_raw(content: String) -> Result<Song, String> {
    parse_ultrastar_txt(&content).map_err(|e| e.to_string())
}

#[tauri::command]
async fn start_media_playback(
    app: AppHandle,
    state: State<'_, AppState>,
    backing_path: String,
    vocals_path: Option<String>,
    video_path_or_url: Option<String>,
    videogap_ms: Option<f64>,
    initial_vocal_volume: Option<f32>,
    start_ms: Option<f64>,
    pitch_shift_semitones: Option<i32>,
) -> Result<MediaSessionInfo, String> {
    let mut player_lock = state.media_player.lock().await;
    if let Some(mut old) = player_lock.take() {
        old.stop().await;
    }

    let resolved_video_path = video_path_or_url.map(|v| {
        let is_stream = v.starts_with("rtsp://")
            || v.starts_with("rtmp://")
            || v.starts_with("srt://")
            || v.starts_with("http://")
            || v.starts_with("https://");
        if !is_stream && !v.starts_with('/') {
            if let Some(parent) = Path::new(&backing_path).parent() {
                let candidate = parent.join(&v);
                if candidate.is_file() {
                    return candidate.to_string_lossy().to_string();
                }
            }
        }
        v
    });

    let is_muted = std::env::var("AURA_MUTE").map(|v| v == "1" || v == "true").unwrap_or(false)
        || std::env::args().any(|a| a == "--no-audio" || a == "--mute");

    let manager = MediaPlaybackManager::start_full(
        Arc::clone(&state.audio_engine),
        backing_path,
        vocals_path,
        resolved_video_path,
        videogap_ms,
        initial_vocal_volume.unwrap_or(if is_muted { 0.0 } else { 0.5 }),
        start_ms.unwrap_or(0.0),
        pitch_shift_semitones,
    )
    .await
    .map_err(|e| format!("Failed to start media playback: {:#}", e))?;

    let video_stream_url = manager.video_stream_url();
    let state_init = manager.state();
    let duration_ms = state_init.duration_ms;

    *player_lock = Some(manager);
    drop(player_lock);

    let player_arc = Arc::clone(&state.media_player);
    let app_handle = app.clone();

    tokio::spawn(async move {
        let mut interval = tokio::time::interval(tokio::time::Duration::from_millis(40));
        loop {
            interval.tick().await;
            let lock = player_arc.lock().await;
            if let Some(player) = lock.as_ref() {
                let s = player.state();
                let _ = app_handle.emit("playback-tick", &s);
                if s.finished {
                    break;
                }
            } else {
                break;
            }
        }
    });

    Ok(MediaSessionInfo {
        video_stream_url,
        duration_ms,
    })
}

#[tauri::command]
async fn pause_media_playback(state: State<'_, AppState>) -> Result<(), String> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.pause();
    }
    Ok(())
}

#[tauri::command]
async fn resume_media_playback(state: State<'_, AppState>) -> Result<(), String> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.play();
    }
    Ok(())
}

#[tauri::command]
async fn seek_media_playback(state: State<'_, AppState>, position_ms: f64) -> Result<(), String> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.seek(position_ms).await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn stop_media_playback(state: State<'_, AppState>) -> Result<(), String> {
    let mut lock = state.media_player.lock().await;
    if let Some(mut player) = lock.take() {
        player.stop().await;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeFlags {
    pub headless: bool,
    pub muted: bool,
}

#[tauri::command]
fn get_runtime_flags() -> RuntimeFlags {
    let is_headless = std::env::args().any(|a| a == "--headless")
        || std::env::var("AURA_HEADLESS").map(|v| v == "1" || v == "true").unwrap_or(false);
    let is_muted = std::env::args().any(|a| a == "--no-audio" || a == "--mute")
        || std::env::var("AURA_MUTE").map(|v| v == "1" || v == "true").unwrap_or(false);

    RuntimeFlags {
        headless: is_headless,
        muted: is_muted,
    }
}

#[tauri::command]
fn preview_play(
    state: State<'_, AppState>,
    audio_path: String,
    vocals_path: Option<String>,
    start_ms: Option<f64>,
) -> Result<(), String> {
    state
        .audio_engine
        .preview_play(audio_path, vocals_path, start_ms)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn preview_stop(state: State<'_, AppState>) -> Result<(), String> {
    state.audio_engine.preview_stop();
    Ok(())
}

#[tauri::command]
fn ui_sound(state: State<'_, AppState>, kind: String) -> Result<(), String> {
    let sound_kind = kind
        .parse::<UiSoundKind>()
        .map_err(|e| e.to_string())?;
    state.audio_engine.play_ui_sound(sound_kind);
    Ok(())
}

#[tauri::command]
fn ui_sound_config(
    state: State<'_, AppState>,
    volume: Option<f32>,
    muted: Option<bool>,
) -> Result<(), String> {
    state.audio_engine.set_ui_sound_config(volume, muted);
    Ok(())
}

#[tauri::command]
async fn set_media_master_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    state.audio_engine.set_master_gain(volume);
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.set_master_gain(volume);
    }
    Ok(())
}

#[tauri::command]
async fn set_media_vocal_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.set_vocal_volume(volume);
    }
    Ok(())
}

#[tauri::command]
async fn get_media_playback_state(state: State<'_, AppState>) -> Result<Option<PlaybackState>, String> {
    let lock = state.media_player.lock().await;
    Ok(lock.as_ref().map(|p| p.state()))
}

#[cfg(debug_assertions)]
fn get_debug_dir() -> Result<PathBuf, String> {
    let debug_dir = app_data_dir().join("debug");
    std::fs::create_dir_all(&debug_dir).map_err(|e| e.to_string())?;
    Ok(debug_dir)
}

#[cfg(debug_assertions)]
#[tauri::command]
fn record_voice_debug_sample(duration_seconds: Option<f32>) -> Result<String, String> {
    let dur = duration_seconds.unwrap_or(5.0);
    let debug_dir = get_debug_dir()?;
    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let path = debug_dir.join(format!("debug_singing_{}.wav", timestamp));
    let path_str = path.to_string_lossy().to_string();
    karaoke_audio::start_voice_debug_recording(dur, &path_str)?;
    Ok(path_str)
}

#[cfg(debug_assertions)]
#[tauri::command]
fn save_pitch_debug_trace(trace_json: String) -> Result<String, String> {
    let debug_dir = get_debug_dir()?;
    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let path = debug_dir.join(format!("debug_pitch_trace_{}.json", timestamp));
    std::fs::write(&path, trace_json).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(debug_assertions)]
#[tauri::command]
fn debug_console(level: String, message: String, stack: Option<String>) {
    let msg = match stack {
        Some(s) if !s.trim().is_empty() => format!("{}\n{}", message, s),
        _ => message,
    };
    match level.to_lowercase().as_str() {
        "error" => tracing::error!(target: "webview", "{}", msg),
        "warn" | "warning" => tracing::warn!(target: "webview", "{}", msg),
        "info" => tracing::info!(target: "webview", "{}", msg),
        "debug" => tracing::debug!(target: "webview", "{}", msg),
        _ => tracing::info!(target: "webview", "{}", msg),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebugState {
    pub active_mics: Vec<String>,
    pub playback_state: Option<PlaybackState>,
    pub library_paths: Vec<String>,
    pub library_song_count: usize,
    pub audio_engine: karaoke_audio::AudioEngineState,
}

#[cfg(debug_assertions)]
#[tauri::command]
async fn debug_state(state: State<'_, AppState>) -> Result<DebugState, String> {
    let mics = state
        .active_mics
        .lock()
        .map_err(|e| e.to_string())?
        .keys()
        .cloned()
        .collect();

    let playback_state = {
        let player = state.media_player.lock().await;
        player.as_ref().map(|p| p.state())
    };

    let paths = state
        .library_paths
        .lock()
        .map_err(|e| e.to_string())?
        .clone();

    let mut scanned_songs = Vec::new();
    for p in &paths {
        scan_folder_recursive(p, &mut scanned_songs);
    }

    let library_paths = paths.iter().map(|p| p.to_string_lossy().to_string()).collect();

    Ok(DebugState {
        active_mics: mics,
        playback_state,
        library_paths,
        library_song_count: scanned_songs.len(),
        audio_engine: state.audio_engine.debug_state(),
    })
}

#[cfg(debug_assertions)]
#[tauri::command]
fn debug_inject_pitch(
    app: AppHandle,
    mic_id: String,
    midi: f32,
    clarity: Option<f32>,
    rms: Option<f32>,
) -> Result<(), String> {
    let clarity = clarity.unwrap_or(0.9);
    let rms = rms.unwrap_or(0.1);
    let frequency = karaoke_core::midi_to_frequency(midi);
    let semitone = midi.round() as i32;
    let cents_offset = (midi - semitone as f32) * 100.0;
    let note_name = karaoke_core::midi_to_note_name(semitone);

    let pitch = PitchResult {
        frequency,
        clarity,
        rms,
        midi_note: midi,
        semitone,
        cents_offset,
        note_name,
    };

    let event = MicPitchEvent {
        mic_id: mic_id.clone(),
        pitch: pitch.clone(),
    };

    let _ = app.emit("mic_pitch_detected", &event);

    if mic_id == "mic-1" || mic_id == "1" {
        let _ = app.emit("player_pitch_detected", &PlayerPitchEvent { player: 1, pitch: pitch.clone() });
    } else if mic_id == "mic-2" || mic_id == "2" {
        let _ = app.emit("player_pitch_detected", &PlayerPitchEvent { player: 2, pitch: pitch.clone() });
    }

    Ok(())
}

pub fn run() {
    #[cfg(debug_assertions)]
    let default_filter = "info,aura_karaoke=debug,aura=debug,webview=debug";
    #[cfg(not(debug_assertions))]
    let default_filter = "info";

    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_filter));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_writer(std::io::stderr)
        .try_init();

    let context = tauri::generate_context!();
    let data_dir = APP_DATA_DIR.get_or_init(|| resolve_app_data_dir(&context.config().identifier));
    tracing::info!("App data dir: {}", data_dir.display());

    let initial_paths = load_saved_library_paths();

    let audio_engine = karaoke_audio::AudioEngine::new(Some(data_dir))
        .expect("error initializing AudioEngine");

    let state = AppState {
        active_mics: Arc::new(Mutex::new(HashMap::new())),
        library_paths: Arc::new(Mutex::new(initial_paths)),
        media_player: Arc::new(tokio::sync::Mutex::new(None)),
        audio_engine,
    };

    let is_headless = std::env::args().any(|a| a == "--headless") || std::env::var("AURA_HEADLESS").map(|v| v == "1" || v == "true").unwrap_or(false);

    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init());

    #[cfg(debug_assertions)]
    {
        builder = builder.plugin(tauri_plugin_wdio::init());
        builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    }

    builder = builder.setup(move |app| {
        use tauri::Manager;
        if is_headless {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
        }
        Ok(())
    });

    builder
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_audio_devices,
            start_mic_stream,
            stop_mic_stream,
            start_microphone,
            stop_microphone,
            start_player_mic,
            stop_player_mic,
            stop_all_mics,
            scan_library,
            open_folder_dialog,
            get_library_folders,
            add_library_folder,
            remove_library_folder,
            get_media_base64,
            load_song_file,
            parse_ultrastar_raw,
            start_media_playback,
            pause_media_playback,
            resume_media_playback,
            seek_media_playback,
            stop_media_playback,
            get_runtime_flags,
            set_media_master_volume,
            set_media_vocal_volume,
            get_media_playback_state,
            preview_play,
            preview_stop,
            ui_sound,
            ui_sound_config,
            #[cfg(debug_assertions)]
            record_voice_debug_sample,
            #[cfg(debug_assertions)]
            save_pitch_debug_trace,
            #[cfg(debug_assertions)]
            debug_console,
            #[cfg(debug_assertions)]
            debug_state,
            #[cfg(debug_assertions)]
            debug_inject_pitch,
        ])
        .run(context)
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tracing_init_and_debug_console() {
        let env_filter = tracing_subscriber::EnvFilter::new("info,aura_karaoke=debug,aura=debug,webview=debug");
        let _ = tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_writer(std::io::stderr)
            .try_init();

        tracing::warn!("Sample rust warning message");
        debug_console("error".to_string(), "Sample webview error message".to_string(), Some("at test:1:1".to_string()));
    }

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
