//! Single-worker background stem splitting queue (`StemsService`), pause rules, `ready_in_s`
//! estimation, and broadcast change notifications.

use crate::stems::live::LiveStemsRegistry;
use crate::stems::partial::{self, PartialMeta};
use crate::stems::power::{PowerMonitor, PowerStatus, BATTERY_POLL_INTERVAL};
use crate::stems::write::{
    probe_folder_writable, remove_generated_stems_for_song, txt_has_vocals_tag,
    write_stems_to_song_folder, WriteStemsError,
};
use encore_stems::providers::{available_options, resolve_run_on, Provider, RunOn, Speed};
use encore_stems::{ModelEntry, ModelStore, SeparateOptions, SAMPLE_RATE};
use encore_store::{
    Settings, SettingsPatch, SongRecord, SongStatus, StemLibraryCounts, StemsMode, StemsRunOn,
    StemsSpeed, Store,
};
use parking_lot::{Condvar, Mutex};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;
use tokio::sync::broadcast;

/// Number of unsplit songs fetched from the store per page (never loads the entire library).
const STORE_PAGE_SIZE: u32 = 50;

/// Duration of the first finalized audio window in seconds.
pub const FIRST_WINDOW_S: f64 = 8.0;

/// Expected seconds from a job's start to its first separated audio before it has been measured.
const DEFAULT_FIRST_CHUNK_S: f64 = 10.0;

/// Audio of one model chunk, in seconds, before a chunk has been measured: the default
/// Roformer stride (the families share the chunking of the Roformer default).
const DEFAULT_CHUNK_AUDIO_S: f64 =
    encore_stems::separate::ROFORMER_DEFAULT_STRIDE as f64 / SAMPLE_RATE as f64;

/// Weight of the newest sample in the exponential moving averages of [`StartupTimes`].
const STARTUP_EMA_WEIGHT: f64 = 0.5;

/// Key of a kept model session: the model, the provider it runs on and the Speed (thread count).
type SessionKey = (String, Provider, StemsSpeed);

/// Context read on each side of a live segment. It is dropped after separation; it keeps the
/// model's own edges away from the joins, which are crossfaded in `LiveStems::write_segment`.
const LIVE_SEGMENT_CONTEXT_FRAMES: usize = 2 * SAMPLE_RATE as usize;

/// Length of one live separation segment: a whole number of coverage blocks, about 30 s.
const LIVE_SEGMENT_FRAMES: usize = encore_audio::COVERAGE_BLOCK_FRAMES * 323;

/// How far ahead of an uncovered playhead a live split starts (after a seek, or when it fell
/// behind). The split then gets ahead of the playhead instead of chasing it at 1x.
const LIVE_LEAD_FRAMES: usize = 12 * SAMPLE_RATE as usize;

/// Slack before a segment's span within which normal playback is not a seek.
const LIVE_SEEK_SLACK_FRAMES: usize = 3 * SAMPLE_RATE as usize;

/// Why the stems queue is paused, if it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum PausedReason {
    /// No model is selected (`stems_model` is `None`) or the selected model is not downloaded.
    NoModel,
    /// Sing is on screen and `stems_live` is `false`.
    Singing,
    /// Running on battery and `stems_pause_on_battery` is `true`.
    Battery,
    /// A model speed test is running. The split it stopped keeps its work and
    /// continues when the test ends.
    SpeedTest,
}

/// Snapshot of the song currently being split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CurrentSplitJob {
    pub song_id: String,
    pub title: String,
    pub artist: String,
    /// Normalized progress in `0.0..=1.0`.
    pub progress: f32,
    /// Song audio duration in seconds.
    pub duration_s: f64,
}

/// Queue status snapshot for Settings › Audio › Vocal splitting and events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StemsQueueStatus {
    /// The song currently being split, if any.
    pub current: Option<CurrentSplitJob>,
    /// Number of songs waiting behind `current` in the queue.
    pub waiting_count: u32,
    /// Estimated wall-clock seconds left to split `current` and all waiting songs.
    pub time_left_s: u32,
    /// Why splitting is paused, if it is.
    pub paused: Option<PausedReason>,
    /// Count of active library songs with a guide vocal (own or generated) out of total active songs.
    pub library: StemLibraryCounts,
    /// Current machine battery / power state.
    pub power: PowerStatus,
}

/// Per-song stems state for Get Ready.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SongStemsState {
    /// No model chosen, song folder is read-only (`stems_skipped`), or song has its own `#VOCALS`.
    None,
    /// Song has guide vocals ready to play.
    Ready,
    /// Song is waiting in the queue or currently being split.
    Waiting {
        /// Estimated wall-clock seconds until the song can start with a guide vocal.
        ready_in_s: u32,
        /// True when queued explicitly by hand (e.g., *Split vocals* with mode Off).
        split_by_hand: bool,
    },
    /// Song is eligible for splitting, but not queued (e.g., mode Off before *Split vocals*).
    NotQueued,
}

/// Summary of stems generated by the app (for *Remove guide vocals* and *Split again* dialogs).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedStemsSummary {
    pub songs: u32,
    pub bytes: u64,
    /// Model id if all generated songs share the same model, or the most common model id.
    pub primary_model_id: Option<String>,
}

/// Outcome of [`StemsService::remove_generated`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RemoveGeneratedResult {
    pub songs_removed: u32,
    pub bytes_freed: u64,
    pub mode_changed_to_picked_and_new: bool,
}

/// Events published by [`StemsService`] on its broadcast channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StemsEvent {
    QueueChanged(StemsQueueStatus),
    SongChanged {
        song_id: String,
        state: SongStemsState,
    },
}

/// Computes how many seconds of song audio must be separated before the song can start with a
/// guide vocal:
/// - `live == false`: the full song (`duration_s`).
/// - `live == true` and `speed >= 1.1`: the first window (`first_window_s.min(duration_s)`).
/// - `live == true` and `speed < 1.1`: `duration_s * (1.0 - speed) + 0.10 * duration_s`,
///   clamped to `[first_window_s.min(duration_s), duration_s]`.
pub fn target_done_s(duration_s: f64, speed: f64, live: bool, first_window_s: f64) -> f64 {
    let duration_s = duration_s.max(0.0);
    if duration_s == 0.0 {
        return 0.0;
    }
    if !live {
        return duration_s;
    }
    let window = first_window_s.max(0.0).min(duration_s);
    if speed >= 1.1 {
        window
    } else {
        let clamped_speed = speed.max(0.0);
        let head_start = duration_s * (1.0 - clamped_speed) + 0.10 * duration_s;
        head_start.clamp(window, duration_s)
    }
}

/// Raw floating-point wall-clock seconds until a song reaches [`target_done_s`].
pub fn estimate_ready_in_s_f64(
    duration_s: f64,
    done_s: f64,
    speed: f64,
    live: bool,
    first_window_s: f64,
) -> f64 {
    let eff_speed = if speed.is_finite() && speed > 0.0 {
        speed
    } else {
        1.0
    };
    let target = target_done_s(duration_s, eff_speed, live, first_window_s);
    let remaining_audio = (target - done_s.max(0.0)).max(0.0);
    remaining_audio / eff_speed
}

