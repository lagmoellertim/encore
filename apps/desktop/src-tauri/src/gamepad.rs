use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

/// A stick direction or trigger counts as pressed past this value...
const AXIS_PRESS_THRESHOLD: f32 = 0.5;
/// ...and released only below this one, so a value resting on the threshold can't flicker.
const AXIS_RELEASE_THRESHOLD: f32 = 0.4;
/// A press this soon after the same button's release is switch bounce: a person can't do it.
const BUTTON_BOUNCE_WINDOW: Duration = Duration::from_millis(25);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum PadButton {
    #[serde(alias = "bottom", alias = "a")]
    South,
    #[serde(alias = "right_face", alias = "b")]
    East,
    #[serde(alias = "left_face", alias = "x")]
    West,
    #[serde(alias = "top_face", alias = "y")]
    North,
    #[serde(alias = "l1")]
    Lb,
    #[serde(alias = "r1")]
    Rb,
    #[serde(alias = "l2")]
    Lt,
    #[serde(alias = "r2")]
    Rt,
    #[serde(alias = "select", alias = "share", alias = "options")]
    View,
    #[serde(alias = "start")]
    Menu,
    #[serde(alias = "dpad_up")]
    Up,
    #[serde(alias = "dpad_down")]
    Down,
    #[serde(alias = "dpad_left")]
    Left,
    #[serde(alias = "dpad_right")]
    Right,
    RStickUp,
    RStickDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PadFamily {
    Xbox,
    Playstation,
    Nintendo,
    Steam,
    Generic,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "pad_input")]
pub struct PadInputEvent {
    pub button: PadButton,
    pub pressed: bool,
    pub value: f32,
    /// Family of the pad that sent this, because glyphs follow the last pad used. `pad_devices`
    /// can't tell the frontend that: its first event fires before the webview is listening.
    pub family: PadFamily,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct PadDeviceInfo {
    pub id: String,
    pub family: PadFamily,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "pad_devices")]
pub struct PadDevicesEvent {
    pub connected: Vec<PadDeviceInfo>,
}

pub fn detect_pad_family(vendor_id: Option<u16>, name: &str) -> PadFamily {
    if let Some(vid) = vendor_id {
        match vid {
            0x045e => return PadFamily::Xbox,
            0x054c => return PadFamily::Playstation,
            0x057e => return PadFamily::Nintendo,
            0x28de => return PadFamily::Steam,
            _ => {}
        }
    }

    let lower = name.to_lowercase();
    if lower.contains("xbox") || lower.contains("x-box") || lower.contains("microsoft") {
        PadFamily::Xbox
    } else if lower.contains("playstation")
        || lower.contains("ps3")
        || lower.contains("ps4")
        || lower.contains("ps5")
        || lower.contains("dualshock")
        || lower.contains("dualsense")
        || lower.contains("sony")
    {
        PadFamily::Playstation
    } else if lower.contains("nintendo")
        || lower.contains("switch")
        || lower.contains("joy-con")
        || lower.contains("pro controller")
    {
        PadFamily::Nintendo
    } else if lower.contains("steam") || lower.contains("valve") {
        PadFamily::Steam
    } else {
        PadFamily::Generic
    }
}

pub fn get_gamepad_vendor_id(gamepad: &gilrs::Gamepad) -> Option<u16> {
    let uuid = gamepad.uuid();
    // SDL / gilrs UUID format: bytes 4-5 are the 16-bit Vendor ID in little endian
    let vid = u16::from_le_bytes([uuid[4], uuid[5]]);
    if vid != 0 {
        Some(vid)
    } else {
        None
    }
}

fn pad_family(gamepad: &gilrs::Gamepad) -> PadFamily {
    detect_pad_family(get_gamepad_vendor_id(gamepad), gamepad.name())
}

