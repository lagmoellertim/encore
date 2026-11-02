use karaoke_audio::{AudioEngine, MediaPlaybackManager, MicPitchStream};
use karaoke_store::Store;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct AppState {
    /// Open mic streams by mic id, each with the token returned by the start that opened it.
    pub active_mics: Arc<Mutex<HashMap<String, (u32, MicPitchStream)>>>,
    pub library_paths: Arc<Mutex<Vec<PathBuf>>>,
    pub media_player: Arc<tokio::sync::Mutex<Option<MediaPlaybackManager>>>,
    pub audio_engine: Arc<AudioEngine>,
    pub store: Store,
}
