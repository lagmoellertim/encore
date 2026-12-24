//! Tauri-free Encore application backend wired straight into Rune.

pub mod about;
pub mod calibration;
pub mod commands;
pub mod error;
pub mod events;
pub mod gamepad;
pub mod get_ready_data;
pub mod library;
pub mod loudness;
pub mod mics;
pub mod paths;
pub mod shelves;
pub mod singing;
pub mod state;
pub mod stems;
pub mod updates;
pub mod video;
pub mod video_bars;
pub mod window;

use encore_core::ultrastar::{parse_ultrastar_txt, Song};
use encore_store::{Settings, SongStatus, Store};
use events::AppEvents;
use gamepad::GamepadService;
use std::collections::HashSet;
use std::path::PathBuf;

const CREDITS_JSON: &str = include_str!("../../about/credits.json");
const CONTRIBUTORS_JSON: &str = include_str!("../../about/contributors.json");

#[derive(Debug, Clone, Default)]
pub struct AboutCredits {
    pub made_by: Vec<String>,
    pub typefaces: Vec<(String, String)>,
    pub contributors: Vec<String>,
}

pub fn load_about_credits() -> AboutCredits {
    let mut out = AboutCredits::default();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(CREDITS_JSON) {
        if let Some(arr) = v.get("made_by").and_then(|x| x.as_array()) {
            out.made_by = arr
                .iter()
                .filter_map(|i| i.as_str().map(str::to_string))
                .collect();
        }
        if let Some(arr) = v.get("typefaces").and_then(|x| x.as_array()) {
            out.typefaces = arr
                .iter()
                .filter_map(|i| {
                    let n = i.get("name")?.as_str()?.to_string();
                    let b = i.get("by")?.as_str()?.to_string();
                    Some((n, b))
                })
                .collect();
        }
    }
    if let Ok(arr) = serde_json::from_str::<Vec<String>>(CONTRIBUTORS_JSON) {
        out.contributors = arr;
    }
    out
}

/// Rich UI view of a library song (works identically with SQLite rows or demo data).
#[derive(Debug, Clone)]
pub struct LibrarySongItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub genre: String,
    pub year: String,
    pub language: String,
    pub duration_label: String,
    pub duration_ms: f64,
    /// Where the preview starts (`preview_start_ms`, else 30 % in, as LibraryView falls back).
    pub preview_start_ms: f64,
    pub best_score: Option<u32>,
    pub plays: u32,
    pub favorite: bool,
    pub is_duet: bool,
    pub has_video: bool,
    pub has_stems: bool,
    pub difficulty: String,
    pub cover_path: Option<String>,
    pub video_path: Option<String>,
    pub audio_path: Option<String>,
    pub accent_hex: String,
    pub parts: Vec<String>,
    /// On its way: a download job is getting it.
    pub pending: bool,
    /// The download job of a pending or failed row.
    pub job_id: Option<String>,
    /// Its files are broken or missing, or its download failed.
    pub broken: bool,
}

#[derive(Debug, Clone)]
pub struct MicSlotInfo {
    pub mic_id: u32,
    pub name: String,
    pub device_name: String,
    pub channel: u32,
    pub color: String,
    pub gain: f32,
    pub latency_ms: f32,
    pub level: f32,
    pub connected: bool,
}

#[derive(Debug, Clone)]
pub struct PartyEventItem {
    pub id: String,
    pub name: String,
    pub date_label: String,
    pub active: bool,
    pub songs_sung: u32,
    pub top_singer: String,
    pub top_score: u32,
    pub entries: Vec<(String, String, u32, String)>, // (song, singer, score, mic_color)
}

#[derive(Debug, Clone)]
pub struct PluginItem {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub enabled: bool,
    pub kind: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub source: String,
    pub progress: f32,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct StoreSongItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub source: String,
    pub accent_hex: String,
    pub is_duet: bool,
    pub has_video: bool,
    pub duration_label: String,
}

#[derive(Debug, Clone)]
pub struct StemModelItem {
    pub id: String,
    pub name: String,
    pub size_label: String,
    pub quality: String,
    pub speed_label: String,
    pub installed: bool,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct FileEntryItem {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size_label: String,
}

/// Listening for the mics' levels, from asking for it to letting go; it may still be starting.
#[derive(Debug, Clone, Default)]
pub struct LevelLease(std::sync::Arc<std::sync::Mutex<LevelLeaseState>>);

#[derive(Debug, Default)]
struct LevelLeaseState {
    id: Option<String>,
    released: bool,
}

pub struct AppBackend {
    pub events: AppEvents,
    pub store: Option<Store>,
    pub settings: Settings,
    pub gamepad: Option<GamepadService>,
    pub runtime: Option<std::sync::Arc<tokio::runtime::Runtime>>,
    pub app_state: Option<state::AppState>,
    pub about_state: Option<about::AboutState>,
    pub updates: Option<std::sync::Arc<updates::UpdateService>>,
    pub library_folders: Vec<PathBuf>,
}

impl AppBackend {
    /// The version Encore was updated from at this launch, if it was.
    pub fn updated_from(&self) -> Option<String> {
        self.about_state
            .as_ref()
            .and_then(|a| a.updated_from.clone())
    }

    pub fn init(start_hardware: bool, events: AppEvents) -> Self {
        if !start_hardware {
            return Self {
                events,
                store: None,
                settings: Settings::default(),
                gamepad: None,
                runtime: None,
                app_state: None,
                about_state: Some(about::AboutState { updated_from: None }),
                updates: None,
                library_folders: vec![paths::get_default_user_library_dir()],
            };
        }

        let identifier = "de.lagmoellertim.encore";
        let data_dir = paths::init_app_data_dir(identifier);
        let cache_dir = paths::init_app_cache_dir(identifier);
        let plugins_root = paths::init_plugins_root(identifier);
        let logs_root = data_dir.join("logs");
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&logs_root);

        let rt = std::sync::Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(4)
                .build()
                .expect("failed to start Tokio runtime"),
        );
        video::set_runtime(rt.handle().clone());

        let db_path = data_dir.join("encore.db");
        let store = Store::open(&db_path).expect("error initializing SQLite store");
        encore_audio::video_bars::set_video_bars_cache(std::sync::Arc::new(
            video_bars::StoreVideoBars(store.clone()),
        ));
        let _ = store.clear_pending();

        let plugin_paths = encore_plugins::PluginPaths {
            plugins_root: plugins_root.to_path_buf(),
            data_root: data_dir.join("plugin-data"),
            cache_root: cache_dir.to_path_buf(),
            logs_root,
        };
        let plugin_host = std::sync::Arc::new(encore_plugins::PluginHost::new(
            plugin_paths.clone(),
            store.clone(),
        ));
        let source_manager = std::sync::Arc::new(encore_plugins::SourceManager::new(
            (*plugin_host).clone(),
            store.clone(),
            &plugin_paths.cache_root,
        ));
        let download_manager = std::sync::Arc::new(encore_plugins::DownloadManager::new(
            (*plugin_host).clone(),
            store.clone(),
            plugin_paths.cache_root.clone(),
        ));

