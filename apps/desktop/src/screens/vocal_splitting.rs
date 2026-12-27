//! Settings › Audio › Vocal splitting: the page, Choose a model and Performance, with
//! the suggestion after a speed test and the questions before splitting again or removing something.

use crate::app::EncoreApp;
use crate::backend::commands::stems::{
    ModelNeeds, ModelQuality, SplitRunOn, StemsOverview, VocalSplittingBusy,
    VocalSplittingHardware, VocalSplittingLibrary, VocalSplittingModel, VocalSplittingStep,
};
use crate::design::assets::AssetBank;
use crate::design::dialog::{self, overlay};
use crate::design::kit::MouseEnter;
use crate::design::kit::{icon, icon_stroke, ringed_button, ButtonKind};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{self, body, display_tracked, hex, lh, tnum, R_CARD, R_M, R_PILL};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::settings::{self, picker, row_icon, toggle, Row, Zone};
use crate::shell::ToastKind;
use encore_store::{Settings, SettingsPatch, StemsMode, StemsRunOn, StemsSpeed};
use rune::{col, el, row, text, El, Span};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    Page,
    Models,
    Performance,
}

/// The page, while its section is the one shown.
pub struct Vocal {
    stage: Stage,
    /// The focused row: one of the fixed names below, or a model's id.
    key: String,
    /// Where it was last, so a row that goes away hands the focus to the one above.
    at: usize,
    /// The settings before the row being adjusted.
    adjusting: Option<Settings>,
    /// The last speed test that was looked at.
    seen: u32,
    just_tested: Option<String>,
    suggest: Option<Suggest>,
}

impl Vocal {
    /// Everything a move can change here.
    pub fn mark(&self) -> String {
        let answer = self.suggest.as_ref().map(|s| s.primary);
        format!("{} {} {answer:?}", self.key, self.adjusting.is_some())
    }

    pub fn adjusts(&self) -> bool {
        self.adjusting.is_some()
    }
}

/// `SuggestionDialog`.
struct Suggest {
    model: String,
    kind: SuggestKind,
    primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum SuggestKind {
    /// After a speed test: what it suggests.
    Test,
    /// Another model: split the finished songs again?
    Again,
}

const MODES: [(&str, StemsMode); 3] = [
    ("Off", StemsMode::Off),
    ("Picked and new songs", StemsMode::PickedAndNew),
    ("All songs", StemsMode::All),
];
const SPEEDS: [(&str, StemsSpeed); 3] = [
    ("Slow", StemsSpeed::Slow),
    ("Balanced", StemsSpeed::Balanced),
    ("Fast", StemsSpeed::Fast),
];

/// A typical song, for the time estimates.
const SONG_MIN: f64 = 3.5;

/* ---------------- Words and numbers ---------------- */

fn duration(min: f64) -> String {
    if min < 1.5 {
        return "about a minute".into();
    }
    if min < 90.0 {
        return format!("about {} minutes", min.round());
    }
    let h = min / 60.0;
    if h < 36.0 {
        format!("about {} hours", h.round())
    } else {
        format!("about {} days", (h / 24.0).round())
    }
}

fn size(mb: u64) -> String {
    if mb >= 1000 {
        format!("{:.1}\u{a0}GB", mb as f64 / 1000.0)
    } else {
        format!("{mb}\u{a0}MB")
    }
}

fn sentence(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

struct Fit {
    steps: usize,
    word: &'static str,
    meaning: &'static str,
}

/// `stemFit`: how a measured speed (× real time) reads.
fn fit(speed: f64) -> Fit {
    if speed >= 1.3 {
        Fit {
            steps: 4,
            word: "Runs great",
            meaning: "keeps up while you sing, with room to spare",
        }
    } else if speed >= 1.0 {
        Fit {
            steps: 3,
            word: "Runs well",
            meaning: "usually keeps up while you sing",
        }
    } else if speed >= 0.5 {
        Fit {
            steps: 2,
            word: "Ahead of time only",
            meaning: "too slow to split while you sing, fine ahead of time",
        }
    } else {
        Fit {
            steps: 1,
            word: "Struggles here",
            meaning: "splits ahead of time, but very slowly; a lighter model is much faster here",
        }
    }
}

fn quality(m: &VocalSplittingModel) -> &'static str {
    match (m.quality, m.sdr) {
        (Some(ModelQuality::Good), _) => "Good quality",
        (Some(ModelQuality::VeryGood), _) => "Very good quality",
        (Some(ModelQuality::Best), _) => "Best quality",
        (None, Some(s)) if s >= 13.5 => "Best quality",
        (None, Some(s)) if s >= 12.5 => "Very good quality",
        _ => "Good quality",
    }
}

fn needs(m: &VocalSplittingModel) -> &'static str {
    match m.needs {
        ModelNeeds::Any => "Any computer",
        ModelNeeds::Fast => "Fast computer",
        ModelNeeds::VeryFast => "Very fast computer",
    }
}

fn run_name(r: SplitRunOn) -> &'static str {
    match r {
        SplitRunOn::Best => "Best",
        SplitRunOn::Processor => "Processor",
        SplitRunOn::GraphicsCard => "Graphics card",
        SplitRunOn::AiAccelerator => "AI accelerator",
    }
}

fn run_store(r: SplitRunOn) -> StemsRunOn {
    match r {
        SplitRunOn::Best => StemsRunOn::Best,
        SplitRunOn::Processor => StemsRunOn::Processor,
        SplitRunOn::GraphicsCard => StemsRunOn::GraphicsCard,
        SplitRunOn::AiAccelerator => StemsRunOn::AiAccelerator,
    }
}

/// The smallest model lighter than this one.
fn lighter_than<'a>(
    m: &VocalSplittingModel,
    models: &'a [VocalSplittingModel],
) -> Option<&'a VocalSplittingModel> {
    models
        .iter()
        .filter(|o| o.id != m.id && o.mb < m.mb)
        .min_by_key(|o| o.mb)
}

/* ---------------- What the page shows ---------------- */

/// The overview and the settings, put together.
struct Facts<'a> {
    models: &'a [VocalSplittingModel],
    active: Option<&'a VocalSplittingModel>,
    busy: Option<&'a VocalSplittingBusy>,
    hardware: VocalSplittingHardware,
    library: VocalSplittingLibrary,
    now: Option<&'a str>,
    now_pct: f32,
    waiting: u32,
    paused: Option<&'a str>,
    songs: u32,
    mb: u64,
    by: Option<&'a str>,
    s: &'a Settings,
}

