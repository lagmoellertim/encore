//! Tauri commands and events for vocal splitting (doc-37 "Data from Rust").
//!
//! Provides `stems_overview`, `stems_download_model`, `stems_cancel_model`,
//! `stems_remove_model`, `stems_use_model`, `stems_test_speed`, `stems_split_song`,
//! `stems_song_state`, `stems_resplit`, `stems_remove_generated`, and rate-limited
//! `stems_changed` and `stems_song_changed` events.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::error::AppError;
use crate::state::AppState;
use crate::stems::{PausedReason, RemoveGeneratedResult, SongStemsState, StemsService};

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "stems_song_changed")]
pub struct StemsSongChangedEvent {
    pub song_id: String,
    pub state: SongStemsState,
}

/// Controller coordinating downloads, speed tests, overview generation, and event notifications.
pub struct StemsController {
    stems_service: Arc<StemsService>,
    busy: Arc<Mutex<Option<VocalSplittingBusy>>>,
    test_result: Arc<Mutex<Option<VocalSplittingTestResult>>>,
    test_seq: AtomicU32,
    test_cancel: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    model_errors: Arc<Mutex<HashMap<String, String>>>,
    notify_tx: tokio::sync::mpsc::UnboundedSender<()>,
}

impl StemsController {
    pub fn new(
        stems_service: Arc<StemsService>,
        notify_tx: tokio::sync::mpsc::UnboundedSender<()>,
    ) -> Self {
        Self {
            stems_service,
            busy: Arc::new(Mutex::new(None)),
            test_result: Arc::new(Mutex::new(None)),
            test_seq: AtomicU32::new(0),
            test_cancel: Arc::new(Mutex::new(None)),
            model_errors: Arc::new(Mutex::new(HashMap::new())),
            notify_tx,
        }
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
            let speed = store.get_stem_model(&m.id).ok().flatten().and_then(|r| r.speed);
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

    pub async fn download_model(&self, _app: &AppHandle, id: &str) -> Result<(), AppError> {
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

        let store = self.stems_service.store().clone();
        let models = self.stems_service.models().clone();
        let busy = Arc::clone(&self.busy);
        let errors = Arc::clone(&self.model_errors);
        let notify_tx = self.notify_tx.clone();
        let model_id = id.to_string();

        tauri::async_runtime::spawn(async move {
            let on_prog_busy = Arc::clone(&busy);
            let on_prog_tx = notify_tx.clone();
            let on_prog_id = model_id.clone();
            let res = models
                .download(&model_id, move |p| {
                    let mut b = on_prog_busy.lock();
                    if let Some(ref mut cur) = *b {
                        if cur.id == on_prog_id && cur.step == VocalSplittingStep::Download {
                            cur.pct = p.fraction;
                        }
                    }
                    let _ = on_prog_tx.send(());
                })
                .await;

            match res {
                Ok(_) => {
                    eprintln!("[stems] download finished successfully for {model_id}");
                    let total_bytes = models
                        .catalog()
                        .get(&model_id)
                        .map(|m| m.total_bytes())
                        .unwrap_or(0);
                    let _ = store.set_stem_model_downloaded(&model_id, true, total_bytes);
                    let mut b = busy.lock();
                    if b.as_ref()
                        .map(|x| x.id == model_id && x.step == VocalSplittingStep::Download)
                        .unwrap_or(false)
                    {
                        *b = None;
                    }
                    errors.lock().remove(&model_id);
                }
                Err(encore_stems::Error::Cancelled) => {
                    eprintln!("[stems] download cancelled for {model_id}");
                    let mut b = busy.lock();
                    if b.as_ref()
                        .map(|x| x.id == model_id && x.step == VocalSplittingStep::Download)
                        .unwrap_or(false)
                    {
                        *b = None;
                    }
                }
                Err(err) => {
                    eprintln!("[stems] download ERROR for {model_id}: {err:?}");
                    let mut b = busy.lock();
                    if b.as_ref()
                        .map(|x| x.id == model_id && x.step == VocalSplittingStep::Download)
                        .unwrap_or(false)
                    {
                        *b = None;
                    }
                    let model_name = models
                        .catalog()
                        .get(&model_id)
                        .map(|m| m.name.clone())
                        .unwrap_or_else(|| model_id.clone());
                    errors.lock().insert(
                        model_id.clone(),
                        format!("Couldn't download {model_name}. Check the connection and try again."),
                    );
                    tracing::warn!(model = %model_id, error = %err, "failed to download stem model");
                }
            }
            let _ = notify_tx.send(());
        });

        Ok(())
    }

    pub fn cancel_model(&self, _app: &AppHandle, id: &str) -> bool {
        let mut cancelled = false;
        let b = self.busy.lock().clone();
        if let Some(busy) = b {
            if busy.id == id {
                match busy.step {
                    VocalSplittingStep::Download => {
                        cancelled = self.stems_service.models().cancel(id);
                    }
                    VocalSplittingStep::Test => {
                        if let Some(cancel) = self.test_cancel.lock().take() {
                            cancel.store(true, Ordering::Relaxed);
                            cancelled = true;
                        }
                    }
                }
                *self.busy.lock() = None;
                self.notify_changed();
            }
        }
        cancelled
    }

    pub async fn remove_model(&self, _app: &AppHandle, id: &str) -> Result<(), AppError> {
        self.stems_service
            .models()
            .remove(id)
            .map_err(|e| AppError::internal(e.to_string()))?;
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

    pub fn use_model(&self, _app: &AppHandle, id: &str) -> Result<(), AppError> {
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

    pub async fn test_speed(&self, _app: &AppHandle, id: &str) -> Result<(), AppError> {
        let models = self.stems_service.models();
        if models.catalog().get(id).is_none() {
            return Err(AppError::not_found(format!("model `{id}` not in catalog")));
        }
        if !models.is_downloaded(id) {
            return Err(AppError::invalid_argument(format!(
                "model `{id}` must be downloaded before running speed test"
            )));
        }

        let cancel = Arc::new(AtomicBool::new(false));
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
                step: VocalSplittingStep::Test,
            });
            *self.test_cancel.lock() = Some(Arc::clone(&cancel));
        }
        self.notify_changed();

        let store = self.stems_service.store().clone();
        let models = self.stems_service.models().clone();
        let stems_svc = self.stems_service.clone();
        let busy = Arc::clone(&self.busy);
        let test_result = Arc::clone(&self.test_result);
        let test_cancel_slot = Arc::clone(&self.test_cancel);
        let notify_tx = self.notify_tx.clone();
        let model_id = id.to_string();
        let seq = self.test_seq.fetch_add(1, Ordering::Relaxed) + 1;

        std::thread::Builder::new()
            .name("encore-stems-speed-test".to_string())
            .spawn(move || {
                let model_entry = match models.catalog().get(&model_id) {
                    Some(m) => m.clone(),
                    None => return,
                };
                let model_dir = models.model_dir(&model_id);
                let settings = store.get_settings().unwrap_or_default();
                let run_on = match settings.stems_run_on {
                    encore_store::StemsRunOn::Best => encore_stems::providers::RunOn::Best,
                    encore_store::StemsRunOn::Processor => {
                        encore_stems::providers::RunOn::Processor
                    }
                    encore_store::StemsRunOn::GraphicsCard => {
                        encore_stems::providers::RunOn::GraphicsCard
                    }
                    encore_store::StemsRunOn::AiAccelerator => {
                        encore_stems::providers::RunOn::AiAccelerator
                    }
                };
                let speed = match settings.stems_speed {
                    encore_store::StemsSpeed::Slow => encore_stems::providers::Speed::Slow,
                    encore_store::StemsSpeed::Balanced => {
                        encore_stems::providers::Speed::Balanced
                    }
                    encore_store::StemsSpeed::Fast => encore_stems::providers::Speed::Fast,
                };

                let outcome = encore_stems::SpeedTest::run(
                    &model_entry,
                    &model_dir,
                    run_on,
                    speed,
                    cancel,
                );
                *test_cancel_slot.lock() = None;

                match outcome {
                    Ok(res) => {
                        let _ = store.set_stem_model_speed(
                            &model_id,
                            res.speed_x,
                            res.provider.as_str(),
                        );
                        stems_svc.notify_settings_changed();
                        let mut b = busy.lock();
                        if b.as_ref()
                            .map(|x| x.id == model_id && x.step == VocalSplittingStep::Test)
                            .unwrap_or(false)
                        {
                            *b = None;
                        }
                        *test_result.lock() = Some(VocalSplittingTestResult {
                            model_id: model_id.clone(),
                            seq,
                        });
                    }
                    Err(encore_stems::Error::Cancelled) => {
                        let mut b = busy.lock();
                        if b.as_ref()
                            .map(|x| x.id == model_id && x.step == VocalSplittingStep::Test)
                            .unwrap_or(false)
                        {
                            *b = None;
                        }
                    }
                    Err(err) => {
                        let mut b = busy.lock();
                        if b.as_ref()
                            .map(|x| x.id == model_id && x.step == VocalSplittingStep::Test)
                            .unwrap_or(false)
                        {
                            *b = None;
                        }
                        tracing::warn!(model = %model_id, error = %err, "failed to run model speed test");
                    }
                }
                let _ = notify_tx.send(());
            })
            .expect("spawn stems speed test thread");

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
pub async fn stems_download_model(
    app: AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.stems_controller.download_model(&app, &id).await
}

#[tauri::command]
#[specta::specta]
pub fn stems_cancel_model(
    app: AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<bool, AppError> {
    Ok(state.stems_controller.cancel_model(&app, &id))
}

#[tauri::command]
#[specta::specta]
pub async fn stems_remove_model(
    app: AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.stems_controller.remove_model(&app, &id).await
}

#[tauri::command]
#[specta::specta]
pub fn stems_use_model(
    app: AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.stems_controller.use_model(&app, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn stems_test_speed(
    app: AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.stems_controller.test_speed(&app, &id).await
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
