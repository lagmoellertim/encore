//! Settings › Plugins: the rows, a plugin's page, moving the order, and the questions before something is removed.

use crate::app::EncoreApp;
use crate::backend::commands;
use crate::backend::commands::picker::PickerPlaceKind;
use crate::design::assets::AssetBank;
use crate::design::dialog;
use crate::design::kit::{icon, FocusRing};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, display_tracked, hex, lh, overline, tnum, R_L, R_M, R_PILL,
};
use crate::input::{Direction, InputDevice, InputState};
use crate::screens::file_picker::{self, Ask};
use crate::screens::settings::{self, notice, picker, toggle, Kind, Row, RowInfo};
use crate::shell::ToastKind;
use encore_plugins::{OptionSpec, OptionType, PluginInfo, PluginStatus};
use rune::{col, el, row, text, Cursor, El};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Default)]
pub struct PluginsState {
    pub list: Vec<PluginInfo>,
    /// The plugin whose page is open.
    pub page: Option<String>,
    pub page_row: usize,
    /// The focused chip of a multiselect.
    pub chip: usize,
    values: HashMap<String, Value>,
    apply_error: Option<String>,
    /// The value before a select was adjusted, for Back.
    pub adjusting: Option<Value>,
}

impl PluginsState {
    /// Everything a move can change here.
    pub fn mark(&self) -> String {
        let place = (&self.page, self.page_row, self.chip);
        format!("{place:?} {:?} {:?}", self.values, self.adjusting)
    }
}

#[derive(Clone, PartialEq)]
enum PageRow {
    Retry,
    Enabled,
    Option(OptionSpec),
    Remove,
}

fn is_on(p: &PluginInfo) -> bool {
    matches!(p.state, PluginStatus::Ready | PluginStatus::Running)
}

/// The value an option shows: the stored one, else its default, else the type's empty value.
fn option_value(values: &HashMap<String, Value>, o: &OptionSpec) -> Value {
    if let Some(v) = values
        .get(&o.key)
        .filter(|v| !v.is_null())
        .or(o.default.as_ref().filter(|v| !v.is_null()))
    {
        return v.clone();
    }
    match o.r#type {
        OptionType::Checkbox => json!(false),
        OptionType::Multiselect => json!([]),
        OptionType::Select => json!(choices(o).first().map(|c| c.0.clone()).unwrap_or_default()),
        OptionType::Password => json!({ "set": false }),
        OptionType::Text => json!(""),
    }
}

fn choices(o: &OptionSpec) -> Vec<(String, String)> {
    o.choices
        .iter()
        .flatten()
        .map(|c| (c.value.clone(), c.label.clone()))
        .collect()
}

fn password_is_set(v: &Value) -> bool {
    match v {
        Value::String(s) => !s.is_empty(),
        Value::Object(o) => o.get("set") == Some(&json!(true)),
        _ => false,
    }
}

