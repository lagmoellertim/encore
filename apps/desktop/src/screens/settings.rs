//! Settings: the sections, a mic's own page, and the rows and controls they are made of. Px at 1920×1080.

use crate::app::EncoreApp;
use crate::backend::commands::library::LibraryFolderInfo;
use crate::backend::commands::picker::PickerPlaceKind;
use crate::backend::mics::{Mic, MicColor, MicStatus};
use crate::backend::window::Placing;
use crate::design::assets::AssetBank;
use crate::design::dialog;
use crate::design::kit::{
    hint_el, icon, icon_stroke, next_value, option_dots, pull, screen_frame, slider_track,
    stage_shell,
};
use crate::design::kit::{FocusRing, MouseEnter};
use crate::design::motion;
use crate::design::stage::{stage_w, StageMetrics};
use crate::design::tokens::{
    self, body, display_tracked, hex, hexa, lh, mic_color, overline, R_CARD, R_L, R_PILL, R_XL,
};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::file_picker::{self, Ask};
use crate::screens::mic_setup;
use crate::screens::plugins_section::{self, PluginsState};
use crate::screens::vocal_splitting::{self, Vocal};
use crate::screens::{about_cards, update_row};
use crate::shell::{ShellAction, ToastKind};
use encore_store::{LaneMode, SettingsPatch};
use rune::{col, el, row, text, Cursor, El};
use std::collections::HashMap;
use std::rc::Rc;

pub const MICS: usize = 0;
pub const AUDIO: usize = 1;
pub const VOCALS: usize = 2;
pub const GAMEPLAY: usize = 3;
pub const DISPLAY: usize = 4;
pub const LIBRARY: usize = 5;
pub const PLUGINS: usize = 6;
pub const ABOUT: usize = 7;

/// The rows' column between the sections and the help.
pub fn rows_w() -> f32 {
    (stage_w() - 192.0 - 320.0 - 400.0 - 80.0).min(960.0) - 12.0
}

