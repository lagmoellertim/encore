use crate::backend::events::AppHandle;
use crate::backend::events::EmitEvent;
use crate::backend::stick::{ScrollStick, Stick, REPEAT_DELAY, REPEAT_EVERY};
use crate::backend::trackpad::{PadNudgeEvent, PadSlideEvent, PadSwipeEvent, Trackpad};
use parking_lot::Mutex;
use sdl3_sys as sdl;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// A stick direction or trigger counts as pressed past this value...
const AXIS_PRESS_THRESHOLD: f32 = 0.5;
/// ...and released only below this one, so a value resting on the threshold can't flicker.
const AXIS_RELEASE_THRESHOLD: f32 = 0.4;
/// A press this soon after the same button's release is switch bounce: a person can't do it.
const BUTTON_BOUNCE_WINDOW: Duration = Duration::from_millis(25);
/// The thumb's offset on the trackpad, or the stick's, reaches the screen at most this often.
const NUDGE_INTERVAL: Duration = Duration::from_millis(8);

/// A held trigger jumps again this often: slowly enough to read the letters go by.
const JUMP_EVERY: Duration = Duration::from_millis(180);

/// What the trackpad makes the pad feel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Haptic {
    /// The focus stepped.
    Step,
    /// A value ran into its end.
    End,
    /// The click went down...
    Press,
    /// ...and came back up.
    Release,
}

impl Haptic {
    /// On a Steam Controller: its own haptic (command, gain in dB), the ones Steam plays.
    fn steam(self) -> (u8, i8) {
        match self {
            Haptic::Step => (STEAM_HAPTIC_TICK, -6),
            Haptic::End => (STEAM_HAPTIC_CLICK, -3),
            Haptic::Press => (STEAM_HAPTIC_CLICK, 0),
            Haptic::Release => (STEAM_HAPTIC_CLICK, -9),
        }
    }

    /// On any other pad: rumble (low motor, high motor, milliseconds).
    fn rumble(self) -> (u16, u16, u32) {
        match self {
            Haptic::Step => (0, 0x1600, 10),
            Haptic::End => (0x5000, 0x7000, 18),
            Haptic::Press => (0x7000, 0x9000, 16),
            Haptic::Release => (0, 0x4000, 8),
        }
    }
}

/// The Steam Controller's haptic commands (`haptic_type_t` in SDL's steam/controller_structs.h).
const STEAM_HAPTIC_TICK: u8 = 1;
const STEAM_HAPTIC_CLICK: u8 = 2;
/// Its sides: the left stick and trackpad are on the left, the other trackpad on the right (0x03 is both).
const STEAM_HAPTIC_LEFT: u8 = 0x01;
const STEAM_HAPTIC_RIGHT: u8 = 0x02;
/// The output report that plays one of its haptics (`ID_OUT_REPORT_HAPTIC_COMMAND`).
const STEAM_HAPTIC_COMMAND_REPORT: u8 = 0x82;

