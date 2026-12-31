//! Root Encore Rune application state, event draining, unified input handling, scene registry,
//! and comprehensive headless `Runtime` interaction tests.

use crate::backend::{
    self, events::AppEvent, events::AppEvents, AppBackend, DownloadItem, LibrarySongItem,
    MicSlotInfo, SessionItem, StoreSongItem,
};
use crate::design::assets::AssetBank;
use crate::design::kit::toast_stack;
use crate::design::stage::StageMetrics;
use crate::input::{Direction, InputDevice, InputState, SemanticAction};
use crate::screens;
use crate::screens::file_picker::FilePickerState;
use crate::screens::get_ready::GetReadyState;
use crate::screens::kitchen_sink::KitchenSinkState;
use crate::screens::library::LibraryState;
use crate::screens::main_menu::MainMenuEntry;
use crate::screens::sing::SingRuntimeState;
use crate::shell::{
    shell_reducer, GetReadyFrom, GetSongsTab, OverlayId, ScreenRoute, ShellAction, ShellState,
    ShellTransition, TabRoute, ToastItem, ToastKind,
};
use encore_audio::UiSoundKind;
use encore_core::ultrastar::Song;
use rune::{el, Cx, El, KeyEvent, TextEdit, Tx, Waker};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct EncoreApp {
    pub backend: AppBackend,
    pub assets: AssetBank,
    pub shell: ShellState,
    pub input: InputState,
    pub viewport: (f32, f32),

    // Domain state
    pub songs: Vec<LibrarySongItem>,
    pub chart: Song,
    pub mics: Vec<MicSlotInfo>,
    /// Whether each mic was there when last heard of.
    mic_status: std::collections::HashMap<u32, backend::mics::MicStatus>,
    pub sessions: Vec<SessionItem>,
    pub store_songs: Vec<StoreSongItem>,
    pub downloads: Vec<DownloadItem>,

    // Per-screen state
    /// The main menu's button that was moved to. `None` until then: see `menu_at`.
    pub menu_focus: Option<MainMenuEntry>,
    pub library: LibraryState,
    pub search_edit: TextEdit,
    pub store_search_edit: TextEdit,
    /// The dialog over the screen (confirm, text prompt); while open it has the input.
    pub dialog: Option<crate::design::dialog::Dialog>,
    /// The name, mic or emoji picker over the screen; while open it has the input.
    pub picker: Option<crate::design::pickers::Picker>,
    /// The mics hearing a voice now (Get Ready).
    pub voiced: Vec<u32>,
    /// A text field to focus on the next frame.
    pub focus_field: Option<&'static str>,
    /// Where a field's typing goes when its dialog has just closed.
    pub spare_edit: TextEdit,
    pub toast_n: u32,
    /// Toasts that open the Downloads shelf on a click.
    pub download_toasts: std::collections::HashSet<String>,
    /// When each toast on the screen came up.
    pub toast_since: std::collections::HashMap<String, f64>,
    pub about_tab: usize,
    /// The password being typed in a `dialog::text_entry`.
    pub secret: rune::SecretInput,
    pub mic_setup: Option<screens::mic_setup::MicSetup>,
    /// What's new, Credits or Licences, over Settings › About.
    pub about_card: Option<screens::about_cards::AboutCard>,
    pub updated_toast: screens::about_cards::UpdatedToast,
    /// Where the updater is. None while it has said nothing: tests and previews have none.
    pub update_status: Option<backend::updates::UpdateStatus>,
    /// The version a toast announced, and that toast: a click on it opens Settings › About.
    pub announced_update: Option<String>,
    pub update_toast: Option<String>,
    pub get_ready: GetReadyState,
    pub sing: SingRuntimeState,
    pub results: screens::results::ResultsState,
    pub sessions_ui: screens::sessions::SessionsState,
    pub get_songs_idx: usize,
    pub settings_ui: screens::settings::SettingsState,
    /// The route on screen at the last poll, and the move from it that plays now.
    pub shown_route: ScreenRoute,
    pub route_move: Option<screens::moves::Move>,
    /// Quit was chosen on the main menu (when): it goes dark, then the app closes.
    pub quitting: Option<f64>,
    pub file_picker: Option<FilePickerState>,
    pub active_song_id: String,
    /// The active song as it was when it left the library: its screens show it until they close.
    gone_song: LibrarySongItem,
    pub kitchen_sink: bool,
    pub ks: KitchenSinkState,
    pub last_t: f64,
    /// How far a press takes a slider: further once it has been held for a while.
    pub stride: i32,
    /// How often what is held has repeated.
    repeats: u32,
    /// A thumb slides a value on the trackpad: what it went short of a whole percent, or past the end.
    slid: f32,
    /// The value ran into its end, and the pad has bumped for it or is about to.
    pub ended: bool,
    /// It has bumped for the thumb that is on the trackpad now.
    pulled: bool,
    /// The pad bumps as soon as the control stretches no further: whether for the stick or D-pad, and how far it has.
    pub end_due: Option<(bool, f32)>,
    /// The slider runs on after a flick: how fast, in its values a second.
    coast: f32,
    /// When the last frame was. Input moves `last_t` on between frames; what moves by the frame would lose that time.
    frame_t: f64,
    cursor: crate::backend::window::CursorHide,
    placed: crate::backend::window::Placed,
    /// The next view follows from a poll. One that doesn't asks for a poll, so what it starts gets its frames.
    pub polled: std::cell::Cell<bool>,
    pub waker: Option<Waker>,
}

/// How much of a slider's values one way across the trackpad is.
const ACROSS: f32 = 0.4;
/// A flick runs on from this speed (of its values a second), and slows down by a factor e in this time.
const COAST_FROM: f32 = 0.12;
const COAST_S: f32 = 0.22;

impl EncoreApp {
    pub fn new(start_hardware: bool) -> Self {
        let ev_bus = AppEvents::new();
        let backend = AppBackend::init(start_hardware, ev_bus);
        let songs = backend.load_library_songs();
        let sessions = backend.load_sessions();
        let mics = backend.load_mics();
        let downloads = backend.load_downloads();
        let active_song_id = songs.first().map(|s| s.id.clone()).unwrap_or_default();
        let input = InputState {
            confirm_button: backend.settings.confirm_button,
            ..Default::default()
        };

        // Mics that are only not known yet don't "come back" when the devices are
        let mic_status = if backend.input_devices_known() {
            let known = backend.settings_mics();
            known.iter().map(|m| (m.number, m.status)).collect()
        } else {
            Default::default()
        };

        let mut app = Self {
            backend,
            assets: AssetBank::load(),
            shell: ShellState::default(),
            input,
            viewport: (1280.0, 720.0),
            songs,
            chart: backend::sample_song_chart(),
            mics,
            mic_status,
            sessions,
            store_songs: backend::seed_store_songs(),
            downloads,
            menu_focus: None,
            library: LibraryState::new(),
            search_edit: TextEdit::new(""),
            store_search_edit: TextEdit::new(""),
            dialog: None,
            picker: None,
            voiced: Vec::new(),
            focus_field: None,
            spare_edit: TextEdit::new(""),
            toast_n: 0,
            download_toasts: Default::default(),
            toast_since: Default::default(),
            about_tab: 0,
            secret: rune::SecretInput::empty(),
            mic_setup: None,
            about_card: None,
            updated_toast: Default::default(),
            update_status: None,
            announced_update: None,
            update_toast: None,
            get_ready: GetReadyState::default(),
            sing: SingRuntimeState::default(),
            results: Default::default(),
            sessions_ui: Default::default(),
            get_songs_idx: 0,
            settings_ui: Default::default(),
            shown_route: ScreenRoute::MainMenu,
            route_move: None,
            quitting: None,
            file_picker: None,
            active_song_id,
            gone_song: Default::default(),
            kitchen_sink: false,
            ks: KitchenSinkState::default(),
            last_t: 0.0,
            stride: crate::design::kit::STEP,
            repeats: 0,
            slid: 0.0,
            ended: false,
            pulled: false,
            end_due: None,
            coast: 0.0,
            frame_t: 0.0,
            cursor: Default::default(),
            placed: Default::default(),
            polled: std::cell::Cell::new(false),
            waker: None,
        };
        app.library.jobs = app.backend.download_jobs();
        app.library.refresh(&app.backend, &app.songs);
        screens::sessions::ask_forgotten(&mut app);
        app
    }

    pub fn dispatch(&mut self, action: ShellAction) {
        self.shell = shell_reducer(&self.shell, action);
        // Get Ready loads its song's setup as it opens (GetReadyScreen).
        if let ScreenRoute::GetReady { song_id, .. } = &self.shell.route {
            if *song_id != self.get_ready.song_id {
                let id = song_id.clone();
                if let Some(song) = self.songs.iter().find(|s| s.id == id).cloned() {
                    self.active_song_id = id;
                    self.get_ready.open(&self.backend, &song);
                    screens::get_ready::ask_split(self);
                }
            }
        } else if !matches!(
            self.shell.route,
            ScreenRoute::Sing { .. } | ScreenRoute::Results { .. }
        ) {
            self.get_ready.song_id.clear();
        }
        if !matches!(self.shell.route, ScreenRoute::GetReady { .. }) {
            if let Some(lease) = self.get_ready.lease.take() {
                self.backend.release_levels(lease);
            }
        }
    }

    pub fn active_song(&self) -> &LibrarySongItem {
        self.songs
            .iter()
            .find(|s| s.id == self.active_song_id)
            .unwrap_or(&self.gone_song)
    }

    /// Reloads the songs and the library's shelf from the store.
    pub fn reload_songs(&mut self) {
        let songs = self.backend.load_library_songs();
        self.take_songs(songs);
    }

    pub fn take_songs(&mut self, songs: Vec<LibrarySongItem>) {
        self.gone_song = self.active_song().clone();
        self.library.refresh(&self.backend, &songs);
        self.songs = songs;
    }

    pub fn active_session_name(&self) -> Option<&str> {
        self.sessions
            .iter()
            .find(|e| e.active)
            .map(|e| e.name.as_str())
    }

