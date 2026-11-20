//! Local models folder (`<app_data_dir>/models/<id>/`), verified downloads, removal, and the
//! 10-second speed test (doc-37 decisions 2, 4, 12).

#[path = "speed_test.rs"]
mod speed_test;

pub use speed_test::{SpeedTest, SpeedTestResult};

use crate::catalog::Catalog;
use crate::{Error, Result};
use futures_util::StreamExt;
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio::sync::Notify;

/// Progress reported while downloading a model's files.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DownloadProgress {
    /// Total bytes written across all files of the model so far.
    pub bytes_downloaded: u64,
    /// Total expected bytes across all files of the model.
    pub total_bytes: u64,
    /// Normalized progress in `0.0..=1.0`.
    pub fraction: f32,
}

struct ActiveDownload {
    id: String,
    cancel: Arc<AtomicBool>,
    cancel_notify: Arc<Notify>,
    staging_dir: PathBuf,
}

/// Ensures the active download slot is cleared and any uncommitted staging folder is removed
/// whenever `ModelStore::download` exits (via error, cancellation, or dropped future).
struct ActiveDownloadGuard {
    active: Arc<Mutex<Option<ActiveDownload>>>,
    cancel: Arc<AtomicBool>,
    staging_dir: PathBuf,
    committed: bool,
}

impl Drop for ActiveDownloadGuard {
    fn drop(&mut self) {
        if !self.committed {
            let _ = std::fs::remove_dir_all(&self.staging_dir);
        }
        let mut slot = self.active.lock();
        if let Some(current) = slot.as_ref() {
            if Arc::ptr_eq(&current.cancel, &self.cancel) {
                *slot = None;
            }
        }
    }
}

/// Manages downloaded model files under `<app_data_dir>/models/<id>/`.
///
/// Only one model download may run at a time; starting a second while one is active returns
/// [`crate::Error::DownloadInProgress`]. Files are streamed into a staging folder, checked for
/// exact byte size and SHA-256, and moved atomically into place once every file verifies.
pub struct ModelStore {
    root: PathBuf,
    catalog: Catalog,
    client: reqwest::Client,
    active: Arc<Mutex<Option<ActiveDownload>>>,
}

