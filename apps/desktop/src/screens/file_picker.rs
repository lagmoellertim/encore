//! The file picker (doc-39): a port of `components/file-picker/` (the View, the container and the model). A sheet over
//! the screen that opened it: places and drives on the left, the open folder on the right, the hints at its bottom.

use crate::app::EncoreApp;
use crate::backend::commands::picker::{
    self, PickerEntry, PickerEntryKind, PickerListing, PickerPlace, PickerPlaceKind,
};
use crate::design::assets::AssetBank;
use crate::design::dialog::overlay;
use crate::design::kit::{hint_el, icon};
use crate::design::kit::{FocusRing, MouseEnter};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{self, body, display_tracked, hexa, lh, ls, tnum, R_M, R_XL};
use crate::input::{Direction, InputState, SemanticAction};
use encore_store::SettingsPatch;
use rune::{col, el, row, text, Cursor, El, GesturePhase};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const ROW_H: f32 = 64.0;
const ROW_GAP: f32 = 4.0;
const PAD: f32 = 8.0;
/// The sheet (1320 × 860, 44/52/28 padding), less the 320 px places and their gap.
const LIST_W: f32 = 1320.0 - 104.0 - 320.0 - 32.0;
const CRUMB_H: f32 = 26.0;
/// The sheet's 860 less its padding, the header, the hints and two gaps.
const BODY_H: f32 = 599.0;
/// The app's scrollbar (`::-webkit-scrollbar`), which takes its width from the rows.
const BAR: f32 = 6.0;
const DRIVE_H: f32 = 64.0;
const PLACE_H: f32 = 60.0;
const LOADING_DELAY_S: f64 = 0.3;
const ERROR_TEXT: &str = "Encore can't open this folder. Choose another folder.";

/// Who opens it and for what (`FilePickerScreenProps`).
#[derive(Clone)]
pub struct Ask {
    /// The key its last folder is kept under (`picker_last`).
    pub caller: &'static str,
    pub title: &'static str,
    pub lead: &'static str,
    /// Picks a file of this type; none picks a folder.
    pub extension: Option<&'static str>,
    pub choose_label: &'static str,
    pub empty_text: Option<&'static str>,
    /// Where it starts without a usable last folder.
    pub start_in: PickerPlaceKind,
    pub done: Rc<dyn Fn(&mut EncoreApp, PathBuf)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Zone {
    Places,
    List,
}

pub struct FilePickerState {
    ask: Ask,
    places: Vec<PickerPlace>,
    path: PathBuf,
    /// None while the folder is being read.
    listing: Option<PickerListing>,
    asked_at: f64,
    zone: Zone,
    place_idx: usize,
    /// The focused row's name, per folder, while the picker is open.
    memory: HashMap<PathBuf, String>,
    y: f32,
    /// The places' own scroll.
    py: f32,
}

impl FilePickerState {
    /// Everything a move can change here.
    pub fn mark(&self) -> String {
        let row = self.memory.get(&self.path);
        let list = self.zone == Zone::List;
        format!("{list} {} {:?} {row:?}", self.place_idx, self.path)
    }
}

/* ---------------- Model ---------------- */

fn place_of(path: &Path, places: &[PickerPlace]) -> Option<usize> {
    (0..places.len())
        .filter(|&i| path.starts_with(&places[i].path))
        .max_by_key(|&i| places[i].path.len())
}

/// The place's label, then the folders below it; without a place, the path's parts.
fn crumbs(path: &Path, place: Option<&PickerPlace>) -> Vec<String> {
    let parts = |p: &Path| -> Vec<String> {
        p.components()
            .filter(|c| matches!(c, std::path::Component::Normal(_)))
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    match place {
        None => parts(path),
        Some(p) => std::iter::once(p.label.clone())
            .chain(parts(path.strip_prefix(&p.path).unwrap_or(path)))
            .collect(),
    }
}

/// Keeps the first crumb and as many of the last ones as fit, with one "…" for the dropped middle.
fn collapse(trail: Vec<String>, fits: impl Fn(&[String]) -> bool) -> Vec<String> {
    if trail.len() <= 2 || fits(&trail) {
        return trail;
    }
    let mut last = Vec::new();
    for keep in (1..=trail.len() - 2).rev() {
        last = vec![trail[0].clone(), "…".to_string()];
        last.extend_from_slice(&trail[trail.len() - keep..]);
        if fits(&last) {
            break;
        }
    }
    last
}

fn one_decimal(n: f64) -> String {
    let s = format!("{n:.1}");
    s.strip_suffix(".0").map(String::from).unwrap_or(s)
}

fn format_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e12 {
        format!("{} TB", one_decimal(b / 1e12))
    } else if b >= 1e9 {
        format!("{} GB", one_decimal(b / 1e9))
    } else if b >= 1e6 {
        format!("{} MB", one_decimal(b / 1e6))
    } else {
        format!("{} KB", ((b / 1e3).round() as u64).max(1))
    }
}

fn format_free(free: u64) -> String {
    let f = free as f64;
    if f >= 1e12 {
        format!("{} TB free", one_decimal(f / 1e12))
    } else {
        format!("{} GB free", (f / 1e9).round() as u64)
    }
}

impl FilePickerState {
    fn usable(&self, e: &PickerEntry) -> bool {
        e.kind == PickerEntryKind::Folder
            || self
                .ask
                .extension
                .is_some_and(|x| e.name.to_lowercase().ends_with(&format!(".{x}")))
    }