    pub fn push_toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.push_toast_for(message, kind, 4000);
    }

    /// A toast that stays `duration_ms`; returns its id.
    pub fn push_toast_for(
        &mut self,
        message: impl Into<String>,
        kind: ToastKind,
        duration_ms: u64,
    ) -> String {
        self.toast_n += 1;
        let id = format!("t-{}", self.toast_n);
        self.dispatch(ShellAction::AddToast(ToastItem {
            id: id.clone(),
            message: message.into(),
            kind,
            duration_ms,
        }));
        id
    }

    /// A click on a toast dismisses it, and opens what it is about.
    pub fn press_toast(&mut self, id: String) {
        let downloads = self.download_toasts.remove(&id);
        let updated = self.updated_toast.id.as_ref() == Some(&id);
        if updated || self.update_toast.as_ref() == Some(&id) {
            self.dispatch(ShellAction::RemoveToast(id));
            self.switch_tab(TabRoute::Settings);
            if matches!(self.shell.route, ScreenRoute::Settings { .. }) {
                self.settings_ui.section = screens::settings::ABOUT;
                if updated {
                    screens::about_cards::open_whats_new(self, true);
                }
            }
            return;
        }
        self.dispatch(ShellAction::RemoveToast(id));
        if downloads {
            self.switch_tab(TabRoute::Library);
            if matches!(self.shell.route, ScreenRoute::Library { .. }) {
                screens::library::open_downloads(self);
            }
        }
    }

    pub fn switch_tab(&mut self, tab: TabRoute) {
        self.dispatch(ShellAction::Navigate(ShellTransition::SwitchTab {
            tab,
            get_songs_tab: if tab == TabRoute::GetSongs {
                Some(GetSongsTab::Discover)
            } else {
                None
            },
            section: None,
            shelf: None,
            session_id: None,
        }));
    }

    pub fn close_top_overlay(&mut self) {
        if self.ks.modal_open {
            self.ks.modal_open = false;
            return;
        }
        self.dispatch(ShellAction::PopOverlay);
    }

    /// The main menu's focused button. Until it was moved it follows the library: Sing, or Settings while there is
    /// nothing to sing yet.
    pub fn menu_at(&self) -> MainMenuEntry {
        self.menu_focus.unwrap_or(if self.songs.is_empty() {
            MainMenuEntry::Settings
        } else {
            MainMenuEntry::Sing
        })
    }

    pub fn focus_menu(&mut self, entry: MainMenuEntry) {
        if self.menu_at() != entry {
            self.menu_focus = Some(entry);
        }
    }

    pub fn activate_main_menu(&mut self, entry: MainMenuEntry) {
        match entry {
            MainMenuEntry::Sing => self.switch_tab(TabRoute::Library),
            MainMenuEntry::Sessions => self.switch_tab(TabRoute::Sessions),
            MainMenuEntry::Settings => self.switch_tab(TabRoute::Settings),
            MainMenuEntry::Quit if self.backend.settings.reduce_motion => self.quit(),
            MainMenuEntry::Quit => {
                self.quitting.get_or_insert(self.last_t);
            }
        }
    }

    /// Quits at the next frame, without the main menu's fade.
    pub fn quit(&mut self) {
        self.quitting = Some(f64::NEG_INFINITY);
    }

    pub fn drain_backend_events(&mut self) -> bool {
        let mut dirty = false;
        for ev in self.backend.events.drain() {
            dirty = true;
            match ev {
                AppEvent::PadInput(pad)
                    if pad.button == crate::gamepad::PadButton::TouchpadClick
                        && self.trackpads_rest() => {}
                AppEvent::PadInput(pad) => {
                    let repeat = pad.repeat;
                    if let Some(action) = self.input.translate_pad(&pad) {
                        if repeat {
                            self.repeat_action(action);
                        } else {
                            self.handle_action(action);
                        }
                    }
                }
                AppEvent::PadSwipe(swipe) => {
                    self.swipe(&swipe);
                }
                AppEvent::PadNudge(nudge) => {
                    // A slider follows the trackpad itself
                    if nudge.stick || !nudge.touching || self.slider().is_none() {
                        self.input.on_nudge(&nudge);
                    }
                }
                AppEvent::PadSlide(slide) => self.slide(&slide),
                AppEvent::PadDevices(list) => {
                    if let Some(first) = list.connected.first() {
                        self.input.pad_family = first.family;
                    }
                }
                AppEvent::MicsChanged(ev) => {
                    self.mics_came_and_went(&ev.mics);
                    if self.settings_ui.open {
                        screens::settings::on_mics(self, ev.mics.clone());
                    }
                    self.mics = AppBackend::mic_slots(ev.mics);
                }
                AppEvent::InputDevicesChanged(ev) => {
                    screens::mic_setup::on_devices(self, ev.devices)
                }
                AppEvent::LatencyCalibrationClickPlayed(ev) => {
                    screens::mic_setup::on_click_played(self, ev.click_index)
                }
                AppEvent::LatencyCalibrationClick(ev) => {
                    screens::mic_setup::on_click_heard(self, &ev.devices)
                }
                AppEvent::LatencyCalibrationResult(ev) => {
                    screens::mic_setup::on_results(self, ev.results)
                }
                AppEvent::MicLevels(lv) => {
                    screens::mic_setup::on_levels(self, &lv.0);
                    if matches!(self.shell.route, ScreenRoute::GetReady { .. }) {
                        for sample in &lv.0 {
                            if let Some(n) = sample.number {
                                let rms = sample.rms;
                                // meterLevel: −50 dB to −6 dB
                                let level = if rms > 0.0 {
                                    ((20.0 * rms.log10() + 50.0) / 44.0).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                self.get_ready.levels.insert(n, level);
                            }
                        }
                        let voiced: Vec<u32> =
                            lv.0.iter()
                                .filter(|s| s.voiced)
                                .filter_map(|s| s.number)
                                .collect();
                        if voiced != self.voiced {
                            crate::design::pickers::on_voices(self, &voiced);
                            self.voiced = voiced;
                        }
                    }
                    for sample in lv.0 {
                        if let Some(n) = sample.number {
                            if self.settings_ui.open {
                                screens::settings::on_level(self, n, sample.rms);
                            }
                            if let Some(mc) = self.mics.iter_mut().find(|m| m.mic_id == n) {
                                mc.level = sample.rms;
                            }
                        }
                    }
                }
                AppEvent::PlaybackState(ps) => {
                    if matches!(self.shell.route, ScreenRoute::Sing { .. }) {
                        let t = self.last_t;
                        self.sing.waiting_for_split = ps
                            .waiting_for_split
                            .then(|| self.sing.waiting_for_split.unwrap_or(t));
                        self.sing.on_playback(
                            ps.position_ms,
                            ps.duration_ms,
                            ps.is_playing && !ps.finished && !ps.waiting_for_split,
                            t,
                        );
                        if ps.finished {
                            if self.sing.singers.is_empty() {
                                self.backend.stop_sing_live();
                                self.dispatch(ShellAction::Navigate(ShellTransition::ExitSinging));
                            } else {
                                screens::results::open_from_sing(self);
                            }
                        }
                    }
                }
                AppEvent::AudioOutputState(ev) => {
                    if ev.state == encore_audio::AudioOutputStatus::Lost
                        && matches!(self.shell.route, ScreenRoute::Sing { .. })
                    {
                        screens::sing::on_output_lost(self);
                    }
                }
                AppEvent::SingFrame(ev) => {
                    if matches!(self.shell.route, ScreenRoute::Sing { .. }) {
                        self.sing.push_frame(&ev);
                    }
                }
                AppEvent::SingLineEnd(ev) => {
                    if matches!(self.shell.route, ScreenRoute::Sing { .. }) {
                        self.sing.line_end(&ev);
                    }
                }
                AppEvent::SingScore(sc) => {
                    if matches!(self.shell.route, ScreenRoute::Sing { .. }) {
                        self.sing.set_score(sc.mic_number, sc.score, sc.combo);
                    }
                }
                AppEvent::LibraryScanProgress(p) => {
                    if p.done {
                        self.reload_songs();
                        if self.settings_ui.open {
                            screens::settings::refresh(self);
                        }
                    }
                }
                AppEvent::SongAdded(ev) => {
                    self.library
                        .song_added(ev.pending_id, ev.song_id, self.last_t);
                    self.push_toast(format!("Song added: {}", ev.title), ToastKind::Success);
                    self.reload_songs();
                }
                AppEvent::StoreSourcesChanged(ev) => {
                    let ids = ev.sources.into_iter().map(|s| s.id).collect();
                    self.library.search.set_ready(ids, self.last_t);
                }
                AppEvent::StoreCovers(ev) => self.library.search.on_covers(ev.covers),
                AppEvent::StorePage {
                    seq,
                    first,
                    songs,
                    cursor,
                } => {
                    self.library.search.on_page(seq, first, songs, cursor);
                }
                AppEvent::StorePreview { key } => screens::library::on_source_preview(self, key),
                AppEvent::PluginsChanged => {
                    if self.settings_ui.open {
                        screens::plugins_section::refresh(self);
                    }
                }
                AppEvent::StemsSongChanged(ev) => {
                    screens::get_ready::on_split_state(self, &ev.song_id, ev.state)
                }
                AppEvent::DownloadsChanged(ev) => {
                    self.downloads = self.backend.load_downloads();
                    let (failed, changed) = self.library.set_jobs(ev.jobs);
                    for job in failed {
                        self.push_toast(
                            format!("Couldn't get {}", job.song.title),
                            ToastKind::Error,
                        );
                        self.download_toasts.insert(format!("t-{}", self.toast_n));
                    }
                    if changed {
                        self.reload_songs();
                    }
                }
                AppEvent::StemsOverview(ov) => {
                    screens::vocal_splitting::on_overview(self, ov);
                }
                AppEvent::StoreResults(items) => {
                    self.store_songs = items;
                    self.get_songs_idx = 0;
                }
                AppEvent::SettingsChanged(s) => {
                    self.input.confirm_button = s.confirm_button;
                    self.backend.settings = s;
                }
                AppEvent::UpdateStatus(status) => screens::update_row::changed(self, status),
                AppEvent::Then(then) => then.run(self),
                AppEvent::Toast { message, kind } => {
                    let k = match kind {
                        backend::events::ToastKind::Info => ToastKind::Info,
                        backend::events::ToastKind::Error => ToastKind::Error,
                    };
                    self.push_toast(message, k);
                }
            }
        }
        dirty
    }

    /// A configured mic that goes missing or comes back is said in a toast, by its colour; while singing the song waits.
    fn mics_came_and_went(&mut self, mics: &[backend::mics::Mic]) {
        use backend::mics::MicStatus as S;
        let singing = matches!(self.shell.route, ScreenRoute::Sing { .. });
        for m in mics {
            let back = match (self.mic_status.get(&m.number), m.status) {
                (Some(S::Connected), S::Missing) => false,
                (Some(S::Missing), S::Connected) => true,
                _ => continue,
            };
            let key = backend::get_ready_data::mic_color_name(m);
            let color = crate::design::tokens::mic_color_name(&key);
            if singing {
                screens::sing::on_mic(self, m.number, color, back);
            } else if back {
                self.push_toast(format!("{color} mic is back"), ToastKind::Success);
            } else {
                self.push_toast(format!("{color} mic disconnected"), ToastKind::Warning);
            }
        }
        self.mic_status = mics.iter().map(|m| (m.number, m.status)).collect();
    }

    /// The sound of an action: it plays when what is in front listens to the action,
    /// also when nothing changes. Moves and Confirm are heard everywhere (the focus layer listens to them).
    pub fn ui_sound(&self, action: &SemanticAction) -> Option<UiSoundKind> {
        use crate::design::{dialog::Dialog, pickers::Picker};
        let over = self.covered();
        match action {
            SemanticAction::Move(_) => Some(UiSoundKind::Navigate),
            // Enter in a name or emoji field ends the typing without a sound
            SemanticAction::Confirm => {
                let keys = self.input.glyph_device != InputDevice::Pad;
                let field = matches!(self.dialog, Some(Dialog::Prompt { .. }))
                    || self.dialog.is_none() && crate::design::pickers::field_wanted(self);
                (!(keys && field)).then_some(UiSoundKind::Confirm)
            }
            SemanticAction::Back => (over || !matches!(self.shell.route, ScreenRoute::MainMenu))
                .then_some(UiSoundKind::Cancel),
            SemanticAction::Prev | SemanticAction::Next => {
                let heard = if self.dialog.is_some() {
                    false
                } else if let Some(p) = &self.picker {
                    matches!(p, Picker::Emojis(_))
                } else if self.file_picker.is_some() {
                    *action == SemanticAction::Prev
                } else if self.mic_setup.is_some() {
                    false
                } else if let Some(c) = &self.about_card {
                    c.has_versions()
                } else {
                    match &self.shell.route {
                        ScreenRoute::Library { .. } => {
                            let l = &self.library;
                            l.search.versions.is_none()
                                && l.sort_menu.is_none()
                                && l.song_menu.is_none()
                        }
                        ScreenRoute::GetReady { .. } | ScreenRoute::GetSongs { .. } => true,
                        ScreenRoute::Sessions { session_id } => session_id.is_some(),
                        _ => false,
                    }
                };
                heard.then_some(UiSoundKind::Tab)
            }
            _ => None,
        }
    }

    /// An action of the keyboard or a pad: does it and plays its sound.
    pub fn handle_action(&mut self, action: SemanticAction) {
        let sound = self.ui_sound(&action);
        if action == SemanticAction::Confirm {
            crate::design::motion::press(self.last_t);
        }
        let mut sound = sound;
        if let SemanticAction::Move(way) = action {
            if self.step(way, false) {
                sound = None;
            }
        } else {
            self.act(action);
        }
        if let Some(kind) = sound {
            self.backend.play_ui_sound(kind);
        }
    }

    /// A press, or what is held repeats: a slider goes faster and faster, from one end to the other in about a second.
    fn press_on(&mut self, again: bool) {
        self.coast = 0.0;
        self.repeats = if again { self.repeats + 1 } else { 0 };
        self.stride = match self.repeats {
            0..=2 => crate::design::kit::STEP,
            3..=4 => 10,
            _ => 20,
        };
    }

    /// The slider of percents being adjusted: its value, and the least and the most of it.
    fn slider(&self) -> Option<(i32, i32, i32)> {
        if self.covered() {
            return None;
        }
        let percent = |v: i32| (v, 0, 100);
        match self.shell.route {
            ScreenRoute::Settings { .. } => screens::settings::slider_now(self),
            ScreenRoute::GetReady { .. } => screens::get_ready::slider_now(self).map(percent),
            ScreenRoute::Sing { .. } => screens::sing::slider_now(self).map(percent),
            _ => None,
        }
    }

    /// A thumb on the trackpad takes the slider along, a percent at a time, and pulls at it past its end.
    pub fn slide(&mut self, slide: &backend::trackpad::PadSlideEvent) {
        /// Past the end this much of its values stretches it all the way.
        const STRETCH: f32 = 0.15;
        /// A pull starts this far into that. A thumb that only lies there trembles.
        const PULLED: f32 = 0.25;
        let Some((v, min, max)) = self.slider() else {
            return;
        };
        let range = (max - min) as f32;
        self.coast = 0.0;
        let to = v as f32 + self.slid + slide.dx * ACROSS * range;
        let on = to.clamp(min as f32, max as f32);
        let next = on.round() as i32;
        self.slider_to(v, next, min, max);
        let past = (to - on).clamp(-STRETCH * range, STRETCH * range);
        if slide.touching && slide.dx == 0.0 {
            // A new touch, which may lie down at the end
            self.ended = v == min || v == max;
            self.pulled = false;
        } else if past.abs() > PULLED * STRETCH * range && !self.pulled {
            self.pulled = true;
            self.ended = true;
            self.end_due = Some((false, -1.0));
        }
        self.slid = on - next as f32 + past;
        if !slide.touching && past == 0.0 {
            let speed = slide.speed * ACROSS * range;
            if speed.abs() > COAST_FROM * range {
                self.coast = speed.clamp(-2.0 * range, 2.0 * range);
            }
        }
        if !slide.touching && self.coast == 0.0 {
            self.slid = 0.0;
        }
        crate::design::kit::slide(slide.touching || self.coast != 0.0);
        let over = past / (STRETCH * range);
        self.input.on_slide(slide.family, over, slide.touching);
    }

    /// Takes the slider from `v` to `next`, with a tick every ten percent and at the ends.
    fn slider_to(&mut self, v: i32, next: i32, min: i32, max: i32) {
        if next != v {
            match self.shell.route {
                ScreenRoute::Settings { .. } => screens::settings::slide_to(self, next),
                ScreenRoute::GetReady { .. } => screens::get_ready::slide_to(self, next),
                _ => screens::sing::slide_to(self, next),
            }
            // Every ten percent, and at the ends
            let at_end = next == min || next == max;
            // A thumb that trembles at the end hasn't left it
            let near = (next - min).min(max - next) < 3;
            let end = (at_end || !near) && self.runs_into_end(at_end, false);
            self.pulled |= end;
            if end || next.div_euclid(10) != v.div_euclid(10) {
                if end {
                    self.end_due = Some((false, -1.0));
                } else {
                    crate::gamepad::step_done(crate::gamepad::StepDone {
                        stick: false,
                        nowhere: false,
                        felt: true,
                        end: false,
                    });
                }
            }
        }
    }

    /// The pad bumps for a value at its end where the control has stretched the furthest. Tells whether that is to come.
    fn stretch_on(&mut self) -> bool {
        let Some((stick, most)) = self.end_due else {
            return false;
        };
        let stretch = self.input.touch.thumb().x.abs();
        if stretch > most + 0.002 && stretch < 0.97 {
            self.end_due = Some((stick, stretch));
            return true;
        }
        self.end_due = None;
        crate::gamepad::step_done(crate::gamepad::StepDone {
            stick,
            nowhere: false,
            felt: false,
            end: true,
        });
        false
    }

    /// Whether the pad bumps now for a value that is `at_end`: once as it gets there, and for every new push against it.
    fn runs_into_end(&mut self, at_end: bool, push: bool) -> bool {
        let bumps = at_end && (push || !self.ended);
        self.ended = at_end;
        bumps
    }

    /// Whether the value being adjusted went to its end on the side `way`, or was there: `nowhere`.
    fn value_ends(&self, way: i32, nowhere: bool) -> bool {
        let there = |(v, min, max)| if way < 0 { v == min } else { v == max };
        way != 0 && self.adjusts() && (nowhere || self.slider().is_some_and(there))
    }

    /// The slider runs on after a flick, slower and slower. At its end it swings a little past. Tells whether it runs.
    fn coast_on(&mut self, dt: f64) -> bool {
        if self.coast == 0.0 {
            return false;
        }
        let Some((v, min, max)) = self.slider() else {
            self.coast = 0.0;
            return false;
        };
        let range = (max - min) as f32;
        let to = v as f32 + self.slid + self.coast * dt as f32;
        let on = to.clamp(min as f32, max as f32);
        let next = on.round() as i32;
        self.slid = on - next as f32;
        self.slider_to(v, next, min, max);
        if to != on {
            // The faster it came, the further
            self.input
                .touch
                .swing((self.coast / range).clamp(-1.0, 1.0));
            self.coast = 0.0;
        } else {
            self.coast *= (-dt as f32 / COAST_S).exp();
            if self.coast.abs() < 0.04 * range {
                self.coast = 0.0;
            }
        }
        if self.coast == 0.0 {
            self.slid = 0.0;
            crate::design::kit::slide(false);
        }
        true
    }

    /// A move by a key or the D-pad. Tells whether it went nowhere: then what has the focus gives way a little, on the
    /// D-pad for as long as it is held. `again`: it is still down from before.
    fn step(&mut self, way: Direction, again: bool) -> bool {
        let pad = self.input.device == InputDevice::Pad;
        self.press_on(again);
        // A value bumps by itself for a key
        crate::design::motion::repeats(pad || again);
        let from = self.mark();
        self.act(SemanticAction::Move(way));
        crate::design::motion::repeats(false);
        let nowhere = from == self.mark();
        if !nowhere {
            self.input.touch.let_go();
        } else if (pad || !self.adjusts() && !again) && !self.singing() && !self.input.touch.bumps()
        {
            self.input.touch.bump(way, pad);
        }
        let side = match way {
            Direction::Left => -1,
            Direction::Right => 1,
            _ => 0,
        };
        let at_end = self.value_ends(side, nowhere);
        if self.runs_into_end(at_end, !again) && pad {
            self.end_due = Some((true, -1.0));
        }
        nowhere
    }

    /// A key or a D-pad direction that is held down: what moves goes on without a sound, all else happens once per press.
    pub fn repeat_action(&mut self, action: SemanticAction) {
        use SemanticAction as A;
        let moves = matches!(
            action,
            A::Move(_) | A::Scroll(_) | A::JumpPrev | A::JumpNext
        );
        if self.singing() || !moves {
            return;
        }
        if let A::Move(way) = action {
            self.step(way, true);
        } else {
            self.act(action);
        }
    }

    /// While a song is sung thumbs brush over the trackpads, and a skip would jump in it.
    fn trackpads_rest(&self) -> bool {
        self.singing() && !self.covered()
    }

    /// In a song that isn't paused. There one press skips once.
    fn singing(&self) -> bool {
        matches!(self.shell.route, ScreenRoute::Sing { .. }) && !self.sing.paused_menu
    }

    /// A swipe on a pad's trackpad and its stick move the focus like the D-pad. A quick swipe takes several steps and is
    /// heard once, a held stick only as it is pushed, and neither where it goes no further. Tells whether it was heard.
    pub fn swipe(&mut self, swipe: &backend::trackpad::PadSwipeEvent) -> bool {
        if swipe.repeat && self.singing() || !swipe.stick && self.trackpads_rest() {
            return false;
        }
        let mut swipe = swipe.clone();
        if !self.on_shelf() {
            // Only the shelf goes both ways. In a list a crooked push would change a value on its way
            if swipe.upright && swipe.dy != 0 {
                swipe.dx = 0;
            } else if swipe.dx != 0 {
                swipe.dy = 0;
            }
        }
        let steps = self.input.translate_swipe(&swipe);
        let Some(first) = steps.first() else {
            return false;
        };
        let sound = self.ui_sound(&SemanticAction::Move(*first));
        let from = self.mark();
        self.press_on(swipe.repeat);
        // The control follows the thumb at its end, without a bump
        crate::design::motion::repeats(true);
        self.input.swiping = true;
        for dir in steps {
            self.act(SemanticAction::Move(dir));
        }
        self.input.swiping = false;
        crate::design::motion::repeats(false);
        let nowhere = from == self.mark();
        let felt = !swipe.repeat && !nowhere;
        if !swipe.stick && !nowhere {
            self.input.touch.swiped();
        }
        let at_end = self.value_ends(swipe.dx, nowhere);
        let end = self.runs_into_end(at_end, !swipe.repeat);
        crate::gamepad::step_done(crate::gamepad::StepDone {
            stick: swipe.stick,
            nowhere,
            felt: felt && !end,
            end: false,
        });
        if end {
            self.end_due = Some((swipe.stick, -1.0));
        }
        if let Some(kind) = sound.filter(|_| felt) {
            self.backend.play_ui_sound(kind);
        }
        felt
    }

    /// How much what has the focus gives way to a thumb across, and up and down: in full where a move leads on, a little
    /// where it doesn't.
    fn leads(&self, x: f32, y: f32) -> (f32, f32) {
        const LITTLE: f32 = 0.25;
        if self.input.touch.thumb().rest == 0.0 {
            // No thumb: a bump, which is small already
            return (1.0, 1.0);
        }
        if self.dialog.is_some() {
            return (1.0, LITTLE);
        }
        if self.covered() {
            return (LITTLE, 1.0);
        }
        if self.adjusts() {
            // The control moves instead of its row
            return (0.0, 0.0);
        }
        match self.shell.route {
            ScreenRoute::MainMenu => {
                let at = self.menu_at();
                let ends = if x < 0.0 {
                    at.index() == 0
                } else {
                    at == MainMenuEntry::from_index(at.index() + 1)
                };
                (if ends { LITTLE } else { 1.0 }, LITTLE)
            }
            ScreenRoute::Library { .. } | ScreenRoute::GetReady { .. } => (1.0, 1.0),
            // Over the first row is the list's edge
            ScreenRoute::Settings { .. } if self.settings_ui.row() == 0 && y < 0.0 => (LITTLE, 0.0),
            _ => (LITTLE, 1.0),
        }
    }

    /// All that a move can change on the screen: the same after it as before, it went nowhere.
    fn mark(&self) -> String {
        let over = [
            self.dialog.as_ref().map(|d| d.mark()),
            self.picker.as_ref().map(|p| p.mark()),
            self.file_picker.as_ref().map(|p| p.mark()),
            self.mic_setup.as_ref().map(|c| c.mark()),
            self.about_card.as_ref().map(|c| c.mark()),
        ];
        let screen = match self.shell.route {
            ScreenRoute::MainMenu => format!("{:?}", self.menu_at().index()),
            ScreenRoute::Library { .. } => {
                let l = &self.library;
                let versions = l.search.versions.as_ref().map(|v| v.1);
                let lists = (l.sort_menu, l.song_menu, versions);
                format!("{} {lists:?} {:?}", l.idx, l.search.focus)
            }
            ScreenRoute::GetReady { .. } => {
                let g = &self.get_ready;
                let values = (g.key_shift, g.guide_vocal_pct, g.singers_pct);
                format!(
                    "{:?} {values:?} {:?} {:?}",
                    g.focus, g.adjusting, g.data.slots
                )
            }
            ScreenRoute::Sing { .. } => {
                let p = &self.sing;
                let values = (p.pause_key, p.pause_vocal, p.pause_singers);
                format!("{} {} {values:?} {}", p.paused_menu, p.pause_idx, p.song_ms)
            }
            ScreenRoute::Results { .. } => format!("{:?}", self.results.focus),
            ScreenRoute::Sessions { .. } => self.sessions_ui.mark(),
            ScreenRoute::Settings { .. } => {
                format!("{} {:?}", self.settings_ui.mark(), self.backend.settings)
            }
            ScreenRoute::GetSongs { .. } => format!("{}", self.get_songs_idx),
        };
        format!("{over:?} {:?} {screen}", self.shell.overlays)
    }

    /// The songs of the Library have the focus, with nothing over them.
    pub fn on_shelf(&self) -> bool {
        matches!(self.shell.route, ScreenRoute::Library { .. })
            && !self.covered()
            && self.shell.overlays.is_empty()
            && self.library.spot().is_some()
    }

    /// Left and Right change a value now, rather than the focus.
    fn adjusts(&self) -> bool {
        match self.shell.route {
            ScreenRoute::Settings { .. } => self.settings_ui.adjusts(),
            ScreenRoute::GetReady { .. } => self.get_ready.adjusting.is_some(),
            ScreenRoute::Sing { .. } => self.sing.adjusting.is_some(),
            _ => false,
        }
    }

    /// How many cards and dialogs lie over the screen. The view draws them in this order.
    fn layers(&self) -> usize {
        let open = [
            self.file_picker.is_some(),
            self.about_card.is_some(),
            self.mic_setup.is_some(),
            self.picker.is_some(),
            self.dialog.is_some(),
        ];
        open.into_iter().filter(|o| *o).count()
    }

    /// A card or a dialog lies over the screen and listens instead of it.
    fn covered(&self) -> bool {
        self.layers() > 0
    }

    fn act(&mut self, action: SemanticAction) {
        // The shelf scrolls by rows; in other lists the right stick goes on like the D-pad
        if let SemanticAction::Scroll(by @ (-1 | 1)) = action {
            let lists = match self.shell.route {
                ScreenRoute::MainMenu | ScreenRoute::Sing { .. } | ScreenRoute::GetReady { .. } => {
                    self.covered()
                }
                ScreenRoute::Library { .. } => !self.on_shelf(),
                _ => true,
            };
            if lists {
                let way = if by > 0 {
                    Direction::Down
                } else {
                    Direction::Up
                };
                return self.act(SemanticAction::Move(way));
            }
        }
        if crate::design::dialog::handle(self, &action)
            || crate::design::pickers::handle(self, &action)
            || screens::file_picker::handle(self, &action)
            || screens::mic_setup::handle(self, &action)
            || screens::about_cards::handle(self, &action)
        {
            return;
        }
        // Back always pops active overlays first (search, song menu, emoji picker, pause)
        if action == SemanticAction::Back
            && matches!(self.shell.route, ScreenRoute::Library { .. })
            && screens::library::handle(self, action)
        {
            return;
        }
        if action == SemanticAction::Back
            && matches!(self.shell.route, ScreenRoute::GetReady { .. })
            && self.shell.overlays.is_empty()
        {
            screens::get_ready::handle(self, action);
            return;
        }
        if action == SemanticAction::Back {
            if matches!(self.shell.route, ScreenRoute::Sing { .. }) {
                screens::sing::handle(self, action);
                return;
            }
            if matches!(self.shell.route, ScreenRoute::Settings { .. })
                && self.shell.overlays.is_empty()
            {
                screens::settings::handle(self, action);
                return;
            }
            self.dispatch(ShellAction::Back);
            return;
        }

        match self.shell.route.clone() {
            ScreenRoute::MainMenu => match action {
                SemanticAction::Move(Direction::Left | Direction::Up) => {
                    self.focus_menu(MainMenuEntry::from_index(
                        self.menu_at().index().saturating_sub(1),
                    ));
                }
                SemanticAction::Move(Direction::Right | Direction::Down) => {
                    self.focus_menu(MainMenuEntry::from_index(self.menu_at().index() + 1));
                }
                SemanticAction::Confirm => match self.menu_at() {
                    MainMenuEntry::Sing => {
                        self.dispatch(ShellAction::Navigate(ShellTransition::SwitchTab {
                            tab: TabRoute::Library,
                            get_songs_tab: None,
                            section: None,
                            shelf: None,
                            session_id: None,
                        }))
                    }
                    MainMenuEntry::Sessions => {
                        self.dispatch(ShellAction::Navigate(ShellTransition::SwitchTab {
                            tab: TabRoute::Sessions,
                            get_songs_tab: None,
                            section: None,
                            shelf: None,
                            session_id: None,
                        }))
                    }
                    MainMenuEntry::Settings => {
                        self.dispatch(ShellAction::Navigate(ShellTransition::SwitchTab {
                            tab: TabRoute::Settings,
                            get_songs_tab: None,
                            section: None,
                            shelf: None,
                            session_id: None,
                        }))
                    }
                    MainMenuEntry::Quit => self.quit(),
                },
                _ => {}
            },
            ScreenRoute::Library { .. } => {
                screens::library::handle(self, action);
            }
            ScreenRoute::GetReady { .. } => screens::get_ready::handle(self, action),
            ScreenRoute::Sing { .. } => screens::sing::handle(self, action),
            ScreenRoute::Results { .. } => screens::results::handle(self, action),
            ScreenRoute::Sessions { .. } => screens::sessions::handle(self, action),
            ScreenRoute::GetSongs { tab } => {
                let cur_tab = tab.unwrap_or(GetSongsTab::Discover);
                let len = match cur_tab {
                    GetSongsTab::Discover => self.store_songs.len(),
                    GetSongsTab::Downloads => self.downloads.len(),
                };
                match action {
                    SemanticAction::Move(Direction::Up) => {
                        self.get_songs_idx = self.get_songs_idx.saturating_sub(1);
                    }
                    SemanticAction::Move(Direction::Down) if len > 0 => {
                        self.get_songs_idx = (self.get_songs_idx + 1).min(len - 1);
                    }
                    SemanticAction::Confirm if cur_tab == GetSongsTab::Discover => {
                        if let Some(song) = self.store_songs.get(self.get_songs_idx) {
                            let msg = format!("Queued download: {}", song.title);
                            self.push_toast(msg, ToastKind::Success);
                        }
                    }
                    _ => {}
                }
            }
            ScreenRoute::Settings { .. } => screens::settings::handle(self, action),
        }
    }
}

