//! Loudness normalization in the host: measures every song's audio file once, in the background,
//! and gives playback the gain that plays a song at the music target (`encore_audio::loudness`).
//!
//! One worker thread measures files that have no measurement yet, newest songs first, and waits
//! while a song plays so it never competes with singing. A song played before it is measured gets
//! the fixed unmeasured gain and is measured next.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use encore_audio::loudness::{Loudness, UNMEASURED_SONG_GAIN};
use encore_store::{AudioLoudnessRecord, Store};
use parking_lot::{Condvar, Mutex};

/// How often the idle worker looks for new songs, besides being woken after a scan or a play.
const IDLE_POLL: Duration = Duration::from_secs(60);
/// How long the worker waits before it looks again while a song is playing.
const BUSY_WAIT: Duration = Duration::from_secs(2);
/// Pause between two files, so a first pass over a large library stays in the background.
const BETWEEN_FILES: Duration = Duration::from_millis(150);

pub struct LoudnessService {
    store: Store,
    /// Files to measure before the rest: songs that were just played or previewed unmeasured.
    priority: Mutex<VecDeque<String>>,
    wake_flag: Mutex<bool>,
    wake: Condvar,
}

/// Size and modification time (Unix seconds) of a file, which tell whether it changed since it was
/// measured.
fn file_stamp(path: &Path) -> Option<(i64, i64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    Some((meta.len() as i64, mtime))
}

impl LoudnessService {
    /// Starts the background worker.
    pub fn start(store: Store) -> Arc<Self> {
        let service = Arc::new(Self {
            store,
            priority: Mutex::new(VecDeque::new()),
            wake_flag: Mutex::new(false),
            wake: Condvar::new(),
        });
        let worker = Arc::clone(&service);
        if let Err(e) = std::thread::Builder::new()
            .name("loudness".into())
            .spawn(move || worker.run())
        {
            tracing::warn!("Could not start the loudness worker: {e}");
        }
        service
    }

    /// Wakes the worker, after a library scan or an import added songs.
    pub fn wake(&self) {
        *self.wake_flag.lock() = true;
        self.wake.notify_one();
    }

    /// The gain that plays the song whose full mix is `audio_path` at the music target. Use the
    /// full mix even when the stems play: they are the same song at the same level.
    ///
    /// A file that has not been measured, or changed since, gets the unmeasured gain now and is
    /// measured next.
    pub fn gain_for(&self, audio_path: &str) -> f32 {
        match self.stored_gain(audio_path) {
            Some(gain) => gain,
            None => {
                if Path::new(audio_path).is_file() {
                    self.priority.lock().push_back(audio_path.to_string());
                    self.wake();
                }
                UNMEASURED_SONG_GAIN
            }
        }
    }

    /// The gain for a short clip, such as a Get Songs sample of a song not downloaded yet. A clip
    /// that has not been measured is measured now, which takes a fraction of a second for 30 s of
    /// audio, so it plays at the level of the songs from its first play. Blocks: call it off the
    /// async runtime.
    ///
    /// The clip is brought to the target itself, not the song it comes from: a clip of a calm
    /// part plays as loud as one of the chorus, which is what browsing needs.
    pub fn gain_for_clip(&self, clip_path: &str) -> f32 {
        if let Some(gain) = self.stored_gain(clip_path) {
            return gain;
        }
        self.measure(clip_path);
        self.stored_gain(clip_path).unwrap_or(UNMEASURED_SONG_GAIN)
    }

    /// The gain from the stored measurement of `path`, `None` when it has none for the file as it
    /// is now.
    fn stored_gain(&self, path: &str) -> Option<f32> {
        let (size, mtime) = file_stamp(Path::new(path))?;
        match self.store.get_audio_loudness(path) {
            Ok(Some(rec)) if rec.matches(size, mtime) => {
                let gain = Loudness {
                    integrated_lufs: rec.integrated_lufs,
                    true_peak_dbtp: rec.true_peak_dbtp.unwrap_or(f64::NEG_INFINITY),
                }
                .song_gain();
                tracing::debug!(
                    song = path,
                    lufs = rec.integrated_lufs,
                    true_peak = rec.true_peak_dbtp,
                    gain_db = 20.0 * gain.log10(),
                    "song loudness gain"
                );
                Some(gain)
            }
            Ok(_) => None,
            Err(e) => {
                tracing::warn!("Could not read the loudness of {path}: {e}");
                None
            }
        }
    }