/// Rounded-up wall-clock seconds (`ready_in_s`) until a song can start with a guide vocal.
pub fn estimate_ready_in_s(
    duration_s: f64,
    done_s: f64,
    speed: f64,
    live: bool,
    first_window_s: f64,
) -> u32 {
    estimate_ready_in_s_f64(duration_s, done_s, speed, live, first_window_s)
        .ceil()
        .max(0.0) as u32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JobOrigin {
    SingingLive,
    Held { split_by_hand: bool },
    NewSong,
    StoreAuto,
    Resplit,
}

#[derive(Debug, Clone)]
struct HeldEntry {
    song_id: String,
    split_by_hand: bool,
}

struct ActiveJob {
    song_id: String,
    title: String,
    artist: String,
    duration_s: f64,
    done_s: f64,
    progress: f32,
    model_id: String,
    run_on: StemsRunOn,
    speed_preset: StemsSpeed,
    origin: JobOrigin,
    cancel: Arc<AtomicBool>,
    /// Set once the job's audio file is resolved (live playback looks jobs up by this path).
    audio_path: Option<PathBuf>,
    /// Cancelled because another song went to the front of the queue (Get Ready), not because
    /// of pause rules. It goes back right behind that song.
    preempted: bool,
    /// Where a live split starts, in seconds: the landing point of the song's intro (0 when there
    /// is no intro over 10 s, or the job is not live). The ready estimate counts from here.
    live_start_s: f64,
    /// When the job started, and when it last reported progress: the wait shown on Get Ready
    /// counts down between chunks instead of repeating the same estimate.
    started_at: Instant,
    last_progress_at: Instant,
    /// The job's buffers are registered for playback (a live split). A job that started without
    /// Split while singing isn't, until it restarts as a live one.
    playable_live: bool,
    /// Claimed as a live split (Split while singing on, and the Get Ready or sung song): it counts
    /// as live from the start, before its buffers are registered for playback.
    will_be_live: bool,
    /// The last chunk out of the model: how much audio it added and how long it took. Coverage
    /// grows a whole chunk at a time, so the wait is counted in chunks.
    last_chunk_audio_s: f64,
    last_chunk_wall_s: f64,
    /// Chunks out of the model since the job started (a resumed job counts from its own start).
    chunks_seen: u32,
    /// When the model session was ready for this job (the first chunk is timed from here).
    ready_at: Option<Instant>,
}

/// Exponential moving averages of what a job spends before its first audio, in seconds (0 until
/// measured). Measured in `run_single_job`; they make the wait shown on Get Ready realistic.
#[derive(Debug, Clone, Copy, Default)]
struct StartupTimes {
    /// Decoding the song's audio for a fresh split.
    decode_s: f64,
    /// Loading kept partial work from disk (0 when it came from memory).
    partial_load_s: f64,
    /// Opening a model session (0 when a kept session was reused).
    session_open_s: f64,
    /// From the model session being ready to the first chunk out of the model.
    first_chunk_s: f64,
}

impl StartupTimes {
    fn ema(old: f64, new: f64) -> f64 {
        if old > 0.0 {
            (1.0 - STARTUP_EMA_WEIGHT) * old + STARTUP_EMA_WEIGHT * new
        } else {
            new
        }
    }
}

/// The partial work of the most recently stopped split, kept in memory with its live buffers and
/// decoded mix, so the song resumes without a disk read. Disk stays the source of truth.
#[derive(Clone)]
struct MemoryPartial {
    song_id: String,
    model_id: String,
    audio_path: PathBuf,
    /// Size and modification time of the audio file when the split stopped.
    fingerprint: (u64, i64),
    live: Arc<encore_audio::LiveStems>,
    mix: Arc<[Vec<f32>; 2]>,
}

/// The wait deadline of one song on Get Ready, with the settings it was counted under: a change of
/// Speed or Split while singing counts it again.
#[derive(Debug, Clone, Copy)]
struct ReadyDeadline {
    at: Instant,
    speed: f64,
    live: bool,
}

/// A model session kept open between jobs, with the key it was opened for.
struct CachedSession {
    key: SessionKey,
    opened: encore_stems::separate::OpenedModel,
    since: Instant,
}

/// How long an open model waits for the next job. It holds gigabytes, so it doesn't stay for good.
const SESSION_KEEP: std::time::Duration = std::time::Duration::from_secs(20);

struct QueueState {
    held_queue: VecDeque<HeldEntry>,
    new_songs: VecDeque<String>,
    resplit_queue: VecDeque<String>,
    /// Songs that failed decoding or separation with a non-permission error during this session.
    failed_songs: HashSet<String>,
    active: Option<ActiveJob>,
    sing_on_screen: bool,
    singing_song_id: Option<String>,
    /// The song last opened on Get Ready: the battery pause lets it split (see
    /// [`StemsServiceInner::battery_exempt_next`]), since it is about to be sung.
    battery_exempt: Option<String>,
    power: PowerStatus,
    last_power_poll: Instant,
    removing_generated: bool,
    /// A model speed test is running: no split starts, and the running one is stopped.
    speed_test_running: bool,
    shutdown: bool,
}

struct StemsServiceInner {
    store: Store,
    models: Arc<ModelStore>,
    cache_dir: PathBuf,
    power_monitor: Arc<dyn PowerMonitor>,
    state: Mutex<QueueState>,
    pub live_registry: Arc<LiveStemsRegistry>,
    /// What a job spends before its first audio (see [`StartupTimes`]).
    startup: Mutex<StartupTimes>,
    /// Serializes reads and writes of the partial work folder (see [`partial`]). Never held
    /// together with `state`.
    partial_io: Mutex<()>,
    /// Background saves of stopped splits, by song. A save of a song is joined before that
    /// song's entry is read, changed or deleted.
    pending_saves: Mutex<HashMap<String, JoinHandle<()>>>,
    /// The most recently stopped split's partial work, in memory (see [`MemoryPartial`]).
    memory_partial: Mutex<Option<MemoryPartial>>,
    /// The model session kept open for the next job (see [`CachedSession`]).
    session_cache: Mutex<Option<CachedSession>>,
    /// Wait deadlines shown on Get Ready, per song. A deadline only moves with new information
    /// (a chunk, a new hold, a changed setting), so the countdown does not jump between reads.
    ready_deadlines: Mutex<HashMap<String, ReadyDeadline>>,
    /// Jobs that resumed their partial work from memory instead of disk (tests check this).
    memory_resumes: AtomicUsize,
    /// Size limit of the partial work folder in bytes (see [`partial::PARTIAL_CAP_BYTES`]).
    partial_cap_bytes: AtomicU64,
    /// Where a live split of each song starts, in seconds (see [`live_start_frame_for`]).
    live_start_cache: Mutex<HashMap<String, f64>>,
    /// Model sessions opened for live splits: one per job.
    live_session_opens: std::sync::atomic::AtomicUsize,
    wake: Condvar,
    worker_idle: Condvar,
    tx_events: broadcast::Sender<StemsEvent>,
}

/// Background stem separation queue and state owner.
///
/// Runs a single worker thread that processes at most one song at a time, honoring priority order,
/// pause rules (Sing without `stems_live`, battery when `stems_pause_on_battery`, no model),
/// read-only folder skipping, resplitting, and generated-stem removal.
#[derive(Clone)]
pub struct StemsService {
    inner: Arc<StemsServiceInner>,
    worker: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl StemsService {
    /// Creates and starts a new [`StemsService`] with its single dedicated worker thread.
    pub fn new(
        store: Store,
        models: Arc<ModelStore>,
        cache_dir: PathBuf,
        power_monitor: Arc<dyn PowerMonitor>,
    ) -> Self {
        let initial_power = power_monitor.sample();
        let (tx_events, _) = broadcast::channel(256);
        let live_registry = Arc::new(LiveStemsRegistry::new());

        let inner = Arc::new(StemsServiceInner {
            store,
            models,
            cache_dir,
            power_monitor,
            live_start_cache: Mutex::new(HashMap::new()),
            live_session_opens: std::sync::atomic::AtomicUsize::new(0),
            state: Mutex::new(QueueState {
                held_queue: VecDeque::new(),
                new_songs: VecDeque::new(),
                resplit_queue: VecDeque::new(),
                failed_songs: HashSet::new(),
                active: None,
                sing_on_screen: false,
                singing_song_id: None,
                battery_exempt: None,
                power: initial_power,
                last_power_poll: Instant::now(),
                removing_generated: false,
                speed_test_running: false,
                shutdown: false,
            }),
            live_registry,
            startup: Mutex::new(StartupTimes::default()),
            partial_io: Mutex::new(()),
            pending_saves: Mutex::new(HashMap::new()),
            memory_partial: Mutex::new(None),
            session_cache: Mutex::new(None),
            ready_deadlines: Mutex::new(HashMap::new()),
            memory_resumes: AtomicUsize::new(0),
            partial_cap_bytes: AtomicU64::new(partial::PARTIAL_CAP_BYTES),
            wake: Condvar::new(),
            worker_idle: Condvar::new(),
            tx_events,
        });

        // A model chosen before the `stems_new_since` window existed gets its window started now,
        // so older Get Songs downloads are not split by `PickedAndNew`.
        if let Ok(settings) = inner.store.get_settings() {
            if settings.stems_model.is_some()
                && inner.store.stems_new_since().ok().flatten().is_none()
            {
                let _ = inner
                    .store
                    .set_stems_new_since(encore_store::stems::now_unix_seconds());
            }
        }

        inner.prune_partial_on_start();

        let worker_inner = Arc::clone(&inner);
        let handle = std::thread::Builder::new()
            .name("encore-stems-worker".to_string())
            .spawn(move || worker_loop(worker_inner))
            .expect("failed to spawn encore-stems-worker thread");

        Self {
            inner,
            worker: Arc::new(Mutex::new(Some(handle))),
        }
    }

    /// Returns a reference to the backing [`ModelStore`].
    pub fn models(&self) -> &Arc<ModelStore> {
        &self.inner.models
    }

    /// Returns a reference to the backing [`Store`].
    pub fn store(&self) -> &Store {
        &self.inner.store
    }

    /// Subscribes to queue and per-song change events.
    pub fn subscribe(&self) -> broadcast::Receiver<StemsEvent> {
        self.inner.tx_events.subscribe()
    }

    /// Returns the live stems session for a song ID or audio path, if any.
    /// Model sessions opened for live splits since the service started (one per job).
    pub fn live_session_opens(&self) -> usize {
        self.inner.live_session_opens.load(Ordering::Relaxed)
    }

    /// Jobs that resumed their partial work from memory rather than disk since the service started.
    pub fn memory_resumes(&self) -> usize {
        self.inner.memory_resumes.load(Ordering::Relaxed)
    }

    pub fn get_live_stems(&self, key: &str) -> Option<Arc<encore_audio::LiveStems>> {
        self.inner.live_registry.get(key)
    }

    /// Called when playback starts for the song at `audio_path`: if that song has a paused live
    /// split (kept to resume) and another job is running, the paused split goes first again so
    /// playback can use it. Returns true when it did; the caller then waits briefly for
    /// [`Self::live_ready_for_path`].
    pub fn prepare_live_playback(&self, audio_path: &str) -> bool {
        let settings = self.inner.store.get_settings().unwrap_or_default();
        if !settings.stems_live {
            return false;
        }
        let path = Path::new(audio_path);
        {
            let st = self.inner.state.lock();
            if st
                .active
                .as_ref()
                .is_some_and(|a| a.audio_path.as_deref() == Some(path))
            {
                return false;
            }
        }
        // The stopped split may not be on disk yet (its save runs in the background): memory first.
        let in_memory = self
            .inner
            .memory_partial
            .lock()
            .as_ref()
            .filter(|m| m.audio_path == path)
            .map(|m| m.song_id.clone());
        let song_id = in_memory.or_else(|| {
            let _io = self.inner.partial_io.lock();
            partial::list(&self.inner.cache_dir)
                .into_iter()
                .find_map(|(_, meta)| meta.ok().filter(|m| Path::new(&m.audio_path) == path))
                .map(|m| m.song_id)
        });
        let Some(song_id) = song_id else {
            return false;
        };
        tracing::info!(song_id = %song_id, "playback starts: resuming its paused live split first");
        self.hold(&song_id);
        true
    }

    /// True when live stems for the song at `audio_path` can start playback now: the split has
    /// finished, or the song is being split and its state is `Ready` (the split can stay ahead to
    /// the end of the song). This is the one rule for Sing and Get Ready.
    pub fn live_ready_for_path(&self, audio_path: &str) -> bool {
        let path = Path::new(audio_path);
        let song_id = {
            let st = self.inner.state.lock();
            match st.active.as_ref() {
                Some(active) if active.audio_path.as_deref() == Some(path) => {
                    active.song_id.clone()
                }
                _ => return false,
            }
        };
        let Some(live) = self.inner.live_registry.get(audio_path) else {
            return false;
        };
        if live.is_finished.load(Ordering::Acquire) {
            return true;
        }
        matches!(self.song_state(&song_id), SongStemsState::Ready)
    }

    /// Places `song_id` at the front of the queue (used when Get Ready opens a song in
    /// `PickedAndNew`/`All` mode, or when the user chooses *Split vocals* in `Off` mode).
    ///
    /// Songs with their own `#VOCALS`, skipped read-only folders, or already split songs are
    /// ignored. Returns the resulting [`SongStemsState`].
    pub fn hold(&self, song_id: &str) -> SongStemsState {
        let settings = self.inner.store.get_settings().unwrap_or_default();
        if self.inner.active_model_entry(&settings).is_none() {
            return SongStemsState::None;
        }

        let Some(song) = self.inner.store.get_song(song_id).ok().flatten() else {
            return SongStemsState::None;
        };

        if !is_active_song(&song) || song.stems_skipped {
            return SongStemsState::None;
        }
        if song.has_vocals_stem && song.stems_by.is_none() {
            return SongStemsState::None;
        }
        if song.stems_by.is_some() {
            return SongStemsState::Ready;
        }

        let split_by_hand = settings.stems_mode == StemsMode::Off;
        {
            let mut st = self.inner.state.lock();
            st.failed_songs.remove(song_id);
            st.battery_exempt = Some(song_id.to_string());

            let already_active = st.active.as_ref().is_some_and(|a| a.song_id == song_id);
            // This very song already splits in the background (it was new, or queued from the store):
            // playback can't use that split and its wait counts the whole song. With Split while
            // singing, it restarts at once as the Get Ready song's live split; the part already split
            // is kept (resume cache).
            let restart_as_live = already_active
                && settings.stems_live
                && st.active.as_ref().is_some_and(|a| {
                    !matches!(a.origin, JobOrigin::Held { .. } | JobOrigin::SingingLive)
                });
            if restart_as_live {
                tracing::info!(
                    song_id,
                    "Get Ready opened on a song split in the background: restarting it as a live split"
                );
                st.held_queue.retain(|e| e.song_id != song_id);
                st.held_queue.push_front(HeldEntry {
                    song_id: song_id.to_string(),
                    split_by_hand,
                });
                if let Some(active) = st.active.as_mut() {
                    // Until it restarts, its wait is the live one it is about to be.
                    active.will_be_live = true;
                    active.cancel.store(true, Ordering::Relaxed);
                }
                self.inner.forget_all_deadlines();
            }
            if !already_active {
                st.held_queue.retain(|e| e.song_id != song_id);
                st.held_queue.push_front(HeldEntry {
                    song_id: song_id.to_string(),
                    split_by_hand,
                });
                // The queue changed: every wait on Get Ready is counted again from here.
                self.inner.forget_all_deadlines();
                // The song on Get Ready goes first:
                // another song's running job stops and waits behind it. A job that is singing
                // (`SingingLive`) is never stopped.
                if let Some(active) = st.active.as_mut() {
                    if active.origin != JobOrigin::SingingLive {
                        active.preempted = true;
                        active.cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
            self.inner.wake.notify_all();
        }

        let song_state = self.song_state(song_id);
        self.inner.emit_song_changed(song_id, song_state.clone());
        self.inner.emit_queue_changed();
        song_state
    }

    /// Notifies the queue that Get Songs added a new song to the library.
    ///
    /// When `stems_mode` is not `Off`, puts the song in the new-songs queue (behind any held song)
    /// and wakes the worker.
    pub fn enqueue_new_song(&self, song_id: &str) {
        let settings = self.inner.store.get_settings().unwrap_or_default();
        if settings.stems_mode == StemsMode::Off {
            return;
        }
        if let Ok(Some(song)) = self.inner.store.get_song(song_id) {
            if !is_active_song(&song)
                || song.stems_skipped
                || song.stems_by.is_some()
                || song.has_vocals_stem
            {
                return;
            }
        } else {
            return;
        }

        {
            let mut st = self.inner.state.lock();
            st.failed_songs.remove(song_id);
            let already_active = st.active.as_ref().is_some_and(|a| a.song_id == song_id);
            let already_held = st.held_queue.iter().any(|e| e.song_id == song_id);
            let already_new = st.new_songs.iter().any(|id| id == song_id);
            if !already_active && !already_held && !already_new {
                st.new_songs.push_back(song_id.to_string());
            }
            self.inner.wake.notify_all();
        }

        let song_state = self.song_state(song_id);
        self.inner.emit_song_changed(song_id, song_state);
        self.inner.emit_queue_changed();
    }

    /// Marks whether Sing is currently on screen (and optionally which song is being sung).
    ///
    /// When `on_screen` is `true` and `stems_live` is `false`, any running job is cancelled and
    /// re-queued, and no new job starts until `on_screen` becomes `false`.
    pub fn set_sing_on_screen(&self, on_screen: bool, song_id: Option<String>) {
        let settings = self.inner.store.get_settings().unwrap_or_default();
        {
            let mut st = self.inner.state.lock();
            st.sing_on_screen = on_screen;
            st.singing_song_id = if on_screen { song_id } else { None };
            if !on_screen {
                // Sung: the battery pause applies to the song's split again.
                st.battery_exempt = None;
                if st.power.on_battery && settings.stems_pause_on_battery {
                    if let Some(ref active) = st.active {
                        active.cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
            if on_screen && !settings.stems_live {
                if let Some(ref active) = st.active {
                    active.cancel.store(true, Ordering::Relaxed);
                }
            } else if on_screen && settings.stems_live {
                if let Some(ref active) = st.active {
                    if let Some(ref sing_id) = st.singing_song_id {
                        if active.song_id != *sing_id {
                            active.cancel.store(true, Ordering::Relaxed);
                        }
                    }
                }
            }
            self.inner.wake.notify_all();
        }
        self.inner.emit_queue_changed();
    }

    /// Speed (x real time) of the option in effect for `model_id` under `run_on`, see
    /// `StemsServiceInner::speed_in_effect`.
    pub fn speed_in_effect(&self, model_id: &str, run_on: StemsRunOn) -> Option<f64> {
        self.inner.speed_in_effect(model_id, run_on)
    }

    /// Starts a model speed test: stops the running split (its work is kept)
    /// and starts no new one until [`Self::end_speed_test`]. Returns `false`, starting nothing,
    /// when Sing is on screen with Split while singing, or the song being sung is splitting live:
    /// a live split is never stopped.
    pub fn begin_speed_test(&self) -> bool {
        let settings = self.inner.store.get_settings().unwrap_or_default();
        {
            let mut st = self.inner.state.lock();
            let sing_live = st.sing_on_screen && settings.stems_live;
            let singing_split = st
                .active
                .as_ref()
                .is_some_and(|a| a.origin == JobOrigin::SingingLive);
            if sing_live || singing_split {
                return false;
            }
            st.speed_test_running = true;
            if let Some(ref active) = st.active {
                active.cancel.store(true, Ordering::Relaxed);
            }
            self.inner.forget_all_deadlines();
            self.inner.wake.notify_all();
        }
        self.inner.emit_queue_changed();
        true
    }

    /// Ends a speed test started with [`Self::begin_speed_test`]; splitting continues.
    pub fn end_speed_test(&self) {
        {
            let mut st = self.inner.state.lock();
            st.speed_test_running = false;
            self.inner.forget_all_deadlines();
            self.inner.wake.notify_all();
        }
        self.inner.emit_queue_changed();
    }

    /// Call after vocal-splitting settings or downloaded models change so the worker re-evaluates
    /// pause conditions, active model, Run on, Speed, and mode immediately.
    pub fn notify_settings_changed(&self) {
        let settings = self.inner.store.get_settings().unwrap_or_default();
        {
            let mut st = self.inner.state.lock();
            let paused = self.inner.pause_reason_locked(&settings, &st);
            let active_model = settings.stems_model.as_deref();

            // Drop resplit items that already belong to the newly selected model.
            if let Some(model_id) = active_model {
                st.resplit_queue.retain(|id| {
                    self.inner
                        .store
                        .get_song(id)
                        .ok()
                        .flatten()
                        .and_then(|s| s.stems_by)
                        .is_some_and(|by| by != model_id)
                });
            } else {
                st.resplit_queue.clear();
            }

            // Cancel running job if paused or its model/performance parameters changed.
            if let Some(ref active) = st.active {
                let model_changed = active_model != Some(active.model_id.as_str());
                let perf_changed = active.run_on != settings.stems_run_on
                    || active.speed_preset != settings.stems_speed;
                // Split while singing turned on while the Get Ready (or sung) song splits without it:
                // stop the job so it resumes at once as a live split that playback can use. The
                // part already split is kept (resume cache).
                let became_live = settings.stems_live
                    && !active.playable_live
                    && matches!(
                        active.origin,
                        JobOrigin::Held { .. } | JobOrigin::SingingLive
                    );
                if became_live {
                    tracing::info!(
                        song_id = %active.song_id,
                        "Split while singing turned on: restarting the split as a live one"
                    );
                }
                if paused.is_some() || model_changed || perf_changed || became_live {
                    active.cancel.store(true, Ordering::Relaxed);
                }
            }

            self.inner.forget_all_deadlines();
            self.inner.wake.notify_all();
        }
        self.inner.emit_queue_changed();
    }

    /// Immediately polls the power monitor and updates battery pause state.
    pub fn poll_power_now(&self) -> PowerStatus {
        let sampled = self.inner.power_monitor.sample();
        let settings = self.inner.store.get_settings().unwrap_or_default();
        let changed = {
            let mut st = self.inner.state.lock();
            let prev = st.power;
            st.power = sampled;
            st.last_power_poll = Instant::now();
            if sampled.on_battery && settings.stems_pause_on_battery {
                if let Some(ref active) = st.active {
                    // The song about to be sung keeps splitting.
                    if !is_battery_exempt(&st, &active.song_id) {
                        active.cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
            self.inner.wake.notify_all();
            prev != sampled
        };
        if changed {
            self.inner.emit_queue_changed();
        }
        sampled
    }

    /// Queues every song split by a model other than the active model behind the rest of the
    /// queue. Existing stems remain on disk until each song is replaced.
    ///
    /// Returns the number of songs added to the resplit queue.
    pub fn resplit(&self) -> usize {
        let settings = self.inner.store.get_settings().unwrap_or_default();
        let Some(active_model) = settings.stems_model.as_deref() else {
            return 0;
        };
        if self.inner.active_model_entry(&settings).is_none() {
            return 0;
        }

        let others = match self.inner.store.songs_split_by_other_models(active_model) {
            Ok(list) => list,
            Err(err) => {
                tracing::warn!(error = %err, "failed to list songs split by other models");
                return 0;
            }
        };

        let mut added = 0usize;
        {
            let mut st = self.inner.state.lock();
            for rec in others {
                st.failed_songs.remove(&rec.id);
                let already_active = st
                    .active
                    .as_ref()
                    .is_some_and(|a| a.song_id == rec.id && a.origin == JobOrigin::Resplit);
                let already_queued = st.resplit_queue.iter().any(|id| id == &rec.id);
                if !already_active && !already_queued {
                    st.resplit_queue.push_back(rec.id);
                    added += 1;
                }
            }
            self.inner.wake.notify_all();
        }

        if added > 0 {
            self.inner.emit_queue_changed();
        }
        added
    }

    /// Deletes the app's generated stem files and `#VOCALS` / `#INSTRUMENTAL` header lines for
    /// every song with `stems_by` set, clears `stems_by`, and if `stems_mode == All` sets it to
    /// `PickedAndNew`.
    ///
    /// Vocal tracks that came with a song (`stems_by IS NULL`) are never touched.
    pub fn remove_generated(&self) -> Result<RemoveGeneratedResult, String> {
        // Hold off the worker and cancel any running separation before touching files.
        {
            let mut st = self.inner.state.lock();
            st.removing_generated = true;
            st.resplit_queue.clear();
            if let Some(ref active) = st.active {
                active.cancel.store(true, Ordering::Relaxed);
            }
            self.inner.wake.notify_all();
            while st.active.is_some() {
                self.inner.worker_idle.wait(&mut st);
            }
        }

        // A save of a stopped split still in progress finishes first, so nothing is written back.
        self.inner.wait_all_saves();
        *self.inner.memory_partial.lock() = None;
        self.inner
            .drop_partial_where(|_| false, "generated stems were removed");

        let outcome = (|| -> Result<(RemoveGeneratedResult, Vec<String>), String> {
            let split_songs = self
                .inner
                .store
                .songs_split_by_app()
                .map_err(|e| format!("failed to query app-split songs: {e}"))?;

            let mut songs_removed = 0u32;
            let mut bytes_freed = 0u64;
            let mut affected_ids = Vec::with_capacity(split_songs.len());

            for rec in split_songs {
                match remove_generated_stems_for_song(&rec) {
                    Ok(freed) => {
                        bytes_freed = bytes_freed.saturating_add(freed);
                    }
                    Err(err) => {
                        tracing::warn!(
                            song_id = %rec.id,
                            txt_path = %rec.txt_path,
                            error = %err,
                            "could not clean generated stem files on disk; clearing store record"
                        );
                    }
                }

                if let Err(err) = self.inner.store.clear_song_stems(&rec.id) {
                    tracing::warn!(
                        song_id = %rec.id,
                        error = %err,
                        "failed to clear stems_by in store"
                    );
                } else {
                    songs_removed += 1;
                    affected_ids.push(rec.id);
                }
            }

            let settings = self.inner.store.get_settings().unwrap_or_default();
            let mut mode_changed = false;
            if settings.stems_mode == StemsMode::All {
                self.inner
                    .store
                    .update_settings(&SettingsPatch {
                        stems_mode: Some(StemsMode::PickedAndNew),
                        ..Default::default()
                    })
                    .map_err(|e| format!("failed to update stems_mode: {e}"))?;
                mode_changed = true;
            }

            Ok((
                RemoveGeneratedResult {
                    songs_removed,
                    bytes_freed,
                    mode_changed_to_picked_and_new: mode_changed,
                },
                affected_ids,
            ))
        })();

        // Always release the worker barrier even on error.
        {
            let mut st = self.inner.state.lock();
            st.removing_generated = false;
            self.inner.wake.notify_all();
        }

        let (result, affected_ids) = outcome?;
        self.inner.forget_all_deadlines();
        for id in &affected_ids {
            let state = self.song_state(id);
            self.inner.emit_song_changed(id, state);
        }
        self.inner.emit_queue_changed();
        Ok(result)
    }

    /// Forgets the partial work made with `model_id` (the model was removed).
    pub fn drop_resume_for_model(&self, model_id: &str) {
        self.inner.wait_all_saves();
        {
            let mut memory = self.inner.memory_partial.lock();
            if memory.as_ref().is_some_and(|m| m.model_id == model_id) {
                *memory = None;
            }
        }
        self.inner.drop_session_for_model(model_id);
        self.inner
            .drop_partial_where(|m| m.model_id != model_id, "the model was removed");
    }

    /// Covered seconds of the partial work kept for `song_id` on disk, if any.
    #[cfg(test)]
    pub(crate) fn resume_covered_s(&self, song_id: &str) -> Option<f64> {
        self.inner.wait_all_saves();
        let _io = self.inner.partial_io.lock();
        let dir = self.inner.partial_dir(song_id);
        let meta = partial::read_meta(&dir).ok()?;
        partial::coverage_frames_on_disk(&dir, meta.total_frames)
            .filter(|&frames| frames > 0)
            .map(|frames| frames as f64 / SAMPLE_RATE as f64)
    }

    /// Sets the partial folder's size limit (tests only).
    #[cfg(test)]
    pub(crate) fn set_partial_cap_bytes(&self, bytes: u64) {
        self.inner.partial_cap_bytes.store(bytes, Ordering::Relaxed);
    }

    /// Returns the current queue status snapshot (current song, progress, waiting count, time
    /// left, paused reason, library count, and power state).
    pub fn status(&self) -> StemsQueueStatus {
        self.inner.compute_status()
    }

    /// Returns the current [`SongStemsState`] for `song_id` (used by Get Ready).
    pub fn song_state(&self, song_id: &str) -> SongStemsState {
        self.inner.compute_song_state(song_id)
    }

    /// Summarizes all app-generated stems in the library (count, bytes on disk, primary model id).
    pub fn generated_summary(&self) -> GeneratedStemsSummary {
        let Ok(records) = self.inner.store.songs_split_by_app() else {
            return GeneratedStemsSummary::default();
        };
        let songs = records.len() as u32;
        let bytes: u64 = records.iter().map(|r| r.stems_bytes).sum();
        let primary_model_id = records.first().map(|r| r.stems_by.clone());
        GeneratedStemsSummary {
            songs,
            bytes,
            primary_model_id,
        }
    }

    /// Stops the worker thread cleanly, cancelling any active separation.
    pub fn shutdown(&self) {
        {
            let mut st = self.inner.state.lock();
            st.shutdown = true;
            if let Some(ref active) = st.active {
                active.cancel.store(true, Ordering::Relaxed);
            }
            self.inner.wake.notify_all();
        }
        if let Some(handle) = self.worker.lock().take() {
            let _ = handle.join();
        }
        // The worker is gone: finish the saves of stopped splits, then let go of the kept session
        // and the in-memory copy (disk has the partial work).
        self.inner.wait_all_saves();
        *self.inner.memory_partial.lock() = None;
        let session = self.inner.session_cache.lock().take();
        drop(session);
    }
}

impl Drop for StemsService {
    fn drop(&mut self) {
        // Only shut down when the last StemsService handle is dropped (worker Arc refcount == 1).
        if Arc::strong_count(&self.worker) == 1 {
            self.shutdown();
        }
    }
}

impl StemsServiceInner {
    /// Where a live split of `song` starts, in seconds, cached per song.
    fn live_start_s(&self, song: &SongRecord) -> f64 {
        if let Some(&secs) = self.live_start_cache.lock().get(&song.id) {
            return secs;
        }
        let frames = live_start_frame_for(&song.id, Path::new(&song.txt_path), usize::MAX);
        let secs = frames as f64 / SAMPLE_RATE as f64;
        self.live_start_cache.lock().insert(song.id.clone(), secs);
        secs
    }

    fn active_model_entry(&self, settings: &Settings) -> Option<ModelEntry> {
        let model_id = settings.stems_model.as_deref()?;
        let entry = self.models.catalog().get(model_id)?.clone();
        if self.models.is_downloaded(model_id) {
            Some(entry)
        } else {
            None
        }
    }

    fn measured_speed(&self, settings: &Settings) -> f64 {
        let Some(model_id) = settings.stems_model.as_deref() else {
            return 1.0;
        };
        self.speed_in_effect(model_id, settings.stems_run_on)
            .unwrap_or(1.0)
    }

    /// Speed (x real time) of the option in effect for `model_id` under the saved `run_on`:
    /// a specific option's own measured speed when that option works with the model and was
    /// measured, otherwise the fastest option (which is what Best uses). `None` when the model
    /// was never tested.
    pub(crate) fn speed_in_effect(&self, model_id: &str, run_on: StemsRunOn) -> Option<f64> {
        let record = self.store.get_stem_model(model_id).ok().flatten()?;
        let valid = |s: f64| (s.is_finite() && s > 0.0).then_some(s);
        if let Some(provider) = map_run_on(run_on).to_provider() {
            let works_with_model = self
                .models
                .catalog()
                .get(model_id)
                .is_some_and(|m| m.runs_on.contains(&provider));
            if works_with_model {
                if let Some(own) = record
                    .provider_speeds
                    .get(provider.as_str())
                    .copied()
                    .and_then(valid)
                {
                    return Some(own);
                }
            }
        }
        record.speed.and_then(valid)
    }

    fn fastest_tested_provider(&self, model_id: &str) -> Option<Provider> {
        self.store
            .get_stem_model(model_id)
            .ok()
            .flatten()
            .and_then(|r| r.tested_on)
            .and_then(|name| Provider::parse(&name))
    }

    fn pause_reason_locked(&self, settings: &Settings, st: &QueueState) -> Option<PausedReason> {
        if st.speed_test_running {
            return Some(PausedReason::SpeedTest);
        }
        if self.active_model_entry(settings).is_none() {
            return Some(PausedReason::NoModel);
        }
        if st.sing_on_screen && !settings.stems_live {
            return Some(PausedReason::Singing);
        }
        if st.power.on_battery
            && settings.stems_pause_on_battery
            && !self.battery_exempt_next(settings, st)
        {
            return Some(PausedReason::Battery);
        }
        None
    }

    /// True while the split of a song the battery pause lets through runs, or is the job the worker
    /// takes next (the order of [`pick_next_job`]): the song sung with Split while singing, or the
    /// song last opened on Get Ready. Every other split waits for the power cable.
    fn battery_exempt_next(&self, settings: &Settings, st: &QueueState) -> bool {
        if let Some(active) = &st.active {
            return is_battery_exempt(st, &active.song_id);
        }
        let splittable = |id: &str| {
            !st.failed_songs.contains(id)
                && self.store.get_song(id).ok().flatten().is_some_and(|s| {
                    is_active_song(&s)
                        && !s.has_vocals_stem
                        && s.stems_by.is_none()
                        && !s.stems_skipped
                })
        };
        if st.sing_on_screen && settings.stems_live {
            if let Some(sung) = st.singing_song_id.as_deref() {
                let held = st.held_queue.iter().any(|e| e.song_id == sung);
                if (settings.stems_mode != StemsMode::Off || held) && splittable(sung) {
                    return true;
                }
            }
        }
        st.held_queue
            .front()
            .is_some_and(|e| is_battery_exempt(st, &e.song_id) && splittable(&e.song_id))
    }

    /// True for a Get Songs song added since vocal splitting was set up (`PickedAndNew`).
    fn song_is_from_get_songs(&self, song_id: &str) -> bool {
        self.store.is_new_get_songs_song(song_id).unwrap_or(false)
    }

    fn song_covered_by_store_pending(&self, song: &SongRecord, mode: StemsMode) -> bool {
        if !is_active_song(song)
            || song.has_vocals_stem
            || song.stems_by.is_some()
            || song.stems_skipped
        {
            return false;
        }
        match mode {
            StemsMode::Off => false,
            StemsMode::PickedAndNew => self.song_is_from_get_songs(&song.id),
            StemsMode::All => true,
        }
    }

    fn compute_status(&self) -> StemsQueueStatus {
        let settings = self.store.get_settings().unwrap_or_default();
        let library = self
            .store
            .count_songs_with_vocals()
            .unwrap_or(StemLibraryCounts {
                with_vocals: 0,
                total: 0,
            });
        let speed = self.measured_speed(&settings);

        let (current, paused, power, held_ids, new_ids, resplit_ids, failed_ids, active_info) = {
            let st = self.state.lock();
            let paused = self.pause_reason_locked(&settings, &st);
            let current = st.active.as_ref().map(|a| CurrentSplitJob {
                song_id: a.song_id.clone(),
                title: a.title.clone(),
                artist: a.artist.clone(),
                progress: a.progress,
                duration_s: a.duration_s,
            });
            let active_info = st
                .active
                .as_ref()
                .map(|a| (a.song_id.clone(), a.origin, a.duration_s, a.done_s));
            let held_ids: Vec<String> = st.held_queue.iter().map(|e| e.song_id.clone()).collect();
            let new_ids: Vec<String> = st.new_songs.iter().cloned().collect();
            let resplit_ids: Vec<String> = st.resplit_queue.iter().cloned().collect();
            let failed_ids: Vec<String> = st.failed_songs.iter().cloned().collect();
            (
                current,
                paused,
                st.power,
                held_ids,
                new_ids,
                resplit_ids,
                failed_ids,
                active_info,
            )
        };

        if matches!(paused, Some(PausedReason::NoModel)) {
            return StemsQueueStatus {
                current: None,
                waiting_count: 0,
                time_left_s: 0,
                paused,
                library,
                power,
            };
        }

        let store_pending = self
            .store
            .pending_stems_summary(settings.stems_mode)
            .unwrap_or(encore_store::PendingStemsSummary {
                count: 0,
                total_duration_ms: 0.0,
            });

        let mut waiting_count = store_pending.count;
        let mut waiting_audio_s = (store_pending.total_duration_ms / 1000.0).max(0.0);

        // Exclude failed-in-session songs that are still counted in store_pending.
        for fid in &failed_ids {
            if let Ok(Some(song)) = self.store.get_song(fid) {
                if self.song_covered_by_store_pending(&song, settings.stems_mode) {
                    waiting_count = waiting_count.saturating_sub(1);
                    waiting_audio_s =
                        (waiting_audio_s - (song.duration_ms / 1000.0).max(0.0)).max(0.0);
                }
            }
        }

        // Subtract the currently active song if it is counted inside store_pending.
        let active_song_id = active_info.as_ref().map(|(id, _, _, _)| id.as_str());
        if let Some((ref aid, origin, _, _)) = active_info {
            if origin != JobOrigin::Resplit {
                if let Ok(Some(song)) = self.store.get_song(aid) {
                    if self.song_covered_by_store_pending(&song, settings.stems_mode) {
                        waiting_count = waiting_count.saturating_sub(1);
                        waiting_audio_s =
                            (waiting_audio_s - (song.duration_ms / 1000.0).max(0.0)).max(0.0);
                    }
                }
            }
        }

        // Add held and new songs that aren't already counted in store_pending.
        let mut counted_extra: HashSet<String> = HashSet::new();
        for id in held_ids.iter().chain(new_ids.iter()) {
            if Some(id.as_str()) == active_song_id || !counted_extra.insert(id.clone()) {
                continue;
            }
            if let Ok(Some(song)) = self.store.get_song(id) {
                if is_active_song(&song)
                    && !song.has_vocals_stem
                    && song.stems_by.is_none()
                    && !song.stems_skipped
                    && !self.song_covered_by_store_pending(&song, settings.stems_mode)
                {
                    waiting_count = waiting_count.saturating_add(1);
                    waiting_audio_s += (song.duration_ms / 1000.0).max(0.0);
                }
            }
        }

        // Add queued resplit songs (which have stems_by IS NOT NULL, so disjoint from store_pending).
        let active_model = settings.stems_model.as_deref();
        for id in &resplit_ids {
            if Some(id.as_str()) == active_song_id || !counted_extra.insert(id.clone()) {
                continue;
            }
            if let Ok(Some(song)) = self.store.get_song(id) {
                if is_active_song(&song)
                    && song.stems_by.is_some()
                    && song.stems_by.as_deref() != active_model
                {
                    waiting_count = waiting_count.saturating_add(1);
                    waiting_audio_s += (song.duration_ms / 1000.0).max(0.0);
                }
            }
        }

        let current_rem_audio_s = active_info
            .as_ref()
            .map(|(_, _, dur_s, done_s)| (*dur_s - *done_s).max(0.0))
            .unwrap_or(0.0);
        let total_audio_s = current_rem_audio_s + waiting_audio_s;
        let time_left_s = (total_audio_s / speed).ceil().max(0.0) as u32;

        StemsQueueStatus {
            current,
            waiting_count,
            time_left_s,
            paused,
            library,
            power,
        }
    }

    fn compute_song_state(&self, song_id: &str) -> SongStemsState {
        let settings = self.store.get_settings().unwrap_or_default();
        let Some(model_id) = self.active_model_entry(&settings).map(|m| m.id) else {
            return SongStemsState::None;
        };

        let Some(song) = self.store.get_song(song_id).ok().flatten() else {
            return SongStemsState::None;
        };

        if !is_active_song(&song) || song.stems_skipped {
            return SongStemsState::None;
        }
        if song.has_vocals_stem && song.stems_by.is_none() {
            return SongStemsState::None;
        }
        if song.stems_by.is_some() {
            return SongStemsState::Ready;
        }

        let duration_s = (song.duration_ms / 1000.0).max(0.0);
        let speed = self.measured_speed(&settings);
        // A live split starts at the intro's landing point: its own wait counts
        // from there, not from 0.
        let own_duration_s = if settings.stems_live {
            (duration_s - self.live_start_s(&song)).max(0.0)
        } else {
            duration_s
        };

        let (active_snapshot, active_preempted, active_stop_s, held_ahead, held_entry, in_new) = {
            let st = self.state.lock();
            let active_preempted = st.active.as_ref().is_some_and(|a| a.preempted);
            let active_snap = st.active.as_ref().map(|a| {
                (
                    a.song_id.clone(),
                    a.duration_s,
                    a.done_s,
                    matches!(
                        a.origin,
                        JobOrigin::Held {
                            split_by_hand: true
                        }
                    ),
                )
            });
            let active_stop_s = st
                .active
                .as_ref()
                .map_or(0.0, |a| self.stop_wait_s(a, speed));

            let mut ahead = Vec::new();
            let mut found_held = None;
            for entry in &st.held_queue {
                if entry.song_id == song_id {
                    found_held = Some(entry.split_by_hand);
                    break;
                }
                ahead.push(entry.song_id.clone());
            }
            let in_new = st.new_songs.iter().any(|id| id == song_id);
            (
                active_snap,
                active_preempted,
                active_stop_s,
                ahead,
                found_held,
                in_new,
            )
        };

        // Case 1: Song is actively being split right now.
        if let Some((ref aid, active_dur_s, done_s, split_by_hand)) = active_snapshot {
            if aid == song_id {
                let total_s = if active_dur_s > 0.0 {
                    active_dur_s
                } else {
                    duration_s
                };
                // A live split is estimated from its starting point, the first sung line,
                // counting only what is split without a gap from there.
                let (
                    live_start_s,
                    started_at,
                    last_progress_at,
                    chunk_audio_s,
                    chunk_wall_s,
                    will_be_live,
                ) = {
                    let st = self.state.lock();
                    let a = st.active.as_ref();
                    (
                        a.map_or(0.0, |a| a.live_start_s),
                        a.map_or_else(Instant::now, |a| a.started_at),
                        a.map_or_else(Instant::now, |a| a.last_progress_at),
                        a.map_or(0.0, |a| a.last_chunk_audio_s),
                        a.map_or(0.0, |a| a.last_chunk_wall_s),
                        a.is_some_and(|a| a.will_be_live),
                    )
                };
                let live_run_s = self.live_registry.get(song_id).map(|live| {
                    let from = (live_start_s * SAMPLE_RATE as f64).round() as usize;
                    live.coverage.covered_run_from(from) as f64 / SAMPLE_RATE as f64
                });
                let (dur, done) = match live_run_s {
                    Some(run_s) => ((total_s - live_start_s).max(0.0), run_s),
                    None => (total_s, done_s),
                };
                // The live rule only applies to a split playback can use: registered, or claimed as
                // live and about to be (still decoding).
                let live_now = settings.stems_live && (live_run_s.is_some() || will_be_live);
                let (dur, done) = if live_now && live_run_s.is_none() {
                    ((total_s - live_start_s).max(0.0), 0.0)
                } else {
                    (dur, done)
                };
                let formula_s = estimate_ready_in_s_f64(dur, done, speed, live_now, FIRST_WINDOW_S);
                if live_now && formula_s <= 0.0 {
                    return SongStemsState::Ready;
                }
                let wait_s = self.deadline_wait_s(song_id, speed, settings.stems_live, || {
                    if done <= 0.0 {
                        // Nothing out of the model yet: the start (model load, decoding, the first
                        // window) takes about as long as the last ones did.
                        let (pre_s, first_s) = self.expected_start_s(song_id, &model_id);
                        let start_s = pre_s + first_s;
                        let expected = if start_s > 0.0 {
                            start_s
                        } else {
                            formula_s.max(DEFAULT_FIRST_CHUNK_S)
                        };
                        expected.max(formula_s) - started_at.elapsed().as_secs_f64()
                    } else if chunk_audio_s > 0.0 {
                        // Coverage grows a chunk at a time: wait for as many chunks as the rest needs,
                        // each taking as long as the last one (or its audio at the tested speed).
                        let chunk_wall_s = if chunk_wall_s > 0.0 {
                            chunk_wall_s
                        } else {
                            chunk_audio_s / speed
                        };
                        let remaining_audio_s = formula_s * speed;
                        let chunks = (remaining_audio_s / chunk_audio_s).ceil().max(1.0);
                        chunks * chunk_wall_s - last_progress_at.elapsed().as_secs_f64()
                    } else {
                        // Resumed, and no chunk measured yet: the next chunk is a whole one, not the
                        // formula's remainder (which can be near zero for a short tail).
                        let chunk_wall_s = DEFAULT_CHUNK_AUDIO_S / speed;
                        formula_s.max(chunk_wall_s) - last_progress_at.elapsed().as_secs_f64()
                    }
                });
                // Still waiting: never show 0 s.
                let ready_in_s = wait_s.ceil().max(1.0) as u32;
                return SongStemsState::Waiting {
                    ready_in_s,
                    split_by_hand,
                };
            }
        }

        // The job in progress finishes its audio, or, when it is stopped for another song, only its
        // current chunk: that is the time before the next song starts.
        let active_rem_wall_s = active_snapshot
            .as_ref()
            .map(|(_, dur_s, done_s, _)| {
                if active_preempted {
                    active_stop_s
                } else {
                    ((*dur_s - *done_s).max(0.0)) / speed
                }
            })
            .unwrap_or(0.0);

        // Case 2: Song is in held_queue.
        if let Some(split_by_hand) = held_entry {
            let ready_in_s = self.deadline_wait_s(song_id, speed, settings.stems_live, || {
                let mut ahead_wall_s = active_rem_wall_s;
                for ahead_id in &held_ahead {
                    if let Ok(Some(s)) = self.store.get_song(ahead_id) {
                        ahead_wall_s += ((s.duration_ms / 1000.0).max(0.0)) / speed;
                    }
                }
                ahead_wall_s
                    + self.own_start_wait_s(song_id, &model_id, &settings, own_duration_s, speed)
            });
            return SongStemsState::Waiting {
                ready_in_s: ready_in_s.ceil().max(0.0) as u32,
                split_by_hand,
            };
        }

        // Case 3: Not held — depends on stems_mode.
        let auto_queued = match settings.stems_mode {
            StemsMode::Off => false,
            StemsMode::PickedAndNew => in_new || self.song_is_from_get_songs(song_id),
            StemsMode::All => true,
        };

        if !auto_queued {
            return SongStemsState::NotQueued;
        }

        let ready_in_s = self.deadline_wait_s(song_id, speed, settings.stems_live, || {
            active_rem_wall_s
                + self.own_start_wait_s(song_id, &model_id, &settings, own_duration_s, speed)
        });
        SongStemsState::Waiting {
            ready_in_s: ready_in_s.ceil().max(0.0) as u32,
            split_by_hand: false,
        }
    }

    /// Seconds until the job `active` stops: the rest of its current chunk, from the last chunk's
    /// measured time, or its audio at the tested speed when no chunk is measured yet.
    fn stop_wait_s(&self, active: &ActiveJob, speed: f64) -> f64 {
        let chunk_audio_s = if active.last_chunk_audio_s > 0.0 {
            active.last_chunk_audio_s
        } else {
            DEFAULT_CHUNK_AUDIO_S
        };
        let chunk_wall_s = if active.last_chunk_wall_s > 0.0 {
            active.last_chunk_wall_s
        } else {
            chunk_audio_s / speed
        };
        (chunk_wall_s - active.last_progress_at.elapsed().as_secs_f64()).max(0.0)
    }

    /// Expected seconds before a job for `song_id` has its model session ready, split into
    /// `(decode or partial load + session open, first chunk)`, from the measured averages.
    fn expected_start_s(&self, song_id: &str, model_id: &str) -> (f64, f64) {
        let times = *self.startup.lock();
        let resumable = self.partial_dir(song_id).is_dir()
            || self
                .memory_partial
                .lock()
                .as_ref()
                .is_some_and(|m| m.song_id == song_id);
        let load_or_decode = if resumable {
            times.partial_load_s
        } else {
            times.decode_s
        };
        let session_cached = self
            .session_cache
            .lock()
            .as_ref()
            .is_some_and(|c| c.key.0 == model_id);
        let session = if session_cached {
            0.0
        } else {
            times.session_open_s
        };
        (load_or_decode + session, times.first_chunk_s)
    }

    /// Seconds from now until a song that has not started splitting is ready: its start, then at
    /// least the time to its first chunk (see [`Self::expected_start_s`]), then its audio.
    fn own_start_wait_s(
        &self,
        song_id: &str,
        model_id: &str,
        settings: &Settings,
        own_duration_s: f64,
        speed: f64,
    ) -> f64 {
        let (pre_s, first_s) = self.expected_start_s(song_id, model_id);
        let first_s = if first_s > 0.0 {
            first_s
        } else {
            DEFAULT_FIRST_CHUNK_S
        };
        let formula_s = estimate_ready_in_s_f64(
            own_duration_s,
            0.0,
            speed,
            settings.stems_live,
            FIRST_WINDOW_S,
        );
        pre_s + formula_s.max(first_s)
    }

    /// The wait for `song_id` from its stored deadline, if it has one counted under the same Speed
    /// and Split while singing. Without one, `fresh` gives the wait now and the deadline is stored,
    /// so later reads count down from it. The map lock is never held while `fresh` runs (it reads
    /// the queue).
    fn deadline_wait_s(
        &self,
        song_id: &str,
        speed: f64,
        live: bool,
        fresh: impl FnOnce() -> f64,
    ) -> f64 {
        let now = Instant::now();
        if let Some(deadline) = self.ready_deadlines.lock().get(song_id).copied() {
            if deadline.speed == speed && deadline.live == live {
                return deadline.at.saturating_duration_since(now).as_secs_f64();
            }
        }
        let wait_s = fresh().max(0.0);
        self.ready_deadlines.lock().insert(
            song_id.to_string(),
            ReadyDeadline {
                at: now + std::time::Duration::from_secs_f64(wait_s),
                speed,
                live,
            },
        );
        wait_s
    }

    /// Drops the stored deadline of one song: its wait is counted again on the next read.
    fn forget_deadline(&self, song_id: &str) {
        self.ready_deadlines.lock().remove(song_id);
    }

    /// Drops every stored deadline (the queue, the speed or the pause rules changed).
    fn forget_all_deadlines(&self) {
        self.ready_deadlines.lock().clear();
    }

    /// Records one startup measurement into its moving average.
    fn record_startup(&self, update: impl FnOnce(&mut StartupTimes)) {
        update(&mut self.startup.lock());
    }

    /// Takes the kept session when it was opened for `key`. A session for another key is dropped:
    /// the model, provider or Speed changed.
    fn take_session(&self, key: &SessionKey) -> Option<encore_stems::separate::OpenedModel> {
        let mut cache = self.session_cache.lock();
        match cache.take() {
            Some(cached) if cached.key == *key => Some(cached.opened),
            _ => None,
        }
    }

    /// Keeps an open session for the next job of the same key.
    fn store_session(&self, key: SessionKey, opened: encore_stems::separate::OpenedModel) {
        *self.session_cache.lock() = Some(CachedSession {
            key,
            opened,
            since: Instant::now(),
        });
    }

    /// Closes the kept session when no job needed it for [`SESSION_KEEP`]. How long it still has, if there is one.
    fn close_idle_session(&self) -> Option<std::time::Duration> {
        let mut cache = self.session_cache.lock();
        let left = SESSION_KEEP.saturating_sub(cache.as_ref()?.since.elapsed());
        if !left.is_zero() {
            return Some(left);
        }
        let idle = cache.take();
        // Closing takes a moment: not under the lock
        drop(cache);
        drop(idle);
        tracing::info!("split: closed the model, nothing left to split");
        None
    }

    /// Drops the kept session when it belongs to another model than `model_id`.
    fn drop_session_unless_model(&self, model_id: &str) {
        let stale = {
            let mut cache = self.session_cache.lock();
            if cache.as_ref().is_some_and(|c| c.key.0 != model_id) {
                cache.take()
            } else {
                None
            }
        };
        drop(stale);
    }

    /// Drops the kept session of `model_id` (the model was removed).
    fn drop_session_for_model(&self, model_id: &str) {
        let stale = {
            let mut cache = self.session_cache.lock();
            if cache.as_ref().is_some_and(|c| c.key.0 == model_id) {
                cache.take()
            } else {
                None
            }
        };
        drop(stale);
    }

    /// Waits for the background save of `song_id`, if one is running. Called before the song's
    /// entry is read, changed or deleted.
    fn wait_save(&self, song_id: &str) {
        let handle = self.pending_saves.lock().remove(song_id);
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }

    /// Waits for every background save of a stopped split.
    fn wait_all_saves(&self) {
        let handles: Vec<JoinHandle<()>> =
            self.pending_saves.lock().drain().map(|(_, h)| h).collect();
        for handle in handles {
            let _ = handle.join();
        }
    }

    /// Takes the in-memory partial work of `song_id` when it is for `model_id` from the same,
    /// unchanged audio file. The memory copy is used once; disk stays as it is.
    fn take_memory_partial(
        &self,
        song_id: &str,
        model_id: &str,
        audio_path: &Path,
    ) -> Option<MemoryPartial> {
        let mut slot = self.memory_partial.lock();
        let matches = slot.as_ref().is_some_and(|m| {
            m.song_id == song_id
                && m.model_id == model_id
                && m.audio_path == audio_path
                && partial::audio_fingerprint(audio_path).is_ok_and(|fp| fp == m.fingerprint)
        });
        if matches {
            slot.take()
        } else {
            None
        }
    }

    /// Keeps the work of a split that stopped: the live buffers and mix stay in memory as the one
    /// copy, and the save to disk runs on a background thread, so the worker starts the next job at
    /// once. Work with nothing split is not kept.
    #[allow(clippy::too_many_arguments)]
    fn keep_stopped_split(
        self: &Arc<Self>,
        song_id: &str,
        model_id: &str,
        run_on: StemsRunOn,
        speed: StemsSpeed,
        live: &Arc<encore_audio::LiveStems>,
        mix: &Arc<[Vec<f32>; 2]>,
        audio_path: &Path,
    ) {
        if live.coverage.covered_frames() == 0 {
            return;
        }
        // Without a fingerprint the audio cannot be matched later: only the save (which logs why)
        // runs, and nothing stays in memory.
        let Ok(fingerprint) = partial::audio_fingerprint(audio_path) else {
            self.start_partial_save(song_id, model_id, run_on, speed, live, audio_path);
            return;
        };
        let mem = MemoryPartial {
            song_id: song_id.to_string(),
            model_id: model_id.to_string(),
            audio_path: audio_path.to_path_buf(),
            fingerprint,
            live: Arc::clone(live),
            mix: Arc::clone(mix),
        };
        *self.memory_partial.lock() = Some(mem);
        self.start_partial_save(song_id, model_id, run_on, speed, live, audio_path);
    }

    /// Starts the save of a stopped split on a background thread. An earlier save of the same song
    /// is joined first, so the entries are written in order.
    fn start_partial_save(
        self: &Arc<Self>,
        song_id: &str,
        model_id: &str,
        run_on: StemsRunOn,
        speed: StemsSpeed,
        live: &Arc<encore_audio::LiveStems>,
        audio_path: &Path,
    ) {
        self.wait_save(song_id);
        let inner = Arc::clone(self);
        let song = song_id.to_string();
        let model = model_id.to_string();
        let live = Arc::clone(live);
        let audio = audio_path.to_path_buf();
        let spawned = std::thread::Builder::new()
            .name("encore-stems-save".to_string())
            .spawn(move || inner.keep_partial(&song, &model, run_on, speed, &live, &audio));
        match spawned {
            Ok(handle) => {
                self.pending_saves
                    .lock()
                    .insert(song_id.to_string(), handle);
            }
            Err(err) => {
                tracing::warn!(song_id = %song_id, error = %err, "partial work save could not start");
            }
        }
    }

    /// Deletes one entry folder, logging `reason`. The caller holds `partial_io`.
    fn remove_partial_locked(&self, dir: &Path, song_id: &str, reason: &str) {
        if !dir.exists() {
            return;
        }
        match std::fs::remove_dir_all(dir) {
            Ok(()) => tracing::info!(
                song_id = %song_id,
                path = %dir.display(),
                reason = %reason,
                "resume entry dropped"
            ),
            Err(err) => tracing::warn!(
                song_id = %song_id,
                path = %dir.display(),
                reason = %reason,
                error = %err,
                "resume entry could not be deleted"
            ),
        }
    }

    /// The folder of a song's partial work.
    fn partial_dir(&self, song_id: &str) -> PathBuf {
        partial::entry_dir(&self.cache_dir, song_id)
    }

    /// Deletes the partial work of one song, logging `reason`.
    fn drop_partial(&self, song_id: &str, reason: &str) {
        // A save still running would write the entry back after this delete.
        self.wait_save(song_id);
        let _io = self.partial_io.lock();
        self.remove_partial_locked(&self.partial_dir(song_id), song_id, reason);
    }

    /// Deletes every partial entry for which `keep` is false, logging `reason`. Unreadable entries
    /// are always deleted.
    fn drop_partial_where(&self, keep: impl Fn(&PartialMeta) -> bool, reason: &str) {
        let _io = self.partial_io.lock();
        for (dir, meta) in partial::list(&self.cache_dir) {
            let folder_id = dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            match meta {
                Ok(m) if keep(&m) => {}
                Ok(m) => self.remove_partial_locked(&dir, &m.song_id, reason),
                Err(err) => {
                    let why = format!("unreadable: {err}");
                    self.remove_partial_locked(&dir, &folder_id, &why);
                }
            }
        }
    }

    /// Startup: deletes entries that are unreadable, older than 30 days, or for a model that is no
    /// longer downloaded.
    fn prune_partial_on_start(&self) {
        let _io = self.partial_io.lock();
        let now = partial::now_ms();
        for (dir, meta) in partial::list(&self.cache_dir) {
            let folder_id = dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            match meta {
                Err(err) => {
                    let why = format!("unreadable: {err}");
                    self.remove_partial_locked(&dir, &folder_id, &why);
                }
                Ok(m) if now - m.saved_at_ms > partial::PARTIAL_MAX_AGE_MS => {
                    self.remove_partial_locked(&dir, &m.song_id, "older than 30 days");
                }
                Ok(m) if !self.models.is_downloaded(&m.model_id) => {
                    self.remove_partial_locked(
                        &dir,
                        &m.song_id,
                        "its model is no longer downloaded",
                    );
                }
                Ok(_) => {}
            }
        }
    }

    /// Keeps the partial work of a job that stopped on disk, so the song continues from it later.
    /// Work with nothing split is not kept. When the folder would go over its limit, the least
    /// recently written entries are deleted first.
    fn keep_partial(
        &self,
        song_id: &str,
        model_id: &str,
        run_on: StemsRunOn,
        speed: StemsSpeed,
        live: &encore_audio::LiveStems,
        audio_path: &Path,
    ) {
        let covered = live.coverage.covered_frames();
        if covered == 0 {
            return;
        }
        let dir = self.partial_dir(song_id);
        tracing::info!(
            song_id = %song_id,
            model = %model_id,
            covered_s = covered as f64 / SAMPLE_RATE as f64,
            total_s = live.total_frames as f64 / SAMPLE_RATE as f64,
            path = %dir.display(),
            "split stopped: partial work kept to resume"
        );

        let _io = self.partial_io.lock();
        // This song's older entry is replaced by the new one.
        let _ = std::fs::remove_dir_all(&dir);

        let (audio_size, audio_mtime_ms) = match partial::audio_fingerprint(audio_path) {
            Ok(fingerprint) => fingerprint,
            Err(err) => {
                tracing::warn!(
                    song_id = %song_id,
                    audio = %audio_path.display(),
                    error = %err,
                    "partial work not kept: the audio file cannot be read"
                );
                return;
            }
        };

        let needed = partial::estimated_bytes(live.total_frames);
        let cap = self.partial_cap_bytes.load(Ordering::Relaxed);
        if needed > cap {
            tracing::warn!(
                song_id = %song_id,
                needed_bytes = needed,
                cap_bytes = cap,
                "partial work not kept: it is larger than the partial cache limit"
            );
            return;
        }
        self.evict_partial_locked(needed, cap);

        let meta = PartialMeta {
            version: partial::PARTIAL_FORMAT_VERSION,
            song_id: song_id.to_string(),
            model_id: model_id.to_string(),
            audio_path: audio_path.to_string_lossy().to_string(),
            audio_size,
            audio_mtime_ms,
            total_frames: live.total_frames,
            sample_rate: SAMPLE_RATE,
            run_on: format!("{run_on:?}"),
            speed: format!("{speed:?}"),
            covered_frames: covered,
            saved_at_ms: partial::now_ms(),
        };
        match partial::save(&dir, &meta, live) {
            Ok(bytes) => tracing::info!(
                song_id = %song_id,
                bytes,
                path = %dir.display(),
                "partial work saved"
            ),
            Err(err) => {
                let _ = std::fs::remove_dir_all(&dir);
                tracing::warn!(
                    song_id = %song_id,
                    path = %dir.display(),
                    error = %err,
                    "partial work could not be saved"
                );
            }
        }
    }

    /// Deletes the least recently written entries until `needed` more bytes fit under `cap`. The
    /// caller holds `partial_io`.
    fn evict_partial_locked(&self, needed: u64, cap: u64) {
        let mut entries: Vec<(PathBuf, String, i64, u64)> = partial::list(&self.cache_dir)
            .into_iter()
            .map(|(dir, meta)| {
                let bytes = partial::dir_bytes(&dir);
                match meta {
                    Ok(m) => (dir, m.song_id, m.saved_at_ms, bytes),
                    // Unreadable entries count as the oldest, so they go first.
                    Err(_) => {
                        let id = dir
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        (dir, id, i64::MIN, bytes)
                    }
                }
            })
            .collect();
        let mut total: u64 = entries.iter().map(|e| e.3).sum();
        entries.sort_by_key(|e| e.2);
        for (dir, song_id, _, bytes) in entries {
            if total + needed <= cap {
                break;
            }
            total -= bytes;
            self.remove_partial_locked(
                &dir,
                &song_id,
                "the partial cache is over its limit, the least recently written goes first",
            );
        }
    }

    /// Loads the partial work of `song_id` from disk when it was made with `model_id` from the
    /// same audio file. Returns the live stems and the decoded mix. An entry that does not match
    /// is deleted, with the reason logged.
    fn load_partial(
        &self,
        song_id: &str,
        model_id: &str,
        audio_path: &Path,
    ) -> Option<(Arc<encore_audio::LiveStems>, [Vec<f32>; 2])> {
        let _io = self.partial_io.lock();
        let dir = self.partial_dir(song_id);
        if !dir.is_dir() {
            return None;
        }
        let meta = match partial::read_meta(&dir) {
            Ok(meta) => meta,
            Err(err) => {
                self.remove_partial_locked(&dir, song_id, &format!("unreadable: {err}"));
                return None;
            }
        };

        let mismatch = if meta.song_id != song_id {
            Some("the entry is for another song")
        } else if meta.model_id != model_id {
            Some("the model changed")
        } else if meta.version != partial::PARTIAL_FORMAT_VERSION {
            Some("the entry format changed")
        } else if meta.sample_rate != SAMPLE_RATE {
            Some("the sample rate changed")
        } else {
            match partial::audio_fingerprint(audio_path) {
                Ok((size, mtime)) if size == meta.audio_size && mtime == meta.audio_mtime_ms => {
                    None
                }
                Ok(_) => Some("the audio file changed"),
                Err(_) => Some("the audio file is missing"),
            }
        };
        if let Some(reason) = mismatch {
            self.remove_partial_locked(&dir, song_id, reason);
            return None;
        }

        let mix = match encore_stems::separate::decode_stereo_44k(audio_path) {
            Ok(mix) => mix,
            Err(err) => {
                // The job will fail on the same decode and report it; the entry stays.
                tracing::warn!(
                    song_id = %song_id,
                    audio = %audio_path.display(),
                    error = %err,
                    "partial work not used: the audio cannot be decoded"
                );
                return None;
            }
        };
        if mix[0].len() != meta.total_frames {
            self.remove_partial_locked(&dir, song_id, "the audio length changed");
            return None;
        }
        match partial::load(&dir, &meta, &mix) {
            Ok(live) => Some((Arc::new(live), mix)),
            Err(err) => {
                self.remove_partial_locked(&dir, song_id, &format!("unreadable: {err}"));
                None
            }
        }
    }

    fn emit_queue_changed(&self) {
        let status = self.compute_status();
        let _ = self.tx_events.send(StemsEvent::QueueChanged(status));
    }

    fn emit_song_changed(&self, song_id: &str, state: SongStemsState) {
        let _ = self.tx_events.send(StemsEvent::SongChanged {
            song_id: song_id.to_string(),
            state,
        });
    }
}

fn is_active_song(song: &SongRecord) -> bool {
    song.status == SongStatus::Ok && song.duplicate_of.is_none() && song.broken_reason.is_none()
}

fn map_run_on(r: StemsRunOn) -> RunOn {
    match r {
        StemsRunOn::Best => RunOn::Best,
        StemsRunOn::Processor => RunOn::Processor,
        StemsRunOn::GraphicsCard => RunOn::GraphicsCard,
        StemsRunOn::AiAccelerator => RunOn::AiAccelerator,
    }
}

fn map_speed(s: StemsSpeed) -> Speed {
    match s {
        StemsSpeed::Slow => Speed::Slow,
        StemsSpeed::Balanced => Speed::Balanced,
        StemsSpeed::Fast => Speed::Fast,
    }
}

fn resolve_song_audio_path(song: &SongRecord) -> Option<PathBuf> {
    if !song.audio_path.is_empty() {
        let direct = PathBuf::from(&song.audio_path);
        if direct.is_file() {
            return Some(direct);
        }
        let joined = Path::new(&song.folder).join(&song.audio_path);
        if joined.is_file() {
            return Some(joined);
        }
    }
    let folder = Path::new(&song.folder);
    crate::library::resolve_full_audio_file(folder, None).map(PathBuf::from)
}

fn pick_next_job(
    inner: &StemsServiceInner,
    settings: &Settings,
    st: &mut QueueState,
    active_model_id: &str,
) -> Option<(SongRecord, JobOrigin)> {
    // 0. If Sing is on screen with stems_live, prioritize the song being sung.
    if st.sing_on_screen && settings.stems_live {
        if let Some(ref sing_id) = st.singing_song_id.clone() {
            let held = st.held_queue.iter().any(|e| e.song_id == *sing_id);
            if settings.stems_mode != StemsMode::Off || held {
                if let Ok(Some(song)) = inner.store.get_song(sing_id) {
                    if is_active_song(&song)
                        && !song.has_vocals_stem
                        && song.stems_by.is_none()
                        && !song.stems_skipped
                        && !st.failed_songs.contains(&song.id)
                    {
                        st.held_queue.retain(|e| e.song_id != song.id);
                        st.new_songs.retain(|id| id != &song.id);
                        return Some((song, JobOrigin::SingingLive));
                    }
                }
            }
        }
    }

    // 1. Held songs (Get Ready / Split vocals).
    while let Some(entry) = st.held_queue.pop_front() {
        if st.failed_songs.contains(&entry.song_id) {
            continue;
        }
        if let Ok(Some(song)) = inner.store.get_song(&entry.song_id) {
            if is_active_song(&song)
                && !song.has_vocals_stem
                && song.stems_by.is_none()
                && !song.stems_skipped
            {
                st.new_songs.retain(|id| id != &song.id);
                return Some((
                    song,
                    JobOrigin::Held {
                        split_by_hand: entry.split_by_hand,
                    },
                ));
            }
        }
    }

    // 2. Songs added by Get Songs (when mode != Off).
    if settings.stems_mode != StemsMode::Off {
        while let Some(song_id) = st.new_songs.pop_front() {
            if st.failed_songs.contains(&song_id) {
                continue;
            }
            if let Ok(Some(song)) = inner.store.get_song(&song_id) {
                if is_active_song(&song)
                    && !song.has_vocals_stem
                    && song.stems_by.is_none()
                    && !song.stems_skipped
                {
                    return Some((song, JobOrigin::NewSong));
                }
            }
        }

        // 3. Store-backed Get Songs + All songs, fetched in small pages.
        let page_limit = STORE_PAGE_SIZE.saturating_add(st.failed_songs.len() as u32);
        if let Ok(page) = inner
            .store
            .next_songs_to_split(settings.stems_mode, page_limit)
        {
            for song in page {
                if !st.failed_songs.contains(&song.id) {
                    return Some((song, JobOrigin::StoreAuto));
                }
            }
        }
    }

    // 4. Resplit queue (songs split by another model, strictly behind the rest).
    while let Some(song_id) = st.resplit_queue.pop_front() {
        if st.failed_songs.contains(&song_id) {
            continue;
        }
        if let Ok(Some(song)) = inner.store.get_song(&song_id) {
            if is_active_song(&song)
                && !song.stems_skipped
                && song.stems_by.is_some()
                && song.stems_by.as_deref() != Some(active_model_id)
            {
                return Some((song, JobOrigin::Resplit));
            }
        }
    }

    None
}

/// A song the battery pause lets split: the one on Sing, or the one last opened on Get Ready.
fn is_battery_exempt(st: &QueueState, song_id: &str) -> bool {
    (st.sing_on_screen && st.singing_song_id.as_deref() == Some(song_id))
        || st.battery_exempt.as_deref() == Some(song_id)
}

fn requeue_cancelled_job(
    st: &mut QueueState,
    song_id: String,
    origin: JobOrigin,
    preempted: bool,
    sung_split_by_hand: bool,
) {
    match origin {
        JobOrigin::SingingLive => {
            // A sung song the user queued is still wanted: it goes back at the front of the held
            // queue, so it is split once Sing lets it (or at once, if Sing is still on it).
            if !st.held_queue.iter().any(|e| e.song_id == song_id) {
                st.held_queue.push_front(HeldEntry {
                    song_id,
                    split_by_hand: sung_split_by_hand,
                });
            }
        }
        JobOrigin::Held { split_by_hand } => {
            if !st.held_queue.iter().any(|e| e.song_id == song_id) {
                let entry = HeldEntry {
                    song_id,
                    split_by_hand,
                };
                if preempted {
                    // Right behind the song that took its place at the front (Get Ready).
                    let at = st.held_queue.len().min(1);
                    st.held_queue.insert(at, entry);
                } else {
                    st.held_queue.push_front(entry);
                }
            }
        }
        JobOrigin::NewSong => {
            // Not when Get Ready took it over: it splits from the held queue instead.
            let held = st.held_queue.iter().any(|e| e.song_id == song_id);
            if !held && !st.new_songs.iter().any(|id| id == &song_id) {
                st.new_songs.push_front(song_id);
            }
        }
        JobOrigin::StoreAuto => {
            // Still unsplit in the store; will be fetched automatically on resume.
        }
        JobOrigin::Resplit => {
            if !st.resplit_queue.iter().any(|id| id == &song_id) {
                st.resplit_queue.push_front(song_id);
            }
        }
    }
}

fn worker_loop(inner: Arc<StemsServiceInner>) {
    crate::stems::set_low_thread_priority();
    loop {
        // Refresh battery state if the poll interval elapsed.
        let power_changed = {
            let mut st = inner.state.lock();
            if st.shutdown {
                break;
            }
            if st.last_power_poll.elapsed() >= BATTERY_POLL_INTERVAL {
                let sampled = inner.power_monitor.sample();
                let changed = sampled != st.power;
                st.power = sampled;
                st.last_power_poll = Instant::now();
                changed
            } else {
                false
            }
        };
        if power_changed {
            inner.emit_queue_changed();
        }

        let settings = inner.store.get_settings().unwrap_or_default();
        let session_left = inner.close_idle_session();
        // Sleeps no longer than until an idle session is due
        let nap = |wait: std::time::Duration| session_left.map_or(wait, |left| wait.min(left));

        // Try to claim the next job under lock; otherwise wait until woken or 30 s power poll.
        let next = {
            let mut st = inner.state.lock();
            if st.shutdown {
                break;
            }
            if st.removing_generated || inner.pause_reason_locked(&settings, &st).is_some() {
                let wait_for = BATTERY_POLL_INTERVAL
                    .saturating_sub(st.last_power_poll.elapsed())
                    .max(std::time::Duration::from_millis(50));
                inner.wake.wait_for(&mut st, nap(wait_for));
                continue;
            }

            let Some(model_entry) = inner.active_model_entry(&settings) else {
                inner.wake.wait_for(&mut st, nap(BATTERY_POLL_INTERVAL));
                continue;
            };

            let Some((song, origin)) = pick_next_job(&inner, &settings, &mut st, &model_entry.id)
            else {
                let wait_for = BATTERY_POLL_INTERVAL
                    .saturating_sub(st.last_power_poll.elapsed())
                    .max(std::time::Duration::from_millis(50));
                inner.wake.wait_for(&mut st, nap(wait_for));
                continue;
            };

            let cancel = Arc::new(AtomicBool::new(false));
            let duration_s = (song.duration_ms / 1000.0).max(0.0);
            st.active = Some(ActiveJob {
                song_id: song.id.clone(),
                title: song.title.clone(),
                artist: song.artist.clone(),
                duration_s,
                done_s: 0.0,
                progress: 0.0,
                model_id: model_entry.id.clone(),
                run_on: settings.stems_run_on,
                speed_preset: settings.stems_speed,
                origin,
                cancel: Arc::clone(&cancel),
                audio_path: None,
                preempted: false,
                live_start_s: 0.0,
                started_at: Instant::now(),
                last_progress_at: Instant::now(),
                playable_live: false,
                will_be_live: settings.stems_live
                    && matches!(origin, JobOrigin::Held { .. } | JobOrigin::SingingLive),
                last_chunk_audio_s: 0.0,
                last_chunk_wall_s: 0.0,
                chunks_seen: 0,
                ready_at: None,
            });

            (song, origin, model_entry, cancel)
        };

        let (song, origin, model_entry, cancel) = next;
        inner.drop_partial_where(|m| m.model_id == model_entry.id, "the model changed");
        inner.drop_session_unless_model(&model_entry.id);
        let is_resplit = origin == JobOrigin::Resplit;

        let initial_song_state = inner.compute_song_state(&song.id);
        inner.emit_song_changed(&song.id, initial_song_state);
        inner.emit_queue_changed();

        run_single_job(
            &inner,
            &song,
            origin,
            &model_entry,
            &settings,
            &cancel,
            is_resplit,
        );

        // Clear active job and wake any remove_generated() waiter.
        let was_cancelled = cancel.load(Ordering::Relaxed);
        // A sung song goes back as a held one; by hand when the automatic mode is Off.
        let sung_split_by_hand = was_cancelled
            && origin == JobOrigin::SingingLive
            && inner
                .store
                .get_settings()
                .is_ok_and(|s| s.stems_mode == StemsMode::Off);
        {
            let mut st = inner.state.lock();
            let finished = st.active.take();
            if let Some(active) = finished.as_ref() {
                inner.forget_deadline(&active.song_id);
            }
            if was_cancelled && !st.shutdown && !st.removing_generated {
                if let Some(active) = finished {
                    requeue_cancelled_job(
                        &mut st,
                        active.song_id,
                        origin,
                        active.preempted,
                        sung_split_by_hand,
                    );
                }
            }
            inner.worker_idle.notify_all();
        }

        let final_song_state = inner.compute_song_state(&song.id);
        inner.emit_song_changed(&song.id, final_song_state);
        inner.emit_queue_changed();
    }
}

fn run_single_job(
    inner: &Arc<StemsServiceInner>,
    song: &SongRecord,
    origin: JobOrigin,
    model_entry: &ModelEntry,
    settings: &Settings,
    cancel: &Arc<AtomicBool>,
    is_resplit: bool,
) {
    let folder = Path::new(&song.folder);
    let txt_path = Path::new(&song.txt_path);

    // Defensive check: never touch a song that already has its own #VOCALS header on disk.
    if !is_resplit {
        match txt_has_vocals_tag(txt_path) {
            Ok(true) => {
                tracing::info!(
                    song_id = %song.id,
                    txt = %txt_path.display(),
                    "skipping song that already has its own #VOCALS header"
                );
                return;
            }
            Ok(false) => {}
            Err(err) if err.is_not_writable() => {
                mark_song_skipped(inner, song, &err.to_string());
                return;
            }
            Err(err) => {
                tracing::warn!(
                    song_id = %song.id,
                    error = %err,
                    "failed to read song txt before splitting"
                );
                inner.state.lock().failed_songs.insert(song.id.clone());
                return;
            }
        }
    }

    // Fast-fail if the song folder or txt is not writable before running separation.
    if let Err(err) = probe_folder_writable(folder, txt_path) {
        if err.is_not_writable() {
            mark_song_skipped(inner, song, &err.to_string());
        } else {
            tracing::warn!(
                song_id = %song.id,
                folder = %song.folder,
                error = %err,
                "cannot access song folder for stem splitting"
            );
            inner.state.lock().failed_songs.insert(song.id.clone());
        }
        return;
    }

    let Some(audio_path) = resolve_song_audio_path(song) else {
        tracing::warn!(
            song_id = %song.id,
            audio_path = %song.audio_path,
            "missing audio file for stem splitting"
        );
        inner.state.lock().failed_songs.insert(song.id.clone());
        return;
    };

    // Partial work of an earlier run of this song with the same model continues from its covered
    // part: no decode, no restart. Otherwise the song is decoded and split from the start.
    if cancel.load(Ordering::Relaxed) {
        return;
    }
    {
        let mut st = inner.state.lock();
        if let Some(ref mut active) = st.active {
            if active.song_id == song.id {
                active.audio_path = Some(audio_path.clone());
            }
        }
    }
    // A split stopped a moment ago resumes from memory; otherwise from disk, once its save is done.
    let from_memory = inner.take_memory_partial(&song.id, &model_entry.id, &audio_path);
    let (live, mix, resumed) = if let Some(mem) = from_memory {
        inner.memory_resumes.fetch_add(1, Ordering::Relaxed);
        tracing::info!(
            song_id = %song.id,
            model = %model_entry.id,
            covered_s = mem.live.coverage.covered_frames() as f64 / SAMPLE_RATE as f64,
            total_s = mem.live.total_frames as f64 / SAMPLE_RATE as f64,
            "split resumed from the covered part in memory"
        );
        // Playback of the stopped split no longer reads these buffers.
        mem.live
            .playhead_frame
            .store(encore_audio::PLAYHEAD_NOT_PLAYING, Ordering::Release);
        (mem.live, mem.mix, true)
    } else {
        inner.wait_save(&song.id);
        let had_partial = inner.partial_dir(&song.id).is_dir();
        let load_started = Instant::now();
        match inner.load_partial(&song.id, &model_entry.id, &audio_path) {
            Some((live, mix)) => {
                if had_partial {
                    let took = load_started.elapsed().as_secs_f64();
                    inner.record_startup(|t| {
                        t.partial_load_s = StartupTimes::ema(t.partial_load_s, took)
                    });
                }
                tracing::info!(
                    song_id = %song.id,
                    model = %model_entry.id,
                    covered_s = live.coverage.covered_frames() as f64 / SAMPLE_RATE as f64,
                    total_s = live.total_frames as f64 / SAMPLE_RATE as f64,
                    path = %inner.partial_dir(&song.id).display(),
                    "split resumed from the covered part"
                );
                (live, Arc::new(mix), true)
            }
            None => {
                // Decode first so we know exact frame count and duration for accurate progress & ready_in_s.
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let decode_started = Instant::now();
                let mix = match encore_stems::separate::decode_stereo_44k(&audio_path) {
                    Ok(m) => m,
                    Err(err) => {
                        tracing::warn!(
                            song_id = %song.id,
                            audio = %audio_path.display(),
                            error = %err,
                            "failed to decode song audio for stem splitting"
                        );
                        inner.state.lock().failed_songs.insert(song.id.clone());
                        return;
                    }
                };
                let took = decode_started.elapsed().as_secs_f64();
                inner.record_startup(|t| t.decode_s = StartupTimes::ema(t.decode_s, took));
                let live = Arc::new(encore_audio::LiveStems::from_planar_mix(&mix, SAMPLE_RATE));
                (live, Arc::new(mix), false)
            }
        }
    };

    let total_frames = live.total_frames;
    let exact_duration_s = total_frames as f64 / SAMPLE_RATE as f64;
    {
        let mut st = inner.state.lock();
        if let Some(ref mut active) = st.active {
            if active.song_id == song.id && exact_duration_s > 0.0 {
                active.duration_s = exact_duration_s;
            }
        }
    }

    // Every job splits in segments that fill `live`. Only a live job (Get Ready or Sing with
    // stems_live) is registered for playback; the others keep their buffers private until the
    // files are written.
    let live_eligible =
        settings.stems_live && matches!(origin, JobOrigin::Held { .. } | JobOrigin::SingingLive);
    let live_start_frame = if live_eligible {
        live_start_frame_for(&song.id, txt_path, total_frames)
    } else {
        0
    };
    if live_eligible {
        inner
            .live_registry
            .register(&song.id, &audio_path, Arc::clone(&live));
        let live_start_s = live_start_frame as f64 / SAMPLE_RATE as f64;
        tracing::info!(
            song_id = %song.id,
            live_start_s,
            "live split starts at the first sung line"
        );
        let mut st = inner.state.lock();
        if let Some(ref mut active) = st.active {
            if active.song_id == song.id {
                active.live_start_s = live_start_s;
                active.playable_live = true;
            }
        }
        drop(st);
        // Get Ready learns at once that the split is now playable live.
        let state_now = inner.compute_song_state(&song.id);
        inner.emit_song_changed(&song.id, state_now);
    }

    // A resumed job starts with what is already covered, so progress and the wait continue from
    // there instead of from 0.
    if resumed {
        let covered = live.coverage.covered_frames();
        let mut st = inner.state.lock();
        if let Some(ref mut active) = st.active {
            if active.song_id == song.id {
                active.done_s = covered as f64 / SAMPLE_RATE as f64;
                active.progress =
                    (covered as f32 / total_frames.max(1) as f32).clamp(0.0, 1.0) * 0.95;
                active.last_progress_at = Instant::now();
                active.last_chunk_audio_s = 0.0;
                active.last_chunk_wall_s = 0.0;
            }
        }
    }

    // Resolve Run on + Speed for this model.
    let available = available_options();
    let fastest_tested = inner.fastest_tested_provider(&model_entry.id);
    let resolved = resolve_run_on(
        map_run_on(settings.stems_run_on),
        model_entry,
        &available,
        fastest_tested,
    );

    let sep_options = SeparateOptions::new(inner.models.model_dir(&model_entry.id))
        .with_provider(resolved.provider)
        .with_speed(map_speed(settings.stems_speed))
        .with_cache_dir(inner.cache_dir.clone())
        .with_cancel(Arc::clone(cancel));

    let song_id = song.id.clone();
    let pause_on_battery = settings.stems_pause_on_battery;
    // A session kept from the last job runs on for the same model, provider and Speed.
    let session_key: SessionKey = (
        model_entry.id.clone(),
        resolved.provider,
        settings.stems_speed,
    );
    let opened = match inner.take_session(&session_key) {
        Some(opened) => {
            tracing::info!(song_id = %song_id, "split: reusing the open model session");
            inner.record_startup(|t| t.session_open_s = StartupTimes::ema(t.session_open_s, 0.0));
            Ok(opened)
        }
        None => {
            let open_started = Instant::now();
            encore_stems::separate::OpenedModel::open(model_entry, &sep_options).inspect(|_| {
                inner.live_session_opens.fetch_add(1, Ordering::Relaxed);
                let took = open_started.elapsed().as_secs_f64();
                inner.record_startup(|t| {
                    t.session_open_s = StartupTimes::ema(t.session_open_s, took)
                });
                tracing::info!(song_id = %song_id, "split: model session opened once for the job");
            })
        }
    };
    let separation = match opened {
        Ok(mut opened) => {
            {
                let mut st = inner.state.lock();
                if let Some(ref mut active) = st.active {
                    if active.song_id == song_id {
                        active.ready_at = Some(Instant::now());
                    }
                }
            }
            let result = run_live_split(
                inner,
                &song_id,
                &mix,
                &live,
                live_start_frame,
                &mut opened,
                model_entry,
                &sep_options,
                cancel,
                pause_on_battery,
            );
            // The session stays open for the next job, unless the separation failed.
            match &result {
                Ok(_) | Err(encore_stems::Error::Cancelled) => {
                    inner.store_session(session_key, opened);
                }
                Err(_) => {}
            }
            result
        }
        Err(err) => Err(err),
    };

    let separation = match separation {
        Ok(sep) => sep,
        Err(encore_stems::Error::Cancelled) => {
            inner.live_registry.unregister(&song.id, Some(&audio_path));
            inner.keep_stopped_split(
                &song.id,
                &model_entry.id,
                settings.stems_run_on,
                settings.stems_speed,
                &live,
                &mix,
                &audio_path,
            );
            tracing::debug!(song_id = %song.id, "stem separation cancelled");
            return;
        }
        Err(err) => {
            inner.live_registry.unregister(&song.id, Some(&audio_path));
            inner.drop_partial(&song.id, "separation failed");
            tracing::warn!(
                song_id = %song.id,
                model = %model_entry.id,
                error = %err,
                "stem separation failed"
            );
            inner.state.lock().failed_songs.insert(song.id.clone());
            return;
        }
    };

    if cancel.load(Ordering::Relaxed) {
        // Cancelled after the last chunk: the work is complete and kept, so the next run writes
        // the files at once.
        inner.live_registry.unregister(&song.id, Some(&audio_path));
        inner.keep_stopped_split(
            &song.id,
            &model_entry.id,
            settings.stems_run_on,
            settings.stems_speed,
            &live,
            &mix,
            &audio_path,
        );
        return;
    }
    drop(mix);
    live.finish();

    let write_result = write_stems_to_song_folder(song, &separation, is_resplit);
    // The files are the source from now on. A playback already running keeps its own Arc of the
    // live buffers, so only new playbacks are affected; the memory is released here.
    inner.live_registry.unregister(&song.id, Some(&audio_path));
    inner.drop_partial(&song.id, "the song is split");
    match write_result {
        Ok(written) => {
            if let Err(err) = inner.store.set_song_stems(
                &song.id,
                &model_entry.id,
                written.total_bytes,
                &written.vocals_file,
                written.instrumental_file.as_deref(),
            ) {
                tracing::warn!(
                    song_id = %song.id,
                    error = %err,
                    "wrote stems to disk but failed to update store"
                );
            } else {
                tracing::info!(
                    song_id = %song.id,
                    model = %model_entry.id,
                    vocals = %written.vocals_file,
                    instrumental = ?written.instrumental_file,
                    bytes = written.total_bytes,
                    "stems written and recorded"
                );
            }
        }
        Err(WriteStemsError::NotWritable(reason)) => {
            mark_song_skipped(inner, song, &reason);
        }
        Err(WriteStemsError::HasOwnVocals) => {
            tracing::info!(
                song_id = %song.id,
                "song acquired its own #VOCALS header before write; skipping"
            );
        }
        Err(err) => {
            tracing::warn!(
                song_id = %song.id,
                error = %err,
                "failed to write stems to song folder"
            );
            inner.state.lock().failed_songs.insert(song.id.clone());
        }
    }
}

/// Frame where a live split starts: the landing point of the song's intro gap,
/// or 0 when the song has no intro over 10 s. Clamped to the song length.
pub(crate) fn live_start_frame_for(song_id: &str, txt_path: &Path, total_frames: usize) -> usize {
    let song = match encore_core::ultrastar::import(txt_path) {
        Ok((song, _)) => song,
        Err(err) => {
            tracing::warn!(
                song_id = %song_id,
                txt = %txt_path.display(),
                error = %err,
                "could not read the song for its intro; live split starts at 0"
            );
            return 0;
        }
    };
    let landing_ms = encore_core::compute_timeline(&song)
        .gaps
        .iter()
        .find(|gap| gap.kind == encore_core::GapKind::Intro)
        .and_then(|gap| gap.landing_ms);
    landing_ms
        .map(|ms| ((ms / 1000.0) * SAMPLE_RATE as f64).round() as usize)
        .unwrap_or(0)
        .min(total_frames)
}

/// Records split progress on the active job, then tells the UI. `covered_frames` is how much of
/// the song is separated now; a battery change can cancel the job here.
fn report_split_progress(
    inner: &StemsServiceInner,
    song_id: &str,
    cancel: &AtomicBool,
    pause_on_battery: bool,
    covered_frames: usize,
    total_frames: usize,
) {
    let mut should_cancel_battery = false;
    let mut new_chunk = false;
    {
        let mut st = inner.state.lock();
        if st.last_power_poll.elapsed() >= BATTERY_POLL_INTERVAL {
            let sampled = inner.power_monitor.sample();
            st.power = sampled;
            st.last_power_poll = Instant::now();
            // The song about to be sung keeps splitting.
            if sampled.on_battery && pause_on_battery && !is_battery_exempt(&st, song_id) {
                should_cancel_battery = true;
            }
        }
        if let Some(ref mut active) = st.active {
            if active.song_id == song_id {
                // Reserve the last 5% for Ogg Vorbis encoding and atomic header write.
                let raw_frac = if total_frames > 0 {
                    (covered_frames as f32 / total_frames as f32).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let now_s = covered_frames as f64 / SAMPLE_RATE as f64;
                if now_s > active.done_s {
                    new_chunk = true;
                    if active.chunks_seen == 0 {
                        // First audio out of the model: how long the start took after the session
                        // was ready (decoding and the session are measured apart).
                        if let Some(ready_at) = active.ready_at {
                            let took = ready_at.elapsed().as_secs_f64();
                            inner.record_startup(|t| {
                                t.first_chunk_s = StartupTimes::ema(t.first_chunk_s, took)
                            });
                        }
                        // Its time includes the start, so it says nothing about the next chunk.
                        active.last_chunk_wall_s = 0.0;
                    } else {
                        active.last_chunk_wall_s = active.last_progress_at.elapsed().as_secs_f64();
                    }
                    active.last_chunk_audio_s = now_s - active.done_s;
                    active.chunks_seen += 1;
                }
                active.done_s = now_s;
                active.progress = raw_frac * 0.95;
                active.last_progress_at = Instant::now();
            }
        }
    }
    if should_cancel_battery {
        cancel.store(true, Ordering::Relaxed);
    }
    if new_chunk {
        // New information: waits on Get Ready are counted again from this chunk.
        inner.forget_all_deadlines();
    }
    let song_state = inner.compute_song_state(song_id);
    inner.emit_song_changed(song_id, song_state);
    inner.emit_queue_changed();
}

/// The next live segment `(start, end)` to separate. While the song plays and the playhead is
/// not covered (a seek, or the split fell behind), it starts [`LIVE_LEAD_FRAMES`] ahead of the
/// playhead, because the full mix plays meanwhile. While a seek waits for the split (`waiting`),
/// nothing plays until the playhead is covered, so it starts right at the playhead. Otherwise it starts at the first uncovered block at or after `target`. When
/// everything from there is covered, the fill starts at the beginning of the song. Starts are
/// block aligned, and a segment is about 30 s long.
pub(crate) fn next_live_segment(
    coverage: &encore_audio::CoverageMap,
    target: usize,
    playing: bool,
    waiting: bool,
) -> Option<(usize, usize)> {
    let total = coverage.total_frames();
    let from = if playing && !waiting && !coverage.is_covered(target) {
        (target + LIVE_LEAD_FRAMES).min(total.saturating_sub(1))
    } else {
        target
    };
    let start = coverage
        .first_uncovered_from(from)
        .or_else(|| coverage.first_uncovered_from(0))?;
    Some((start, (start + LIVE_SEGMENT_FRAMES).min(total)))
}

/// True when the playhead has left the span a segment serves, so the segment is stopped and the
/// split restarts from the playhead.
///
/// The span runs from the segment's target (or its start, when earlier), less a little slack, to
/// the segment's end. Normal playback approaching the segment stays inside it. A segment chosen
/// ahead of the playhead also ends its span at its end. A playhead that reached the segment's
/// start before its frames are written (the split is slower than real time) has overtaken it.
pub(crate) fn playhead_left_segment(
    now: usize,
    target: usize,
    start: usize,
    end: usize,
    now_covered: bool,
) -> bool {
    let lo = target.min(start).saturating_sub(LIVE_SEEK_SLACK_FRAMES);
    let hi = if start >= target { end } else { usize::MAX };
    now < lo || now > hi || (now >= start && !now_covered)
}

/// True while playback reads the live stems (the playhead is set).
fn playing_now(playhead: &std::sync::atomic::AtomicUsize) -> bool {
    playhead.load(Ordering::Acquire) != encore_audio::PLAYHEAD_NOT_PLAYING
}

/// Splits a song in segments that fill `live` (every job; a live job's segments follow the
/// playhead). A job that resumes skips the blocks already covered. While the song
/// plays, the next segment starts at the first uncovered block at or after the playhead; before
/// it plays, at the first uncovered block after the landing point. When everything from there
/// is covered, the rest (the intro included) is filled from the start. A segment is restarted when
/// the playhead moves outside it. Returns the complete stems when every block is covered.
#[allow(clippy::too_many_arguments)]
fn run_live_split(
    inner: &Arc<StemsServiceInner>,
    song_id: &str,
    mix: &[Vec<f32>; 2],
    live: &encore_audio::LiveStems,
    landing_frame: usize,
    opened: &mut encore_stems::separate::OpenedModel,
    model_entry: &ModelEntry,
    sep_options: &SeparateOptions,
    cancel: &Arc<AtomicBool>,
    pause_on_battery: bool,
) -> encore_stems::Result<encore_stems::separate::Separation> {
    let total = live.total_frames;
    let coverage = &live.coverage;
    let playhead = &live.playhead_frame;
    let target_now = || {
        let p = playhead.load(Ordering::Acquire);
        if p == encore_audio::PLAYHEAD_NOT_PLAYING {
            landing_frame
        } else {
            p.min(total)
        }
    };

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(encore_stems::Error::Cancelled);
        }
        let target = target_now();
        let playing = playhead.load(Ordering::Acquire) != encore_audio::PLAYHEAD_NOT_PLAYING;
        let Some((start, end)) = next_live_segment(
            coverage,
            target,
            playing,
            live.waiting.load(Ordering::Acquire),
        ) else {
            break;
        };
        let ext_start = start.saturating_sub(LIVE_SEGMENT_CONTEXT_FRAMES);
        let ext_end = (end + LIVE_SEGMENT_CONTEXT_FRAMES).min(total);
        let seg_cancel = Arc::new(AtomicBool::new(false));
        let options = sep_options.clone().with_cancel(Arc::clone(&seg_cancel));
        let segment_mix = [
            mix[0][ext_start..ext_end].to_vec(),
            mix[1][ext_start..ext_end].to_vec(),
        ];
        let covered_before = coverage.covered_frames();
        tracing::info!(
            song_id = %song_id,
            start_s = start as f64 / SAMPLE_RATE as f64,
            end_s = end as f64 / SAMPLE_RATE as f64,
            target_s = target as f64 / SAMPLE_RATE as f64,
            "live split: segment started"
        );

        let overtook = std::cell::Cell::new(false);
        let result = opened.separate(
            &segment_mix,
            model_entry,
            &options,
            |chunk_start, vocals_chunk, inst_chunk| {
                // The chunk is final: its owned frames go into the live buffers now, so playback
                // can use them before the segment is complete.
                let chunk_from = ext_start + chunk_start;
                let chunk_to = chunk_from + vocals_chunk[0].len();
                let part = chunk_from.max(start)..chunk_to.min(end);
                if !part.is_empty() {
                    let first = part.start == start;
                    live.write_segment_part(chunk_from, vocals_chunk, inst_chunk, part, first);
                }
                let done_here = (ext_start + chunk_start + vocals_chunk[0].len())
                    .saturating_sub(start)
                    .min(end - start);
                // The playhead left the segment's span (a seek), or reached its start before its
                // frames were written: stop, and start from the playhead again.
                if playing_now(playhead) {
                    let now = target_now();
                    let now_covered = coverage.is_covered(now);
                    if playhead_left_segment(now, target, start, end, now_covered) {
                        overtook.set(now >= start && !now_covered);
                        seg_cancel.store(true, Ordering::Relaxed);
                    }
                }
                if cancel.load(Ordering::Relaxed) {
                    seg_cancel.store(true, Ordering::Relaxed);
                }
                report_split_progress(
                    inner,
                    song_id,
                    cancel,
                    pause_on_battery,
                    covered_before + done_here,
                    total,
                );
            },
        );

        match result {
            Ok(sep) => {
                // The segment's tail, into the next segment's first frames (see write_segment_tail).
                live.write_segment_tail(
                    ext_start,
                    [&sep.vocals[0], &sep.vocals[1]],
                    [&sep.instrumental[0], &sep.instrumental[1]],
                    end,
                );
                tracing::info!(
                    song_id = %song_id,
                    covered_s = coverage.covered_frames() as f64 / SAMPLE_RATE as f64,
                    total_s = total as f64 / SAMPLE_RATE as f64,
                    "live split: segment written"
                );
            }
            Err(encore_stems::Error::Cancelled) if !cancel.load(Ordering::Relaxed) => {
                if overtook.get() {
                    tracing::info!(
                        song_id = %song_id,
                        playhead_s = target_now() as f64 / SAMPLE_RATE as f64,
                        "live split: playhead overtook the segment, restarting {} s ahead of it",
                        LIVE_LEAD_FRAMES / SAMPLE_RATE as usize
                    );
                } else {
                    tracing::info!(
                        song_id = %song_id,
                        playhead_s = target_now() as f64 / SAMPLE_RATE as f64,
                        "live split: playhead moved (seek), restarting at the new position"
                    );
                }
            }
            Err(err) => return Err(err),
        }
    }

    let (vocals, instrumental) = live.planar_stems();
    Ok(encore_stems::separate::Separation {
        sample_rate: SAMPLE_RATE,
        vocals,
        instrumental,
    })
}

fn mark_song_skipped(inner: &StemsServiceInner, song: &SongRecord, reason: &str) {
    tracing::warn!(
        song_id = %song.id,
        folder = %song.folder,
        reason = %reason,
        "skipping stem split: song folder is not writable"
    );
    if let Err(err) = inner.store.set_song_stems_skipped(&song.id, true) {
        tracing::warn!(
            song_id = %song.id,
            error = %err,
            "failed to mark song stems_skipped in store"
        );
    }
}
