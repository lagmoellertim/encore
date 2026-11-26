//! Live stems tracking for Sing with `stems_live` enabled.

use encore_audio::LiveStems;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Lowers the calling thread's OS scheduling priority so background separation
/// does not compete with real-time audio callback or pitch tracking threads.
///
/// On macOS `setpriority(PRIO_PROCESS, 0, ..)` changes the whole process, not the thread, which
/// would also slow the mic, pitch and output threads. There the thread's QoS class is lowered.
#[cfg(target_os = "macos")]
pub fn set_low_thread_priority() {
    // SAFETY: `pthread_set_qos_class_self_np` operates only on the calling thread with valid QoS constants.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn set_low_thread_priority() {
    // SAFETY: `setpriority(PRIO_PROCESS, 0, 10)` targets the calling thread on Linux with a valid nice value.
    unsafe {
        // On Linux the nice value is per thread (10 out of -20..=19).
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
