use encore_store::{Settings, SettingsPatch, WindowMode};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::backend::events::AppHandle;

pub fn is_headless() -> bool {
    std::env::var("ENCORE_HEADLESS")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
}

/// Whether the keyboard belongs to Encore's window, and since when. Nothing until the system has told.
#[derive(Debug, Default)]
struct Focus(Option<(bool, Instant)>);

impl Focus {
    fn is_here(&self) -> bool {
        self.0.is_none_or(|(here, _)| here)
    }

    fn stayed(&self, long: Duration, now: Instant) -> bool {
        self.0
            .is_some_and(|(here, since)| here && now.duration_since(since) >= long)
    }
}

static FOCUS: Mutex<Focus> = Mutex::new(Focus(None));

/// The window got the focus or lost it.
pub fn set_focused(here: bool) {
    tracing::debug!(here, "window focus changed");
    *FOCUS.lock().unwrap() = Focus(Some((here, Instant::now())));
}

/// Whether the player means Encore, not another program.
pub fn is_focused() -> bool {
    FOCUS.lock().unwrap().is_here()
}

/// Waits until the window has the focus for good: while windows open and close, a Mac hands it back and forth, and a
/// click in between is lost.
pub fn wait_for_focus() -> Result<(), String> {
    const FOR_GOOD: Duration = Duration::from_millis(500);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if FOCUS.lock().unwrap().stayed(FOR_GOOD, Instant::now()) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("the window doesn't keep the focus".into())
}

pub fn apply_window_mode(_app: &AppHandle, mode: WindowMode) {
    // The window belongs to the UI: `Placed::poll` puts it in the mode of the settings
    tracing::debug!(?mode, "window mode changed");
}

/// How the window lies on the display, as the settings offer it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Placing {
    #[default]
    Windowed,
    /// The system's full screen: on a Mac a space of its own, below the notch.
    Fullscreen,
    /// A window without borders over the whole display, behind the notch too. Elsewhere full screen is that already.
    Borderless,
}

impl Placing {
    pub const ALL: &[Placing] = if cfg!(target_os = "macos") {
        &[Placing::Windowed, Placing::Fullscreen, Placing::Borderless]
    } else {
        &[Placing::Windowed, Placing::Fullscreen]
    };

