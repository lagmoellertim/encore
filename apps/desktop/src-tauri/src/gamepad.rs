use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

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

#[derive(Default)]
struct StickState {
    left_x_pos: bool,
    left_x_neg: bool,
    left_y_pos: bool,
    left_y_neg: bool,
    right_y_pos: bool,
    right_y_neg: bool,
    lt_pressed: bool,
    rt_pressed: bool,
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
        .map(|(id, gp)| {
            let vid = get_gamepad_vendor_id(&gp);
            let name = gp.name().to_string();
            let family = detect_pad_family(vid, &name);
            PadDeviceInfo {
                id: id.to_string(),
                family,
                name,
            }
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
    let mut gilrs = match gilrs::Gilrs::new() {
        Ok(g) => g,
        Err(e) => {
            tracing::warn!("Failed to initialize gilrs gamepad service: {}", e);
            return;
        }
    };

    let is_headless = std::env::var("AURA_HEADLESS")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
        || std::env::args().any(|a| a == "--headless");

    // Emit initial connected devices
    let initial_devices = collect_connected_devices(&gilrs);
    let _ = app.emit("pad_devices", PadDevicesEvent { connected: initial_devices });

    let mut stick_states: HashMap<gilrs::GamepadId, StickState> = HashMap::new();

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
                    stick_states.remove(&pad_id);
                    devices_changed = true;
                }
                gilrs::EventType::ButtonPressed(btn, _) => {
                    if focused {
                        if let Some(button) = map_gilrs_button(btn) {
                            let _ = app.emit(
                                "pad_input",
                                PadInputEvent {
                                    button,
                                    pressed: true,
                                    value: 1.0,
                                },
                            );
                        }
                    }
                }
                gilrs::EventType::ButtonReleased(btn, _) => {
                    if focused {
                        if let Some(button) = map_gilrs_button(btn) {
                            let _ = app.emit(
                                "pad_input",
                                PadInputEvent {
                                    button,
                                    pressed: false,
                                    value: 0.0,
                                },
                            );
                        }
                    }
                }
                gilrs::EventType::ButtonChanged(btn, val, _) => {
                    if focused {
                        let state = stick_states.entry(pad_id).or_default();
                        match btn {
                            gilrs::Button::LeftTrigger2 => {
                                let pressed = val > 0.5;
                                if pressed != state.lt_pressed {
                                    state.lt_pressed = pressed;
                                    let _ = app.emit(
                                        "pad_input",
                                        PadInputEvent {
                                            button: PadButton::Lt,
                                            pressed,
                                            value: if pressed { val } else { 0.0 },
                                        },
                                    );
                                }
                            }
                            gilrs::Button::RightTrigger2 => {
                                let pressed = val > 0.5;
                                if pressed != state.rt_pressed {
                                    state.rt_pressed = pressed;
                                    let _ = app.emit(
                                        "pad_input",
                                        PadInputEvent {
                                            button: PadButton::Rt,
                                            pressed,
                                            value: if pressed { val } else { 0.0 },
                                        },
                                    );
                                }
                            }
                            _ => {}
                        }
                    }
                }
                gilrs::EventType::AxisChanged(axis, val, _) => {
                    if focused {
                        let state = stick_states.entry(pad_id).or_default();
                        match axis {
                            gilrs::Axis::LeftStickX => {
                                // val > 0.5 -> Right, val < -0.5 -> Left
                                let is_pos = val > 0.5;
                                let is_neg = val < -0.5;

                                if is_pos != state.left_x_pos {
                                    state.left_x_pos = is_pos;
                                    let _ = app.emit(
                                        "pad_input",
                                        PadInputEvent {
                                            button: PadButton::Right,
                                            pressed: is_pos,
                                            value: if is_pos { val } else { 0.0 },
                                        },
                                    );
                                }
                                if is_neg != state.left_x_neg {
                                    state.left_x_neg = is_neg;
                                    let _ = app.emit(
                                        "pad_input",
                                        PadInputEvent {
                                            button: PadButton::Left,
                                            pressed: is_neg,
                                            value: if is_neg { -val } else { 0.0 },
                                        },
                                    );
                                }
                            }
                            gilrs::Axis::LeftStickY => {
                                // In gilrs, positive is Up, negative is Down
                                let is_pos = val > 0.5;
                                let is_neg = val < -0.5;

                                if is_pos != state.left_y_pos {
                                    state.left_y_pos = is_pos;
                                    let _ = app.emit(
                                        "pad_input",
                                        PadInputEvent {
                                            button: PadButton::Up,
                                            pressed: is_pos,
                                            value: if is_pos { val } else { 0.0 },
                                        },
                                    );
                                }
                                if is_neg != state.left_y_neg {
                                    state.left_y_neg = is_neg;
                                    let _ = app.emit(
                                        "pad_input",
                                        PadInputEvent {
                                            button: PadButton::Down,
                                            pressed: is_neg,
                                            value: if is_neg { -val } else { 0.0 },
                                        },
                                    );
                                }
                            }
                            gilrs::Axis::RightStickY => {
                                // Right stick up / down (for fast scrolling)
                                let is_pos = val > 0.5;
                                let is_neg = val < -0.5;

                                if is_pos != state.right_y_pos {
                                    state.right_y_pos = is_pos;
                                    let _ = app.emit(
                                        "pad_input",
                                        PadInputEvent {
                                            button: PadButton::RStickUp,
                                            pressed: is_pos,
                                            value: if is_pos { val } else { 0.0 },
                                        },
                                    );
                                }
                                if is_neg != state.right_y_neg {
                                    state.right_y_neg = is_neg;
                                    let _ = app.emit(
                                        "pad_input",
                                        PadInputEvent {
                                            button: PadButton::RStickDown,
                                            pressed: is_neg,
                                            value: if is_neg { -val } else { 0.0 },
                                        },
                                    );
                                }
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
            let _ = app.emit("pad_devices", PadDevicesEvent { connected });
        }

        // ~250 Hz polling rate (4ms interval)
        thread::sleep(Duration::from_millis(4));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_pad_family_by_vendor_id() {
        assert_eq!(detect_pad_family(Some(0x045e), "Unknown"), PadFamily::Xbox);
        assert_eq!(detect_pad_family(Some(0x054c), "Unknown"), PadFamily::Playstation);
        assert_eq!(detect_pad_family(Some(0x057e), "Unknown"), PadFamily::Nintendo);
        assert_eq!(detect_pad_family(Some(0x28de), "Unknown"), PadFamily::Steam);
        assert_eq!(detect_pad_family(Some(0x1234), "Unknown"), PadFamily::Generic);
    }

    #[test]
    fn test_detect_pad_family_by_name_fallback() {
        assert_eq!(detect_pad_family(None, "Xbox Wireless Controller"), PadFamily::Xbox);
        assert_eq!(detect_pad_family(None, "DualSense Wireless Controller"), PadFamily::Playstation);
        assert_eq!(detect_pad_family(None, "Nintendo Switch Pro Controller"), PadFamily::Nintendo);
        assert_eq!(detect_pad_family(None, "Steam Virtual Controller"), PadFamily::Steam);
        assert_eq!(detect_pad_family(None, "Generic USB Controller"), PadFamily::Generic);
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
