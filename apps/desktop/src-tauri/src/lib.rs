pub mod commands;
pub mod error;
pub mod gamepad;
pub mod ipc;
pub mod library;
pub mod mics;
pub mod paths;
pub mod state;

pub use error::AppError;
pub use state::AppState;

use std::sync::{Arc, Mutex};
use tauri::Manager;

pub fn run() {
    #[cfg(debug_assertions)]
    let default_filter = "info,aura_karaoke=debug,aura=debug,webview=debug";
    #[cfg(not(debug_assertions))]
    let default_filter = "info";

    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_filter));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_writer(std::io::stderr)
        .try_init();

    let context = tauri::generate_context!();
    let data_dir = paths::init_app_data_dir(&context.config().identifier);
    tracing::info!("App data dir: {}", data_dir.display());

    let db_path = data_dir.join("aura.db");
    let store = karaoke_store::Store::open(&db_path)
        .expect("error initializing SQLite store");
    tracing::info!("SQLite store initialized at {}", db_path.display());

    let initial_settings = store.get_settings().unwrap_or_default();

    let initial_paths = commands::library::load_saved_library_paths(&store);

    let audio_engine = karaoke_audio::AudioEngine::new(Some(data_dir))
        .expect("error initializing AudioEngine");
    audio_engine.set_ui_sound_config(
        Some(initial_settings.ui_sfx_volume),
        Some(initial_settings.ui_sfx_muted),
    );
    audio_engine.set_music_gain(initial_settings.music_volume);

    let mic_registry = mics::MicRegistry::new(store.clone());

    let reg_watcher = Arc::clone(&mic_registry);
    audio_engine.on_input_devices_changed(move |devs| {
        reg_watcher.update_devices(devs);
    });

    let state = AppState {
        mic_registry: Arc::clone(&mic_registry),
        library_paths: Arc::new(Mutex::new(initial_paths.clone())),
        media_player: Arc::new(tokio::sync::Mutex::new(None)),
        audio_engine,
        store,
    };

    let is_headless = std::env::args().any(|a| a == "--headless")
        || std::env::var("AURA_HEADLESS").map(|v| v == "1" || v == "true").unwrap_or(false);

    #[cfg(debug_assertions)]
    {
        let bindings_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/ipc");
        if let Err(e) = ipc::export_ts_bindings(&bindings_dir) {
            tracing::warn!("Failed to regenerate TypeScript bindings: {}", e);
        }
    }

    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init());

    #[cfg(debug_assertions)]
    {
        builder = builder.plugin(tauri_plugin_wdio::init());
        builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    }

    let reg_page = Arc::clone(&mic_registry);
    builder = builder.on_page_load(move |_webview, _payload| {
        tracing::info!("Page load detected, releasing all mic leases");
        reg_page.release_all();
    });

    let specta_builder = ipc::create_specta_builder();
    let standard_handler = specta_builder.invoke_handler();

    #[cfg(debug_assertions)]
    let debug_specta_builder = ipc::create_debug_specta_builder();
    #[cfg(debug_assertions)]
    let debug_handler = debug_specta_builder.invoke_handler();

    let reg_setup = Arc::clone(&mic_registry);
    let setup_paths = initial_paths;
    builder = builder
        .manage(state)
        .setup(move |app| {
            let gamepad_service = gamepad::GamepadService::start(app.handle().clone());
            app.manage(gamepad_service);

            specta_builder.mount_events(app);
            reg_setup.set_app_handle(app.handle().clone());

            let handle = app.handle();
            let asset_scope = handle.asset_protocol_scope();
            for p in &setup_paths {
                let _ = asset_scope.allow_directory(p, true);
            }

            let bg_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                commands::library::run_background_scan(bg_handle).await;
            });

            if is_headless {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            Ok(())
        });

    builder
        .invoke_handler(move |invoke| {
            #[cfg(debug_assertions)]
            if matches!(
                invoke.message.command(),
                "record_voice_debug_sample"
                    | "save_pitch_debug_trace"
                    | "debug_console"
                    | "debug_state"
                    | "debug_inject_pitch"
                    | "debug_pad"
            ) {
                return debug_handler(invoke);
            }
            standard_handler(invoke)
        })
        .run(context)
        .expect("error while running tauri application");
}