        let models_dir = data_dir.join("models");
        let stems_cache_dir = cache_dir.join("stems");
        let stems_catalog =
            encore_stems::Catalog::embedded().expect("embedded stems catalog must parse");
        let model_store =
            std::sync::Arc::new(encore_stems::ModelStore::new(models_dir, stems_catalog));
        let stems_service = std::sync::Arc::new(stems::StemsService::new(
            store.clone(),
            std::sync::Arc::clone(&model_store),
            stems_cache_dir,
            std::sync::Arc::new(stems::SystemPowerMonitor),
        ));
        let (stems_notify_tx, mut stems_notify_rx) = tokio::sync::mpsc::unbounded_channel();
        let stems_controller = std::sync::Arc::new(commands::stems::StemsController::new(
            std::sync::Arc::clone(&stems_service),
            stems_notify_tx,
        ));

        let settings = store.get_settings().unwrap_or_default();
        let initial_paths = commands::library::load_saved_library_paths(&store);

        let audio_engine =
            encore_audio::AudioEngine::new(Some(data_dir)).expect("error initializing AudioEngine");
        audio_engine
            .set_ui_sound_config(Some(encore_audio::volume_to_gain(settings.ui_sfx_volume)));
        audio_engine.set_music_gain(encore_audio::volume_to_gain(settings.music_volume));
        audio_engine.set_preview_gain(encore_audio::preview_volume_to_gain(
            settings.preview_volume,
        ));
        audio_engine.set_voice_paused(true);
        audio_engine.set_voice_gain(encore_audio::voice_volume_to_gain(settings.voice_volume));

        let mic_registry =
            mics::MicRegistry::new(store.clone(), Some(std::sync::Arc::clone(&audio_engine)));
        let reg_watcher = std::sync::Arc::clone(&mic_registry);
        audio_engine.on_input_devices_changed(move |devs| {
            reg_watcher.update_devices(devs);
        });
        let out_events = events.clone();
        audio_engine.on_output_state_changed(move |st| {
            out_events.emit(events::AppEvent::AudioOutputState(
                encore_audio::AudioOutputStateEvent { state: st },
            ));
        });

        let loudness = loudness::LoudnessService::start(store.clone());
        let app_state = state::AppState {
            mic_registry: std::sync::Arc::clone(&mic_registry),
            library_paths: std::sync::Arc::new(std::sync::Mutex::new(initial_paths.clone())),
            media_player: std::sync::Arc::new(tokio::sync::Mutex::new(None)),
            audio_engine,
            store: store.clone(),
            sing_session: std::sync::Arc::new(parking_lot::Mutex::new(None)),
            session_results: std::sync::Arc::new(parking_lot::Mutex::new(
                std::collections::HashMap::new(),
            )),
            plugin_host: std::sync::Arc::clone(&plugin_host),
            source_manager: std::sync::Arc::clone(&source_manager),
            download_manager: std::sync::Arc::clone(&download_manager),
            stems_service: std::sync::Arc::clone(&stems_service),
            stems_controller: std::sync::Arc::clone(&stems_controller),
            loudness,
            store_songs_cache: std::sync::Arc::new(parking_lot::Mutex::new(
                std::collections::HashMap::new(),
            )),
        };
        events.attach_state(app_state.clone());
        mic_registry.set_app_handle(events.clone());
        stems_controller.attach_app(events.clone());

        let updated_from = about::record_run(&store, env!("CARGO_PKG_VERSION"));
        let about_state = Some(about::AboutState { updated_from });
        let updates = updates::UpdateService::new(events.clone());
        rt.spawn(std::sync::Arc::clone(&updates).watch());
        let gamepad = Some(GamepadService::start(events.clone()));

        // Background tasks mirroring src-tauri/src/lib.rs
        let bg_handle = events.clone();
        rt.spawn(async move {
            commands::library::run_background_scan(bg_handle).await;
        });