fn map_gilrs_button(button: gilrs::Button) -> Option<PadButton> {
    match button {
        gilrs::Button::South => Some(PadButton::South),
        gilrs::Button::East => Some(PadButton::East),
        gilrs::Button::West => Some(PadButton::West),
        gilrs::Button::North => Some(PadButton::North),
        gilrs::Button::LeftTrigger => Some(PadButton::Lb),
        gilrs::Button::RightTrigger => Some(PadButton::Rb),
        gilrs::Button::LeftTrigger2 => Some(PadButton::Lt),
        gilrs::Button::RightTrigger2 => Some(PadButton::Rt),
        gilrs::Button::Select => Some(PadButton::View),
        gilrs::Button::Start => Some(PadButton::Menu),
        gilrs::Button::DPadUp => Some(PadButton::Up),
        gilrs::Button::DPadDown => Some(PadButton::Down),
        gilrs::Button::DPadLeft => Some(PadButton::Left),
        gilrs::Button::DPadRight => Some(PadButton::Right),
        _ => None,
    }
}

/// Turns gilrs button events into one press and one release per physical press.
///
/// gilrs doesn't guarantee that: its macOS backend reports a press for every non-zero value
/// callback, whether or not the button is already held, and worn switches bounce.
#[derive(Default)]
struct ButtonEdges {
    held: HashSet<PadButton>,
    last_release: HashMap<PadButton, Instant>,
}

impl ButtonEdges {
    /// Records the event and returns whether it should reach the frontend.
    fn update(&mut self, button: PadButton, pressed: bool, now: Instant) -> bool {
        if pressed {
            let bounced = self
                .last_release
                .get(&button)
                .is_some_and(|released| now.duration_since(*released) < BUTTON_BOUNCE_WINDOW);
            if bounced {
                tracing::debug!(?button, "dropped pad press: bounce");
                return false;
            }
            let is_new = self.held.insert(button);
            if !is_new {
                tracing::debug!(?button, "dropped pad press: already held");
            }
            is_new
        } else {
            let was_held = self.held.remove(&button);
            if was_held {
                self.last_release.insert(button, now);
            }
            was_held
        }
    }
}

fn axis_is_pressed(was_pressed: bool, magnitude: f32) -> bool {
    let threshold = if was_pressed {
        AXIS_RELEASE_THRESHOLD
    } else {
        AXIS_PRESS_THRESHOLD
    };
    magnitude > threshold
}

#[derive(Default)]
struct PadState {
    buttons: ButtonEdges,
    left_x_pos: bool,
    left_x_neg: bool,
    left_y_pos: bool,
    left_y_neg: bool,
    right_y_pos: bool,
    right_y_neg: bool,
}

/// Emits a stick direction when it crosses its threshold. `magnitude` is how far the stick is
/// pushed in that direction, so it's negative when pushed the other way.
fn emit_stick_edge(
    app: &AppHandle,
    was_pressed: &mut bool,
    magnitude: f32,
    button: PadButton,
    family: PadFamily,
) {
    let pressed = axis_is_pressed(*was_pressed, magnitude);
    if pressed != *was_pressed {
        *was_pressed = pressed;
        let _ = (PadInputEvent {
            button,
            pressed,
            value: if pressed { magnitude } else { 0.0 },
            family,
        })
        .emit(app);
    }
}

pub struct GamepadService {
    running: Arc<AtomicBool>,
    thread_handle: Option<thread::JoinHandle<()>>,
}

impl GamepadService {
    pub fn start(app: AppHandle) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let thread_running = running.clone();

        let thread_handle = thread::Builder::new()
            .name("gamepad-service".to_string())
            .spawn(move || {
                run_gamepad_loop(app, thread_running);
            })
            .ok();

        Self {
            running,
            thread_handle,
        }
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
    }
}

fn collect_connected_devices(gilrs: &gilrs::Gilrs) -> Vec<PadDeviceInfo> {
    gilrs
        .gamepads()
        .map(|(id, gp)| PadDeviceInfo {
            id: id.to_string(),
            family: pad_family(&gp),
            name: gp.name().to_string(),
        })
        .collect()
}

fn is_window_focused(app: &AppHandle, is_headless: bool) -> bool {
    if is_headless {
        return true;
    }
    if let Some(window) = app.get_webview_window("main") {
        window.is_focused().unwrap_or(true)
    } else {
        true
    }
}

