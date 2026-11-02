pub mod commands;
pub mod error;
pub mod library;
pub mod paths;
pub mod state;

pub use error::AppError;
pub use state::AppState;

use std::collections::HashMap;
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

    let initial_paths = commands::library::load_saved_library_paths();

    let audio_engine = karaoke_audio::AudioEngine::new(Some(data_dir))
        .expect("error initializing AudioEngine");

    let state = AppState {
        active_mics: Arc::new(Mutex::new(HashMap::new())),
        library_paths: Arc::new(Mutex::new(initial_paths)),
        media_player: Arc::new(tokio::sync::Mutex::new(None)),
        audio_engine,
    };

    let is_headless = std::env::args().any(|a| a == "--headless")
        || std::env::var("AURA_HEADLESS").map(|v| v == "1" || v == "true").unwrap_or(false);

    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init());

    #[cfg(debug_assertions)]
    {
        builder = builder.plugin(tauri_plugin_wdio::init());
        builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    }

    builder = builder.setup(move |app| {
        if is_headless {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
        }
        Ok(())
    });

    builder
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::mics::get_audio_devices,
            commands::mics::start_mic_stream,
            commands::mics::stop_mic_stream,
            commands::mics::start_microphone,
            commands::mics::stop_microphone,
            commands::mics::start_player_mic,
            commands::mics::stop_player_mic,
            commands::mics::stop_all_mics,
            commands::library::scan_library,
            commands::library::open_folder_dialog,
            commands::library::get_library_folders,
            commands::library::add_library_folder,
            commands::library::remove_library_folder,
            commands::library::get_media_base64,
            commands::library::load_song_file,
            commands::library::parse_ultrastar_raw,
            commands::playback::start_media_playback,
            commands::playback::pause_media_playback,
            commands::playback::resume_media_playback,
            commands::playback::seek_media_playback,
            commands::playback::stop_media_playback,
            commands::playback::get_runtime_flags,
            commands::playback::set_media_master_volume,
            commands::playback::set_media_vocal_volume,
            commands::playback::get_media_playback_state,
            commands::playback::preview_play,
            commands::playback::preview_stop,
            commands::playback::ui_sound,
            commands::playback::ui_sound_config,
            #[cfg(debug_assertions)]
            commands::debug::record_voice_debug_sample,
            #[cfg(debug_assertions)]
            commands::debug::save_pitch_debug_trace,
            #[cfg(debug_assertions)]
            commands::debug::debug_console,
            #[cfg(debug_assertions)]
            commands::debug::debug_state,
            #[cfg(debug_assertions)]
            commands::debug::debug_inject_pitch,
        ])
        .run(context)
        .expect("error while running tauri application");
}
