use crossbeam_channel::unbounded;
use karaoke_ai_sync::{AutoSyncPipeline, AutoSyncResult, LrcLibClient, LrcLibResponse};
use karaoke_audio::{
    list_input_devices, start_mic_pitch_tracking_full, start_standalone_monitor_stream,
    AudioDeviceInfo, ChannelRoute, EchoCalibrationResult, EchoCancellerConfig,
    MediaPlaybackManager, MicMonitorHub, MicMonitorStream, MicPitchStream, PlaybackState,
    PlayerPitchEvent, SpeakerReferenceBuffer, VocalFxConfig,
};
use karaoke_core::{decode_song_bytes, parse_ultrastar_txt, PitchResult, Song};
use karaoke_plugin_host::{PluginHost, PluginManifest, SongDownloadResult, SongSearchResult};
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
    pub needs_sync: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicPitchEvent {
    pub mic_id: String,
    pub pitch: PitchResult,
}

#[derive(Clone)]
pub struct AppState {
    pub active_mics: Arc<Mutex<HashMap<String, MicPitchStream>>>,
    pub plugin_host: Arc<PluginHost>,
    pub library_paths: Arc<Mutex<Vec<PathBuf>>>,
    pub media_player: Arc<tokio::sync::Mutex<Option<MediaPlaybackManager>>>,
    pub speaker_reference: Arc<SpeakerReferenceBuffer>,
    pub echo_config: Arc<Mutex<EchoCancellerConfig>>,
    pub mic_monitor: Arc<MicMonitorHub>,
    pub mic_playback_volume: Arc<std::sync::atomic::AtomicU32>,
    pub test_monitor_stream: Arc<Mutex<Option<MicMonitorStream>>>,
}

fn get_config_file_path() -> PathBuf {
    PathBuf::from("library_folders.json")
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
                return paths.into_iter().map(PathBuf::from).collect();
            }
        }
    }
    vec![PathBuf::from("songs")]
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

fn get_default_plugins_dir() -> PathBuf {
    let candidates = [
        PathBuf::from("plugins"),
        PathBuf::from("../plugins"),
        PathBuf::from("../../plugins"),
    ];
    for c in &candidates {
        if c.exists() {
            return c.clone();
        }
    }
    PathBuf::from("plugins")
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
) -> Result<(), String> {
    let mut mics = state.active_mics.lock().map_err(|e| e.to_string())?;

    if let Some(old) = mics.remove(&mic_id) {
        old.stop();
    }

    let (tx, rx) = unbounded::<PitchResult>();
    let echo_cfg = state.echo_config.lock().map(|c| c.clone()).unwrap_or_default();
    let stream = start_mic_pitch_tracking_full(
        device_id.as_deref(),
        channel,
        gain,
        tx,
        Some(Arc::clone(&state.speaker_reference)),
        Some(echo_cfg),
        Some(mic_id.clone()),
        Some(Arc::clone(&state.mic_monitor)),
    )
    .map_err(|e| e.to_string())?;
    mics.insert(mic_id.clone(), stream);

    // If media playback is not active (e.g. testing mic in Settings), launch standalone
    // monitor stream so players can hear their voice through the speakers.
    let is_media_active = state.media_player.try_lock().map(|lock| lock.is_some()).unwrap_or(false);
    if !is_media_active {
        if let Ok(mut test_stream) = state.test_monitor_stream.lock() {
            if test_stream.is_none() {
                if let Ok(st) = start_standalone_monitor_stream(Arc::clone(&state.mic_monitor)) {
                    *test_stream = Some(st);
                }
            }
        }
    }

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

    Ok(())
}

#[tauri::command]
fn stop_mic_stream(state: State<'_, AppState>, mic_id: String) -> Result<(), String> {
    let mut mics = state.active_mics.lock().map_err(|e| e.to_string())?;
    if let Some(stream) = mics.remove(&mic_id) {
        stream.stop();
    }
    if mics.is_empty() {
        if let Ok(mut test_stream) = state.test_monitor_stream.lock() {
            *test_stream = None;
        }
    }
    Ok(())
}