fn picked(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|l| {
            l.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

impl PluginsState {
    pub fn plugin(&self) -> Option<&PluginInfo> {
        self.page
            .as_ref()
            .and_then(|id| self.list.iter().find(|p| p.id == *id))
    }

    fn page_rows(&self) -> Vec<PageRow> {
        let Some(p) = self.plugin() else {
            return Vec::new();
        };
        let retry = p
            .readiness
            .as_ref()
            .is_some_and(|r| !r.ready && r.action.as_deref() == Some("retry"));
        retry
            .then_some(PageRow::Retry)
            .into_iter()
            .chain([PageRow::Enabled])
            .chain(p.options.iter().cloned().map(PageRow::Option))
            .chain([PageRow::Remove])
            .collect()
    }

    fn at(&self) -> Option<PageRow> {
        self.page_rows().get(self.page_row).cloned()
    }

    fn at_type(&self) -> Option<(OptionSpec, OptionType)> {
        match self.at() {
            Some(PageRow::Option(o)) => {
                let t = o.r#type;
                Some((o, t))
            }
            _ => None,
        }
    }
}

/* ---------------- Rows and hints ---------------- */

pub fn rows(st: &PluginsState) -> Vec<RowInfo> {
    let Some(p) = st.plugin() else {
        let mut v: Vec<RowInfo> = st
            .list
            .iter()
            .map(|p| {
                RowInfo::new(
                    p.name.clone(),
                    p.description.clone().unwrap_or_else(|| "A plugin.".into()),
                    Kind::Open,
                )
            })
            .collect();
        v.push(RowInfo::new("Install plugin", "Choose a zip", Kind::Action));
        v.push(RowInfo::new(
            "Check again",
            "Looks for plugins you unzipped into the plugins folder by hand.",
            Kind::Action,
        ));
        v.push(RowInfo::new(
            "Open plugins folder",
            "Shows the folder plugins are installed in.",
            Kind::Action,
        ));
        return v;
    };
    st.page_rows()
        .into_iter()
        .map(|r| match r {
            PageRow::Retry => {
                RowInfo::new("Try again", "Try again asks it once more.", Kind::Action)
            }
            PageRow::Enabled => RowInfo::new(
                "Turned on",
                if p.can_turn_on {
                    "A plugin runs as a program on this computer. Only turn on plugins you trust."
                } else {
                    "This plugin can’t run on this computer."
                },
                Kind::Toggle,
            ),
            PageRow::Remove => RowInfo::new(
                "Remove plugin",
                "Deletes the plugin and its settings. Songs it added stay in your library.",
                Kind::Action,
            ),
            PageRow::Option(o) => {
                let help = o.help.unwrap_or_else(|| {
                    if o.required {
                        "Needed for this plugin to work."
                    } else {
                        "A setting of this plugin."
                    }
                    .into()
                });
                RowInfo::new(o.label, help, Kind::Open)
            }
        })
        .collect()
}

/// The help panel of a plugin that isn't ready.
pub fn help(st: &PluginsState) -> Option<(String, String)> {
    let p = st.plugin()?;
    let r = p.readiness.as_ref().filter(|r| !r.ready)?;
    let words = match r.action.as_deref() {
        Some("options") => "Fix the setting it names below; it tries again when you save.",
        Some("retry") => "Try again asks it once more.",
        _ => "It finishes on its own. You can leave Settings meanwhile.",
    };
    Some((p.name.clone(), words.into()))
}

pub fn hints(app: &EncoreApp, row: usize) -> Vec<(&'static [&'static str], String)> {
    let st = &app.settings_ui.plugins;
    let pad = app.input.glyph_device == InputDevice::Pad;
    let one = |s: &str| vec![(&["confirm"] as &'static [&'static str], s.to_string())];
    let Some(p) = st.plugin() else {
        let n = st.list.len();
        return if row < n {
            one("Open")
        } else if pad && row == n {
            Vec::new()
        } else {
            one("Choose")
        };
    };
    match st.at() {
        Some(PageRow::Retry) => one("Try again"),
        Some(PageRow::Enabled) if p.can_turn_on => {
            one(if is_on(p) { "Turn off" } else { "Turn on" })
        }
        Some(PageRow::Remove) => one("Remove plugin"),
        Some(PageRow::Option(o)) => match o.r#type {
            OptionType::Select => one("Adjust"),
            OptionType::Multiselect => {
                vec![(&["move"], "Move".into()), (&["confirm"], "Pick".into())]
            }
            OptionType::Checkbox => one("Switch"),
            _ if pad => Vec::new(),
            _ => one("Edit"),
        },
        _ => Vec::new(),
    }
}

/* ---------------- Actions ---------------- */

/// The list as the host has it now; a page whose plugin is gone returns to the list.
pub fn refresh(app: &mut EncoreApp) {
    let list = app.backend.plugin_infos();
    let st = &mut app.settings_ui.plugins;
    st.list = list;
    if st.plugin().is_none() {
        st.page = None;
        st.adjusting = None;
    }
}

fn open_page(app: &mut EncoreApp, id: String) {
    let values = app
        .backend
        .app_state
        .as_ref()
        .and_then(|st| commands::plugins::plugins_options_get(id.clone(), st).ok())
        .unwrap_or_default();
    let st = &mut app.settings_ui.plugins;
    st.page = Some(id);
    st.page_row = 0;
    st.chip = 0;
    st.apply_error = None;
    st.adjusting = None;
    st.values = values;
}