        let mut plugin_changes = plugin_host.subscribe_changes();
        let changes_handle = events.clone();
        rt.spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            while let Ok(_) | Err(RecvError::Lagged(_)) = plugin_changes.recv().await {
                let st = changes_handle.state();
                commands::plugins::emit_plugins_changed(&changes_handle, &st);
                commands::store::emit_store_sources_changed(&changes_handle, &st);
            }
        });

        let mut dl_changes = download_manager.subscribe_downloads_changed();
        let dl_handle = events.clone();
        rt.spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_millis(100));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut last_emit = tokio::time::Instant::now() - std::time::Duration::from_secs(1);
            let mut pending: Option<Vec<encore_plugins::DownloadJob>> = None;
            let min_interval = std::time::Duration::from_millis(100);
            loop {
                tokio::select! {
                    r = dl_changes.recv() => match r {
                        Ok(jobs) => {
                            let now = tokio::time::Instant::now();
                            if now.duration_since(last_emit) >= min_interval {
                                last_emit = now;
                                pending = None;
                                commands::store::emit_downloads_changed(&dl_handle, jobs);
                            } else {
                                pending = Some(jobs);
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    },
                    _ = ticker.tick() => {
                        if let Some(jobs) = pending.take() {
                            last_emit = tokio::time::Instant::now();
                            commands::store::emit_downloads_changed(&dl_handle, jobs);
                        }
                    }
                }
            }
        });

        if !window::is_headless() {
            let stems_ctrl = std::sync::Arc::clone(&stems_controller);
            rt.spawn(async move {
                // Once the start is through
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                stems_ctrl.finish_old_test();
            });
        }

        let mut stems_rx = stems_service.subscribe();
        let stems_handle = events.clone();
        let stems_ctrl = std::sync::Arc::clone(&stems_controller);
        rt.spawn(async move {
            use events::EmitEvent;
            let mut ticker = tokio::time::interval(std::time::Duration::from_millis(250));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut last_emit = tokio::time::Instant::now() - std::time::Duration::from_secs(1);
            let mut pending = false;
            let min_interval = std::time::Duration::from_millis(250);
            loop {
                tokio::select! {
                    ev = stems_rx.recv() => match ev {
                        Ok(stems::StemsEvent::QueueChanged(_)) => {
                            let now = tokio::time::Instant::now();
                            if now.duration_since(last_emit) >= min_interval {
                                last_emit = now;
                                pending = false;
                                let _ = stems_ctrl.overview().emit(&stems_handle);
                            } else {
                                pending = true;
                            }
                        }
                        Ok(stems::StemsEvent::SongChanged { song_id, state }) => {
                            let _ = (commands::stems::StemsSongChangedEvent { song_id, state }).emit(&stems_handle);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    },
                    n = stems_notify_rx.recv() => match n {
                        Some(()) => {
                            let now = tokio::time::Instant::now();
                            if now.duration_since(last_emit) >= min_interval {
                                last_emit = now;
                                pending = false;
                                let _ = stems_ctrl.overview().emit(&stems_handle);
                            } else {
                                pending = true;
                            }
                        }
                        None => break,
                    },
                    _ = ticker.tick() => {
                        if pending {
                            last_emit = tokio::time::Instant::now();
                            pending = false;
                            let _ = stems_ctrl.overview().emit(&stems_handle);
                        }
                    }
                }
            }
        });

        let mut song_added_rx = download_manager.subscribe_song_added();
        let sa_handle = events.clone();
        rt.spawn(async move {
            use events::EmitEvent;
            while let Ok(ev) = song_added_rx.recv().await {
                let st = sa_handle.state();
                st.stems_service.enqueue_new_song(&ev.song_id);
                st.loudness.wake();
                let _ = (commands::store::SongAddedEvent {
                    song_id: ev.song_id,
                    title: ev.title,
                    job_id: ev.job_id,
                    pending_id: ev.pending_id,
                })
                .emit(&sa_handle);
            }
        });

        let startup_store = events.clone();
        rt.spawn(async move {
            let st = startup_store.state();
            commands::store::ensure_sources_started(&startup_store, &st).await;
            // For the comparison shots: gets these results from the debug source at the start
            #[cfg(debug_assertions)]
            if let Ok(ids) = std::env::var("ENCORE_DEBUG_GET") {
                for id in ids.split(',').filter(|i| !i.is_empty()) {
                    let _ = commands::store::downloads_start(&st, "fake-source".into(), id.into())
                        .await;
                }
            }
        });

        Self {
            events,
            store: Some(store),
            settings,
            gamepad,
            runtime: Some(rt),
            app_state: Some(app_state),
            about_state,
            updates: Some(updates),
            library_folders: initial_paths,
        }
    }

    pub fn shutdown(&self) {
        if let Some(st) = &self.app_state {
            st.audio_engine.silence();
            st.stems_service.shutdown();
            if let Some(rt) = &self.runtime {
                let host = std::sync::Arc::clone(&st.plugin_host);
                rt.block_on(async move {
                    host.stop_all().await;
                });
            }
        }
    }

    pub fn save_settings(&self, settings: &Settings) {
        if let Some(store) = &self.store {
            let _ = store.set_settings(settings);
        }
    }

    pub fn set_favorite(&self, song_id: &str, fav: bool) {
        if let Some(store) = &self.store {
            let now = chrono::Utc::now().timestamp();
            if fav {
                let _ = store.add_favorite(song_id, now);
            } else {
                let _ = store.remove_favorite(song_id);
            }
        }
    }

    pub fn add_library_folder(&mut self, path: PathBuf) {
        if !self.library_folders.contains(&path) {
            self.library_folders.push(path.clone());
        }
        if let Some(store) = &self.store {
            let now = chrono::Utc::now().timestamp();
            let _ = store.add_library_folder(&path.to_string_lossy(), now);
        }
    }

    pub fn load_library_songs(&self) -> Vec<LibrarySongItem> {
        let Some(store) = &self.store else {
            return seed_library();
        };
        let Ok(records) = store.get_all_songs() else {
            return seed_library();
        };
        let favs: HashSet<String> = store
            .list_favorites()
            .map(|v| v.into_iter().map(|f| f.song_id).collect())
            .unwrap_or_default();
        records
            .into_iter()
            .filter(|r| {
                matches!(
                    r.status,
                    SongStatus::Ok | SongStatus::Pending | SongStatus::Failed
                )
            })
            .map(|r| {
                // `minutes()`: m:ss, floored
                let secs = (r.duration_ms / 1000.0).max(0.0).floor() as u32;
                let duration_label = format!("{}:{:02}", secs / 60, secs % 60);
                // No screen colour: the card is ivory (`cardColor`)
                let accent = r.screen_color.unwrap_or_default();
                let preview_start_ms = r.preview_start_ms.unwrap_or(r.duration_ms * 0.3);
                let parts = if r.is_duet {
                    vec![
                        r.p1_name.unwrap_or_else(|| "Part 1".into()),
                        r.p2_name.unwrap_or_else(|| "Part 2".into()),
                    ]
                } else {
                    vec!["Main".into()]
                };
                LibrarySongItem {
                    pending: r.status == SongStatus::Pending,
                    job_id: r.id.strip_prefix("pending:").map(str::to_string),
                    broken: r.broken_reason.is_some(),
                    favorite: favs.contains(&r.id),
                    id: r.id,
                    title: r.title,
                    artist: r.artist,
                    genre: r.genre.unwrap_or_default(),
                    year: r.year.map(|y| y.to_string()).unwrap_or_default(),
                    language: r.language.unwrap_or_default(),
                    duration_label,
                    duration_ms: r.duration_ms,
                    preview_start_ms,
                    best_score: None,
                    plays: 0,
                    is_duet: r.is_duet,
                    has_video: r.has_video,
                    has_stems: r.has_vocals_stem,
                    difficulty: if r.has_golden {
                        "Medium".into()
                    } else {
                        "Easy".into()
                    },
                    cover_path: r.cover_path,
                    video_path: r.video_path,
                    audio_path: if r.audio_path.is_empty() {
                        None
                    } else {
                        Some(r.audio_path)
                    },
                    accent_hex: accent,
                    parts,
                }
            })
            .collect()
    }

    pub fn load_chart(&self, song: &LibrarySongItem) -> Song {
        if let Some(store) = &self.store {
            if let Ok(Some(rec)) = store.get_song(&song.id) {
                if let Ok(txt) = std::fs::read_to_string(&rec.txt_path) {
                    if let Ok(parsed) = parse_ultrastar_txt(&txt) {
                        return parsed;
                    }
                }
            }
        }
        sample_song_chart()
    }

    pub fn load_events(&self) -> Vec<PartyEventItem> {
        let Some(store) = &self.store else {
            return seed_events();
        };
        let Ok(list) = store.event_list() else {
            return Vec::new();
        };
        list.into_iter()
            .map(|e| PartyEventItem {
                id: e.id,
                name: e.name,
                date_label: if e.ended_at.is_none() {
                    "Tonight · Live".into()
                } else {
                    "Past event".into()
                },
                active: e.ended_at.is_none(),
                songs_sung: e.rounds,
                top_singer: "—".into(),
                top_score: 0,
                entries: Vec::new(),
            })
            .collect()
    }

    pub fn list_dir(path: &PathBuf) -> Vec<FileEntryItem> {
        let Ok(rd) = std::fs::read_dir(path) else {
            return Vec::new();
        };
        let mut items: Vec<FileEntryItem> = rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    return None;
                }
                let p = e.path();
                let meta = e.metadata().ok()?;
                let is_dir = meta.is_dir();
                let size_label = if is_dir {
                    "Folder".to_string()
                } else {
                    let kb = meta.len() / 1024;
                    if kb >= 1024 {
                        format!("{:.1} MB", kb as f64 / 1024.0)
                    } else {
                        format!("{kb} KB")
                    }
                };
                Some(FileEntryItem {
                    name,
                    path: p,
                    is_dir,
                    size_label,
                })
            })
            .collect();
        items.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        items
    }

    // ─── Real AppState live queries & commands (no stubs when app_state is Some) ───

    pub fn load_mics(&self) -> Vec<MicSlotInfo> {
        let Some(st) = &self.app_state else {
            return seed_mics();
        };
        st.mic_registry
            .list_mics()
            .map(Self::mic_slots)
            .unwrap_or_default()
    }

    pub fn mic_slots(list: Vec<mics::Mic>) -> Vec<MicSlotInfo> {
        list.into_iter()
            .map(|mc| MicSlotInfo {
                mic_id: mc.number,
                name: format!("Mic {}", mc.number),
                device_name: mc.device_name,
                channel: mc.channel + 1,
                color: format!("{:?}", mc.color).to_lowercase().replace('_', "-"),
                gain: mc.gain as f32,
                latency_ms: mc.latency_ms as f32,
                level: 0.0,
                connected: mc.connected,
            })
            .collect()
    }

    pub fn load_plugins(&self) -> Vec<PluginItem> {
        let Some(st) = &self.app_state else {
            return seed_plugins();
        };
        st.plugin_host
            .list()
            .into_iter()
            .map(|p| {
                let enabled = matches!(
                    p.state,
                    encore_plugins::PluginStatus::Ready | encore_plugins::PluginStatus::Running
                );
                let status = match p.state {
                    encore_plugins::PluginStatus::Running => "Running",
                    encore_plugins::PluginStatus::Ready => "Ready",
                    encore_plugins::PluginStatus::Off => "Off",
                    encore_plugins::PluginStatus::Unavailable => "Unavailable",
                    encore_plugins::PluginStatus::Error => "Error",
                }
                .to_string();
                PluginItem {
                    id: p.id,
                    name: p.name,
                    version: p.version,
                    author: p.description.unwrap_or_default(),
                    enabled,
                    kind: "Plugin".into(),
                    status,
                }
            })
            .collect()
    }

    pub fn load_stems_models(&self) -> Vec<StemModelItem> {
        let Some(st) = &self.app_state else {
            return seed_stem_models();
        };
        let ov = st.stems_controller.overview();
        let active_id = ov.settings.model.clone().unwrap_or_default();
        ov.models
            .into_iter()
            .map(|md| StemModelItem {
                active: md.id == active_id,
                id: md.id,
                name: md.name,
                size_label: format!("{} MB", md.mb),
                quality: md
                    .quality
                    .map(|q| format!("{q:?}"))
                    .unwrap_or_else(|| "Standard".into()),
                speed_label: md
                    .speed
                    .map(|sp| format!("{sp:.1}× realtime"))
                    .unwrap_or_else(|| "Not benchmarked".into()),
                installed: md.downloaded,
            })
            .collect()
    }

    pub fn load_downloads(&self) -> Vec<DownloadItem> {
        let Some(st) = &self.app_state else {
            return seed_downloads();
        };
        st.download_manager
            .list()
            .into_iter()
            .map(|j| DownloadItem {
                id: j.id,
                title: j.song.title,
                artist: j.song.artist,
                source: j.song.source_id,
                progress: j.fraction.unwrap_or(0.0) as f32,
                status: format!("{:?}", j.state),
            })
            .collect()
    }

    pub fn play_ui_sound(&self, kind: encore_audio::UiSoundKind) {
        if let Some(st) = &self.app_state {
            st.audio_engine.play_ui_sound(kind);
        }
    }

    /// Get Ready's Preview, in the key and with the guide vocal of the setup.
    pub fn preview_song(
        &self,
        song: &LibrarySongItem,
        chart: &Song,
        key_shift: i32,
        vocal_vol: f32,
    ) {
        self.preview_start(song, Some(chart), 30_000.0, key_shift, vocal_vol);
    }

    /// The Library's preview of the focused song.
    pub fn preview_from(&self, song: &LibrarySongItem, start_ms: f64) {
        self.preview_start(song, None, start_ms, 0, 1.0);
    }

    /// Starting a preview can decode a whole song: it happens in the background, and a newer one or a stop wins.
    fn preview_start(
        &self,
        song: &LibrarySongItem,
        chart: Option<&Song>,
        start_ms: f64,
        key_shift: i32,
        vocal_vol: f32,
    ) {
        let (Some(st), Some(rt), Some(audio)) = (&self.app_state, &self.runtime, &song.audio_path)
        else {
            return;
        };
        let generation = st.audio_engine.reserve_preview();
        let (st, audio) = (st.clone(), audio.clone());
        let vocals = chart.and_then(|c| c.header.vocals.clone());
        let instrumental = chart.and_then(|c| c.header.instrumental.clone());
        rt.spawn_blocking(move || {
            if let Err(e) = commands::playback::preview_play_reserved(
                &st,
                generation,
                audio,
                vocals,
                instrumental,
                Some(start_ms),
                Some(key_shift),
                Some(vocal_vol),
            ) {
                tracing::warn!("preview: {e:?}");
            }
        });
    }

    pub fn preview_set_key(&self, key_shift: i32) {
        if let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) {
            let st = st.clone();
            rt.spawn_blocking(move || commands::playback::preview_set_key(&st, key_shift));
        }
    }

    pub fn preview_set_vocal_volume(&self, vol: f32) {
        if let Some(st) = &self.app_state {
            let _ = commands::playback::preview_set_vocal_volume(st, vol);
        }
    }

    pub fn preview_stop(&self) {
        if let Some(st) = &self.app_state {
            let _ = commands::playback::preview_stop(st);
        }
    }

    pub fn apply_settings(&self, settings: &Settings) {
        self.save_settings(settings);
        if let Some(st) = &self.app_state {
            st.audio_engine
                .set_music_gain(encore_audio::volume_to_gain(settings.music_volume));
            st.audio_engine
                .set_preview_gain(encore_audio::preview_volume_to_gain(
                    settings.preview_volume,
                ));
            st.audio_engine
                .set_voice_gain(encore_audio::voice_volume_to_gain(settings.voice_volume));
            st.audio_engine
                .set_ui_sound_config(Some(encore_audio::volume_to_gain(settings.ui_sfx_volume)));
        }
    }

    pub fn start_sing_live(
        &self,
        song: &LibrarySongItem,
        chart: &Song,
        key_shift: i32,
        setup: &[encore_core::GetReadySlot],
    ) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let app = self.events.clone();
        let st_c = st.clone();
        let song_id = song.id.clone();
        let backing = song.audio_path.clone().unwrap_or_default();
        let (vocals, instrumental) = (
            chart.header.vocals.clone(),
            chart.header.instrumental.clone(),
        );
        let vocal_volume = self.settings.guide_vocal_volume;
        let chart_c = chart.clone();
        let setup = setup.to_vec();

        rt.spawn(async move {
            let _ = commands::playback::preview_stop(&st_c);
            // The slots Get Ready set up: each singer on their mic and part (`SingSlotConfig`)
            let slots: Vec<singing::SingSlotConfig> = setup
                .iter()
                .map(|g| singing::SingSlotConfig {
                    mic_number: g.mic_number,
                    part_index: g.part_index.min(chart_c.parts.len().saturating_sub(1)),
                    difficulty: g.difficulty,
                    singer: match &g.singer {
                        Some(n) => singing::Singer::Named {
                            name: n.clone(),
                            profile_id: None,
                            is_guest: false,
                        },
                        None => singing::Singer::Anonymous,
                    },
                })
                .collect();

            if !slots.is_empty() {
                let req = mics::MicListenRequest {
                    mics: mics::MicListenTarget::Numbers(
                        slots.iter().map(|s| s.mic_number).collect(),
                    ),
                    mode: mics::MicListenMode::Pitch,
                    voice: true,
                };
                let _ = commands::mics::mics_listen(&st_c, req).await;
                let _ = commands::singing::sing_session_start(
                    app.clone(),
                    &st_c,
                    song_id,
                    chart_c,
                    key_shift,
                    slots,
                )
                .await;
            }
            if !backing.is_empty() {
                let _ = commands::playback::start_media_playback(
                    app,
                    &st_c,
                    backing,
                    vocals,
                    instrumental,
                    // The screen decodes the video itself (`FfmpegVideoStream`)
                    None,
                    None,
                    Some(vocal_volume),
                    Some(0.0),
                    Some(key_shift),
                )
                .await;
            }
        });
    }

    pub fn pause_sing_live(&self) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            let _ = commands::playback::pause_media_playback(&st_c).await;
        });
    }

    pub fn resume_sing_live(&self) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            let _ = commands::playback::resume_media_playback(&st_c).await;
        });
    }

    /// Resume from the pause menu: seek to the count-in start first, then play, in order.
    pub fn sing_seek_and_resume(&self, ms: f64) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            let _ = commands::singing::sing_session_seek(&st_c, ms).await;
            let _ = commands::playback::resume_media_playback(&st_c).await;
        });
    }

    pub fn stop_sing_live(&self) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            st_c.mic_registry.release_all();
            st_c.mic_registry.set_pitch_callback(None);
            let _ = commands::singing::sing_session_stop(&st_c).await;
            let _ = commands::playback::stop_media_playback(&st_c).await;
        });
    }

    /// Sing's ◀ ▶ and Skip: the song, the video and the scorers jump to `ms` (`sing_session_seek`).
    pub fn sing_seek(&self, ms: f64) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            let _ = commands::singing::sing_session_seek(&st_c, ms).await;
        });
    }

    /// The pause menu's Key, applied on resume (`sing_session_set_key`).
    pub fn sing_set_key(&self, key_shift: i32) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            let _ = commands::singing::sing_session_set_key(&st_c, key_shift).await;
        });
    }

    /// The pause menu's Guide vocal on the running song.
    pub fn sing_set_vocal_volume(&self, vol: f32) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            let _ = commands::playback::set_media_vocal_volume(&st_c, vol).await;
        });
    }

    /// Restart song: the music back to the start, then the scores (`sing_session_restart`), and playing again.
    pub fn sing_restart(&self) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            let _ = commands::singing::sing_session_restart(&st_c).await;
            let _ = commands::playback::resume_media_playback(&st_c).await;
        });
    }

    /// Get Ready's live levels: every mic in level mode with voice (GetReadyScreen's `micsListen` lease). The mics
    /// start in the background: opening them can take a second. Returns the lease to release.
    pub fn listen_levels(&self) -> Option<LevelLease> {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return None;
        };
        let lease = LevelLease::default();
        let (st_c, mine) = (st.clone(), lease.clone());
        rt.spawn(async move {
            let req = mics::MicListenRequest {
                mics: mics::MicListenTarget::All("all".into()),
                mode: mics::MicListenMode::Level,
                voice: true,
            };
            let Ok(id) = commands::mics::mics_listen(&st_c, req).await else {
                return;
            };
            let gone = {
                let mut l = mine.0.lock().unwrap_or_else(|e| e.into_inner());
                l.id = Some(id.clone());
                l.released
            };
            if gone {
                Self::let_go(&st_c, id).await;
            }
        });
        Some(lease)
    }

    pub fn release_levels(&self, lease: LevelLease) {
        let id = {
            let mut l = lease.0.lock().unwrap_or_else(|e| e.into_inner());
            l.released = true;
            l.id.clone()
        };
        // One still starting is let go as soon as it has started
        if let Some(id) = id {
            self.release_lease(id);
        }
    }

    pub fn release_lease(&self, lease: String) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move { Self::let_go(&st_c, lease).await });
    }

    /// Released a moment later, so Sing's session takes its own lease without the streams dropping.
    async fn let_go(st: &state::AppState, lease: String) {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        let _ = commands::mics::mics_release(st, lease).await;
    }

    /// The song is over with singers: their scores are saved and the result comes back for Results
    /// (`sing_session_finish`, `result_get`); the music and the mics stop.
    pub fn sing_finish(&self) -> Option<singing::SingSessionResult> {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return None;
        };
        let st_c = st.clone();
        let result = rt.block_on(async move {
            let id = commands::singing::sing_session_finish(&st_c).await.ok()?;
            commands::singing::result_get(&st_c, id).await.ok()
        });
        self.stop_sing_live();
        result
    }

    pub fn toggle_plugin_live(&self, id: String, enabled: bool) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        let app = self.events.clone();
        rt.spawn(async move {
            let _ = commands::plugins::plugins_set_enabled(app, id, enabled, &st_c).await;
        });
    }

    pub fn rescan_plugins_live(&self) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        let app = self.events.clone();
        rt.spawn(async move {
            let _ = commands::plugins::plugins_rescan(app, &st_c).await;
        });
    }

    pub fn open_plugins_folder(&self) {
        let folder = paths::plugins_root();
        let _ = std::fs::create_dir_all(folder);
        let _ = updates::open_path(folder);
    }

    // ---- Settings (SettingsScreen's IPC): the same commands the Tauri screen calls.

    pub fn settings_mics(&self) -> Vec<mics::Mic> {
        self.app_state
            .as_ref()
            .and_then(|st| commands::mics::mics_list(st).ok())
            .unwrap_or_default()
    }

    pub fn settings_folders(&self) -> Vec<commands::library::LibraryFolderInfo> {
        self.app_state
            .as_ref()
            .and_then(|st| commands::library::get_library_folders(st).ok())
            .unwrap_or_default()
    }

    /// `settings_update`: saves the patch and applies the volumes to the audio engine.
    pub fn settings_patch(&mut self, patch: encore_store::SettingsPatch) {
        if let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) {
            if let Ok(s) = rt.block_on(commands::settings::settings_update(
                self.events.clone(),
                st,
                patch.clone(),
            )) {
                self.settings = s;
                return;
            }
        }
        self.settings.apply_patch(patch);
        self.save_settings(&self.settings.clone());
    }

    pub fn settings_mic_color(&self, number: u32, color: mics::MicColor) {
        if let Some(st) = &self.app_state {
            let _ = commands::mics::mic_set_color(st, number, color);
        }
    }

    pub fn settings_mic_gain(&self, number: u32, gain: f64) {
        if let Some(st) = &self.app_state {
            let _ = commands::mics::mic_set_gain(st, number, gain);
        }
    }

    pub fn settings_mic_latency(&self, device_id: &str, ms: i64, calibrated: bool) {
        if let Some(st) = &self.app_state {
            let _ =
                commands::mics::device_set_latency(st, device_id.to_string(), ms, Some(calibrated));
        }
    }

    pub fn settings_mic_remove(&self, number: u32) {
        if let Some(st) = &self.app_state {
            let _ = commands::mics::mic_remove(st, number);
        }
    }

    /// Runs `job` off the UI thread and hands its result to `done` on it.
    pub fn work<T: Send + 'static>(
        &self,
        job: impl FnOnce(AppEvents, &crate::state::AppState) -> T + Send + 'static,
        done: impl FnOnce(&mut crate::app::EncoreApp, T) + Send + 'static,
    ) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let (st, events) = (st.clone(), self.events.clone());
        rt.spawn_blocking(move || {
            let out = job(events.clone(), &st);
            events.then(move |app| done(app, out));
        });
    }

    /// `work` for a job that waits.
    pub fn work_async<T: Send + 'static, F: std::future::Future<Output = T> + Send>(
        &self,
        job: impl FnOnce(crate::state::AppState) -> F + Send + 'static,
        done: impl FnOnce(&mut crate::app::EncoreApp, T) + Send + 'static,
    ) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let (st, events) = (st.clone(), self.events.clone());
        rt.spawn(async move {
            let out = job(st).await;
            events.then(move |app| done(app, out));
        });
    }

    /// Every installed plugin, as the plugin host has it.
    pub fn plugin_infos(&self) -> Vec<encore_plugins::PluginInfo> {
        self.app_state
            .as_ref()
            .map(|st| st.plugin_host.list())
            .unwrap_or_default()
    }

    /// The interfaces the app knows now.
    pub fn input_devices(&self) -> Vec<encore_audio::AudioDeviceInfo> {
        self.app_state
            .as_ref()
            .map(commands::mics::input_devices_current)
            .unwrap_or_default()
    }

    pub fn rescan_library_live(&self) {
        let Some(rt) = &self.runtime else {
            return;
        };
        let app = self.events.clone();
        rt.spawn(async move {
            commands::library::run_background_scan(app).await;
        });
    }

    pub fn cancel_download_live(&self, id: String) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            st_c.download_manager.cancel(&id).await;
        });
    }

    pub fn retry_download_live(&self, id: String) {
        if let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) {
            let st = st.clone();
            rt.spawn(async move { st.download_manager.retry(&id) });
        }
    }

    pub fn remove_download_live(&self, id: String) {
        if let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) {
            let st = st.clone();
            rt.spawn(async move { st.download_manager.remove(&id) });
        }
    }

    pub fn download_jobs(&self) -> Vec<encore_plugins::DownloadJob> {
        self.app_state
            .as_ref()
            .map(|st| st.download_manager.list())
            .unwrap_or_default()
    }

    /// The ids of the song sources that can answer now.
    pub fn ready_source_ids(&self) -> Vec<String> {
        self.app_state
            .as_ref()
            .map(|st| {
                st.source_manager
                    .ready_sources()
                    .into_iter()
                    .map(|s| s.id)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A page of the sources' songs for a query (LibraryScreen `fetchSources`), answered with `AppEvent::StorePage`.
    /// Pages with only songs already in the library are skipped; it stops once `current` moves on from `seq`.
    pub fn store_page_live(
        &self,
        seq: u64,
        current: std::sync::Arc<std::sync::atomic::AtomicU64>,
        query: String,
        cursor: Option<String>,
    ) {
        const MAX_EMPTY_PAGES: usize = 20;
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st = st.clone();
        let app = self.events.clone();
        rt.spawn(async move {
            let first = cursor.is_none();
            let mut at = cursor;
            let mut page = commands::store::store_search(
                app.clone(),
                &st,
                query.clone(),
                at.take(),
                Some(true),
            )
            .await;
            for _ in 0..MAX_EMPTY_PAGES {
                if current.load(std::sync::atomic::Ordering::Relaxed) != seq {
                    return;
                }
                match &page {
                    Ok(p) if p.songs.is_empty() && p.more && p.next_cursor.is_some() => {
                        let next = p.next_cursor.clone();
                        page = commands::store::store_search(
                            app.clone(),
                            &st,
                            query.clone(),
                            next,
                            Some(true),
                        )
                        .await;
                    }
                    _ => break,
                }
            }
            let page = page.ok();
            app.emit(events::AppEvent::StorePage {
                seq,
                first,
                failed: page.is_none(),
                cursor: page
                    .as_ref()
                    .filter(|p| p.more)
                    .and_then(|p| p.next_cursor.clone()),
                songs: page.map(|p| p.songs).unwrap_or_default(),
            });
        });
    }

    /// Plays a source song's sample, answered with `AppEvent::StorePreview` once it plays.
    pub fn store_preview_live(&self, key: String, source_id: String, result_id: String) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st = st.clone();
        let app = self.events.clone();
        rt.spawn(async move {
            if commands::store::store_preview_play(&st, source_id, result_id)
                .await
                .is_ok()
            {
                app.emit(events::AppEvent::StorePreview { key });
            }
        });
    }

    /// Moves a song's files to the Trash and takes it out of the library.
    pub fn delete_song(&self, id: &str) -> bool {
        self.app_state
            .as_ref()
            .is_some_and(|st| commands::library::song_delete(st, id.to_string()).is_ok())
    }

    pub fn clear_finished_downloads_live(&self) {
        if let Some(st) = &self.app_state {
            st.download_manager.clear_finished();
        }
    }

    pub fn use_stems_model_live(&self, id: String) {
        if let Some(st) = &self.app_state {
            let _ = st.stems_controller.use_model(&id);
        }
    }

    pub fn cancel_stems_model_live(&self, id: String) {
        if let Some(st) = &self.app_state {
            let _ = st.stems_controller.cancel_model(&id);
        }
    }

    pub fn download_stems_model_live(&self, id: String) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            let _ = commands::stems::stems_download_model(id, &st_c).await;
        });
    }

    pub fn remove_stems_model_live(&self, id: String) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        rt.spawn(async move {
            let _ = commands::stems::stems_remove_model(id, &st_c).await;
        });
    }

    pub fn mic_set_gain_live(&self, mic_id: u32, gain: f64) {
        if let Some(st) = &self.app_state {
            let _ = st.mic_registry.set_gain(mic_id, gain);
        }
    }

    pub fn mic_cycle_color_live(&self, mic_id: u32) {
        let Some(st) = &self.app_state else {
            return;
        };
        let order = [
            mics::MicColor::Red,
            mics::MicColor::Blue,
            mics::MicColor::Green,
            mics::MicColor::Yellow,
            mics::MicColor::Orange,
            mics::MicColor::Purple,
            mics::MicColor::Pink,
            mics::MicColor::Cyan,
            mics::MicColor::Mint,
            mics::MicColor::Magenta,
        ];
        if let Ok(list) = st.mic_registry.list_mics() {
            if let Some(mc) = list.into_iter().find(|m| m.number == mic_id) {
                let idx = order.iter().position(|c| *c == mc.color).unwrap_or(0);
                let next = order[(idx + 1) % order.len()];
                let _ = st.mic_registry.set_color(mic_id, next);
            }
        }
    }

    pub fn start_calibration_live(&self) {
        let Some(st) = &self.app_state else {
            return;
        };
        let ids: Vec<String> = st
            .mic_registry
            .list_mics()
            .unwrap_or_default()
            .into_iter()
            .map(|m| m.device_id)
            .collect();
        let _ = commands::calibration::latency_calibrate_start(st, self.events.clone(), ids);
    }

    pub fn cancel_calibration_live(&self) {
        if let Some(st) = &self.app_state {
            let _ = commands::calibration::latency_calibrate_cancel(st);
        }
    }

    pub fn search_store_live(&self, query: String) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        let app = self.events.clone();
        rt.spawn(async move {
            let res = if query.trim().is_empty() {
                commands::store::store_shelf(app.clone(), &st_c, "popular".into(), None)
                    .await
                    .map(|d| d.songs)
            } else {
                commands::store::store_search(app.clone(), &st_c, query, None, Some(false))
                    .await
                    .map(|d| d.songs)
            };
            if let Ok(songs) = res {
                let mapped: Vec<StoreSongItem> = songs
                    .into_iter()
                    .map(|s| StoreSongItem {
                        id: s.key,
                        title: s.title,
                        artist: s.artist,
                        source: s.source_name,
                        accent_hex: s.color,
                        is_duet: false,
                        has_video: false,
                        duration_label: s.year.map(|y| y.to_string()).unwrap_or_default(),
                    })
                    .collect();
                app.emit(events::AppEvent::StoreResults(mapped));
            }
        });
    }

    pub fn queue_download_live(&self, source_id: String, result_id: String) {
        let (Some(st), Some(rt)) = (&self.app_state, &self.runtime) else {
            return;
        };
        let st_c = st.clone();
        let app = self.events.clone();
        rt.spawn(async move {
            let res = commands::store::downloads_start(&st_c, source_id, result_id).await;
            if let Err(e) = res {
                app.emit(events::AppEvent::Toast {
                    message: format!("Download failed: {e}"),
                    kind: events::ToastKind::Error,
                });
            }
        });
    }

    pub fn add_event_live(&self, name: &str) -> Option<String> {
        let store = self.store.as_ref()?;
        store.event_start(name).ok().map(|e| e.id)
    }

    pub fn end_event_live(&self, id: &str) {
        if let Some(store) = &self.store {
            let _ = store.event_end(id);
        }
    }
}

