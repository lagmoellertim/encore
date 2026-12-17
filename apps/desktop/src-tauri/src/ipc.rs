use crate::commands;
use std::path::Path;

pub fn create_specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    let semantic = specta_typescript::semantic::Configuration::default().enable_lossless_floats();

    tauri_specta::Builder::<tauri::Wry>::new()
        .dangerously_cast_bigints_to_number()
        .disable_serde_phases()
        .semantic_types(semantic)
        .commands(tauri_specta::collect_commands![
            commands::mics::mics_list,
            commands::mics::mic_add,
            commands::mics::mic_remove,
            commands::mics::mic_set_input,
            commands::mics::mic_set_gain,
            commands::mics::mic_set_color,
            commands::mics::device_set_latency,
            commands::mics::device_get_latency,
            commands::mics::mic_swap,
            commands::mics::input_devices_list,
            commands::mics::input_devices_current,
            commands::mics::mics_listen,
            commands::mics::mics_release,
            commands::mics::mic_first_voice,
            commands::library::scan_library,
            commands::library::library_query,
            commands::library::library_shelves,
            commands::library::library_letters,
            commands::library::library_sections,
            commands::library::library_song_position,
            commands::library::library_random_song,
            commands::library::library_song,
            commands::library::favorite_set,
            commands::library::song_delete,
            commands::picker::picker_places,
            commands::picker::picker_list,
            commands::library::get_library_folders,
            commands::library::add_library_folder,
            commands::library::remove_library_folder,
            commands::library::load_song_file,
            commands::library::song_difficulty,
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
            commands::playback::song_has_guide_vocal,
            commands::playback::preview_set_key,
            commands::playback::preview_set_vocal_volume,
            commands::playback::preview_stop,
            commands::playback::preview_position,
            commands::playback::ui_sound,
            commands::settings::settings_get,
            commands::settings::settings_update,
            commands::singing::sing_session_start,
            commands::singing::sing_session_seek,
            commands::singing::sing_session_set_key,
            commands::singing::sing_session_finish,
            commands::singing::sing_session_stop,
            commands::singing::sing_session_restart,
            commands::singing::result_get,
            commands::get_ready::get_ready_setup,
            commands::get_ready::setup_save,
            commands::get_ready::names_list,
            commands::get_ready::names_add,
            commands::get_ready::names_remove,
            commands::get_ready::names_emojis,
            commands::get_ready::names_set_emoji,
            commands::events::event_start,
            commands::events::event_active,
            commands::events::event_list,
            commands::events::event_detail,
            commands::events::event_end,
            commands::events::event_rename,
            commands::events::event_delete,
            commands::events::event_name_singer,
            commands::get_ready::names_import,
            commands::calibration::latency_calibrate_start,
            commands::calibration::latency_calibrate_cancel,
            commands::plugins::plugins_list,
            commands::plugins::plugins_rescan,
            commands::plugins::plugins_inspect_zip,
            commands::plugins::plugins_install,
            commands::plugins::plugins_remove,
            commands::plugins::plugins_set_enabled,
            commands::plugins::plugins_options_get,
            commands::plugins::plugins_options_set,
            commands::plugins::plugins_open_folder,
            commands::store::store_sources,
            commands::store::store_shelf,
            commands::store::store_search,
            commands::store::store_preview_play,
            commands::store::downloads_start,
            commands::store::downloads_cancel,
            commands::store::downloads_retry,
            commands::store::downloads_remove,
            commands::store::downloads_clear_finished,
            commands::store::downloads_list,
            commands::stems::stems_overview,
            commands::stems::stems_download_model,
            commands::stems::stems_cancel_model,
            commands::stems::stems_remove_model,
            commands::stems::stems_use_model,
            commands::stems::stems_test_speed,
            commands::stems::stems_choose_model,
            commands::stems::stems_split_song,
            commands::stems::stems_song_state,
            commands::stems::stems_resplit,
            commands::stems::stems_remove_generated,
            commands::updates::updates_status,
            commands::updates::updates_check,
            commands::updates::updates_install,
            commands::updates::updates_restart,
            commands::updates::updates_open_release_page,
            commands::about::about_info,
            commands::about::about_licences,
            commands::about::about_credits,
        ])
        .events(tauri_specta::collect_events![
            crate::mics::MicPitchEvent,
            crate::mics::MicLevelsEvent,
            crate::mics::MicsChangedEvent,
            crate::mics::InputDevicesChangedEvent,
            crate::calibration::LatencyCalibrationClickPlayedEvent,
            crate::calibration::LatencyCalibrationClickEvent,
            crate::calibration::LatencyCalibrationResultEvent,
            crate::singing::SingFrameEvent,
            crate::singing::SingScoreEvent,
            crate::singing::SingLineEndEvent,
            encore_audio::PlaybackState,
            encore_audio::AudioOutputStateEvent,
            encore_store::Settings,
            commands::library::LibraryScanProgressEvent,
            crate::gamepad::PadInputEvent,
            crate::gamepad::PadDevicesEvent,
            commands::plugins::PluginsChangedEvent,
            commands::store::StoreSourcesChangedEvent,
            commands::store::StoreCoversEvent,
            commands::store::DownloadsChangedEvent,
            commands::store::SongAddedEvent,
            commands::stems::StemsOverview,
            commands::stems::StemsSongChangedEvent,
            crate::updates::UpdateStatus,
        ])
}