pub fn init() -> EncoreApp {
    let args = rune::extra_args();
    let video_src = args
        .windows(2)
        .find(|w| w[0] == "--video-src")
        .map(|w| w[1].clone());
    let demo_covers_dir = args
        .windows(2)
        .find(|w| w[0] == "--demo-covers")
        .map(|w| w[1].clone());
    // Avoid grabbing hardware audio/gamepad streams when invoked strictly for headless testing
    let headless_flag =
        std::env::args().any(|a| matches!(a.as_str(), "--snap" | "--tree" | "--video"));
    let mut app = EncoreApp::new(!headless_flag);
    if let Some(dir) = demo_covers_dir {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            let mut paths: Vec<String> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    matches!(
                        p.extension()
                            .and_then(|s| s.to_str())
                            .map(|s| s.to_ascii_lowercase())
                            .as_deref(),
                        Some("jpg") | Some("jpeg") | Some("png") | Some("webp")
                    )
                })
                .map(|p| p.to_string_lossy().to_string())
                .collect();
            paths.sort();
            if !paths.is_empty() {
                for (i, song) in app.songs.iter_mut().enumerate() {
                    song.cover_path = Some(paths[i % paths.len()].clone());
                }
            }
        }
    }
    if args.iter().any(|a| a == "--kitchen-sink") {
        app.kitchen_sink = true;
    }
    if let Some(path) = video_src {
        if let Some(song) = app.songs.first_mut() {
            song.video_path = Some(path.clone());
        }
        app.sing.video_stream =
            backend::video::FfmpegVideoStream::start(&path, 0.0, 0.0, Default::default()).ok();
    }
    app
}

