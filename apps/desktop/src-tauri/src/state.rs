use crate::mics::MicRegistry;
use crate::singing::SingSession;
use crate::stems::StemsService;
use encore_audio::{AudioEngine, MediaPlaybackManager};
use encore_store::Store;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct AppState {
    pub mic_registry: Arc<MicRegistry>,
    pub library_paths: Arc<Mutex<Vec<PathBuf>>>,
    pub media_player: Arc<tokio::sync::Mutex<Option<MediaPlaybackManager>>>,
    pub audio_engine: Arc<AudioEngine>,
    pub store: Store,
    pub sing_session: Arc<parking_lot::Mutex<Option<SingSession>>>,
    pub session_results: Arc<
        parking_lot::Mutex<std::collections::HashMap<String, crate::singing::SingSessionResult>>,
    >,
    pub plugin_host: Arc<encore_plugins::PluginHost>,
    pub source_manager: Arc<encore_plugins::SourceManager>,
    pub download_manager: Arc<encore_plugins::DownloadManager>,
    pub stems_service: Arc<StemsService>,
    pub stems_controller: Arc<crate::commands::stems::StemsController>,
    /// Measures songs' loudness and gives playback their gain.
    pub loudness: Arc<crate::loudness::LoudnessService>,
    pub store_songs_cache: Arc<
        parking_lot::Mutex<std::collections::HashMap<(String, String), encore_plugins::StoreSong>>,
    >,
}

impl AppState {
    pub fn cache_store_songs(&self, songs: &[encore_plugins::StoreSong]) {
        let mut guard = self.store_songs_cache.lock();
        for s in songs {
            for v in &s.versions {
                guard.insert((s.source_id.clone(), v.result_id.clone()), s.clone());
            }
            guard.insert((s.source_id.clone(), s.key.clone()), s.clone());
        }
    }

    pub fn find_cached_song(
        &self,
        source_id: &str,
        result_id: &str,
    ) -> Option<encore_plugins::StoreSong> {
        let guard = self.store_songs_cache.lock();
        guard
            .get(&(source_id.to_string(), result_id.to_string()))
            .cloned()
    }
}
