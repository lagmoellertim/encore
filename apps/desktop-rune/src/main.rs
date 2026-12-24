//! Encore native desktop app rendered with Rune — zero Tauri, zero webview, zero GStreamer.
//! Video decoding uses Encore's own FFmpeg piped as raw NV12 straight into Rune's `NativeSurface`.

// A released Encore opens no console window next to its own
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backend;
mod design;
mod focus;
#[cfg(all(debug_assertions, feature = "debug-tools"))]
mod gpu_times;
mod input;
mod screens;
mod shell;

pub use backend::{
    about, calibration, commands, error, gamepad, library, loudness, mics, paths, singing, state,
    stems, updates, video_bars, window,
};

use app::{init, on_key, poll, scenes, setup, view, EncoreApp};
use design::assets::FONTS;
use rune::{App, AppSpec};

/// What the desktops know Encore by: the Flatpak, the .desktop file and the Windows shortcuts have it too.
const APP_ID: &str = "de.lagmoellertim.encore";

fn main() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();

    let spec = AppSpec::<EncoreApp> {
        title: "Encore".into(),
        size: (1920.0, 1080.0),
        min_size: Some((1280.0, 720.0)),
        init,
        view,
        scenes: scenes(),
        fonts: FONTS,
        families: ("Inter", "ui-monospace"),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("Encore", (1920.0, 1080.0), init, view)
    };
    #[cfg(all(debug_assertions, feature = "debug-tools"))]
    if let Ok(names) = std::env::var("ENCORE_DEBUG_GPU_TIMES") {
        let names: Vec<String> = if names == "1" {
            scenes().iter().map(|s| s.0.to_string()).collect()
        } else {
            names.split(',').map(str::to_string).collect()
        };
        return gpu_times::run(spec, &names);
    }
    #[cfg(windows)]
    {
        let id: Vec<u16> = APP_ID.encode_utf16().chain([0]).collect();
        // SAFETY: a null-terminated string that outlives the call. Without it a pinned shortcut and the window
        // are two buttons on the taskbar.
        unsafe { windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    }
    App::new(spec).app_id(APP_ID).run();
}
