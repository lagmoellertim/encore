//! Encore, the desktop app: native Rust, its screens drawn with Rune.
//! Video decoding uses Encore's own FFmpeg piped as raw NV12 straight into Rune's `NativeSurface`.

// A released Encore opens no console window next to its own
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Handlers: Rc<dyn Fn(&mut EncoreApp, …)>
#![allow(clippy::type_complexity)]

mod app;
mod backend;
mod design;
mod drive;
mod driver;
mod focus;
#[cfg(debug_assertions)]
mod gpu_times;
mod input;
mod screens;
mod shell;
#[cfg(test)]
mod tests;

pub use backend::{
    about, calibration, commands, error, gamepad, library, loudness, mics, paths, singing, state,
    stems, updates, video_bars, window,
};

use app::{init, on_key, poll, scenes, setup, view, EncoreApp};
use backend::window::{size_on, MIN_SIZE, SIZE};
use design::assets::FONTS;
use rune::{App, AppSpec, WindowOptions, WindowSpec};

/// What the desktops know Encore by: the Flatpak, the .desktop file and the Windows shortcuts have it too.
const APP_ID: &str = "de.lagmoellertim.encore";

/// libXau, which X11 programs ask for the user's key to the display, puts the name of `~/.Xauthority` together in one
/// buffer for all threads. Rune connects from two at once, for the window and for the graphics card, and now and then one
/// freed it while the other wrote: Encore ended with a broken heap at its start. With the name given there is no buffer.
#[cfg(target_os = "linux")]
fn name_the_xauthority_file() {
    if std::env::var_os("XAUTHORITY").is_none() {
        if let Some(home) = std::env::var_os("HOME") {
            std::env::set_var(
                "XAUTHORITY",
                std::path::Path::new(&home).join(".Xauthority"),
            );
        }
    }
}

fn main() {
    // Both change the environment: before there are other threads
    driver::close_other_ways_in();
    #[cfg(target_os = "linux")]
    name_the_xauthority_file();
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();

    let mut spec = AppSpec::<EncoreApp> {
        title: "Encore".into(),
        size: SIZE,
        min_size: Some(MIN_SIZE),
        init,
        view,
        scenes: scenes(),
        fonts: FONTS,
        families: ("Inter", "ui-monospace"),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
    };
    #[cfg(debug_assertions)]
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
        unsafe {
            windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr())
        };
    }
    let windows = move |displays: &[rune::Display]| {
        let mut options = WindowOptions::default();
        if let Some(display) = displays.iter().find(|d| d.primary).or(displays.first()) {
            let scale = display.scale as f32;
            let ((x, y), (w, h)) = display.work_area();
            spec.size = size_on((w as f32 / scale, h as f32 / scale));
            spec.min_size = Some((MIN_SIZE.0.min(spec.size.0), MIN_SIZE.1.min(spec.size.1)));
            // In the middle of the free room
            let rest = |room: u32, size: f32| ((room as f32 - size * scale) / 2.0) as i32;
            options.position = Some((x + rest(w, spec.size.0), y + rest(h, spec.size.1 + 32.0)));
        }
        // Encore is dark, whatever the system is: the buttons of its title bar too
        let app = App::new(spec)
            .app_id(APP_ID)
            .color_scheme(rune::ColorScheme::Dark)
            .on_window_event(app::on_window_event);
        [WindowSpec::from_app("main", app).options(options)]
    };
    match driver::start_args() {
        Some(args) => rune::run_windows_with_args(Default::default(), args, windows),
        // Rune's own options, for `just capture`
        None => rune::run_windows(windows),
    }
}