impl<'a> Facts<'a> {
    fn of(app: &'a EncoreApp) -> Self {
        let o = app.settings_ui.stems.as_ref();
        let s = &app.backend.settings;
        let models = o.map_or(&[][..], |o| &o.models);
        Self {
            models,
            active: s
                .stems_model
                .as_deref()
                .and_then(|id| models.iter().find(|m| m.id == id)),
            busy: o.and_then(|o| o.busy.as_ref()),
            hardware: o.map_or(
                VocalSplittingHardware {
                    battery: false,
                    options: vec![SplitRunOn::Best, SplitRunOn::Processor],
                    not_with_model: vec![],
                },
                |o| o.hardware.clone(),
            ),
            library: o.map_or(VocalSplittingLibrary { ready: 0, total: 0 }, |o| {
                o.library.clone()
            }),
            now: o.and_then(|o| o.now.as_ref()).map(|n| n.title.as_str()),
            now_pct: o.and_then(|o| o.now.as_ref()).map_or(0.0, |n| n.pct),
            waiting: o.map_or(0, |o| o.waiting),
            paused: o.and_then(|o| o.paused.as_deref()),
            songs: o.map_or(0, |o| o.generated.songs),
            mb: o.map_or(0, |o| o.generated.mb),
            by: o.and_then(|o| o.generated.by.as_deref()),
            s,
        }
    }
    fn speed(&self) -> Option<f64> {
        self.active.and_then(|m| m.speed)
    }
    fn left(&self) -> u32 {
        self.library.total.saturating_sub(self.library.ready)
    }
    fn very_slow(&self) -> bool {
        self.speed().is_some_and(|x| x < 0.5)
    }
    fn lighter(&self) -> Option<&'a VocalSplittingModel> {
        self.active
            .filter(|_| self.very_slow())
            .and_then(|m| lighter_than(m, self.models))
    }
    /// What Run on offers with this model.
    fn runs(&self) -> Vec<SplitRunOn> {
        self.hardware
            .options
            .iter()
            .copied()
            .filter(|o| !self.hardware.not_with_model.contains(o))
            .collect()
    }
    /// The saved choice when it doesn't work with this model: Best is used.
    fn fell_back(&self) -> Option<&'static str> {
        if self
            .runs()
            .iter()
            .any(|r| run_store(*r) == self.s.stems_run_on)
        {
            return None;
        }
        Some(match self.s.stems_run_on {
            StemsRunOn::Best => "best",
            StemsRunOn::Processor => "processor",
            StemsRunOn::GraphicsCard => "graphics card",
            StemsRunOn::AiAccelerator => "AI accelerator",
        })
    }
    fn run_at(&self) -> usize {
        self.runs()
            .iter()
            .position(|r| run_store(*r) == self.s.stems_run_on)
            .unwrap_or(0)
    }
    fn rows(&self, stage: Stage) -> Vec<String> {
        let mut v: Vec<&str> = Vec::new();
        match stage {
            Stage::Models => return self.models.iter().map(|m| m.id.clone()).collect(),
            Stage::Page => {
                if self.paused.is_some() && self.active.is_some() {
                    v.push("status");
                }
                v.push("model");
                if self.lighter().is_some() {
                    v.push("lighter");
                }
                // Without a model there is nothing to split: the row stays visible, the focus skips it
                if self.active.is_some() {
                    v.push("mode");
                }
                v.push("performance");
                if self.songs > 0 {
                    v.push("stems");
                }
            }
            Stage::Performance => {
                v.push("live");
                if self.hardware.battery {
                    v.push("battery");
                }
                v.extend(["run", "speed"]);
                if self.active.is_some() {
                    v.push("retest");
                }
            }
        }
        v.into_iter().map(String::from).collect()
    }
}

fn is_value(stage: Stage, key: &str) -> bool {
    stage != Stage::Models && matches!(key, "mode" | "run" | "speed")
}

/// What the speed test suggests: the settings that depend on this computer's speed, where they differ from now.
struct Advice {
    title: String,
    line: String,
    live: bool,
    why: &'static str,
    changes: bool,
    lighter: Option<(String, u64)>,
}

fn advise(m: &VocalSplittingModel, f: &Facts) -> Advice {
    let x = m.speed.unwrap_or(0.0);
    let steps = fit(x).steps;
    let live = steps >= 3;
    let per = |n: f64| duration(n * SONG_MIN / x.max(1e-6));
    let all = if f.s.stems_mode == StemsMode::All && f.left() > 0 {
        format!(
            " The {} songs without a guide vocal would take {}.",
            f.left(),
            per(f.left() as f64)
        )
    } else {
        String::new()
    };
    Advice {
        title: match steps {
            4 => format!("{} runs great on this computer", m.name),
            3 => format!("{} runs well on this computer", m.name),
            2 => format!("{} only works ahead of time here", m.name),
            _ => format!("{} struggles on this computer", m.name),
        },
        line: format!("It takes {} per song.{all}", per(1.0)),
        live,
        why: match steps {
            4 => "Fast enough to stay ahead of a song from its first second.",
            3 => "Just fast enough to stay ahead of most songs.",
            2 => "Too slow to keep up: a song would need a long head start on Get Ready before it could start with the guide vocal.",
            _ => "Far too slow to keep up while you sing.",
        },
        changes: live != f.s.stems_live,
        lighter: if steps == 1 { lighter_than(m, f.models).map(|l| (l.name.clone(), l.mb)) } else { None },
    }
}

/* ---------------- Opening, closing, moving ---------------- */

/// Reads what splitting is doing; `on_overview` gets every change after that.
pub fn load(app: &mut EncoreApp) {
    app.backend
        .work(|_, st| st.stems_controller.overview(), on_overview);
}

/// A debug run can show a made-up overview (`ENCORE_DEBUG_STEMS`, a JSON file) instead of this computer's.
fn made_up() -> Option<StemsOverview> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let path = std::env::var_os("ENCORE_DEBUG_STEMS")?;
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub fn on_overview(app: &mut EncoreApp, o: StemsOverview) {
    let o = made_up().unwrap_or(o);
    let result = o.test_result.clone();
    let first = app.settings_ui.stems.is_none();
    app.settings_ui.stems = Some(o);
    let Some(v) = &mut app.settings_ui.vocal else {
        return;
    };
    if let Some(t) = result.filter(|t| t.seq != v.seen) {
        v.seen = t.seq;
        if !first && v.suggest.is_none() && app.dialog.is_none() {
            test_finished(app, &t.model_id);
        }
    }
    settle(app);
}

pub fn open(app: &mut EncoreApp) {
    let f = Facts::of(app);
    let key = if f.paused.is_some() && f.s.stems_model.is_some() {
        "status"
    } else {
        "model"
    };
    let seen = app
        .settings_ui
        .stems
        .as_ref()
        .and_then(|o| o.test_result.as_ref())
        .map_or(0, |t| t.seq);
    app.settings_ui.vocal = Some(Vocal {
        stage: Stage::Page,
        key: key.into(),
        at: 0,
        adjusting: None,
        seen,
        just_tested: None,
        suggest: None,
    });
    settle(app);
}

/// The rows' scroller and the focused row's place, for `settings::poll`.
pub fn place(app: &EncoreApp) -> Option<(String, usize)> {
    let v = app.settings_ui.vocal.as_ref()?;
    Some((v.scroller(), v.at))
}

impl Vocal {
    pub fn scroller(&self) -> String {
        format!("settings_vocal_{:?}", self.stage)
    }
    pub fn covered(&self) -> bool {
        self.suggest.is_some()
    }
}

/// Keeps the focus on a row that exists: the one above when the focused one went away.
fn settle(app: &mut EncoreApp) {
    let Some(v) = &app.settings_ui.vocal else {
        return;
    };
    let rows = Facts::of(app).rows(v.stage);
    let at = rows
        .iter()
        .position(|k| *k == v.key)
        .unwrap_or_else(|| v.at.saturating_sub(1).min(rows.len().saturating_sub(1)));
    if let Some(v) = &mut app.settings_ui.vocal {
        v.at = at;
        if let Some(k) = rows.get(at).filter(|k| **k != v.key) {
            v.key = k.clone();
            v.adjusting = None;
        }
    }
}