fn save_options(app: &mut EncoreApp, values: HashMap<String, Value>) {
    let Some(id) = app.settings_ui.plugins.page.clone() else {
        return;
    };
    let page = id.clone();
    app.backend.work_async(
        move |st| async move { commands::plugins::plugins_options_set(id, values, &st).await },
        move |app, res| {
            let st = &mut app.settings_ui.plugins;
            if st.page.as_ref() == Some(&page) {
                st.apply_error = match res {
                    Ok(refused) => refused.map(|r| r.message),
                    Err(e) => Some(e.to_string()),
                };
            }
        },
    );
}

fn set_option(app: &mut EncoreApp, o: &OptionSpec, v: Value) {
    let shown = if o.r#type == OptionType::Password {
        json!({ "set": password_is_set(&v) })
    } else {
        v.clone()
    };
    app.settings_ui.plugins.values.insert(o.key.clone(), shown);
    save_options(app, HashMap::from([(o.key.clone(), v)]));
}

fn toggle_chip(app: &mut EncoreApp, o: &OptionSpec, at: usize) {
    let Some((value, _)) = choices(o).into_iter().nth(at) else {
        return;
    };
    let mut list = picked(&option_value(&app.settings_ui.plugins.values, o));
    match list.iter().position(|x| *x == value) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(value),
    }
    set_option(app, o, json!(list));
}

fn edit_text(app: &mut EncoreApp, o: OptionSpec) {
    if app.input.glyph_device == InputDevice::Pad {
        app.push_toast("Use a keyboard to type this", ToastKind::Warning);
        return;
    }
    let name = app
        .settings_ui
        .plugins
        .plugin()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let secret = o.r#type == OptionType::Password;
    let initial = match option_value(&app.settings_ui.plugins.values, &o) {
        Value::String(s) if !secret => s,
        v @ (Value::Number(_) | Value::Bool(_)) if !secret => v.to_string(),
        _ => String::new(),
    };
    let entry = dialog::Entry {
        overline: name,
        title: o.label.clone(),
        placeholder: if secret {
            "New password".into()
        } else {
            o.placeholder.clone().unwrap_or_else(|| o.label.clone())
        },
        note: secret.then_some("The saved password stays until you type a new one."),
        secret,
    };
    dialog::text_entry(app, entry, &initial, move |app, typed| {
        if !secret {
            set_option(app, &o, json!(typed.trim()));
        } else if !typed.is_empty() {
            set_option(app, &o, json!(typed));
        }
    });
}

fn set_enabled(
    app: &mut EncoreApp,
    id: String,
    on: bool,
    done: impl FnOnce(&mut EncoreApp, bool) + Send + 'static,
) {
    let events = app.backend.events.clone();
    app.backend.work_async(
        move |st| async move {
            commands::plugins::plugins_set_enabled(events, id, on, &st)
                .await
                .is_ok()
        },
        move |app, ok| {
            refresh(app);
            done(app, ok);
        },
    );
}

/// "Turn on …? It runs as a program on this computer …"
fn ask_trust(app: &mut EncoreApp, id: String, name: String) {
    let msg = format!("Turn on {name}? It runs as a program on this computer and can read your files. Only turn on plugins you trust.");
    dialog::choice(app, msg, None, "Turn on", "Not now", move |app| {
        let name = name.clone();
        set_enabled(app, id.clone(), true, move |app, ok| {
            if ok {
                app.push_toast(format!("{name} is on"), ToastKind::Info);
            } else {
                app.push_toast(format!("Couldn't turn on {name}."), ToastKind::Warning);
            }
        });
    });
}

