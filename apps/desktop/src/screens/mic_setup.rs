//! The mic dialogs of Settings › Mics: Add a mic, Change input, Find by singing, and measuring the latency.

use crate::app::EncoreApp;
use crate::backend::calibration::DeviceCalibrationResult;
use crate::backend::commands;
use crate::backend::mics::{
    FreeInputTarget, Mic, MicLevel, MicListenMode, MicListenRequest, MicListenTarget, MicStatus,
};
use crate::design::assets::AssetBank;
use crate::design::dialog::overlay;
use crate::design::kit::{
    button, focus_ring, hint_el, icon, option_dots, ringed_button, ButtonKind, ButtonSize,
};
use crate::design::kit::{FocusRing, MouseEnter};
use crate::design::motion;
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, display_tracked, hex, hexa, lh, tnum, R_CARD, R_L, R_PILL,
};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::settings::{self, level_bar, mic_tag, step};
use crate::shell::ToastKind;
use encore_audio::AudioDeviceInfo;
use rune::{col, el, row, text, Cursor, El, GesturePhase};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

const CARD_W: f32 = 1120.0;
const INNER_W: f32 = CARD_W - 88.0;
const TILE_H: f32 = 96.0;
const TILE_GAP: f32 = 12.0;
/// Two rows and a third of the next, so it's plain there is more.
const TILES_VIEW: f32 = 2.0 * TILE_H + 2.0 * TILE_GAP + 32.0 - 6.0;
const FIND_MS: u64 = 10_000;
const PULSE_S: f64 = 0.15;
const ECHO_LIKELY_MS: i64 = 40;

#[allow(clippy::large_enum_variant)] // one at a time
pub enum MicSetup {
    Chooser(Chooser),
    Calibrate(Calibrate),
}

