//! Main window visibility. The window starts hidden (`tauri.conf.json`) and is shown only on a
//! normal launch. Headless runs (`AURA_HEADLESS=1` or `--headless`, used by the dev harness and
//! e2e) never show it and never activate the app, so tests don't take focus from the developer.

use tauri::{App, AppHandle, Builder, Manager, Wry};

pub fn is_headless() -> bool {
    std::env::args().any(|a| a == "--headless")
        || std::env::var("AURA_HEADLESS").map(|v| v == "1" || v == "true").unwrap_or(false)
}

/// macOS activates the app at launch unless told not to. Windows and Linux don't activate an app
/// whose window is never shown, so they need nothing here.
#[allow(unused_variables)]
pub fn configure_builder(builder: Builder<Wry>, headless: bool) -> Builder<Wry> {
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(!headless);
    builder
}

/// Headless on macOS: no Dock icon and no menu bar takeover.
#[allow(unused_variables)]
pub fn configure_app(app: &mut App<Wry>, headless: bool) {
    #[cfg(target_os = "macos")]
    if headless {
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn apply_window_mode(app: &AppHandle, mode: karaoke_store::WindowMode) {
    if let Some(window) = app.get_webview_window("main") {
        let fullscreen = match mode {
            karaoke_store::WindowMode::Fullscreen => true,
            karaoke_store::WindowMode::Windowed => false,
        };
        let _ = window.set_fullscreen(fullscreen);
    }
}