    fn entries(&self) -> &[PickerEntry] {
        match &self.listing {
            Some(PickerListing::Entries { entries }) => entries,
            _ => &[],
        }
    }

    /// The focused row: the one remembered for this folder, else the first that can be used.
    fn row(&self) -> Option<usize> {
        let l = self.entries();
        let kept = self.memory.get(&self.path);
        l.iter()
            .position(|e| self.usable(e) && Some(&e.name) == kept)
            .or_else(|| l.iter().position(|e| self.usable(e)))
    }

    fn view_h(&self) -> f32 {
        BODY_H - CRUMB_H - 16.0 + PAD
    }

    fn content_h(&self) -> f32 {
        let n = self.entries().len() as f32;
        (n * (ROW_H + ROW_GAP) - ROW_GAP).max(0.0) + 2.0 * PAD
    }

    fn scroll_to(&mut self, y: f32) {
        self.y = y.clamp(0.0, (self.content_h() - self.view_h()).max(0.0));
    }

    fn reveal(&mut self, i: usize) {
        let top = PAD + i as f32 * (ROW_H + ROW_GAP);
        let (a, b) = (top - PAD, top + ROW_H + PAD);
        if a < self.y {
            self.scroll_to(a);
        } else if b > self.y + self.view_h() {
            self.scroll_to(b - self.view_h());
        }
    }

    fn is_drive(&self, i: usize) -> bool {
        matches!(
            self.places[i].kind,
            PickerPlaceKind::System | PickerPlaceKind::Drive
        )
    }

    /// Where a place's row starts and ends in the places column, and the column's height.
    fn place_span(&self, at: usize) -> (f32, f32, f32) {
        let (mut y, mut span) = (PAD, (0.0, 0.0));
        for drives in [false, true] {
            let rows: Vec<usize> = (0..self.places.len())
                .filter(|&i| self.is_drive(i) == drives)
                .collect();
            if rows.is_empty() {
                continue;
            }
            if y > PAD {
                y += 20.0;
            }
            y += 28.0;
            for i in rows {
                let h = if self.places[i].space.is_some() {
                    DRIVE_H
                } else {
                    PLACE_H
                };
                y += 4.0;
                if i == at {
                    span = (y, y + h);
                }
                y += h;
            }
        }
        (span.0, span.1, y + PAD)
    }

    fn reveal_place(&mut self) {
        let (a, b, total) = self.place_span(self.place_idx);
        let view = BODY_H + PAD;
        self.py = self
            .py
            .min(a - PAD)
            .max(b + PAD - view)
            .clamp(0.0, (total - view).max(0.0));
    }

