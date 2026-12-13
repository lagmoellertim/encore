use crate::error::AppError;
use crate::state::AppState;
use encore_audio::{MediaPlaybackManager, PlaybackState, UiSoundKind};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_specta::Event;

/// Mics are heard only while a song or Get Ready's Preview plays. The two are
/// kept apart, so a late `preview_stop` (Get Ready's cleanup can arrive after Sing has started its
/// song) can't mute a song that is playing.
static SONG_PLAYING: AtomicBool = AtomicBool::new(false);
static PREVIEW_PLAYING: AtomicBool = AtomicBool::new(false);

fn update_voice_mute(engine: &encore_audio::AudioEngine) {
    let playing = SONG_PLAYING.load(Ordering::SeqCst) || PREVIEW_PLAYING.load(Ordering::SeqCst);
    engine.set_voice_paused(!playing);
}

/// Whether a song is playing (Sing), so background work can wait.
pub fn song_playing() -> bool {
    SONG_PLAYING.load(Ordering::SeqCst)
}

fn set_song_playing(engine: &encore_audio::AudioEngine, playing: bool) {
    SONG_PLAYING.store(playing, Ordering::SeqCst);
    update_voice_mute(engine);
}

fn set_preview_playing(engine: &encore_audio::AudioEngine, playing: bool) {
    PREVIEW_PLAYING.store(playing, Ordering::SeqCst);
    update_voice_mute(engine);
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct MediaSessionInfo {
    pub video_stream_url: Option<String>,
    pub duration_ms: f64,
    /// True when the song plays as instrumental plus a separate vocal stem, so the guide vocal
    /// level can be changed. False when only the full mix plays.
    pub guide_vocal: bool,
}

/// Picks the music bus tracks for a song: `(backing, vocal stem)`.
///
/// The guide vocal can only be turned down when there is a vocal stem *and* an instrumental to
/// play under it. Otherwise the full mix plays alone: a vocal stem added on top of a mix that
/// already holds the vocals could be turned up, never off.
pub fn resolve_song_stems(
    full_mix: String,
    vocals: Option<&str>,
    instrumental: Option<&str>,
) -> (String, Option<String>) {
    use crate::library::{resolve_backing_file, resolve_path_case_insensitive, resolve_vocal_file};

    let Some(parent) = Path::new(&full_mix).parent().map(Path::to_path_buf) else {
        return (full_mix, None);
    };
    let differs = |a: &str, b: &str| Path::new(a) != Path::new(b);

    let Some(vocal) = resolve_vocal_file(&parent, vocals).filter(|v| differs(v, &full_mix)) else {
        return (full_mix, None);
    };

    let named = instrumental
        .and_then(|name| resolve_path_case_insensitive(&parent, name))
        .map(|p| p.to_string_lossy().to_string());
    // Without a named instrumental, only accept the conventional `instrumental.<ext>` file: the
    // general backing resolver falls back to any audio file in the folder.
    let conventional = || {
        resolve_backing_file(&parent, None, true).filter(|p| {
            Path::new(p)
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("instrumental"))
        })
    };
    match named
        .or_else(conventional)
        .filter(|i| differs(i, &full_mix) && differs(i, &vocal))
    {
        Some(inst) => (inst, Some(vocal)),
        None => (full_mix, None),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct RuntimeFlags {
    pub headless: bool,
    pub muted: bool,
}

#[tauri::command]
#[specta::specta]
#[allow(clippy::too_many_arguments)] // Tauri IPC command parameters.
pub async fn start_media_playback_inner(
    app: &AppHandle,
    state: &AppState,
    backing_path: String,
    vocals_path: Option<String>,
    video_path_or_url: Option<String>,
    videogap_ms: Option<f64>,
    initial_vocal_volume: Option<f32>,
    start_ms: Option<f64>,
    pitch_shift_semitones: Option<i32>,
    song_gain: f32,
) -> Result<MediaSessionInfo, AppError> {
    let mut player_lock = state.media_player.lock().await;
    if let Some(mut old) = player_lock.take() {
        old.stop().await;
    }
    set_song_playing(&state.audio_engine, true);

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

    let is_muted = std::env::var("ENCORE_MUTE")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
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
        song_gain,
    )
    .await
    .map_err(|e| AppError::internal(format!("Failed to start media playback: {:#}", e)))?;

    let guide_vocal = manager.params().vocals_path.is_some();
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
                let _ = s.emit(&app_handle);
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
        guide_vocal,
    })
}

