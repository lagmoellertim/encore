use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;

use crate::host::PluginHost;
use crate::process::{PluginError, NO_TIMEOUT};
use crate::protocol::{DownloadParams, DownloadProgressParams, DownloadResult, RequestId};
use crate::sources::merge::StoreSong;
use encore_core::ultrastar::writer::SongWriter;
use encore_store::{PendingSong, Store};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum DownloadState {
    Waiting,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DownloadJob {
    pub id: String,
    pub song: StoreSong,
    pub result_id: String,
    pub state: DownloadState,
    pub step: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fraction: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub warnings: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub song_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SongAddedEvent {
    pub song_id: String,
    pub title: String,
    /// The download job that got the song.
    pub job_id: String,
    /// The pending row the song replaced (`pending:<job id>`), now gone.
    pub pending_id: String,
}

pub type DownloadsChangedCallback = Arc<dyn Fn(Vec<DownloadJob>) + Send + Sync + 'static>;
pub type SongAddedCallback = Arc<dyn Fn(SongAddedEvent) + Send + Sync + 'static>;

struct DownloadManagerInner {
    host: PluginHost,
    store: Store,
    cache_root: PathBuf,
    progress_timeout: Mutex<Duration>,
    jobs: Mutex<Vec<DownloadJob>>,
    active_tasks: Mutex<HashMap<String, tokio::task::JoinHandle<()>>>,
    active_requests: Mutex<HashMap<String, (String, RequestId)>>,
    req_counter: AtomicU64,
    on_downloads_changed: Mutex<Option<DownloadsChangedCallback>>,
    on_song_added: Mutex<Option<SongAddedCallback>>,
    tx_changed: broadcast::Sender<Vec<DownloadJob>>,
    tx_song_added: broadcast::Sender<SongAddedEvent>,
}

impl DownloadManagerInner {
    fn notify_downloads_changed(&self) {
        let current_jobs = self.jobs.lock().clone();
        let _ = self.tx_changed.send(current_jobs.clone());
        let cb_opt = self.on_downloads_changed.lock().clone();
        if let Some(cb) = cb_opt {
            cb(current_jobs);
        }
    }

    fn notify_song_added(&self, event: SongAddedEvent) {
        let _ = self.tx_song_added.send(event.clone());
        let cb_opt = self.on_song_added.lock().clone();
        if let Some(cb) = cb_opt {
            cb(event);
        }
    }

    fn pump(self: &Arc<Self>) {
        loop {
            let mut to_start = None;
            {
                let mut jobs = self.jobs.lock();
                let mut running_count = 0;
                for j in jobs.iter() {
                    if j.state == DownloadState::Running {
                        running_count += 1;
                    }
                }

                if running_count < 3 {
                    if let Some(waiting) =
                        jobs.iter_mut().find(|j| j.state == DownloadState::Waiting)
                    {
                        waiting.state = DownloadState::Running;
                        to_start = Some((
                            waiting.id.clone(),
                            waiting.song.clone(),
                            waiting.result_id.clone(),
                        ));
                    }
                }
            }

            if let Some((job_id, _song, _result_id)) = to_start {
                let staging_dir = self.cache_root.join("staging").join(&job_id);
                let _ = std::fs::create_dir_all(&staging_dir);

                self.notify_downloads_changed();

                let worker_inner = Arc::clone(self);
                let worker_job_id = job_id.clone();
                let handle = if let Ok(rt) = tokio::runtime::Handle::try_current() {
                    rt.spawn(async move {
                        run_download_job(worker_inner, worker_job_id).await;
                    })
                } else {
                    let (tx, rx) = tokio::sync::oneshot::channel();
                    std::thread::spawn(move || {
                        if let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
                            .enable_all()
                            .build()
                        {
                            rt.block_on(async {
                                let task = tokio::spawn(async move {
                                    run_download_job(worker_inner, worker_job_id).await;
                                });
                                let _ = tx.send(task);
                            });
                        }
                    });
                    if let Ok(task) = rx.blocking_recv() {
                        task
                    } else {
                        continue;
                    }
                };

                self.active_tasks.lock().insert(job_id, handle);
            } else {
                break;
            }
        }
    }
}

#[derive(Clone)]
pub struct DownloadManager {
    inner: Arc<DownloadManagerInner>,
}

impl DownloadManager {
    pub fn new(host: PluginHost, store: Store, cache_root: PathBuf) -> Self {
        let (tx_changed, _) = broadcast::channel(64);
        let (tx_song_added, _) = broadcast::channel(64);

        let inner = Arc::new(DownloadManagerInner {
            host,
            store,
            cache_root,
            progress_timeout: Mutex::new(Duration::from_secs(60)),
            jobs: Mutex::new(Vec::new()),
            active_tasks: Mutex::new(HashMap::new()),
            active_requests: Mutex::new(HashMap::new()),
            req_counter: AtomicU64::new(100),
            on_downloads_changed: Mutex::new(None),
            on_song_added: Mutex::new(None),
            tx_changed,
            tx_song_added,
        });

        Self { inner }
    }

    pub fn host(&self) -> &PluginHost {
        &self.inner.host
    }

    pub fn store(&self) -> &Store {
        &self.inner.store
    }

    pub fn cache_root(&self) -> &Path {
        &self.inner.cache_root
    }

    pub fn set_progress_timeout(&self, timeout: Duration) {
        *self.inner.progress_timeout.lock() = timeout;
    }

    pub fn on_downloads_changed<F>(&self, callback: F)
    where
        F: Fn(Vec<DownloadJob>) + Send + Sync + 'static,
    {
        *self.inner.on_downloads_changed.lock() = Some(Arc::new(callback));
    }

    pub fn on_song_added<F>(&self, callback: F)
    where
        F: Fn(SongAddedEvent) + Send + Sync + 'static,
    {
        *self.inner.on_song_added.lock() = Some(Arc::new(callback));
    }

    pub fn subscribe_downloads_changed(&self) -> broadcast::Receiver<Vec<DownloadJob>> {
        self.inner.tx_changed.subscribe()
    }

    pub fn subscribe_song_added(&self) -> broadcast::Receiver<SongAddedEvent> {
        self.inner.tx_song_added.subscribe()
    }

    /// Starts a download for the given song (or specific version). Returns the unique job ID.
    pub fn start(&self, song: StoreSong, result_id: Option<String>) -> String {
        let job_id = uuid::Uuid::new_v4().to_string();
        let chosen_result_id = result_id
            .or_else(|| song.versions.first().map(|v| v.result_id.clone()))
            .unwrap_or_else(|| song.key.clone());

        let job = DownloadJob {
            id: job_id.clone(),
            song,
            result_id: chosen_result_id,
            state: DownloadState::Waiting,
            step: "Waiting".to_string(),
            fraction: None,
            message: None,
            warnings: Vec::new(),
            song_id: None,
        };

        let pending = pending_song_for(&job_id, &job.song, &self.inner.cache_root);
        if let Err(e) = self.inner.store.insert_pending_song(&pending) {
            tracing::warn!("Could not add pending row for download {job_id}: {e}");
        }

        {
            let mut jobs = self.inner.jobs.lock();
            jobs.push(job);
        }

        self.inner.notify_downloads_changed();
        self.inner.pump();
        job_id
    }

    /// Cancel a running or waiting download job:
    /// - Sends $/cancel to the plugin if running
    /// - Deletes staging folder
    /// - Removes job from the list
    pub async fn cancel(&self, id: &str) -> bool {
        let task_handle = {
            let mut tasks = self.inner.active_tasks.lock();
            tasks.remove(id)
        };

        if let Some(handle) = task_handle {
            handle.abort();
        }

        let req_info = {
            let mut reqs = self.inner.active_requests.lock();
            reqs.remove(id)
        };

        if let Some((source_id, req_id)) = req_info {
            let _ = self.inner.host.cancel_request(&source_id, req_id).await;
        }

        let staging_dir = self.inner.cache_root.join("staging").join(id);
        let _ = tokio::fs::remove_dir_all(&staging_dir).await;

        let removed = {
            let mut jobs = self.inner.jobs.lock();
            if let Some(pos) = jobs.iter().position(|j| j.id == id) {
                jobs.remove(pos);
                true
            } else {
                false
            }
        };
        let _ = self.inner.store.remove_pending(id);

        if removed {
            self.inner.notify_downloads_changed();
            self.inner.pump();
        }

        removed
    }

    /// Retries a failed download job from the start.
    pub fn retry(&self, id: &str) -> bool {
        let mut retried = false;
        {
            let mut jobs = self.inner.jobs.lock();
            if let Some(j) = jobs.iter_mut().find(|j| j.id == id) {
                if j.state == DownloadState::Failed {
                    j.state = DownloadState::Waiting;
                    j.step = "Waiting".to_string();
                    j.fraction = None;
                    j.message = None;
                    j.warnings.clear();
                    j.song_id = None;
                    retried = true;
                }
            }
        }
        if retried {
            let _ = self.inner.store.set_pending_waiting(id);
        }

        if retried {
            self.inner.notify_downloads_changed();
            self.inner.pump();
        }

        retried
    }

    /// Removes a finished or failed download job from the list.
    pub fn remove(&self, id: &str) -> bool {
        let staging_dir = self.inner.cache_root.join("staging").join(id);
        let _ = std::fs::remove_dir_all(&staging_dir);

        let removed = {
            let mut jobs = self.inner.jobs.lock();
            if let Some(pos) = jobs.iter().position(|j| {
                j.id == id && (j.state == DownloadState::Done || j.state == DownloadState::Failed)
            }) {
                jobs.remove(pos);
                true
            } else {
                false
            }
        };
        if removed {
            let _ = self.inner.store.remove_pending(id);
        }

        if removed {
            self.inner.notify_downloads_changed();
            self.inner.pump();
        }

        removed
    }

    /// Removes all finished (done) download jobs from the list.
    pub fn clear_finished(&self) {
        let mut removed = false;
        {
            let mut jobs = self.inner.jobs.lock();
            let initial_len = jobs.len();
            for j in jobs.iter().filter(|j| j.state == DownloadState::Done) {
                let _ = self.inner.store.remove_pending(&j.id);
            }
            jobs.retain(|j| j.state != DownloadState::Done);
            if jobs.len() != initial_len {
                removed = true;
            }
        }

        if removed {
            self.inner.notify_downloads_changed();
        }
    }

    /// Returns a snapshot of all download jobs in the queue.
    pub fn list(&self) -> Vec<DownloadJob> {
        self.inner.jobs.lock().clone()
    }

    /// Returns a single job by id if found.
    pub fn get(&self, id: &str) -> Option<DownloadJob> {
        self.inner.jobs.lock().iter().find(|j| j.id == id).cloned()
    }
}

/// The plugin's part of a download fills 0 to 0.9 of the job's fraction.
const PLUGIN_END: f64 = 0.9;
/// Checking fills 0.9 to 0.95, Adding to library 0.95 to 1.
const CHECKING_END: f64 = 0.95;

/// Maps a download's steps onto one fraction from 0 to 1 that never goes down.
#[derive(Debug, Default)]
struct OverallProgress {
    value: f64,
    step_id: Option<String>,
    base: f64,
    next: f64,
}

impl OverallProgress {
    /// A `download/progress` message. With `overall` the plugin's part maps to 0 to 0.9.
    /// Without it each new step moves the base halfway from the current value to 0.9,
    /// and the step's fraction fills the slice from there to the next halfway point.
    fn plugin(&mut self, step_id: &str, fraction: Option<f64>, overall: Option<f64>) -> f64 {
        let new_step = self.step_id.as_deref() != Some(step_id);
        if new_step {
            self.base = if self.step_id.is_none() {
                self.value
            } else {
                self.value + (PLUGIN_END - self.value) / 2.0
            };
            self.next = self.base + (PLUGIN_END - self.base) / 2.0;
            self.step_id = Some(step_id.to_string());
        }
        let candidate = match overall {
            Some(o) => PLUGIN_END * o.clamp(0.0, 1.0),
            None => self.base + fraction.unwrap_or(0.0).clamp(0.0, 1.0) * (self.next - self.base),
        };
        self.raise(candidate.min(PLUGIN_END))
    }

    fn raise(&mut self, candidate: f64) -> f64 {
        if candidate > self.value {
            self.value = candidate.min(1.0);
        }
        self.value
    }
}

async fn run_download_job(manager: Arc<DownloadManagerInner>, job_id: String) {
    let (song, result_id) = {
        let jobs = manager.jobs.lock();
        let Some(j) = jobs.iter().find(|j| j.id == job_id) else {
            return;
        };
        (j.song.clone(), j.result_id.clone())
    };

    let staging_dir = manager.cache_root.join("staging").join(&job_id);
    if let Err(e) = tokio::fs::create_dir_all(&staging_dir).await {
        fail_job(
            &manager,
            &job_id,
            format!("Failed to create staging dir: {e}"),
            &staging_dir,
        )
        .await;
        return;
    }

    let req_id_num = manager.req_counter.fetch_add(1, Ordering::Relaxed);
    let req_id = RequestId::Number(req_id_num as i64);

    manager
        .active_requests
        .lock()
        .insert(job_id.clone(), (song.source_id.clone(), req_id.clone()));

    let mut notif_rx = manager.host.notifications(&song.source_id).ok();
    let mut progress = OverallProgress::default();

    {
        let mut jobs = manager.jobs.lock();
        if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
            j.step = "Notes".to_string();
            j.fraction = Some(0.0);
        }
    }
    manager.notify_downloads_changed();

    let params = DownloadParams {
        result_id: result_id.clone(),
        staging_dir: staging_dir.clone(),
    };
    let params_val = serde_json::to_value(&params).unwrap_or(serde_json::Value::Null);

    let progress_timeout = *manager.progress_timeout.lock();
    let mut last_progress = tokio::time::Instant::now();

    // A download has no overall timeout: the progress watchdog below, a cancel or a crash end it.
    let request_fut = manager.host.request_with_id(
        &song.source_id,
        req_id.clone(),
        "download",
        params_val,
        Some(NO_TIMEOUT),
    );
    tokio::pin!(request_fut);

    let download_result: Result<DownloadResult, String> = loop {
        let now = tokio::time::Instant::now();
        let remaining = progress_timeout.saturating_sub(now.duration_since(last_progress));
        if remaining.is_zero() {
            let _ = manager
                .host
                .cancel_request(&song.source_id, req_id.clone())
                .await;
            break Err(format!("{} stopped responding", song.source_name));
        }

        tokio::select! {
            res = &mut request_fut => {
                match res {
                    Ok(val) => {
                        match serde_json::from_value::<DownloadResult>(val) {
                            Ok(dr) => break Ok(dr),
                            Err(e) => break Err(format!("Invalid download response: {e}")),
                        }
                    }
                    Err(PluginError::Remote { code: 1, message, .. }) => {
                        let current_step = {
                            let jobs = manager.jobs.lock();
                            jobs.iter().find(|j| j.id == job_id).map(|j| j.step.clone()).unwrap_or_else(|| "Notes".to_string())
                        };
                        break Err(format!("{}: {}", current_step, message));
                    }
                    Err(PluginError::Cancelled) => {
                        // Cancelled via cancel()
                        let _ = tokio::fs::remove_dir_all(&staging_dir).await;
                        manager.active_requests.lock().remove(&job_id);
                        manager.active_tasks.lock().remove(&job_id);
                        return;
                    }
                    Err(_) => {
                        break Err(format!("{} stopped responding", song.source_name));
                    }
                }
            }
            notif_opt = async {
                if let Some(rx) = notif_rx.as_mut() {
                    rx.recv().await.ok()
                } else {
                    None
                }
            } => {
                if let Some(notif) = notif_opt {
                    if notif.method == "download/progress" {
                        if let Some(p_val) = notif.params {
                            if let Ok(prog) = serde_json::from_value::<DownloadProgressParams>(p_val) {
                                if prog.request_id == req_id {
                                    last_progress = tokio::time::Instant::now();
                                    let fraction = progress.plugin(&prog.step.id, prog.fraction, prog.overall);
                                    {
                                        let mut jobs = manager.jobs.lock();
                                        if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
                                            j.step = prog.step.name;
                                            j.fraction = Some(fraction);
                                        }
                                    }
                                    manager.notify_downloads_changed();
                                }
                            }
                        }
                    }
                }
            }
            _ = tokio::time::sleep(remaining) => {
                let _ = manager.host.cancel_request(&song.source_id, req_id.clone()).await;
                break Err(format!("{} stopped responding", song.source_name));
            }
        }
    };

    manager.active_requests.lock().remove(&job_id);

    let download_res = match download_result {
        Ok(res) => res,
        Err(err_msg) => {
            fail_job(&manager, &job_id, err_msg, &staging_dir).await;
            return;
        }
    };

    // Checking phase
    {
        let mut jobs = manager.jobs.lock();
        if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
            j.step = "Checking".to_string();
            j.fraction = Some(progress.raise(PLUGIN_END));
        }
    }
    manager.notify_downloads_changed();

    let check_res = tokio::task::spawn_blocking({
        let staging_dir = staging_dir.clone();
        let notes_file = download_res.notes.clone();
        move || check_song_folder(&staging_dir, &notes_file)
    })
    .await;

    let check_outcome = match check_res {
        Ok(Ok(outcome)) => outcome,
        Ok(Err(err_msg)) => {
            fail_job(&manager, &job_id, err_msg, &staging_dir).await;
            return;
        }
        Err(e) => {
            fail_job(
                &manager,
                &job_id,
                format!("Checking failed: {e}"),
                &staging_dir,
            )
            .await;
            return;
        }
    };

    {
        let mut jobs = manager.jobs.lock();
        if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
            j.warnings = check_outcome.warnings.clone();
            j.step = "Adding to library".to_string();
            j.fraction = Some(progress.raise(CHECKING_END));
        }
    }
    manager.notify_downloads_changed();

    // Adding to library phase
    let add_res = tokio::task::spawn_blocking({
        let store = manager.store.clone();
        let staging_dir = staging_dir.clone();
        let notes_file = download_res.notes.clone();
        let artist = check_outcome.artist;
        let title = check_outcome.title;
        let source_id = song.source_id.clone();
        let result_id = result_id.clone();
        let job_id = job_id.clone();
        move || {
            add_to_library(
                &store,
                &staging_dir,
                &notes_file,
                &artist,
                &title,
                &source_id,
                &result_id,
                &job_id,
            )
        }
    })
    .await;

    match add_res {
        Ok(Ok((song_id, final_title))) => {
            let _ = tokio::fs::remove_dir_all(&staging_dir).await;
            {
                let mut jobs = manager.jobs.lock();
                if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
                    j.fraction = Some(progress.raise(1.0));
                }
            }
            manager.notify_downloads_changed();
            {
                let mut jobs = manager.jobs.lock();
                if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
                    j.state = DownloadState::Done;
                    j.song_id = Some(song_id.clone());
                    j.fraction = None;
                }
            }
            manager.notify_downloads_changed();
            manager.notify_song_added(SongAddedEvent {
                song_id,
                title: final_title,
                pending_id: PendingSong::row_id(&job_id),
                job_id: job_id.clone(),
            });
        }
        Ok(Err(err)) => {
            fail_job(&manager, &job_id, err, &staging_dir).await;
            return;
        }
        Err(e) => {
            fail_job(
                &manager,
                &job_id,
                format!("Library import failed: {e}"),
                &staging_dir,
            )
            .await;
            return;
        }
    }

    manager.active_tasks.lock().remove(&job_id);
    manager.pump();
}