pub fn sample_song_chart() -> Song {
    const TXT: &str = "\
#TITLE:Midnight Lights
#ARTIST:The Encore Band
#MP3:demo.mp3
#BPM:120
#GAP:500
: 0 3 60 Mid-
: 3 3 62 night 
: 6 4 64 lights 
* 10 6 67 are 
* 16 4 65 shi-
: 20 6 64 ning 
- 28
: 30 4 62 grab 
: 34 3 64 a 
F 38 4 65 mic 
* 42 8 69 and 
* 50 8 67 sing!
- 60
: 62 4 64 We 
: 66 4 67 hold 
: 70 4 69 the 
* 74 8 71 night 
: 82 6 67 bright
E
";
    parse_ultrastar_txt(TXT).expect("parse built-in sample song")
}

pub fn seed_library() -> Vec<LibrarySongItem> {
    vec![
        LibrarySongItem {
            id: "midnight-lights".into(),
            title: "Midnight Lights".into(),
            artist: "The Encore Band".into(),
            genre: "Synthpop".into(),
            year: "2026".into(),
            language: "English".into(),
            duration_label: "3:42".into(),
            duration_ms: 222_000.0,
            preview_start_ms: 222_000.0 * 0.3,
            best_score: Some(9_420),
            plays: 14,
            favorite: true,
            is_duet: true,
            has_video: true,
            has_stems: true,
            difficulty: "Medium".into(),
            cover_path: None,
            video_path: None,
            audio_path: None,
            pending: false,
            job_id: None,
            broken: false,
            accent_hex: "#f04c28".into(),
            parts: vec!["Lead".into(), "Harmony".into()],
        },
        LibrarySongItem {
            id: "neon-harbor".into(),
            title: "Neon Harbor".into(),
            artist: "Solar Drive".into(),
            genre: "Indie Rock".into(),
            year: "2024".into(),
            language: "English".into(),
            duration_label: "4:08".into(),
            duration_ms: 248_000.0,
            preview_start_ms: 248_000.0 * 0.3,
            best_score: Some(8_760),
            plays: 9,
            favorite: true,
            is_duet: false,
            has_video: true,
            has_stems: false,
            difficulty: "Easy".into(),
            cover_path: None,
            video_path: None,
            audio_path: None,
            pending: false,
            job_id: None,
            broken: false,
            accent_hex: "#3e9bff".into(),
            parts: vec!["Main".into()],
        },
        LibrarySongItem {
            id: "golden-hour-run".into(),
            title: "Golden Hour Run".into(),
            artist: "Mina & The Echoes".into(),
            genre: "Pop".into(),
            year: "2025".into(),
            language: "English".into(),
            duration_label: "3:19".into(),
            duration_ms: 199_000.0,
            preview_start_ms: 199_000.0 * 0.3,
            best_score: Some(9_810),
            plays: 22,
            favorite: false,
            is_duet: true,
            has_video: false,
            has_stems: true,
            difficulty: "Hard".into(),
            cover_path: None,
            video_path: None,
            audio_path: None,
            pending: false,
            job_id: None,
            broken: false,
            accent_hex: "#ffc23d".into(),
            parts: vec!["Mina".into(), "Echo".into()],
        },
        LibrarySongItem {
            id: "nachtzug".into(),
            title: "Nachtzug".into(),
            artist: "Klara Stern".into(),
            genre: "Deutschpop".into(),
            year: "2023".into(),
            language: "German".into(),
            duration_label: "3:51".into(),
            duration_ms: 231_000.0,
            preview_start_ms: 231_000.0 * 0.3,
            best_score: None,
            plays: 2,
            favorite: false,
            is_duet: false,
            has_video: true,
            has_stems: false,
            difficulty: "Medium".into(),
            cover_path: None,
            video_path: None,
            audio_path: None,
            pending: false,
            job_id: None,
            broken: false,
            accent_hex: "#b57bff".into(),
            parts: vec!["Main".into()],
        },
        LibrarySongItem {
            id: "velvet-static".into(),
            title: "Velvet Static".into(),
            artist: "Glass District".into(),
            genre: "Alt".into(),
            year: "2022".into(),
            language: "English".into(),
            duration_label: "3:28".into(),
            duration_ms: 208_000.0,
            preview_start_ms: 208_000.0 * 0.3,
            best_score: Some(7_930),
            plays: 6,
            favorite: false,
            is_duet: false,
            has_video: true,
            has_stems: true,
            difficulty: "Medium".into(),
            cover_path: None,
            video_path: None,
            audio_path: None,
            pending: false,
            job_id: None,
            broken: false,
            accent_hex: "#3ecf6e".into(),
            parts: vec!["Main".into()],
        },
        LibrarySongItem {
            id: "paper-lanterns".into(),
            title: "Paper Lanterns".into(),
            artist: "Jun Park".into(),
            genre: "Ballad".into(),
            year: "2024".into(),
            language: "English".into(),
            duration_label: "4:24".into(),
            duration_ms: 264_000.0,
            preview_start_ms: 264_000.0 * 0.3,
            best_score: Some(9_120),
            plays: 11,
            favorite: true,
            is_duet: false,
            has_video: false,
            has_stems: false,
            difficulty: "Easy".into(),
            cover_path: None,
            video_path: None,
            audio_path: None,
            pending: false,
            job_id: None,
            broken: false,
            accent_hex: "#ff6fb5".into(),
            parts: vec!["Main".into()],
        },
        LibrarySongItem {
            id: "disco-satellite".into(),
            title: "Disco Satellite".into(),
            artist: "Orion Club".into(),
            genre: "Nu-Disco".into(),
            year: "2026".into(),
            language: "English".into(),
            duration_label: "3:15".into(),
            duration_ms: 195_000.0,
            preview_start_ms: 195_000.0 * 0.3,
            best_score: Some(8_440),
            plays: 8,
            favorite: false,
            is_duet: true,
            has_video: true,
            has_stems: true,
            difficulty: "Medium".into(),
            cover_path: None,
            video_path: None,
            audio_path: None,
            pending: false,
            job_id: None,
            broken: false,
            accent_hex: "#35d4e6".into(),
            parts: vec!["Vocal A".into(), "Vocal B".into()],
        },
        LibrarySongItem {
            id: "firework-alley".into(),
            title: "Firework Alley".into(),
            artist: "Northside".into(),
            genre: "Rock".into(),
            year: "2021".into(),
            language: "English".into(),
            duration_label: "3:56".into(),
            duration_ms: 236_000.0,
            preview_start_ms: 236_000.0 * 0.3,
            best_score: Some(8_950),
            plays: 17,
            favorite: false,
            is_duet: false,
            has_video: true,
            has_stems: false,
            difficulty: "Hard".into(),
            cover_path: None,
            video_path: None,
            audio_path: None,
            pending: false,
            job_id: None,
            broken: false,
            accent_hex: "#ff8b38".into(),
            parts: vec!["Main".into()],
        },
    ]
}

