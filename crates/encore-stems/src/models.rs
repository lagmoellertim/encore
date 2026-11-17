//! Local models folder (`<app_data_dir>/models/<id>/`), verified downloads, removal, and the
//! 10-second speed test (doc-37 decisions 2, 4, 12).
//!
//! Public types and function signatures are laid here; their implementations are filled in by
//! `bd-p3.15.4`.

use crate::catalog::{Catalog, ModelEntry};
use crate::providers::{Provider, RunOn, Speed};
use crate::Result;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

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

/// Manages downloaded model files under `<app_data_dir>/models/<id>/`.
///
/// Only one model download may run at a time; starting a second while one is active returns
/// [`crate::Error::DownloadInProgress`]. Files are streamed into a staging folder, checked for
/// exact byte size and SHA-256, and moved atomically into place once every file verifies.
pub struct ModelStore {
    root: PathBuf,
    catalog: Catalog,
}

impl ModelStore {
    /// Creates a store rooted at `root` (typically `<app_data_dir>/models`) using `catalog`.
    pub fn new(_root: PathBuf, _catalog: Catalog) -> Self {
        unimplemented!("implemented by bd-p3.15.4")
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
    pub fn model_dir(&self, _id: &str) -> PathBuf {
        unimplemented!("implemented by bd-p3.15.4")
    }

    /// Returns true if every file listed for model `id` exists on disk with its expected size.
    pub fn is_downloaded(&self, _id: &str) -> bool {
        unimplemented!("implemented by bd-p3.15.4")
    }

    /// Downloads every file for model `id` into a staging folder, verifies size and SHA-256,
    /// and moves the completed directory into `<root>/<id>`.
    ///
    /// Calls `on_progress` as bytes arrive. Returns [`crate::Error::DownloadInProgress`] if
    /// another download is already active, or [`crate::Error::Cancelled`] if cancelled via
    /// [`Self::cancel`].
    pub async fn download<F>(&self, _id: &str, _on_progress: F) -> Result<PathBuf>
    where
        F: FnMut(DownloadProgress) + Send + 'static,
    {
        unimplemented!("implemented by bd-p3.15.4")
    }

    /// Cancels an active download for `id` (if running) and deletes its staging folder.
    /// Returns true if an active download for `id` was signalled to cancel.
    pub fn cancel(&self, _id: &str) -> bool {
        unimplemented!("implemented by bd-p3.15.4")
    }

    /// Removes the downloaded files for model `id` from disk.
    pub fn remove(&self, _id: &str) -> Result<()> {
        unimplemented!("implemented by bd-p3.15.4")
    }
}

/// Result of running [`SpeedTest::run`] for a model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedTestResult {
    /// Separation throughput as a multiple of real time (e.g. `1.6` = 1.6× real time).
    pub speed_x: f64,
    /// Concrete execution provider that was benchmarked.
    pub provider: Provider,
}

/// Benchmarks a downloaded model on ~10 s of deterministic generated stereo audio and returns
/// its real-time speed factor, excluding session load time (doc-37 decision 4).
pub struct SpeedTest;

impl SpeedTest {
    /// Duration of the synthetic benchmark clip in seconds.
    pub const CLIP_SECONDS: usize = 10;

    /// Generates `seconds` of deterministic stereo 44.1 kHz audio (a fixed-seed mix of tones
    /// and noise) for repeatable speed tests.
    pub fn generate_test_audio(_seconds: usize) -> [Vec<f32>; 2] {
        unimplemented!("implemented by bd-p3.15.4")
    }

    /// Runs the speed test for `model` located in `model_dir` using `run_on` and `speed`.
    /// Cancellable via `cancel`.
    pub fn run(
        _model: &ModelEntry,
        _model_dir: &Path,
        _run_on: RunOn,
        _speed: Speed,
        _cancel: Arc<AtomicBool>,
    ) -> Result<SpeedTestResult> {
        unimplemented!("implemented by bd-p3.15.4")
    }
}