async fn fail_job(
    manager: &Arc<DownloadManagerInner>,
    job_id: &str,
    err_msg: String,
    staging_dir: &Path,
) {
    let _ = tokio::fs::remove_dir_all(staging_dir).await;
    manager.active_requests.lock().remove(job_id);
    manager.active_tasks.lock().remove(job_id);

    let _ = manager.store.set_pending_failed(job_id, &err_msg);
    {
        let mut jobs = manager.jobs.lock();
        if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
            j.state = DownloadState::Failed;
            j.message = Some(err_msg);
            j.fraction = None;
        }
    }

    manager.notify_downloads_changed();
    manager.pump();
}

struct CheckOutcome {
    artist: String,
    title: String,
    warnings: Vec<String>,
}

fn check_song_folder(staging_dir: &Path, notes_rel_path: &str) -> Result<CheckOutcome, String> {
    let txt_path = staging_dir.join(notes_rel_path);
    if !txt_path.is_file() {
        return Err(format!("Missing notes file: {notes_rel_path}"));
    }

    let (song, _) =
        encore_core::ultrastar::import(&txt_path).map_err(|e| format!("Invalid song file: {e}"))?;

    let total_notes: usize = song
        .parts
        .iter()
        .map(|p| p.lines.iter().map(|l| l.notes.len()).sum::<usize>())
        .sum();
    if total_notes == 0 {
        return Err("Song has no notes".to_string());
    }

    let mut warnings = Vec::new();
    let folder_entries = encore_store::scan::FolderEntries::read(staging_dir);

    // Audio checking: audio must decode and last until the last note
    let audio_file = folder_entries
        .resolve_full_audio_file(
            staging_dir,
            if song.header.mp3.is_empty() {
                None
            } else {
                Some(&song.header.mp3)
            },
        )
        .or_else(|| {
            folder_entries.resolve_backing_file(
                staging_dir,
                if song.header.mp3.is_empty() {
                    None
                } else {
                    Some(&song.header.mp3)
                },
                song.header.vocals.is_some(),
            )
        });

    let audio_path = match audio_file {
        Some(a) => a,
        None => return Err("Audio: can't be played".to_string()),
    };

    let audio_decoded = encore_audio::input::read_audio_file(&audio_path);
    let (samples, sample_rate, channels) = match audio_decoded {
        Ok(res) => res,
        Err(_) => return Err("Audio: can't be played".to_string()),
    };

    let duration_ms = (samples.len() as f64 / (sample_rate as f64 * channels as f64)) * 1000.0;
    if duration_ms < song.total_duration_ms {
        return Err("Audio: can't be played".to_string());
    }

    // Video checking: if present, probe with ffmpeg. Strip #VIDEO on failure.
    if let Some(ref video_name) = song.header.video {
        let video_ok = if let Some(video_full) = folder_entries.resolve_media_file(
            staging_dir,
            Some(video_name),
            &["mp4", "webm", "mkv", "avi", "mov"],
        ) {
            if let Some(ffmpeg_bin) = encore_audio::ffmpeg_path() {
                let mut probe = std::process::Command::new(&ffmpeg_bin);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    probe.creation_flags(crate::process::CREATE_NO_WINDOW);
                }
                let out = probe
                    .arg("-hide_banner")
                    .arg("-i")
                    .arg(&video_full)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::piped())
                    .output();
                match out {
                    Ok(o) => {
                        let stderr = String::from_utf8_lossy(&o.stderr);
                        stderr.contains("Video:")
                    }
                    Err(_) => false,
                }
            } else {
                false
            }
        } else {
            false
        };

        if !video_ok {
            let _ = SongWriter::remove_tag_in_file(&txt_path, "VIDEO");
            warnings.push("Added without video".to_string());
        }
    }

    // Cover checking: readable image or remove #COVER line with warning
    if let Some(ref cover_name) = song.header.cover {
        let cover_ok = if let Some(cover_full) = folder_entries.resolve_media_file(
            staging_dir,
            Some(cover_name),
            &["jpg", "jpeg", "png", "webp"],
        ) {
            image::open(&cover_full).is_ok()
        } else {
            false
        };

        if !cover_ok {
            let _ = SongWriter::remove_tag_in_file(&txt_path, "COVER");
            warnings.push("Added without cover".to_string());
        }
    }

    // Background checking: readable image or remove #BACKGROUND line with warning
    if let Some(ref bg_name) = song.header.background {
        let bg_ok = if let Some(bg_full) = folder_entries.resolve_media_file(
            staging_dir,
            Some(bg_name),
            &["jpg", "jpeg", "png", "webp"],
        ) {
            image::open(&bg_full).is_ok()
        } else {
            false
        };

        if !bg_ok {
            let _ = SongWriter::remove_tag_in_file(&txt_path, "BACKGROUND");
            warnings.push("Added without background".to_string());
        }
    }

    // Vocals checking: audio decodes or remove #VOCALS
    if let Some(ref vocals_name) = song.header.vocals {
        let vocals_ok = if let Some(vocals_full) =
            folder_entries.resolve_vocal_file(staging_dir, Some(vocals_name))
        {
            encore_audio::input::read_audio_file(&vocals_full).is_ok()
        } else {
            false
        };

        if !vocals_ok {
            let _ = SongWriter::remove_tag_in_file(&txt_path, "VOCALS");
            warnings.push("Added without vocals".to_string());
        }
    }

    // Instrumental checking: audio decodes or remove #INSTRUMENTAL
    if let Some(ref inst_name) = song.header.instrumental {
        let inst_ok = if let Some(inst_full) =
            folder_entries.resolve_backing_file(staging_dir, Some(inst_name), true)
        {
            encore_audio::input::read_audio_file(&inst_full).is_ok()
        } else {
            false
        };

        if !inst_ok {
            let _ = SongWriter::remove_tag_in_file(&txt_path, "INSTRUMENTAL");
            warnings.push("Added without instrumental".to_string());
        }
    }

    Ok(CheckOutcome {
        artist: song.header.artist,
        title: song.header.title,
        warnings,
    })
}