    fn at_root(&self) -> bool {
        self.path.parent().is_none() || self.places.iter().any(|p| Path::new(&p.path) == self.path)
    }
}

/* ---------------- Opening and input ---------------- */

pub fn open(app: &mut EncoreApp, ask: Ask) {
    let places = picker::read_places();
    let of = |k: PickerPlaceKind| {
        places
            .iter()
            .find(|p| p.kind == k)
            .map(|p| PathBuf::from(&p.path))
    };
    let last = app
        .backend
        .settings
        .picker_last
        .get(ask.caller)
        .map(PathBuf::from);
    let path = [last, of(ask.start_in)]
        .into_iter()
        .flatten()
        .find(|p| p.exists())
        .or_else(|| of(PickerPlaceKind::Home))
        .unwrap_or_else(|| PathBuf::from("/"));
    app.file_picker = Some(FilePickerState {
        ask,
        places,
        path: path.clone(),
        listing: None,
        asked_at: app.last_t,
        zone: Zone::List,
        place_idx: 0,
        memory: HashMap::new(),
        y: 0.0,
        py: 0.0,
    });
    go(app, path);
}

/// Opens a folder; its entries come from a thread, so a slow drive doesn't stall the screen.
fn go(app: &mut EncoreApp, to: PathBuf) {
    let now = app.last_t;
    let events = app.backend.events.clone();
    let Some(st) = &mut app.file_picker else {
        return;
    };
    st.path = to.clone();
    st.listing = None;
    st.asked_at = now;
    st.y = 0.0;
    if let Some(i) = place_of(&to, &st.places) {
        st.place_idx = i;
    }
    std::thread::spawn(move || {
        let listing = picker::list_dir(&to);
        events.then(move |app| on_listing(app, to, listing));
    });
}

/// A folder's entries came in; those of a folder already left are dropped.
fn on_listing(app: &mut EncoreApp, path: PathBuf, listing: PickerListing) {
    if let Some(st) = app.file_picker.as_mut().filter(|s| s.path == path) {
        st.listing = Some(listing);
        if let Some(i) = st.row() {
            st.reveal(i);
        }
    }
}

/// Whether "Opening the folder…" is due, so the screen draws again.
pub fn waiting(app: &EncoreApp) -> bool {
    app.file_picker
        .as_ref()
        .is_some_and(|s| s.listing.is_none())
}

fn up(app: &mut EncoreApp) {
    let Some(st) = &mut app.file_picker else {
        return;
    };
    let Some(parent) = st.path.parent().map(Path::to_path_buf) else {
        return;
    };
    if let Some(n) = st.path.file_name() {
        st.memory
            .insert(parent.clone(), n.to_string_lossy().into_owned());
    }
    st.zone = Zone::List;
    go(app, parent);
}

fn back(app: &mut EncoreApp) {
    if app.file_picker.as_ref().is_some_and(|s| s.at_root()) {
        app.file_picker = None;
    } else {
        up(app);
    }
}

fn pick(app: &mut EncoreApp, path: PathBuf) {
    let Some(st) = app.file_picker.take() else {
        return;
    };
    // Next time it starts in the folder this pick was in
    let dir = path
        .parent()
        .unwrap_or(&path)
        .to_string_lossy()
        .into_owned();
    app.backend.settings_patch(SettingsPatch {
        picker_last: Some(BTreeMap::from([(st.ask.caller.to_string(), dir)])),
        ..Default::default()
    });
    (st.ask.done)(app, path);
}

fn pick_folder(app: &mut EncoreApp) {
    if let Some(p) = app
        .file_picker
        .as_ref()
        .filter(|s| s.ask.extension.is_none())
        .map(|s| s.path.clone())
    {
        pick(app, p);
    }
}

fn activate(app: &mut EncoreApp, i: usize) {
    let Some(st) = &mut app.file_picker else {
        return;
    };
    let Some(e) = st.entries().get(i).cloned().filter(|e| st.usable(e)) else {
        return;
    };
    st.memory.insert(st.path.clone(), e.name.clone());
    st.zone = Zone::List;
    let to = st.path.join(&e.name);
    if e.kind == PickerEntryKind::Folder {
        go(app, to);
    } else {
        pick(app, to);
    }
}

fn open_place(app: &mut EncoreApp, i: usize) {
    let Some(st) = &mut app.file_picker else {
        return;
    };
    st.zone = Zone::List;
    if let Some(p) = st.places.get(i).map(|p| PathBuf::from(&p.path)) {
        go(app, p);
    }
}

fn confirm(app: &mut EncoreApp) {
    let Some(st) = &app.file_picker else { return };
    match (st.zone, st.row()) {
        (Zone::Places, _) => {
            let i = st.place_idx;
            open_place(app, i);
        }
        (Zone::List, Some(i)) => activate(app, i),
        _ => {}
    }
}

/// The open picker's input; whether one was open to take it.
pub fn handle(app: &mut EncoreApp, action: &SemanticAction) -> bool {
    let Some(st) = &mut app.file_picker else {
        return false;
    };
    match action {
        SemanticAction::Move(d) if st.zone == Zone::Places => match d {
            Direction::Up | Direction::Down => {
                let last = st.places.len().saturating_sub(1);
                st.place_idx = if *d == Direction::Up {
                    st.place_idx.saturating_sub(1)
                } else {
                    (st.place_idx + 1).min(last)
                };
                st.reveal_place();
            }
            Direction::Right => st.zone = Zone::List,
            Direction::Left => {}
        },
        SemanticAction::Move(Direction::Left) => st.zone = Zone::Places,
        SemanticAction::Move(d @ (Direction::Up | Direction::Down)) => {
            let Some(at) = st.row() else { return true };
            let l = st.entries();
            let next = if *d == Direction::Up {
                (0..at).rev().find(|&i| st.usable(&l[i]))
            } else {
                (at + 1..l.len()).find(|&i| st.usable(&l[i]))
            };
            if let Some(i) = next {
                let name = l[i].name.clone();
                st.memory.insert(st.path.clone(), name);
                st.reveal(i);
            }
        }
        SemanticAction::Confirm => confirm(app),
        SemanticAction::Secondary => pick_folder(app),
        SemanticAction::Prev => up(app),
        SemanticAction::Back => back(app),
        _ => {}
    }
    true
}

/* ---------------- Drawing ---------------- */

fn place_row(
    m: StageMetrics,
    input: &InputState,
    st: &FilePickerState,
    i: usize,
    here: bool,
) -> El {
    let p = &st.places[i];
    let name = match p.kind {
        PickerPlaceKind::Home => "folder",
        PickerPlaceKind::Music => "speaker",
        PickerPlaceKind::Downloads => "download",
        PickerPlaceKind::System | PickerPlaceKind::Drive => "drive",
    };
    let mut line = row().w_full().gap(m.px(10.0)).items_baseline().child(
        text(&p.label)
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .font(body(m.px(22.0), 600.0))
            .color(tokens::ivory())
            .nowrap()
            .truncate(),
    );
    if let Some(s) = &p.space {
        line = line.child(
            text(format_free(s.free))
                .font(tnum(body(m.px(15.0), 500.0)))
                .color(tokens::text_2())
                .nowrap(),
        );
    }
    let mut label = col()
        .grow(1.0)
        .flex_basis(0.0)
        .min_w(0.0)
        .gap(m.px(7.0))
        .child(line);
    if let Some(s) = &p.space {
        let used = if s.total == 0 {
            0.0
        } else {
            (s.total.saturating_sub(s.free)) as f32 / s.total as f32
        };
        label = label.child(
            el().w_full()
                .h(m.px(4.0))
                .radius(m.px(2.0))
                .fill(tokens::ink())
                .child(
                    el().w_frac(used.clamp(0.0, 1.0))
                        .h_full()
                        .radius(m.px(2.0))
                        .fill(tokens::ivory()),
                ),
        );
    }
    let mut r = row()
        .key(format!("fp_place_{}", p.id))
        .w_full()
        .h(m.px(if p.space.is_some() { DRIVE_H } else { PLACE_H }))
        .px(m.px(18.0))
        .gap(m.px(14.0))
        .radius(m.px(R_M))
        .fill(if here {
            tokens::raised_2()
        } else {
            tokens::TRANSPARENT
        })
        .center_y()
        .cursor(Cursor::Pointer)
        .on_mouse_enter(move |a: &mut EncoreApp| {
            if let Some(st) = &mut a.file_picker {
                st.zone = Zone::Places;
                st.place_idx = i;
            }
        })
        .on_press(move |a: &mut EncoreApp| open_place(a, i))
        .child(icon(name, m.px(24.0), tokens::ivory()))
        .child(label);
    if st.zone == Zone::Places && st.place_idx == i && input.show_focus_ring() {
        r = r
            .focus_outline(m.px(3.0), m.px(3.0), tokens::ivory())
            .in_place();
    }
    r
}

/// `::-webkit-scrollbar-thumb` at the right edge of a box `w` wide.
fn scrollbar(m: StageMetrics, w: f32, view: f32, content: f32, y: f32) -> El {
    let h = (view * view / content).max(24.0);
    let top = (view - h) * (y / (content - view)).clamp(0.0, 1.0);
    el().size(m.px(BAR), m.px(h))
        .radius(m.px(BAR / 2.0))
        .fill(tokens::raised_2())
        .absolute(m.px(w - BAR), m.px(top))
}

fn state_line(m: StageMetrics, words: &str, error: bool) -> El {
    let c = if error {
        tokens::ivory()
    } else {
        tokens::text_2()
    };
    let mut r = row()
        .my(m.px(16.0))
        .mx(m.px(4.0))
        .gap(m.px(12.0))
        .center_y();
    if error {
        r = r.child(icon("warning", m.px(24.0), c));
    }
    r.child(text(words).font(body(m.px(20.0), 400.0)).color(c).nowrap())
        .absolute(m.px(PAD), m.px(PAD))
}

fn list(m: StageMetrics, input: &InputState, st: &FilePickerState, now: f64) -> El {
    let view = st.view_h();
    let bar = st.content_h() > view;
    let w = LIST_W - if bar { BAR } else { 0.0 };
    let at = st.row();
    let mut l = el()
        .key("fp_list")
        .w(m.px(LIST_W + 2.0 * PAD))
        .h(m.px(view))
        .mx(m.px(-PAD))
        .my(m.px(-PAD))
        .clip_rounded(0.0)
        .on_wheel(move |a: &mut EncoreApp, e: rune::WheelEvent, _tx| {
            if let Some(st) = a
                .file_picker
                .as_mut()
                .filter(|_| e.phase != GesturePhase::Ended)
            {
                st.scroll_to(st.y - e.dy / m.scale);
            }
            true
        });
    for (i, e) in st.entries().iter().enumerate() {
        let top = PAD + i as f32 * (ROW_H + ROW_GAP) - st.y;
        if top > view || top + ROW_H < 0.0 {
            continue;
        }
        let ok = st.usable(e);
        let folder = e.kind == PickerEntryKind::Folder;
        let meta = if folder {
            e.items
                .map(|n| format!("{n} {}", if n == 1 { "item" } else { "items" }))
        } else {
            e.size.map(format_size)
        };
        let fg = if ok {
            tokens::ivory()
        } else {
            tokens::text_4()
        };
        let mut r = row()
            .key(format!("fp_row_{}", e.name))
            .w(m.px(w))
            .h(m.px(ROW_H))
            .px(m.px(20.0))
            .gap(m.px(16.0))
            .radius(m.px(R_M))
            .center_y()
            .child(el().w(m.px(32.0)).child(icon(
                if folder { "folder" } else { "file" },
                m.px(24.0),
                fg,
            )))
            .child(
                text(&e.name)
                    .grow(1.0)
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .font(body(m.px(22.0), 600.0))
                    .color(fg)
                    .nowrap()
                    .truncate(),
            )
            .child(
                text(meta.unwrap_or_default())
                    .font(tnum(body(m.px(18.0), 500.0)))
                    .color(if ok {
                        tokens::text_2()
                    } else {
                        tokens::text_4()
                    })
                    .nowrap(),
            );
        r = if ok {
            let name = e.name.clone();
            r.cursor(Cursor::Pointer)
                .on_mouse_enter(move |a: &mut EncoreApp| {
                    if let Some(st) = &mut a.file_picker {
                        st.zone = Zone::List;
                        st.memory.insert(st.path.clone(), name.clone());
                    }
                })
                .on_press(move |a: &mut EncoreApp| activate(a, i))
        } else {
            r.opacity(0.5)
        };
        if st.zone == Zone::List && at == Some(i) && input.show_focus_ring() {
            r = r
                .focus_outline(m.px(3.0), m.px(3.0), tokens::ivory())
                .in_place();
        }
        l = l.child(r.absolute(m.px(PAD), m.px(top)));
    }
    if bar {
        l = l.child(scrollbar(m, LIST_W + 2.0 * PAD, view, st.content_h(), st.y));
    }
    match &st.listing {
        None if now - st.asked_at >= LOADING_DELAY_S => {
            l.child(state_line(m, "Opening the folder…", false))
        }
        None => l,
        Some(PickerListing::Failed { .. }) => l.child(state_line(m, ERROR_TEXT, true)),
        Some(_) if at.is_none() => {
            let own = match st.ask.extension {
                None => "No folders in here.".to_string(),
                Some(x) => format!("No .{x} files in here."),
            };
            let words = st.ask.empty_text.map(String::from).unwrap_or(own);
            // After the rows that can't be used
            l.child(state_line(m, &words, false).mt(m.px(st.content_h() - 2.0 * PAD - st.y)))
        }
        Some(_) => l,
    }
}

pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    st: &FilePickerState,
    now: f64,
) -> El {
    let here = place_of(&st.path, &st.places);
    let (.., places_h) = st.place_span(0);
    let places_view = BODY_H + PAD;
    let places_bar = places_h > places_view;
    let mut places = col()
        .w(m.px(if places_bar { 320.0 - BAR } else { 320.0 }))
        .gap(m.px(20.0));
    for (label, drives) in [("PLACES", false), ("DRIVES", true)] {
        let idx: Vec<usize> = (0..st.places.len())
            .filter(|&i| st.is_drive(i) == drives)
            .collect();
        if idx.is_empty() {
            continue;
        }
        let mut sec = col().w_full().gap(m.px(4.0)).child(
            text(label)
                .mb(m.px(4.0))
                .ml(m.px(18.0))
                .font(ls(body(m.px(16.0), 600.0), 0.06))
                .color(tokens::text_3())
                .nowrap(),
        );
        for i in idx {
            sec = sec.child(place_row(m, input, st, i, here == Some(i)));
        }
        places = places.child(sec);
    }

    let mut places_box = el()
        .w(m.px(320.0 + 2.0 * PAD))
        .h(m.px(places_view))
        .mt(m.px(-PAD))
        .mx(m.px(-PAD))
        .clip_rounded(0.0)
        .child(places.absolute(m.px(PAD), m.px(PAD - st.py)));
    if places_bar {
        places_box = places_box.child(scrollbar(
            m,
            320.0 + 2.0 * PAD,
            places_view,
            places_h,
            st.py,
        ));
    }

    // Each crumb after the first adds the gap, the separator and its margins
    let font = lh(body(m.px(20.0), 600.0), 1.3);
    let width = |items: &[String]| {
        items
            .iter()
            .enumerate()
            .map(|(i, c)| c.chars().count() as f32 * 11.2 + if i > 0 { 32.0 } else { 0.0 })
            .sum::<f32>()
    };
    let trail = collapse(crumbs(&st.path, here.map(|i| &st.places[i])), |items| {
        width(items) <= LIST_W
    });
    let mut line = row()
        .w_full()
        .h(m.px(CRUMB_H))
        .gap(m.px(6.0))
        .clip_rounded(0.0);
    for (i, c) in trail.iter().enumerate() {
        let last = i + 1 == trail.len();
        if i > 0 {
            line = line.child(
                row().child(
                    text("›")
                        .ml(m.px(0.0))
                        .mr(m.px(8.0))
                        .pl(m.px(2.0))
                        .font(font)
                        .color(tokens::text_3())
                        .nowrap(),
                ),
            );
        }
        let t = text(c)
            .font(font)
            .color(if last {
                tokens::ivory()
            } else {
                tokens::text_2()
            })
            .nowrap();
        line = line.child(if last { t.min_w(0.0).truncate() } else { t });
    }

    let confirm_label = match (st.zone, st.row().map(|i| &st.entries()[i])) {
        (Zone::Places, _) => Some("Open"),
        (_, None) => None,
        (_, Some(e)) if e.kind == PickerEntryKind::Folder => Some("Open"),
        _ => Some(st.ask.choose_label),
    };
    let mut hints = row().h(m.px(30.0)).gap(m.px(28.0)).center_y();
    if let Some(l) = confirm_label {
        hints = hints.child(
            hint_el(m, input, &["confirm"], l, false)
                .cursor(Cursor::Pointer)
                .on_press(confirm),
        );
    }
    if st.ask.extension.is_none() {
        hints = hints.child(
            hint_el(m, input, &["secondary"], "Use this folder", false)
                .cursor(Cursor::Pointer)
                .on_press(pick_folder),
        );
    }
    hints = hints
        .child(
            hint_el(m, input, &["prev"], "Up a folder", false)
                .cursor(Cursor::Pointer)
                .on_press(up),
        )
        .child(
            hint_el(m, input, &["back"], "Back", false)
                .cursor(Cursor::Pointer)
                .on_press(back),
        );

    let sheet = col()
        .size(m.px(1320.0), m.px(860.0))
        .pt(m.px(44.0))
        .px(m.px(52.0))
        .pb(m.px(28.0))
        .gap(m.px(28.0))
        .radius(m.px(R_XL))
        .fill(tokens::raised())
        .outline(m.px(1.0), 0.0, tokens::rule())
        .shadow(m.px(24.0), m.px(80.0), hexa(tokens::INK_HEX, 0.70))
        .child(
            col()
                .gap(m.px(8.0))
                .child(
                    text(st.ask.title)
                        .font(display_tracked(m.px(44.0), 800.0, -0.03))
                        .color(tokens::ivory())
                        .nowrap(),
                )
                .child(
                    text(st.ask.lead)
                        .font(body(m.px(20.0), 400.0))
                        .color(tokens::text_2())
                        .nowrap(),
                ),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(m.px(32.0))
                .child(places_box)
                .child(
                    col()
                        .w(m.px(LIST_W))
                        .gap(m.px(16.0))
                        .child(line)
                        .child(list(m, input, st, now)),
                ),
        )
        .child(hints);
    overlay(m, assets, false, sheet, |_| {})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(path: &str, label: &str) -> PickerPlace {
        PickerPlace {
            id: path.into(),
            label: label.into(),
            path: path.into(),
            kind: PickerPlaceKind::Home,
            space: None,
        }
    }

    #[test]
    fn crumbs_start_at_the_deepest_place() {
        let places = [
            place("/", "Disk"),
            place("/u/a", "Home"),
            place("/u/a/Music", "Music"),
        ];
        assert_eq!(place_of(Path::new("/u/a/Music/x"), &places), Some(2));
        assert_eq!(place_of(Path::new("/u/ab"), &places), Some(0));
        assert_eq!(
            crumbs(Path::new("/u/a/b/c"), Some(&places[1])),
            ["Home", "b", "c"]
        );
        assert_eq!(crumbs(Path::new("/u/a"), None), ["u", "a"]);
    }

    #[test]
    fn long_trails_lose_their_middle() {
        let t: Vec<String> = ["Home", "a", "b", "c"].map(String::from).into();
        assert_eq!(collapse(t.clone(), |i| i.len() <= 4), t);
        assert_eq!(collapse(t.clone(), |i| i.len() <= 3), ["Home", "…", "c"]);
        assert_eq!(collapse(t, |_| false), ["Home", "…", "c"]);
    }

    #[test]
    fn sizes_read_like_the_disk_labels() {
        assert_eq!(format_size(10), "1 KB");
        assert_eq!(format_size(1_400_000), "1.4 MB");
        assert_eq!(format_size(3_000_000_000), "3 GB");
        assert_eq!(format_free(96_200_000_000), "96 GB free");
    }
}