    pub fn of(s: &Settings) -> Self {
        match s.window_mode {
            WindowMode::Windowed => Placing::Windowed,
            WindowMode::Fullscreen if s.window_borderless && cfg!(target_os = "macos") => {
                Placing::Borderless
            }
            WindowMode::Fullscreen => Placing::Fullscreen,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    pub fn label(self) -> &'static str {
        match self {
            Placing::Windowed => "Windowed",
            Placing::Fullscreen => "Fullscreen",
            Placing::Borderless => "Borderless",
        }
    }

    pub fn patch(self) -> SettingsPatch {
        SettingsPatch {
            window_mode: Some(if self == Placing::Windowed {
                WindowMode::Windowed
            } else {
                WindowMode::Fullscreen
            }),
            window_borderless: Some(self == Placing::Borderless),
            ..Default::default()
        }
    }
}

/// The window's size without a display to look at, and the smallest it can be made.
pub const SIZE: (f32, f32) = (1920.0, 1080.0);
pub const MIN_SIZE: (f32, f32) = (1280.0, 720.0);

/// The size the window opens with on a display with this much free room (both in points): [`SIZE`], or as much of it
/// in the same shape as fits with its title bar and a little air around.
pub fn size_on(room: (f32, f32)) -> (f32, f32) {
    const TITLE_BAR: f32 = 40.0;
    const AIR: f32 = 0.95;
    let k = (room.0 * AIR / SIZE.0)
        .min((room.1 * AIR - TITLE_BAR) / SIZE.1)
        .clamp(0.25, 1.0);
    ((SIZE.0 * k).floor(), (SIZE.1 * k).floor())
}

/// How the window was last placed, and until when it is still on its way out of the system's full screen.
#[derive(Debug, Default)]
pub struct Placed {
    now: Placing,
    leaving_until: Option<f64>,
    #[cfg(windows)]
    dressed: bool,
}

/// The system takes about this long to bring a window back from its full-screen space; its frame can't be changed then.
const LEAVE_S: f64 = 1.2;

impl Placed {
    /// Puts the window as the settings say, in as many steps as it takes. Whether it has to go on.
    pub fn poll(&mut self, want: Placing, t: f64, tx: &mut rune::Tx) -> bool {
        if is_headless() {
            return false;
        }
        #[cfg(windows)]
        if !self.dressed {
            self.dressed = dress();
            // An idle window is not polled again by itself
            if !self.dressed {
                return true;
            }
        }
        if let Some(until) = self.leaving_until {
            if t < until {
                return true;
            }
            self.leaving_until = None;
        }
        if want == self.now {
            return false;
        }
        match self.now {
            Placing::Fullscreen => {
                tx.set_full_screen(false);
                self.now = Placing::Windowed;
                self.leaving_until = Some(t + LEAVE_S);
            }
            Placing::Borderless => {
                borderless(false);
                self.now = Placing::Windowed;
            }
            Placing::Windowed => {
                match want {
                    // The window may not be up yet: the next poll tries again
                    Placing::Borderless if !borderless(true) => return true,
                    Placing::Borderless => {}
                    _ => tx.set_full_screen(true),
                }
                self.now = want;
            }
        }
        true
    }
}

/// Gives the window the program's own icon (title bar, Alt+Tab) and a title bar in the stage's colour, which runs into
/// the app below it. Windows 10 can't colour it: there it is only dark. False while there is no window.
#[cfg(windows)]
fn dress() -> bool {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
    };
    use windows_sys::Win32::System::{
        LibraryLoader::GetModuleHandleW, Threading::GetCurrentProcessId,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the bool below, alive for the whole call; resource 1 is the icon of build.rs.
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(window, &mut owner);
            // Rune's helper window counts as visible too, but has no title bar
            let titled = GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
            if owner == GetCurrentProcessId() && IsWindowVisible(window) != 0 && titled {
                let program = GetModuleHandleW(std::ptr::null());
                for (kind, width, height) in [
                    (ICON_SMALL, SM_CXSMICON, SM_CYSMICON),
                    (ICON_BIG, SM_CXICON, SM_CYICON),
                ] {
                    let icon = LoadImageW(
                        program,
                        1 as _,
                        IMAGE_ICON,
                        GetSystemMetrics(width),
                        GetSystemMetrics(height),
                        LR_SHARED,
                    );
                    if icon == 0 {
                        tracing::warn!(
                            "encore.exe's icon can't be read: {}",
                            std::io::Error::last_os_error()
                        );
                    }
                    SendMessageW(window, WM_SETICON, kind as usize, icon as isize);
                }
                // 0x00BBGGRR: the stage (#14110f) and ivory (#f4efe6) of design/tokens.rs
                for (what, color) in [
                    (DWMWA_CAPTION_COLOR, 0x000f_1114u32),
                    (DWMWA_BORDER_COLOR, 0x000f_1114),
                    (DWMWA_TEXT_COLOR, 0x00e6_eff4),
                ] {
                    DwmSetWindowAttribute(window, what as _, (&raw const color).cast(), 4);
                }
                *(found as *mut bool) = true;
            }
        }
        1
    }
    let mut found = false;
    // All windows there are: Rune's belongs to another thread of this program.
    // SAFETY: `each` is only called during this call, while `found` lives.
    unsafe { EnumWindows(Some(each), &mut found as *mut bool as isize) };
    found
}

#[cfg(not(target_os = "macos"))]
fn borderless(_on: bool) -> bool {
    true
}