#[tauri::command]
fn start_player_mic(
    app: AppHandle,
    state: State<'_, AppState>,
    player: u8,
    device_name: Option<String>,
    channel_route: Option<ChannelRoute>,
) -> Result<(), String> {
    let mic_id = format!("mic-{}", player);
    let channel = match channel_route {
        Some(ChannelRoute::LeftOnly) => Some(1),
        Some(ChannelRoute::RightOnly) => Some(2),
        _ => Some(0),
    };
    start_mic_stream(app, state, mic_id, device_name, channel, None)
}

#[tauri::command]
fn stop_player_mic(state: State<'_, AppState>, player: u8) -> Result<(), String> {
    stop_mic_stream(state, format!("mic-{}", player))
}

#[tauri::command]
fn stop_all_mics(state: State<'_, AppState>) -> Result<(), String> {
    let mut mics = state.active_mics.lock().map_err(|e| e.to_string())?;
    for (_, stream) in mics.drain() {
        stream.stop();
    }
    if let Ok(mut test_stream) = state.test_monitor_stream.lock() {
        *test_stream = None;
    }
    Ok(())
}

#[tauri::command]
fn start_microphone(
    app: AppHandle,
    state: State<'_, AppState>,
    device_name: Option<String>,
) -> Result<(), String> {
    start_player_mic(app, state, 1, device_name, None)
}

#[tauri::command]
fn stop_microphone(state: State<'_, AppState>) -> Result<(), String> {
    stop_player_mic(state, 1)
}

#[tauri::command]
fn open_folder_dialog() -> Result<Option<String>, String> {
    let output = std::process::Command::new("osascript")
        .arg("-e")
        .arg("POSIX path of (choose folder with prompt \"Select UltraStar Song Library Folder\")")
        .output();

    if let Ok(out) = output {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Ok(Some(s));
            }
        }
    }
    Ok(None)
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
            create_bundled_demo_songs(dir);
        }
        scan_folder_recursive(dir, &mut results);
    }

    Ok(results)
}

fn resolve_vocal_file(parent: &Path, specified: Option<&str>) -> Option<String> {
    // 1. If specified in #VOCALS tag, verify the file exists
    if let Some(name) = specified {
        let trimmed = name.trim().trim_matches('"');
        if !trimmed.is_empty() {
            let direct = parent.join(trimmed);
            if direct.is_file() {
                return Some(direct.to_string_lossy().to_string());
            }
        }
    }

    // 2. Otherwise check for an actual vocal stem file ONLY
    for ext in ["wav", "mp3", "ogg", "m4a", "flac"] {
        let candidate = parent.join(format!("vocals.{}", ext));
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().to_string());
        }
    }

    None
}