pub fn seed_mics() -> Vec<MicSlotInfo> {
    vec![
        MicSlotInfo {
            mic_id: 1,
            name: "Mic 1".into(),
            device_name: "Blue Yeti USB (Ch 1)".into(),
            channel: 1,
            color: "red".into(),
            gain: 0.72,
            latency_ms: 54.0,
            level: 0.62,
            connected: true,
        },
        MicSlotInfo {
            mic_id: 2,
            name: "Mic 2".into(),
            device_name: "Scarlett Solo (Ch 2)".into(),
            channel: 2,
            color: "blue".into(),
            gain: 0.65,
            latency_ms: 48.0,
            level: 0.41,
            connected: true,
        },
        MicSlotInfo {
            mic_id: 3,
            name: "Mic 3".into(),
            device_name: "Wireless Receiver A".into(),
            channel: 1,
            color: "green".into(),
            gain: 0.58,
            latency_ms: 62.0,
            level: 0.0,
            connected: false,
        },
    ]
}

pub fn seed_events() -> Vec<PartyEventItem> {
    vec![
        PartyEventItem {
            id: "friday-couch".into(),
            name: "Friday Couch Night".into(),
            date_label: "Tonight · Live".into(),
            active: true,
            songs_sung: 7,
            top_singer: "Tim".into(),
            top_score: 9_810,
            entries: vec![
                ("Golden Hour Run".into(), "Tim".into(), 9_810, "red".into()),
                (
                    "Midnight Lights".into(),
                    "Alex".into(),
                    9_420,
                    "blue".into(),
                ),
                (
                    "Paper Lanterns".into(),
                    "Mina".into(),
                    9_120,
                    "green".into(),
                ),
                (
                    "Firework Alley".into(),
                    "Sam".into(),
                    8_950,
                    "yellow".into(),
                ),
            ],
        },
        PartyEventItem {
            id: "new-years-encore".into(),
            name: "New Year's Encore".into(),
            date_label: "Dec 31, 2025".into(),
            active: false,
            songs_sung: 24,
            top_singer: "Alex".into(),
            top_score: 9_640,
            entries: vec![
                ("Neon Harbor".into(), "Alex".into(), 9_640, "blue".into()),
                ("Disco Satellite".into(), "Tim".into(), 9_210, "red".into()),
            ],
        },
        PartyEventItem {
            id: "summer-rooftop".into(),
            name: "Summer Rooftop".into(),
            date_label: "Aug 14, 2025".into(),
            active: false,
            songs_sung: 16,
            top_singer: "Mina".into(),
            top_score: 9_505,
            entries: vec![(
                "Velvet Static".into(),
                "Mina".into(),
                9_505,
                "purple".into(),
            )],
        },
    ]
}