fn go(app: &mut EncoreApp, stage: Stage, key: &str) {
    if let Some(v) = &mut app.settings_ui.vocal {
        v.stage = stage;
        v.key = key.into();
        v.at = 0;
        v.adjusting = None;
    }
    settle(app);
}

fn go_page(app: &mut EncoreApp) {
    go(
        app,
        Stage::Page,
        if Facts::of(app).paused.is_some() {
            "status"
        } else {
            "model"
        },
    );
}

fn save(app: &mut EncoreApp, patch: SettingsPatch) {
    app.backend.settings_patch(patch);
}

fn warn(app: &mut EncoreApp, msg: &'static str) {
    app.push_toast(msg, ToastKind::Warning);
}

/* ---------------- Models ---------------- */

fn model(app: &EncoreApp, id: &str) -> Option<VocalSplittingModel> {
    Facts::of(app).models.iter().find(|m| m.id == id).cloned()
}

fn switch_to(app: &mut EncoreApp, m: &VocalSplittingModel) {
    if app.backend.settings.stems_model.as_ref() == Some(&m.id) {
        return;
    }
    let id = m.id.clone();
    app.backend.work(
        move |_, st| {
            st.stems_controller
                .use_model(&id)
                .map(|_| id)
                .map_err(|e| eprintln!("Failed to use model: {e:?}"))
        },
        |app, r| match r {
            Ok(id) => save(
                app,
                SettingsPatch {
                    stems_model: Some(Some(id)),
                    ..Default::default()
                },
            ),
            Err(()) => warn(app, "Couldn't use that model."),
        },
    );
    let f = Facts::of(app);
    if f.songs > 0 && f.by.is_some_and(|b| b != m.name) {
        if let Some(v) = &mut app.settings_ui.vocal {
            v.suggest = Some(Suggest {
                model: m.id.clone(),
                kind: SuggestKind::Again,
                primary: false,
            });
        }
    }
}

/// Asks when the test suggests a change; otherwise the model is taken and the page says it is ready.
fn take_or_ask(app: &mut EncoreApp, m: &VocalSplittingModel) {
    let ask = advise(m, &Facts::of(app)).changes;
    if ask {
        if let Some(v) = &mut app.settings_ui.vocal {
            v.suggest = Some(Suggest {
                model: m.id.clone(),
                kind: SuggestKind::Test,
                primary: true,
            });
        }
    } else {
        if let Some(v) = &mut app.settings_ui.vocal {
            v.just_tested = Some(m.id.clone());
        }
        go_page(app);
        switch_to(app, m);
    }
}

fn test_finished(app: &mut EncoreApp, id: &str) {
    let Some(m) = model(app, id).filter(|m| m.speed.is_some()) else {
        return;
    };
    // Only when no model was in use, or this one already is
    if app
        .backend
        .settings
        .stems_model
        .as_ref()
        .is_none_or(|a| *a == m.id)
    {
        take_or_ask(app, &m);
    }
}

fn start_test(app: &mut EncoreApp, id: String) {
    go(app, Stage::Models, &id);
    // A refused or failed test shows as a notice on the model's row
    app.backend.work_async(
        move |st| async move {
            st.stems_controller
                .test_speed(&id)
                .await
                .map_err(|e| eprintln!("Failed to run speed test: {e:?}"))
        },
        |_, _| {},
    );
}

fn pick_model(app: &mut EncoreApp, id: &str) {
    let Some(m) = model(app, id) else { return };
    let busy = Facts::of(app).busy.map(|b| b.id.clone());
    if let Some(b) = busy {
        // One download or test at a time; this row's own is cancelled
        if b == m.id {
            app.backend.cancel_stems_model_live(b);
        }
    } else if !m.downloaded {
        let id = m.id.clone();
        app.backend.work_async(
            move |st| async move {
                st.stems_controller
                    .choose_model(&id)
                    .await
                    .map_err(|e| eprintln!("Failed to choose model: {e:?}"))
            },
            |app, r| {
                if r.is_err() {
                    warn(app, "Couldn't start downloading the model.");
                }
            },
        );
        go(app, Stage::Models, &m.id);
    } else if m.speed.is_none() {
        start_test(app, m.id);
    } else if app.backend.settings.stems_model.as_ref() != Some(&m.id) {
        take_or_ask(app, &m);
    }
}

fn ask_remove_model(app: &mut EncoreApp, id: &str) {
    let Some(m) = model(app, id).filter(|m| m.downloaded) else {
        return;
    };
    if Facts::of(app).busy.is_some_and(|b| b.id == m.id) {
        return;
    }
    let used = app.backend.settings.stems_model.as_ref() == Some(&m.id);
    let message = format!(
        "Remove {}? It frees {}.{} Songs already split keep their guide vocal.",
        m.name,
        size(m.mb),
        if used {
            " Songs aren’t split until you choose another model."
        } else {
            ""
        }
    );
    dialog::confirm(app, message, "Remove", move |app| {
        let id = m.id.clone();
        app.backend.work_async(
            move |st| async move {
                st.stems_controller
                    .remove_model(&id)
                    .await
                    .map(|_| id)
                    .map_err(|e| eprintln!("Failed to remove model: {e:?}"))
            },
            |app, r| match r {
                Ok(id) if app.backend.settings.stems_model.as_ref() == Some(&id) => save(
                    app,
                    SettingsPatch {
                        stems_model: Some(None),
                        ..Default::default()
                    },
                ),
                Ok(_) => {}
                Err(()) => warn(app, "Couldn't remove that model."),
            },
        );
    });
}

fn ask_clear(app: &mut EncoreApp) {
    let f = Facts::of(app);
    let all = f.s.stems_mode == StemsMode::All;
    let message = format!(
        "Remove the guide vocals the app made for {} songs? It frees {}. Vocal tracks that came with a song stay.{}",
        f.songs,
        size(f.mb),
        if all { " Split automatically is set to Picked and new songs, so they aren’t split again." } else { "" }
    );
    dialog::confirm(app, message, "Remove", |app| {
        app.backend.work(
            |_, st| {
                st.stems_service
                    .remove_generated()
                    .map(|_| ())
                    .map_err(|e| eprintln!("Failed to remove guide vocals: {e:?}"))
            },
            |app, r| match r {
                Ok(()) if app.backend.settings.stems_mode == StemsMode::All => save(
                    app,
                    SettingsPatch {
                        stems_mode: Some(StemsMode::PickedAndNew),
                        ..Default::default()
                    },
                ),
                Ok(()) => {}
                Err(()) => warn(app, "Couldn't remove guide vocals."),
            },
        );
    });
}

/// The answer to the open suggestion.
fn answer(app: &mut EncoreApp, yes: bool) {
    let Some(s) = app
        .settings_ui
        .vocal
        .as_mut()
        .and_then(|v| v.suggest.take())
    else {
        return;
    };
    match s.kind {
        SuggestKind::Again => {
            if yes {
                app.backend
                    .work(|_, st| st.stems_service.resplit(), |_, _| {});
            }
        }
        SuggestKind::Test => {
            let Some(m) = model(app, &s.model) else {
                return go_page(app);
            };
            if yes {
                let live = advise(&m, &Facts::of(app)).live;
                save(
                    app,
                    SettingsPatch {
                        stems_live: Some(live),
                        ..Default::default()
                    },
                );
            }
            go_page(app);
            switch_to(app, &m);
        }
    }
}