    fn wait(&self, timeout: Duration) {
        let mut flag = self.wake_flag.lock();
        if !*flag {
            self.wake.wait_for(&mut flag, timeout);
        }
        *flag = false;
    }

    fn next_path(&self) -> Option<String> {
        if let Some(p) = self.priority.lock().pop_front() {
            return Some(p);
        }
        match self.store.audio_paths_to_measure(1) {
            Ok(mut paths) => paths.pop(),
            Err(e) => {
                tracing::warn!("Could not list songs to measure: {e}");
                None
            }
        }
    }

    fn run(&self) {
        let mut measured_in_pass = 0u32;
        loop {
            if crate::commands::playback::song_playing() {
                self.wait(BUSY_WAIT);
                continue;
            }
            let Some(path) = self.next_path() else {
                if measured_in_pass > 0 {
                    tracing::info!(files = measured_in_pass, "loudness: library measured");
                    measured_in_pass = 0;
                }
                self.wait(IDLE_POLL);
                continue;
            };
            self.measure(&path);
            measured_in_pass += 1;
            std::thread::sleep(BETWEEN_FILES);
        }
    }

    fn measure(&self, path: &str) {
        let stamp = file_stamp(Path::new(path));
        // Skip a priority entry that another pass measured meanwhile.
        if let (Some((size, mtime)), Ok(Some(rec))) = (stamp, self.store.get_audio_loudness(path)) {
            if rec.matches(size, mtime) {
                return;
            }
        }
        let started = std::time::Instant::now();
        let (size, mtime) = stamp.unwrap_or((0, 0));
        let measured = encore_audio::loudness::measure_file(path);
        let (lufs, peak) = match &measured {
            Ok(m) => (
                m.integrated_lufs,
                m.true_peak_dbtp.is_finite().then_some(m.true_peak_dbtp),
            ),
            Err(e) => {
                tracing::info!(song = path, "loudness: could not measure: {e:#}");
                (None, None)
            }
        };
        tracing::debug!(
            song = path,
            lufs,
            true_peak = peak,
            ms = started.elapsed().as_millis() as u64,
            "loudness measured"
        );
        let record = AudioLoudnessRecord {
            path: path.to_string(),
            size,
            mtime,
            integrated_lufs: lufs,
            true_peak_dbtp: peak,
            measured_at: encore_store::stems::now_unix_seconds(),
        };
        if let Err(e) = self.store.put_audio_loudness(&record) {
            tracing::warn!("Could not store the loudness of {path}: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_is_measured_on_its_first_play_and_lands_on_the_target() {
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("sample.wav");
        // A loud 10 s clip: a full-scale-ish sine, about -3 LUFS.
        let sr = 44_100u32;
        let samples: Vec<f32> = (0..sr as usize * 10)
            .flat_map(|i| {
                let s = 0.9 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sr as f32).sin();
                [s, s]
            })
            .collect();
        encore_audio::write_wav_stereo(&clip, &samples, sr).unwrap();
        let clip = clip.to_string_lossy().to_string();

        let store = Store::open_in_memory().unwrap();
        let service = LoudnessService::start(store.clone());
        let gain = service.gain_for_clip(&clip);
        let rec = store.get_audio_loudness(&clip).unwrap().expect("stored");
        let lufs = rec.integrated_lufs.unwrap();
        let played = lufs + 20.0 * (gain as f64).log10();
        assert!(
            (played - encore_audio::loudness::MUSIC_TARGET_LUFS).abs() < 0.1,
            "clip at {lufs:.2} LUFS plays at {played:.2} LUFS"
        );
        // The second play reads the stored measurement.
        assert_eq!(service.gain_for_clip(&clip), gain);
    }
}
