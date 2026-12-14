use sdl3_sys as sdl;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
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

/// SDL reports the controller type itself, including the pad behind a Steam Input virtual
/// controller. Vendor ID and name are only the fallback for pads it calls standard or unknown.
fn family_from_sdl_type(
    pad_type: sdl::gamepad::SDL_GamepadType,
    vendor_id: Option<u16>,
    name: &str,
) -> PadFamily {
    use sdl::gamepad::SDL_GamepadType as T;
    match pad_type {
        T::XBOX360 | T::XBOXONE => PadFamily::Xbox,
        T::PS3 | T::PS4 | T::PS5 => PadFamily::Playstation,
        T::NINTENDO_SWITCH_PRO
        | T::NINTENDO_SWITCH_JOYCON_LEFT
        | T::NINTENDO_SWITCH_JOYCON_RIGHT
        | T::NINTENDO_SWITCH_JOYCON_PAIR
        | T::GAMECUBE => PadFamily::Nintendo,
        T::STEAM => PadFamily::Steam,
        _ => detect_pad_family(vendor_id, name),
    }
}

fn map_sdl_button(button: u8) -> Option<PadButton> {
    use sdl::gamepad::SDL_GamepadButton as B;
    match B(button as std::ffi::c_int) {
        B::SOUTH => Some(PadButton::South),
        B::EAST => Some(PadButton::East),
        B::WEST => Some(PadButton::West),
        B::NORTH => Some(PadButton::North),
        B::LEFT_SHOULDER => Some(PadButton::Lb),
        B::RIGHT_SHOULDER => Some(PadButton::Rb),
        B::BACK => Some(PadButton::View),
        B::START => Some(PadButton::Menu),
        B::DPAD_UP => Some(PadButton::Up),
        B::DPAD_DOWN => Some(PadButton::Down),
        B::DPAD_LEFT => Some(PadButton::Left),
        B::DPAD_RIGHT => Some(PadButton::Right),
        _ => None,
    }
}

/// Turns button events into one press and one release per physical press.
///
/// SDL already reports state changes only; this stays because worn switches bounce.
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

