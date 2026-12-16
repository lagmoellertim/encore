use crate::error::AppError;
use crate::mics::MicRegistry;
use crate::state::AppState;
use encore_core::{compute_get_ready_setup, GetReadySetup, GetReadySlot};
use encore_store::Store;
use tauri::State;

pub fn get_ready_setup_internal(
    store: &Store,
    mic_registry: &MicRegistry,
    song_id: &str,
) -> Result<GetReadySetup, AppError> {
    let song_record = store
        .get_song(song_id)
        .map_err(|e| AppError::internal(e.to_string()))?
        .ok_or_else(|| AppError::not_found(format!("Song '{}' not found", song_id)))?;

    let (song, _) = encore_core::ultrastar::import(&song_record.txt_path)
        .map_err(|e| AppError::parse(e.to_string()))?;

    let stored_slots = store
        .get_last_setup()
        .map_err(|e| AppError::internal(e.to_string()))?;

    let configured_mics: Vec<(u32, bool)> = mic_registry
        .list_mics()?
        .into_iter()
        .map(|m| (m.number, m.connected))
        .collect();

    let song_prefs = store
        .get_song_prefs(song_id)
        .map_err(|e| AppError::internal(e.to_string()))?;

    let last_key = song_prefs.map(|p| p.last_key);

    Ok(compute_get_ready_setup(
        &song,
        stored_slots.as_deref(),
        &configured_mics,
        last_key,
    ))
}

#[tauri::command(async)]
#[specta::specta]
pub fn get_ready_setup(
    state: State<'_, AppState>,
    song_id: String,
) -> Result<GetReadySetup, AppError> {
    measure_video_bars_ahead(&state.store, &song_id);
    get_ready_setup_internal(&state.store, &state.mic_registry, &song_id)
}

/// Measures the black bars baked into the song's video while Get Ready is up, so the Sing
/// screen has them for its first frame even on the song's first play. Kept, so later plays
/// skip this.
fn measure_video_bars_ahead(store: &Store, song_id: &str) {
    let Ok(Some(song)) = store.get_song(song_id) else {
        return;
    };
    let Some(video) = song.video_path.filter(|v| !v.contains("://")) else {
        return;
    };
    let Some(ffmpeg_bin) = encore_audio::ffmpeg_path() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        encore_audio::video_bars::measure_video_bars(&ffmpeg_bin, &video).await;
    });
}

#[tauri::command]
#[specta::specta]
pub fn setup_save(state: State<'_, AppState>, slots: Vec<GetReadySlot>) -> Result<(), AppError> {
    state
        .store
        .save_last_setup(&slots)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn names_list(state: State<'_, AppState>) -> Result<Vec<String>, AppError> {
    state
        .store
        .names_list()
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn names_add(state: State<'_, AppState>, name: String) -> Result<(), AppError> {
    state
        .store
        .names_add(&name)
        .map_err(|e| AppError::internal(e.to_string()))
}

/// Every name that has an emoji, with it: the emoji shows in the player's mic circle.
#[tauri::command]
#[specta::specta]
pub fn names_emojis(
    state: State<'_, AppState>,
) -> Result<std::collections::HashMap<String, String>, AppError> {
    state
        .store
        .names_emojis()
        .map(|list| list.into_iter().collect())
        .map_err(|e| AppError::internal(e.to_string()))
}

/// Gives a name its emoji, or takes it away (None).
#[tauri::command]
#[specta::specta]
pub fn names_set_emoji(
    state: State<'_, AppState>,
    name: String,
    emoji: Option<String>,
) -> Result<(), AppError> {
    state
        .store
        .names_set_emoji(&name, emoji.as_deref())
        .map_err(|e| AppError::internal(e.to_string()))
}

/// Takes a name off the name list (the name picker's Delete name).
#[tauri::command]
#[specta::specta]
pub fn names_remove(state: State<'_, AppState>, name: String) -> Result<(), AppError> {
    state
        .store
        .names_remove(&name)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn names_import(state: State<'_, AppState>, names: Vec<String>) -> Result<(), AppError> {
    state
        .store
        .names_import(&names)
        .map_err(|e| AppError::internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use encore_store::SongRecord;

    #[test]
    fn test_ac5_sing_session_start_key_and_get_ready_setup() {
        let store = Store::open_in_memory().unwrap();
        let mic_registry = MicRegistry::new(store.clone(), None);

        let temp_dir = std::env::temp_dir().join(format!("encore_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let txt_path = temp_dir.join("song.txt");
        let content = "\
#TITLE:AC5 Song
#ARTIST:AC5 Artist
#BPM:120
#GAP:0
: 0 4 60 Hello
- 4
E
";
        std::fs::write(&txt_path, content).unwrap();

        let song_id = "ac5_song_id".to_string();
        let song_record = SongRecord {
            id: song_id.clone(),
            notes_fingerprint: "fp_ac5".to_string(),
            meta_key: "AC5 Artist|AC5 Song||1".to_string(),
            folder: temp_dir.to_string_lossy().to_string(),
            txt_path: txt_path.to_string_lossy().to_string(),
            title: "AC5 Song".to_string(),
            artist: "AC5 Artist".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 10_000.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: temp_dir.join("song.mp3").to_string_lossy().to_string(),
            video_path: None,
            txt_mtime: 1000,
            added_at: 1000,
            broken_reason: None,
            status: encore_store::SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: None,
            sort_artist: None,
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };
        store.insert_song(&song_record).unwrap();

        // sing_session_start saves key shift -2
        store.save_song_key(&song_id, -2).unwrap();

        // Without finishing the song, get_ready_setup returns key -2 and last_key -2
        let setup = get_ready_setup_internal(&store, &mic_registry, &song_id).unwrap();
        assert_eq!(setup.key, -2);
        assert_eq!(setup.last_key, Some(-2));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