pub fn setup(app: &mut EncoreApp, waker: Waker) {
    app.waker = Some(waker.clone());
    crate::driver::listen(waker.clone());
    app.assets.on_cover(waker.clone());
    app.backend.events.set_waker(waker);
}

pub fn poll(app: &mut EncoreApp, t: f64, tx: &mut Tx) -> bool {
    // After a rest the first step is one frame long, not the whole rest
    let dt = (t - app.frame_t).clamp(0.0, 0.05);
    app.frame_t = t;
    app.last_t = t;
    let placing = app.placed.poll(
        crate::backend::window::Placing::of(&app.backend.settings),
        t,
        tx,
    );
    crate::driver::poll(app);
    crate::gamepad::trackpads_off(app.trackpads_rest());
    let slides = app.slider().is_some();
    crate::gamepad::trackpads_slide(slides);
    if !slides {
        (app.slid, app.coast) = (0.0, 0.0);
    }
    if !app.adjusts() {
        app.ended = false;
    }
    if !slides && app.input.device == InputDevice::Pad {
        crate::design::kit::slide(false);
    }
    let mut dirty = app.drain_backend_events();
    dirty |= crate::design::motion::poll(t, tx);
    let mut lands = false;
    dirty |= app.assets.covers_came();
    // Something moves by itself: a window only draws when asked to
    let mut moving = placing || crate::design::motion::pills_moving();
    if screens::moves::poll(app, t) {
        moving = true;
    }
    if matches!(app.shell.route, ScreenRoute::GetReady { .. }) && screens::get_ready::poll(app) {
        moving = true;
    }
    if let Some(t0) = app.quitting {
        if t - t0 >= screens::moves::QUIT_S {
            tx.quit();
        }
        moving = true;
    }
    let still = screens::main_menu::frozen_for_tests() || app.backend.settings.reduce_motion;
    moving |= app.coast_on(dt);
    moving |= app.input.touch.follow(dt);
    moving |= app.stretch_on();
    moving |= screens::library::lift(app, still);
    if matches!(app.shell.route, ScreenRoute::MainMenu)
        && !app.backend.settings.reduce_motion
        && app.songs.iter().any(|s| s.cover_path.is_some())
    {
        // The cover wall drifts.
        moving = true;
    }
    if matches!(app.shell.route, ScreenRoute::Library { .. }) {
        let gliding = app.library.tick(dt, still);
        if screens::library::poll(app, still, tx) || gliding {
            moving = true;
        }
    } else if app.library.preview.take().is_some() {
        // Only the Library plays it: Get Ready has a Preview button of its own
        app.backend.preview_stop();
    }
    // Toasts leave on their own after their time
    if matches!(app.shell.route, ScreenRoute::Sing { .. }) {
        // Toasts are held while singing: their time starts afterwards
        app.toast_since.clear();
    } else if !app.shell.toasts.is_empty() {
        for toast in app.shell.toasts.clone() {
            let since = *app.toast_since.entry(toast.id.clone()).or_insert(t);
            let left = toast.duration_ms as f64 / 1000.0 - (t - since);
            if left > 0.0 {
                tx.wake_after(std::time::Duration::from_secs_f64(left));
            } else {
                app.toast_since.remove(&toast.id);
                app.dispatch(ShellAction::RemoveToast(toast.id));
                dirty = true;
            }
        }
    } else if !app.toast_since.is_empty() {
        app.toast_since.clear();
    }
    dirty |= screens::settings::poll(app);
    if let Some((scroller, row)) = app.settings_ui.reveal.take() {
        // A list that just opened is simply there; within one it glides
        if app.settings_ui.revealed_in != scroller || crate::design::motion::still() {
            lands = true;
            app.settings_ui.revealed_in = scroller.clone();
        }
        tx.scroll_into_view_in(scroller, row);
        dirty = true;
    }
    dirty |= screens::about_cards::poll(app, tx);
    moving |= screens::file_picker::waiting(app) || screens::mic_setup::moving(app);
    if screens::sessions::poll(app) {
        moving = true;
    }
    if screens::sessions::counts_time(app) {
        tx.wake_after(std::time::Duration::from_secs(30));
    }
    if let Some(y) = app.sessions_ui.scroll_to.take() {
        tx.scroll_to(screens::sessions::SCROLLER, 0.0, y);
        dirty = true;
    }
    if let Some(id) = app.sessions_ui.reveal.take() {
        tx.scroll_into_view_in(screens::sessions::PAST, format!("past_{id}"));
        dirty = true;
    }
    if let Some(k) = app.focus_field.take() {
        tx.focus(k, false);
        dirty = true;
    }
    if matches!(app.shell.route, ScreenRoute::Results { .. })
        && (screens::results::poll(app) | app.sing.poll_confetti(t))
    {
        moving = true;
    }
    if matches!(app.shell.route, ScreenRoute::Sing { .. }) && app.backend.app_state.is_none() {
        app.sing.tick(dt, &app.chart);
        moving = true;
    } else if matches!(app.shell.route, ScreenRoute::Sing { .. }) {
        // Playback reports come every 40 ms; the clock runs on between them so the lanes move smoothly.
        app.sing.tick_clock(t);
        moving = true;
    }
    let singing = matches!(app.shell.route, ScreenRoute::Sing { .. });
    let hide = app.input.show_focus_ring() || (singing && app.sing.mouse_is_idle());
    app.cursor.poll(hide, app.sing.mouse_at, tx);
    // Nobody touches a controller for a whole song: without this the screen saver comes on, or the display goes dark.
    tx.set_keep_awake(app.singing());
    if moving {
        tx.wake_after(std::time::Duration::ZERO);
    }
    app.polled.set(dirty || moving);
    if lands {
        tx.instant();
    } else if dirty || moving {
        // Rune only moves what an input in its window asked for. The pad comes in here, and so do the mics' levels
        // and what the backend has to say; what moves by them says so itself (`design/motion.rs`).
        tx.animated();
    }
    dirty || moving
}