fn run_gamepad_loop(app: AppHandle, running: Arc<AtomicBool>) {
    let gilrs = gilrs::GilrsBuilder::new()
        .set_axis_to_btn(AXIS_PRESS_THRESHOLD, AXIS_RELEASE_THRESHOLD)
        .build();
    let mut gilrs = match gilrs {
        Ok(g) => g,
        Err(e) => {
            tracing::warn!("Failed to initialize gilrs gamepad service: {}", e);
            return;
        }
    };

    let is_headless = crate::window::is_headless();

    // Emit initial connected devices
    let initial_devices = collect_connected_devices(&gilrs);
    tracing::info!(devices = ?initial_devices, "gamepads at startup");
    let _ = (PadDevicesEvent {
        connected: initial_devices,
    })
    .emit(&app);

    let mut pad_states: HashMap<gilrs::GamepadId, PadState> = HashMap::new();

    while running.load(Ordering::Relaxed) {
        let mut devices_changed = false;

        while let Some(event) = gilrs.next_event() {
            let focused = is_window_focused(&app, is_headless);
            let pad_id = event.id;

            match event.event {
                gilrs::EventType::Connected => {
                    devices_changed = true;
                }
                gilrs::EventType::Disconnected => {
                    pad_states.remove(&pad_id);
                    devices_changed = true;
                }
                // ButtonChanged is ignored on purpose: gilrs follows every press and release with
                // one, and reports analog triggers as presses using the thresholds set above.
                gilrs::EventType::ButtonPressed(btn, _)
                | gilrs::EventType::ButtonReleased(btn, _) => {
                    if let Some(button) = map_gilrs_button(btn) {
                        let pressed = matches!(event.event, gilrs::EventType::ButtonPressed(..));
                        // Track while unfocused too, or a release we missed would swallow the next press.
                        let changed = pad_states.entry(pad_id).or_default().buttons.update(
                            button,
                            pressed,
                            Instant::now(),
                        );
                        if changed && focused {
                            let _ = (PadInputEvent {
                                button,
                                pressed,
                                value: if pressed { 1.0 } else { 0.0 },
                                family: pad_family(&gilrs.gamepad(pad_id)),
                            })
                            .emit(&app);
                        }
                    }
                }
                gilrs::EventType::AxisChanged(axis, val, _) => {
                    if focused {
                        let family = pad_family(&gilrs.gamepad(pad_id));
                        let state = pad_states.entry(pad_id).or_default();
                        match axis {
                            gilrs::Axis::LeftStickX => {
                                emit_stick_edge(
                                    &app,
                                    &mut state.left_x_pos,
                                    val,
                                    PadButton::Right,
                                    family,
                                );
                                emit_stick_edge(
                                    &app,
                                    &mut state.left_x_neg,
                                    -val,
                                    PadButton::Left,
                                    family,
                                );
                            }
                            gilrs::Axis::LeftStickY => {
                                // In gilrs, positive is Up, negative is Down
                                emit_stick_edge(
                                    &app,
                                    &mut state.left_y_pos,
                                    val,
                                    PadButton::Up,
                                    family,
                                );
                                emit_stick_edge(
                                    &app,
                                    &mut state.left_y_neg,
                                    -val,
                                    PadButton::Down,
                                    family,
                                );
                            }
                            gilrs::Axis::RightStickY => {
                                // Right stick up / down (for fast scrolling)
                                emit_stick_edge(
                                    &app,
                                    &mut state.right_y_pos,
                                    val,
                                    PadButton::RStickUp,
                                    family,
                                );
                                emit_stick_edge(
                                    &app,
                                    &mut state.right_y_neg,
                                    -val,
                                    PadButton::RStickDown,
                                    family,
                                );
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }

        if devices_changed {
            let connected = collect_connected_devices(&gilrs);
            tracing::info!(devices = ?connected, "gamepads changed");
            let _ = (PadDevicesEvent { connected }).emit(&app);
        }

        // ~250 Hz polling rate (4ms interval)
        thread::sleep(Duration::from_millis(4));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_repeated_press_while_held_fires_once() {
        let mut edges = ButtonEdges::default();
        let t = Instant::now();
        assert!(edges.update(PadButton::Lb, true, t));
        assert!(!edges.update(PadButton::Lb, true, t + Duration::from_millis(5)));
        assert!(!edges.update(PadButton::Lb, true, t + Duration::from_millis(200)));
        assert!(edges.update(PadButton::Lb, false, t + Duration::from_millis(300)));
        assert!(!edges.update(PadButton::Lb, false, t + Duration::from_millis(301)));
    }

    #[test]
    fn test_bounce_after_release_is_dropped_but_fast_presses_are_not() {
        let mut edges = ButtonEdges::default();
        let t = Instant::now();
        assert!(edges.update(PadButton::Lb, true, t));
        assert!(edges.update(PadButton::Lb, false, t + Duration::from_millis(60)));
        // Bounce: a press and release right after the real release
        assert!(!edges.update(PadButton::Lb, true, t + Duration::from_millis(65)));
        assert!(!edges.update(PadButton::Lb, false, t + Duration::from_millis(68)));
        // Fast but human: 15 presses a second leaves about 30 ms between them
        assert!(edges.update(PadButton::Lb, true, t + Duration::from_millis(90)));
    }

    #[test]
    fn test_buttons_are_tracked_separately() {
        let mut edges = ButtonEdges::default();
        let t = Instant::now();
        assert!(edges.update(PadButton::Lb, true, t));
        assert!(edges.update(PadButton::Lb, false, t));
        assert!(edges.update(PadButton::Rb, true, t));
    }

    #[test]
    fn test_axis_near_threshold_does_not_flicker() {
        let mut pressed = false;
        let mut edges = 0;
        for value in [0.1, 0.49, 0.51, 0.49, 0.51, 0.45, 0.41, 0.39, 0.45, 0.49] {
            let now = axis_is_pressed(pressed, value);
            if now != pressed {
                edges += 1;
            }
            pressed = now;
        }
        assert_eq!(edges, 2);
        assert!(!pressed);
    }

    #[test]
    fn test_detect_pad_family_by_vendor_id() {
        assert_eq!(detect_pad_family(Some(0x045e), "Unknown"), PadFamily::Xbox);
        assert_eq!(
            detect_pad_family(Some(0x054c), "Unknown"),
            PadFamily::Playstation
        );
        assert_eq!(
            detect_pad_family(Some(0x057e), "Unknown"),
            PadFamily::Nintendo
        );
        assert_eq!(detect_pad_family(Some(0x28de), "Unknown"), PadFamily::Steam);
        assert_eq!(
            detect_pad_family(Some(0x1234), "Unknown"),
            PadFamily::Generic
        );
    }

    #[test]
    fn test_detect_pad_family_by_name_fallback() {
        assert_eq!(
            detect_pad_family(None, "Xbox Wireless Controller"),
            PadFamily::Xbox
        );
        assert_eq!(
            detect_pad_family(None, "DualSense Wireless Controller"),
            PadFamily::Playstation
        );
        assert_eq!(
            detect_pad_family(None, "PS4 Controller"),
            PadFamily::Playstation
        );
        assert_eq!(
            detect_pad_family(None, "Nintendo Switch Pro Controller"),
            PadFamily::Nintendo
        );
        assert_eq!(
            detect_pad_family(None, "Steam Virtual Controller"),
            PadFamily::Steam
        );
        assert_eq!(
            detect_pad_family(None, "Generic USB Controller"),
            PadFamily::Generic
        );
    }

    #[test]
    fn test_pad_button_serialization_and_aliases() {
        let south: PadButton = serde_json::from_str("\"south\"").unwrap();
        assert_eq!(south, PadButton::South);
        let bottom: PadButton = serde_json::from_str("\"bottom\"").unwrap();
        assert_eq!(bottom, PadButton::South);
        let a: PadButton = serde_json::from_str("\"a\"").unwrap();
        assert_eq!(a, PadButton::South);

        let dpad_down: PadButton = serde_json::from_str("\"dpad_down\"").unwrap();
        assert_eq!(dpad_down, PadButton::Down);
        let down: PadButton = serde_json::from_str("\"down\"").unwrap();
        assert_eq!(down, PadButton::Down);

        let json = serde_json::to_string(&PadButton::South).unwrap();
        assert_eq!(json, "\"south\"");
    }
}