/* ---------------- Input ---------------- */

/// Up to the ends, no wrap; `wrap` for the arrows under the mouse.
fn step_value(app: &mut EncoreApp, key: &str, by: i32, wrap: bool) {
    let f = Facts::of(app);
    let (at, n) = match key {
        "mode" => (
            MODES
                .iter()
                .position(|x| x.1 == f.s.stems_mode)
                .unwrap_or(0),
            MODES.len(),
        ),
        "run" => (f.run_at(), f.runs().len()),
        "speed" => (
            SPEEDS
                .iter()
                .position(|x| x.1 == f.s.stems_speed)
                .unwrap_or(1),
            SPEEDS.len(),
        ),
        _ => return,
    };
    if n == 0 {
        return;
    }
    let to = at as i32 + by;
    let to = if wrap {
        to.rem_euclid(n as i32)
    } else {
        to.clamp(0, n as i32 - 1)
    } as usize;
    if to == at {
        crate::design::motion::stop(by, app.last_t);
        return;
    }
    let patch = match key {
        "mode" => SettingsPatch {
            stems_mode: Some(MODES[to].1),
            ..Default::default()
        },
        "run" => SettingsPatch {
            stems_run_on: Some(run_store(f.runs()[to])),
            ..Default::default()
        },
        _ => SettingsPatch {
            stems_speed: Some(SPEEDS[to].1),
            ..Default::default()
        },
    };
    save(app, patch);
}

fn act(app: &mut EncoreApp) {
    let Some((stage, key)) = app
        .settings_ui
        .vocal
        .as_ref()
        .map(|v| (v.stage, v.key.clone()))
    else {
        return;
    };
    if stage == Stage::Models {
        return pick_model(app, &key);
    }
    let s = app.backend.settings.clone();
    match key.as_str() {
        "status" => {
            let battery = Facts::of(app).hardware.battery;
            go(
                app,
                Stage::Performance,
                if battery { "battery" } else { "live" },
            );
        }
        "model" => {
            let f = Facts::of(app);
            let to = f
                .active
                .or(f.models.first())
                .map(|m| m.id.clone())
                .unwrap_or_default();
            go(app, Stage::Models, &to);
        }
        "lighter" => {
            if let Some(id) = Facts::of(app).lighter().map(|m| m.id.clone()) {
                pick_model(app, &id);
            }
        }
        "performance" => go(app, Stage::Performance, "live"),
        "stems" => ask_clear(app),
        "live" => save(
            app,
            SettingsPatch {
                stems_live: Some(!s.stems_live),
                ..Default::default()
            },
        ),
        "battery" => save(
            app,
            SettingsPatch {
                stems_pause_on_battery: Some(!s.stems_pause_on_battery),
                ..Default::default()
            },
        ),
        "retest" => {
            if let Some(id) = Facts::of(app).active.map(|m| m.id.clone()) {
                start_test(app, id);
            }
        }
        _ => {}
    }
}

fn focus(app: &mut EncoreApp, i: usize) {
    let Some(v) = &app.settings_ui.vocal else {
        return;
    };
    let Some(k) = Facts::of(app).rows(v.stage).get(i).cloned() else {
        return;
    };
    app.settings_ui.zone = Zone::Rows;
    if let Some(v) = &mut app.settings_ui.vocal {
        if v.key != k {
            v.adjusting = None;
        }
        (v.key, v.at) = (k, i);
    }
}

/// The pointer came onto a row.
pub fn hover(app: &mut EncoreApp, i: usize) {
    focus(app, i);
}

/// A click on a row; on a value row it starts adjusting.
pub fn press(app: &mut EncoreApp, i: usize) {
    focus(app, i);
    let Some(v) = &mut app.settings_ui.vocal else {
        return;
    };
    if is_value(v.stage, &v.key) {
        // The mouse uses the arrows; only keys and pads have to get hold of the value first
        v.adjusting = None;
    } else {
        act(app);
    }
}

/// A click on an arrow of a row's picker.
pub fn nudge(app: &mut EncoreApp, i: usize, by: i32) {
    focus(app, i);
    if let Some(k) = app.settings_ui.vocal.as_ref().map(|v| v.key.clone()) {
        step_value(app, &k, by, true);
    }
}

pub fn handle(app: &mut EncoreApp, action: &SemanticAction) {
    let s = app.backend.settings.clone();
    let Some(v) = &mut app.settings_ui.vocal else {
        return;
    };
    if let Some(sug) = &mut v.suggest {
        match action {
            SemanticAction::Move(d) => sug.primary = matches!(d, Direction::Left | Direction::Up),
            SemanticAction::Confirm => {
                let yes = sug.primary;
                answer(app, yes);
            }
            SemanticAction::Back => answer(app, false),
            _ => {}
        }
        return;
    }
    let (stage, key, at) = (v.stage, v.key.clone(), v.at);
    match action {
        SemanticAction::Move(d) if v.adjusting.is_some() => match d {
            Direction::Left => step_value(app, &key, -1, false),
            Direction::Right => step_value(app, &key, 1, false),
            _ => {}
        },
        SemanticAction::Move(Direction::Left) => app.settings_ui.zone = Zone::Nav,
        SemanticAction::JumpPrev => settings::switch_section(app, -1),
        SemanticAction::JumpNext => settings::switch_section(app, 1),
        SemanticAction::Move(Direction::Up) if at > 0 => focus(app, at - 1),
        SemanticAction::Move(Direction::Down) => focus(app, at + 1),
        SemanticAction::Confirm if is_value(stage, &key) => {
            v.adjusting = if v.adjusting.is_some() { None } else { Some(s) };
        }
        SemanticAction::Confirm => {
            v.just_tested = None;
            act(app);
        }
        SemanticAction::Secondary if stage == Stage::Models => ask_remove_model(app, &key),
        SemanticAction::Back => {
            if let Some(was) = v.adjusting.take() {
                let patch = match key.as_str() {
                    "mode" => SettingsPatch {
                        stems_mode: Some(was.stems_mode),
                        ..Default::default()
                    },
                    "run" => SettingsPatch {
                        stems_run_on: Some(was.stems_run_on),
                        ..Default::default()
                    },
                    _ => SettingsPatch {
                        stems_speed: Some(was.stems_speed),
                        ..Default::default()
                    },
                };
                return save(app, patch);
            }
            match stage {
                Stage::Models => go(app, Stage::Page, "model"),
                Stage::Performance => go(app, Stage::Page, "performance"),
                Stage::Page => app.settings_ui.zone = Zone::Nav,
            }
        }
        _ => {}
    }
}

/* ---------------- Drawing ---------------- */

fn fit_meter(m: StageMetrics, speed: f64, px: f32, weight: f32) -> El {
    let f = fit(speed);
    let c = if f.steps >= 3 {
        tokens::text_1()
    } else {
        tokens::text_2()
    };
    let bars = (0..4).fold(row().center_y().gap(m.px(3.0)), |r, i| {
        r.child(
            el().size(m.px(10.0), m.px(8.0))
                .radius(m.px(2.0))
                .fill(if i < f.steps {
                    c
                } else {
                    tokens::with_alpha(c, 0.25)
                }),
        )
    });
    row()
        .center_y()
        .gap(m.px(10.0))
        .child(bars)
        .child(text(f.word).font(body(m.px(px), weight)).color(c).nowrap())
}