fn install(app: &mut EncoreApp, path: String) {
    let events = app.backend.events.clone();
    app.backend.work_async(
        move |st| async move { commands::plugins::plugins_install(events, path, &st).await },
        |app, res| match res {
            Ok(info) => {
                refresh(app);
                let st = &mut app.settings_ui;
                if let Some(at) = st.plugins.list.iter().position(|p| p.id == info.id) {
                    st.plugins.page = None;
                    settings::set_plugin_row(app, at);
                }
                ask_trust(app, info.id, info.name);
            }
            Err(e) => app.push_toast(e.to_string(), ToastKind::Warning),
        },
    );
}

fn pick_zip(app: &mut EncoreApp) {
    file_picker::open(
        app,
        Ask {
            caller: "plugin",
            title: "Install a plugin",
            lead: "Choose the plugin's .zip file.",
            extension: Some("zip"),
            choose_label: "Install",
            empty_text: Some("No plugin files in here. Plugins come as .zip files."),
            start_in: PickerPlaceKind::Downloads,
            done: Rc::new(|app, path| {
                let path = path.to_string_lossy().into_owned();
                let zip = path.clone();
                app.backend.work(
                    move |_, st| commands::plugins::plugins_inspect_zip(zip, st),
                    move |app, res| match res {
                        Err(e) => app.push_toast(e.to_string(), ToastKind::Warning),
                        Ok(zip) => match app.settings_ui.plugins.list.iter().find(|p| p.id == zip.id) {
                            None => install(app, path),
                            Some(p) => {
                                let msg = if p.version == zip.version {
                                    format!("Replace {} with the same version?", zip.name)
                                } else {
                                    format!("Update {} from {} to {}?", zip.name, p.version, zip.version)
                                };
                                dialog::choice(app, msg, Some("Its settings stay. You turn it on again after updating."), "Update", "Cancel", move |app| {
                                    install(app, path.clone())
                                });
                            }
                        },
                    },
                );
            }),
        },
    );
}

fn ask_remove(app: &mut EncoreApp, id: String, name: String) {
    let msg =
        format!("Remove {name}? Its settings are deleted. Songs it added stay in your library.");
    dialog::confirm(app, msg, "Remove", move |app| {
        let st = &mut app.settings_ui.plugins;
        let at = st.list.iter().position(|p| p.id == id).unwrap_or(0);
        // The next plugin, or the previous when it was last, or Install plugin
        let to = at.min(st.list.len().saturating_sub(2));
        st.page = None;
        settings::set_plugin_row(app, to);
        let (events, id, name) = (app.backend.events.clone(), id.clone(), name.clone());
        app.backend.work_async(
            move |st| async move {
                commands::plugins::plugins_remove(events, id, &st)
                    .await
                    .is_ok()
            },
            move |app, ok| {
                refresh(app);
                if ok {
                    app.push_toast(format!("{name} removed"), ToastKind::Info);
                } else {
                    app.push_toast(format!("Couldn't remove {name}."), ToastKind::Warning);
                }
            },
        );
    });
}

pub fn confirm(app: &mut EncoreApp, row: usize) {
    let Some(p) = app.settings_ui.plugins.plugin().cloned() else {
        let list = &app.settings_ui.plugins.list;
        let n = list.len();
        if row < n {
            let id = list[row].id.clone();
            open_page(app, id);
        } else if row == n {
            pick_zip(app);
        } else if row == n + 1 {
            app.backend.rescan_plugins_live();
            app.push_toast("Plugins checked", ToastKind::Info);
        } else {
            app.backend.open_plugins_folder();
        }
        return;
    };
    match app.settings_ui.plugins.at() {
        Some(PageRow::Retry) => save_options(app, HashMap::new()),
        Some(PageRow::Enabled) if !p.can_turn_on => {}
        Some(PageRow::Enabled) if is_on(&p) => set_enabled(app, p.id, false, |app, ok| {
            if !ok {
                app.push_toast("Couldn't turn that plugin off.", ToastKind::Warning);
            }
        }),
        Some(PageRow::Enabled) => ask_trust(app, p.id, p.name),
        Some(PageRow::Remove) => ask_remove(app, p.id, p.name),
        Some(PageRow::Option(o)) => {
            let st = &mut app.settings_ui.plugins;
            let v = option_value(&st.values, &o);
            match o.r#type {
                OptionType::Checkbox => set_option(app, &o, json!(v != json!(true))),
                OptionType::Select => {
                    st.adjusting = if st.adjusting.is_some() {
                        None
                    } else {
                        Some(v)
                    }
                }
                OptionType::Multiselect => {
                    let at = st.chip;
                    toggle_chip(app, &o, at);
                }
                _ => edit_text(app, o),
            }
        }
        None => {}
    }
}

