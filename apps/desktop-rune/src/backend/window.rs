use encore_store::{Settings, SettingsPatch, WindowMode};

use crate::backend::events::AppHandle;

pub fn is_headless() -> bool {
    std::env::var("ENCORE_HEADLESS")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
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
            WindowMode::Fullscreen if s.window_borderless && cfg!(target_os = "macos") => Placing::Borderless,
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
            window_mode: Some(if self == Placing::Windowed { WindowMode::Windowed } else { WindowMode::Fullscreen }),
            window_borderless: Some(self == Placing::Borderless),
            ..Default::default()
        }
    }
}

/// How the window was last placed, and until when it is still on its way out of the system's full screen.
#[derive(Debug, Default)]
pub struct Placed {
    now: Placing,
    leaving_until: Option<f64>,
    #[cfg(windows)]
    has_icon: bool,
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
        if !self.has_icon {
            self.has_icon = set_icon();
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

/// Gives the window the program's own icon for its title bar and Alt+Tab. False while there is no window.
#[cfg(windows)]
fn set_icon() -> bool {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the bool below, alive for the whole call; resource 1 is the icon of build.rs.
        unsafe {
            if IsWindowVisible(window) != 0 {
                let program = GetModuleHandleW(std::ptr::null());
                for (kind, width, height) in [(ICON_SMALL, SM_CXSMICON, SM_CYSMICON), (ICON_BIG, SM_CXICON, SM_CYICON)] {
                    let icon = LoadImageW(program, 1 as _, IMAGE_ICON, GetSystemMetrics(width), GetSystemMetrics(height), LR_SHARED);
                    SendMessageW(window, WM_SETICON, kind as usize, icon as isize);
                }
                *(found as *mut bool) = true;
            }
        }
        1
    }
    let mut found = false;
    // SAFETY: called on the thread of the window, and only for as long as `found` lives.
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(each), &mut found as *mut bool as isize) };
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
    use objc2_app_kit::{NSApplication, NSApplicationPresentationOptions as Show, NSWindowStyleMask};
    use objc2_foundation::NSRect;
    thread_local! {
        static BEFORE: std::cell::Cell<Option<(NSRect, NSWindowStyleMask)>> = const { std::cell::Cell::new(None) };
    }
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let app = NSApplication::sharedApplication(mtm);
    let Some(window) = app.windows().iter().find(|w| w.isVisible() && w.canBecomeMainWindow()) else {
        return false;
    };
    // A new style takes the keyboard from the view
    let keys = window.firstResponder();
    if on {
        let Some(screen) = window.screen() else { return false };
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

#[cfg(test)]
mod tests {
    use super::*;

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