impl MicSetup {
    /// Everything a move can change here.
    pub fn mark(&self) -> String {
        match self {
            MicSetup::Chooser(c) => {
                let input = (&c.device, c.channel, c.scroll);
                format!("{:?} {input:?} {:?}", c.zone, c.adjusting)
            }
            MicSetup::Calibrate(c) => format!("{:?} {}", c.step, c.on_save),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Zone {
    Sing,
    Iface,
    Grid,
    Buttons,
}

pub struct Chooser {
    /// The mic whose input changes; none adds a mic.
    target: Option<Mic>,
    mics: Vec<Mic>,
    devices: Vec<AudioDeviceInfo>,
    device: Option<String>,
    channel: u32,
    zone: Zone,
    /// The interface before it was adjusted, for Back.
    adjusting: Option<String>,
    /// Which search for a voice is running, if one is.
    listening: Option<u64>,
    searches: u64,
    found: Option<(String, u32)>,
    heard_nothing: bool,
    cant_listen: bool,
    levels: HashMap<(String, u32), f32>,
    lease: Option<String>,
    /// Which listening request the lease belongs to; an answer to an older one is let go.
    asked: u64,
    /// Find by singing waits for the lease.
    search_on_lease: bool,
    scroll: f32,
    tip: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Prep,
    Measuring,
    Results,
}

pub struct Calibrate {
    step: Step,
    clicks: u32,
    pulse_at: f64,
    heard: HashMap<String, Vec<bool>>,
    results: HashMap<String, DeviceCalibrationResult>,
    on_save: bool,
}

/* ---------------- Input chooser: model ---------------- */

/// `inputTileLayout`: as few rows as fit 8 a row, the inputs shared evenly between them.
fn layout(inputs: u32) -> (u32, u32) {
    let n = inputs.max(1);
    let rows = n.div_ceil(8);
    (n.div_ceil(rows), rows)
}

/// `moveInputGrid`: the next free input, or the way out of the grid.
fn move_grid(
    at: u32,
    d: Direction,
    total: u32,
    free: &[u32],
    columns: u32,
) -> Result<u32, Direction> {
    let near = |target: i64| {
        free.iter()
            .copied()
            .min_by_key(|&c| (c as i64 - target).abs())
            .filter(|&c| (c as i64 - target).abs() < columns as i64)
    };
    match d {
        Direction::Left => Ok(free.iter().copied().filter(|&c| c < at).max().unwrap_or(at)),
        Direction::Right => Ok(free.iter().copied().find(|&c| c > at).unwrap_or(at)),
        Direction::Up if at <= columns => Err(d),
        Direction::Down if at + columns > total => Err(d),
        Direction::Up => near(at as i64 - columns as i64).ok_or(d),
        Direction::Down => near(at as i64 + columns as i64).ok_or(d),
    }
}

fn inputs(d: &AudioDeviceInfo) -> u32 {
    (d.max_channels as u32).max(1)
}

fn device_name(d: &AudioDeviceInfo) -> &str {
    if d.display_name.is_empty() {
        &d.name
    } else {
        &d.display_name
    }
}

impl Chooser {
    /// The other mic on this input.
    fn taken(&self, device: &str, channel: u32) -> Option<&Mic> {
        self.mics.iter().find(|m| {
            self.target.as_ref().is_none_or(|t| t.number != m.number)
                && m.device_id == device
                && m.channel == channel
        })
    }

    fn free(&self, d: &AudioDeviceInfo) -> Vec<u32> {
        (1..=inputs(d))
            .filter(|&c| self.taken(&d.id, c).is_none())
            .collect()
    }

    /// The interfaces with a free input, and the target mic's own.
    fn eligible(&self) -> Vec<&AudioDeviceInfo> {
        self.devices
            .iter()
            .filter(|d| {
                self.target.as_ref().is_some_and(|t| t.device_id == d.id)
                    || !self.free(d).is_empty()
            })
            .collect()
    }

    fn current(&self) -> Option<&AudioDeviceInfo> {
        self.devices
            .iter()
            .find(|d| Some(&d.id) == self.device.as_ref())
    }

    /// Keeps the interface and input while they are there and free; otherwise starts over.
    fn settle(&mut self) {
        let ids: Vec<String> = self.eligible().iter().map(|d| d.id.clone()).collect();
        let kept = self.device.as_ref().filter(|d| ids.contains(d)).cloned();
        let Some(id) = kept
            .clone()
            .or_else(|| {
                self.target
                    .as_ref()
                    .map(|t| t.device_id.clone())
                    .filter(|d| ids.contains(d))
            })
            .or_else(|| ids.first().cloned())
        else {
            self.device = None;
            return;
        };
        let Some(dev) = self.devices.iter().find(|d| d.id == id).cloned() else {
            return;
        };
        let own = self
            .target
            .as_ref()
            .filter(|t| t.device_id == id)
            .map(|t| t.channel);
        let free = self.free(&dev);
        self.device = Some(id);
        if kept.is_some() {
            if !(self.channel <= inputs(&dev)
                && (own == Some(self.channel) || free.contains(&self.channel)))
            {
                self.channel = free.first().copied().unwrap_or(1);
            }
        } else {
            self.channel = own.or(free.first().copied()).unwrap_or(1);
            // Singing is how most mics are added, so its control has the focus first
            self.zone = Zone::Sing;
            self.found = None;
            self.heard_nothing = false;
            self.cant_listen = false;
        }
        self.reveal();
    }

    fn set_device(&mut self, id: String) {
        if let Some(d) = self.devices.iter().find(|d| d.id == id) {
            self.channel = self.free(d).first().copied().unwrap_or(1);
            self.device = Some(id);
        }
        self.found = None;
        self.reveal();
    }

    fn step_device(&mut self, by: i32) {
        let ids: Vec<String> = self.eligible().iter().map(|d| d.id.clone()).collect();
        if let Some(at) = ids.iter().position(|d| Some(d) == self.device.as_ref()) {
            let to = (at as i32 + by).rem_euclid(ids.len() as i32) as usize;
            self.set_device(ids[to].clone());
        }
    }

    /// Keeps the selected input's row in view where the rows scroll.
    fn reveal(&mut self) {
        let Some(n) = self.current().map(inputs) else {
            return;
        };
        let (columns, rows) = layout(n);
        let max = (rows as f32 * (TILE_H + TILE_GAP) - TILE_GAP - TILES_VIEW).max(0.0);
        if rows <= 2 {
            self.scroll = 0.0;
            return;
        }
        let top = ((self.channel - 1) / columns) as f32 * (TILE_H + TILE_GAP);
        self.scroll = self
            .scroll
            .min(top)
            .max(top + TILE_H - TILES_VIEW)
            .clamp(0.0, max);
    }

    /// The loudest free input, for the singing pulse.
    fn loudest(&self) -> f32 {
        self.eligible()
            .iter()
            .flat_map(|d| self.free(d).into_iter().map(|c| (d.id.clone(), c)))
            .filter_map(|k| self.levels.get(&k).copied())
            .fold(0.0, f32::max)
    }
}

/* ---------------- Input chooser: actions ---------------- */

fn chooser(app: &mut EncoreApp) -> Option<&mut Chooser> {
    match &mut app.mic_setup {
        Some(MicSetup::Chooser(c)) => Some(c),
        _ => None,
    }
}

pub fn open_chooser(app: &mut EncoreApp, target: Option<Mic>) {
    let mut c = Chooser {
        target,
        mics: app.settings_ui.mics.clone(),
        devices: app.backend.input_devices(),
        device: None,
        channel: 1,
        zone: Zone::Sing,
        adjusting: None,
        listening: None,
        searches: 0,
        found: None,
        heard_nothing: false,
        cant_listen: false,
        levels: HashMap::new(),
        lease: None,
        asked: 0,
        search_on_lease: false,
        scroll: 0.0,
        tip: None,
    };
    c.settle();
    app.mic_setup = Some(MicSetup::Chooser(c));
    listen(app);
}

/// Listens to every free input, letting go of what it listened to before.
fn listen(app: &mut EncoreApp) {
    let Some(c) = chooser(app) else { return };
    let old = c.lease.take();
    c.asked += 1;
    let asked = c.asked;
    let targets: Vec<FreeInputTarget> = c
        .devices
        .iter()
        .flat_map(|d| {
            c.free(d).into_iter().map(|channel| FreeInputTarget {
                device_id: d.id.clone(),
                channel,
            })
        })
        .collect();
    if let Some(l) = old {
        app.backend.release_lease(l);
    }
    if targets.is_empty() {
        return;
    }
    let req = MicListenRequest {
        mics: MicListenTarget::FreeInputs(targets),
        mode: MicListenMode::Level,
        voice: false,
    };
    app.backend.work_async(
        move |st| async move { commands::mics::mics_listen(&st, req).await },
        move |app, res| {
            let lease = match res {
                Ok(l) => Some(l),
                Err(e) => {
                    tracing::warn!("Couldn't listen to the inputs: {e}");
                    None
                }
            };
            match chooser(app).filter(|c| c.asked == asked) {
                Some(c) => {
                    let search = std::mem::take(&mut c.search_on_lease);
                    c.lease = lease;
                    if search {
                        search_voice(app);
                    }
                }
                None => {
                    if let Some(l) = lease {
                        app.backend.release_lease(l);
                    }
                }
            }
        },
    );
}

pub fn close(app: &mut EncoreApp) {
    match app.mic_setup.take() {
        Some(MicSetup::Chooser(c)) => {
            if let Some(l) = c.lease {
                app.backend.release_lease(l);
            }
        }
        Some(MicSetup::Calibrate(c)) if c.step == Step::Measuring => cancel_calibration(app),
        _ => {}
    }
}

/// Interfaces were plugged in or out.
pub fn on_devices(app: &mut EncoreApp, devices: Vec<AudioDeviceInfo>) {
    if let Some(c) = chooser(app) {
        c.devices = devices;
        c.settle();
        listen(app);
    }
}

pub fn on_levels(app: &mut EncoreApp, levels: &[MicLevel]) {
    if let Some(c) = chooser(app) {
        c.levels = levels
            .iter()
            .map(|l| ((l.device_id.clone(), l.channel), settings::meter(l.rms)))
            .collect();
    }
}

fn toggle_find(app: &mut EncoreApp) {
    let Some(c) = chooser(app) else { return };
    if c.listening.take().is_some() {
        c.search_on_lease = false;
        return;
    }
    c.searches += 1;
    c.listening = Some(c.searches);
    c.found = None;
    c.heard_nothing = false;
    c.cant_listen = false;
    if c.lease.is_some() {
        search_voice(app);
    } else {
        c.search_on_lease = true;
    }
}

fn search_voice(app: &mut EncoreApp) {
    let Some(c) = chooser(app) else { return };
    let Some(search) = c.listening else { return };
    let Some(lease) = c.lease.clone() else {
        c.listening = None;
        c.cant_listen = true;
        return;
    };
    app.backend.work_async(
        move |st| async move { commands::mics::mic_first_voice(&st, lease, FIND_MS, Vec::new()).await },
        move |app, res| {
            // Stopped, or searching anew, in the meantime
            let Some(c) = chooser(app).filter(|c| c.listening == Some(search)) else { return };
            c.listening = None;
            let Ok(voice) = res else {
                c.heard_nothing = true;
                return;
            };
            let name = c.eligible().iter().find(|d| d.id == voice.device_id).map(|d| device_name(d).to_string());
            if let Some(name) = name {
                c.device = Some(voice.device_id);
                c.channel = voice.channel;
                c.found = Some((name, voice.channel));
                c.zone = Zone::Buttons;
                c.reveal();
            }
        },
    );
}

fn save_input(app: &mut EncoreApp) {
    let Some(c) = chooser(app) else { return };
    let (Some(device), channel, target) = (
        c.device.clone(),
        c.channel,
        c.target.as_ref().map(|t| t.number),
    ) else {
        return;
    };
    let count = c.mics.len();
    app.backend.work(
        move |_, st| match target {
            Some(n) => commands::mics::mic_set_input(st, n, device, channel),
            None => commands::mics::mic_add(st, device, channel, None).map(|_| ()),
        },
        move |app, res| match res {
            Ok(()) => {
                close(app);
                settings::refresh(app);
                if target.is_none() {
                    settings::focus_mic_row(app, count);
                }
            }
            Err(e) => tracing::warn!("Failed to save the mic's input: {e}"),
        },
    );
}

/* ---------------- Calibrate latency ---------------- */

/// `activeInterfaces`: the interfaces with a connected mic, in mic order.
fn interfaces(mics: &[Mic]) -> Vec<(String, String, Vec<&Mic>)> {
    let mut on: Vec<&Mic> = mics
        .iter()
        .filter(|m| m.status != MicStatus::Missing)
        .collect();
    on.sort_by_key(|m| m.number);
    let mut out: Vec<(String, String, Vec<&Mic>)> = Vec::new();
    for m in on {
        match out.iter_mut().find(|(id, ..)| *id == m.device_id) {
            Some((.., l)) => l.push(m),
            None => out.push((
                m.device_id.clone(),
                if m.device_name.is_empty() {
                    m.device_id.clone()
                } else {
                    m.device_name.clone()
                },
                vec![m],
            )),
        }
    }
    out
}

pub fn open_calibrate(app: &mut EncoreApp) {
    if !app
        .settings_ui
        .mics
        .iter()
        .any(|m| m.status != MicStatus::Missing)
    {
        app.push_toast("Add a mic first.", ToastKind::Warning);
        return;
    }
    app.mic_setup = Some(MicSetup::Calibrate(Calibrate {
        step: Step::Prep,
        clicks: 0,
        pulse_at: f64::MIN,
        heard: HashMap::new(),
        results: HashMap::new(),
        on_save: false,
    }));
}

fn calibrate(app: &mut EncoreApp) -> Option<&mut Calibrate> {
    match &mut app.mic_setup {
        Some(MicSetup::Calibrate(c)) => Some(c),
        _ => None,
    }
}

fn start_calibration(app: &mut EncoreApp) {
    let ids: Vec<String> = interfaces(&app.settings_ui.mics)
        .into_iter()
        .map(|(id, ..)| id)
        .collect();
    let Some(c) = calibrate(app) else { return };
    c.step = Step::Measuring;
    c.clicks = 0;
    c.pulse_at = f64::MIN;
    c.heard = ids.iter().map(|id| (id.clone(), Vec::new())).collect();
    c.results.clear();
    app.backend.work(
        move |events, st| commands::calibration::latency_calibrate_start(st, events, ids),
        |_, res| {
            if let Err(e) = res {
                tracing::warn!("Failed to start latency calibration: {e}");
            }
        },
    );
}

fn cancel_calibration(app: &mut EncoreApp) {
    app.backend.work(
        |_, st| commands::calibration::latency_calibrate_cancel(st),
        |_, res| {
            if let Err(e) = res {
                tracing::warn!("Failed to cancel latency calibration: {e}");
            }
        },
    );
}

pub fn on_click_played(app: &mut EncoreApp, index: u32) {
    let now = app.last_t;
    if let Some(c) = calibrate(app).filter(|c| c.step == Step::Measuring) {
        c.clicks = index + 1;
        c.pulse_at = now;
    }
}

pub fn on_click_heard(app: &mut EncoreApp, devices: &[String]) {
    if let Some(c) = calibrate(app).filter(|c| c.step == Step::Measuring) {
        for (id, l) in &mut c.heard {
            l.push(devices.contains(id));
        }
    }
}

pub fn on_results(app: &mut EncoreApp, results: Vec<DeviceCalibrationResult>) {
    if let Some(c) = calibrate(app).filter(|c| c.step == Step::Measuring) {
        c.on_save = results.iter().any(|r| r.good);
        c.results = results
            .into_iter()
            .map(|r| (r.device_id.clone(), r))
            .collect();
        c.step = Step::Results;
    }
}

fn save_calibration(app: &mut EncoreApp) {
    let Some(c) = calibrate(app) else { return };
    let good: Vec<(String, i64)> = c
        .results
        .values()
        .filter(|r| r.good)
        .filter_map(|r| Some((r.device_id.clone(), r.median_ms?)))
        .collect();
    app.backend.work(
        move |_, st| {
            for (id, ms) in good {
                if let Err(e) = commands::mics::device_set_latency(st, id, ms, Some(true)) {
                    tracing::warn!("Failed to save a latency: {e}");
                }
            }
        },
        |app, ()| {
            close(app);
            settings::refresh(app);
            app.push_toast("Latency saved.", ToastKind::Success);
        },
    );
}

/* ---------------- Input ---------------- */

pub fn handle(app: &mut EncoreApp, action: &SemanticAction) -> bool {
    match &mut app.mic_setup {
        None => return false,
        Some(MicSetup::Calibrate(c)) => {
            let good = c.results.values().any(|r| r.good);
            match (action, c.step) {
                (SemanticAction::Confirm, Step::Prep) => start_calibration(app),
                (SemanticAction::Confirm, Step::Results) if c.on_save && good => {
                    save_calibration(app)
                }
                (SemanticAction::Confirm, Step::Results) => start_calibration(app),
                (SemanticAction::Move(d), Step::Results) if good => {
                    c.on_save = matches!(d, Direction::Left | Direction::Up)
                }
                (SemanticAction::Back, _) => close(app),
                _ => {}
            }
        }
        Some(MicSetup::Chooser(c)) => {
            let none = c.eligible().is_empty();
            match action {
                SemanticAction::Back => match c.adjusting.take() {
                    Some(was) => c.set_device(was),
                    None => close(app),
                },
                SemanticAction::Confirm if none => close(app),
                SemanticAction::Confirm => match c.zone {
                    Zone::Iface => {
                        c.adjusting = if c.adjusting.is_some() {
                            None
                        } else {
                            c.device.clone()
                        };
                    }
                    Zone::Sing => toggle_find(app),
                    Zone::Grid | Zone::Buttons => save_input(app),
                },
                SemanticAction::Move(d) if !none => match (c.zone, d) {
                    (Zone::Iface, Direction::Left) if c.adjusting.is_some() => c.step_device(-1),
                    (Zone::Iface, Direction::Right) if c.adjusting.is_some() => c.step_device(1),
                    (Zone::Iface, _) if c.adjusting.is_some() => {}
                    (Zone::Iface, Direction::Down) => c.zone = Zone::Grid,
                    (Zone::Iface, Direction::Up) => c.zone = Zone::Sing,
                    (Zone::Sing, Direction::Down) => c.zone = Zone::Iface,
                    (Zone::Buttons, Direction::Up) => c.zone = Zone::Grid,
                    (Zone::Grid, _) => {
                        let Some(dev) = c.current() else { return true };
                        let n = inputs(dev);
                        match move_grid(c.channel, *d, n, &c.free(dev), layout(n).0) {
                            Ok(next) => c.channel = next,
                            Err(Direction::Up) => c.zone = Zone::Iface,
                            Err(_) => c.zone = Zone::Buttons,
                        }
                        c.reveal();
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }
    true
}

/// Whether something in the dialog moves on its own.
pub fn moving(app: &EncoreApp) -> bool {
    match &app.mic_setup {
        Some(MicSetup::Chooser(c)) => {
            c.listening.is_some()
                && !crate::screens::main_menu::frozen_for_tests()
                && !app.backend.settings.reduce_motion
        }
        Some(MicSetup::Calibrate(c)) => app.last_t - c.pulse_at < PULSE_S * 2.0,
        None => false,
    }
}

/* ---------------- Drawing ---------------- */

fn card(
    m: StageMetrics,
    title: &str,
    sub: &str,
    sub_font: rune::TextStyle,
    sub_color: rune::Color,
) -> El {
    col()
        .w(m.px(CARD_W))
        .padding(m.px(44.0))
        .gap(m.px(24.0))
        .radius(m.px(R_CARD))
        .fill(tokens::panel())
        .drop_shadow(0.0, m.px(30.0), m.px(70.0), hexa("#000000", 0.55))
        .child(
            col()
                .gap(m.px(8.0))
                .child(
                    text(title)
                        .font(lh(display_tracked(m.px(44.0), 800.0, -0.035), 1.05))
                        .color(tokens::ivory())
                        .nowrap(),
                )
                .child(text(sub).font(lh(sub_font, 1.5)).color(sub_color).nowrap()),
        )
}

fn sing_row(m: StageMetrics, input: &InputState, c: &Chooser, now: f64, still: bool) -> El {
    let listening = c.listening.is_some();
    let (fill, fg) = if listening {
        (tokens::accent(), tokens::ivory())
    } else if c.found.is_some() {
        (tokens::ivory(), tokens::ink())
    } else {
        (tokens::raised_2(), tokens::text_2())
    };
    let mut disc = el()
        .size(m.px(56.0), m.px(56.0))
        .radius(R_PILL)
        .fill(fill)
        .center();
    if listening {
        let level = c.loudest();
        let mut ring = el()
            .size(m.px(56.0), m.px(56.0))
            .absolute(0.0, 0.0)
            .radius(R_PILL)
            .fill(tokens::accent());
        if !still {
            // It breathes: in 1.6 s the shadow grows to 14 px and fades by the middle
            let p = (now / 1.6).fract() as f32;
            let e = 0.5 - 0.5 * (p * std::f32::consts::TAU).cos();
            ring = ring.outline(m.px(14.0 * e), 0.0, hexa("#f04c28", 0.35 * (1.0 - e)));
        }
        disc = disc.child(ring.opacity(0.18 + level * 0.3).scale(1.15 + level * 0.45));
    }
    let name = if c.found.is_some() { "check" } else { "mic" };
    let title = match &c.found {
        _ if listening => "Listening…".to_string(),
        Some((_, ch)) => format!("Found Input {ch}"),
        None => "Find by singing".into(),
    };
    let sub = match &c.found {
        _ if listening => "Sing into the mic you want to add",
        Some((dev, _)) => dev.as_str(),
        None if c.cant_listen => "Can't listen to the inputs right now. Choose the input below.",
        None if c.heard_nothing => {
            "No voice heard. Sing a little louder, or choose the input below."
        }
        None => "Sing into your mic and it is found for you",
    };
    let act = if listening {
        "Stop"
    } else if c.found.is_some() {
        "Listen again"
    } else {
        "Start"
    };
    let r = row()
        .w_full()
        .min_h(m.px(96.0))
        .pt(m.px(12.0))
        .pb(m.px(12.0))
        .pl(m.px(24.0))
        .pr(m.px(20.0))
        .gap(m.px(20.0))
        .radius(m.px(R_L))
        .fill(tokens::raised())
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|a: &mut EncoreApp| {
            if let Some(c) = chooser(a) {
                c.zone = Zone::Sing;
                c.adjusting = None;
            }
            toggle_find(a);
        })
        .child(disc.child(icon(name, m.px(26.0), fg)))
        .child(
            col()
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(0.0)
                .gap(m.px(4.0))
                .child(
                    text(title)
                        .font(lh(display_tracked(m.px(24.0), 800.0, -0.02), 1.5))
                        .color(tokens::ivory())
                        .nowrap(),
                )
                .child(
                    text(sub)
                        .font(lh(body(m.px(17.0), 500.0), 1.5))
                        .color(tokens::text_3())
                        .nowrap(),
                ),
        )
        .child(
            text(act)
                .font(body(m.px(17.0), 700.0))
                .color(tokens::text_2())
                .nowrap(),
        );
    focus_ring(m, input, r, c.zone == Zone::Sing)
}

/// The interface: `Picker fill`, with the arrows at the row's ends.
fn iface_row(m: StageMetrics, input: &InputState, c: &Chooser) -> El {
    let list = c.eligible();
    let at = list
        .iter()
        .position(|d| Some(&d.id) == c.device.as_ref())
        .unwrap_or(0);
    let adjusting = c.adjusting.is_some();
    let arrow = |glyph: &'static str, by: i32| {
        motion::leaning(m, step(m, glyph, false, adjusting), "mic_iface", by)
            .cursor(Cursor::Pointer)
            .on_press(move |a: &mut EncoreApp| {
                if let Some(c) = chooser(a) {
                    c.zone = Zone::Iface;
                    if c.adjusting.is_none() {
                        c.adjusting = c.device.clone();
                    }
                    c.step_device(by);
                }
            })
    };
    let name = list.get(at).map(|d| device_name(d)).unwrap_or_default();
    let draw = |s: &str| {
        text(s)
            .font(display_tracked(m.px(21.0), 800.0, -0.02))
            .color(tokens::ivory())
            .nowrap()
            .truncate()
    };
    let name = motion::turning_to(
        m,
        "mic_iface",
        at as f32,
        Some(list.len()),
        name,
        28.0,
        draw,
    );
    let mut picker = row()
        .w(m.px(INNER_W - 40.0))
        .center_y()
        .gap(m.px(10.0))
        .child(arrow("back", -1))
        .child(
            col()
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(0.0)
                .items_center()
                .gap(m.px(6.0))
                .child(name)
                .child(option_dots(m, list.len(), at, adjusting)),
        )
        .child(arrow("forward", 1));
    if adjusting {
        picker = picker
            .radius(R_PILL)
            .outline(m.px(3.0), m.px(6.0), tokens::ivory());
    }
    let r = row()
        .w_full()
        .min_h(m.px(80.0))
        .px(m.px(20.0))
        .pt(m.px(12.0))
        .pb(m.px(12.0))
        .radius(m.px(R_L))
        .fill(tokens::raised())
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|a: &mut EncoreApp| {
            if let Some(c) = chooser(a) {
                c.zone = Zone::Iface;
                if c.adjusting.is_none() {
                    c.adjusting = c.device.clone();
                }
            }
        })
        .child(picker);
    if adjusting && input.show_focus_ring() {
        r.focus_outline(m.px(3.0), m.px(3.0), tokens::text_3())
    } else {
        focus_ring(m, input, r, c.zone == Zone::Iface)
    }
}

fn tile(
    m: StageMetrics,
    input: &InputState,
    c: &Chooser,
    dev: &AudioDeviceInfo,
    ch: u32,
    w: f32,
    wide: bool,
) -> El {
    let used = c.taken(&dev.id, ch).is_some();
    let on = ch == c.channel;
    let lit = c.found.as_ref().is_some_and(|(_, f)| *f == ch);
    let level = c
        .levels
        .get(&(dev.id.clone(), ch))
        .copied()
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    let (fill, fg) = if on {
        (tokens::ivory(), tokens::ink())
    } else if used {
        (tokens::raised(), tokens::text_off())
    } else {
        (
            if lit {
                tokens::raised_2()
            } else {
                tokens::raised()
            },
            tokens::text_2(),
        )
    };
    let pad = if wide { 28.0 } else { 16.0 };
    let bar_w = w - 2.0 * pad;
    let mut fill_bar = el().size(m.px(bar_w * level), m.px(8.0)).radius(R_PILL);
    fill_bar = if used {
        fill_bar.fill(tokens::text_off())
    } else {
        fill_bar.linear_gradient(
            FRAC_PI_2,
            [(0.0, tokens::accent()), (1.0, tokens::accent_bright())],
        )
    };
    if !on && !used && level > 0.0 {
        fill_bar = fill_bar.shadow(0.0, m.px(12.0), hexa("#ff401e", 0.45));
    }
    let track = el()
        .size(m.px(bar_w), m.px(8.0))
        .radius(R_PILL)
        .fill(if on {
            hexa(tokens::INK_HEX, 0.14)
        } else {
            hexa("#f4efe6", 0.08)
        })
        .opacity(if used { 0.6 } else { 1.0 })
        .child(fill_bar);
    let label = if wide {
        format!("Input {ch}")
    } else {
        ch.to_string()
    };
    let t = col()
        .key(format!("input_{ch}"))
        .size(m.px(w), m.px(TILE_H))
        .radius(m.px(R_L))
        .fill(fill)
        .center()
        .gap(m.px(12.0))
        .child(
            text(label)
                .font(tnum(lh(
                    display_tracked(m.px(if wide { 24.0 } else { 26.0 }), 800.0, -0.02),
                    1.0,
                )))
                .color(fg)
                .nowrap(),
        )
        .child(track);
    let t = if used {
        t.on_mouse_enter(move |a: &mut EncoreApp| {
            if let Some(c) = chooser(a) {
                c.tip = Some(ch);
            }
        })
    } else {
        t.cursor(Cursor::Pointer)
            .on_mouse_enter(|a: &mut EncoreApp| {
                if let Some(c) = chooser(a) {
                    c.tip = None;
                }
            })
            .on_press(move |a: &mut EncoreApp| {
                if let Some(c) = chooser(a) {
                    c.channel = ch;
                    c.zone = Zone::Grid;
                    c.adjusting = None;
                    c.reveal();
                }
            })
    };
    focus_ring(m, input, t, on && c.zone == Zone::Grid).in_place()
}

fn tiles(m: StageMetrics, input: &InputState, c: &Chooser, dev: &AudioDeviceInfo) -> El {
    let n = inputs(dev);
    let (columns, rows) = layout(n);
    let scrolls = rows > 2;
    let w = if scrolls { INNER_W - 22.0 } else { INNER_W };
    let tw = (w - TILE_GAP * (columns - 1) as f32) / columns as f32;
    let content = rows as f32 * (TILE_H + TILE_GAP) - TILE_GAP;
    let view = if scrolls { TILES_VIEW } else { content };
    // The box leaves 6 px round the tiles for the ring
    let mut frame = el()
        .size(m.px(w + 12.0), m.px(view + 12.0))
        .absolute(m.px(-6.0), m.px(-6.0));
    if scrolls {
        frame = frame.clip_rounded(0.0).key("input_tiles").on_wheel(
            move |a: &mut EncoreApp, e: rune::WheelEvent, _tx| {
                if let Some(c) = chooser(a).filter(|_| e.phase != GesturePhase::Ended) {
                    c.scroll = (c.scroll - e.dy / m.scale).clamp(0.0, content - view);
                }
                true
            },
        );
    }
    let mut tip = None;
    for ch in 1..=n {
        let (x, y) = (
            ((ch - 1) % columns) as f32 * (tw + TILE_GAP),
            ((ch - 1) / columns) as f32 * (TILE_H + TILE_GAP) - c.scroll,
        );
        if y + TILE_H < -6.0 || y > view + 6.0 {
            continue;
        }
        frame = frame.child(
            tile(m, input, c, dev, ch, tw, columns <= 4).absolute(m.px(x + 6.0), m.px(y + 6.0)),
        );
        if let Some(mic) = c
            .taken(&dev.id, ch)
            .filter(|_| c.tip == Some(ch) && !input.show_focus_ring())
        {
            let top = if scrolls && y < 60.0 {
                y + TILE_H + 8.0
            } else {
                y - 48.0
            };
            tip = Some(crate::design::pickers::emoji_tip(
                m,
                &format!("Used by Mic {}", mic.number),
                x + tw / 2.0,
                top,
            ));
        }
    }
    let mut out = el().size(m.px(INNER_W), m.px(view)).child(frame);
    if scrolls {
        out = out.child(
            el().size(m.px(6.0), m.px(view))
                .absolute(m.px(INNER_W - 6.0), 0.0)
                .radius(R_PILL)
                .fill(tokens::raised())
                .child(
                    el().size(m.px(6.0), m.px(view * view / content))
                        .absolute(0.0, m.px(view * c.scroll / content))
                        .radius(R_PILL)
                        .fill(tokens::line()),
                ),
        );
    }
    if let Some(t) = tip {
        out = out.child(t);
    }
    out
}

fn chooser_el(m: StageMetrics, input: &InputState, c: &Chooser, now: f64, still: bool) -> El {
    let title = if c.target.is_some() {
        "Change input"
    } else {
        "Add a mic"
    };
    let font = body(m.px(22.0), 500.0);
    let Some(dev) = c.current() else {
        return card(
            m,
            title,
            "No free inputs. Plug in a mic and it shows up here.",
            font,
            tokens::text_3(),
        )
        .child(row().w_full().justify_end().pt(m.px(16.0)).child(
            ringed_button(m, input, "Close", ButtonKind::Primary, None, true).on_press(close),
        ));
    };
    let rule = || {
        el().grow(1.0)
            .flex_basis(0.0)
            .h(m.px(2.0))
            .radius(m.px(1.0))
            .fill(tokens::rule())
    };
    let on = c.zone == Zone::Buttons;
    let save = button(
        m,
        if c.target.is_some() {
            "Use this input"
        } else {
            "Add mic"
        },
        ButtonKind::Primary,
        ButtonSize::L,
        None,
    );
    let save = motion::gives(save, "mic_save", on);
    card(
        m,
        title,
        "Choose the interface and input your mic is plugged into.",
        font,
        tokens::text_3(),
    )
    .child(sing_row(m, input, c, now, still))
    .child(
        row()
            .w_full()
            .my(m.px(8.0))
            .center_y()
            .gap(m.px(18.0))
            .child(rule())
            .child(
                text("or choose the input yourself")
                    .font(lh(body(m.px(17.0), 600.0), 1.5))
                    .color(tokens::text_4())
                    .nowrap(),
            )
            .child(rule()),
    )
    .child(iface_row(m, input, c))
    .child(tiles(m, input, c, dev))
    .child(
        row()
            .w_full()
            .justify_end()
            .pt(m.px(8.0))
            .child(focus_ring(m, input, save, on).on_press(save_input)),
    )
}

fn calibrate_el(
    m: StageMetrics,
    input: &InputState,
    c: &Calibrate,
    mics: &[Mic],
    levels: &HashMap<u32, f32>,
    now: f64,
) -> El {
    let green = hex("#2fbf8f");
    let amber = hex("#ffc23d");
    let sub = match c.step {
        Step::Prep => "Hold every mic close to a speaker. The app plays 8 clicks, which takes about 10 seconds.",
        Step::Measuring => "Listening… keep the mics close to the speaker.",
        Step::Results => "Each interface’s delay, measured from the speaker to the mic.",
    };
    let mut p = card(
        m,
        "Calibrate latency",
        sub,
        body(m.px(22.0), 700.0),
        tokens::text_2(),
    );
    if c.step != Step::Prep {
        let mut beats = row()
            .w_full()
            .justify_center()
            .gap(m.px(14.0))
            .py(m.px(8.0));
        for i in 0..8 {
            let on = i < c.clicks;
            let pulse =
                on && i + 1 == c.clicks && c.step == Step::Measuring && now - c.pulse_at < PULSE_S;
            beats = beats.child(
                el().size(m.px(22.0), m.px(22.0))
                    .radius(R_PILL)
                    .fill(if on {
                        tokens::ivory()
                    } else {
                        tokens::raised_2()
                    })
                    .scale(if pulse { 1.5 } else { 1.0 }),
            );
        }
        p = p.child(beats);
    }
    let big = body(m.px(23.0), 800.0);
    let mut rows = col().w_full().gap(m.px(12.0));
    for (id, name, on) in interfaces(mics) {
        let mut tags = row().w(m.px(200.0)).gap(m.px(6.0));
        for mic in &on {
            tags = tags.child(mic_tag(m, mic, 36.0));
        }
        let mut r = row()
            .w_full()
            .h(m.px(84.0))
            .px(m.px(24.0))
            .gap(m.px(20.0))
            .radius(m.px(24.0))
            .fill(tokens::raised())
            .center_y()
            .child(
                text(name)
                    .w(m.px(300.0))
                    .font(big)
                    .color(tokens::ivory())
                    .nowrap()
                    .truncate(),
            )
            .child(tags)
            .child(el().grow(1.0));
        r = match c.step {
            Step::Prep => {
                let level = on
                    .iter()
                    .filter_map(|mic| levels.get(&mic.number))
                    .copied()
                    .fold(0.0, f32::max);
                r.child(level_bar(m, Some(300.0), 12.0, level, tokens::ivory()))
            }
            Step::Measuring => {
                let mut dots = row().gap(m.px(8.0));
                for heard in c.heard.get(&id).into_iter().flatten() {
                    let d = el().size(m.px(16.0), m.px(16.0)).radius(R_PILL);
                    dots = dots.child(if *heard {
                        d.fill(green)
                    } else {
                        d.fill(tokens::raised_2()).border(m.px(2.0), amber)
                    });
                }
                r.child(dots)
            }
            Step::Results => match c.results.get(&id).filter(|x| x.good) {
                Some(x) => {
                    let ms = x.median_ms.unwrap_or(0);
                    let mut side = col().items_end().gap(m.px(4.0)).child(
                        row()
                            .center_y()
                            .gap(m.px(10.0))
                            .child(crate::design::kit::icon_stroke(
                                "check",
                                m.px(26.0),
                                green,
                                2.6,
                            ))
                            .child(
                                text(format!("{ms} ms · Looks good"))
                                    .font(big)
                                    .color(green)
                                    .nowrap(),
                            ),
                    );
                    if ms > ECHO_LIKELY_MS {
                        side = side.child(
                            text("Echo likely through the speakers")
                                .font(lh(body(m.px(19.0), 500.0), 1.5))
                                .color(tokens::text_3())
                                .nowrap(),
                        );
                    }
                    r.child(side)
                }
                None => r.child(
                    col()
                        .items_end()
                        .child(
                            text("Didn’t hear the clicks clearly. Move the mic")
                                .font(lh(body(m.px(19.0), 700.0), 1.25))
                                .color(amber)
                                .nowrap(),
                        )
                        .child(
                            text("closer to the speaker.")
                                .font(lh(body(m.px(19.0), 700.0), 1.25))
                                .color(amber)
                                .nowrap(),
                        ),
                ),
            },
        };
        rows = rows.child(r);
    }
    p = p.child(rows);
    let big_button = |label: &str, primary: bool, on: bool| {
        let (bg, fg) = if primary {
            (tokens::ivory(), tokens::ink())
        } else {
            (tokens::raised_2(), tokens::ivory())
        };
        focus_ring(
            m,
            input,
            row()
                .flex_basis(0.0)
                .grow(1.0)
                .h(m.px(84.0))
                .radius(m.px(24.0))
                .fill(bg)
                .center()
                .cursor(Cursor::Pointer)
                .child(text(label).font(body(m.px(26.0), 800.0)).color(fg).nowrap()),
            on,
        )
    };
    let good = c.results.values().any(|r| r.good);
    let mut buttons = row().w_full().gap(m.px(16.0)).mt(m.px(16.0));
    match c.step {
        Step::Prep => {
            buttons = buttons.child(big_button("Start", true, true).on_press(start_calibration))
        }
        Step::Results => {
            if good {
                buttons =
                    buttons.child(big_button("Save", true, c.on_save).on_press(save_calibration));
            }
            buttons = buttons
                .child(big_button("Try again", !good, !c.on_save).on_press(start_calibration));
        }
        Step::Measuring => return p,
    }
    p.child(buttons)
}

pub fn render(m: StageMetrics, assets: &AssetBank, app: &EncoreApp) -> Option<El> {
    let input = &app.input;
    match app.mic_setup.as_ref()? {
        MicSetup::Chooser(c) => {
            let still =
                crate::screens::main_menu::frozen_for_tests() || app.backend.settings.reduce_motion;
            Some(overlay(
                m,
                assets,
                false,
                chooser_el(m, input, c, app.last_t, still),
                close,
            ))
        }
        MicSetup::Calibrate(c) => {
            let st = &app.settings_ui;
            let mut hints = row().h(m.px(30.0)).gap(m.px(28.0)).center_y();
            let label = match c.step {
                Step::Prep => Some("Start"),
                Step::Measuring => None,
                Step::Results if c.on_save => Some("Save"),
                Step::Results => Some("Try again"),
            };
            if let Some(l) = label {
                hints = hints.child(hint_el(m, input, &["confirm"], l, false));
            }
            hints = hints.child(hint_el(
                m,
                input,
                &["back"],
                if c.step == Step::Measuring {
                    "Cancel"
                } else {
                    "Close"
                },
                false,
            ));
            Some(
                el().w_full()
                    .h_full()
                    .absolute(0.0, 0.0)
                    .child(overlay(
                        m,
                        assets,
                        false,
                        calibrate_el(m, input, c, &st.mics, &st.levels, app.last_t),
                        close,
                    ))
                    .child(hints.absolute(
                        m.px(96.0),
                        m.px(crate::design::stage::stage_h() - 44.0 - 30.0),
                    )),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_share_the_rows_evenly() {
        assert_eq!(layout(1), (1, 1));
        assert_eq!(layout(8), (8, 1));
        assert_eq!(layout(12), (6, 2));
        assert_eq!(layout(18), (6, 3));
    }

    #[test]
    fn the_grid_steps_over_taken_inputs_and_leaves_at_its_edges() {
        let free = [1, 3, 4, 7, 8];
        assert_eq!(move_grid(1, Direction::Right, 8, &free, 4), Ok(3));
        assert_eq!(move_grid(1, Direction::Left, 8, &free, 4), Ok(1));
        assert_eq!(move_grid(3, Direction::Down, 8, &free, 4), Ok(7));
        assert_eq!(move_grid(3, Direction::Up, 8, &free, 4), Err(Direction::Up));
        assert_eq!(
            move_grid(7, Direction::Down, 8, &free, 4),
            Err(Direction::Down)
        );
    }
}