/// Left or Right on a row; true when it was used, false when Left should go to the sections.
pub fn step(app: &mut EncoreApp, d: Direction) -> bool {
    let by: i32 = if d == Direction::Left { -1 } else { 1 };
    let st = &mut app.settings_ui.plugins;
    match st.at_type() {
        Some((o, OptionType::Select)) if st.adjusting.is_some() => {
            let list = choices(&o);
            let v = option_value(&st.values, &o);
            let at = list.iter().position(|c| v == json!(c.0)).unwrap_or(0) as i32;
            if !list.is_empty() {
                let next = list[(at + by).rem_euclid(list.len() as i32) as usize]
                    .0
                    .clone();
                set_option(app, &o, json!(next));
            }
            true
        }
        Some((o, OptionType::Multiselect)) if !(by < 0 && st.chip == 0) => {
            st.chip = (st.chip as i32 + by).clamp(0, choices(&o).len() as i32 - 1) as usize;
            true
        }
        _ => by > 0,
    }
}

/// A click on an arrow of the focused row's picker: the next choice, round and round.
pub fn nudge(app: &mut EncoreApp, by: i32) {
    let st = &app.settings_ui.plugins;
    let Some((o, OptionType::Select)) = st.at_type() else {
        return;
    };
    let l = choices(&o);
    if l.is_empty() {
        return;
    }
    let v = option_value(&st.values, &o);
    let at = l.iter().position(|c| v == json!(c.0)).unwrap_or(0) as i32;
    let to = (at + by).rem_euclid(l.len() as i32) as usize;
    set_option(app, &o, json!(l[to].0));
}

/// Back on a row; false when there is nothing to close.
pub fn back(app: &mut EncoreApp) -> bool {
    let st = &mut app.settings_ui.plugins;
    if let Some(was) = st.adjusting.take() {
        if let Some((o, _)) = st.at_type() {
            set_option(app, &o, was);
        }
        return true;
    }
    let Some(id) = st.page.take() else {
        return false;
    };
    st.apply_error = None;
    let at = st.list.iter().position(|p| p.id == id).unwrap_or(0);
    settings::set_plugin_row(app, at);
    true
}

/* ---------------- Drawing ---------------- */

fn tile(m: StageMetrics, assets: &AssetBank, p: &PluginInfo, big: bool) -> El {
    let quiet = !is_on(p);
    let (size, radius, font) = if big {
        (96.0, R_L, 48.0)
    } else {
        (52.0, R_M, 26.0)
    };
    let t = el()
        .size(m.px(size), m.px(size))
        .radius(m.px(radius))
        .center();
    if let Some(px) = p.icon.as_deref().and_then(|i| assets.load_cover(i)) {
        return t.fill(tokens::raised_2()).clip_rounded(m.px(radius)).child(
            el().size(m.px(size), m.px(size))
                .pixels_fit(&px, rune::SurfaceFit::Fit)
                .opacity(if quiet { 0.55 } else { 1.0 }),
        );
    }
    let (bg, fg) = if quiet {
        (tokens::raised_2(), tokens::text_2())
    } else {
        (tokens::ivory(), tokens::ink())
    };
    let letter = p
        .name
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    t.fill(bg).child(
        text(letter)
            .font(display_tracked(m.px(font), 800.0, -0.02))
            .color(fg),
    )
}

