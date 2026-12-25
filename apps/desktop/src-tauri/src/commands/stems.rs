//! Tauri commands and events for vocal splitting.
//!
//! Provides `stems_overview`, `stems_choose_model`, `stems_download_model`, `stems_cancel_model`,
//! `stems_remove_model`, `stems_use_model`, `stems_test_speed`, `stems_split_song`,
//! `stems_song_state`, `stems_resplit`, `stems_remove_generated`, and rate-limited
//! `stems_changed` and `stems_song_changed` events.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::error::AppError;
use crate::state::AppState;
use crate::stems::{PausedReason, RemoveGeneratedResult, SongStemsState, StemsService};
use encore_stems::providers::{available_options, speed_test_providers, Provider, Speed};
use encore_stems::{ModelEntry, SpeedTest};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub enum ModelQuality {
    #[serde(rename = "Good quality")]
    GoodQuality,
    #[serde(rename = "Very good quality")]
    VeryGoodQuality,
    #[serde(rename = "Best quality")]
    BestQuality,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub enum ModelNeeds {
    #[serde(rename = "Any computer")]
    AnyComputer,
    #[serde(rename = "Fast computer")]
    FastComputer,
    #[serde(rename = "Very fast computer")]
    VeryFastComputer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub enum SplitMode {
    Off,
    #[serde(rename = "Picked and new songs")]
    PickedAndNewSongs,
    #[serde(rename = "All songs")]
    AllSongs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub enum SplitRunOn {
    Best,
    Processor,
    #[serde(rename = "Graphics card")]
    GraphicsCard,
    #[serde(rename = "AI accelerator")]
    AiAccelerator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub enum SplitSpeed {
    Slow,
    Balanced,
    Fast,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VocalSplittingModel {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<ModelQuality>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sdr: Option<f64>,
    pub mb: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub karaoke: Option<bool>,
    pub licence: String,
    pub needs: ModelNeeds,
    pub downloaded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VocalSplittingSettings {
    pub model: Option<String>,
    pub mode: SplitMode,
    pub live: bool,
    pub pause_on_battery: bool,
    pub run_on: SplitRunOn,
    pub speed: SplitSpeed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VocalSplittingHardware {
    pub battery: bool,
    pub options: Vec<SplitRunOn>,
    pub not_with_model: Vec<SplitRunOn>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VocalSplittingNow {
    pub title: String,
    pub pct: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VocalSplittingLibrary {
    pub ready: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VocalSplittingGenerated {
    pub songs: u32,
    pub mb: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum VocalSplittingStep {
    Download,
    Test,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VocalSplittingBusy {
    pub id: String,
    pub pct: f32,
    pub step: VocalSplittingStep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VocalSplittingTestResult {
    pub model_id: String,
    pub seq: u32,
}

/// The overview struct returned by `stems_overview` and emitted by `stems_changed`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "stems_changed")]
pub struct StemsOverview {
    pub models: Vec<VocalSplittingModel>,
    pub settings: VocalSplittingSettings,
    pub hardware: VocalSplittingHardware,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<VocalSplittingNow>,
    pub waiting: u32,
    pub library: VocalSplittingLibrary,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paused: Option<String>,
    pub generated: VocalSplittingGenerated,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub busy: Option<VocalSplittingBusy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_result: Option<VocalSplittingTestResult>,
}

#[derive(
    Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type, tauri_specta::Event,
)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "stems_song_changed")]
pub struct StemsSongChangedEvent {
    pub song_id: String,
    pub state: SongStemsState,
}

/// Measurement seam of the speed test: which providers to test for a model on this computer, and
/// the speed of one provider. The app runs ONNX Runtime; tests inject their own.
pub trait SpeedRunner: Send + Sync {
    /// Providers to test for `model`, in order.
    fn providers(&self, model: &ModelEntry) -> Vec<Provider>;

    /// Speed (x real time) of `model` on `provider`.
    fn measure(
        &self,
        model: &ModelEntry,
        model_dir: &Path,
        provider: Provider,
        speed: Speed,
        cancel: Arc<AtomicBool>,
    ) -> encore_stems::Result<f64>;
}

/// The real speed test: every option this computer has that works with the model.
struct OnnxSpeedRunner;

impl SpeedRunner for OnnxSpeedRunner {
    fn providers(&self, model: &ModelEntry) -> Vec<Provider> {
        speed_test_providers(model, &available_options())
    }

    fn measure(
        &self,
        model: &ModelEntry,
        model_dir: &Path,
        provider: Provider,
        speed: Speed,
        cancel: Arc<AtomicBool>,
    ) -> encore_stems::Result<f64> {
        SpeedTest::measure(model, model_dir, provider, speed, cancel)
    }
}

/// Notice shown on a model's row when its speed test could not measure it.
fn test_failed_notice(model_name: &str) -> String {
    format!("Couldn't test {model_name} on this computer. Try again, or choose another model.")
}

fn speed_setting(speed: encore_store::StemsSpeed) -> Speed {
    match speed {
        encore_store::StemsSpeed::Slow => Speed::Slow,
        encore_store::StemsSpeed::Balanced => Speed::Balanced,
        encore_store::StemsSpeed::Fast => Speed::Fast,
    }
}

/// Controller coordinating downloads, speed tests, overview generation, and event notifications.
///
/// Choosing a model runs download, then speed test, then (when no model is in use, or the model is
/// the one in use) makes it the model in use, all here in Rust, so leaving the page does not stop it.
#[derive(Clone)]
pub struct StemsController {
    stems_service: Arc<StemsService>,
    runner: Arc<dyn SpeedRunner>,
    busy: Arc<Mutex<Option<VocalSplittingBusy>>>,
    test_result: Arc<Mutex<Option<VocalSplittingTestResult>>>,
    test_seq: Arc<AtomicU32>,
    test_cancel: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    model_errors: Arc<Mutex<HashMap<String, String>>>,
    notify_tx: tokio::sync::mpsc::UnboundedSender<()>,
    /// Set once the app runs, so an automatic switch of the model in use reaches the frontend as a
    /// `settingsChanged` event (tests have none).
    app: Arc<std::sync::OnceLock<AppHandle>>,
}

impl StemsController {
    pub fn new(
        stems_service: Arc<StemsService>,
        notify_tx: tokio::sync::mpsc::UnboundedSender<()>,
    ) -> Self {
        Self::with_runner(stems_service, notify_tx, Arc::new(OnnxSpeedRunner))
    }

    /// Controller with an injected speed test runner (tests).
    pub(crate) fn with_runner(
        stems_service: Arc<StemsService>,
        notify_tx: tokio::sync::mpsc::UnboundedSender<()>,
        runner: Arc<dyn SpeedRunner>,
    ) -> Self {
        Self {
            stems_service,
            runner,
            busy: Arc::new(Mutex::new(None)),
            test_result: Arc::new(Mutex::new(None)),
            test_seq: Arc::new(AtomicU32::new(0)),
            test_cancel: Arc::new(Mutex::new(None)),
            model_errors: Arc::new(Mutex::new(HashMap::new())),
            notify_tx,
            app: Arc::new(std::sync::OnceLock::new()),
        }
    }

    /// Gives the controller the app handle for events; called once during setup.
    pub fn attach_app(&self, app: AppHandle) {
        let _ = self.app.set(app);
    }

    pub fn notify_changed(&self) {
        let _ = self.notify_tx.send(());
    }

    pub fn overview(&self) -> StemsOverview {
        let store = self.stems_service.store();
        let models_store = self.stems_service.models();
        let settings_rec = store.get_settings().unwrap_or_default();
        let queue_status = self.stems_service.status();
        let gen_summary = self.stems_service.generated_summary();
        let busy = self.busy.lock().clone();
        let test_result = self.test_result.lock().clone();
        let errors = self.model_errors.lock().clone();

        // 1. Models
        let catalog = models_store.catalog();
        let mut models = Vec::new();
        for m in &catalog.models {
            let downloaded = models_store.is_downloaded(&m.id)
                || store
                    .get_stem_model(&m.id)
                    .ok()
                    .flatten()
                    .map(|r| r.downloaded)
                    .unwrap_or(false);
            let speed = self
                .stems_service
                .speed_in_effect(&m.id, settings_rec.stems_run_on);
            let quality = match m.quality {
                encore_stems::catalog::Quality::Good => ModelQuality::GoodQuality,
                encore_stems::catalog::Quality::VeryGood => ModelQuality::VeryGoodQuality,
                encore_stems::catalog::Quality::Best => ModelQuality::BestQuality,
            };
            let needs = match m.needs {
                encore_stems::catalog::Needs::Any => ModelNeeds::AnyComputer,
                encore_stems::catalog::Needs::Fast => ModelNeeds::FastComputer,
                encore_stems::catalog::Needs::VeryFast => ModelNeeds::VeryFastComputer,
            };
            let mb = ((m.total_bytes() as f64) / 1_000_000.0).round() as u64;
            let karaoke = if m.id.contains("kara")
                || m.notes
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("backing")
            {
                Some(true)
            } else {
                None
            };
            let error = errors.get(&m.id).cloned();

            models.push(VocalSplittingModel {
                id: m.id.clone(),
                name: m.name.clone(),
                quality: Some(quality),
                sdr: m.sdr_vocals,
                mb,
                karaoke,
                licence: m.license.clone(),
                needs,
                downloaded,
                speed,
                error,
            });
        }

        // 2. Settings
        let mode = match settings_rec.stems_mode {
            encore_store::StemsMode::Off => SplitMode::Off,
            encore_store::StemsMode::PickedAndNew => SplitMode::PickedAndNewSongs,
            encore_store::StemsMode::All => SplitMode::AllSongs,
        };
        let run_on = match settings_rec.stems_run_on {
            encore_store::StemsRunOn::Best => SplitRunOn::Best,
            encore_store::StemsRunOn::Processor => SplitRunOn::Processor,
            encore_store::StemsRunOn::GraphicsCard => SplitRunOn::GraphicsCard,
            encore_store::StemsRunOn::AiAccelerator => SplitRunOn::AiAccelerator,
        };
        let speed = match settings_rec.stems_speed {
            encore_store::StemsSpeed::Slow => SplitSpeed::Slow,
            encore_store::StemsSpeed::Balanced => SplitSpeed::Balanced,
            encore_store::StemsSpeed::Fast => SplitSpeed::Fast,
        };
        let settings = VocalSplittingSettings {
            model: settings_rec.stems_model.clone(),
            mode,
            live: settings_rec.stems_live,
            pause_on_battery: settings_rec.stems_pause_on_battery,
            run_on,
            speed,
        };

        // 3. Hardware
        let avail = encore_stems::providers::available_options();
        let opt_to_split = |opt: encore_stems::providers::RunOn| match opt {
            encore_stems::providers::RunOn::Best => SplitRunOn::Best,
            encore_stems::providers::RunOn::Processor => SplitRunOn::Processor,
            encore_stems::providers::RunOn::GraphicsCard => SplitRunOn::GraphicsCard,
            encore_stems::providers::RunOn::AiAccelerator => SplitRunOn::AiAccelerator,
        };
        let options: Vec<SplitRunOn> = avail.iter().copied().map(opt_to_split).collect();

        let not_with_model: Vec<SplitRunOn> = if let Some(ref mid) = settings_rec.stems_model {
            if let Some(entry) = catalog.get(mid) {
                let model_opts = encore_stems::providers::options_for_with_available(entry, &avail);
                avail
                    .iter()
                    .copied()
                    .filter(|opt| !model_opts.contains(opt))
                    .map(opt_to_split)
                    .collect()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let hardware = VocalSplittingHardware {
            battery: queue_status.power.has_battery,
            options,
            not_with_model,
        };

        // 4. Now
        let now = queue_status.current.map(|c| VocalSplittingNow {
            title: c.title,
            pct: c.progress,
        });

        // 5. Waiting & Library
        let waiting = queue_status.waiting_count;
        let library = VocalSplittingLibrary {
            ready: queue_status.library.with_vocals,
            total: queue_status.library.total,
        };

        // 6. Paused
        let paused = match queue_status.paused {
            Some(PausedReason::Battery) => {
                Some("Waiting until the laptop is plugged in".to_string())
            }
            Some(PausedReason::Singing) => Some("Paused while singing".to_string()),
            _ => None,
        };

        // 7. Generated
        let by = gen_summary.primary_model_id.as_deref().map(|id| {
            catalog
                .get(id)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| id.to_string())
        });
        let generated = VocalSplittingGenerated {
            songs: gen_summary.songs,
            mb: ((gen_summary.bytes as f64) / 1_000_000.0).round() as u64,
            by,
        };

        StemsOverview {
            models,
            settings,
            hardware,
            now,
            waiting,
            library,
            paused,
            generated,
            busy,
            test_result,
        }
    }

    fn model_name(&self, id: &str) -> String {
        self.stems_service
            .models()
            .catalog()
            .get(id)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    fn clear_busy(&self, id: &str, step: VocalSplittingStep) {
        let mut b = self.busy.lock();
        if b.as_ref().is_some_and(|x| x.id == id && x.step == step) {
            *b = None;
        }
    }

    /// Claims the busy slot for a download of `id`.
    fn start_download(&self, id: &str) -> Result<(), AppError> {
        if self.stems_service.models().catalog().get(id).is_none() {
            return Err(AppError::not_found(format!("model `{id}` not in catalog")));
        }
        {
            let mut b = self.busy.lock();
            if b.is_some() {
                return Err(AppError::invalid_argument(
                    "another model operation is in progress",
                ));
            }
            *b = Some(VocalSplittingBusy {
                id: id.to_string(),
                pct: 0.0,
                step: VocalSplittingStep::Download,
            });
        }
        self.model_errors.lock().remove(id);
        self.notify_changed();
        Ok(())
    }

    /// Runs the download claimed by [`Self::start_download`]. Returns true when it finished; the
    /// caller then releases or hands over the busy slot.
    async fn run_download(&self, id: &str) -> bool {
        let store = self.stems_service.store().clone();
        let models = self.stems_service.models().clone();
        let busy = Arc::clone(&self.busy);
        let on_prog_tx = self.notify_tx.clone();
        let on_prog_id = id.to_string();
        let res = models
            .download(id, move |p| {
                let mut b = busy.lock();
                if let Some(ref mut cur) = *b {
                    if cur.id == on_prog_id && cur.step == VocalSplittingStep::Download {
                        cur.pct = p.fraction;
                    }
                }
                let _ = on_prog_tx.send(());
            })
            .await;

        let finished = match res {
            Ok(_) => {
                eprintln!("[stems] download finished successfully for {id}");
                let total_bytes = models
                    .catalog()
                    .get(id)
                    .map(|m| m.total_bytes())
                    .unwrap_or(0);
                let _ = store.set_stem_model_downloaded(id, true, total_bytes);
                self.model_errors.lock().remove(id);
                true
            }
            Err(encore_stems::Error::Cancelled) => {
                eprintln!("[stems] download cancelled for {id}");
                false
            }
            Err(err) => {
                eprintln!("[stems] download ERROR for {id}: {err:?}");
                self.model_errors.lock().insert(
                    id.to_string(),
                    format!(
                        "Couldn't download {}. Check the connection and try again.",
                        self.model_name(id)
                    ),
                );
                tracing::warn!(model = %id, error = %err, "failed to download stem model");
                false
            }
        };
        // On success the busy slot stays claimed: the speed test that follows takes it over
        // (see `start_test`), so a Cancel in between still stops the chain.
        if !finished {
            self.clear_busy(id, VocalSplittingStep::Download);
        }
        self.notify_changed();
        finished
    }

    /// Claims the busy slot for a speed test of `id` and pauses splitting.
    ///
    /// With `from_download`, the test follows this model's own download and takes over its busy
    /// slot. Refused (with the notice on the model's row) while Sing is on screen with Split while
    /// singing, or a live split of the song being sung runs.
    fn start_test(&self, id: &str, from_download: bool) -> Result<Arc<AtomicBool>, AppError> {
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut b = self.busy.lock();
            let free = match b.as_ref() {
                None => !from_download,
                Some(x) => from_download && x.id == id && x.step == VocalSplittingStep::Download,
            };
            if !free {
                return Err(AppError::invalid_argument(
                    "another model operation is in progress",
                ));
            }
            *b = Some(VocalSplittingBusy {
                id: id.to_string(),
                pct: 0.0,
                step: VocalSplittingStep::Test,
            });
            *self.test_cancel.lock() = Some(Arc::clone(&cancel));
        }

        if !self.stems_service.begin_speed_test() {
            *self.test_cancel.lock() = None;
            self.clear_busy(id, VocalSplittingStep::Test);
            let notice = test_failed_notice(&self.model_name(id));
            self.model_errors
                .lock()
                .insert(id.to_string(), notice.clone());
            self.notify_changed();
            return Err(AppError::invalid_argument(notice));
        }

        self.model_errors.lock().remove(id);
        self.notify_changed();
        Ok(cancel)
    }

    /// Runs the speed test claimed by [`Self::start_test`] on a blocking thread and stores the
    /// result: every measured speed, and the model in use when no model was in use. A failed test
    /// sets the model's notice; a cancelled one sets nothing.
    /// `known`, a speed measured before, is taken over instead of measured again.
    async fn run_test(&self, id: &str, cancel: Arc<AtomicBool>, known: Option<(Provider, f64)>) {
        let outcome = match self.stems_service.models().catalog().get(id).cloned() {
            None => Err(encore_stems::Error::ProviderUnavailable(format!(
                "model `{id}` not in catalog"
            ))),
            Some(entry) => {
                let model_dir = self.stems_service.models().model_dir(id);
                let speed = speed_setting(
                    self.stems_service
                        .store()
                        .get_settings()
                        .unwrap_or_default()
                        .stems_speed,
                );
                let runner = Arc::clone(&self.runner);
                let blocking_cancel = Arc::clone(&cancel);
                tauri::async_runtime::spawn_blocking(move || {
                    let providers = runner.providers(&entry);
                    SpeedTest::run_all_with(&providers, &blocking_cancel, |provider| {
                        if let Some((_, speed_x)) = known.filter(|k| k.0 == provider) {
                            return Ok(speed_x);
                        }
                        runner.measure(
                            &entry,
                            &model_dir,
                            provider,
                            speed,
                            Arc::clone(&blocking_cancel),
                        )
                    })
                })
                .await
                .unwrap_or_else(|err| {
                    Err(encore_stems::Error::Onnx(format!(
                        "speed test thread: {err}"
                    )))
                })
            }
        };

        match &outcome {
            Ok(res) => {
                let store = self.stems_service.store();
                let speeds: BTreeMap<String, f64> = res
                    .provider_speeds
                    .iter()
                    .map(|(provider, speed)| (provider.as_str().to_string(), *speed))
                    .collect();
                if let Err(err) = store.set_stem_model_speeds(id, &speeds, res.provider.as_str()) {
                    tracing::warn!(model = %id, error = %err, "failed to store speed test");
                }
                self.model_errors.lock().remove(id);

                // If no model is in use yet, this one becomes the model in use. A model that
                // is already in use stays so (Test speed again); another model is never switched to.
                let current = store.get_settings().unwrap_or_default().stems_model;
                if current.is_none() {
                    match store.update_settings(&encore_store::SettingsPatch {
                        stems_model: Some(Some(id.to_string())),
                        ..Default::default()
                    }) {
                        Ok(updated) => {
                            if let Some(app) = self.app.get() {
                                let _ = updated.emit(app);
                            }
                        }
                        Err(err) => {
                            tracing::warn!(model = %id, error = %err, "failed to use tested model");
                        }
                    }
                }
                self.stems_service.notify_settings_changed();
            }
            Err(encore_stems::Error::Cancelled) => {}
            Err(err) => {
                tracing::warn!(model = %id, error = %err, "failed to run model speed test");
                self.model_errors
                    .lock()
                    .insert(id.to_string(), test_failed_notice(&self.model_name(id)));
            }
        }

        self.stems_service.end_speed_test();
        *self.test_cancel.lock() = None;
        self.clear_busy(id, VocalSplittingStep::Test);
        if outcome.is_ok() {
            *self.test_result.lock() = Some(VocalSplittingTestResult {
                model_id: id.to_string(),
                seq: self.test_seq.fetch_add(1, Ordering::Relaxed) + 1,
            });
        }
        self.notify_changed();
    }

    fn spawn_test(&self, id: &str, cancel: Arc<AtomicBool>, known: Option<(Provider, f64)>) {
        let this = self.clone();
        let id = id.to_string();
        tauri::async_runtime::spawn(async move {
            this.run_test(&id, cancel, known).await;
        });
    }

    /// Downloads `id` in the background (no speed test).
    pub async fn download_model(&self, id: &str) -> Result<(), AppError> {
        self.start_download(id)?;
        let this = self.clone();
        let id = id.to_string();
        tauri::async_runtime::spawn(async move {
            if this.run_download(&id).await {
                this.clear_busy(&id, VocalSplittingStep::Download);
                this.notify_changed();
            }
        });
        Ok(())
    }

    /// Choose a model: downloads it when needed, then speed-tests it, all in the
    /// background so leaving the page does not stop it.
    pub async fn choose_model(&self, id: &str) -> Result<(), AppError> {
        let models = self.stems_service.models();
        if models.catalog().get(id).is_none() {
            return Err(AppError::not_found(format!("model `{id}` not in catalog")));
        }
        if models.is_downloaded(id) {
            let cancel = self.start_test(id, false)?;
            self.spawn_test(id, cancel, None);
            return Ok(());
        }

        self.start_download(id)?;
        let this = self.clone();
        let model_id = id.to_string();
        tauri::async_runtime::spawn(async move {
            if this.run_download(&model_id).await {
                if let Ok(cancel) = this.start_test(&model_id, true) {
                    this.run_test(&model_id, cancel, None).await;
                }
            }
        });
        Ok(())
    }

    pub fn cancel_model(&self, id: &str) -> bool {
        let Some(busy) = self.busy.lock().clone().filter(|b| b.id == id) else {
            return false;
        };
        let cancelled = match busy.step {
            VocalSplittingStep::Download => self.stems_service.models().cancel(id),
            VocalSplittingStep::Test => match self.test_cancel.lock().take() {
                Some(cancel) => {
                    cancel.store(true, Ordering::Relaxed);
                    true
                }
                None => false,
            },
        };
        *self.busy.lock() = None;
        self.notify_changed();
        cancelled
    }

    pub async fn remove_model(&self, id: &str) -> Result<(), AppError> {
        self.stems_service
            .models()
            .remove(id)
            .map_err(|e| AppError::internal(e.to_string()))?;
        self.stems_service.drop_resume_for_model(id);
        let _ = self
            .stems_service
            .store()
            .set_stem_model_downloaded(id, false, 0);

        let current_model = self
            .stems_service
            .store()
            .get_settings()
            .unwrap_or_default()
            .stems_model;
        if current_model.as_deref() == Some(id) {
            self.stems_service
                .store()
                .update_settings(&encore_store::SettingsPatch {
                    stems_model: Some(None),
                    ..Default::default()
                })
                .map_err(|e| AppError::internal(e.to_string()))?;
            self.stems_service.notify_settings_changed();
        }

        self.model_errors.lock().remove(id);
        let mut b = self.busy.lock();
        if b.as_ref().map(|x| x.id == id).unwrap_or(false) {
            *b = None;
        }
        self.notify_changed();
        Ok(())
    }

    pub fn use_model(&self, id: &str) -> Result<(), AppError> {
        if self.stems_service.models().catalog().get(id).is_none() {
            return Err(AppError::not_found(format!(
                "model `{id}` not found in catalog"
            )));
        }
        if !self.stems_service.models().is_downloaded(id) {
            return Err(AppError::invalid_argument(format!(
                "model `{id}` must be downloaded before use"
            )));
        }
        self.stems_service
            .store()
            .update_settings(&encore_store::SettingsPatch {
                stems_model: Some(Some(id.to_string())),
                ..Default::default()
            })
            .map_err(|e| AppError::internal(e.to_string()))?;

        self.stems_service.notify_settings_changed();
        self.notify_changed();
        Ok(())
    }

    /// Tests the model in use on what this computer has besides, when its result is from a version that only tried one
    /// (the processor): *Best* would keep splitting there, slower and with far more memory.
    pub fn finish_old_test(&self) {
        let store = self.stems_service.store();
        let Some(id) = store.get_settings().unwrap_or_default().stems_model else {
            return;
        };
        let Some(record) = store
            .get_stem_model(&id)
            .ok()
            .flatten()
            .filter(|r| r.provider_speeds.is_empty())
        else {
            return;
        };
        let Some(known) = record
            .tested_on
            .as_deref()
            .and_then(Provider::parse)
            .zip(record.speed)
        else {
            return;
        };
        let models = self.stems_service.models();
        let more = |model| self.runner.providers(model).iter().any(|&p| p != known.0);
        if !models.is_downloaded(&id) || !models.catalog().get(&id).is_some_and(more) {
            return;
        }
        tracing::info!(model = %id, "finishing the model's speed test: only one option was tested");
        match self.start_test(&id, false) {
            Ok(cancel) => self.spawn_test(&id, cancel, Some(known)),
            Err(err) => tracing::warn!(model = %id, error = ?err, "couldn't test the speed"),
        }
    }

    /// Speed test of a downloaded model (*Test speed*).
    pub async fn test_speed(&self, id: &str) -> Result<(), AppError> {
        let models = self.stems_service.models();
        if models.catalog().get(id).is_none() {
            return Err(AppError::not_found(format!("model `{id}` not in catalog")));
        }
        if !models.is_downloaded(id) {
            return Err(AppError::invalid_argument(format!(
                "model `{id}` must be downloaded before running speed test"
            )));
        }
        let cancel = self.start_test(id, false)?;
        self.spawn_test(id, cancel, None);
        Ok(())
    }
}

#[tauri::command]
#[specta::specta]
pub fn stems_overview(state: State<'_, AppState>) -> Result<StemsOverview, AppError> {
    Ok(state.stems_controller.overview())
}

#[tauri::command]
#[specta::specta]
pub async fn stems_download_model(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state.stems_controller.download_model(&id).await
}

/// Choose a model: download it if needed, then speed-test it. Runs in the background.
#[tauri::command]
#[specta::specta]
pub async fn stems_choose_model(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state.stems_controller.choose_model(&id).await
}

#[tauri::command]
#[specta::specta]
pub fn stems_cancel_model(id: String, state: State<'_, AppState>) -> Result<bool, AppError> {
    Ok(state.stems_controller.cancel_model(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn stems_remove_model(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state.stems_controller.remove_model(&id).await
}

#[tauri::command]
#[specta::specta]
pub fn stems_use_model(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state.stems_controller.use_model(&id)
}

#[tauri::command]
#[specta::specta]
pub async fn stems_test_speed(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state.stems_controller.test_speed(&id).await
}

#[tauri::command]
#[specta::specta]
pub fn stems_split_song(
    song_id: String,
    state: State<'_, AppState>,
) -> Result<SongStemsState, AppError> {
    Ok(state.stems_service.hold(&song_id))
}

#[tauri::command]
#[specta::specta]
pub fn stems_song_state(
    song_id: String,
    state: State<'_, AppState>,
) -> Result<SongStemsState, AppError> {
    Ok(state.stems_service.song_state(&song_id))
}

#[tauri::command]
#[specta::specta]
pub fn stems_resplit(state: State<'_, AppState>) -> Result<u32, AppError> {
    Ok(state.stems_service.resplit() as u32)
}

#[tauri::command]
#[specta::specta]
pub fn stems_remove_generated(
    state: State<'_, AppState>,
) -> Result<RemoveGeneratedResult, AppError> {
    state
        .stems_service
        .remove_generated()
        .map_err(AppError::internal)
}