pub fn seed_plugins() -> Vec<PluginItem> {
    vec![
        PluginItem {
            id: "usdb-source".into(),
            name: "USDB Song Source".into(),
            version: "1.4.2".into(),
            author: "Encore Community".into(),
            enabled: true,
            kind: "Song source".into(),
            status: "Connected".into(),
        },
        PluginItem {
            id: "party-packs".into(),
            name: "Curated Party Packs".into(),
            version: "0.9.0".into(),
            author: "Encore Community".into(),
            enabled: true,
            kind: "Song source".into(),
            status: "Ready".into(),
        },
    ]
}

pub fn seed_store_songs() -> Vec<StoreSongItem> {
    vec![
        StoreSongItem {
            id: "st-1".into(),
            title: "Starlight Avenue".into(),
            artist: "Echo Club".into(),
            source: "USDB".into(),
            accent_hex: "#f04c28".into(),
            is_duet: false,
            has_video: true,
            duration_label: "3:44".into(),
        },
        StoreSongItem {
            id: "st-2".into(),
            title: "Analog Dreams".into(),
            artist: "Kaito".into(),
            source: "USDB".into(),
            accent_hex: "#3e9bff".into(),
            is_duet: true,
            has_video: true,
            duration_label: "4:02".into(),
        },
        StoreSongItem {
            id: "st-3".into(),
            title: "Weekend Anthem".into(),
            artist: "The Lights".into(),
            source: "Party Packs".into(),
            accent_hex: "#ffc23d".into(),
            is_duet: false,
            has_video: false,
            duration_label: "3:18".into(),
        },
        StoreSongItem {
            id: "st-4".into(),
            title: "Electric Rain".into(),
            artist: "Mira & Sol".into(),
            source: "USDB".into(),
            accent_hex: "#b57bff".into(),
            is_duet: true,
            has_video: true,
            duration_label: "3:55".into(),
        },
    ]
}