fn state_chip(m: StageMetrics, s: PluginStatus) -> El {
    let (label, bg, fg) = match s {
        PluginStatus::Off => ("Off", tokens::raised_2(), tokens::text_2()),
        PluginStatus::Ready | PluginStatus::Running => ("On", tokens::ivory(), tokens::ink()),
        PluginStatus::Unavailable => ("Unavailable", tokens::raised_2(), tokens::text_3()),
        PluginStatus::Error => ("Error", tokens::raised_2(), hex("#ff6b4a")),
    };
    row()
        .h(m.px(34.0))
        .px(m.px(14.0))
        .radius(R_PILL)
        .fill(bg)
        .center()
        .child(text(label).font(body(m.px(16.0), 700.0)).color(fg).nowrap())
}

fn row_sub(p: &PluginInfo) -> String {
    if let Some((r, msg)) = p
        .readiness
        .as_ref()
        .filter(|r| !r.ready)
        .and_then(|r| Some((r, r.message.as_ref()?)))
    {
        return match r.progress {
            Some(x) => format!("{msg} · {}%", (x * 100.0).round()),
            None => msg.clone(),
        };
    }
    p.message
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Version {}", p.version))
}

pub fn list(m: StageMetrics, assets: &AssetBank, app: &EncoreApp, focus: Option<usize>) -> Vec<El> {
    let input = &app.input;
    let l = &app.settings_ui.plugins.list;
    let n = l.len();
    let mut out = Vec::new();
    if n == 0 {
        out.push(notice(
            m,
            false,
            "No plugins yet. Plugins add things to the app, like places to get songs.",
        ));
    } else {
        out.push(
            text("INSTALLED")
                .font(overline(m.px(13.0)))
                .color(tokens::text_3())
                .mb(m.px(14.0)),
        );
    }
    for (i, p) in l.iter().enumerate() {
        out.push(
            Row::new(m, &p.name)
                .lead(tile(m, assets, p, false))
                .sub(row_sub(p))
                .detail(state_chip(m, p.state))
                .opens()
                .state(focus == Some(i), false)
                .build(m, input, i),
        );
    }
    if n > 0 {
        out.push(el().h(m.px(10.0)));
    }
    for (k, (label, ic)) in [
        ("Install plugin", "plus"),
        ("Check again", "rotate"),
        ("Open plugins folder", "folder"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut r = Row::new(m, label)
            .lead(settings::row_icon(m, ic, 48.0))
            .state(focus == Some(n + k), false);
        if k == 0 {
            r = r.sub("Choose a zip");
        }
        out.push(r.build(m, input, n + k));
    }
    out
}

fn value_text(m: StageMetrics, value: &str, empty: &str) -> El {
    if value.is_empty() {
        text(empty)
            .font(body(m.px(18.0), 500.0))
            .color(tokens::text_off())
            .nowrap()
    } else {
        text(value)
            .max_w(m.px(300.0))
            .font(display_tracked(m.px(21.0), 800.0, -0.02))
            .color(tokens::ivory())
            .nowrap()
            .truncate()
    }
}

/// `ChipGroup`: as many chips a line as fit 520 px, from the right.
fn chips(
    m: StageMetrics,
    input: &InputState,
    o: &OptionSpec,
    on: &[String],
    at: Option<usize>,
    idx: usize,
) -> El {
    let mut lines: Vec<(f32, El)> = Vec::new();
    for (i, (value, label)) in choices(o).into_iter().enumerate() {
        let lit = on.contains(&value);
        let fg = if lit {
            tokens::text_1()
        } else {
            tokens::text_2()
        };
        // About how wide the chip is, for wrapping
        let w = 32.0 + label.chars().count() as f32 * 10.0 + if lit { 24.0 } else { 0.0 };
        let mut c = row()
            .h(m.px(44.0))
            .px(m.px(16.0))
            .radius(R_PILL)
            .gap(m.px(10.0))
            .center_y()
            .fill(tokens::raised_2());
        if lit {
            c = c.child(icon("check", m.px(18.0), fg));
        }
        c = c.child(text(label).font(body(m.px(18.0), 700.0)).color(fg).nowrap());
        if at == Some(i) && input.show_focus_ring() {
            c = c.focus_outline(m.px(2.0), m.px(2.0), tokens::ivory());
        }
        let spec = o.clone();
        c = c
            .cursor(Cursor::Pointer)
            .on_press(move |app: &mut EncoreApp| {
                settings::focus_row(app, idx);
                app.settings_ui.plugins.chip = i;
                toggle_chip(app, &spec, i);
            });
        match lines.last_mut().filter(|(used, _)| used + 8.0 + w <= 520.0) {
            Some((used, line)) => {
                *used += 8.0 + w;
                *line = std::mem::replace(line, el()).child(c);
            }
            None => lines.push((w, row().gap(m.px(8.0)).child(c))),
        }
    }
    let mut out = col().gap(m.px(8.0)).items_end();
    for (_, l) in lines {
        out = out.child(l);
    }
    out
}

fn option_row(m: StageMetrics, app: &EncoreApp, o: &OptionSpec, i: usize, focused: bool) -> El {
    let input = &app.input;
    let st = &app.settings_ui.plugins;
    let pad = input.glyph_device == InputDevice::Pad;
    let v = option_value(&st.values, o);
    let mut label = row().min_w(0.0).child(
        text(&o.label)
            .font(body(m.px(21.0), 600.0))
            .color(tokens::ivory())
            .nowrap()
            .truncate(),
    );
    if o.required {
        label = label.child(
            text(" · Needed")
                .font(body(m.px(21.0), 500.0))
                .color(tokens::text_3())
                .nowrap(),
        );
    }
    let adjusting = focused && st.adjusting.is_some();
    let mut r = Row::with_label(label).state(focused, adjusting);
    let mut sub = o.help.clone();
    r = match o.r#type {
        OptionType::Checkbox => r.control(toggle(m, v == json!(true))),
        OptionType::Select => {
            let l = choices(o);
            let at = l.iter().position(|c| v == json!(c.0)).unwrap_or(0);
            let names: Vec<&str> = l.iter().map(|c| c.1.as_str()).collect();
            if names.is_empty() {
                r
            } else {
                r.control(picker(m, &names, at, true, adjusting, i))
            }
        }
        OptionType::Multiselect => {
            let on = picked(&v);
            sub = sub.or_else(|| {
                Some(if on.is_empty() {
                    "None picked".into()
                } else {
                    format!("{} picked", on.len())
                })
            });
            r.control(chips(m, input, o, &on, focused.then_some(st.chip), i))
        }
        t => {
            if pad {
                sub = Some("Type it with a keyboard".into());
            }
            let d = if t == OptionType::Password {
                value_text(
                    m,
                    if password_is_set(&v) {
                        "••••••••"
                    } else {
                        ""
                    },
                    "Not set",
                )
            } else {
                value_text(
                    m,
                    v.as_str().unwrap_or(""),
                    o.placeholder
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Empty"),
                )
            };
            r.detail(d).opens()
        }
    };
    if let Some(s) = sub {
        r = r.sub(s);
    }
    r.build(m, input, i)
}