/// SDL axes are -32768..=32767 (triggers 0..=32767); the edge logic works in -1.0..=1.0.
fn normalize_axis(value: i16) -> f32 {
    (value as f32 / 32767.0).clamp(-1.0, 1.0)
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
    left_trigger: bool,
    right_trigger: bool,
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

/// An open SDL gamepad. Every SDL call happens on the gamepad thread.
struct OpenPad {
    handle: *mut sdl::gamepad::SDL_Gamepad,
    name: String,
    family: PadFamily,
    pad_type: sdl::gamepad::SDL_GamepadType,
    /// Steam Input's virtual pad. Under Steam the real pad is read too, for its touchpads and
    /// gyro; the virtual one then only counts while no real pad of its type is open.
    steam_virtual: bool,
    state: PadState,
}

/// Whether a pad's input is used: a Steam virtual pad is shadowed by a real pad of its type.
fn pad_is_active(
    pads: &HashMap<sdl::joystick::SDL_JoystickID, OpenPad>,
    id: sdl::joystick::SDL_JoystickID,
) -> bool {
    let Some(pad) = pads.get(&id) else {
        return false;
    };
    !pad.steam_virtual
        || !pads
            .values()
            .any(|other| !other.steam_virtual && other.pad_type == pad.pad_type)
}

fn sdl_error() -> String {
    // SAFETY: SDL_GetError returns a valid, NUL-terminated string owned by SDL.
    unsafe { CStr::from_ptr(sdl::error::SDL_GetError()) }
        .to_string_lossy()
        .into_owned()
}

fn open_pad(id: sdl::joystick::SDL_JoystickID) -> Option<OpenPad> {
    use sdl::gamepad::*;
    // SAFETY: called on the thread that initialised SDL; the handle is checked before use.
    unsafe {
        let handle = SDL_OpenGamepad(id);
        if handle.is_null() {
            tracing::warn!(id = id.0, error = %sdl_error(), "couldn't open gamepad");
            return None;
        }
        let name_ptr = SDL_GetGamepadName(handle);
        let name = if name_ptr.is_null() {
            String::from("Gamepad")
        } else {
            CStr::from_ptr(name_ptr).to_string_lossy().into_owned()
        };
        let vendor = SDL_GetGamepadVendor(handle);
        let product = SDL_GetGamepadProduct(handle);
        let pad_type = SDL_GetGamepadType(handle);
        let real_type = SDL_GetRealGamepadType(handle);
        let family = family_from_sdl_type(pad_type, (vendor != 0).then_some(vendor), &name);

        // What SDL can reach on this pad, for support logs. Encore uses none of it yet.
        let steam_handle = SDL_GetGamepadSteamHandle(handle);
        let props = SDL_GetGamepadProperties(handle);
        let cap = |key| sdl::properties::SDL_GetBooleanProperty(props, key, false);
        tracing::info!(
            id = id.0,
            %name,
            vendor = format_args!("{vendor:04x}"),
            product = format_args!("{product:04x}"),
            pad_type = pad_type.0,
            real_type = real_type.0,
            ?family,
            touchpads = SDL_GetNumGamepadTouchpads(handle),
            gyro = SDL_GamepadHasSensor(handle, sdl::sensor::SDL_SENSOR_GYRO),
            accel = SDL_GamepadHasSensor(handle, sdl::sensor::SDL_SENSOR_ACCEL),
            rumble = cap(SDL_PROP_GAMEPAD_CAP_RUMBLE_BOOLEAN),
            trigger_rumble = cap(SDL_PROP_GAMEPAD_CAP_TRIGGER_RUMBLE_BOOLEAN),
            rgb_led = cap(SDL_PROP_GAMEPAD_CAP_RGB_LED_BOOLEAN),
            steam_handle,
            "gamepad opened"
        );

        Some(OpenPad {
            handle,
            name,
            family,
            pad_type,
            steam_virtual: steam_handle != 0,
            state: PadState::default(),
        })
    }
}

fn collect_connected_devices(
    pads: &HashMap<sdl::joystick::SDL_JoystickID, OpenPad>,
) -> Vec<PadDeviceInfo> {
    let mut devices: Vec<_> = pads
        .iter()
        .filter(|(id, _)| pad_is_active(pads, **id))
        .map(|(id, pad)| PadDeviceInfo {
            id: id.0.to_string(),
            family: pad.family,
            name: pad.name.clone(),
        })
        .collect();
    devices.sort_by(|a, b| a.id.cmp(&b.id));
    devices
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

fn set_hint(name: *const std::ffi::c_char, value: &CStr) {
    // SAFETY: both are valid NUL-terminated strings; SDL copies the value.
    unsafe {
        sdl::hints::SDL_SetHint(name, value.as_ptr());
    }
}

fn init_sdl() -> bool {
    use sdl::hints::*;
    // Encore gates on its own window focus; SDL has no window and must not do it too.
    set_hint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1");
    // Read the Steam Controller directly. Off by default in SDL because it fights Steam for it.
    set_hint(SDL_HINT_JOYSTICK_HIDAPI_STEAM, c"1");
    // Steam lists every pad it handles here so games only see its virtual pads. Encore reads
    // the real ones too (touchpads, gyro), and drops a virtual pad while its real one is open.
    // OVERRIDE, because Steam passes the list as an environment variable, which beats hints.
    for hint in [
        SDL_HINT_GAMECONTROLLER_IGNORE_DEVICES,
        SDL_HINT_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT,
    ] {
        // SAFETY: valid NUL-terminated strings; SDL copies the value.
        unsafe { SDL_SetHintWithPriority(hint, c"".as_ptr(), SDL_HINT_OVERRIDE) };
    }
    // SAFETY: SDL is initialised once, here, on the thread that makes every later SDL call.
    let ok = unsafe { sdl::init::SDL_Init(sdl::init::SDL_INIT_GAMEPAD) };
    if !ok {
        tracing::warn!(error = %sdl_error(), "failed to initialise SDL gamepads");
    }
    ok
}

fn run_gamepad_loop(app: AppHandle, running: Arc<AtomicBool>) {
    use sdl::events::*;

    if !init_sdl() {
        return;
    }

    let is_headless = crate::window::is_headless();
    let mut pads: HashMap<sdl::joystick::SDL_JoystickID, OpenPad> = HashMap::new();
    let mut first_pass = true;

    while running.load(Ordering::Relaxed) {
        let mut devices_changed = first_pass;
        let mut event = std::mem::MaybeUninit::<SDL_Event>::uninit();

        // SAFETY: SDL_PollEvent fills the event when it returns true; the union field read
        // matches the event type checked first.
        while unsafe { SDL_PollEvent(event.as_mut_ptr()) } {
            let event = unsafe { event.assume_init_ref() };
            let kind = SDL_EventType(unsafe { event.r#type });
            let focused = is_window_focused(&app, is_headless);

            match kind {
                SDL_EventType::GAMEPAD_ADDED => {
                    let id = unsafe { event.gdevice.which };
                    if let std::collections::hash_map::Entry::Vacant(slot) = pads.entry(id) {
                        if let Some(pad) = open_pad(id) {
                            slot.insert(pad);
                            devices_changed = true;
                        }
                    }
                }
                SDL_EventType::GAMEPAD_REMOVED => {
                    let id = unsafe { event.gdevice.which };
                    if let Some(pad) = pads.remove(&id) {
                        // SAFETY: the handle was opened by SDL_OpenGamepad and is closed once.
                        unsafe { sdl::gamepad::SDL_CloseGamepad(pad.handle) };
                        devices_changed = true;
                    }
                }
                SDL_EventType::GAMEPAD_BUTTON_DOWN | SDL_EventType::GAMEPAD_BUTTON_UP => {
                    let b = unsafe { event.gbutton };
                    let active = pad_is_active(&pads, b.which);
                    let Some(pad) = pads.get_mut(&b.which) else {
                        continue;
                    };
                    if let Some(button) = map_sdl_button(b.button) {
                        // Track while unfocused too, or a release we missed would swallow the next press.
                        let changed = pad.state.buttons.update(button, b.down, Instant::now());
                        if changed && focused && active {
                            let _ = (PadInputEvent {
                                button,
                                pressed: b.down,
                                value: if b.down { 1.0 } else { 0.0 },
                                family: pad.family,
                            })
                            .emit(&app);
                        }
                    }
                }
                SDL_EventType::GAMEPAD_AXIS_MOTION if focused => {
                    let a = unsafe { event.gaxis };
                    if !pad_is_active(&pads, a.which) {
                        continue;
                    }
                    let Some(pad) = pads.get_mut(&a.which) else {
                        continue;
                    };
                    let family = pad.family;
                    let state = &mut pad.state;
                    let val = normalize_axis(a.value);
                    use sdl::gamepad::SDL_GamepadAxis as A;
                    match A(a.axis as std::ffi::c_int) {
                        A::LEFTX => {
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
                        A::LEFTY => {
                            // In SDL, positive is Down
                            emit_stick_edge(
                                &app,
                                &mut state.left_y_pos,
                                -val,
                                PadButton::Up,
                                family,
                            );
                            emit_stick_edge(
                                &app,
                                &mut state.left_y_neg,
                                val,
                                PadButton::Down,
                                family,
                            );
                        }
                        A::RIGHTY => {
                            // Right stick up / down (for fast scrolling)
                            emit_stick_edge(
                                &app,
                                &mut state.right_y_pos,
                                -val,
                                PadButton::RStickUp,
                                family,
                            );
                            emit_stick_edge(
                                &app,
                                &mut state.right_y_neg,
                                val,
                                PadButton::RStickDown,
                                family,
                            );
                        }
                        // Triggers are axes in SDL; they become presses past the same thresholds.
                        A::LEFT_TRIGGER => {
                            emit_stick_edge(
                                &app,
                                &mut state.left_trigger,
                                val,
                                PadButton::Lt,
                                family,
                            );
                        }
                        A::RIGHT_TRIGGER => {
                            emit_stick_edge(
                                &app,
                                &mut state.right_trigger,
                                val,
                                PadButton::Rt,
                                family,
                            );
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }

        if devices_changed {
            let connected = collect_connected_devices(&pads);
            if first_pass {
                tracing::info!(devices = ?connected, "gamepads at startup");
            } else {
                tracing::info!(devices = ?connected, "gamepads changed");
            }
            let _ = (PadDevicesEvent { connected }).emit(&app);
        }
        first_pass = false;

        // ~250 Hz polling rate (4ms interval)
        thread::sleep(Duration::from_millis(4));
    }

    for (_, pad) in pads.drain() {
        // SAFETY: each handle was opened by SDL_OpenGamepad and is closed once.
        unsafe { sdl::gamepad::SDL_CloseGamepad(pad.handle) };
    }
    unsafe { sdl::init::SDL_Quit() };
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
    fn test_sdl_type_wins_over_vendor_id() {
        use sdl::gamepad::SDL_GamepadType as T;
        // A pad behind Steam Input has Valve's vendor ID but reports the real type.
        assert_eq!(
            family_from_sdl_type(T::PS4, Some(0x28de), "Steam Virtual Gamepad"),
            PadFamily::Playstation
        );
        assert_eq!(
            family_from_sdl_type(T::STANDARD, Some(0x057e), "Unknown"),
            PadFamily::Nintendo
        );
    }

    fn test_pad(pad_type: sdl::gamepad::SDL_GamepadType, steam_virtual: bool) -> OpenPad {
        OpenPad {
            handle: std::ptr::null_mut(),
            name: String::from("Test pad"),
            family: PadFamily::Generic,
            pad_type,
            steam_virtual,
            state: PadState::default(),
        }
    }

    #[test]
    fn test_steam_virtual_pad_is_shadowed_by_real_pad_of_its_type() {
        use sdl::gamepad::SDL_GamepadType as T;
        use sdl::joystick::SDL_JoystickID as Id;
        let mut pads = HashMap::new();
        pads.insert(Id(1), test_pad(T::STEAM, true));
        // Alone, Steam's virtual pad is used.
        assert!(pad_is_active(&pads, Id(1)));
        // A real pad of another type doesn't hide it.
        pads.insert(Id(2), test_pad(T::PS4, false));
        assert!(pad_is_active(&pads, Id(1)));
        // The real Steam Controller does; the real pads themselves always count.
        pads.insert(Id(3), test_pad(T::STEAM, false));
        assert!(!pad_is_active(&pads, Id(1)));
        assert!(pad_is_active(&pads, Id(2)));
        assert!(pad_is_active(&pads, Id(3)));
        assert!(!pad_is_active(&pads, Id(9)));
    }

    #[test]
    fn test_normalize_axis_covers_full_range() {
        assert_eq!(normalize_axis(i16::MAX), 1.0);
        assert_eq!(normalize_axis(i16::MIN), -1.0);
        assert_eq!(normalize_axis(0), 0.0);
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
