pub mod about;
pub mod calibration;
pub mod commands;
pub mod error;
pub mod gamepad;
pub mod ipc;
pub mod library;
pub mod loudness;
pub mod mics;
pub mod paths;
pub mod singing;
pub mod state;
pub mod stems;
pub mod updates;
pub mod video_bars;
pub mod window;

pub use error::AppError;
pub use state::AppState;

use std::sync::{Arc, Mutex};
use tauri::Manager;
use tauri_specta::Event;

/// The app's log file (`<app data>/logs/encore.log`): written with the same filter as stderr.
/// Each start renames the last run's file to `encore.log.1`, so two runs are kept.
#[derive(Clone)]
struct AppLogFile(Arc<Mutex<std::fs::File>>);

impl std::io::Write for AppLogFile {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).flush()
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for AppLogFile {
    type Writer = AppLogFile;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

fn open_app_log(logs_root: &std::path::Path) -> Option<AppLogFile> {
    std::fs::create_dir_all(logs_root).ok()?;
    let current = logs_root.join("encore.log");
    let previous = logs_root.join("encore.log.1");
    if current.exists() {
        let _ = std::fs::remove_file(&previous);
        let _ = std::fs::rename(&current, &previous);
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&current)
        .ok()?;
    Some(AppLogFile(Arc::new(Mutex::new(file))))
}

/// The log filter when RUST_LOG is unset. symphonia logs every junk byte of a file it misreads at
/// warn or info, so it's held to errors: one bad sample can't flood the log.
fn default_log_filter() -> &'static str {
    #[cfg(debug_assertions)]
    return "info,encore=debug,webview=debug,symphonia=error";
    #[cfg(not(debug_assertions))]
    return "info,symphonia=error";
}

/// Sets up tracing: stderr (as before, the dev harness reads it) and the app log file.
fn init_logging(logs_root: &std::path::Path) {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::Layer;

    let make_filter = || {
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_log_filter()))
    };
    let stderr_layer = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_filter(make_filter());
    let file_layer = open_app_log(logs_root).map(|file| {
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(file)
            .with_filter(make_filter())
    });
    let _ = tracing_subscriber::registry()
        .with(stderr_layer)
        .with(file_layer)
        .try_init();
}