/// How long quitting may take. The windows are gone by then.
pub const QUIT_LIMIT: std::time::Duration = std::time::Duration::from_secs(8);

/// However Encore quits: its main menu, Cmd+Q, the window's close button or an update.
pub fn on_quit(app: &mut EncoreApp, cleanup: rune::QuitCleanup, _: &mut Tx) {
    app.backend.clean_up(move || {
        crate::driver::clean_up();
        // Rune waits for this, but its own way out would only take longer: audio, gamepads and models close one by one
        let _until_here = cleanup;
        end_process(0);
    });
}

/// Ends Encore from any thread. `exit` first takes the system's libraries apart, and the window's thread, which still
/// uses them, then crashes (libX11 did in 1 of 150 quits). Whatever has to be finished is finished by now.
pub fn end_process(code: i32) -> ! {
    #[cfg(unix)]
    {
        use std::io::Write;
        let _ = std::io::stdout().flush();
        // SAFETY: it only ends the process; no destructor and no exit handler runs
        unsafe { libc::_exit(code) }
    }
    #[cfg(not(unix))]
    std::process::exit(code)
}

/// The wheel brings the mouse back too, wherever it turns.
pub fn on_window_event(app: &mut EncoreApp, ev: &rune::WindowEvent, tx: &mut Tx) -> bool {
    if matches!(ev, rune::WindowEvent::Wheel { .. }) {
        app.last_t = app.last_t.max(tx.clock());
        app.sing.mouse_at = app.last_t;
        if app.input.device != InputDevice::Mouse {
            app.input.on_pointer_move();
            return false;
        }
    }
    tx.live_only();
    false
}

pub fn on_key(app: &mut EncoreApp, ev: &KeyEvent, tx: &mut Tx) -> bool {
    app.last_t = app.last_t.max(tx.clock());
    if app.kitchen_sink {
        if matches!(ev.key, rune::Key::Enter | rune::Key::Escape) {
            app.kitchen_sink = false;
            return true;
        }
        return false;
    }
    // The hidden debug end screen: a made-up round (with Alt, of twelve singers)
    if ev.mods.ctrl
        && ev.mods.shift
        && match &ev.key {
            rune::Key::Command(c) => c.eq_ignore_ascii_case(&'e'),
            rune::Key::Text(t) => t.eq_ignore_ascii_case("e"),
            _ => false,
        }
    {
        screens::results::show_debug_round(app, ev.mods.alt.then_some(12));
        return true;
    }
    // A text field types; only its own keys act
    let in_field = matches!(
        app.dialog,
        Some(crate::design::dialog::Dialog::Prompt { .. })
    ) || crate::design::pickers::field_wanted(app)
        || screens::library::field_wanted(app);
    let action = if in_field {
        app.input.translate_key_in_field(ev)
    } else {
        app.input.translate_key(ev)
    };
    if let Some(mut action) = action {
        // Space pauses on Sing (SingView), where Confirm is Skip
        if matches!(app.shell.route, ScreenRoute::Sing { .. })
            && matches!(&ev.key, rune::Key::Text(s) if s == " ")
        {
            action = SemanticAction::Pause;
        }
        if tx.key_repeat() {
            // Some systems repeat much faster than anyone can follow
            if app.last_t - app.input.repeated_at < KEY_REPEAT_S {
                tx.live_only();
                return true;
            }
            app.input.repeated_at = app.last_t;
            app.repeat_action(action);
        } else {
            app.handle_action(action);
        }
        return true;
    }
    false
}

/// A held key goes on at most this often.
const KEY_REPEAT_S: f64 = 0.08;