pub fn seed_downloads() -> Vec<DownloadItem> {
    vec![
        DownloadItem {
            id: "dl-1".into(),
            title: "Starlight Avenue".into(),
            artist: "Echo Club".into(),
            source: "USDB".into(),
            progress: 0.68,
            status: "Downloading video…".into(),
        },
        DownloadItem {
            id: "dl-2".into(),
            title: "Weekend Anthem".into(),
            artist: "The Lights".into(),
            source: "Party Packs".into(),
            progress: 1.0,
            status: "Added to library".into(),
        },
    ]
}

pub fn seed_stem_models() -> Vec<StemModelItem> {
    vec![
        StemModelItem {
            id: "htdemucs_fast".into(),
            name: "Fast (Balanced)".into(),
            size_label: "84 MB".into(),
            quality: "Good".into(),
            speed_label: "2.8× realtime".into(),
            installed: true,
            active: true,
        },
        StemModelItem {
            id: "htdemucs_hq".into(),
            name: "Studio Quality".into(),
            size_label: "320 MB".into(),
            quality: "Best".into(),
            speed_label: "0.9× realtime".into(),
            installed: false,
            active: false,
        },
        StemModelItem {
            id: "htdemucs_lite".into(),
            name: "Lite (Laptop)".into(),
            size_label: "42 MB".into(),
            quality: "Standard".into(),
            speed_label: "4.5× realtime".into(),
            installed: true,
            active: false,
        },
    ]
}
