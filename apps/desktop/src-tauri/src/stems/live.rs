//! Live stems tracking for Sing with `stems_live` enabled (doc-37 decisions 9 and 17).

use encore_audio::LiveStems;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Lowers the calling thread's OS scheduling priority so background separation
/// does not compete with real-time audio callback or pitch tracking threads.
#[cfg(unix)]
pub fn set_low_thread_priority() {
    unsafe {
        // Set nice value to a lower priority (10 out of -20..=19).
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
}

#[cfg(not(unix))]
pub fn set_low_thread_priority() {}

/// Tracks actively separating live stem sessions keyed by song ID and audio path.
#[derive(Default)]
pub struct LiveStemsRegistry {
    sessions: Mutex<HashMap<String, Arc<LiveStems>>>,
}

impl LiveStemsRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a live stem session for a song ID and its audio path.
    pub fn register(&self, song_id: &str, audio_path: &Path, live: Arc<LiveStems>) {
        let mut map = self.sessions.lock();
        map.insert(song_id.to_string(), Arc::clone(&live));
        map.insert(audio_path.to_string_lossy().to_string(), live);
    }

    /// Retrieves an active live stem session by song ID or audio path string.
    pub fn get(&self, key: &str) -> Option<Arc<LiveStems>> {
        let map = self.sessions.lock();
        if let Some(s) = map.get(key) {
            return Some(Arc::clone(s));
        }
        let key_path = Path::new(key);
        for (k, v) in map.iter() {
            if Path::new(k) == key_path {
                return Some(Arc::clone(v));
            }
        }
        None
    }

    /// Checks if a song has enough live stems ready for playback.
    pub fn is_ready(&self, key: &str, min_frames: usize) -> bool {
        self.get(key)
            .map(|live| live.is_ready_for_playback(min_frames))
            .unwrap_or(false)
    }

    /// Unregisters a live stem session.
    pub fn unregister(&self, song_id: &str, audio_path: Option<&Path>) {
        let mut map = self.sessions.lock();
        map.remove(song_id);
        if let Some(p) = audio_path {
            map.remove(&p.to_string_lossy().to_string());
        }
    }

    /// Clears all registered sessions.
    pub fn clear(&self) {
        self.sessions.lock().clear();
    }
}