pub fn page(
    m: StageMetrics,
    assets: &AssetBank,
    app: &EncoreApp,
    p: &PluginInfo,
    focus: Option<usize>,
) -> Vec<El> {
    let input = &app.input;
    let st = &app.settings_ui.plugins;
    let on = is_on(p);
    let mut meta = format!("Version {}", p.version);
    if let Some(h) = &p.homepage {
        meta += &format!(
            " · {}",
            h.trim_start_matches("https://")
                .trim_start_matches("http://")
        );
    }
    let mut head = col()
        .grow(1.0)
        .flex_basis(0.0)
        .min_w(0.0)
        .gap(m.px(6.0))
        .child(
            text(&p.name)
                .font(lh(display_tracked(m.px(44.0), 800.0, -0.035), 1.05))
                .color(tokens::ivory())
                .nowrap(),
        )
        .child(
            text(meta)
                .font(lh(body(m.px(18.0), 600.0), 1.5))
                .color(tokens::text_3())
                .nowrap(),
        );
    if let Some(d) = &p.description {
        head = head.child(
            text(d)
                .w(m.px(settings::rows_w() - 120.0))
                .wrap()
                .font(lh(body(m.px(20.0), 400.0), 1.5))
                .color(tokens::text_2()),
        );
    }
    let mut out = vec![row()
        .center_y()
        .gap(m.px(24.0))
        .pt(m.px(6.0))
        .pb(m.px(10.0))
        .child(tile(m, assets, p, true))
        .child(head)];
    let waiting = p.readiness.as_ref().filter(|r| !r.ready);
    if let Some((r, msg)) = waiting.and_then(|r| Some((r, r.message.as_ref()?))) {
        let mut c = col()
            .gap(m.px(12.0))
            .pt(m.px(2.0))
            .pb(m.px(6.0))
            .child(notice(m, r.action.is_some(), msg));
        if let Some(x) = r.progress {
            let w = 560.0 - 16.0 - 56.0;
            c = c.child(
                row()
                    .center_y()
                    .gap(m.px(16.0))
                    .child(
                        el().size(m.px(w), m.px(8.0))
                            .radius(m.px(4.0))
                            .fill(tokens::raised_2())
                            .child(
                                el().size(m.px(w * (x as f32).clamp(0.02, 1.0)), m.px(8.0))
                                    .radius(m.px(4.0))
                                    .fill(tokens::ivory()),
                            ),
                    )
                    .child(
                        row().w(m.px(56.0)).justify_end().child(
                            text(format!("{}%", (x * 100.0).round()))
                                .font(tnum(display_tracked(m.px(22.0), 800.0, 0.0)))
                                .color(tokens::ivory())
                                .nowrap(),
                        ),
                    ),
            );
        }
        out.push(c);
    }
    if let Some(msg) = p.message.as_ref().filter(|_| waiting.is_none()) {
        out.push(notice(m, p.state != PluginStatus::Off, msg));
    }
    if let Some(e) = &st.apply_error {
        out.push(notice(m, true, e));
    }
    let mut first = true;
    for (i, r) in st.page_rows().into_iter().enumerate() {
        let focused = focus == Some(i);
        out.push(match r {
            PageRow::Retry => Row::new(m, "Try again")
                .lead(settings::row_icon(m, "rotate", 48.0))
                .state(focused, false)
                .build(m, input, i),
            PageRow::Enabled => Row::new(m, "Turned on")
                .control(toggle(m, on))
                .dimmed(!p.can_turn_on)
                .state(focused, false)
                .build(m, input, i),
            PageRow::Remove => Row::with_label(
                text("Remove plugin")
                    .font(body(m.px(21.0), 600.0))
                    .color(hex("#FF6B4A"))
                    .nowrap(),
            )
            .lead(settings::row_icon(m, "trash", 48.0))
            .state(focused, false)
            .build(m, input, i)
            .mt(m.px(18.0)),
            PageRow::Option(o) => {
                let r = option_row(m, app, &o, i, focused);
                if std::mem::take(&mut first) {
                    col()
                        .w_full()
                        .child(
                            text("SETTINGS")
                                .font(overline(m.px(13.0)))
                                .color(tokens::text_3())
                                .mt(m.px(14.0))
                                .mb(m.px(4.0)),
                        )
                        .child(r)
                } else {
                    r
                }
            }
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn option(t: OptionType, default: Option<Value>) -> OptionSpec {
        OptionSpec {
            key: "k".into(),
            r#type: t,
            label: "K".into(),
            help: None,
            required: false,
            default,
            choices: None,
            placeholder: None,
        }
    }

    #[test]
    fn an_option_shows_its_stored_value_then_its_default() {
        let o = option(OptionType::Text, Some(json!("a")));
        assert_eq!(option_value(&HashMap::new(), &o), json!("a"));
        assert_eq!(
            option_value(&HashMap::from([("k".to_string(), json!("b"))]), &o),
            json!("b")
        );
        assert_eq!(
            option_value(&HashMap::new(), &option(OptionType::Multiselect, None)),
            json!([])
        );
    }

    #[test]
    fn a_saved_password_shows_only_that_it_is_set() {
        assert!(password_is_set(&json!({ "set": true })));
        assert!(!password_is_set(&json!({ "set": false })));
        assert!(!password_is_set(&json!("")));
    }
}