fn state(m: StageMetrics, glyph: Option<&str>, s: &str, active: bool) -> El {
    let c = if active {
        tokens::text_1()
    } else {
        tokens::text_2()
    };
    let mut r = row().center_y().gap(m.px(8.0));
    if let Some(g) = glyph {
        r = r.child(icon_stroke(
            g,
            m.px(22.0),
            c,
            if active { 2.6 } else { 2.2 },
        ));
    }
    r.child(
        text(s)
            .font(tnum(body(m.px(20.0), 600.0)))
            .color(c)
            .nowrap(),
    )
}

fn chip(m: StageMetrics, glyph: &str, s: &str) -> El {
    row()
        .center_y()
        .gap(m.px(5.0))
        .py(m.px(1.0))
        .pl(m.px(6.0))
        .pr(m.px(8.0))
        .radius(R_PILL)
        .fill(tokens::raised_2())
        .child(icon_stroke(glyph, m.px(16.0), tokens::text_1(), 2.6))
        .child(
            text(s)
                .font(body(m.px(15.0), 600.0))
                .color(tokens::text_2())
                .nowrap(),
        )
}

/// `.vsp-warn`: a notice that wraps.
fn warn_line(m: StageMetrics, warn: bool, s: &str, w: f32) -> El {
    let c = if warn {
        hex("#FFC23D")
    } else {
        tokens::text_2()
    };
    row()
        .mt(m.px(4.0))
        .mb(m.px(12.0))
        .gap(m.px(10.0))
        .center_y()
        .child(icon(if warn { "warning" } else { "info" }, m.px(22.0), c))
        .child(
            text(s)
                .font(lh(body(m.px(20.0), 600.0), 1.4))
                .color(c)
                .max_w(m.px(w - 32.0))
                .wrap(),
        )
}

/// `SplitStatus`.
fn status_line(
    m: StageMetrics,
    glyph: &str,
    words: (&str, &str, &str),
    pct: Option<f32>,
    library: Option<String>,
) -> El {
    let (before, bold, after) = words;
    let s = format!("{before}{bold}{after}");
    let spans = vec![Span::new(before.len(), before.len() + bold.len())
        .weight(700.0)
        .color(tokens::text_1())];
    let mut r = row()
        .w_full()
        .mb(m.px(16.0))
        .py(m.px(16.0))
        .px(m.px(20.0))
        .gap(m.px(16.0))
        .radius(m.px(R_M))
        .fill(tokens::raised())
        .flex_wrap()
        .center_y()
        .child(icon(
            glyph,
            m.px(22.0),
            if pct.is_some() {
                tokens::text_1()
            } else {
                tokens::text_3()
            },
        ))
        .child(
            rune::rich(s, spans)
                .font(body(m.px(20.0), 400.0))
                .color(tokens::text_2())
                .nowrap(),
        );
    if let Some(p) = pct {
        let p = p.clamp(0.0, 1.0);
        r = r
            .child(bar(m, p).flex_basis(0.0).grow(1000.0).max_w(m.px(280.0)))
            .child(
                row().min_w(m.px(56.0)).justify_end().child(
                    text(format!("{}%", (p * 100.0).round()))
                        .font(tnum(display_tracked(m.px(22.0), 700.0, 0.0)))
                        .color(tokens::text_1())
                        .nowrap(),
                ),
            );
    }
    if let Some(l) = library {
        // Pushed to the right, on a line of its own when it doesn't fit; the bar takes the free space first
        r = r.child(
            row().grow(1.0).justify_end().child(
                text(l)
                    .font(body(m.px(20.0), 400.0))
                    .color(tokens::text_3())
                    .nowrap(),
            ),
        );
    }
    r
}

fn bar(m: StageMetrics, p: f32) -> El {
    el().h(m.px(8.0))
        .radius(m.px(4.0))
        .fill(tokens::raised_2())
        .clip_rounded(m.px(4.0))
        .child(
            el().h_full()
                .w_frac(p.max(0.02))
                .radius(m.px(4.0))
                .fill(tokens::ivory()),
        )
}

fn overline(m: StageMetrics, s: &str) -> El {
    text(s.to_uppercase())
        .font(tokens::overline(m.px(13.0)))
        .color(tokens::text_3())
        .mb(m.px(14.0))
        .nowrap()
}

pub struct Drawn {
    pub rows: Vec<El>,
    pub help: (String, Vec<String>),
    pub hints: Vec<(&'static [&'static str], String)>,
}