pub fn view(app: &EncoreApp, cx: &mut Cx<EncoreApp>) -> El {
    let vp = cx.window_size();
    let m = StageMetrics::fit(vp.0.max(1.0), vp.1.max(1.0));
    crate::design::stage::set_window(m);
    crate::design::tokens::set_stage_scale(m.scale);
    let still = screens::main_menu::frozen_for_tests() || app.backend.settings.reduce_motion;
    crate::design::motion::begin(app.last_t, still, cx.env().scale);
    crate::design::kit::lean(m, &app.input.touch, |x, y| app.leads(x, y), still);
    crate::design::kit::layers_above(app.layers());
    crate::design::dialog::set_blurs(!cx.system_reduced_transparency());
    if let (false, Some(wake)) = (app.polled.replace(false), &app.waker) {
        wake();
    }

    if app.kitchen_sink {
        let ks_el = screens::kitchen_sink::render(m, &app.assets, &app.input, &app.ks);
        return if !app.shell.toasts.is_empty() {
            el().w_full()
                .h_full()
                .child(ks_el)
                .child(toast_stack(m, &app.shell.toasts, false))
        } else {
            ks_el
        };
    }

    use crate::design::motion;
    // What lies over the screen comes and goes beside it, so it can fade out and the screen stays as it is
    let mut layers = el()
        .key("layers")
        .w_full()
        .h_full()
        .child(moving_screen(m, app));
    if matches!(app.shell.route, ScreenRoute::Results { .. }) {
        // Over the screen, not in it: Results fades in, and the confetti falls on as it was
        layers = layers.children(app.sing.confetti(m, app.last_t));
    }
    if let Some(st) = &app.file_picker {
        motion::covered();
        layers = layers.child(motion::layer(
            screens::file_picker::render(m, &app.assets, &app.input, st, app.last_t)
                .key("file_picker"),
        ));
    }
    if app.about_card.is_some() {
        motion::covered();
    }
    if let Some(e) = screens::about_cards::render(m, &app.assets, app) {
        layers = layers.child(motion::layer(e.key("about_card")));
    }
    if app.mic_setup.is_some() {
        motion::covered();
    }
    if let Some(e) = screens::mic_setup::render(m, &app.assets, app) {
        layers = layers.child(motion::layer(e.key("mic_setup")));
    }
    if let Some(p) = &app.picker {
        motion::covered();
        layers = layers
            .child(crate::design::pickers::render(m, &app.assets, &app.input, p).key("picker"));
    }
    if let Some(d) = &app.dialog {
        motion::covered();
        // On a kit screen the overlay covers the body under the top line, elsewhere the whole stage
        let in_body = matches!(
            app.shell.route,
            ScreenRoute::Sessions { .. } | ScreenRoute::GetSongs { .. }
        );
        layers = layers.child(
            crate::design::dialog::render(m, &app.assets, &app.input, d, &app.secret, in_body)
                .key("dialog"),
        );
    }
    let quiet = matches!(app.shell.route, ScreenRoute::Sing { .. }) || app.dialog.is_some();
    let toasts: &[_] = if quiet { &[] } else { &app.shell.toasts };
    let left = matches!(
        app.shell.route,
        ScreenRoute::GetReady { .. } | ScreenRoute::Library { .. }
    );
    let screen = layers.child(toast_stack(m, toasts, left));
    if let (true, Some(wake)) = (motion::wants_poll(), &app.waker) {
        wake();
    }

    // Every screen hears the mouse here first: a real move or a click brings the mouse mode back
    let k = m.px(1.0).max(1e-3);
    // The screens move by curves of their own; Rune's default springs and fades stay out of it
    el().key("app")
        .w_full()
        .h_full()
        .instant_changes()
        .motion(crate::design::motion::colors(0.15))
        .on_pointer_move_local(move |a: &mut EncoreApp, p, tx| {
            a.last_t = a.last_t.max(tx.clock());
            a.sing.mouse_at = a.last_t;
            // The cover under the pointer hears it next
            let left = a.input.pointer_left();
            if !a.input.pointer_at(p.window_x / k, p.window_y / k) && !left {
                tx.live_only();
            }
        })
        .on_any_press(|a: &mut EncoreApp, _b, _p, tx| {
            a.last_t = a.last_t.max(tx.clock());
            a.sing.mouse_at = a.last_t;
            a.input.on_pointer_move();
        })
        .child(screen)
}

/// One screen, whole.
fn screen_el(
    m: StageMetrics,
    app: &EncoreApp,
    route: &ScreenRoute,
    menu: screens::moves::MenuParts,
    parts: screens::moves::Parts,
    fly: Option<(f32, &[u32])>,
) -> El {
    let still = screens::main_menu::frozen_for_tests() || app.backend.settings.reduce_motion;
    match route {
        ScreenRoute::MainMenu => screens::main_menu::render(
            m,
            &app.assets,
            &app.input,
            &app.songs,
            app.menu_at(),
            app.last_t,
            app.backend.settings.reduce_motion,
            APP_VERSION,
            menu,
        ),
        ScreenRoute::Library { .. } => screens::library::render(m, app, still, parts),
        ScreenRoute::GetReady { .. } => screens::get_ready::render(
            m,
            &app.assets,
            &app.input,
            app.active_song(),
            &app.get_ready,
            app.active_session_name(),
            parts,
        ),
        ScreenRoute::Sing { .. } => screens::sing::render(
            m,
            &app.assets,
            &app.input,
            app.active_song(),
            &app.chart,
            &app.sing,
            fly,
        ),
        ScreenRoute::Results { .. } => screens::results::render(
            m,
            &app.assets,
            &app.input,
            app.active_song(),
            &app.results,
            parts,
        ),
        ScreenRoute::Sessions { session_id } => screens::sessions::render(
            m,
            &app.assets,
            &app.input,
            &app.sessions_ui,
            session_id.as_deref(),
            app.dialog.is_some() || app.picker.is_some(),
        ),
        ScreenRoute::GetSongs { tab } => screens::get_songs::render(
            m,
            &app.assets,
            &app.input,
            tab.unwrap_or(GetSongsTab::Discover),
            &app.store_songs,
            &app.downloads,
            app.get_songs_idx,
            &app.store_search_edit,
        ),
        ScreenRoute::Settings { .. } => screens::settings::render(m, &app.assets, app, APP_VERSION),
    }
}

/// The screen on show, with the move into it when one plays (`screens/moves.rs`).
fn moving_screen(m: StageMetrics, app: &EncoreApp) -> El {
    use screens::moves::{self, MenuParts, MoveKind, Parts};
    let layer = |key: &'static str| el().key(key).w_full().h_full().absolute(0.0, 0.0);
    let route = &app.shell.route;
    let uses_shared_ground = |r: &ScreenRoute| {
        matches!(
            r,
            ScreenRoute::Library { .. }
                | ScreenRoute::GetReady { .. }
                | ScreenRoute::Results { .. }
        )
    };
    let shared_ground = uses_shared_ground(route)
        || app
            .route_move
            .as_ref()
            .is_some_and(|mv| uses_shared_ground(&mv.from));
    let mut root = el()
        .w_full()
        .h_full()
        .fill(crate::design::tokens::stage())
        .clip_rounded(0.0);
    if shared_ground {
        // Keep the cached grain ground at a stable node across the glides, so
        // ending the move neither remounts the screen root nor misses the grain GPU cache.
        root = root.child(crate::design::kit::stage_ground(&app.assets));
    }
    let Some(mv) = app.route_move.as_ref() else {
        let menu = app.quitting.map_or(MenuParts::REST, |t0| {
            MenuParts::quitting((app.last_t - t0) as f32)
        });
        return root.child(layer("screen").child(screen_el(
            m,
            app,
            route,
            menu,
            Parts::REST,
            None,
        )));
    };
    let t = moves::time(app, mv);
    match mv.kind {
        MoveKind::Glide => {
            let g = moves::glide(t, matches!(route, ScreenRoute::Library { .. }));
            let draw = |r: &ScreenRoute, p: Parts| screen_el(m, app, r, MenuParts::REST, p, None);
            root.child(layer("leaving").inert().child(draw(&mv.from, g.leaving)))
                .child(layer("screen").child(draw(route, g.arriving)))
                .child(
                    layer("leaving_card")
                        .inert()
                        .child(draw(&mv.from, g.leaving_card)),
                )
                .child(
                    layer("arriving_card")
                        .inert()
                        .child(draw(route, g.arriving_card)),
                )
        }
        MoveKind::Flight => {
            let order: Vec<u32> = app
                .get_ready
                .data
                .slots
                .iter()
                .map(|s| s.mic_number)
                .collect();
            let sing = screen_el(
                m,
                app,
                route,
                MenuParts::REST,
                Parts::REST,
                Some((t, &order)),
            );
            root.child(layer("leaving").inert().child(screen_el(
                m,
                app,
                &mv.from,
                MenuParts::REST,
                moves::under_flight(t),
                None,
            )))
            .child(layer("screen").child(sing).opacity(moves::rise(t).stage))
            .child(layer("flight").inert().child(flight(m, app, t)))
        }
        kind => {
            let (o, s) = moves::arriving(kind, t);
            let menu = if kind == MoveKind::ToMenu {
                MenuParts::arriving(t)
            } else {
                MenuParts::REST
            };
            let r = root.child(
                layer("screen")
                    .child(screen_el(m, app, route, menu, Parts::REST, None))
                    .opacity(o)
                    .scale(s),
            );
            if kind == MoveKind::Arrive {
                return r;
            }
            let (o, s) = moves::leaving(kind, t);
            let menu = if kind == MoveKind::FromMenu {
                MenuParts::leaving(t)
            } else {
                MenuParts::REST
            };
            let mut leaving = layer("leaving")
                .inert()
                .child(screen_el(m, app, &mv.from, menu, Parts::REST, None))
                .opacity(o)
                .scale(s);
            if kind == MoveKind::ToMenu && uses_shared_ground(&mv.from) {
                leaving = leaving.fill(crate::design::tokens::stage());
            }
            r.child(leaving)
        }
    }
}

/// The flight from Get Ready into Sing: the song card shrinks into the title's cover, each singer's row into their pill.
fn flight(m: StageMetrics, app: &EncoreApp, t: f32) -> El {
    use crate::design::tokens;
    use screens::moves;
    let mut l = el().w_full().h_full();
    let song = app.active_song();
    let place = |r: moves::Rect| el().absolute(r[0], r[1]).size(r[2], r[3]);
    let cover = song
        .cover_path
        .as_deref()
        .and_then(|p| app.assets.load_cover(p));
    if let Some(px) = &cover {
        let (card, from, to) = moves::card_rects(m);
        let (k, o) = moves::card_flight(t);
        if k < 1.0 {
            l = l
                .child(
                    place(moves::between(card, to, k))
                        .radius(m.px(28.0 - 12.0 * k))
                        .fill(tokens::card_color(Some(&song.accent_hex)))
                        .opacity(o),
                )
                .child(
                    place(moves::between(from, to, k))
                        .clip_rounded(m.px(16.0))
                        .pixels_fit(px, rune::SurfaceFit::Fill),
                );
        }
    }
    for (i, slot) in app.get_ready.data.slots.iter().enumerate() {
        let (k, row_face, pill_face) = moves::row_flight(t, i);
        let Some(&from) = app.get_ready.row_rects.get(&slot.mic_number) else {
            continue;
        };
        let to = app.sing.card_rects.get(&slot.mic_number).copied();
        if k >= 1.0 || (to.is_none() && k > 0.0) {
            continue;
        }
        let to = to.unwrap_or(from);
        let face = |r: moves::Rect, o: f32, e: El| {
            el().absolute(0.0, 0.0).size(r[2], r[3]).opacity(o).child(e)
        };
        let mut ghost = place(moves::between(from, to, k))
            .clip_rounded(m.px(16.0 + 4.0 * k))
            .fill(tokens::hexa("#211d1a", 1.0 - 0.14 * k));
        if row_face > 0.0 {
            ghost = ghost.child(face(
                from,
                row_face,
                screens::get_ready::singer_row(m, &app.assets, &app.get_ready, slot, false, false),
            ));
        }
        if pill_face > 0.0 {
            if let Some(p) =
                screens::sing::pill(m, &app.assets, &app.chart, &app.sing, slot.mic_number)
            {
                ghost = ghost.child(face(
                    to,
                    pill_face,
                    el().w_full().h_full().child(p.w_full()),
                ));
            }
        }
        l = l.child(ghost);
    }
    l
}