impl ModelStore {
    /// Creates a store rooted at `root` (typically `<app_data_dir>/models`) using `catalog`.
    pub fn new(root: PathBuf, catalog: Catalog) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .user_agent("Encore")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            root,
            catalog,
            client,
            active: Arc::new(Mutex::new(None)),
        }
    }

    /// Returns the root models directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Returns the catalog backing this store.
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// Returns the directory where model `id`'s files are stored (`<root>/<id>`).
    pub fn model_dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    /// Staging folder on the same filesystem as `<root>/<id>` so committing is an atomic rename
    /// and failure/cancellation leaves nothing inside `<root>`.
    fn staging_dir(&self, id: &str) -> PathBuf {
        self.root.join(format!(".{id}.staging"))
    }

    /// Returns true if every file listed for model `id` exists on disk with its expected size.
    pub fn is_downloaded(&self, id: &str) -> bool {
        let Some(entry) = self.catalog.get(id) else {
            return false;
        };
        let dir = self.model_dir(id);
        if !dir.is_dir() {
            return false;
        }
        #[cfg(feature = "fake-model")]
        if entry.family == crate::catalog::Family::Fake && entry.files.is_empty() {
            return true;
        }
        entry.files.iter().all(|f| {
            std::fs::metadata(dir.join(&f.name))
                .map(|m| m.is_file() && m.len() == f.size)
                .unwrap_or(false)
        })
    }

    /// Downloads every file for model `id` into a staging folder, verifies size and SHA-256,
    /// and moves the completed directory into `<root>/<id>`.
    ///
    /// Calls `on_progress` as bytes arrive. Returns [`crate::Error::DownloadInProgress`] if
    /// another download is already active, or [`crate::Error::Cancelled`] if cancelled via
    /// [`Self::cancel`].
    pub async fn download<F>(&self, id: &str, mut on_progress: F) -> Result<PathBuf>
    where
        F: FnMut(DownloadProgress) + Send + 'static,
    {
        let entry = self
            .catalog
            .get(id)
            .cloned()
            .ok_or_else(|| Error::UnknownModel(id.to_string()))?;

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_notify = Arc::new(Notify::new());
        let staging_dir = self.staging_dir(id);

        {
            let mut slot = self.active.lock();
            if slot.is_some() {
                return Err(Error::DownloadInProgress);
            }
            *slot = Some(ActiveDownload {
                id: id.to_string(),
                cancel: Arc::clone(&cancel),
                cancel_notify: Arc::clone(&cancel_notify),
                staging_dir: staging_dir.clone(),
            });
        }

        // Declared before any file or network handle so reverse drop order closes OS file
        // handles before removing the staging folder (required on Windows).
        let mut guard = ActiveDownloadGuard {
            active: Arc::clone(&self.active),
            cancel: Arc::clone(&cancel),
            staging_dir: staging_dir.clone(),
            committed: false,
        };

        if staging_dir.exists() {
            let _ = tokio::fs::remove_dir_all(&staging_dir).await;
        }
        tokio::fs::create_dir_all(&staging_dir).await?;

        let total_bytes = entry.total_bytes();
        let mut bytes_downloaded: u64 = 0;

        on_progress(DownloadProgress {
            bytes_downloaded: 0,
            total_bytes,
            fraction: 0.0,
        });

        #[cfg(feature = "fake-model")]
        if entry.family == crate::catalog::Family::Fake && entry.files.is_empty() {
            for frac in [0.25, 0.50, 0.75, 1.0] {
                tokio::select! {
                    biased;
                    _ = wait_cancelled(&cancel, &cancel_notify) => {
                        return Err(Error::Cancelled);
                    }
                    _ = tokio::time::sleep(std::time::Duration::from_millis(50)) => {}
                }
                if cancel.load(Ordering::SeqCst) {
                    return Err(Error::Cancelled);
                }
                on_progress(DownloadProgress {
                    bytes_downloaded: (frac * 1024.0) as u64,
                    total_bytes: 1024,
                    fraction: frac as f32,
                });
            }
            let _ = tokio::fs::write(staging_dir.join("fake.bin"), b"fake-weights").await;
            let final_dir = self.model_dir(id);
            if final_dir.exists() {
                tokio::fs::remove_dir_all(&final_dir).await?;
            }
            tokio::fs::rename(&staging_dir, &final_dir).await?;
            guard.committed = true;
            return Ok(final_dir);
        }

        for file_entry in &entry.files {
            if cancel.load(Ordering::SeqCst) {
                return Err(Error::Cancelled);
            }

            let response = tokio::select! {
                biased;
                _ = wait_cancelled(&cancel, &cancel_notify) => {
                    return Err(Error::Cancelled);
                }
                res = self.client.get(&file_entry.url).send() => {
                    match res {
                        Ok(r) => r,
                        Err(e) => {
                            if cancel.load(Ordering::SeqCst) {
                                return Err(Error::Cancelled);
                            }
                            return Err(Error::Download(format!(
                                "requesting {}: {e}",
                                file_entry.name
                            )));
                        }
                    }
                }
            };

            if !response.status().is_success() {
                return Err(Error::Download(format!(
                    "HTTP {} downloading {}",
                    response.status(),
                    file_entry.name
                )));
            }

            if cancel.load(Ordering::SeqCst) {
                return Err(Error::Cancelled);
            }

            let dest_path = staging_dir.join(&file_entry.name);
            let file = match tokio::fs::File::create(&dest_path).await {
                Ok(f) => f,
                Err(e) => {
                    if cancel.load(Ordering::SeqCst) {
                        return Err(Error::Cancelled);
                    }
                    return Err(e.into());
                }
            };
            let mut writer = BufWriter::with_capacity(256 * 1024, file);
            let mut hasher = Sha256::new();
            let mut file_bytes: u64 = 0;
            let mut stream = response.bytes_stream();

            loop {
                let next_chunk = tokio::select! {
                    biased;
                    _ = wait_cancelled(&cancel, &cancel_notify) => {
                        drop(writer);
                        return Err(Error::Cancelled);
                    }
                    item = stream.next() => item,
                };

                match next_chunk {
                    Some(Ok(chunk)) => {
                        if cancel.load(Ordering::SeqCst) {
                            drop(writer);
                            return Err(Error::Cancelled);
                        }
                        if let Err(e) = writer.write_all(&chunk).await {
                            drop(writer);
                            if cancel.load(Ordering::SeqCst) {
                                return Err(Error::Cancelled);
                            }
                            return Err(e.into());
                        }
                        hasher.update(&chunk);
                        file_bytes = file_bytes.saturating_add(chunk.len() as u64);
                        bytes_downloaded = bytes_downloaded.saturating_add(chunk.len() as u64);

                        if file_bytes > file_entry.size {
                            drop(writer);
                            return Err(Error::SizeMismatch {
                                file: file_entry.name.clone(),
                                expected: file_entry.size,
                                actual: file_bytes,
                            });
                        }

                        let fraction = if total_bytes == 0 {
                            1.0
                        } else {
                            (bytes_downloaded as f64 / total_bytes as f64).clamp(0.0, 1.0) as f32
                        };
                        on_progress(DownloadProgress {
                            bytes_downloaded,
                            total_bytes,
                            fraction,
                        });
                    }
                    Some(Err(e)) => {
                        drop(writer);
                        if cancel.load(Ordering::SeqCst) {
                            return Err(Error::Cancelled);
                        }
                        return Err(Error::Download(format!(
                            "streaming {}: {e}",
                            file_entry.name
                        )));
                    }
                    None => break,
                }
            }

            if let Err(e) = writer.flush().await {
                drop(writer);
                if cancel.load(Ordering::SeqCst) {
                    return Err(Error::Cancelled);
                }
                return Err(e.into());
            }
            drop(writer);

            if cancel.load(Ordering::SeqCst) {
                return Err(Error::Cancelled);
            }

            if file_bytes != file_entry.size {
                return Err(Error::SizeMismatch {
                    file: file_entry.name.clone(),
                    expected: file_entry.size,
                    actual: file_bytes,
                });
            }

            let actual_sha: String = hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            if actual_sha != file_entry.sha256 {
                return Err(Error::HashMismatch {
                    file: file_entry.name.clone(),
                    expected: file_entry.sha256.clone(),
                    actual: actual_sha,
                });
            }
        }

        if entry.files.is_empty() {
            on_progress(DownloadProgress {
                bytes_downloaded: 0,
                total_bytes: 0,
                fraction: 1.0,
            });
        }

        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }

        let final_dir = self.model_dir(id);
        if final_dir.exists() {
            tokio::fs::remove_dir_all(&final_dir).await?;
        }
        tokio::fs::rename(&staging_dir, &final_dir).await?;
        guard.committed = true;

        tracing::info!(model = id, dir = %final_dir.display(), "model download complete");
        Ok(final_dir)
    }

    /// Cancels an active download for `id` (if running) and deletes its staging folder.
    /// Returns true if an active download for `id` was signalled to cancel.
    pub fn cancel(&self, id: &str) -> bool {
        let staging = {
            let slot = self.active.lock();
            match slot.as_ref() {
                Some(active) if active.id == id => {
                    active.cancel.store(true, Ordering::SeqCst);
                    active.cancel_notify.notify_waiters();
                    Some(active.staging_dir.clone())
                }
                _ => None,
            }
        };

        if let Some(staging_dir) = staging {
            // Best-effort immediate cleanup; the download task's guard also removes it after
            // closing open file handles (needed on Windows).
            let _ = std::fs::remove_dir_all(&staging_dir);
            true
        } else {
            false
        }
    }

    /// Removes the downloaded files for model `id` from disk.
    pub fn remove(&self, id: &str) -> Result<()> {
        if self.catalog.get(id).is_none() {
            return Err(Error::UnknownModel(id.to_string()));
        }
        {
            let slot = self.active.lock();
            if let Some(active) = slot.as_ref() {
                if active.id == id {
                    return Err(Error::DownloadInProgress);
                }
            }
        }
        let dir = self.model_dir(id);
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

/// Race-free cancellation waiter: enables the `Notify` waiter before checking `cancel` so a
/// concurrent `cancel()` call can never be missed between the flag check and `.await`.
async fn wait_cancelled(cancel: &AtomicBool, notify: &Notify) {
    loop {
        let notified = notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        notified.await;
    }
}