pub fn view(m: StageMetrics, app: &EncoreApp, v: &Vocal) -> Drawn {
    let f = Facts::of(app);
    let input = &app.input;
    let keys = f.rows(v.stage);
    let away = app.settings_ui.zone == Zone::Nav;
    let covered = away || v.covered() || app.dialog.is_some();
    let idx = |k: &str| keys.iter().position(|x| x == k).unwrap_or(usize::MAX);
    let on = |k: &str| !covered && v.key == k;
    let adj = |k: &str| on(k) && v.adjusting.is_some();
    let put = |k: &str, r: Row| r.state(on(k), adj(k)).build(m, input, idx(k));
    let x = f.speed();
    let time = |songs: f64| x.map(|x| duration(songs * SONG_MIN / x));
    let lib = format!(
        "{} of {} songs have a guide vocal",
        f.library.ready, f.library.total
    );
    let mut out = Vec::new();
    match v.stage {
        Stage::Page => {
            if let (Some(p), Some(_)) = (f.paused, f.active) {
                let songs = f.waiting + f.now.is_some() as u32;
                let sub = format!(
                    "{}{} songs waiting{} · change this in Performance",
                    f.now.map_or(String::new(), |t| format!("{t} and ")),
                    f.waiting,
                    time(songs as f64).map_or(String::new(), |t| format!(", {t}"))
                );
                let detail = text(lib)
                    .font(body(m.px(16.0), 500.0))
                    .color(tokens::text_3())
                    .nowrap();
                out.push(put(
                    "status",
                    Row::new(m, p)
                        .sub_el(
                            text(sub)
                                .font(body(m.px(15.0), 500.0))
                                .color(tokens::text_3())
                                .w(m.px(465.0))
                                .wrap(),
                        )
                        .lead(
                            el().size(m.px(48.0), m.px(48.0))
                                .radius(R_PILL)
                                .fill(tokens::raised_2())
                                .center()
                                .child(icon("pause", m.px(22.0), tokens::text_2())),
                        )
                        .detail(detail)
                        .opens(),
                ));
            } else if let Some(b) = f.busy {
                let name = f
                    .models
                    .iter()
                    .find(|o| o.id == b.id)
                    .map_or("", |o| o.name.as_str());
                let what = if b.step == VocalSplittingStep::Download {
                    "Downloading "
                } else {
                    "Checking "
                };
                out.push(status_line(
                    m,
                    "download",
                    (what, name, ""),
                    Some(b.pct),
                    None,
                ));
            } else if f.active.is_some() {
                let after = if f.waiting > 0 {
                    format!(
                        " · {} waiting{}",
                        f.waiting,
                        time(f.waiting as f64).map_or(String::new(), |t| format!(", {t}"))
                    )
                } else {
                    String::new()
                };
                out.push(match f.now {
                    Some(t) => status_line(
                        m,
                        "split",
                        ("Splitting ", t, &after),
                        Some(f.now_pct),
                        Some(lib),
                    ),
                    None => status_line(
                        m,
                        "split",
                        ("Nothing to split right now", "", ""),
                        None,
                        Some(lib),
                    ),
                });
            }
            let mut r = Row::new(m, "Model").opens().sub(match f.active {
                Some(a) => a.name.as_str(),
                None if f.models.iter().any(|m| m.downloaded) => {
                    "Choose the model that splits your songs"
                }
                None => "Choose one to give your songs a guide vocal",
            });
            if let Some(x) = x {
                r = r.control(fit_meter(m, x, 20.0, 600.0));
            } else if f.active.is_some() {
                r = r.control(state(m, None, "Not tested yet", false));
            }
            out.push(put("model", r));
            if let Some((t, sp)) = v
                .just_tested
                .as_ref()
                .and_then(|id| f.models.iter().find(|m| m.id == *id))
                .and_then(|m| Some((m, m.speed?)))
            {
                out.push(
                    row()
                        .w_full()
                        .mt(m.px(4.0))
                        .mb(m.px(12.0))
                        .py(m.px(18.0))
                        .px(m.px(22.0))
                        .gap(m.px(18.0))
                        .radius(m.px(R_M))
                        .fill(tokens::raised_2())
                        .center_y()
                        .child(icon_stroke("check", m.px(26.0), tokens::text_1(), 2.6))
                        .child(
                            col()
                                .gap(m.px(4.0))
                                .child(
                                    text(format!("{} is ready", t.name))
                                        .font(body(m.px(22.0), 700.0))
                                        .color(tokens::text_1())
                                        .nowrap(),
                                )
                                .child(
                                    text(format!(
                                        "{}. Your settings already fit.",
                                        sentence(fit(sp).meaning)
                                    ))
                                    .font(body(m.px(20.0), 400.0))
                                    .color(tokens::text_2())
                                    .nowrap(),
                                ),
                        ),
                );
            }
            let lighter = f.lighter();
            if let Some(l) = lighter {
                let all = match (f.s.stems_mode, f.active, time(f.left() as f64)) {
                    (StemsMode::All, Some(a), Some(t)) => {
                        format!("; with {} your library takes {t}", a.name)
                    }
                    _ => String::new(),
                };
                out.push(put(
                    "lighter",
                    Row::new(m, &format!("Try {}", l.name))
                        .lead(row_icon(m, "download", 48.0))
                        .sub(format!("{} · much faster here{all}", size(l.mb))),
                ));
            }
            let mode_at = MODES
                .iter()
                .position(|x| x.1 == f.s.stems_mode)
                .unwrap_or(0);
            out.push(if f.active.is_some() {
                let names: Vec<&str> = MODES.iter().map(|x| x.0).collect();
                put(
                    "mode",
                    Row::new(m, "Split automatically")
                        .sub("You can always split a song yourself on Get Ready")
                        .control(picker(m, &names, mode_at, false, adj("mode"), idx("mode"))),
                )
            } else {
                Row::new(m, "Split automatically")
                    .sub("Choose a model first")
                    .dimmed(true)
                    .control(state(m, None, MODES[mode_at].0, false))
                    .build(m, input, usize::MAX)
            });
            if let (StemsMode::All, true, None, Some(a)) =
                (f.s.stems_mode, f.very_slow(), lighter, f.active)
            {
                let t = time(f.left() as f64).unwrap_or_default();
                out.push(warn_line(
                    m,
                    true,
                    &format!("{} struggles on this computer: your library would take {t}, and other things may feel slower meanwhile.", a.name),
                    settings::rows_w(),
                ));
            }
            out.push(put(
                "performance",
                Row::new(m, "Performance")
                    .sub("Speed, battery and what splitting runs on")
                    .opens(),
            ));
            if f.songs > 0 {
                let label = text("Remove guide vocals")
                    .font(body(m.px(21.0), 600.0))
                    .color(hex("#ff6b4a"))
                    .nowrap();
                let r = Row::with_label(label)
                    .lead(row_icon(m, "trash", 48.0))
                    .sub(format!(
                        "{} songs · {} · only what the app made",
                        f.songs,
                        size(f.mb)
                    ));
                out.push(el().w_full().mt(m.px(28.0)).child(put("stems", r)));
            }
        }
        Stage::Performance => {
            out.push(overline(m, "Performance"));
            out.push(put(
                "live",
                Row::new(m, "Split while singing")
                    .sub("A song you pick can start before it's fully split")
                    .control(toggle(m, f.s.stems_live)),
            ));
            if f.s.stems_live && x.is_some_and(|x| x < 1.0) {
                out.push(warn_line(
                    m,
                    true,
                    "This computer is slow for this. A song needs a longer head start on Get Ready before it can start with the guide vocal.",
                    settings::rows_w(),
                ));
            }
            if f.hardware.battery {
                out.push(put(
                    "battery",
                    Row::new(m, "Pause on battery")
                        .sub("Split songs only while the laptop is plugged in")
                        .control(toggle(m, f.s.stems_pause_on_battery)),
                ));
            }
            let names: Vec<&str> = f.runs().into_iter().map(run_name).collect();
            let mut r = Row::new(m, "Run on").sub("What vocal splitting runs on");
            if !names.is_empty() {
                r = r.control(picker(m, &names, f.run_at(), false, adj("run"), idx("run")));
            }
            out.push(put("run", r));
            if let Some(b) = f.fell_back() {
                let with = f.active.map_or("this model", |a| a.name.as_str());
                out.push(warn_line(
                    m,
                    false,
                    &format!("The {b} doesn't work with {with}, so Best is used."),
                    settings::rows_w(),
                ));
            }
            let names: Vec<&str> = SPEEDS.iter().map(|x| x.0).collect();
            let at = SPEEDS
                .iter()
                .position(|x| x.1 == f.s.stems_speed)
                .unwrap_or(1);
            out.push(put(
                "speed",
                Row::new(m, "Speed")
                    .sub("How much of the computer vocal splitting may use")
                    .control(picker(m, &names, at, false, adj("speed"), idx("speed"))),
            ));
            if f.active.is_some() {
                let r = Row::new(m, "Test speed again")
                    .lead(row_icon(m, "rotate", 48.0))
                    .sub("After new hardware or a driver update");
                out.push(el().w_full().mt(m.px(28.0)).child(put("retest", r)));
            }
        }
        Stage::Models => {
            out.push(overline(m, "Choose a model"));
            for md in f.models {
                out.push(model_row(m, &f, md, &put));
                if let Some(e) = md
                    .error
                    .as_ref()
                    .filter(|_| f.busy.is_none_or(|b| b.id != md.id))
                {
                    // In the model's own box: 10 px closer than the rows' gap
                    out.push(warn_line(m, true, e, settings::rows_w()).mt(m.px(-6.0)));
                }
            }
        }
    }
    // `text-wrap: pretty`: no word alone on the last line
    let (title, lines) = help(v, &f);
    let lines = lines
        .into_iter()
        .map(|l| match l.rsplit_once(' ') {
            Some((a, b)) => format!("{a}\u{a0}{b}"),
            None => l,
        })
        .collect();
    Drawn {
        rows: out,
        help: (title, lines),
        hints: hints(app, v, &f),
    }
}

