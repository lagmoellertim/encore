use crate::mics::MicRegistry;
use crate::singing::SingSession;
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
    pub session_results: Arc<parking_lot::Mutex<std::collections::HashMap<String, crate::singing::SingSessionResult>>>,
    pub plugin_host: Arc<encore_plugins::PluginHost>,
}