#[tauri::command]
#[specta::specta]
#[allow(clippy::too_many_arguments)] // Tauri IPC command parameters.
pub async fn start_media_playback(
    app: AppHandle,
    state: State<'_, AppState>,
    backing_path: String,
    vocals_path: Option<String>,
    instrumental_path: Option<String>,
    video_path_or_url: Option<String>,
    videogap_ms: Option<f64>,
    initial_vocal_volume: Option<f32>,
    start_ms: Option<f64>,
    pitch_shift_semitones: Option<i32>,
) -> Result<MediaSessionInfo, AppError> {
    // A relative video name belongs to the song folder, which is the full mix's folder, not
    // necessarily the instrumental's (e.g. `#INSTRUMENTAL:stems/inst.ogg`).
    let video_path_or_url =
        video_path_or_url.map(
            |v| match Path::new(&backing_path).parent().map(|p| p.join(&v)) {
                Some(candidate)
                    if !v.contains("://") && !v.starts_with('/') && candidate.is_file() =>
                {
                    candidate.to_string_lossy().to_string()
                }
                _ => v,
            },
        );
    // The song's loudness is that of its full mix; the stems play at the same gain.
    let song_gain = state.loudness.gain_for(&backing_path);
    let (resolved_backing, resolved_vocals) = resolve_song_stems(
        backing_path.clone(),
        vocals_path.as_deref(),
        instrumental_path.as_deref(),
    );

    if resolved_vocals.is_some() {
        return start_media_playback_inner(
            &app,
            &state,
            resolved_backing,
            resolved_vocals,
            video_path_or_url,
            videogap_ms,
            initial_vocal_volume,
            start_ms,
            pitch_shift_semitones,
            song_gain,
        )
        .await;
    }

    // The song's live split may be paused (another song's split took its place). Bring it back
    // first and give it a moment to come up, so the song plays with the guide vocal that Get Ready
    // showed as ready.
    if !state.stems_service.live_ready_for_path(&backing_path)
        && state.stems_service.prepare_live_playback(&backing_path)
    {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while !state.stems_service.live_ready_for_path(&backing_path)
            && std::time::Instant::now() < deadline
        {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        tracing::info!(
            song = %backing_path,
            ready = state.stems_service.live_ready_for_path(&backing_path),
            "playback waited for its paused live split"
        );
    }

    // If split files are not on disk yet, play the live stems, but only when the split can stay
    // ahead to the end of the song (`live_ready_for_path`, the rule Get Ready uses too).
    if let Some(live) = state
        .stems_service
        .get_live_stems(&backing_path)
        .filter(|_| state.stems_service.live_ready_for_path(&backing_path))
    {
        {
            let split_frames = live.coverage.covered_frames();
            tracing::info!(
                song = %backing_path,
                split_frames,
                total_frames = live.total_frames,
                split_s = split_frames as f64 / live.sample_rate as f64,
                total_s = live.total_frames as f64 / live.sample_rate as f64,
                pitch_shift_semitones = pitch_shift_semitones.unwrap_or(0),
                "playback starts from live stems (split still running)"
            );
            let mut player_lock = state.media_player.lock().await;
            if let Some(mut old) = player_lock.take() {
                old.stop().await;
            }
            // The mics are heard while the song plays, as on the other start path.
            set_song_playing(&state.audio_engine, true);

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

            let is_muted = std::env::var("ENCORE_MUTE")
                .map(|v| v == "1" || v == "true")
                .unwrap_or(false)
                || std::env::args().any(|a| a == "--no-audio" || a == "--mute");

            let manager = MediaPlaybackManager::start_live(
                Arc::clone(&state.audio_engine),
                (*live).clone(),
                backing_path,
                resolved_video_path,
                videogap_ms,
                initial_vocal_volume.unwrap_or(if is_muted { 0.0 } else { 0.5 }),
                start_ms.unwrap_or(0.0),
                pitch_shift_semitones,
                song_gain,
            )
            .await
            .map_err(|e| {
                AppError::internal(format!("Failed to start live media playback: {:#}", e))
            })?;

            let guide_vocal = true;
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
                        let _ = s.emit(&app_handle);
                        if s.finished {
                            break;
                        }
                    } else {
                        break;
                    }
                }
            });

            return Ok(MediaSessionInfo {
                video_stream_url,
                duration_ms,
                guide_vocal,
            });
        }
    }

    // No stem files and no usable live split: the full mix plays. Say why, so a song that should
    // have had a guide vocal can be traced.
    tracing::info!(
        song = %backing_path,
        live_split_registered = state.stems_service.get_live_stems(&backing_path).is_some(),
        live_split_ready = state.stems_service.live_ready_for_path(&backing_path),
        "playback starts with the full mix (no stem files, no live split ready)"
    );

    start_media_playback_inner(
        &app,
        &state,
        resolved_backing,
        resolved_vocals,
        video_path_or_url,
        videogap_ms,
        initial_vocal_volume,
        start_ms,
        pitch_shift_semitones,
        song_gain,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn pause_media_playback(state: State<'_, AppState>) -> Result<(), AppError> {
    set_song_playing(&state.audio_engine, false);
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.pause();
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn resume_media_playback(state: State<'_, AppState>) -> Result<(), AppError> {
    set_song_playing(&state.audio_engine, true);
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.play();
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn seek_media_playback(
    state: State<'_, AppState>,
    position_ms: f64,
) -> Result<(), AppError> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player
            .seek(position_ms)
            .await
            .map_err(|e| AppError::internal(e.to_string()))?;
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn stop_media_playback(state: State<'_, AppState>) -> Result<(), AppError> {
    set_song_playing(&state.audio_engine, false);
    let mut lock = state.media_player.lock().await;
    if let Some(mut player) = lock.take() {
        player.stop().await;
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn get_runtime_flags() -> RuntimeFlags {
    let is_headless = crate::window::is_headless();
    let is_muted = std::env::args().any(|a| a == "--no-audio" || a == "--mute")
        || std::env::var("ENCORE_MUTE")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);

    RuntimeFlags {
        headless: is_headless,
        muted: is_muted,
    }
}

// `async` keeps it off the main thread, because it can decode a whole song.
#[tauri::command(async)]
#[specta::specta]
pub fn preview_play(
    state: State<'_, AppState>,
    audio_path: String,
    vocals_path: Option<String>,
    instrumental_path: Option<String>,
    start_ms: Option<f64>,
    key_shift: Option<i32>,
    vocal_volume: Option<f32>,
) -> Result<(), AppError> {
    let key = key_shift.unwrap_or(0);
    if !(-6..=6).contains(&key) {
        return Err(AppError::invalid_argument(format!(
            "key_shift must be between -6 and +6 semitones, got {}",
            key
        )));
    }
    // The same tracks Sing plays: instrumental plus the vocal stem when both exist (so the guide
    // vocal level is heard), otherwise the full mix alone.
    // Previews play at the level of the songs: the full mix's loudness, for the stems too.
    let song_gain = state.loudness.gain_for(&audio_path);
    let (backing, vocals) = resolve_song_stems(
        audio_path,
        vocals_path.as_deref(),
        instrumental_path.as_deref(),
    );
    state
        .audio_engine
        .preview_play_with_gain(
            backing,
            vocals,
            start_ms,
            key_shift,
            vocal_volume,
            song_gain,
        )
        .map_err(|e| AppError::internal(e.to_string()))?;
    // The mics are heard while the Preview plays.
    set_preview_playing(&state.audio_engine, true);
    Ok(())
}

/// True when the song has split stems (a vocal stem and an instrumental), so its guide vocal level
/// can be changed. Uses the same rule as Sing and the Get Ready preview (`resolve_song_stems`).
#[tauri::command]
#[specta::specta]
pub fn song_has_guide_vocal(
    state: State<'_, AppState>,
    audio_path: String,
    vocals_path: Option<String>,
    instrumental_path: Option<String>,
) -> bool {
    if resolve_song_stems(
        audio_path.clone(),
        vocals_path.as_deref(),
        instrumental_path.as_deref(),
    )
    .1
    .is_some()
    {
        return true;
    }
    state.stems_service.live_ready_for_path(&audio_path)
}

// `async` for the same reason as `preview_play`.
#[tauri::command(async)]
#[specta::specta]
pub fn preview_set_key(state: State<'_, AppState>, key_shift: i32) -> Result<(), AppError> {
    if !(-6..=6).contains(&key_shift) {
        return Err(AppError::invalid_argument(format!(
            "key_shift must be between -6 and +6 semitones, got {}",
            key_shift
        )));
    }
    state
        .audio_engine
        .preview_set_key(key_shift)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn preview_set_vocal_volume(state: State<'_, AppState>, volume: f32) -> Result<(), AppError> {
    state.audio_engine.preview_set_vocal_volume(volume);
    Ok(())
}

/// Where the playing preview is in its song, as heard now, in ms; null when no preview plays.
#[tauri::command]
#[specta::specta]
pub fn preview_position(state: State<'_, AppState>) -> Option<f64> {
    state.audio_engine.preview_position_ms()
}

#[tauri::command]
#[specta::specta]
pub fn preview_stop(state: State<'_, AppState>) -> Result<(), AppError> {
    set_preview_playing(&state.audio_engine, false);
    state.audio_engine.preview_stop();
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn ui_sound(state: State<'_, AppState>, kind: UiSoundKind) -> Result<(), AppError> {
    state.audio_engine.play_ui_sound(kind);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_media_master_volume(
    state: State<'_, AppState>,
    volume: f32,
) -> Result<(), AppError> {
    state.audio_engine.set_master_gain(volume);
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.set_master_gain(volume);
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_media_vocal_volume(
    state: State<'_, AppState>,
    volume: f32,
) -> Result<(), AppError> {
    let lock = state.media_player.lock().await;
    if let Some(player) = lock.as_ref() {
        player.set_vocal_volume(volume);
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn get_media_playback_state(
    state: State<'_, AppState>,
) -> Result<Option<PlaybackState>, AppError> {
    let lock = state.media_player.lock().await;
    Ok(lock.as_ref().map(|p| p.state()))
}

#[cfg(test)]
mod tests {
    use super::resolve_song_stems;
    use std::path::PathBuf;

    #[test]
    fn a_late_preview_stop_does_not_mute_a_playing_song() {
        let engine = encore_audio::AudioEngine::new_offline(48_000, None);
        engine.set_voice_paused(true);
        // Get Ready: Preview on, voices heard.
        super::set_preview_playing(&engine, true);
        assert!(!engine.is_voice_paused());
        // Sing starts its song, then Get Ready's cleanup stops the Preview late.
        super::set_song_playing(&engine, true);
        super::set_preview_playing(&engine, false);
        assert!(
            !engine.is_voice_paused(),
            "the song is playing, so voices stay on"
        );
        // Pause mutes; resume unmutes; stop mutes.
        super::set_song_playing(&engine, false);
        assert!(engine.is_voice_paused());
        super::set_song_playing(&engine, true);
        assert!(!engine.is_voice_paused());
        super::set_song_playing(&engine, false);
        assert!(engine.is_voice_paused(), "nothing playing, voices muted");
    }

    fn song_dir(name: &str, files: &[&str]) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("encore-stems-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in files {
            let path = dir.join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        dir
    }

    fn s(dir: &std::path::Path, f: &str) -> String {
        dir.join(f).to_string_lossy().to_string()
    }

    #[test]
    fn plays_instrumental_under_the_vocal_stem() {
        let dir = song_dir("both", &["song.mp3", "vocals.mp3", "instrumental.mp3"]);
        let (backing, vocals) = resolve_song_stems(s(&dir, "song.mp3"), Some("vocals.mp3"), None);
        assert_eq!(backing, s(&dir, "instrumental.mp3"));
        assert_eq!(vocals, Some(s(&dir, "vocals.mp3")));
    }

    #[test]
    fn uses_the_named_instrumental() {
        let dir = song_dir("named", &["song.mp3", "v.ogg", "stems/inst.ogg"]);
        let (backing, vocals) =
            resolve_song_stems(s(&dir, "song.mp3"), Some("v.ogg"), Some("stems/inst.ogg"));
        assert_eq!(backing, s(&dir, "stems/inst.ogg"));
        assert_eq!(vocals, Some(s(&dir, "v.ogg")));
    }

    #[test]
    fn full_mix_alone_without_an_instrumental() {
        let dir = song_dir("noinst", &["song.mp3", "vocals.mp3", "preview.mp3"]);
        let (backing, vocals) = resolve_song_stems(s(&dir, "song.mp3"), Some("vocals.mp3"), None);
        assert_eq!(backing, s(&dir, "song.mp3"));
        assert_eq!(vocals, None);
    }

    #[test]
    fn full_mix_is_never_its_own_vocal_stem() {
        let dir = song_dir("same", &["song.mp3", "instrumental.mp3"]);
        let full = s(&dir, "song.mp3");
        let (backing, vocals) = resolve_song_stems(full.clone(), Some(&full), None);
        assert_eq!(backing, full);
        assert_eq!(vocals, None);
    }
}