fn model_row(
    m: StageMetrics,
    f: &Facts,
    md: &VocalSplittingModel,
    put: &dyn Fn(&str, Row) -> El,
) -> El {
    let busy = f.busy.filter(|b| b.id == md.id);
    let mut r = Row::new(m, &md.name).dimmed(f.busy.is_some() && busy.is_none());
    if let Some(b) = busy {
        let words = if b.step == VocalSplittingStep::Download {
            format!(
                "Downloading · {} of {}",
                (b.pct as f64 * md.mb as f64).round(),
                size(md.mb)
            )
        } else {
            "Checking how fast it runs here".into()
        };
        return put(
            &md.id,
            r.control(
                col()
                    .w(m.px(420.0))
                    .gap(m.px(10.0))
                    .child(
                        row().w_full().justify_end().child(
                            text(words)
                                .font(tnum(body(m.px(20.0), 600.0)))
                                .color(tokens::text_2())
                                .nowrap(),
                        ),
                    )
                    .child(bar(m, b.pct).w_full()),
            ),
        );
    }
    r = r.sub_el(
        row()
            .mt(m.px(4.0))
            .center_y()
            .gap(m.px(6.0))
            .child(chip(m, "speaker", quality(md)))
            .child(chip(m, "gauge", needs(md))),
    );
    let right = if md.downloaded {
        let mut c = row().center_y().gap(m.px(24.0)).child(match md.speed {
            Some(s) => fit_meter(m, s, 20.0, 600.0),
            None => state(m, None, "Not tested yet", false),
        });
        if f.active.is_some_and(|a| a.id == md.id) {
            c = c.child(state(m, Some("check"), "In use", true));
        }
        c
    } else {
        state(m, Some("download"), &size(md.mb), false)
    };
    put(&md.id, r.control(right))
}

/// The suggestion over the page.
pub fn suggestion(m: StageMetrics, assets: &AssetBank, app: &EncoreApp) -> Option<El> {
    let s = app.settings_ui.vocal.as_ref()?.suggest.as_ref()?;
    let f = Facts::of(app);
    let md = f.models.iter().find(|m| m.id == s.model)?;
    let input: &InputState = &app.input;
    const W: f32 = 820.0 - 80.0;
    let line = |s: &str| {
        text(s)
            .font(lh(body(m.px(22.0), 500.0), 1.45))
            .color(tokens::text_1())
            .w(m.px(W))
            .wrap()
    };
    let title = |s: String| {
        text(s)
            .font(lh(display_tracked(m.px(34.0), 800.0, -0.02), 1.15))
            .color(tokens::text_1())
            .w(m.px(W))
            .wrap()
    };
    let mut p = col()
        .w(m.px(820.0))
        .padding(m.px(40.0))
        .gap(m.px(24.0))
        .radius(m.px(R_CARD))
        .fill(tokens::raised());
    let (yes, no) = match s.kind {
        SuggestKind::Again => {
            let t = md.speed.map_or("a while".into(), |x| {
                duration(f.songs as f64 * SONG_MIN / x)
            });
            p = p
                .child(title(format!("Split {} songs again?", f.songs)))
                .child(line(&format!("Splitting them again with {} takes {t}, in the background.", md.name)))
                .child(line("Kept songs work as they are. New songs are split with the new model either way."));
            ("Split again".to_string(), "Keep them".to_string())
        }
        SuggestKind::Test => {
            let a = advise(md, &f);
            let x = md.speed.unwrap_or(0.0);
            p = p.child(title(a.title.clone())).child(
                row()
                    .w_full()
                    .mt(m.px(-12.0))
                    .py(m.px(14.0))
                    .px(m.px(20.0))
                    .gap(m.px(16.0))
                    .radius(m.px(R_M))
                    .fill(tokens::raised_2())
                    .center_y()
                    .child(fit_meter(m, x, 22.0, 700.0))
                    .child(
                        text(sentence(fit(x).meaning))
                            .font(body(m.px(21.0), 400.0))
                            .color(tokens::text_2())
                            .max_w(m.px(460.0))
                            .wrap(),
                    ),
            );
            p = p.child(line(&a.line));
            if a.changes {
                let word = |v: bool| if v { "On" } else { "Off" };
                p = p.child(overline(m, "Suggested change")).child(
                    row()
                        .w_full()
                        .mt(m.px(-8.0))
                        .py(m.px(14.0))
                        .px(m.px(20.0))
                        .gap(m.px(24.0))
                        .radius(m.px(R_M))
                        .fill(tokens::raised_2())
                        .items_start()
                        .justify_between()
                        .child(
                            col()
                                .gap(m.px(4.0))
                                .child(
                                    text("Split while singing")
                                        .font(body(m.px(22.0), 400.0))
                                        .color(tokens::text_2())
                                        .nowrap(),
                                )
                                .child(
                                    text(a.why)
                                        .font(lh(body(m.px(20.0), 400.0), 1.35))
                                        .color(tokens::text_3())
                                        .max_w(m.px(570.0))
                                        .wrap(),
                                ),
                        )
                        .child(
                            row()
                                .center_y()
                                .gap(m.px(8.0))
                                .child(
                                    text(word(!a.live))
                                        .font(body(m.px(22.0), 600.0))
                                        .color(tokens::text_3())
                                        .nowrap(),
                                )
                                .child(icon("forward", m.px(18.0), tokens::text_1()))
                                .child(
                                    text(word(a.live))
                                        .font(body(m.px(22.0), 700.0))
                                        .color(tokens::text_1())
                                        .nowrap(),
                                ),
                        ),
                );
            }
            if let Some((name, mb)) = &a.lighter {
                p = p.child(warn_line(
                    m,
                    false,
                    &format!(
                        "A lighter model may suit this computer better, for example {name} ({}).",
                        size(*mb)
                    ),
                    W,
                ));
            }
            answers(a.live)
        }
    };
    let b = |label: &str, kind: ButtonKind, primary: bool| {
        ringed_button(m, input, label, kind, None, s.primary == primary)
            .flex_basis(0.0)
            .grow(1.0)
            .on_mouse_enter(move |app: &mut EncoreApp| {
                if let Some(s) = app
                    .settings_ui
                    .vocal
                    .as_mut()
                    .and_then(|v| v.suggest.as_mut())
                {
                    s.primary = primary;
                }
            })
            .on_press(move |app: &mut EncoreApp| answer(app, primary))
    };
    p = p.child(
        row()
            .w_full()
            .gap(m.px(14.0))
            .child(b(&yes, ButtonKind::Primary, true))
            .child(b(&no, ButtonKind::Secondary, false)),
    );
    Some(overlay(m, assets, false, p, |app| answer(app, false)))
}

/// The two answers to a test's suggestion.
fn answers(live: bool) -> (String, String) {
    if live {
        ("Turn on Split while singing".into(), "Keep it off".into())
    } else {
        ("Turn off Split while singing".into(), "Keep it on".into())
    }
}