#[cfg(debug_assertions)]
pub fn create_debug_specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    let semantic = specta_typescript::semantic::Configuration::default().enable_lossless_floats();

    tauri_specta::Builder::<tauri::Wry>::new()
        .dangerously_cast_bigints_to_number()
        .disable_serde_phases()
        .semantic_types(semantic)
        .commands(tauri_specta::collect_commands![
            commands::debug::record_voice_debug_sample,
            commands::debug::record_output_sample,
            commands::debug::save_pitch_debug_trace,
            commands::debug::debug_console,
            commands::debug::debug_state,
            commands::debug::debug_inject_pitch,
            commands::debug::debug_pad,
            commands::debug::debug_rewind_fake_mics,
            commands::debug::debug_simulate_output_loss,
            commands::debug::debug_plugin_request,
            commands::debug::debug_live_stems_levels,
        ])
}

pub fn export_ts_bindings(output_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let _ = std::fs::create_dir_all(output_dir);
    let builder = create_specta_builder();
    builder.export(
        specta_typescript::Typescript::default(),
        output_dir.join("bindings.ts"),
    )?;

    #[cfg(debug_assertions)]
    {
        let debug_builder = create_debug_specta_builder();
        let debug_path = output_dir.join("debug_bindings.ts");
        debug_builder.export(specta_typescript::Typescript::default(), &debug_path)?;

        // Rename export const commands -> export const debugCommands for clarity
        if let Ok(content) = std::fs::read_to_string(&debug_path) {
            let replaced = content.replace(
                "export const commands = {",
                "export const debugCommands = {",
            );
            let _ = std::fs::write(&debug_path, replaced);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_bindings() {
        let temp_dir = std::env::temp_dir().join(format!("encore_bindings_{}", std::process::id()));
        export_ts_bindings(&temp_dir).unwrap();
        let content = std::fs::read_to_string(temp_dir.join("bindings.ts")).unwrap();
        assert!(content.contains("scanLibrary"));
        assert!(content.contains("startMediaPlayback"));
        assert!(content.contains("micPitch"));

        #[cfg(debug_assertions)]
        {
            let debug_content =
                std::fs::read_to_string(temp_dir.join("debug_bindings.ts")).unwrap();
            assert!(debug_content.contains("debugCommands"));
            assert!(debug_content.contains("debugState"));
        }

        let _ = std::fs::remove_dir_all(temp_dir);
    }
}