/// `SECTIONS`: label, icon, help.
const SECTIONS: [(&str, &str, &str); 8] = [
    (
        "Mics",
        "mic",
        "Your mics: add them, set their color and level, and calibrate their latency.",
    ),
    (
        "Audio",
        "speaker",
        "How loud the music, the singers and the menu sounds are.",
    ),
    (
        "Vocal splitting",
        "split",
        "Splits each song into the singer and the music, so every song gets a guide vocal you can turn down.",
    ),
    (
        "Gameplay",
        "star",
        "Lanes and the messages you see while singing.",
    ),
    ("Display", "display", "Music videos, the window and motion."),
    (
        "Library",
        "folder",
        "The folders your songs come from. The app's default folder is ~/Music/Encore.",
    ),
    (
        "Plugins",
        "plug",
        "Programs that add to the app. Install them from a zip, then turn them on.",
    ),
    (
        "About",
        "info",
        "The app's version, what's new, and the people and software behind Encore.",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Zone {
    Nav,
    #[default]
    Rows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Slider,
    Picker,
    Toggle,
    Action,
    Open,
    Folder,
}

pub struct RowInfo {
    pub label: String,
    pub help: String,
    pub kind: Kind,
}

impl RowInfo {
    pub fn new(label: impl Into<String>, help: impl Into<String>, kind: Kind) -> Self {
        Self {
            label: label.into(),
            help: help.into(),
            kind,
        }
    }
}

/// The value being adjusted (`useValueEdit`) and what it was, for Back.
#[derive(Debug, Clone, PartialEq)]
pub enum Adjust {
    Color(MicColor),
    Gain(f64),
    Latency(i64),
    Music(f32),
    Preview(f32),
    Singers(f32),
    Ui(f32),
    Lanes(LaneMode),
    Window(Placing),
}

/// Settings' own state; the session memory (`sessionSelectedSection`, `sessionZone`, `sessionRowMemory`) lives on.
#[derive(Default)]
pub struct SettingsState {
    pub open: bool,
    pub section: usize,
    pub zone: Zone,
    rows_mem: [usize; 8],
    pub active_mic: Option<u32>,
    pub adjusting: Option<Adjust>,
    pub mics: Vec<Mic>,
    pub folders: Vec<LibraryFolderInfo>,
    /// Live level of every mic (meterLevel, 0..1), by number, while the Mics section is open.
    pub levels: HashMap<u32, f32>,
    pub lease: Option<crate::backend::LevelLease>,
    pub plugins: PluginsState,
    /// What vocal splitting is doing (`stems_overview`).
    pub stems: Option<crate::backend::commands::stems::StemsOverview>,
    /// The Vocal splitting section, while it is the one shown.
    pub vocal: Option<Vocal>,
    /// A row to scroll to: its scroller's key and its own.
    pub reveal: Option<(String, String)>,
    /// The scroller of the last one.
    pub revealed_in: String,
    shown: String,
}

impl SettingsState {
    /// Everything a move can change here.
    pub fn mark(&self) -> String {
        let mics = self.mics.iter().map(|m| (m.gain, m.latency_ms, m.color));
        let mics: Vec<_> = mics.collect();
        let place = (self.section, self.zone, self.rows_mem, self.active_mic);
        let vocal = self.vocal.as_ref().map(Vocal::mark);
        let plugins = self.plugins.mark();
        format!(
            "{place:?} {:?} {mics:?} {vocal:?} {plugins}",
            self.adjusting
        )
    }

    /// Left and Right change a value now.
    pub fn adjusts(&self) -> bool {
        self.adjusting.is_some()
            || self.plugins.adjusting.is_some()
            || self.vocal.as_ref().is_some_and(Vocal::adjusts)
    }

    pub fn row(&self) -> usize {
        if self.section == PLUGINS && self.plugins.page.is_some() {
            return self.plugins.page_row;
        }
        self.rows_mem[self.section]
    }

    /// The rows' scroller: a new one, from the top, for every section and page.
    fn scroller(&self) -> String {
        format!(
            "settings_{}_{:?}_{:?}",
            self.section, self.active_mic, self.plugins.page
        )
    }
}

// ------------------------------------------------------------------------------------------------- data

/// Called every frame: reads the mics and folders when Settings opens, listens to the mics while Mics is open,
/// and lets go of them when Settings closes. Whether what is shown changed.
pub fn poll(app: &mut EncoreApp) -> bool {
    let on = matches!(app.shell.route, crate::shell::ScreenRoute::Settings { .. });
    if on && !app.settings_ui.open {
        app.settings_ui.open = true;
        refresh(app);
    } else if !on && app.settings_ui.open {
        app.settings_ui.open = false;
        app.settings_ui.vocal = None;
        app.settings_ui.adjusting = None;
        if let Some(l) = app.settings_ui.lease.take() {
            app.backend.release_levels(l);
        }
    }
    let mut changed = false;
    if on {
        let vocals = app.settings_ui.section == VOCALS;
        if vocals != app.settings_ui.vocal.is_some() {
            show_vocals(app);
            changed = true;
        }
        // Moving to a row brings it into view; hovering and the mouse never scroll
        let (scroller, row) = vocal_splitting::place(app)
            .unwrap_or_else(|| (app.settings_ui.scroller(), app.settings_ui.row()));
        let st = &mut app.settings_ui;
        let at = format!("{scroller} {:?} {row}", st.zone);
        if st.shown != at {
            st.shown = at;
            if st.zone == Zone::Rows && app.input.show_focus_ring() {
                st.reveal = Some((scroller, format!("set_row_{row}")));
            }
        }
        let want = app.settings_ui.section == MICS;
        if want && app.settings_ui.lease.is_none() {
            app.settings_ui.lease = app.backend.listen_levels();
        } else if !want {
            if let Some(l) = app.settings_ui.lease.take() {
                app.backend.release_levels(l);
            }
        }
    }
    changed
}

/// Opens the Vocal splitting page when that is the section, and closes it when another is.
fn show_vocals(app: &mut EncoreApp) {
    app.settings_ui.vocal = None;
    if app.settings_ui.section == VOCALS {
        vocal_splitting::open(app);
    }
}

pub fn on_mics(app: &mut EncoreApp, mics: Vec<Mic>) {
    let st = &mut app.settings_ui;
    st.mics = mics;
    if st
        .active_mic
        .is_some_and(|n| !st.mics.iter().any(|m| m.number == n))
    {
        st.active_mic = None;
    }
}

pub fn refresh(app: &mut EncoreApp) {
    let mics = app.backend.settings_mics();
    on_mics(app, mics);
    app.settings_ui.folders = app.backend.settings_folders();
    plugins_section::refresh(app);
    vocal_splitting::load(app);
    let st = &mut app.settings_ui;
    if st.folders.is_empty() {
        st.rows_mem[LIBRARY] = 0;
    }
}

/// A mic's level from a `MicLevels` sample, as the meters draw it (meterLevel: −50 dB to −6 dB).
pub fn on_level(app: &mut EncoreApp, number: u32, rms: f32) {
    app.settings_ui.levels.insert(number, meter(rms));
}

/// `meterLevel`: −50 dB to −6 dB.
pub fn meter(rms: f32) -> f32 {
    if rms > 0.0 {
        ((20.0 * rms.log10() + 50.0) / 44.0).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Focuses a row of the mic list.
pub fn focus_mic_row(app: &mut EncoreApp, r: usize) {
    app.settings_ui.zone = Zone::Rows;
    app.settings_ui.rows_mem[MICS] = r;
}

fn color_key(c: MicColor) -> String {
    let dbg = format!("{c:?}");
    let mut out = String::new();
    for (i, ch) in dbg.chars().enumerate() {
        if ch.is_uppercase() && i > 0 {
            out.push('-');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

/// `micColorName`: "Cyan", "Light blue".
fn color_name(c: MicColor) -> String {
    let k = color_key(c).replace('-', " ");
    let mut ch = k.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
        None => k,
    }
}

fn pct(v: f32) -> i32 {
    (v * 100.0).round() as i32
}

/// `formatFolderPath`: the home folder as ~, a long parent shortened ("~/Projects/…/").
fn folder_path(raw: &str) -> (String, String) {
    let mut p = raw.to_string();
    for pre in ["/Users/", "/home/"] {
        if let Some(rest) = p.strip_prefix(pre) {
            let tail = rest.find('/').map(|i| &rest[i..]).unwrap_or("");
            p = format!("~{tail}");
            break;
        }
    }
    let sep = if p.contains('\\') { '\\' } else { '/' };
    let Some(k) = p.rfind(sep) else {
        return (String::new(), p);
    };
    let mut parent = p[..=k].to_string();
    let name = p[k + 1..].to_string();
    if parent.chars().count() > 28 {
        let abs = parent.starts_with(sep);
        let parts: Vec<&str> = parent.split(sep).filter(|s| !s.is_empty()).collect();
        let s = sep.to_string();
        if parts.len() >= 2 {
            let head = format!(
                "{}{}",
                if abs { s.as_str() } else { "" },
                parts[..2].join(&s)
            );
            parent = if head.chars().count() < 24 {
                format!("{head}{sep}…{sep}")
            } else {
                format!("{}…{sep}", head.chars().take(18).collect::<String>())
            };
        } else {
            parent = format!("{}…{sep}", parent.chars().take(18).collect::<String>());
        }
    }
    (parent, name)
}

/// `displayPath`: the whole path, with the home folder as ~.
fn display_path(raw: &str) -> String {
    for pre in ["/Users/", "/home/"] {
        if let Some(rest) = raw.strip_prefix(pre) {
            return format!("~{}", rest.find('/').map(|i| &rest[i..]).unwrap_or(""));
        }
    }
    raw.to_string()
}

fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The Audio rows in order.
#[derive(Clone, Copy)]
enum AudioRow {
    Music,
    Preview,
    Singers,
    Ui,
}

const AUDIO_ROWS: [AudioRow; 4] = [
    AudioRow::Music,
    AudioRow::Preview,
    AudioRow::Singers,
    AudioRow::Ui,
];

/// About's cards. The Updates row stands before them, and is focusable when it has an action.
const ABOUT_ROWS: [(&str, &str); 3] = [
    (
        "What's new",
        "What changed in each version of Encore, newest first.",
    ),
    (
        "Credits",
        "The people who made Encore and helped along the way.",
    ),
    (
        "Licences",
        "Encore is free software. These are the licences of the software it is built with.",
    ),
];

fn section_rows(app: &EncoreApp, sec: usize) -> Vec<RowInfo> {
    let st = &app.settings_ui;
    match sec {
        MICS => {
            if let Some(m) = st.active_mic.and_then(|n| st.mics.iter().find(|m| m.number == n)) {
                let echo = m.calibrated && m.latency_ms > 40;
                let dname = if m.device_name.is_empty() { "Interface" } else { m.device_name.as_str() };
                vec![
                    RowInfo::new("Input", "The interface and input this mic is plugged into.", Kind::Open),
                    RowInfo::new("Color", "Pick the color of the ring on this mic.", Kind::Picker),
                    RowInfo::new(
                        "Input level",
                        "How loud this mic is, for scoring and through the speakers. Raise it if this mic barely moves the meter when you sing.",
                        Kind::Slider,
                    ),
                    RowInfo::new(
                        "Latency",
                        format!(
                            "{}Set by Calibrate latency. Change it only if your singing still shows up early or late. Shared by every mic on {dname}.",
                            if echo {
                                format!("At {} ms you'll hear yourself late through the speakers, like an echo. A wired mic or a faster output is quicker; turning Singers down helps too. ", m.latency_ms)
                            } else {
                                String::new()
                            }
                        ),
                        Kind::Picker,
                    ),
                    RowInfo::new("Remove mic", "The input becomes free again.", Kind::Action),
                ]
            } else {
                let mut v: Vec<RowInfo> = st
                    .mics
                    .iter()
                    .map(|m| {
                        RowInfo::new(
                            format!("Mic {}", m.number),
                            format!(
                                "{}, input {}. Open it to change its color, level or latency.{}",
                                m.device_name,
                                m.channel,
                                if m.status == MicStatus::NeedsIdentifying { " It needs identifying: open it and choose its input." } else { "" }
                            ),
                            Kind::Open,
                        )
                    })
                    .collect();
                v.push(RowInfo::new("Add a mic", "Choose a free input, or sing into the mic to find it.", Kind::Open));
                v.push(RowInfo::new(
                    "Calibrate latency",
                    "Measure how late every mic hears the music, so your singing lines up. Takes about 10 seconds.",
                    Kind::Action,
                ));
                v
            }
        }
        AUDIO => AUDIO_ROWS
            .into_iter()
            .map(|r| match r {
                AudioRow::Music => RowInfo::new("Music volume", "How loud the song plays. The guide vocal is set in the pause menu.", Kind::Slider),
                AudioRow::Preview => RowInfo::new(
                    "Choosing a song",
                    "How loud songs play while you choose one, in the Library and on Get Ready. Quieter than singing at first, so a song starts gently. At 100% as loud as while singing.",
                    Kind::Slider,
                ),
                AudioRow::Singers => RowInfo::new(
                    "Singers",
                    "How loud the mics are through the speakers while you sing. 0 turns them off. Each mic's Input level sets it apart from the others.",
                    Kind::Slider,
                ),
                AudioRow::Ui => RowInfo::new("UI sounds", "Sounds when you move around and choose.", Kind::Slider),
            })
            .collect(),
        // The page has rows of its own; here it only counts that there are some
        VOCALS => vec![RowInfo::new(SECTIONS[VOCALS].0, SECTIONS[VOCALS].2, Kind::Open)],
        GAMEPLAY => vec![
            RowInfo::new("Lanes", "One lane per part of the song, or one per mic.", Kind::Picker),
            RowInfo::new("Line rating messages", "Good, Great! and Perfect! after each line.", Kind::Toggle),
        ],
        DISPLAY => vec![
            RowInfo::new("Music videos", "Play a song's video behind the lyrics when it has one.", Kind::Toggle),
            RowInfo::new(
                "Window mode",
                if cfg!(target_os = "macos") {
                    "Fullscreen has its own space. Borderless covers the whole display, notch included."
                } else {
                    "Fullscreen covers the whole display, without borders."
                },
                Kind::Picker,
            ),
            RowInfo::new("Reduce motion", "Fewer animations and no zooming focus.", Kind::Toggle),
        ],
        LIBRARY => {
            let key = app.input.glyph_is_key();
            let mut v: Vec<RowInfo> = st
                .folders
                .iter()
                .map(|f| {
                    let (parent, name) = folder_path(&f.path);
                    RowInfo::new(
                        format!("{parent}{name}"),
                        format!("{} songs. {}", thousands(f.song_count), if key { "Press F to remove the folder." } else { "Press X to remove the folder." }),
                        Kind::Folder,
                    )
                })
                .collect();
            v.push(RowInfo::new("Add folder", "Pick a folder with UltraStar songs. Its subfolders are included.", Kind::Action));
            v.push(RowInfo::new("Rescan library", "Look for songs added, changed or removed in your folders.", Kind::Action));
            v
        }
        PLUGINS => plugins_section::rows(&st.plugins),
        _ => {
            let update = update_row::of(app);
            let update = update.action.map(|_| RowInfo::new(update.label, update.help, Kind::Action));
            update.into_iter().chain(ABOUT_ROWS.iter().map(|(l, h)| RowInfo::new(*l, *h, Kind::Open))).collect()
        }
    }
}

fn is_value_row(app: &EncoreApp, row: usize) -> bool {
    let st = &app.settings_ui;
    match st.section {
        MICS if st.active_mic.is_some() => (1..=3).contains(&row),
        AUDIO => true,
        GAMEPLAY => row == 0,
        DISPLAY => row == 1,
        _ => false,
    }
}

fn active_mic(app: &EncoreApp) -> Option<Mic> {
    let st = &app.settings_ui;
    st.active_mic
        .and_then(|n| st.mics.iter().find(|m| m.number == n).cloned())
}

// ------------------------------------------------------------------------------------------------- actions

fn set_section(app: &mut EncoreApp, sec: usize) {
    let st = &mut app.settings_ui;
    st.section = sec.min(SECTIONS.len() - 1);
    st.active_mic = None;
    st.adjusting = None;
    st.plugins.page = None;
    st.plugins.adjusting = None;
    show_vocals(app);
}

/// Focuses a row, as a click on it does.
pub fn focus_row(app: &mut EncoreApp, r: usize) {
    app.settings_ui.zone = Zone::Rows;
    set_row(app, r);
}

pub fn set_plugin_row(app: &mut EncoreApp, r: usize) {
    app.settings_ui.rows_mem[PLUGINS] = r;
}

fn set_row(app: &mut EncoreApp, r: usize) {
    let st = &mut app.settings_ui;
    if st.section == PLUGINS {
        // Another row starts at its first chip and ends an adjusting, keeping the value
        if st.row() != r {
            st.plugins.chip = 0;
            st.plugins.adjusting = None;
        }
        if st.plugins.page.is_some() {
            st.plugins.page_row = r;
            return;
        }
    }
    st.rows_mem[st.section] = r;
}

fn save(app: &mut EncoreApp, patch: SettingsPatch) {
    let sfx = patch.ui_sfx_volume.is_some();
    app.backend.settings_patch(patch);
    // The UI sounds slider is heard at its new volume
    if sfx {
        app.backend
            .play_ui_sound(encore_audio::UiSoundKind::Navigate);
    }
}

fn begin_adjust(app: &mut EncoreApp) {
    let row = app.settings_ui.row();
    let s = app.backend.settings.clone();
    let a = match app.settings_ui.section {
        MICS => active_mic(app).and_then(|m| match row {
            1 => Some(Adjust::Color(m.color)),
            2 => Some(Adjust::Gain(m.gain)),
            3 => Some(Adjust::Latency(m.latency_ms)),
            _ => None,
        }),
        AUDIO => match AUDIO_ROWS.get(row) {
            Some(AudioRow::Music) => Some(Adjust::Music(s.music_volume)),
            Some(AudioRow::Preview) => Some(Adjust::Preview(s.preview_volume)),
            Some(AudioRow::Singers) => Some(Adjust::Singers(s.voice_volume)),
            Some(AudioRow::Ui) => Some(Adjust::Ui(s.ui_sfx_volume)),
            _ => None,
        },
        GAMEPLAY if row == 0 => Some(Adjust::Lanes(s.lane_mode)),
        DISPLAY if row == 1 => Some(Adjust::Window(Placing::of(&s))),
        _ => None,
    };
    app.settings_ui.adjusting = a;
}

fn update_mic(app: &mut EncoreApp, f: impl FnOnce(&mut Mic)) {
    if let Some(n) = app.settings_ui.active_mic {
        if let Some(m) = app.settings_ui.mics.iter_mut().find(|m| m.number == n) {
            f(m);
        }
    }
}

fn set_mic_color(app: &mut EncoreApp, c: MicColor) {
    if let Some(m) = active_mic(app) {
        app.backend.settings_mic_color(m.number, c);
        update_mic(app, |m| m.color = c);
    }
}

fn set_mic_gain(app: &mut EncoreApp, g: f64) {
    if let Some(m) = active_mic(app) {
        app.backend.settings_mic_gain(m.number, g);
        update_mic(app, |m| m.gain = g);
    }
}

fn set_mic_latency(app: &mut EncoreApp, ms: i64) {
    if let Some(m) = active_mic(app) {
        app.backend
            .settings_mic_latency(&m.device_id, ms, m.calibrated);
        let dev = m.device_id.clone();
        for x in app
            .settings_ui
            .mics
            .iter_mut()
            .filter(|x| x.device_id == dev)
        {
            x.latency_ms = ms;
        }
    }
}

/// `changeValueInPlace`: Left and Right on the row being adjusted.
/// The adjusted value is at its end on the side of `delta`.
fn at_end(app: &EncoreApp, delta: i32) -> bool {
    let row = app.settings_ui.row();
    let end = |v: i32, min: i32, max: i32| if delta < 0 { v <= min } else { v >= max };
    match (app.settings_ui.section, row) {
        (MICS, 2) => end(slider_value(app, row), 10, 200),
        (MICS, 3) => active_mic(app).is_some_and(|m| end(m.latency_ms as i32, 0, 300)),
        (AUDIO, _) => end(slider_value(app, row), 0, 100),
        (DISPLAY, 1) => end(
            Placing::of(&app.backend.settings).index() as i32,
            0,
            Placing::ALL.len() as i32 - 1,
        ),
        _ => false,
    }
}

fn change_value(app: &mut EncoreApp, delta: i32) {
    if at_end(app, delta) {
        motion::stop(delta, app.last_t);
    }
    let row = app.settings_ui.row();
    let s = app.backend.settings.clone();
    let step = |v: f32| next_value(pct(v), delta, app.stride).clamp(0, 100) as f32 / 100.0;
    match app.settings_ui.section {
        MICS => {
            let Some(m) = active_mic(app) else { return };
            if row == 2 {
                let cur = (m.gain * 100.0).round() as i32;
                let next = next_value(cur, delta, app.stride).clamp(10, 200);
                if next != cur {
                    set_mic_gain(app, next as f64 / 100.0);
                }
            } else if row == 3 {
                let next = (m.latency_ms + delta as i64 * 5).clamp(0, 300);
                if next != m.latency_ms {
                    set_mic_latency(app, next);
                }
            }
        }
        AUDIO => match AUDIO_ROWS.get(row) {
            Some(AudioRow::Music) => save(
                app,
                SettingsPatch {
                    music_volume: Some(step(s.music_volume)),
                    ..Default::default()
                },
            ),
            Some(AudioRow::Preview) => save(
                app,
                SettingsPatch {
                    preview_volume: Some(step(s.preview_volume)),
                    ..Default::default()
                },
            ),
            Some(AudioRow::Singers) => save(
                app,
                SettingsPatch {
                    voice_volume: Some(step(s.voice_volume)),
                    ..Default::default()
                },
            ),
            Some(AudioRow::Ui) => save(
                app,
                SettingsPatch {
                    ui_sfx_volume: Some(step(s.ui_sfx_volume)),
                    ..Default::default()
                },
            ),
            _ => {}
        },
        GAMEPLAY if row == 0 => {
            let next = if s.lane_mode == LaneMode::Mic {
                LaneMode::Part
            } else {
                LaneMode::Mic
            };
            save(
                app,
                SettingsPatch {
                    lane_mode: Some(next),
                    ..Default::default()
                },
            );
        }
        DISPLAY if row == 1 => {
            // Windowed is on the left, no wrap: each change resizes the window.
            let was = Placing::of(&s);
            let next =
                (was.index() as i32 + delta.signum()).clamp(0, Placing::ALL.len() as i32 - 1);
            let next = Placing::ALL[next as usize];
            if next != was {
                save(app, next.patch());
            }
        }
        _ => {}
    }
}

fn revert(app: &mut EncoreApp, was: Adjust) {
    match was {
        Adjust::Color(c) => set_mic_color(app, c),
        Adjust::Gain(g) => set_mic_gain(app, g),
        Adjust::Latency(ms) => set_mic_latency(app, ms),
        Adjust::Music(v) => save(
            app,
            SettingsPatch {
                music_volume: Some(v),
                ..Default::default()
            },
        ),
        Adjust::Preview(v) => save(
            app,
            SettingsPatch {
                preview_volume: Some(v),
                ..Default::default()
            },
        ),
        Adjust::Singers(v) => save(
            app,
            SettingsPatch {
                voice_volume: Some(v),
                ..Default::default()
            },
        ),
        Adjust::Ui(v) => save(
            app,
            SettingsPatch {
                ui_sfx_volume: Some(v),
                ..Default::default()
            },
        ),
        Adjust::Lanes(v) => save(
            app,
            SettingsPatch {
                lane_mode: Some(v),
                ..Default::default()
            },
        ),
        Adjust::Window(v) => save(app, v.patch()),
    }
}

/// `moveColorGrid`: 12 columns, one row per shade; taken colours are stepped over.
fn move_color(app: &mut EncoreApp, dir: Direction) {
    let Some(m) = active_mic(app) else { return };
    let taken: Vec<MicColor> = app
        .settings_ui
        .mics
        .iter()
        .filter(|x| x.number != m.number)
        .map(|x| x.color)
        .collect();
    let pal = MicColor::PALETTE;
    let at = pal.iter().position(|c| *c == m.color).unwrap_or(0) as i32;
    let (dx, dy) = match dir {
        Direction::Left => (-1, 0),
        Direction::Right => (1, 0),
        Direction::Up => (0, -1),
        Direction::Down => (0, 1),
    };
    let cols = 12;
    let rows = (pal.len() as i32 + cols - 1) / cols;
    let (mut x, mut y) = (at % cols, at / cols);
    loop {
        x += dx;
        y += dy;
        if x < 0 || x >= cols || y < 0 || y >= rows {
            return;
        }
        let i = (y * cols + x) as usize;
        if i < pal.len() && !taken.contains(&pal[i]) {
            set_mic_color(app, pal[i]);
            return;
        }
    }
}

/// `handleAddFolder`: the file picker, then the folder and its songs.
pub fn add_folder(app: &mut EncoreApp) {
    file_picker::open(
        app,
        Ask {
            caller: "library",
            title: "Add a song folder",
            lead: "Choose the folder your songs are in. Encore finds the songs in it and in the folders inside it.",
            extension: None,
            choose_label: "Choose",
            empty_text: None,
            start_in: PickerPlaceKind::Music,
            done: Rc::new(|app, path| {
                let norm = |p: &str| p.trim_end_matches(['/', '\\']).to_lowercase();
                let path = path.to_string_lossy().into_owned();
                if app.settings_ui.folders.iter().any(|f| norm(&f.path) == norm(&path)) {
                    app.push_toast("That folder is already in your library.", ToastKind::Info);
                    return;
                }
                let count = app.settings_ui.folders.len();
                app.backend.work(
                    move |events, st| crate::backend::commands::library::add_library_folder(events, st, path).map(|_| ()),
                    move |app, res| match res {
                        Ok(()) => {
                            refresh(app);
                            app.reload_songs();
                            app.settings_ui.rows_mem[LIBRARY] = count + 1;
                        }
                        Err(e) => {
                            tracing::warn!("Couldn't add a folder: {e}");
                            app.push_toast("Couldn't add that folder.", ToastKind::Error);
                        }
                    },
                );
            }),
        },
    );
}

/// `handleConfirmRemoveFolder`, after its question.
fn ask_remove_folder(app: &mut EncoreApp, idx: usize) {
    let Some(f) = app.settings_ui.folders.get(idx) else {
        return;
    };
    let msg = format!(
        "Remove {}? Its {} songs leave the library. The files stay on disk.",
        display_path(&f.path),
        thousands(f.song_count)
    );
    let path = f.path.clone();
    dialog::confirm(app, msg, "Remove folder", move |app| {
        let path = path.clone();
        app.backend.work(
            move |events, st| {
                crate::backend::commands::library::remove_library_folder(events, st, path)
                    .map(|_| ())
            },
            move |app, res| match res {
                Ok(()) => {
                    refresh(app);
                    app.reload_songs();
                    app.settings_ui.rows_mem[LIBRARY] = idx.min(app.settings_ui.folders.len());
                }
                Err(e) => {
                    tracing::warn!("Couldn't remove a folder: {e}");
                    app.push_toast("Couldn't remove that folder.", ToastKind::Error);
                }
            },
        );
    });
}

/// `handleConfirmRemoveMic`, after its question.
fn ask_remove_mic(app: &mut EncoreApp, number: u32) {
    let msg = format!(
        "Remove Mic {number}? Its color and settings are lost; the input can be added again."
    );
    dialog::confirm(app, msg, "Remove mic", move |app| {
        let at = app
            .settings_ui
            .mics
            .iter()
            .position(|m| m.number == number)
            .unwrap_or(0);
        app.backend.work(
            move |_, st| crate::backend::commands::mics::mic_remove(st, number),
            move |app, res| match res {
                Ok(()) => {
                    app.settings_ui.active_mic = None;
                    refresh(app);
                    app.settings_ui.rows_mem[MICS] =
                        at.min(app.settings_ui.mics.len().saturating_sub(1));
                }
                Err(e) => tracing::warn!("Couldn't remove a mic: {e}"),
            },
        );
    });
}

fn confirm_row(app: &mut EncoreApp) {
    let row = app.settings_ui.row();
    if is_value_row(app, row) {
        begin_adjust(app);
        return;
    }
    let s = app.backend.settings.clone();
    match app.settings_ui.section {
        MICS => {
            let n = app.settings_ui.mics.len();
            if app.settings_ui.active_mic.is_none() {
                if row < n {
                    app.settings_ui.active_mic = Some(app.settings_ui.mics[row].number);
                    set_row(app, 0);
                } else if row == n {
                    mic_setup::open_chooser(app, None);
                } else {
                    mic_setup::open_calibrate(app);
                }
            } else if let Some(mic) = active_mic(app) {
                if row == 0 {
                    mic_setup::open_chooser(app, Some(mic));
                } else {
                    ask_remove_mic(app, mic.number);
                }
            }
        }
        GAMEPLAY if row == 1 => save(
            app,
            SettingsPatch {
                line_ratings: Some(!s.line_ratings),
                ..Default::default()
            },
        ),
        DISPLAY if row == 0 => save(
            app,
            SettingsPatch {
                video_default: Some(!s.video_default),
                ..Default::default()
            },
        ),
        DISPLAY if row == 2 => save(
            app,
            SettingsPatch {
                reduce_motion: Some(!s.reduce_motion),
                ..Default::default()
            },
        ),
        LIBRARY => {
            let n = app.settings_ui.folders.len();
            if row == n {
                add_folder(app);
            } else if row == n + 1 {
                app.backend.rescan_library_live();
            }
        }
        PLUGINS => plugins_section::confirm(app, row),
        // Without an action the Updates row isn't one of them
        ABOUT => match row + usize::from(update_row::of(app).action.is_none()) {
            0 => update_row::press(app),
            1 => about_cards::open_whats_new(app, false),
            2 => about_cards::open_credits(app),
            _ => about_cards::open_licences(app),
        },
        _ => {}
    }
}

pub fn switch_section(app: &mut EncoreApp, delta: i32) {
    let next =
        (app.settings_ui.section as i32 + delta).clamp(0, SECTIONS.len() as i32 - 1) as usize;
    if next == app.settings_ui.section {
        return;
    }
    set_section(app, next);
    app.settings_ui.zone = if section_rows(app, next).is_empty() {
        Zone::Nav
    } else {
        Zone::Rows
    };
}

/// The pointer came onto a row: it takes the focus (and its help), as a hover does on the web.
fn hover_row(app: &mut EncoreApp, idx: usize) {
    if idx == usize::MAX {
        return;
    }
    if app.settings_ui.vocal.is_some() {
        return vocal_splitting::hover(app, idx);
    }
    let st = &mut app.settings_ui;
    if st.zone != Zone::Rows || st.row() != idx {
        st.adjusting = None;
        focus_row(app, idx);
    }
}

fn press_row(app: &mut EncoreApp, idx: usize) {
    if idx == usize::MAX {
        return;
    }
    if app.settings_ui.vocal.is_some() {
        return vocal_splitting::press(app, idx);
    }
    focus_row(app, idx);
    confirm_row(app);
    // The mouse points at a control's own parts: only keys and pads have to get hold of it first. The colours are the
    // other way round, they open with it.
    if !matches!(app.settings_ui.adjusting, Some(Adjust::Color(_))) {
        app.settings_ui.adjusting = None;
    }
    app.settings_ui.plugins.adjusting = None;
}

/// The slider being adjusted: its value, and the least and the most of it.
pub fn slider_now(app: &EncoreApp) -> Option<(i32, i32, i32)> {
    let idx = app.settings_ui.row();
    let v = slider_value(app, idx);
    match app.settings_ui.adjusting.as_ref()? {
        Adjust::Gain(_) => Some((v, 10, 200)),
        Adjust::Music(_) | Adjust::Preview(_) | Adjust::Singers(_) | Adjust::Ui(_) => {
            Some((v, 0, 100))
        }
        _ => None,
    }
}

/// Takes the slider being adjusted to `v`.
pub fn slide_to(app: &mut EncoreApp, v: i32) {
    set_slider(app, app.settings_ui.row(), v);
}

/// The mouse takes the slider of row `idx` to `v`.
fn drag_to(app: &mut EncoreApp, idx: usize, v: i32) {
    if slider_value(app, idx) == v {
        return;
    }
    app.settings_ui.adjusting = None;
    focus_row(app, idx);
    set_slider(app, idx, v);
}

fn set_slider(app: &mut EncoreApp, idx: usize, v: i32) {
    if app.settings_ui.section == MICS {
        return set_mic_gain(app, v as f64 / 100.0);
    }
    let to = Some(v as f32 / 100.0);
    let mut patch = SettingsPatch::default();
    match AUDIO_ROWS.get(idx) {
        Some(AudioRow::Preview) => patch.preview_volume = to,
        Some(AudioRow::Singers) => patch.voice_volume = to,
        Some(AudioRow::Ui) => patch.ui_sfx_volume = to,
        _ => patch.music_volume = to,
    }
    save(app, patch);
}

/// A click on a control's arrow or − / +: `by` steps, without starting to adjust.
fn nudge(app: &mut EncoreApp, idx: usize, by: i32) {
    if app.settings_ui.vocal.is_some() {
        return vocal_splitting::nudge(app, idx, by);
    }
    if app.settings_ui.row() != idx {
        app.settings_ui.adjusting = None;
    }
    focus_row(app, idx);
    match app.settings_ui.section {
        PLUGINS => plugins_section::nudge(app, by),
        // The arrows go round
        DISPLAY => {
            let n = Placing::ALL.len() as i32;
            let next =
                (Placing::of(&app.backend.settings).index() as i32 + by.signum()).rem_euclid(n);
            save(app, Placing::ALL[next as usize].patch());
        }
        _ => change_value(app, by),
    }
}

pub fn handle(app: &mut EncoreApp, action: SemanticAction) {
    // Its own rows and question; the sections beside them are as everywhere
    if let Some(v) = &app.settings_ui.vocal {
        if app.settings_ui.zone == Zone::Rows || v.covered() {
            return vocal_splitting::handle(app, &action);
        }
    }
    let rows = section_rows(app, app.settings_ui.section);
    let n = rows.len();
    let row = app.settings_ui.row().min(n.saturating_sub(1));
    let zone = app.settings_ui.zone;
    let adjusting = app.settings_ui.adjusting.clone();
    match action {
        SemanticAction::Move(dir) => {
            if matches!(adjusting, Some(Adjust::Color(_))) {
                move_color(app, dir);
                return;
            }
            if zone == Zone::Rows
                && app.settings_ui.section == PLUGINS
                && matches!(dir, Direction::Left | Direction::Right)
            {
                if !plugins_section::step(app, dir) {
                    app.settings_ui.zone = Zone::Nav;
                }
                return;
            }
            match dir {
                Direction::Up | Direction::Down => {
                    if adjusting.is_some() || app.settings_ui.plugins.adjusting.is_some() {
                        return;
                    }
                    let up = dir == Direction::Up;
                    if zone == Zone::Nav {
                        let s = app.settings_ui.section as i32 + if up { -1 } else { 1 };
                        set_section(app, s.clamp(0, SECTIONS.len() as i32 - 1) as usize);
                    } else {
                        let r = if up {
                            row.saturating_sub(1)
                        } else {
                            (row + 1).min(n.saturating_sub(1))
                        };
                        set_row(app, r);
                    }
                }
                Direction::Right => {
                    if zone == Zone::Nav {
                        if n > 0 {
                            app.settings_ui.zone = Zone::Rows;
                        }
                    } else if adjusting.is_some() {
                        change_value(app, 1);
                    }
                }
                Direction::Left => {
                    if zone == Zone::Rows {
                        if adjusting.is_some() {
                            change_value(app, -1);
                        } else {
                            app.settings_ui.active_mic = None;
                            app.settings_ui.zone = Zone::Nav;
                        }
                    }
                }
            }
        }
        SemanticAction::Confirm => {
            if zone == Zone::Nav {
                if n > 0 {
                    app.settings_ui.zone = Zone::Rows;
                }
            } else if adjusting.is_some() {
                app.settings_ui.adjusting = None;
            } else {
                confirm_row(app);
            }
        }
        SemanticAction::Back => {
            if let Some(was) = adjusting {
                app.settings_ui.adjusting = None;
                revert(app, was);
            } else if app.settings_ui.section == MICS && app.settings_ui.active_mic.is_some() {
                let num = app.settings_ui.active_mic.take().unwrap_or(0);
                let idx = app
                    .settings_ui
                    .mics
                    .iter()
                    .position(|m| m.number == num)
                    .unwrap_or(0);
                set_row(app, idx);
            } else if app.settings_ui.section == PLUGINS
                && zone == Zone::Rows
                && plugins_section::back(app)
            {
            } else if zone == Zone::Rows {
                app.settings_ui.zone = Zone::Nav;
            } else {
                app.dispatch(ShellAction::Back);
            }
        }
        SemanticAction::Secondary if zone == Zone::Rows && app.settings_ui.section == LIBRARY => {
            ask_remove_folder(app, row)
        }
        SemanticAction::JumpPrev => switch_section(app, -1),
        SemanticAction::JumpNext => switch_section(app, 1),
        _ => {}
    }
}

// ------------------------------------------------------------------------------------------------- kit

/// The focus ring (`outline: 3px solid ivory; outline-offset: 3px`), only while the pad or keys are in use.
fn ring(m: StageMetrics, e: El, on: bool, input: &InputState, color: rune::Color) -> El {
    if on && input.show_focus_ring() {
        e.focus_outline(m.px(3.0), m.px(3.0), color).in_place()
    } else {
        e
    }
}

/// A row of the settings: its icon, label and control.
pub struct Row {
    lead: Option<El>,
    label: El,
    sub: Option<String>,
    sub_el: Option<El>,
    control: Option<El>,
    detail: Option<El>,
    opens: bool,
    focused: bool,
    adjusting: bool,
    dimmed: bool,
}

impl Row {
    pub fn new(m: StageMetrics, label: &str) -> Self {
        Self::with_label(
            text(label)
                .font(body(m.px(21.0), 600.0))
                .color(tokens::ivory())
                .nowrap()
                .truncate(),
        )
    }
    pub fn with_label(label: El) -> Self {
        Self {
            lead: None,
            label,
            sub: None,
            sub_el: None,
            control: None,
            detail: None,
            opens: false,
            focused: false,
            adjusting: false,
            dimmed: false,
        }
    }
    pub fn lead(mut self, e: El) -> Self {
        self.lead = Some(e);
        self
    }
    pub fn sub(mut self, s: impl Into<String>) -> Self {
        self.sub = Some(s.into());
        self
    }
    pub fn sub_el(mut self, e: El) -> Self {
        self.sub_el = Some(e);
        self
    }
    pub fn control(mut self, e: El) -> Self {
        self.control = Some(e);
        self
    }
    pub fn detail(mut self, e: El) -> Self {
        self.detail = Some(e);
        self
    }
    pub fn opens(mut self) -> Self {
        self.opens = true;
        self
    }
    pub fn state(mut self, focused: bool, adjusting: bool) -> Self {
        self.focused = focused;
        self.adjusting = adjusting;
        self
    }
    pub fn dimmed(mut self, on: bool) -> Self {
        self.dimmed = on;
        self
    }
    pub fn build(self, m: StageMetrics, input: &InputState, idx: usize) -> El {
        let mut r = row()
            .key(format!("set_row_{idx}"))
            .w_full()
            .min_h(m.px(80.0))
            .pt(m.px(12.0))
            .pb(m.px(12.0))
            .pl(m.px(24.0))
            .pr(m.px(20.0))
            .radius(m.px(R_L))
            .fill(tokens::raised())
            .center_y()
            .gap(m.px(18.0))
            .cursor(Cursor::Pointer)
            .on_mouse_enter(move |app: &mut EncoreApp| hover_row(app, idx))
            .on_press(move |app: &mut EncoreApp| press_row(app, idx));
        if let Some(l) = self.lead {
            r = r.child(l);
        }
        let mut label = col().grow(1.0).min_w(0.0).gap(m.px(4.0)).child(self.label);
        if let Some(s) = self.sub {
            label = label.child(
                text(s)
                    .font(body(m.px(15.0), 500.0))
                    .color(tokens::text_3())
                    .nowrap()
                    .truncate(),
            );
        }
        if let Some(e) = self.sub_el {
            label = label.child(e);
        }
        r = r.child(label);
        if let Some(c) = self.control {
            r = r.child(c);
        }
        if let Some(d) = self.detail {
            r = r.child(d);
        }
        if self.opens {
            r = r.child(icon("forward", m.px(24.0), tokens::text_4()));
        }
        let color = if self.adjusting {
            tokens::text_3()
        } else {
            tokens::ivory()
        };
        r = ring(m, r, self.focused || self.adjusting, input, color);
        if self.dimmed {
            r = r.opacity(0.5);
        }
        r
    }
}

/// A 48 px disc with the row's icon.
pub fn row_icon(m: StageMetrics, name: &str, size: f32) -> El {
    el().size(m.px(size), m.px(size))
        .radius(R_PILL)
        .fill(tokens::raised_2())
        .center()
        .child(icon(name, m.px(24.0), tokens::text_2()))
}

/// A 40 px ring with − / + or an arrow; ivory and filled while its control is adjusted.
pub fn step(m: StageMetrics, glyph: &str, disabled: bool, lit: bool) -> El {
    let (fill, fg) = if lit && !disabled {
        (tokens::ivory(), tokens::ink())
    } else {
        (tokens::with_alpha(tokens::ink(), 0.0), tokens::text_2())
    };
    let inner = match glyph {
        "back" | "forward" => icon_stroke(glyph, m.px(18.0), fg, 2.8),
        g => text(g).font(lh(body(m.px(20.0), 600.0), 1.0)).color(fg),
    };
    let mut b = el()
        .size(m.px(40.0), m.px(40.0))
        .radius(R_PILL)
        .fill(fill)
        .border(
            m.px(2.0),
            if lit && !disabled {
                tokens::ivory()
            } else {
                tokens::line()
            },
        )
        .center()
        .child(inner);
    if disabled {
        b = b.opacity(0.3);
    }
    b
}

/// A `step` that changes row `idx` by `by` on a click.
fn arrow(
    m: StageMetrics,
    id: &str,
    glyph: &str,
    disabled: bool,
    lit: bool,
    idx: usize,
    by: i32,
) -> El {
    let s = step(m, glyph, disabled, lit).key(format!(
        "set_{}_{idx}",
        if by < 0 { "less" } else { "more" }
    ));
    let s = match glyph {
        "back" | "forward" => motion::leaning(m, s, id, by),
        _ => motion::stepping(s, id, by),
    };
    if disabled {
        return s.on_press(|_: &mut EncoreApp| {});
    }
    s.cursor(Cursor::Pointer)
        .on_press(move |app: &mut EncoreApp| nudge(app, idx, by))
}

/// The value the slider of row `idx` shows.
fn slider_value(app: &EncoreApp, idx: usize) -> i32 {
    let s = &app.backend.settings;
    if app.settings_ui.section == MICS {
        return active_mic(app).map_or(100, |m| (m.gain * 100.0).round() as i32);
    }
    pct(match AUDIO_ROWS.get(idx) {
        Some(AudioRow::Preview) => s.preview_volume,
        Some(AudioRow::Singers) => s.voice_volume,
        Some(AudioRow::Ui) => s.ui_sfx_volume,
        _ => s.music_volume,
    })
}

/// The value `v` of the control `id` in words: Encore Display 22/800, tabular.
fn value_text(m: StageMetrics, id: &str, v: f32, s: &str, min_w: f32) -> El {
    let draw = |s: &str| {
        text(s)
            .font(tokens::tnum(lh(
                display_tracked(m.px(22.0), 800.0, -0.02),
                1.0,
            )))
            .color(tokens::ivory())
            .nowrap()
    };
    row()
        .min_w(m.px(min_w))
        .justify_center()
        .instant_changes()
        .child(motion::turning_to(m, id, v, None, s, 18.0, draw))
}

/// The adjusting ring around a control (`.is-adjusting`: outline 3 px ivory, 6 px off, scale 1.04).
fn adjust_ring(m: StageMetrics, e: El, adjusting: bool, ends: [bool; 2]) -> El {
    let e = motion::bumping(m, e, adjusting, ends);
    e.radius(R_PILL)
        .outline(
            m.px(3.0),
            m.px(6.0),
            if adjusting {
                tokens::ivory()
            } else {
                tokens::TRANSPARENT
            },
        )
        .scale(if adjusting { 1.04 } else { 1.0 })
}

/// `Slider`: − [track] + value.
fn slider(
    m: StageMetrics,
    v: i32,
    min: i32,
    max: i32,
    label: String,
    adjusting: bool,
    idx: usize,
) -> El {
    let frac = ((v - min) as f32 / (max - min) as f32).clamp(0.0, 1.0);
    let set = move |app: &mut EncoreApp, at: f32| {
        drag_to(app, idx, min + (at * (max - min) as f32).round() as i32);
    };
    let (ground, color) = (tokens::raised_2(), tokens::ivory());
    let track =
        slider_track(m, 220.0, frac, adjusting, ground, color, set).key(format!("set_track_{idx}"));
    let id = format!("set_{idx}_{min}_{max}");
    let value = value_text(m, &id, v as f32, &label, 76.0);
    let c = row()
        .center_y()
        .gap(m.px(10.0))
        .child(arrow(m, &id, "−", v <= min, adjusting, idx, -1))
        .child(track)
        .child(arrow(m, &id, "+", v >= max, adjusting, idx, 1))
        .child(value);
    adjust_ring(m, c, adjusting, [v <= min, v >= max])
}

/// `Picker`: ‹ value › with a dot per option. `round`: the last leads on to the first.
pub fn picker(
    m: StageMetrics,
    options: &[&str],
    i: usize,
    round: bool,
    adjusting: bool,
    idx: usize,
) -> El {
    let id = format!("set_{idx}_{}", options.join("_"));
    let draw = |s: &str| {
        text(s)
            .font(display_tracked(m.px(21.0), 800.0, -0.02))
            .color(tokens::ivory())
            .nowrap()
    };
    let val = col()
        .min_w(m.px(168.0))
        .center()
        .gap(m.px(6.0))
        .instant_changes()
        .child(motion::pulled(
            motion::sliding(el().w_full().child(motion::turning_to(
                m,
                &id,
                i as f32,
                Some(options.len()),
                options[i],
                28.0,
                draw,
            ))),
            m.px(pull(adjusting) * 6.0),
            pull(adjusting),
        ))
        .child(option_dots(m, options.len(), i, adjusting));
    let c = row()
        .center_y()
        .gap(m.px(10.0))
        .child(arrow(m, &id, "back", false, adjusting, idx, -1))
        .child(val)
        .child(arrow(m, &id, "forward", false, adjusting, idx, 1));
    let last = options.len().saturating_sub(1);
    let ends = [!round && i == 0, !round && i == last];
    adjust_ring(m, c, adjusting, ends)
}

/// `Stepper`: − value +.
fn stepper(
    m: StageMetrics,
    label: &str,
    v: i64,
    min: i64,
    max: i64,
    adjusting: bool,
    idx: usize,
) -> El {
    let id = format!("set_{idx}_{min}_{max}");
    let value = value_text(m, &id, v as f32, label, 96.0);
    let c = row()
        .center_y()
        .gap(m.px(10.0))
        .child(arrow(m, &id, "−", v <= min, adjusting, idx, -1))
        .child(value)
        .child(arrow(m, &id, "+", v >= max, adjusting, idx, 1));
    adjust_ring(m, c, adjusting, [v <= min, v >= max])
}

/// `Toggle`: a 104 × 40 pill with a knob that slides across, ivory when on.
pub fn toggle(m: StageMetrics, on: bool) -> El {
    let fg = if on { tokens::ink() } else { tokens::text_3() };
    let knob = motion::sliding(
        el().key("knob")
            .absolute(m.px(if on { 70.0 } else { 6.0 }), m.px(6.0))
            .size(m.px(28.0), m.px(28.0))
            .radius(R_PILL)
            .fill(fg),
    );
    let label = text(if on { "On" } else { "Off" })
        .font(body(m.px(15.0), 700.0))
        .color(fg);
    // The label leaves the knob its room, on the side where it rests
    let t = row()
        .size(m.px(104.0), m.px(40.0))
        .radius(R_PILL)
        .fill(if on {
            tokens::ivory()
        } else {
            tokens::raised_2()
        })
        .center_y();
    let t = if on {
        t.justify_end().pr(m.px(44.0))
    } else {
        t.pl(m.px(44.0))
    };
    t.child(label).child(knob)
}

/// `MicTag variant="number"`: the mic's colour with its number; a missing mic is a dashed ring.
pub fn mic_tag(m: StageMetrics, mic: &Mic, size: f32) -> El {
    let fs = (size * 0.46).round().max(16.0);
    let missing = mic.status == MicStatus::Missing;
    let mut t = el().size(m.px(size), m.px(size)).radius(R_PILL).center();
    t = if missing {
        t.border(m.px(2.0), tokens::line())
            .border_dash(m.px(5.0), m.px(4.0))
    } else {
        t.fill(mic_color(&color_key(mic.color)))
    };
    if mic.status == MicStatus::NeedsIdentifying {
        t = el()
            .size(m.px(size), m.px(size))
            .center()
            .child(motion::ident_ring(
                m,
                mic_color(&color_key(mic.color)),
                size,
            ))
            .child(t.absolute(0.0, 0.0));
    }
    t.child(
        text(mic.number.to_string())
            .font(lh(display_tracked(m.px(fs), 800.0, -0.02), 1.0))
            .color(if missing {
                tokens::text_3()
            } else {
                tokens::ink()
            }),
    )
}

/// `Notice`: a warning or note with its icon.
pub fn notice(m: StageMetrics, warn: bool, msg: &str) -> El {
    let c = if warn {
        hex("#FFC23D")
    } else {
        tokens::text_2()
    };
    row()
        .gap(m.px(10.0))
        .center_y()
        .child(icon(if warn { "warning" } else { "info" }, m.px(22.0), c))
        .child(text(msg).font(body(m.px(16.0), 600.0)).color(c).nowrap())
}

pub fn level_bar(m: StageMetrics, w: Option<f32>, h: f32, level: f32, color: rune::Color) -> El {
    let mut b = el()
        .h(m.px(h))
        .radius(R_PILL)
        .fill(tokens::raised_2())
        .clip_rounded(m.px(h / 2.0));
    b = match w {
        Some(w) => b.w(m.px(w)),
        None => b.w_full(),
    };
    b.child(
        motion::levelling(el().key("level"), 0.075)
            .absolute(0.0, 0.0)
            .h_full()
            .w_frac(level.clamp(0.0, 1.0))
            .radius(R_PILL)
            .fill(color),
    )
}

// ------------------------------------------------------------------------------------------------- sections

fn mics_section(m: StageMetrics, app: &EncoreApp, focus: Option<usize>) -> Vec<El> {
    let st = &app.settings_ui;
    let input = &app.input;
    let n = st.mics.len();
    let mut out = Vec::new();
    if n == 0 {
        out.push(notice(m, true, "No mics yet. Add one to sing with it."));
    }
    for (i, mic) in st.mics.iter().enumerate() {
        let lvl = st.levels.get(&mic.number).copied().unwrap_or(0.0);
        let mut detail = col().items_end().gap(m.px(10.0)).child(
            text(format!("{} · Input {}", mic.device_name, mic.channel))
                .font(body(m.px(21.0), 400.0))
                .color(tokens::text_2())
                .nowrap(),
        );
        detail = match mic.status {
            MicStatus::Missing => detail.child(
                text("Not connected")
                    .font(body(m.px(21.0), 500.0))
                    .color(tokens::text_4())
                    .nowrap(),
            ),
            MicStatus::NeedsIdentifying => detail.child(
                text("Needs identifying")
                    .font(body(m.px(21.0), 700.0))
                    .color(hex("#FFC23D"))
                    .nowrap(),
            ),
            MicStatus::Connected => detail.child(level_bar(
                m,
                Some(240.0),
                10.0,
                lvl,
                mic_color(&color_key(mic.color)),
            )),
        };
        out.push(
            Row::new(m, &format!("Mic {}", mic.number))
                .lead(mic_tag(m, mic, 56.0))
                .detail(detail)
                .opens()
                .state(focus == Some(i), false)
                .build(m, input, i),
        );
    }
    let plus = el()
        .size(m.px(56.0), m.px(56.0))
        .radius(R_PILL)
        .fill(tokens::raised_2())
        .center()
        .child(icon("plus", m.px(28.0), tokens::text_2()));
    out.push(
        Row::new(m, "Add a mic")
            .lead(plus)
            .opens()
            .state(focus == Some(n), false)
            .build(m, input, n),
    );
    let connected = st.mics.iter().any(|x| x.status != MicStatus::Missing);
    out.push(
        Row::new(m, "Calibrate latency")
            .lead(row_icon(m, "clock", 48.0))
            .dimmed(!connected)
            .state(focus == Some(n + 1), false)
            .build(m, input, n + 1),
    );
    out
}

fn mic_page(
    m: StageMetrics,
    app: &EncoreApp,
    mic: &Mic,
    focus: Option<usize>,
    adj: Option<usize>,
) -> Vec<El> {
    let input = &app.input;
    let level = if mic.status == MicStatus::Connected {
        app.settings_ui
            .levels
            .get(&mic.number)
            .copied()
            .unwrap_or(0.0)
    } else {
        0.0
    };
    let status = match mic.status {
        MicStatus::Missing => " · Not connected",
        MicStatus::NeedsIdentifying => " · Needs identifying",
        MicStatus::Connected => "",
    };
    let head = row()
        .center_y()
        .gap(m.px(20.0))
        .pt(m.px(8.0))
        .pb(m.px(16.0))
        .child(mic_tag(m, mic, 72.0))
        .child(
            col()
                .child(
                    text(format!("Mic {}", mic.number))
                        .font(lh(display_tracked(m.px(44.0), 800.0, -0.035), 1.05))
                        .color(tokens::ivory())
                        .nowrap(),
                )
                .child(
                    text(format!(
                        "{} · Input {}{status}",
                        mic.device_name, mic.channel
                    ))
                    .font(body(m.px(21.0), 500.0))
                    .color(tokens::text_2())
                    .nowrap()
                    .mt(m.px(6.0)),
                ),
        );
    let color = mic_color(&color_key(mic.color));
    let open = adj == Some(1);
    let mut chip = row()
        .h(m.px(48.0))
        .pl(m.px(10.0))
        .pr(m.px(18.0))
        .radius(R_PILL)
        .fill(tokens::raised_2())
        .center_y()
        .gap(m.px(12.0))
        .child(el().size(m.px(30.0), m.px(30.0)).radius(R_PILL).fill(color))
        .child(
            text(color_name(mic.color))
                .font(display_tracked(m.px(21.0), 800.0, -0.02))
                .color(tokens::ivory())
                .nowrap(),
        );
    if open {
        chip = chip.outline(m.px(3.0), m.px(4.0), tokens::ivory());
    }
    let gain = (mic.gain * 100.0).round() as i32;
    let echo = mic.calibrated && mic.latency_ms > 40;
    let cal = if echo {
        "Calibrated · Echo likely"
    } else if mic.calibrated {
        "Calibrated"
    } else {
        "Not calibrated"
    };
    let latency = row()
        .center_y()
        .gap(m.px(16.0))
        .child(
            text(cal)
                .font(body(m.px(21.0), 500.0))
                .color(if echo {
                    tokens::text_2()
                } else {
                    tokens::text_4()
                })
                .nowrap(),
        )
        .child(stepper(
            m,
            &format!("{} ms", mic.latency_ms),
            mic.latency_ms,
            0,
            300,
            adj == Some(3),
            3,
        ));
    let danger = Row::with_label(
        text("Remove mic")
            .font(body(m.px(21.0), 600.0))
            .color(hex("#FF6B4A"))
            .nowrap(),
    )
    .lead(row_icon(m, "trash", 48.0))
    .state(focus == Some(4), false)
    .build(m, input, 4);
    vec![
        head,
        level_bar(m, None, 12.0, level, color).mb(m.px(12.0)),
        Row::new(m, "Input")
            .detail(
                text(format!("{} · Input {}", mic.device_name, mic.channel))
                    .font(body(m.px(16.0), 500.0))
                    .color(tokens::text_3())
                    .nowrap(),
            )
            .opens()
            .state(focus == Some(0), false)
            .build(m, input, 0),
        Row::new(m, "Color")
            .control(chip)
            .state(focus == Some(1), open)
            .build(m, input, 1),
        Row::new(m, "Input level")
            .control(slider(
                m,
                gain,
                10,
                200,
                format!("{gain}%"),
                adj == Some(2),
                2,
            ))
            .state(focus == Some(2), adj == Some(2))
            .build(m, input, 2),
        Row::new(m, "Latency")
            .control(latency)
            .state(focus == Some(3), adj == Some(3))
            .build(m, input, 3),
        danger,
    ]
}

/// The colour grid under the Color row's chip, drawn over the rows after it.
fn color_pop(m: StageMetrics, mic: &Mic, mics: &[Mic], right: f32, top: f32) -> El {
    let taken: Vec<MicColor> = mics
        .iter()
        .filter(|x| x.number != mic.number)
        .map(|x| x.color)
        .collect();
    let mut grid = col().gap(m.px(14.0));
    for r in 0..3 {
        let mut line = row().gap(m.px(14.0));
        for c in 0..12 {
            let col_c = MicColor::PALETTE[r * 12 + c];
            let mut dot = motion::scaling(el(), if col_c == mic.color { 1.12 } else { 1.0 })
                .size(m.px(44.0), m.px(44.0))
                .radius(R_PILL)
                .fill(mic_color(&color_key(col_c)));
            if col_c == mic.color {
                dot = dot.outline(m.px(3.0), m.px(3.0), tokens::ivory());
            } else if taken.contains(&col_c) {
                dot = dot.child(
                    el().absolute(0.0, 0.0)
                        .w_frac(1.0)
                        .h_frac(1.0)
                        .radius(R_PILL)
                        .fill(hexa("#14110F", 0.62)),
                );
            }
            line = line.child(dot);
        }
        grid = grid.child(line);
    }
    let w = 24.0 * 2.0 + 12.0 * 44.0 + 11.0 * 14.0;
    col()
        .absolute(m.px(right - w), m.px(top))
        .w(m.px(w))
        .pt(m.px(22.0))
        .px(m.px(24.0))
        .pb(m.px(18.0))
        .radius(m.px(R_CARD))
        .fill(tokens::panel())
        .border(m.px(1.0), tokens::rule())
        .drop_shadow(0.0, m.px(24.0), m.px(60.0), hexa("#14110F", 0.8))
        .items_center()
        .gap(m.px(16.0))
        .child(grid)
        .child(
            text(color_name(mic.color))
                .font(display_tracked(m.px(22.0), 800.0, 0.0))
                .color(tokens::ivory())
                .nowrap(),
        )
}

fn audio_section(
    m: StageMetrics,
    app: &EncoreApp,
    focus: Option<usize>,
    adj: Option<usize>,
) -> Vec<El> {
    let s = &app.backend.settings;
    let input = &app.input;
    let fmt_off = |v: i32| {
        if v == 0 {
            "Off".to_string()
        } else {
            format!("{v}%")
        }
    };
    AUDIO_ROWS
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            let (label, v, txt) = match r {
                AudioRow::Music => (
                    "Music volume",
                    pct(s.music_volume),
                    format!("{}%", pct(s.music_volume)),
                ),
                AudioRow::Preview => (
                    "Choosing a song",
                    pct(s.preview_volume),
                    fmt_off(pct(s.preview_volume)),
                ),
                AudioRow::Singers => ("Singers", pct(s.voice_volume), fmt_off(pct(s.voice_volume))),
                AudioRow::Ui => (
                    "UI sounds",
                    pct(s.ui_sfx_volume),
                    fmt_off(pct(s.ui_sfx_volume)),
                ),
            };
            Row::new(m, label)
                .control(slider(m, v, 0, 100, txt, adj == Some(i), i))
                .state(focus == Some(i), adj == Some(i))
                .build(m, input, i)
        })
        .collect()
}

fn gameplay_section(
    m: StageMetrics,
    app: &EncoreApp,
    focus: Option<usize>,
    adj: Option<usize>,
) -> Vec<El> {
    let s = &app.backend.settings;
    let input = &app.input;
    vec![
        Row::new(m, "Lanes")
            .control(picker(
                m,
                &["Per part", "Per mic"],
                if s.lane_mode == LaneMode::Mic { 1 } else { 0 },
                true,
                adj == Some(0),
                0,
            ))
            .state(focus == Some(0), adj == Some(0))
            .build(m, input, 0),
        Row::new(m, "Line rating messages")
            .control(toggle(m, s.line_ratings))
            .state(focus == Some(1), false)
            .build(m, input, 1),
    ]
}

fn display_section(
    m: StageMetrics,
    app: &EncoreApp,
    focus: Option<usize>,
    adj: Option<usize>,
) -> Vec<El> {
    let s = &app.backend.settings;
    let input = &app.input;
    vec![
        Row::new(m, "Music videos")
            .control(toggle(m, s.video_default))
            .state(focus == Some(0), false)
            .build(m, input, 0),
        Row::new(m, "Window mode")
            .control(picker(
                m,
                &Placing::ALL.iter().map(|p| p.label()).collect::<Vec<_>>(),
                Placing::of(s).index(),
                false,
                adj == Some(1),
                1,
            ))
            .state(focus == Some(1), adj == Some(1))
            .build(m, input, 1),
        Row::new(m, "Reduce motion")
            .control(toggle(m, s.reduce_motion))
            .state(focus == Some(2), false)
            .build(m, input, 2),
    ]
}

fn library_section(m: StageMetrics, app: &EncoreApp, focus: Option<usize>) -> Vec<El> {
    let st = &app.settings_ui;
    let input = &app.input;
    let n = st.folders.len();
    let mut out = Vec::new();
    if n == 0 {
        out.push(notice(
            m,
            true,
            "No song folders yet. Add the folder your songs are in.",
        ));
    } else {
        out.push(
            row().pt(m.px(8.0)).pb(m.px(18.0)).child(
                text("SONG FOLDERS")
                    .font(overline(m.px(13.0)))
                    .color(tokens::text_3()),
            ),
        );
    }
    for (i, f) in st.folders.iter().enumerate() {
        let (parent, name) = folder_path(&f.path);
        let label = row()
            .min_w(0.0)
            .child(
                text(parent)
                    .font(body(m.px(21.0), 500.0))
                    .color(tokens::text_3())
                    .nowrap(),
            )
            .child(
                text(name)
                    .font(body(m.px(21.0), 600.0))
                    .color(tokens::ivory())
                    .nowrap()
                    .truncate(),
            );
        let tile = el()
            .size(m.px(52.0), m.px(52.0))
            .radius(m.px(tokens::R_M))
            .fill(tokens::raised_2())
            .center()
            .child(icon("folder", m.px(28.0), tokens::text_2()));
        let focused = focus == Some(i);
        let remove = el()
            .size(m.px(44.0), m.px(44.0))
            .radius(R_PILL)
            .center()
            .child(icon("close", m.px(24.0), tokens::text_3()))
            .opacity(if focused { 1.0 } else { 0.0 });
        out.push(
            Row::with_label(label)
                .lead(tile)
                .sub(format!(
                    "{} songs{}",
                    thousands(f.song_count),
                    if f.is_default { " · Default" } else { "" }
                ))
                .control(remove)
                .state(focused, false)
                .build(m, input, i),
        );
    }
    out.push(
        Row::new(m, "Add folder")
            .lead(row_icon(m, "plus", 48.0))
            .state(focus == Some(n), false)
            .build(m, input, n),
    );
    out.push(
        Row::new(m, "Rescan library")
            .lead(row_icon(m, "rotate", 48.0))
            .state(focus == Some(n + 1), false)
            .build(m, input, n + 1),
    );
    out
}

fn about_section(m: StageMetrics, app: &EncoreApp, focus: Option<usize>, version: &str) -> Vec<El> {
    let input = &app.input;
    let detail = |s: &str| {
        text(s)
            .font(body(m.px(16.0), 500.0))
            .color(tokens::text_3())
            .nowrap()
    };
    let rows = std::cell::Cell::new(0);
    let plain = |r: Row| {
        rows.set(rows.get() + 1);
        let key = format!("set_plain_{}", rows.get());
        r.build(m, input, usize::MAX)
            .key(key)
            .cursor(Cursor::Default)
    };
    let mut out = vec![plain(Row::new(m, "Version").detail(detail(version)))];
    let update = update_row::of(app);
    let mut line = Row::new(m, &update.label);
    if !update.detail.is_empty() {
        line = line.detail(detail(&update.detail));
    }
    let first = usize::from(update.action.is_some());
    out.push(match update.action {
        Some(action) => line
            .lead(row_icon(m, action.icon(), 48.0))
            .dimmed(update.busy)
            .state(focus == Some(0), false)
            .build(m, input, 0),
        None => plain(line),
    });
    for (i, (label, _)) in ABOUT_ROWS.iter().enumerate() {
        if i == 1 {
            out.push(el().h(m.px(22.0)));
        }
        let at = first + i;
        out.push(
            Row::new(m, label)
                .opens()
                .state(focus == Some(at), false)
                .build(m, input, at),
        );
    }
    out
}

// ------------------------------------------------------------------------------------------------- screen

fn nav(m: StageMetrics, input: &InputState, st: &SettingsState, covered: bool) -> El {
    let mut n = col().w(m.px(320.0)).gap(m.px(8.0));
    for (i, (label, ic, _)) in SECTIONS.iter().enumerate() {
        let current = i == st.section;
        let color = if current {
            tokens::ivory()
        } else {
            tokens::text_3()
        };
        let mut item = row()
            .h(m.px(60.0))
            .w_full()
            .px(m.px(22.0))
            .radius(R_PILL)
            .center_y()
            .gap(m.px(14.0))
            .cursor(Cursor::Pointer)
            .on_press(move |app: &mut EncoreApp| {
                set_section(app, i);
                app.settings_ui.zone = Zone::Nav;
            })
            .child(icon(ic, m.px(24.0), color))
            .child(
                text(*label)
                    .font(body(m.px(20.0), 600.0))
                    .color(color)
                    .nowrap(),
            );
        if current {
            item = item.fill(tokens::raised_2());
        }
        item = ring(
            m,
            item,
            st.zone == Zone::Nav && current && !covered,
            input,
            tokens::ivory(),
        );
        n = n.child(item);
    }
    n
}

fn hints(app: &EncoreApp, rows: &[RowInfo]) -> Vec<(&'static [&'static str], String)> {
    let st = &app.settings_ui;
    if st.adjusting.is_some() {
        return vec![
            (&["move"], "Adjust".into()),
            (&["confirm"], "Done".into()),
            (&["back"], "Cancel".into()),
        ];
    }
    let mut v: Vec<(&'static [&'static str], String)> = Vec::new();
    if st.zone == Zone::Nav {
        v.push((&["confirm"], "Open".into()));
    } else if let Some(r) = rows.get(st.row()) {
        if st.section == PLUGINS {
            if st.plugins.adjusting.is_some() {
                return vec![
                    (&["move"], "Adjust".into()),
                    (&["confirm"], "Done".into()),
                    (&["back"], "Cancel".into()),
                ];
            }
            v.extend(plugins_section::hints(app, st.row()));
        } else if is_value_row(app, st.row()) {
            v.push((&["confirm"], "Adjust".into()));
        } else {
            match r.kind {
                Kind::Toggle => {
                    let s = &app.backend.settings;
                    let on = match (st.section, st.row()) {
                        (GAMEPLAY, 1) => s.line_ratings,
                        (DISPLAY, 0) => s.video_default,
                        _ => s.reduce_motion,
                    };
                    v.push((&["confirm"], if on { "Turn off" } else { "Turn on" }.into()));
                }
                Kind::Action => v.push((&["confirm"], r.label.clone())),
                Kind::Open => v.push((&["confirm"], "Open".into())),
                Kind::Folder => v.push((&["secondary"], "Remove".into())),
                _ => {}
            }
        }
    }
    v.push((&["jumpPrev", "jumpNext"], "Section".into()));
    let back = if st.zone == Zone::Nav {
        "Library"
    } else if st.active_mic.is_some() {
        "Mics"
    } else if st.plugins.page.is_some() {
        "All plugins"
    } else {
        "Back"
    };
    v.push((&["back"], back.into()));
    v
}

pub fn render(m: StageMetrics, assets: &AssetBank, app: &EncoreApp, version: &str) -> El {
    let st = &app.settings_ui;
    let input = &app.input;
    let rows = section_rows(app, st.section);
    let row_i = st.row().min(rows.len().saturating_sub(1));
    // A dialog over the screen takes the focus and the hints
    let covered = app.dialog.is_some() || app.mic_setup.is_some() || app.about_card.is_some();
    let focus = (st.zone == Zone::Rows && !covered).then_some(row_i);
    let adj = if st.zone == Zone::Rows && st.adjusting.is_some() {
        Some(row_i)
    } else {
        None
    };
    let mic = active_mic(app);
    let mut vocal = st.vocal.as_ref().map(|v| vocal_splitting::view(m, app, v));
    let asked = st.vocal.as_ref().is_some_and(Vocal::covered);
    let in_vocals = vocal.is_some() && (st.zone == Zone::Rows || asked);
    let children = match st.section {
        MICS => match &mic {
            Some(mc) => mic_page(m, app, mc, focus, adj),
            None => mics_section(m, app, focus),
        },
        AUDIO => audio_section(m, app, focus, adj),
        VOCALS => vocal
            .as_mut()
            .map(|v| std::mem::take(&mut v.rows))
            .unwrap_or_default(),
        GAMEPLAY => gameplay_section(m, app, focus, adj),
        DISPLAY => display_section(m, app, focus, adj),
        LIBRARY => library_section(m, app, focus),
        PLUGINS => match st.plugins.plugin() {
            Some(p) => plugins_section::page(m, assets, app, p, focus),
            None => plugins_section::list(m, assets, app, focus),
        },
        _ => about_section(m, app, focus, version),
    };
    let mut inner = col()
        .w_full()
        .gap(m.px(10.0))
        .pt(m.px(6.0))
        .px(m.px(6.0))
        .pb(m.px(24.0));
    for c in children {
        inner = inner.child(c);
    }
    let rows_col = el().grow(1.0).min_w(0.0).max_w(m.px(960.0)).h_full().child(
        inner
            .key(
                st.vocal
                    .as_ref()
                    .map_or_else(|| st.scroller(), Vocal::scroller),
            )
            .h_full()
            .scroll(rune::ScrollSpec::default())
            .scroll_margin(m.px(24.0)),
    );

    let (title, help) = match rows.get(row_i) {
        _ if in_vocals => vocal
            .as_mut()
            .map(|v| std::mem::take(&mut v.help))
            .unwrap_or_default(),
        Some(_)
            if st.section == PLUGINS
                && st.zone == Zone::Rows
                && plugins_section::help(&st.plugins).is_some() =>
        {
            plugins_section::help(&st.plugins)
                .map(|(t, h)| (t, vec![h]))
                .unwrap_or_default()
        }
        Some(r) if st.zone == Zone::Rows => (r.label.clone(), vec![r.help.clone()]),
        _ => {
            let help = SECTIONS[st.section].2.to_string();
            (SECTIONS[st.section].0.to_string(), vec![help])
        }
    };
    let help_panel = col()
        .w(m.px(400.0))
        .px(m.px(28.0))
        .pt(m.px(28.0))
        .pb(m.px(28.0))
        .radius(m.px(R_XL))
        .fill(tokens::raised())
        .gap(m.px(12.0))
        .child(
            text(title)
                .font(display_tracked(m.px(25.0), 800.0, -0.02))
                .color(tokens::ivory())
                .nowrap()
                .truncate(),
        )
        .children(help.into_iter().map(|p| {
            text(p)
                .font(lh(body(m.px(22.0), 400.0), 1.45))
                .color(tokens::text_2())
                .w(m.px(344.0))
                .wrap()
        }));

    let body_el = row()
        .w_full()
        .h_full()
        .gap(m.px(40.0))
        .child(nav(m, input, st, covered || asked))
        .child(rows_col)
        .child(col().w(m.px(400.0)).child(help_panel));

    let back = el()
        .size(m.px(52.0), m.px(52.0))
        .radius(R_PILL)
        .fill(tokens::raised_2())
        .center()
        .cursor(Cursor::Pointer)
        .on_press(|app: &mut EncoreApp| app.dispatch(ShellAction::Back))
        .child(icon("back", m.px(24.0), tokens::ivory()));
    let top = row().center_y().gap(m.px(20.0)).child(back).child(
        text("Settings")
            .font(lh(display_tracked(m.px(48.0), 800.0, -0.035), 1.0))
            .color(tokens::ivory())
            .nowrap(),
    );

    let hs = if let Some(v) = vocal.as_mut().filter(|_| in_vocals) {
        std::mem::take(&mut v.hints)
    } else if covered {
        Vec::new()
    } else {
        hints(app, &rows)
    };
    let mut hint_row = row().gap(m.px(28.0)).center_y().h(m.px(30.0));
    for (acts, label) in &hs {
        hint_row = hint_row.child(hint_el(m, input, acts, label, false));
    }

    let mut root =
        el().w_full()
            .h_full()
            .child(screen_frame(m, Some(top), body_el, Some(hint_row)));
    // The colour grid over the rows after the Color row
    if let (Some(mc), Some(1)) = (&mic, adj) {
        let rows_x = 96.0 + 320.0 + 40.0;
        let rows_w = (stage_w() - 192.0 - 320.0 - 400.0 - 80.0).min(960.0);
        let chip_right = rows_x + rows_w - 6.0 - 20.0;
        // body top 144 + 6 pad + head 96 + 10 + meter 24 + 10 + Input 80 + 10 → Color row at 380; its chip ends 24 below its middle
        let top = 394.0 + 40.0 + 24.0 + 16.0;
        root = root.child(color_pop(m, mc, &st.mics, chip_right + 8.0, top));
    }
    if let Some(e) = vocal_splitting::suggestion(m, assets, app) {
        root = root.child(e);
    }
    stage_shell(assets, true, root)
}