fn hints(app: &EncoreApp, v: &Vocal, f: &Facts) -> Vec<(&'static [&'static str], String)> {
    const MOVE: &[&str] = &["move"];
    const CONFIRM: &[&str] = &["confirm"];
    const SECONDARY: &[&str] = &["secondary"];
    const BACK: &[&str] = &["back"];
    let mut out: Vec<(&'static [&'static str], String)> = vec![(MOVE, "Move".into())];
    if let Some(s) = &v.suggest {
        let no = match s.kind {
            SuggestKind::Again => "Keep them".to_string(),
            SuggestKind::Test => answers(!f.s.stems_live).1,
        };
        out.extend([(CONFIRM, "Select".into()), (BACK, no)]);
        return out;
    }
    if app.dialog.is_some() {
        out.extend([(CONFIRM, "Select".into()), (BACK, "Cancel".into())]);
        return out;
    }
    if v.adjusting.is_some() {
        return vec![
            (MOVE, "Adjust".into()),
            (CONFIRM, "Done".into()),
            (BACK, "Cancel".into()),
        ];
    }
    if v.stage == Stage::Models {
        if let Some(m) = f.models.iter().find(|m| m.id == v.key) {
            let download = |b: &VocalSplittingBusy| b.step == VocalSplittingStep::Download;
            match f.busy {
                Some(b) if b.id == m.id => out.push((
                    CONFIRM,
                    if download(b) {
                        "Cancel download"
                    } else {
                        "Cancel test"
                    }
                    .into(),
                )),
                Some(b) => {
                    let name = f
                        .models
                        .iter()
                        .find(|o| o.id == b.id)
                        .map_or("", |o| o.name.as_str());
                    out.push((
                        CONFIRM,
                        format!(
                            "{} {name}…",
                            if download(b) {
                                "Downloading"
                            } else {
                                "Testing"
                            }
                        ),
                    ));
                }
                None => {
                    let used = f.s.stems_model.as_ref() == Some(&m.id);
                    if !(used && m.speed.is_some()) {
                        let l = if !m.downloaded {
                            "Download"
                        } else if m.speed.is_none() {
                            "Test speed"
                        } else {
                            "Use this model"
                        };
                        out.push((CONFIRM, l.into()));
                    }
                    if m.downloaded {
                        out.push((SECONDARY, "Remove".into()));
                    }
                }
            }
        }
    } else {
        out.push((
            CONFIRM,
            if is_value(v.stage, &v.key) {
                "Adjust"
            } else {
                "Select"
            }
            .into(),
        ));
    }
    out.push((&["jumpPrev", "jumpNext"], "Section".into()));
    out.push((
        BACK,
        if v.stage == Stage::Page {
            "Back"
        } else {
            "Vocal splitting"
        }
        .into(),
    ));
    out
}

fn help(v: &Vocal, f: &Facts) -> (String, Vec<String>) {
    let of = |t: &str, b: &[&str]| {
        (
            t.to_string(),
            b.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
    };
    if v.stage == Stage::Models {
        if let Some(m) = f.models.iter().find(|m| m.id == v.key) {
            if let Some(b) = f.busy.filter(|b| b.id == m.id) {
                return of(
                    &m.name,
                    &[
                        if b.step == VocalSplittingStep::Download {
                            "Downloading. Then the app checks how fast it runs on this computer and suggests settings."
                        } else {
                            "Checking how fast it runs on this computer: about 10 seconds."
                        },
                        "Select it again to cancel. The model you use now stays as it is.",
                    ],
                );
            }
            let what = if m.karaoke == Some(true) {
                "Splits the lead singer from the backing singers, so the music can keep the backing vocals."
            } else {
                "Splits each song into the singer and the music."
            };
            let speed = match (m.downloaded, m.speed) {
                (true, Some(s)) => format!("{}: {}. You can remove it here to free {}.", fit(s).word, fit(s).meaning, size(m.mb)),
                (true, None) => "Not tested yet. Select it to check how fast it runs here.".into(),
                _ => format!("Selecting it downloads {}, then checks how fast it runs here. You can cancel at any time.", size(m.mb)),
            };
            let needs = match m.needs {
                ModelNeeds::Any => "runs on almost any computer",
                ModelNeeds::Fast => "a reasonably fast computer",
                ModelNeeds::VeryFast => "a very fast computer",
            };
            return (
                m.name.clone(),
                vec![
                    format!("{}. {what}", quality(m)),
                    speed,
                    format!("Needs: {needs}."),
                    format!("Licence: {}.", m.licence),
                ],
            );
        }
    }
    match v.key.as_str() {
        "status" => of("Paused", &["Splitting waits while the laptop runs on battery. Plug it in, or change Pause on battery in Performance."]),
        "model" => {
            let second = match f.active.and_then(|a| Some((a, a.speed?))) {
                Some((a, s)) => format!("{}: {}, {}.", a.name, fit(s).word.to_lowercase(), fit(s).meaning),
                None => "Nothing is downloaded until you choose a model. Each one shows how good it sounds and what computer it needs.".into(),
            };
            of("Model", &["What splits your songs. Bigger models sound cleaner and need a faster computer.", &second])
        }
        "lighter" => match f.lighter() {
            Some(l) => (
                format!("Try {}", l.name),
                vec![format!("Downloads {} ({}), a lighter model that splits much faster on slow computers. It sounds a little less clean.", l.name, size(l.mb))],
            ),
            None => of("", &[]),
        },
        "mode" => of(
            "Split automatically",
            &[
                "Off: only songs you split yourself on Get Ready.",
                "Picked and new songs: the song you open on Get Ready, and downloads.",
                "All songs: your whole library, bit by bit.",
            ],
        ),
        "performance" => of("Performance", &["Whether songs are split while you sing, what splitting runs on, and how much of the computer it may use."]),
        "live" => of(
            "Split while singing",
            &[
                "A song you pick can start right away: it’s split while it plays. It starts with the guide vocal only if the split can keep up to the end.",
                "Otherwise it plays with the original singer, all the way through.",
            ],
        ),
        "battery" => of("Pause on battery", &["While the laptop runs on battery, nothing is split. Plug it in and splitting carries on."]),
        "run" => of(
            "Run on",
            &[
                "Best uses whatever split songs fastest in the speed test. Only what works with the model in use is listed.",
                "Pick something else to keep, for example, the graphics card free for a game.",
            ],
        ),
        "speed" => of(
            "Speed",
            &["Slow uses little of the computer and takes longer. Balanced uses about half. Fast uses everything it can, so other apps may slow down."],
        ),
        "retest" => of("Test speed again", &["Checks again how fast the model runs here. If a setting should change, the app suggests it."]),
        "stems" => of("Remove guide vocals", &["Deletes the guide vocals the app made. Vocal tracks that came with a song stay."]),
        _ => of("Vocal splitting", &["Splits each song into the singer and the music, so every song gets a guide vocal you can turn down."]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_sizes_read_as_words() {
        assert_eq!(duration(1.0), "about a minute");
        assert_eq!(duration(12.4), "about 12 minutes");
        assert_eq!(duration(200.0), "about 3 hours");
        assert_eq!(duration(60.0 * 24.0 * 3.0), "about 3 days");
        assert_eq!(size(85), "85\u{a0}MB");
        assert_eq!(size(1240), "1.2\u{a0}GB");
    }

    #[test]
    fn a_speed_reads_as_four_steps() {
        assert_eq!([0.2, 0.5, 1.0, 1.3].map(|x| fit(x).steps), [1, 2, 3, 4]);
        assert_eq!(
            sentence(fit(1.0).meaning),
            "Usually keeps up while you sing"
        );
    }
}