/// The pending row for a job: what the store card shows, with the cover file it has cached.
fn pending_song_for(job_id: &str, song: &StoreSong, cache_root: &Path) -> PendingSong {
    PendingSong {
        job_id: job_id.to_string(),
        title: song.title.clone(),
        artist: song.artist.clone(),
        year: song.year,
        genre: song.genre.clone(),
        is_duet: song.duet.unwrap_or(false),
        has_video: song.has_video.unwrap_or(false),
        cover_path: song
            .cover
            .as_deref()
            .and_then(|c| crate::sources::covers::cached_cover_file(cache_root, c))
            .map(|p| p.to_string_lossy().into_owned()),
    }
}

fn sanitize_name(s: &str) -> String {
    let sanitized: String = s
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c => c,
        })
        .collect();
    let trimmed = sanitized.trim();
    if trimmed.is_empty() {
        "Unknown".to_string()
    } else {
        trimmed.to_string()
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else {
            std::fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn add_to_library(
    store: &Store,
    staging_dir: &Path,
    notes_rel_path: &str,
    artist: &str,
    title: &str,
    source_id: &str,
    result_id: &str,
    job_id: &str,
) -> Result<(String, String), String> {
    // Only the debug-build fallback below reassigns it.
    #[cfg_attr(not(debug_assertions), allow(unused_mut))]
    let mut folders = store.get_library_folders().map_err(|e| e.to_string())?;
    #[cfg(debug_assertions)]
    if folders.is_empty() {
        if let Ok(dir) = std::env::var("ENCORE_LIBRARY_DIR") {
            let trimmed = dir.trim();
            if !trimmed.is_empty() {
                let now = chrono::Utc::now().timestamp();
                let _ = store.add_library_folder(trimmed, now);
                if let Ok(f) = store.get_library_folders() {
                    folders = f;
                }
            }
        }
    }
    if folders.is_empty() {
        return Err("No library folder configured".to_string());
    }
    let first_lib_path = PathBuf::from(&folders[0].path);
    if !first_lib_path.is_dir() {
        std::fs::create_dir_all(&first_lib_path).map_err(|e| e.to_string())?;
    }

    let artist_sanitized = sanitize_name(artist);
    let title_sanitized = sanitize_name(title);
    let base_name = format!("{artist_sanitized} - {title_sanitized}");

    let mut candidate = base_name.clone();
    let mut counter = 2;
    while first_lib_path.join(&candidate).exists() {
        candidate = format!("{base_name} ({counter})");
        counter += 1;
    }

    let dest_dir = first_lib_path.join(&candidate);

    if std::fs::rename(staging_dir, &dest_dir).is_err() {
        copy_dir_all(staging_dir, &dest_dir).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(staging_dir);
    }

    let scanned_files = folders
        .iter()
        .flat_map(|f| encore_store::scan::collect_scanned_files(Path::new(&f.path)))
        .collect::<Vec<_>>();
    let now = chrono::Utc::now().timestamp();
    encore_store::rescan::execute_rescan(
        store,
        &scanned_files,
        now,
        encore_store::scan::parse_song_file_for_rescan,
    )
    .map_err(|e| e.to_string())?;
    // The real song is in; drop the job's pending row before anyone is told, so no shelf shows both.
    let _ = store.remove_pending(job_id);

    let dest_txt_path = dest_dir.join(notes_rel_path);
    let song_record = store
        .get_song_by_path(&dest_txt_path.to_string_lossy())
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Failed to find newly scanned song in database".to_string())?;

    let song_id = song_record.id.clone();
    let final_title = song_record.title.clone();

    store
        .add_song_source(source_id, result_id, &song_id, now)
        .map_err(|e| e.to_string())?;

    Ok((song_id, final_title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overall_maps_to_nine_tenths_and_never_goes_down() {
        let mut p = OverallProgress::default();
        assert_eq!(p.plugin("notes", None, Some(0.0)), 0.0);
        assert!((p.plugin("audio", Some(0.5), Some(0.35)) - 0.315).abs() < 1e-9);
        assert!((p.plugin("audio", Some(0.2), Some(0.2)) - 0.315).abs() < 1e-9);
        assert!((p.plugin("video", Some(1.0), Some(1.0)) - 0.9).abs() < 1e-9);
        assert!((p.raise(CHECKING_END) - 0.95).abs() < 1e-9);
        assert_eq!(p.raise(1.0), 1.0);
    }

    #[test]
    fn without_overall_steps_move_halfway_and_stay_below_checking() {
        let mut p = OverallProgress::default();
        let mut last = 0.0;
        let msgs = [
            ("notes", None),
            ("notes", Some(0.5)),
            ("audio", None),
            ("audio", Some(0.5)),
            ("audio", Some(0.1)),
            ("audio", Some(1.0)),
            ("video", Some(0.0)),
            ("video", Some(1.0)),
            ("extra", Some(1.0)),
        ];
        for (step, f) in msgs {
            let v = p.plugin(step, f, None);
            assert!(v >= last, "{step} {f:?}: {v} < {last}");
            assert!(v < PLUGIN_END, "{step} {f:?}: {v} reached Checking");
            last = v;
        }
        // First step fills 0 to 0.45; the next step starts halfway from there to 0.9.
        let mut p = OverallProgress::default();
        assert_eq!(p.plugin("notes", None, None), 0.0);
        assert!((p.plugin("notes", Some(1.0), None) - 0.45).abs() < 1e-9);
        assert!((p.plugin("audio", None, None) - 0.675).abs() < 1e-9);
    }
}