/// Takes the window's frame and title bar away and lays it over its whole display, with the menu bar and the Dock out of
/// the way while Encore is in front; or gives it all back. False without a window on a display.
#[cfg(target_os = "macos")]
fn borderless(on: bool) -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationPresentationOptions as Show, NSWindowStyleMask,
    };
    use objc2_foundation::NSRect;
    thread_local! {
        static BEFORE: std::cell::Cell<Option<(NSRect, NSWindowStyleMask)>> = const { std::cell::Cell::new(None) };
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(window) = app
        .windows()
        .iter()
        .find(|w| w.isVisible() && w.canBecomeMainWindow())
    else {
        return false;
    };
    // A new style takes the keyboard from the view
    let keys = window.firstResponder();
    if on {
        let Some(screen) = window.screen() else {
            return false;
        };
        BEFORE.set(Some((window.frame(), window.styleMask())));
        app.setPresentationOptions(Show::AutoHideDock | Show::AutoHideMenuBar);
        window.setStyleMask(NSWindowStyleMask::Borderless);
        window.setFrame_display(screen.frame(), true);
        window.setMovable(false);
        // The system draws a light line around a window with a shadow
        window.setHasShadow(false);
    } else if let Some((frame, style)) = BEFORE.take() {
        app.setPresentationOptions(Show::Default);
        window.setStyleMask(style);
        window.setFrame_display(frame, true);
        window.setMovable(true);
        window.setHasShadow(true);
    }
    window.makeFirstResponder(keys.as_deref());
    true
}

/// Hides the mouse cursor while a keyboard or pad is in use, and on Sing after a while without moving.
#[derive(Default)]
pub struct CursorHide {
    /// When the mouse last did something, as the cursor was put away.
    #[cfg(target_os = "macos")]
    put_away_for: Option<f64>,
}

impl CursorHide {
    /// `mouse_at`: when the mouse last did something.
    #[cfg(target_os = "macos")]
    pub fn poll(&mut self, hide: bool, mouse_at: f64, _tx: &mut rune::Tx) {
        if !hide {
            // The wheel and a click bring it back without a move
            if self.put_away_for.take().is_some() {
                objc2_app_kit::NSCursor::setHiddenUntilMouseMoves(false);
            }
        } else if self.put_away_for != Some(mouse_at) && hide_still_cursor() {
            self.put_away_for = Some(mouse_at);
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn poll(&mut self, hide: bool, _mouse_at: f64, tx: &mut rune::Tx) {
        tx.set_cursor(hide.then_some(rune::Cursor::Hidden));
    }
}

/// Puts the mouse cursor away until the mouse moves. The system itself brings it back then, whichever app is in front:
/// a cursor hidden by the window stayed hidden over it after a switch to another app. False when it couldn't yet.
#[cfg(target_os = "macos")]
fn hide_still_cursor() -> bool {
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        return false;
    };
    let active = objc2_app_kit::NSApplication::sharedApplication(mtm).isActive();
    if active {
        objc2_app_kit::NSCursor::setHiddenUntilMouseMoves(true);
    }
    active
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_in_the_background_is_not_meant() {
        let (long, start) = (Duration::from_millis(500), Instant::now());
        let untold = Focus::default();
        assert!(untold.is_here(), "not every system tells");
        assert!(!untold.stayed(long, start + long));

        let here = Focus(Some((true, start)));
        assert!(here.is_here());
        assert!(!here.stayed(long, start + long / 2), "it can go again");
        assert!(here.stayed(long, start + long));

        let gone = Focus(Some((false, start)));
        assert!(!gone.is_here());
        assert!(!gone.stayed(long, start + long));
    }

    #[test]
    fn the_window_opens_no_larger_than_its_display() {
        assert_eq!(size_on((2560.0, 1400.0)), SIZE);
        for room in [
            (1920.0, 1040.0),
            (1512.0, 910.0),
            (1280.0, 680.0),
            (1024.0, 728.0),
        ] {
            let (w, h) = size_on(room);
            assert!(w < room.0 && h + 40.0 < room.1, "{room:?}: {w} x {h}");
            assert!((w / h - 16.0 / 9.0).abs() < 0.01);
        }
    }

    #[test]
    fn every_placing_comes_back_from_the_settings() {
        for p in Placing::ALL {
            let mut s = Settings::default();
            s.apply_patch(p.patch());
            assert_eq!(Placing::of(&s), *p);
            assert_eq!(Placing::ALL[p.index()], *p);
        }
    }

    #[test]
    fn older_versions_can_read_a_borderless_setting() {
        let mut s = Settings::default();
        s.apply_patch(Placing::Borderless.patch());
        let v = serde_json::to_value(&s).unwrap();
        assert!(["windowed", "fullscreen"].contains(&v["window_mode"].as_str().unwrap()));
    }
}