pub fn run() {
    let context = tauri::generate_context!();
    let data_dir = paths::init_app_data_dir(&context.config().identifier);
    let cache_dir = paths::init_app_cache_dir(&context.config().identifier);
    let plugins_root = paths::init_plugins_root(&context.config().identifier);
    let logs_root = data_dir.join("logs");
    init_logging(&logs_root);
    tracing::info!("App data dir: {}", data_dir.display());

    let db_path = data_dir.join("encore.db");
    let store = encore_store::Store::open(&db_path).expect("error initializing SQLite store");
    tracing::info!("SQLite store initialized at {}", db_path.display());
    encore_audio::video_bars::set_video_bars_cache(std::sync::Arc::new(
        video_bars::StoreVideoBars(store.clone()),
    ));
    // Download jobs don't outlive the app, so neither do their pending and failed rows.
    match store.clear_pending() {
        Ok(0) => {}
        Ok(n) => tracing::info!("Cleared {n} leftover pending songs"),
        Err(e) => tracing::warn!("Could not clear leftover pending songs: {e}"),
    }

    let plugin_paths = encore_plugins::PluginPaths {
        plugins_root: plugins_root.to_path_buf(),
        data_root: data_dir.join("plugin-data"),
        cache_root: cache_dir.to_path_buf(),
        logs_root: logs_root.clone(),
    };
    let plugin_host = Arc::new(encore_plugins::PluginHost::new(
        plugin_paths.clone(),
        store.clone(),
    ));
    let source_manager = Arc::new(encore_plugins::SourceManager::new(
        (*plugin_host).clone(),
        store.clone(),
        &plugin_paths.cache_root,
    ));
    let download_manager = Arc::new(encore_plugins::DownloadManager::new(
        (*plugin_host).clone(),
        store.clone(),
        plugin_paths.cache_root.clone(),
    ));

    let models_dir = data_dir.join("models");
    let stems_cache_dir = cache_dir.join("stems");
    #[cfg_attr(not(feature = "fake-model"), allow(unused_mut))]
    // Mutated when the fake-model feature is enabled.
    let mut stems_catalog =
        encore_stems::Catalog::embedded().expect("embedded stems catalog must parse");
    #[cfg(feature = "fake-model")]
    stems_catalog.models.push(encore_stems::ModelEntry::fake());
    let model_store = Arc::new(encore_stems::ModelStore::new(models_dir, stems_catalog));
    let stems_service = Arc::new(stems::StemsService::new(
        store.clone(),
        Arc::clone(&model_store),
        stems_cache_dir,
        Arc::new(stems::SystemPowerMonitor),
    ));
    let (stems_notify_tx, mut stems_notify_rx) = tokio::sync::mpsc::unbounded_channel();
    let stems_controller = Arc::new(commands::stems::StemsController::new(
        Arc::clone(&stems_service),
        stems_notify_tx,
    ));

    let initial_settings = store.get_settings().unwrap_or_default();

    let initial_paths = commands::library::load_saved_library_paths(&store);

    let audio_engine =
        encore_audio::AudioEngine::new(Some(data_dir)).expect("error initializing AudioEngine");
    audio_engine.set_ui_sound_config(Some(encore_audio::volume_to_gain(
        initial_settings.ui_sfx_volume,
    )));
    audio_engine.set_music_gain(encore_audio::volume_to_gain(initial_settings.music_volume));
    audio_engine.set_preview_gain(encore_audio::preview_volume_to_gain(
        initial_settings.preview_volume,
    ));
    // Mics are heard only while a song or Get Ready's Preview plays.
    audio_engine.set_voice_paused(true);
    audio_engine.set_voice_gain(encore_audio::voice_volume_to_gain(
        initial_settings.voice_volume,
    ));

    let mic_registry = mics::MicRegistry::new(store.clone(), Some(Arc::clone(&audio_engine)));

    let reg_watcher = Arc::clone(&mic_registry);
    audio_engine.on_input_devices_changed(move |devs| {
        reg_watcher.update_devices(devs);
    });

    let loudness = loudness::LoudnessService::start(store.clone());
    let state = AppState {
        mic_registry: Arc::clone(&mic_registry),
        library_paths: Arc::new(Mutex::new(initial_paths.clone())),
        media_player: Arc::new(tokio::sync::Mutex::new(None)),
        audio_engine,
        store,
        sing_session: Arc::new(parking_lot::Mutex::new(None)),
        session_results: Arc::new(parking_lot::Mutex::new(std::collections::HashMap::new())),
        plugin_host: Arc::clone(&plugin_host),
        source_manager: Arc::clone(&source_manager),
        download_manager: Arc::clone(&download_manager),
        stems_service: Arc::clone(&stems_service),
        stems_controller: Arc::clone(&stems_controller),
        loudness,
        store_songs_cache: Arc::new(parking_lot::Mutex::new(std::collections::HashMap::new())),
    };
    let mut plugin_changes = plugin_host.subscribe_changes();
    let mut dl_changes = download_manager.subscribe_downloads_changed();
    let mut song_added_rx = download_manager.subscribe_song_added();

    let is_headless = window::is_headless();
    #[cfg(debug_assertions)]
    {
        let bindings_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/ipc");
        if let Err(e) = ipc::export_ts_bindings(&bindings_dir) {
            tracing::warn!("Failed to regenerate TypeScript bindings: {}", e);
        }
    }

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build());
    let mut builder = window::configure_builder(builder, is_headless);

    #[cfg(debug_assertions)]
    {
        builder = builder.plugin(tauri_plugin_wdio::init());
        builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    }

    let reg_page = Arc::clone(&mic_registry);
    let sing_page = Arc::clone(&state.sing_session);
    builder = builder.on_page_load(move |_webview, _payload| {
        tracing::info!("Page load detected, releasing all mic leases and stopping sing session");
        reg_page.release_all();
        reg_page.set_pitch_callback(None);
        *sing_page.lock() = None;
    });
    let specta_builder = ipc::create_specta_builder();
    let standard_handler = specta_builder.invoke_handler();

    #[cfg(debug_assertions)]
    let debug_specta_builder = ipc::create_debug_specta_builder();
    #[cfg(debug_assertions)]
    let debug_handler = debug_specta_builder.invoke_handler();

    let reg_setup = Arc::clone(&mic_registry);
    let engine_setup = Arc::clone(&state.audio_engine);
    let setup_paths = initial_paths;
    let stems_service_setup = Arc::clone(&stems_service);
    let stems_controller_setup = Arc::clone(&stems_controller);
    builder = builder
        .manage(state)
        .setup(move |app| {
            // Events first: the gamepad and update threads started below emit them right away.
            specta_builder.mount_events(app);

            let gamepad_service = gamepad::GamepadService::start(app.handle().clone());
            app.manage(gamepad_service);

            let install_kind = updates::detect_install_kind(&updates::InstallSignals::current());
            tracing::info!("Install kind for updates: {:?}", install_kind);
            let update_service =
                updates::UpdateService::new(install_kind, app.package_info().version.to_string());
            update_service.start_background_checks(app.handle().clone());
            app.manage(update_service);

            // Before anything reads it: the version that ran before this one, when Encore was just updated.
            let version = app.package_info().version.to_string();
            let updated_from = about::record_run(&app.state::<state::AppState>().store, &version);
            if let Some(from) = &updated_from {
                tracing::info!("Updated from {from} to {version}");
            }
            app.manage(about::AboutState { updated_from });
            reg_setup.set_app_handle(app.handle().clone());

            let handle = app.handle();
            let out_handle = handle.clone();
            engine_setup.on_output_state_changed(move |state| {
                let _ = (encore_audio::AudioOutputStateEvent { state }).emit(&out_handle);
            });

            let asset_scope = handle.asset_protocol_scope();
            for p in &setup_paths {
                let _ = asset_scope.allow_directory(p, true);
            }
            let _ = asset_scope.allow_directory(paths::plugins_root(), true);
            let _ = asset_scope.allow_directory(paths::app_cache_dir(), true);

            let bg_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                commands::library::run_background_scan(bg_handle).await;
            });

            // A plugin's process started, crashed or stopped: send the list again so Settings shows its state,
            // and emit store_sources_changed if ready sources changed.
            let changes_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                use tokio::sync::broadcast::error::RecvError;
                while let Ok(_) | Err(RecvError::Lagged(_)) = plugin_changes.recv().await {
                    let state = changes_handle.state::<state::AppState>();
                    commands::plugins::emit_plugins_changed(&changes_handle, &state);
                    commands::store::emit_store_sources_changed(&changes_handle, &state);
                }
            });

            // Rate-limited downloads_changed event (at most 10 per second)
            let dl_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(std::time::Duration::from_millis(100));
                ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                let mut last_emit = tokio::time::Instant::now() - std::time::Duration::from_secs(1);
                let mut pending_jobs: Option<Vec<encore_plugins::DownloadJob>> = None;
                let min_interval = std::time::Duration::from_millis(100);

                loop {
                    tokio::select! {
                        recv_res = dl_changes.recv() => {
                            match recv_res {
                                Ok(jobs) => {
                                    let now = tokio::time::Instant::now();
                                    if now.duration_since(last_emit) >= min_interval {
                                        last_emit = now;
                                        pending_jobs = None;
                                        commands::store::emit_downloads_changed(&dl_handle, jobs);
                                    } else {
                                        pending_jobs = Some(jobs);
                                    }
                                }
                                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                            }
                        }
                        _ = ticker.tick() => {
                            if let Some(jobs) = pending_jobs.take() {
                                last_emit = tokio::time::Instant::now();
                                commands::store::emit_downloads_changed(&dl_handle, jobs);
                            }
                        }
                    }
                }
            });

            // Rate-limited stems_changed event (at most 4 per second) and immediate stems_song_changed
            let mut stems_events_rx = stems_service_setup.subscribe();
            let stems_handle = handle.clone();
            let stems_ctrl = Arc::clone(&stems_controller_setup);
            stems_ctrl.attach_app(app.handle().clone());
            if !window::is_headless() {
                let stems_ctrl = Arc::clone(&stems_controller_setup);
                tauri::async_runtime::spawn(async move {
                    // Once the start is through
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    stems_ctrl.finish_old_test();
                });
            }
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(std::time::Duration::from_millis(250));
                ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                let mut last_emit = tokio::time::Instant::now() - std::time::Duration::from_secs(1);
                let mut pending = false;
                let min_interval = std::time::Duration::from_millis(250);

                loop {
                    tokio::select! {
                        stems_event = stems_events_rx.recv() => {
                            match stems_event {
                                Ok(stems::StemsEvent::QueueChanged(_)) => {
                                    let now = tokio::time::Instant::now();
                                    if now.duration_since(last_emit) >= min_interval {
                                        last_emit = now;
                                        pending = false;
                                        let overview = stems_ctrl.overview();
                                        let _ = overview.emit(&stems_handle);
                                    } else {
                                        pending = true;
                                    }
                                }
                                Ok(stems::StemsEvent::SongChanged { song_id, state }) => {
                                    let _ = (commands::stems::StemsSongChangedEvent { song_id, state }).emit(&stems_handle);
                                }
                                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                            }
                        }
                        notify = stems_notify_rx.recv() => {
                            match notify {
                                Some(()) => {
                                    let now = tokio::time::Instant::now();
                                    if now.duration_since(last_emit) >= min_interval {
                                        last_emit = now;
                                        pending = false;
                                        let overview = stems_ctrl.overview();
                                        let _ = overview.emit(&stems_handle);
                                    } else {
                                        pending = true;
                                    }
                                }
                                None => break,
                            }
                        }
                        _ = ticker.tick() => {
                            if pending {
                                last_emit = tokio::time::Instant::now();
                                pending = false;
                                let overview = stems_ctrl.overview();
                                let _ = overview.emit(&stems_handle);
                            }
                        }
                    }
                }
            });

            // Song added event forwarding & stems queue handoff
            let sa_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(event) = song_added_rx.recv().await {
                    let state = sa_handle.state::<state::AppState>();
                    state.stems_service.enqueue_new_song(&event.song_id);
                    state.loudness.wake();
                    let _ = (commands::store::SongAddedEvent {
                        song_id: event.song_id,
                        title: event.title,
                        job_id: event.job_id,
                        pending_id: event.pending_id,
                    })
                    .emit(&sa_handle);
                }
            });

            // Ensure enabled song sources are started on boot
            let startup_store = handle.clone();
            tauri::async_runtime::spawn(async move {
                let state = startup_store.state::<state::AppState>();
                commands::store::ensure_sources_started(&startup_store, &state).await;
            });

            window::apply_window_mode(app.handle(), initial_settings.window_mode);
            if !is_headless {
                window::show_main(app.handle());
            }
            Ok(())
        });

    let mut app = builder
        .invoke_handler(move |invoke| {
            #[cfg(debug_assertions)]
            if matches!(
                invoke.message.command(),
                "record_voice_debug_sample"
                    | "record_output_sample"
                    | "save_pitch_debug_trace"
                    | "debug_console"
                    | "debug_state"
                    | "debug_inject_pitch"
                    | "debug_pad"
                    | "debug_rewind_fake_mics"
                    | "debug_simulate_output_loss"
                    | "debug_plugin_request"
                    | "debug_live_stems_levels"
            ) {
                return debug_handler(invoke);
            }
            standard_handler(invoke)
        })
        .build(context)
        .expect("error while building tauri application");

    window::configure_app(&mut app, is_headless);
    let quit_host = Arc::clone(&plugin_host);
    let quit_stems = Arc::clone(&stems_service);
    // Quitting must feel instant: hide the windows and silence playback first, then clean up
    // (stems worker, plugin processes) and end the process without running slow destructors.
    // Cmd/Ctrl+Q reaches us as `ExitRequested` or, on some paths, straight as `Exit`.
    let cleanup_started = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let quiet_and_hide = |app_handle: &tauri::AppHandle| {
        let state = app_handle.state::<state::AppState>().inner().clone();
        // Silence the whole output first: song, preview, UI sounds and mic monitoring. Pausing
        // the song alone left everything else audible until cleanup finished, and the pause
        // waits on the player lock.
        state.audio_engine.silence();
        for window in app_handle.webview_windows().values() {
            let _ = window.hide();
        }
        std::thread::spawn(move || {
            if let Some(player) = state.media_player.blocking_lock().as_ref() {
                player.pause();
            }
        });
    };
    let cleanup: Arc<dyn Fn(&std::sync::atomic::AtomicBool) + Send + Sync> =
        Arc::new(move |started: &std::sync::atomic::AtomicBool| {
            if started.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            let t = std::time::Instant::now();
            tracing::info!("App quit: stopping stems worker and plugins");
            quit_stems.shutdown();
            let host = Arc::clone(&quit_host);
            tauri::async_runtime::block_on(async move {
                host.stop_all().await;
            });
            tracing::info!(
                elapsed_ms = t.elapsed().as_millis() as u64,
                "App quit: cleanup done"
            );
        });
    app.run(move |app_handle, event| match event {
        tauri::RunEvent::ExitRequested { api, .. } => {
            api.prevent_exit();
            if cleanup_started.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            quiet_and_hide(app_handle);
            let started = Arc::clone(&cleanup_started);
            let cleanup = Arc::clone(&cleanup);
            std::thread::spawn(move || {
                cleanup(&started);
                std::process::exit(0);
            });
        }
        tauri::RunEvent::Exit => {
            quiet_and_hide(app_handle);
            cleanup(&cleanup_started);
            // Skip the audio/engine destructors; they only delay the end of the process.
            std::process::exit(0);
        }
        _ => {}
    });
}

#[cfg(test)]
mod log_filter_tests {
    use super::default_log_filter;
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct Shared(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Shared {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn default_filter_keeps_symphonia_warnings_out_of_the_log() {
        let written = Shared(Arc::new(Mutex::new(Vec::new())));
        let writer = written.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .with_env_filter(tracing_subscriber::EnvFilter::new(default_log_filter()))
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(target: "symphonia_bundle_mp3::demuxer", "skipping junk at 3116 bytes");
            tracing::info!(target: "symphonia_core::probe", "found the format marker");
            tracing::error!(target: "symphonia_format_isomp4", "a real error");
            tracing::info!(target: "encore_audio::playback", "kept line");
        });
        let text = String::from_utf8(written.0.lock().unwrap().clone()).unwrap();
        assert!(
            !text.contains("skipping junk"),
            "symphonia warnings reached the log: {text}"
        );
        assert!(
            !text.contains("found the format marker"),
            "symphonia info reached the log: {text}"
        );
        assert!(
            text.contains("a real error"),
            "symphonia errors must still be logged: {text}"
        );
        assert!(
            text.contains("kept line"),
            "the app's own info must still be logged: {text}"
        );
    }
}