/// The output report that plays one of the new Steam Controller's haptics: report ID, then a
/// `MsgHapticCommand` (side, command, gain in dB). SDL's notes: "Triton and derivatives utilize
/// output reports for haptic commands".
fn steam_haptic_report(side: u8, command: u8, gain_db: i8) -> [u8; 4] {
    [STEAM_HAPTIC_COMMAND_REPORT, side, command, gain_db as u8]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    /// A click of the trackpad, anywhere on it: selects, as on a TV remote.
    TouchpadClick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PadFamily {
    Xbox,
    Playstation,
    Nintendo,
    Steam,
    Generic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PadInputEvent {
    pub button: PadButton,
    pub pressed: bool,
    /// It is still held down from an earlier press.
    pub repeat: bool,
    pub value: f32,
    /// Family of the pad that sent this, because glyphs follow the last pad used. `pad_devices`
    /// doesn't tell which that was.
    pub family: PadFamily,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PadDeviceInfo {
    pub id: String,
    pub family: PadFamily,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

/// What a held D-pad or trigger does again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Again {
    Press(PadButton),
    /// Two directions at once: to the right and down, and whether up or down was pressed last.
    Diagonal([i32; 2], bool),
}

/// The D-pad and the triggers: directions or a jump that are held down go on.
#[derive(Default)]
struct HeldDirection {
    /// Oldest first: at most one direction across and one up or down, or a trigger.
    held: Vec<PadButton>,
    next: Option<Instant>,
}

impl HeldDirection {
    fn update(&mut self, button: PadButton, pressed: bool, now: Instant) {
        use PadButton::{Down, Left, Lt, Right, Rt, Up};
        let upright = |b: PadButton| matches!(b, Up | Down);
        let direction = |b: PadButton| matches!(b, Up | Down | Left | Right);
        if !pressed {
            self.held.retain(|b| *b != button);
            // Thumbs let go of a diagonal one by one: the other isn't a step yet
            self.next = self.next.map(|next| next.max(now + REPEAT_EVERY));
        } else if direction(button) || matches!(button, Lt | Rt) {
            self.held
                .retain(|b| direction(button) && direction(*b) && upright(*b) != upright(button));
            self.held.push(button);
            self.next = Some(now + REPEAT_DELAY);
        } else {
            // Another button may lead elsewhere
            self.held.clear();
        }
    }

    fn tick(&mut self, now: Instant) -> Option<Again> {
        use PadButton::{Down, Left, Lt, Right, Rt, Up};
        let last = *self.held.last()?;
        if self.next.is_some_and(|next| now < next) {
            return None;
        }
        let every = match last {
            Lt | Rt => JUMP_EVERY,
            _ => REPEAT_EVERY,
        };
        self.next = Some(now + every);
        if self.held.len() < 2 {
            return Some(Again::Press(last));
        }
        let way = |back: PadButton, on: PadButton| {
            i32::from(self.held.contains(&on)) - i32::from(self.held.contains(&back))
        };
        Some(Again::Diagonal(
            [way(Left, Right), way(Up, Down)],
            matches!(last, Up | Down),
        ))
    }
}

#[derive(Default)]
struct PadState {
    buttons: ButtonEdges,
    direction: HeldDirection,
    stick: Stick,
    scroll: ScrollStick,
    left_trigger: bool,
    right_trigger: bool,
    /// The left and the right one; a single one counts as the right.
    trackpads: [Trackpad; 2],
    /// Which of them moved or was clicked last.
    trackpad_used: usize,
    /// While a value is slid: which trackpad the thumb is on and where it was, and how far it went since that was sent.
    slide_from: Option<(usize, f32)>,
    slid: f32,
    slid_at: Option<Instant>,
    /// When a trackpad stepped, until the screen has told what became of it.
    swiped_at: Option<Instant>,
    /// The offset of the trackpad or the stick last sent, and when, so it's sent only when it changes.
    sent_nudge: Option<[f32; 2]>,
    sent_nudge_at: Option<Instant>,
}

/// What became of a step of the trackpad or the left stick, which only the screen knows.
#[derive(Debug, Clone, Copy)]
pub struct StepDone {
    /// It was the stick's.
    pub stick: bool,
    /// Nothing comes after the item that has the focus.
    pub nowhere: bool,
    /// The pad ticks for it.
    pub felt: bool,
    /// A value ran into its end: the pad bumps instead.
    pub end: bool,
}

/// The last one, until the gamepad thread takes it.
static STEP_DONE: Mutex<Option<StepDone>> = Mutex::new(None);
/// The screen tells within a frame or two. Until then the trackpad's offset waits: it would stand the item up.
const STEP_DONE_WAIT: Duration = Duration::from_millis(80);

/// Set by the screen while a song is sung: thumbs brush over the trackpads then.
static TRACKPADS_OFF: AtomicBool = AtomicBool::new(false);

pub fn trackpads_off(off: bool) {
    TRACKPADS_OFF.store(off, Ordering::Relaxed);
}

/// Set by the screen while a value is adjusted that the trackpad slides instead of stepping.
static TRACKPADS_SLIDE: AtomicBool = AtomicBool::new(false);

pub fn trackpads_slide(slide: bool) {
    TRACKPADS_SLIDE.store(slide, Ordering::Relaxed);
}

pub fn step_done(done: StepDone) {
    *STEP_DONE.lock() = Some(done);
}

/// Reads the gamepads for as long as Encore runs.
pub fn start(app: AppHandle) {
    let started = thread::Builder::new()
        .name("gamepad-service".to_string())
        .spawn(move || run_gamepad_loop(app));
    if let Err(e) = started {
        tracing::error!("no gamepads: their thread didn't start: {e}");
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
    /// How many touchpads it has.
    touchpads: i32,
    /// A Steam Controller with two trackpads, opened again as a HID device to play its own
    /// haptics (see `haptic`). Null for other pads, or when that open failed.
    steam_hid: *mut sdl::hidapi::SDL_hid_device,
    state: PadState,
}

impl OpenPad {
    /// Which of its trackpads a touchpad is: SDL numbers a Steam Controller's left 0, right 1.
    fn trackpad_of(&self, touchpad: i32) -> Option<usize> {
        match (self.touchpads, touchpad) {
            (1, 0) => Some(1),
            (2.., 0 | 1) => Some(touchpad as usize),
            _ => None,
        }
    }

    /// Which of its trackpads a button is the click of. SDL maps the click of a PlayStation touchpad, and of a Steam
    /// Controller's left pad, to TOUCHPAD; the click of the Steam Controller's right pad to MISC2.
    fn trackpad_clicked(&self, button: u8) -> Option<usize> {
        use sdl::gamepad::{SDL_GamepadButton as B, SDL_GamepadType as T};
        match (self.touchpads, B(button as std::ffi::c_int)) {
            (1, B::TOUCHPAD) => Some(1),
            (2.., B::TOUCHPAD) if self.pad_type == T::STEAM => Some(0),
            (2.., B::MISC2) if self.pad_type == T::STEAM => Some(1),
            _ => None,
        }
    }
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

/// Lets the pad feel a trackpad step or click: a Steam Controller plays its own tick and click,
/// as under Steam; other pads rumble briefly. Pads without either ignore it.
fn haptic(pad: &mut OpenPad, haptic: Haptic) {
    let side = steam_haptic_side(pad.state.trackpad_used);
    haptic_on(pad, side, haptic);
}

fn haptic_on(pad: &mut OpenPad, side: u8, haptic: Haptic) {
    if pad.handle.is_null() || steam_haptic(pad, side, haptic) {
        return;
    }
    let (low, high, ms) = haptic.rumble();
    // SAFETY: the handle is an open gamepad, used on the thread that opened it.
    unsafe { sdl::gamepad::SDL_RumbleGamepad(pad.handle, low, high, ms) };
}

/// Plays a Steam Controller's own haptic. False for other pads, or when that failed.
fn steam_haptic(pad: &mut OpenPad, side: u8, haptic: Haptic) -> bool {
    if pad.steam_hid.is_null() {
        return false;
    }
    let (command, gain) = haptic.steam();
    let report = steam_haptic_report(side, command, gain);
    // SAFETY: steam_hid is an open SDL HID device, used on the thread that opened it; the
    // report outlives the call.
    let written =
        unsafe { sdl::hidapi::SDL_hid_write(pad.steam_hid, report.as_ptr(), report.len()) };
    if written == report.len() as std::ffi::c_int {
        return true;
    }
    tracing::warn!(error = %sdl_error(), "Steam Controller haptics failed; rumbling instead");
    close_steam_hid(pad);
    false
}

/// Which side plays the trackpad's haptics on a Steam Controller. Debug builds read ENCORE_HAPTIC_SIDE (1 left,
/// 2 right, 3 both) to try them out.
fn steam_haptic_side(trackpad: usize) -> u8 {
    #[cfg(debug_assertions)]
    if let Some(side) = std::env::var("ENCORE_HAPTIC_SIDE")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return side;
    }
    [STEAM_HAPTIC_LEFT, STEAM_HAPTIC_RIGHT][trackpad]
}

/// Opens the Steam Controller's HID device a second time, for the haptic output reports SDL has
/// no call for. Null when it can't (another program may hold the device).
fn open_steam_hid(handle: *mut sdl::gamepad::SDL_Gamepad) -> *mut sdl::hidapi::SDL_hid_device {
    // SAFETY: called on the gamepad thread with an open gamepad; SDL owns the path string.
    unsafe {
        let path = sdl::gamepad::SDL_GetGamepadPath(handle);
        if path.is_null() {
            tracing::info!("Steam Controller has no HID path; its haptics fall back to rumble");
            return std::ptr::null_mut();
        }
        let device = sdl::hidapi::SDL_hid_open_path(path);
        let path = CStr::from_ptr(path).to_string_lossy();
        if device.is_null() {
            tracing::warn!(%path, error = %sdl_error(), "couldn't open the Steam Controller for haptics; rumbling instead");
        } else {
            tracing::info!(%path, "Steam Controller haptics ready");
        }
        device
    }
}

fn close_steam_hid(pad: &mut OpenPad) {
    if !pad.steam_hid.is_null() {
        // SAFETY: opened by SDL_hid_open_path and closed once, here.
        unsafe { sdl::hidapi::SDL_hid_close(pad.steam_hid) };
        pad.steam_hid = std::ptr::null_mut();
    }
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

        let touchpads = SDL_GetNumGamepadTouchpads(handle);
        // What SDL can reach on this pad, for support logs.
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
            touchpads,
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
            touchpads,
            steam_hid: if pad_type == SDL_GamepadType::STEAM && touchpads == 2 {
                open_steam_hid(handle)
            } else {
                std::ptr::null_mut()
            },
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
    // SDL would turn a request to end the app (SIGTERM) into an event nobody reads.
    set_hint(SDL_HINT_NO_SIGNAL_HANDLERS, c"1");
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

fn run_gamepad_loop(app: AppHandle) {
    use sdl::events::*;

    if !init_sdl() {
        return;
    }

    let is_headless = crate::window::is_headless();
    let mut pads: HashMap<sdl::joystick::SDL_JoystickID, OpenPad> = HashMap::new();
    let mut first_pass = true;
    // The pad that stepped last
    let mut stepped = None;

    loop {
        let mut devices_changed = first_pass;
        let mut event = std::mem::MaybeUninit::<SDL_Event>::uninit();

        // SAFETY: SDL_PollEvent fills the event when it returns true; the union field read
        // matches the event type checked first.
        while unsafe { SDL_PollEvent(event.as_mut_ptr()) } {
            let event = unsafe { event.assume_init_ref() };
            let kind = SDL_EventType(unsafe { event.r#type });
            let focused = is_headless || crate::window::is_focused();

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
                    if let Some(mut pad) = pads.remove(&id) {
                        close_steam_hid(&mut pad);
                        if pad.state.sent_nudge.is_some() {
                            // Nobody holds it any more
                            let _ = (PadNudgeEvent {
                                x: 0.0,
                                y: 0.0,
                                touching: false,
                                stick: false,
                            })
                            .emit(&app);
                        }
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
                    if let Some(k) = pad.trackpad_clicked(b.button) {
                        // One click at a time
                        if b.down && pad.state.trackpads[1 - k].clicking() {
                            continue;
                        }
                        if let Some((button, pressed)) = pad.state.trackpads[k].click(b.down) {
                            pad.state.trackpad_used = k;
                            if focused && active && !TRACKPADS_OFF.load(Ordering::Relaxed) {
                                haptic(
                                    pad,
                                    if pressed {
                                        Haptic::Press
                                    } else {
                                        Haptic::Release
                                    },
                                );
                                let _ = (PadInputEvent {
                                    button,
                                    pressed,
                                    repeat: false,
                                    value: if pressed { 1.0 } else { 0.0 },
                                    family: pad.family,
                                })
                                .emit(&app);
                            }
                        }
                        continue;
                    }
                    if let Some(button) = map_sdl_button(b.button) {
                        // It may take the focus elsewhere
                        pad.state.trackpads.iter_mut().for_each(Trackpad::went_on);
                        // Track while unfocused too, or a release we missed would swallow the next press.
                        let changed = pad.state.buttons.update(button, b.down, Instant::now());
                        if changed {
                            let now = Instant::now();
                            pad.state.direction.update(button, b.down, now);
                            stepped = Some(b.which);
                        }
                        if changed && focused && active {
                            let _ = (PadInputEvent {
                                button,
                                pressed: b.down,
                                repeat: false,
                                value: if b.down { 1.0 } else { 0.0 },
                                family: pad.family,
                            })
                            .emit(&app);
                        }
                    }
                }
                SDL_EventType::GAMEPAD_TOUCHPAD_DOWN
                | SDL_EventType::GAMEPAD_TOUCHPAD_MOTION
                | SDL_EventType::GAMEPAD_TOUCHPAD_UP => {
                    let t = unsafe { event.gtouchpad };
                    let active = pad_is_active(&pads, t.which);
                    let Some(pad) = pads.get_mut(&t.which) else {
                        continue;
                    };
                    let Some(k) = pad.trackpad_of(t.touchpad).filter(|_| t.finger == 0) else {
                        continue;
                    };
                    let down = kind != SDL_EventType::GAMEPAD_TOUCHPAD_UP;
                    if pad.state.trackpads[1 - k].clicking() {
                        // The other thumb only holds the pad while this one clicks
                        if !down {
                            pad.state.trackpads[k].lift();
                        }
                        continue;
                    }
                    if TRACKPADS_SLIDE.load(Ordering::Relaxed) {
                        let state = &mut pad.state;
                        if down {
                            state.trackpads[k].slide([t.x, t.y], Instant::now());
                            match state.slide_from {
                                Some((on, x)) if on == k => state.slid += t.x - x,
                                // The other thumb is at it
                                Some(_) => continue,
                                None if focused && active => {
                                    // A new touch stops what still coasts
                                    let _ = (PadSlideEvent {
                                        dx: 0.0,
                                        touching: true,
                                        speed: 0.0,
                                        family: pad.family,
                                    })
                                    .emit(&app);
                                }
                                None => {}
                            }
                            state.trackpad_used = k;
                            state.slide_from = Some((k, t.x));
                        } else {
                            let speed = state.trackpads[k].slide_off(Instant::now());
                            if state.slide_from.is_some_and(|(on, _)| on == k) {
                                state.slide_from = None;
                                if focused && active {
                                    let _ = (PadSlideEvent {
                                        dx: std::mem::take(&mut state.slid),
                                        touching: false,
                                        speed,
                                        family: pad.family,
                                    })
                                    .emit(&app);
                                }
                            }
                        }
                        continue;
                    }
                    pad.state.slide_from = None;
                    pad.state.slid = 0.0;
                    let trackpads = &mut pad.state.trackpads;
                    let new = down && trackpads[k].nudge().is_none();
                    let [dx, dy] = trackpads[k].touch(down, [t.x, t.y], Instant::now());
                    // The thumb that moved last counts. One that only rests trembles a little.
                    if new || (dx, dy) != (0, 0) || down && trackpads[k].moves() {
                        pad.state.trackpad_used = k;
                    }
                    if (dx, dy) != (0, 0) && focused && active {
                        stepped = Some(t.which);
                        pad.state.swiped_at = Some(Instant::now());
                        let _ = (PadSwipeEvent {
                            dx,
                            dy,
                            upright: pad.state.trackpads[pad.state.trackpad_used].upright(),
                            stick: false,
                            repeat: false,
                            family: pad.family,
                        })
                        .emit(&app);
                    }
                }
                SDL_EventType::GAMEPAD_AXIS_MOTION => {
                    use sdl::gamepad::SDL_GamepadAxis as A;
                    let a = unsafe { event.gaxis };
                    let active = pad_is_active(&pads, a.which);
                    let Some(pad) = pads.get_mut(&a.which) else {
                        continue;
                    };
                    let axis = A(a.axis as std::ffi::c_int);
                    // Followed while unfocused too, or one let go meanwhile would still be held. In SDL, positive is
                    // right and down.
                    if axis == A::RIGHTY {
                        pad.state.scroll.moved(normalize_axis(a.value));
                        continue;
                    }
                    if let A::LEFTX | A::LEFTY = axis {
                        let down = usize::from(axis == A::LEFTY);
                        pad.state.stick.moved(down, normalize_axis(a.value));
                        continue;
                    }
                    let val = normalize_axis(a.value);
                    // Triggers are axes in SDL; they become presses past the same thresholds.
                    let (was, button) = match axis {
                        A::LEFT_TRIGGER => (&mut pad.state.left_trigger, PadButton::Lt),
                        A::RIGHT_TRIGGER => (&mut pad.state.right_trigger, PadButton::Rt),
                        _ => continue,
                    };
                    let pressed = axis_is_pressed(*was, val);
                    if pressed == *was {
                        continue;
                    }
                    *was = pressed;
                    pad.state.direction.update(button, pressed, Instant::now());
                    if focused && active {
                        let _ = (PadInputEvent {
                            button,
                            pressed,
                            repeat: false,
                            value: if pressed { val } else { 0.0 },
                            family: pad.family,
                        })
                        .emit(&app);
                    }
                }
                _ => {}
            }
        }

        let done = STEP_DONE.lock().take();
        if let Some((done, pad)) = done.zip(stepped.and_then(|id| pads.get_mut(&id))) {
            if done.end {
                let left = steam_haptic_side(0);
                let side = if done.stick {
                    left
                } else {
                    steam_haptic_side(pad.state.trackpad_used)
                };
                haptic_on(pad, side, Haptic::End);
            } else if done.felt && done.stick {
                // Other pads don't rumble for it: a stick can be felt anyway.
                steam_haptic(pad, STEAM_HAPTIC_LEFT, Haptic::Step);
            } else if done.felt {
                haptic(pad, Haptic::Step);
            }
            if !done.nowhere {
                pad.state.trackpads.iter_mut().for_each(Trackpad::went_on);
            } else if !done.stick {
                pad.state.trackpads[pad.state.trackpad_used].went_nowhere();
            }
            pad.state.swiped_at = None;
        }

        // Flicks keep moving between finger reports, and so does a held stick.
        let now = Instant::now();
        let focused = is_headless || crate::window::is_focused();
        for (id, active) in pads
            .keys()
            .map(|id| (*id, pad_is_active(&pads, *id)))
            .collect::<Vec<_>>()
        {
            let Some(pad) = pads.get_mut(&id) else {
                continue;
            };
            let again = pad.state.direction.tick(now);
            match again.filter(|_| focused && active) {
                Some(Again::Press(button)) => {
                    stepped = Some(id);
                    let _ = (PadInputEvent {
                        button,
                        pressed: true,
                        repeat: true,
                        value: 1.0,
                        family: pad.family,
                    })
                    .emit(&app);
                }
                Some(Again::Diagonal([dx, dy], upright)) => {
                    stepped = Some(id);
                    let _ = (PadSwipeEvent {
                        dx,
                        dy,
                        upright,
                        stick: true,
                        repeat: true,
                        family: pad.family,
                    })
                    .emit(&app);
                }
                None => {}
            }

            // Taking the other trackpad stops a flick on this one
            let [dx, dy] = pad.state.trackpads[pad.state.trackpad_used].tick(now);
            let scroll = pad.state.scroll.tick(now);
            if let Some((down, repeat)) = scroll.filter(|_| focused && active) {
                let _ = (PadInputEvent {
                    button: if down {
                        PadButton::RStickDown
                    } else {
                        PadButton::RStickUp
                    },
                    pressed: true,
                    repeat,
                    value: 1.0,
                    family: pad.family,
                })
                .emit(&app);
            }
            if (dx, dy) != (0, 0) && focused && active {
                stepped = Some(id);
                pad.state.swiped_at = Some(now);
                let _ = (PadSwipeEvent {
                    dx,
                    dy,
                    upright: pad.state.trackpads[pad.state.trackpad_used].upright(),
                    stick: false,
                    repeat: false,
                    family: pad.family,
                })
                .emit(&app);
            }

            // While a trackpad is pressed, the thumb on the stick only holds the pad.
            let clicking = pad.state.trackpads.iter().any(Trackpad::clicking);
            let step = pad.state.stick.tick(now).filter(|_| !clicking);
            if let Some(step) = step.filter(|_| focused && active) {
                stepped = Some(id);
                let [dx, dy] = step.to;
                let _ = (PadSwipeEvent {
                    dx,
                    dy,
                    upright: step.upright,
                    stick: true,
                    repeat: step.repeat,
                    family: pad.family,
                })
                .emit(&app);
                // Until now the screen may not have listened to how far the stick is pushed.
                pad.state.sent_nudge = None;
            }

            let slides = TRACKPADS_SLIDE.load(Ordering::Relaxed);
            let state = &mut pad.state;
            let due = state
                .slid_at
                .is_none_or(|at| now.duration_since(at) >= NUDGE_INTERVAL);
            if slides && due && state.slid != 0.0 {
                let dx = std::mem::take(&mut state.slid);
                state.slid_at = Some(now);
                if focused && active && !clicking {
                    stepped = Some(id);
                    let _ = (PadSlideEvent {
                        dx,
                        touching: true,
                        speed: 0.0,
                        family: pad.family,
                    })
                    .emit(&app);
                }
            }
            // Before the trackpad's: the other thumb may just lie there.
            let pushed = state.stick.nudge().filter(|_| !clicking);
            let nudge = pushed.or_else(|| {
                let used = state.trackpads[state.trackpad_used].nudge();
                used.or_else(|| state.trackpads[1 - state.trackpad_used].nudge())
                    .filter(|_| !clicking && !slides)
            });
            let changed = match (nudge, state.sent_nudge) {
                (Some(a), Some(b)) => (a[0] - b[0]).abs() > 0.01 || (a[1] - b[1]).abs() > 0.01,
                (None, None) => false,
                _ => true,
            };
            let due = state
                .sent_nudge_at
                .is_none_or(|at| now.duration_since(at) >= NUDGE_INTERVAL)
                || nudge.is_none() != state.sent_nudge.is_none();
            let waits = state
                .swiped_at
                .is_some_and(|at| now.duration_since(at) < STEP_DONE_WAIT);
            if changed && due && !waits && focused && active {
                let [x, y] = nudge.unwrap_or([0.0, 0.0]);
                let _ = (PadNudgeEvent {
                    x,
                    y,
                    touching: nudge.is_some(),
                    stick: pushed.is_some(),
                })
                .emit(&app);
                state.sent_nudge = nudge;
                state.sent_nudge_at = Some(now);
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
    fn test_a_held_direction_repeats_until_let_go() {
        use Again::{Diagonal, Press};
        use PadButton::{Down, Left, Right, Rt, South, Up};
        let t = Instant::now();
        let ms = |ms: u64| t + Duration::from_millis(ms);
        let steps = |held: &mut HeldDirection, from: u64, to: u64| {
            (from..to)
                .step_by(4)
                .filter_map(|at| held.tick(ms(at)).map(|again| (at, again)))
                .collect::<Vec<_>>()
        };
        let mut held = HeldDirection::default();
        held.update(Right, true, t);
        let on = [320, 432, 544].map(|at| (at, Press(Right)));
        assert_eq!(steps(&mut held, 0, 600), on);
        // Down as well: diagonally
        held.update(Down, true, ms(600));
        assert_eq!(steps(&mut held, 600, 1000), [(920, Diagonal([1, 1], true))]);
        // The thumb leaves them one after the other
        held.update(Right, false, ms(1000));
        assert!(steps(&mut held, 1000, 1100).is_empty());
        assert_eq!(steps(&mut held, 1100, 1120), [(1112, Press(Down))]);
        held.update(Up, true, ms(1120));
        held.update(Left, true, ms(1120));
        assert_eq!(steps(&mut held, 1120, 1500)[0].1, Diagonal([-1, -1], false));
        held.update(Up, false, ms(1500));
        held.update(Left, false, ms(1500));
        assert!(steps(&mut held, 1500, 2500).is_empty());

        let mut held = HeldDirection::default();
        held.update(Rt, true, t);
        let on = [320, 500, 680].map(|at| (at, Press(Rt)));
        assert_eq!(steps(&mut held, 0, 700), on);
        held.update(Left, true, t);
        held.update(South, true, t);
        assert!(steps(&mut held, 700, 1700).is_empty());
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
            touchpads: 0,
            steam_hid: std::ptr::null_mut(),
            state: PadState::default(),
        }
    }

    #[test]
    fn test_both_trackpads_of_a_steam_controller_and_the_one_of_a_playstation_pad() {
        use sdl::gamepad::{SDL_GamepadButton as B, SDL_GamepadType as T};
        let (left, right) = (B::TOUCHPAD.0 as u8, B::MISC2.0 as u8);
        let mut steam = test_pad(T::STEAM, false);
        steam.touchpads = 2;
        assert_eq!([0, 1].map(|t| steam.trackpad_of(t)), [Some(0), Some(1)]);
        let clicks = [left, right].map(|b| steam.trackpad_clicked(b));
        assert_eq!(clicks, [Some(0), Some(1)]);
        let mut ps4 = test_pad(T::PS4, false);
        ps4.touchpads = 1;
        assert_eq!([0, 1].map(|t| ps4.trackpad_of(t)), [Some(1), None]);
        let clicks = [left, right].map(|b| ps4.trackpad_clicked(b));
        assert_eq!(clicks, [Some(1), None]);
        let xbox = test_pad(T::XBOXONE, false);
        assert_eq!(
            (xbox.trackpad_of(0), xbox.trackpad_clicked(left)),
            (None, None)
        );
    }

    #[test]
    fn test_steam_haptic_report_layout() {
        let report = steam_haptic_report(STEAM_HAPTIC_RIGHT, STEAM_HAPTIC_CLICK, -9);
        assert_eq!(report, [0x82, 0x02, 2, (-9i8) as u8]);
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