/// A song near its first lines with whoever is on Get Ready, `now` seconds on the clock.
fn sing_moment(a: &mut EncoreApp, now: f64) {
    a.shell.route = ScreenRoute::Sing {
        song_id: a.active_song_id.clone(),
        key_shift: 0,
        duet: false,
    };
    let data = a.get_ready.data.clone();
    a.sing.setup(&data, &a.chart);
    a.sing.singers = [(1, "Mia", "cyan"), (2, "Jonas", "pink")]
        .map(|(mic, name, c)| screens::sing::SingSinger {
            mic,
            part: 0,
            name: name.into(),
            color: crate::design::tokens::mic_color(c),
            emoji: None,
        })
        .to_vec();
    a.sing.song_ms = 3_000.0;
    a.sing.playing = false;
    a.sing.now = now;
}

pub fn scenes() -> &'static [(&'static str, fn(&mut EncoreApp))] {
    &[
        ("kitchen-sink", |a| {
            a.kitchen_sink = true;
        }),
        ("main-menu", |a| {
            a.kitchen_sink = false;
            a.shell.route = ScreenRoute::MainMenu;
            a.menu_focus = Some(MainMenuEntry::Sing);
        }),
        ("main-menu-settings", |a| {
            a.kitchen_sink = false;
            a.shell.route = ScreenRoute::MainMenu;
            a.menu_focus = Some(MainMenuEntry::Settings);
        }),
        ("main-menu-empty", |a| {
            a.kitchen_sink = false;
            a.songs.clear();
            a.shell.route = ScreenRoute::MainMenu;
            a.menu_focus = Some(MainMenuEntry::Settings);
        }),
        ("library", |a| {
            a.shell.route = ScreenRoute::Library { shelf: None };
            a.library.idx = 0;
        }),
        ("library-favorites", |a| {
            a.shell.route = ScreenRoute::Library { shelf: None };
            a.library.shelf = "Favorites".into();
            a.library.refresh(&a.backend, &a.songs);
        }),
        ("library-search", |a| {
            a.shell.route = ScreenRoute::Library { shelf: None };
            a.shell.overlays = vec![OverlayId::Search];
            a.search_edit = TextEdit::new("night");
        }),
        ("library-menu", |a| {
            a.shell.route = ScreenRoute::Library { shelf: None };
            a.shell.overlays = vec![OverlayId::SongMenu];
            a.library.idx = 0;
        }),
        ("library-empty", |a| {
            a.shell.route = ScreenRoute::Library { shelf: None };
            a.search_edit = TextEdit::new("zzzz-no-match");
        }),
        ("get-ready-solo-1", |a| {
            a.shell.route = ScreenRoute::GetReady {
                song_id: "midnight-lights".into(),
                from: GetReadyFrom::Library,
            };
            a.get_ready.duet = false;
            a.mics.truncate(1);
            if let Some(m) = a.mics.first_mut() {
                m.level = 0.58;
            }
        }),
        ("get-ready-solo-4", |a| {
            a.shell.route = ScreenRoute::GetReady {
                song_id: "midnight-lights".into(),
                from: GetReadyFrom::Library,
            };
            a.get_ready.duet = false;
            if let Some(m) = a.mics.get_mut(0) {
                m.level = 0.72;
            }
            if let Some(m) = a.mics.get_mut(1) {
                m.level = 0.34;
            }
            if let Some(m) = a.mics.get_mut(2) {
                m.connected = false;
            }
        }),
        ("get-ready", |a| {
            a.shell.route = ScreenRoute::GetReady {
                song_id: "midnight-lights".into(),
                from: GetReadyFrom::Library,
            };
            a.get_ready.duet = true;
            if let Some(m) = a.mics.get_mut(0) {
                m.level = 0.55;
            }
        }),
        ("get-ready-name-picker", |a| {
            a.shell.route = ScreenRoute::GetReady {
                song_id: "midnight-lights".into(),
                from: GetReadyFrom::Library,
            };
            a.get_ready.duet = true;
            if let Some(mic) = a.get_ready.data.slots.first().map(|s| s.mic_number) {
                screens::get_ready::open_names(a, mic);
            }
        }),
        ("get-ready-emoji-picker", |a| {
            a.shell.route = ScreenRoute::GetReady {
                song_id: "midnight-lights".into(),
                from: GetReadyFrom::Library,
            };
            a.get_ready.duet = true;
            crate::design::pickers::open_emojis(
                a,
                "Clara".into(),
                "red".into(),
                None,
                Default::default(),
                |_, _| {},
            );
        }),
        ("sing", |a| {
            a.shell.route = ScreenRoute::Sing {
                song_id: "midnight-lights".into(),
                key_shift: 0,
                duet: false,
            };
            a.sing.duet = false;
            a.sing.song_ms = 2400.0;
            a.sing.score_p1 = 3840;
            a.sing.live_score_p1.set("3,840");
        }),
        ("sing-duet", |a| {
            a.shell.route = ScreenRoute::Sing {
                song_id: "midnight-lights".into(),
                key_shift: 0,
                duet: true,
            };
            a.sing.duet = true;
            a.sing.song_ms = 2500.0;
            a.sing.score_p1 = 4210;
            a.sing.score_p2 = 3980;
            a.sing.live_score_p1.set("4,210");
            a.sing.live_score_p2.set("3,980");
        }),
        ("sing-pause", |a| {
            a.shell.route = ScreenRoute::Sing {
                song_id: "midnight-lights".into(),
                key_shift: 0,
                duet: false,
            };
            a.sing.song_ms = 2400.0;
            a.sing.score_p1 = 3840;
            a.sing.live_score_p1.set("3,840");
            a.sing.live_time.set("0:02");
            a.sing.paused_menu = true;
            a.sing.playing = false;
        }),
        ("sing-near-end", |a| {
            a.shell.route = ScreenRoute::Sing {
                song_id: "midnight-lights".into(),
                key_shift: 0,
                duet: false,
            };
            a.sing.duet = false;
            a.sing.song_ms = 20_500.0;
            a.sing.score_p1 = 8940;
            a.sing.live_score_p1.set("8,940");
        }),
        // What only shows for a moment while singing, held still
        ("sing-finale", |a| {
            sing_moment(a, 1.1);
            // Just after the last note
            a.sing.song_ms = 12_600.0;
            a.sing.finale_at = Some(0.0);
        }),
        ("sing-golden", |a| {
            sing_moment(a, 0.3);
            for (mic, golden) in [(1, true), (2, false)] {
                a.sing.ratings.insert(
                    mic,
                    screens::sing::RatingShow {
                        rating: Some(encore_core::scoring::LineRating::Perfect),
                        at: 0.0,
                        silent: false,
                        golden,
                    },
                );
            }
        }),
        ("sing-split-wait", |a| {
            sing_moment(a, 0.3);
            a.sing.waiting_for_split = Some(0.0);
        }),
        ("results-solo", |a| {
            a.shell.route = ScreenRoute::Results {
                result_id: "r-solo".into(),
                song_id: "midnight-lights".into(),
            };
            a.sing.duet = false;
            a.sing.score_p1 = 9640;
            a.sing.score_p2 = 0;
        }),
        ("results", |a| {
            a.shell.route = ScreenRoute::Results {
                result_id: "r1".into(),
                song_id: "midnight-lights".into(),
            };
            a.results.session = Some("Friday Couch Night".into());
            // Everything has come in
            a.results.entered_at = -10.0;
            a.sing.duet = true;
            a.sing.score_p1 = 9420;
            a.sing.score_p2 = 8890;
        }),
        ("results-chart", |a| {
            screens::results::show_round_at(a, 3, 21, 1.0);
        }),
        ("results-chart-race", |a| {
            screens::results::show_round_at(a, 3, 21, 0.55);
        }),
        ("results-chart-solo", |a| {
            screens::results::show_round_at(a, 1, 21, 1.0);
        }),
        ("results-chart-many", |a| {
            screens::results::show_round_at(a, 12, 21, 1.0);
        }),
        ("sessions", |a| {
            a.shell.route = ScreenRoute::Sessions { session_id: None };
        }),
        ("sessions-start", |a| {
            for s in &mut a.sessions {
                s.active = false;
            }
            a.shell.route = ScreenRoute::Sessions { session_id: None };
        }),
        ("sessions-people", |a| {
            for s in &mut a.sessions {
                s.active = false;
            }
            a.shell.route = ScreenRoute::Sessions { session_id: None };
            screens::sessions::show_people(a);
        }),
        ("sessions-forgotten", |a| {
            a.shell.route = ScreenRoute::MainMenu;
            screens::sessions::show_forgotten(a);
        }),
        ("sessions-detail", |a| {
            a.shell.route = ScreenRoute::Sessions {
                session_id: Some("friday-couch".into()),
            };
        }),
        ("sessions-ended", |a| {
            a.shell.route = ScreenRoute::Sessions {
                session_id: Some("new-years-encore".into()),
            };
        }),
        ("sessions-empty", |a| {
            a.sessions.clear();
            a.shell.route = ScreenRoute::Sessions { session_id: None };
        }),
        ("get-songs", |a| {
            a.shell.route = ScreenRoute::GetSongs {
                tab: Some(GetSongsTab::Discover),
            };
        }),
        ("get-songs-downloads", |a| {
            a.shell.route = ScreenRoute::GetSongs {
                tab: Some(GetSongsTab::Downloads),
            };
        }),
        ("settings-mics", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::MICS;
        }),
        ("settings-calibrating", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::MICS;
            screens::settings::refresh(a);
            screens::mic_setup::open_calibrate(a);
        }),
        ("settings-audio", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::AUDIO;
        }),
        ("settings-gameplay", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::GAMEPLAY;
        }),
        ("settings-library", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::LIBRARY;
        }),
        ("settings-stems", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::VOCALS;
        }),
        ("settings-plugins", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::PLUGINS;
        }),
        ("settings-about", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::ABOUT;
            a.about_tab = 0;
        }),
        ("settings-about-changelog", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::ABOUT;
            a.about_tab = 1;
        }),
        ("settings-about-licences", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::ABOUT;
            a.about_tab = 2;
        }),
        ("settings-about-credits", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::ABOUT;
            a.about_tab = 3;
        }),
        ("settings-update", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::ABOUT;
            screens::update_row::changed(a, screens::update_row::example());
        }),
        ("settings-update-install", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::ABOUT;
            a.update_status = Some(screens::update_row::example());
            screens::about_cards::open_install(a);
        }),
        ("settings-update-notes", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::ABOUT;
            a.update_status = Some(screens::update_row::example());
            screens::about_cards::open_whats_new(a, false);
        }),
        ("settings-input-chooser", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::MICS;
        }),
        ("settings-stems-queue", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::VOCALS;
        }),
        ("settings-plugin-page", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            a.settings_ui.section = screens::settings::PLUGINS;
        }),
        ("sing-live-trail", |a| {
            a.shell.route = ScreenRoute::Sing {
                song_id: "midnight-lights".into(),
                key_shift: 0,
                duet: false,
            };
            a.sing.duet = false;
            a.sing.song_ms = 2400.0;
            a.sing.score_p1 = 3840;
            a.sing.live_score_p1.set("3,840");
            a.sing.live_time.set("0:02");
        }),
        ("file-picker", |a| {
            a.shell.route = ScreenRoute::Settings { section: None };
            screens::settings::add_folder(a);
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn the_pad_bumps_once_at_a_values_end_and_for_every_new_push() {
        let mut app = EncoreApp::new(false);
        // On its way there, held on, and pushed again
        let pushes = [(false, true), (true, false), (true, false), (true, true)];
        let bumps = pushes.map(|(end, push)| app.runs_into_end(end, push));
        assert_eq!(bumps, [false, true, false, true]);
        assert!(!app.runs_into_end(false, false));
        assert!(app.runs_into_end(true, false), "there once more");
    }

    #[test]
    fn the_pad_bumps_where_the_control_stretches_the_furthest() {
        let mut app = EncoreApp::new(false);
        app.input.touch.bump(Direction::Right, true);
        app.end_due = Some((true, -1.0));
        let mut frames = 0;
        loop {
            app.input.touch.follow(1.0 / 120.0);
            if !app.stretch_on() {
                break;
            }
            frames += 1;
        }
        let at = app.input.touch.thumb().x;
        assert!(at > 0.48, "not on its way there: {at}");
        assert!((4..20).contains(&frames), "{frames}");
        // Nothing stretches: at once
        app.input.touch = Default::default();
        app.end_due = Some((false, -1.0));
        app.stretch_on();
        assert!(!app.stretch_on() && app.end_due.is_none());
    }

    #[test]
    fn actions_have_the_sounds_of_the_web_app() {
        use SemanticAction as A;
        use UiSoundKind as K;
        let mut app = EncoreApp::new(false);
        app.shell.route = ScreenRoute::MainMenu;
        assert_eq!(app.ui_sound(&A::Move(Direction::Left)), Some(K::Navigate));
        assert_eq!(app.ui_sound(&A::Confirm), Some(K::Confirm));
        assert_eq!(app.ui_sound(&A::Back), None, "the menu has no Back");
        assert_eq!(app.ui_sound(&A::Next), None);
        app.switch_tab(TabRoute::Library);
        assert_eq!(app.ui_sound(&A::Back), Some(K::Cancel));
        assert_eq!(app.ui_sound(&A::Next), Some(K::Tab));
        assert_eq!(app.ui_sound(&A::Secondary), None);
        app.library.sort_menu = Some(0);
        assert_eq!(app.ui_sound(&A::Next), None, "an open list hears no tabs");
        app.library.sort_menu = None;
        app.switch_tab(TabRoute::Settings);
        assert_eq!(app.ui_sound(&A::Prev), None);
    }

    #[test]
    fn full_keyboard_walk_main_menu_to_results_and_back() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut rt = Runtime::new(EncoreApp::new(false), view, (1280.0, 720.0), env);
        rt.frame(0.0);
        assert_eq!(rt.state.shell.route.screen_name(), "main-menu");

        // Confirm Sing -> Library
        rt.state.handle_action(SemanticAction::Confirm);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.shell.route.screen_name(), "library");

        // Move right & toggle favorite on whichever song sits at sorted index 1
        let second_id = rt.state.songs[rt.state.library.order[1]].id.clone();
        let before_fav = rt
            .state
            .songs
            .iter()
            .find(|s| s.id == second_id)
            .unwrap()
            .favorite;
        rt.state
            .handle_action(SemanticAction::Move(Direction::Right));
        rt.state.handle_action(SemanticAction::Secondary);
        rt.frame(1.0 / 60.0);
        let after_fav = rt
            .state
            .songs
            .iter()
            .find(|s| s.id == second_id)
            .unwrap()
            .favorite;
        assert_ne!(after_fav, before_fav);
        assert!(
            rt.state.shell.toasts.is_empty(),
            "the heart is the only sign"
        );

        // Open Get Ready
        rt.state.handle_action(SemanticAction::Confirm);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.shell.route.screen_name(), "get-ready");

        // Key shift up
        rt.state.handle_action(SemanticAction::JumpNext);
        assert_eq!(rt.state.get_ready.key_shift, 1);

        // Start Singing
        rt.state.handle_action(SemanticAction::Confirm);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.shell.route.screen_name(), "sing");

        // Pause toggle & resume
        rt.state.handle_action(SemanticAction::Pause);
        assert!(rt.state.sing.paused_menu);
        rt.state.handle_action(SemanticAction::Back);
        assert!(!rt.state.sing.paused_menu);

        // Pause -> End song -> Results -> Library (without singers there is nobody to score: straight to the Library)
        let scored = !rt.state.sing.singers.is_empty();
        rt.state.handle_action(SemanticAction::Pause);
        rt.state.sing.focus_end_song();
        rt.state.handle_action(SemanticAction::Confirm);
        rt.frame(1.0 / 60.0);
        if scored {
            assert_eq!(rt.state.shell.route.screen_name(), "results");
            rt.state.handle_action(SemanticAction::Back);
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(rt.state.shell.route.screen_name(), "library");

        rt.state.handle_action(SemanticAction::Back);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.shell.route.screen_name(), "main-menu");
    }

    #[test]
    fn the_confetti_falls_on_over_results_until_it_has_landed() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut app = EncoreApp::new(false);
        sing_moment(&mut app, 0.0);
        let mut rt = Runtime::new(app, view, (1280.0, 720.0), env);
        rt.poll = Some(poll);
        rt.frame(1.0 / 60.0);
        let there = |rt: &Runtime<EncoreApp>| {
            let all = rt.elements();
            all.iter()
                .filter(|e| e.key.as_deref() == Some("confetti"))
                .count()
        };
        assert_eq!(there(&rt), 0);

        // The last note, and the song is over half a second later
        rt.state.sing.finale_at = Some(rt.state.last_t);
        rt.state.shell.route = ScreenRoute::Results {
            result_id: "r-solo".into(),
            song_id: "midnight-lights".into(),
        };
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(there(&rt), 1);
        for _ in 0..70 {
            rt.frame(0.1);
        }
        assert_eq!(there(&rt), 0, "it has landed");

        // It stays behind when Results is left
        rt.state.sing.finale_at = Some(rt.state.last_t);
        rt.frame(1.0 / 60.0);
        assert_eq!(there(&rt), 1);
        rt.state.shell.route = ScreenRoute::Library { shelf: None };
        rt.frame(1.0 / 60.0);
        assert_eq!(there(&rt), 0);
    }

    fn glide(rt: &mut Runtime<EncoreApp>, x: f32, y: f32) {
        rt.pointer_move(x, y);
        rt.frame(0.1);
    }

    fn at(rt: &mut Runtime<EncoreApp>, key: &str) -> (f32, f32) {
        rt.frame(0.1);
        rt.find(key).unwrap_or_else(|| panic!("no {key}"))
    }

    #[test]
    fn the_mouse_works_settings_rows_arrows_and_sliders() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut app = EncoreApp::new(false);
        app.shell.route = ScreenRoute::Settings { section: None };
        app.settings_ui.section = screens::settings::AUDIO;
        app.backend.settings.music_volume = 0.5;
        let mut rt = Runtime::new(app, view, (1920.0, 1080.0), env);
        assert!(rt.state.input.show_focus_ring());

        // A bump of the table is not the mouse; a real move is, and the row under it takes the focus
        let (x, y) = at(&mut rt, "set_row_1");
        glide(&mut rt, x, y);
        glide(&mut rt, x + 2.0, y);
        assert!(rt.state.input.show_focus_ring());
        glide(&mut rt, x + 12.0, y);
        assert!(!rt.state.input.show_focus_ring());
        assert_eq!(rt.state.settings_ui.row(), 1);

        // + and − step by five without adjusting
        let (x, y) = at(&mut rt, "set_more_0");
        glide(&mut rt, x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.1);
        assert_eq!(
            (rt.state.backend.settings.music_volume * 100.0).round(),
            55.0
        );
        assert!(rt.state.settings_ui.adjusting.is_none());
        let (x, y) = at(&mut rt, "set_less_0");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.1);
        assert_eq!(
            (rt.state.backend.settings.music_volume * 100.0).round(),
            50.0
        );

        // The knob is right under a drag: 66 px on from the middle, of the 202 it can go
        let (x, y) = at(&mut rt, "set_track_0");
        rt.pointer_down(x, y);
        rt.pointer_move(x + 66.0, y);
        rt.frame(0.2);
        rt.pointer_up(x + 66.0, y);
        rt.frame(0.2);
        assert_eq!(
            (rt.state.backend.settings.music_volume * 100.0).round(),
            83.0
        );

        // A key brings the ring back, and the row under the still pointer doesn't take the focus again
        let row = rt.state.settings_ui.row();
        rt.state
            .input
            .translate_key(&rune::KeyEvent::from(rune::Key::Down));
        rt.state
            .handle_action(SemanticAction::Move(Direction::Down));
        rt.frame(0.3);
        assert!(rt.state.input.show_focus_ring());
        assert_eq!(rt.state.settings_ui.row(), row + 1);
    }

    #[test]
    fn the_mouse_takes_the_focus_on_get_ready() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut app = EncoreApp::new(false);
        let song_id = app.active_song_id.clone();
        app.shell.route = ScreenRoute::GetReady {
            song_id,
            from: crate::shell::GetReadyFrom::Library,
        };
        let mut rt = Runtime::new(app, view, (1920.0, 1080.0), env);
        let (x, y) = at(&mut rt, "gr_preview");
        glide(&mut rt, x - 20.0, y);
        glide(&mut rt, x, y);
        assert_eq!(
            rt.state.get_ready.focus,
            screens::get_ready::GrFocus::Preview
        );
        let (x, y) = at(&mut rt, "gr_start");
        glide(&mut rt, x, y);
        assert_eq!(rt.state.get_ready.focus, screens::get_ready::GrFocus::Start);
    }

    #[test]
    fn mouse_click_interactivity_works_across_kitchen_sink_and_main_menu() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut app = EncoreApp::new(false);
        app.kitchen_sink = true;
        let mut rt = Runtime::new(app, view, (1920.0, 1080.0), env);
        rt.frame(0.0);

        // Click Kitchen Sink "Controls" tab
        let (x, y) = rt.find("ks_tab_1").expect("find ks_tab_1");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.ks.tab, 1);

        // Click modal open button, then verify modal state
        let (mx, my) = rt.find("ks_modal_btn").expect("find ks_modal_btn");
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.ks.modal_open);

        // Close modal via button
        let (cx, cy) = rt.find("ks_m_ok").expect("find ks_m_ok");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.ks.modal_open);

        // Click "Open Main Menu" -> verify Main Menu -> click "Sing" -> verify Library
        let (ox, oy) = rt.find("ks_open_mm").expect("find ks_open_mm");
        rt.pointer_down(ox, oy);
        rt.pointer_up(ox, oy);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.kitchen_sink);
        assert_eq!(rt.state.shell.route.screen_name(), "main-menu");

        let (sx, sy) = rt.find("mm_btn_0").expect("find mm_btn_0");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.shell.route.screen_name(), "library");
    }

    #[test]
    fn all_named_scenes_render_without_panicking() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        for (name, setup_fn) in scenes() {
            let mut app = EncoreApp::new(false);
            setup_fn(&mut app);
            let mut rt = Runtime::new(app, view, (1280.0, 720.0), env);
            rt.frame(0.0);
            assert!(!name.is_empty());
        }
    }
}