fn resolve_backing_file(parent: &Path, specified: Option<&str>, has_vocal_stem: bool) -> Option<String> {
    // If a dedicated vocal stem exists, check if an instrumental backing track exists
    if has_vocal_stem {
        for ext in ["wav", "mp3", "ogg", "m4a", "flac"] {
            let candidate = parent.join(format!("instrumental.{}", ext));
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }

    // Otherwise use specified in header (#MP3: ...) or any audio file
    resolve_media_file(parent, specified, &["mp3", "ogg", "m4a", "wav", "flac", "aac"])
}

fn resolve_full_audio_file(parent: &Path, specified: Option<&str>) -> Option<String> {
    // 1. If specified in #MP3: header, check if that exact file exists and is NOT named instrumental/backing
    if let Some(name) = specified {
        let trimmed = name.trim().trim_matches('"');
        let name_lower = trimmed.to_lowercase();
        if !trimmed.is_empty()
            && !name_lower.contains("instrumental")
            && !name_lower.contains("backing")
        {
            let direct = parent.join(trimmed);
            if direct.is_file() {
                return Some(direct.to_string_lossy().to_string());
            }
            // Case-insensitive match in folder
            if let Ok(entries) = std::fs::read_dir(parent) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        if let Some(file_name) = p.file_name().and_then(|n| n.to_str()) {
                            if file_name.eq_ignore_ascii_case(trimmed) {
                                return Some(p.to_string_lossy().to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Look for common original/full audio filenames
    for base in ["full", "original", "song", "audio", "main"] {
        for ext in ["mp3", "ogg", "m4a", "wav", "flac", "aac"] {
            let candidate = parent.join(format!("{}.{}", base, ext));
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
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
    // 1. If specified in header, check directly
    if let Some(name) = specified {
        let trimmed = name.trim().trim_matches('"');
        if !trimmed.is_empty() {
            let direct = parent.join(trimmed);
            if direct.is_file() {
                return Some(direct.to_string_lossy().to_string());
            }
            // Case-insensitive match in folder
            if let Ok(entries) = std::fs::read_dir(parent) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        if let Some(file_name) = p.file_name().and_then(|n| n.to_str()) {
                            if file_name.eq_ignore_ascii_case(trimmed) {
                                return Some(p.to_string_lossy().to_string());
                            }
                        }
                    }
                }
            }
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
    let mut audio_file = None;

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                scan_folder_recursive(&p, results);
            } else if p.extension().and_then(|s| s.to_str()) == Some("txt") {
                txt_path = Some(p);
            } else if audio_file.is_none() {
                if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                    let ext_lower = ext.to_lowercase();
                    if ["mp3", "wav", "m4a", "ogg", "flac"].contains(&ext_lower.as_str()) {
                        audio_file = Some(p);
                    }
                }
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
                    needs_sync: false,
                });
            }
        }
    } else if let Some(audio) = audio_file {
        // Folder has audio but no UltraStar .txt! It's an unmapped song that needs AI sync!
        let folder_name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("Unknown Song");
        let (artist, title) = if let Some((a, t)) = folder_name.split_once(" - ") {
            (a.trim().to_string(), t.trim().to_string())
        } else {
            ("Unknown Artist".to_string(), folder_name.to_string())
        };

        let cover = resolve_media_file(
            dir,
            None,
            &["jpg", "jpeg", "png", "webp"],
        );

        let video = resolve_media_file(
            dir,
            None,
            &["mp4", "webm", "mkv", "avi", "mov"],
        );

        let vocals = resolve_vocal_file(dir, None);
        let mp3 = resolve_backing_file(dir, None, vocals.is_some())
            .or_else(|| Some(audio.to_string_lossy().to_string()));

        let preview_mp3 = Some(audio.to_string_lossy().to_string());
        let preview_start_ms = Some(15000.0);

        results.push(SongSummary {
            id: format!("{:x}", md5_digest(dir.to_string_lossy().as_bytes())),
            path: dir.to_string_lossy().to_string(),
            title,
            artist,
            bpm: 120.0,
            duration_ms: 180000.0,
            cover,
            video,
            mp3,
            vocals,
            preview_mp3,
            preview_start_ms,
            genre: None,
            year: None,
            language: None,
            note_count: 0,
            has_golden_notes: false,
            is_duet: false,
            p1_name: None,
            p2_name: None,
            needs_sync: true,
        });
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
async fn list_available_plugins(
    state: State<'_, AppState>,
) -> Result<Vec<PluginManifest>, String> {
    state.plugin_host.discover_plugins().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn search_plugin(
    state: State<'_, AppState>,
    plugin_id: String,
    query: String,
) -> Result<Vec<SongSearchResult>, String> {
    let plugins = state.plugin_host.discover_plugins().await.map_err(|e| e.to_string())?;
    let plugin = plugins
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("Plugin '{}' not found", plugin_id))?;

    state.plugin_host.search_songs(&plugin, &query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn download_with_plugin(
    state: State<'_, AppState>,
    plugin_id: String,
    song_id: String,
    target_dir: Option<String>,
) -> Result<SongDownloadResult, String> {
    let plugins = state.plugin_host.discover_plugins().await.map_err(|e| e.to_string())?;
    let plugin = plugins
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("Plugin '{}' not found", plugin_id))?;

    let dest = target_dir.unwrap_or_else(|| "songs".to_string());
    state.plugin_host.download_song(&plugin, &song_id, &dest)
        .await
        .map_err(|e| e.to_string())
}

fn create_bundled_demo_songs(songs_dir: &Path) {
    let demo_queen = songs_dir.join("Queen - Bohemian Rhapsody");
    if !demo_queen.exists() {
        let _ = std::fs::create_dir_all(&demo_queen);
        let txt = r#"#TITLE:Bohemian Rhapsody
#ARTIST:Queen
#MP3:audio.mp3
#COVER:cover.jpg
#BPM:72.00
#GAP:1500
#GENRE:Classic Rock
#YEAR:1975
#LANGUAGE:English
: 0 4 60 Is 
: 4 4 62 this 
: 8 8 64 the 
: 16 8 65 real 
: 24 12 64 life?
- 40
: 42 4 60 Is 
: 46 4 62 this 
: 50 8 64 just 
: 58 12 65 fan-
* 70 8 67 ta-
: 78 8 65 sy?
- 90
: 92 4 60 Caught 
: 96 4 60 in 
: 100 4 60 a 
: 104 6 62 land-
: 110 10 60 slide
- 125
: 126 4 60 No 
: 130 4 62 es-
: 134 4 64 cape 
: 138 4 65 from 
: 142 8 67 re-
: 150 12 65 al-
: 162 16 64 i-
: 178 8 62 ty
E
"#;
        let _ = std::fs::write(demo_queen.join("Queen - Bohemian Rhapsody.txt"), txt);
    }

    let demo_rick = songs_dir.join("Rick Astley - Never Gonna Give You Up");
    if !demo_rick.exists() {
        let _ = std::fs::create_dir_all(&demo_rick);
        let txt = r#"#TITLE:Never Gonna Give You Up
#ARTIST:Rick Astley
#MP3:audio.mp3
#COVER:cover.jpg
#BPM:113.30
#GAP:800
#GENRE:Dance Pop
#YEAR:1987
#LANGUAGE:English
: 0 2 61 We're 
: 2 2 63 no 
: 4 4 65 stran-
: 8 4 63 gers 
: 12 4 61 to 
: 16 8 63 love
- 28
: 30 2 61 You 
: 32 2 63 know 
: 34 4 65 the 
: 38 4 63 rules 
* 42 4 66 and 
: 46 4 65 so 
: 50 8 63 do 
: 58 8 61 I
- 70
: 72 4 61 A 
: 76 4 65 full 
: 80 4 65 com-
: 84 4 65 mit-
: 88 4 63 ment's 
: 92 4 61 what 
: 96 4 61 I'm 
: 100 8 65 think-
: 108 4 63 ing 
: 112 12 61 of
E
"#;
        let _ = std::fs::write(demo_rick.join("Rick Astley - Never Gonna Give You Up.txt"), txt);
    }

    let demo_duet = songs_dir.join("Elton John & Kiki Dee - Don't Go Breaking My Heart");
    if !demo_duet.exists() {
        let _ = std::fs::create_dir_all(&demo_duet);
        let txt = r#"#TITLE:Don't Go Breaking My Heart
#ARTIST:Elton John & Kiki Dee
#DUETARTISTP1:Elton
#DUETARTISTP2:Kiki
#MP3:audio.mp3
#COVER:cover.jpg
#BPM:131.00
#GAP:500
#GENRE:Pop
#YEAR:1976
#LANGUAGE:English
P1
: 0 4 62 Don't 
: 4 4 64 go 
: 8 4 67 break-
: 12 4 64 ing 
: 16 6 62 my 
: 22 8 60 heart
- 32
P2
: 34 4 67 I 
: 38 4 69 could-
: 42 4 72 n't 
: 46 4 69 if 
: 50 6 67 I 
: 56 8 64 tried
- 66
P1
: 68 4 60 Hon-
: 72 4 62 ey 
: 76 4 64 if 
: 80 4 67 I 
: 84 6 64 get 
: 90 8 62 rest-
: 98 4 60 less
- 104
P2
: 106 4 67 Ba-
: 110 4 69 by 
* 114 8 72 you're 
: 122 8 67 my 
: 130 12 64 pride
E
"#;
        let _ = std::fs::write(demo_duet.join("Elton John & Kiki Dee - Don't Go Breaking My Heart.txt"), txt);
    }
}

#[tauri::command]
async fn fetch_lrclib_lyrics(
    title: String,
    artist: String,
    duration_secs: Option<u32>,
) -> Result<Option<LrcLibResponse>, String> {
    let client = LrcLibClient::new();
    client.get_lyrics(&title, &artist, duration_secs).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn start_auto_sync(
    app: AppHandle,
    song_folder: String,
    title: String,
    artist: String,
    custom_lyrics: Option<String>,
    manual_offset_ms: Option<f64>,
) -> Result<AutoSyncResult, String> {
    let dir = PathBuf::from(&song_folder);
    if !dir.exists() {
        return Err(format!("Folder '{}' does not exist", song_folder));
    }

    let pipeline = AutoSyncPipeline::new();
    let app_clone = app.clone();

    pipeline
        .process_song(&dir, &title, &artist, custom_lyrics.as_deref(), manual_offset_ms, move |progress, msg| {
            let _ = app_clone.emit(
                "auto_sync_progress",
                serde_json::json!({
                    "progress": progress,
                    "message": msg,
                }),
            );
        })
        .await
        .map_err(|e| e.to_string())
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
    initial_mic_volume: Option<f32>,
    pitch_shift_semitones: Option<i32>,
) -> Result<MediaSessionInfo, String> {
    let mut player_lock = state.media_player.lock().await;
    if let Some(mut old) = player_lock.take() {
        old.stop().await;
    }

    // Stop standalone test monitor stream if active since AudioPlaybackEngine handles mix output
    if let Ok(mut test_stream) = state.test_monitor_stream.lock() {
        *test_stream = None;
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

    let mic_vol = initial_mic_volume.unwrap_or_else(|| {
        f32::from_bits(state.mic_playback_volume.load(std::sync::atomic::Ordering::Relaxed))
    });

    let is_muted = std::env::var("AURA_MUTE").map(|v| v == "1" || v == "true").unwrap_or(false)
        || std::env::args().any(|a| a == "--no-audio" || a == "--mute");
    let master_gain = if is_muted { 0.0 } else { 1.0 };

    let manager = MediaPlaybackManager::start_full(
        backing_path,
        vocals_path,
        resolved_video_path,
        videogap_ms,
        initial_vocal_volume.unwrap_or(if is_muted { 0.0 } else { 0.5 }),
        start_ms.unwrap_or(0.0),
        Some(Arc::clone(&state.speaker_reference)),
        Some(Arc::clone(&state.mic_monitor)),
        if is_muted { 0.0 } else { mic_vol },
        pitch_shift_semitones,
        Some(master_gain),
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
async fn set_media_master_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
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
fn get_mic_playback_volume(state: State<'_, AppState>) -> Result<f32, String> {
    Ok(f32::from_bits(state.mic_playback_volume.load(std::sync::atomic::Ordering::Relaxed)))
}

#[tauri::command]
async fn set_mic_playback_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    let clamped = volume.clamp(0.0, 3.0);
    state.mic_playback_volume.store(clamped.to_bits(), std::sync::atomic::Ordering::SeqCst);
    state.mic_monitor.set_master_volume(clamped);

    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.set_mic_volume(clamped);
    }
    Ok(())
}

#[tauri::command]
async fn set_media_mic_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    set_mic_playback_volume(state, volume).await
}

#[tauri::command]
async fn get_media_playback_state(state: State<'_, AppState>) -> Result<Option<PlaybackState>, String> {
    let lock = state.media_player.lock().await;
    Ok(lock.as_ref().map(|p| p.state()))
}

#[tauri::command]
fn get_echo_cancellation_settings(state: State<'_, AppState>) -> Result<EchoCancellerConfig, String> {
    state.echo_config.lock().map(|c| c.clone()).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_echo_cancellation_settings(
    state: State<'_, AppState>,
    config: EchoCancellerConfig,
) -> Result<(), String> {
    let mut cfg_lock = state.echo_config.lock().map_err(|e| e.to_string())?;
    *cfg_lock = config.clone();

    // Propagate to any active microphone streams
    if let Ok(mics) = state.active_mics.lock() {
        for stream in mics.values() {
            stream.update_echo_config(config.clone());
        }
    }
    Ok(())
}

#[tauri::command]
async fn run_room_echo_calibration(
    state: State<'_, AppState>,
    _mic_id: Option<String>,
) -> Result<EchoCalibrationResult, String> {
    let result = karaoke_audio::calibrate_room_acoustics(Arc::clone(&state.speaker_reference)).await;

    // Update stored echo configuration with calibrated values
    if let Ok(mut cfg) = state.echo_config.lock() {
        cfg.manual_delay_ms = Some(result.delay_ms);
        cfg.dynamic_gate_coupling = result.coupling_ratio.max(0.20);
    }

    Ok(result)
}

#[tauri::command]
fn get_vocal_fx_settings(state: State<'_, AppState>) -> Result<VocalFxConfig, String> {
    Ok(state.mic_monitor.vocal_fx_config())
}

#[tauri::command]
fn set_vocal_fx_settings(
    state: State<'_, AppState>,
    config: VocalFxConfig,
) -> Result<(), String> {
    state.mic_monitor.set_vocal_fx_config(config);
    Ok(())
}

#[cfg(debug_assertions)]
#[tauri::command]
fn record_voice_debug_sample(duration_seconds: Option<f32>) -> Result<String, String> {
    let dur = duration_seconds.unwrap_or(5.0);
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let path = cwd.join("debug_singing.wav");
    let path_str = path.to_string_lossy().to_string();
    karaoke_audio::start_voice_debug_recording(dur, &path_str)?;
    Ok(path_str)
}

#[cfg(debug_assertions)]
#[tauri::command]
fn save_pitch_debug_trace(trace_json: String) -> Result<String, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let path = cwd.join("debug_pitch_trace.json");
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
    pub plugins: Vec<PluginManifest>,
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
    let plugins = state.plugin_host.discover_plugins().await.unwrap_or_default();

    Ok(DebugState {
        active_mics: mics,
        playback_state,
        library_paths,
        library_song_count: scanned_songs.len(),
        plugins,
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

    let plugins_dir = get_default_plugins_dir();
    let initial_paths = load_saved_library_paths();

    let speaker_reference = Arc::new(SpeakerReferenceBuffer::new(44100, 2.0));
    let mic_monitor = Arc::new(MicMonitorHub::new(44100));
    let mic_playback_volume = Arc::new(std::sync::atomic::AtomicU32::new(0.80f32.to_bits()));

    let state = AppState {
        active_mics: Arc::new(Mutex::new(HashMap::new())),
        plugin_host: Arc::new(PluginHost::new(plugins_dir)),
        library_paths: Arc::new(Mutex::new(initial_paths)),
        media_player: Arc::new(tokio::sync::Mutex::new(None)),
        speaker_reference,
        echo_config: Arc::new(Mutex::new(EchoCancellerConfig::default())),
        mic_monitor,
        mic_playback_volume,
        test_monitor_stream: Arc::new(Mutex::new(None)),
    };

    let is_headless = std::env::args().any(|a| a == "--headless") || std::env::var("AURA_HEADLESS").map(|v| v == "1" || v == "true").unwrap_or(false);
    let is_muted = std::env::args().any(|a| a == "--no-audio" || a == "--mute") || std::env::var("AURA_MUTE").map(|v| v == "1" || v == "true").unwrap_or(false);

    if is_muted {
        // Mute master monitor and output gain
        state.mic_playback_volume.store(0.0f32.to_bits(), std::sync::atomic::Ordering::SeqCst);
        state.mic_monitor.set_master_volume(0.0);
    }

    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init());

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
            list_available_plugins,
            search_plugin,
            download_with_plugin,
            fetch_lrclib_lyrics,
            start_auto_sync,
            start_media_playback,
            pause_media_playback,
            resume_media_playback,
            seek_media_playback,
            stop_media_playback,
            get_runtime_flags,
            set_media_master_volume,
            set_media_vocal_volume,
            get_mic_playback_volume,
            set_mic_playback_volume,
            set_media_mic_volume,
            get_media_playback_state,
            get_echo_cancellation_settings,
            set_echo_cancellation_settings,
            run_room_echo_calibration,
            get_vocal_fx_settings,
            set_vocal_fx_settings,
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
        .run(tauri::generate_context!())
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
}
