//! Picking who sings: the name picker Get Ready and Results share, Which mic?, a player's emoji and who is at a new
//! session. While one is open it has the input.

use crate::app::EncoreApp;
use crate::design::assets::AssetBank;
use crate::design::dialog::{self, letter_grid, move_letters, type_letter};
use crate::design::emojis;
use crate::design::kit::{emoji, glyph_el, hint_el, icon, mic_glyph, section_overline, GlyphKind};
use crate::design::kit::{FocusRing, MouseEnter};
use crate::design::motion::{self, Tabs};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, display_tracked, hexa, mic_color, mic_color_name, with_alpha, R_CARD, R_L, R_M,
    R_PILL,
};
use crate::input::{Direction, InputDevice, InputState, SemanticAction};
use encore_store::SessionRecord;
use rune::{canvas, col, el, row, text, Color, Cursor, El, GesturePhase, LineCap, Shape, TextEdit};
use std::collections::HashMap;
use std::rc::Rc;

pub const FIELD: &str = "picker_field";
const NAME_MAX: usize = 24;
const QUERY_MAX: usize = 40;
const NAME_COLS: usize = 4;
const MIC_COLS: usize = 3;
const EMOJI_COLS: usize = 8;
const NAME_H: f32 = 56.0;
const EMOJI_H: f32 = 64.0;
const GAP: f32 = 10.0;
/// Five rows of names, and of emojis with the grid's 6 px padding.
const NAMES_VIEW: f32 = 5.0 * NAME_H + 4.0 * GAP;
const EMOJIS_VIEW: f32 = 5.0 * EMOJI_H + 4.0 * GAP + 12.0;
const PEOPLE_H: f32 = 88.0;
/// Five earlier sessions.
const PEOPLE_VIEW: f32 = 5.0 * PEOPLE_H + 4.0 * GAP;
const FADE: f32 = 36.0;

pub enum NameEvent {
    /// A name, or none for Guest.
    Pick(Option<String>),
    Delete(String),
    ChangeMic,
    Emoji,
}

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Type,
    Guest,
    Emoji,
    Mic,
}

pub struct Names {
    pub color: String,
    pub names: Vec<String>,
    pub current: Option<String>,
    /// Names other mics have, with that mic's colour.
    pub taken: HashMap<String, String>,
    pub emoji: Option<String>,
    pub can_emoji: bool,
    pub can_mic: bool,
    pub on: Rc<dyn Fn(&mut EncoreApp, NameEvent)>,
    typing: bool,
    edit: TextEdit,
    at: usize,
    key: usize,
    y: f32,
}

pub struct MicChoice {
    pub number: u32,
    pub color: String,
    /// Who sings on it (none inside for a guest); picking it swaps. None when the mic is free.
    pub holder: Option<Option<String>>,
}

pub struct Mics {
    pub title: String,
    pub mics: Vec<MicChoice>,
    pub current: Option<u32>,
    pub on: Rc<dyn Fn(&mut EncoreApp, u32)>,
    at: usize,
    heard: Vec<u32>,
}

pub struct Emojis {
    pub name: String,
    pub color: String,
    pub current: Option<String>,
    pub taken: HashMap<String, String>,
    pub on: Rc<dyn Fn(&mut EncoreApp, Option<String>)>,
    edit: TextEdit,
    typing: bool,
    category: usize,
    /// The focused tile; none while a search is typed. It holds for the query it was set at.
    at: Option<usize>,
    at_query: String,
    key: usize,
    y: f32,
}

/// Who's here?, as a session starts: nobody yet, or the people of an earlier one.
pub struct People {
    pub sessions: Vec<SessionRecord>,
    /// The session whose people come along, or none to start empty.
    pub on: Rc<dyn Fn(&mut EncoreApp, Option<String>)>,
    /// 0: Start empty, then the sessions.
    at: usize,
    y: f32,
}

pub enum Picker {
    Names(Names),
    Mics(Mics),
    Emojis(Emojis),
    People(People),
}

impl Picker {
    /// Everything a move can change here.
    pub fn mark(&self) -> String {
        match self {
            Picker::Names(p) => format!("{} {} {} {}", p.typing, p.at, p.key, p.y),
            Picker::Mics(p) => format!("{}", p.at),
            Picker::Emojis(p) => format!("{} {:?} {} {}", p.typing, p.at, p.key, p.y),
            Picker::People(p) => format!("{}", p.at),
        }
    }
}

/* ---------------- Moving ---------------- */

/// A step through a row of actions above a grid.
pub fn move_names(
    at: usize,
    dir: Direction,
    count: usize,
    actions: usize,
    columns: usize,
) -> usize {
    if at < actions {
        return match dir {
            Direction::Left => at.saturating_sub(1),
            Direction::Right => (at + 1).min(actions - 1),
            Direction::Down if count > 0 => {
                actions + (at * columns).div_ceil(actions).min(count - 1)
            }
            _ => at,
        };
    }
    let k = at - actions;
    let col = k % columns;
    match dir {
        Direction::Left if col > 0 => at - 1,
        Direction::Right if col + 1 < columns && k + 1 < count => at + 1,
        Direction::Up if k < columns => col * actions / columns,
        Direction::Up => at - columns,
        Direction::Down if k + columns < count => at + columns,
        Direction::Down if k / columns < count.saturating_sub(1) / columns => actions + count - 1,
        _ => at,
    }
}

/// The scroll that keeps `top..top+h` in view with `margin` round it (`scrollIntoView` nearest).
fn nearest(y: f32, top: f32, h: f32, margin: f32, view: f32, content: f32) -> f32 {
    let (a, b) = (top - margin, top + h + margin);
    let y = if a < y {
        a
    } else if b > y + view {
        b - view
    } else {
        y
    };
    y.clamp(0.0, (content - view).max(0.0))
}

fn names_content(n: usize) -> f32 {
    let rows = n.div_ceil(NAME_COLS) as f32;
    (rows * (NAME_H + GAP) - GAP).max(0.0)
}

fn emojis_content(n: usize) -> f32 {
    let rows = n.div_ceil(EMOJI_COLS) as f32;
    (rows * (EMOJI_H + GAP) - GAP).max(0.0) + 12.0
}

impl Names {
    fn actions(&self) -> Vec<Act> {
        let mut v = vec![Act::Type, Act::Guest];
        if self.can_emoji {
            v.push(Act::Emoji);
        }
        if self.can_mic {
            v.push(Act::Mic);
        }
        v
    }

    fn reveal(&mut self) {
        let a = self.actions().len();
        let content = names_content(self.names.len());
        self.y = if self.at < a {
            0.0
        } else {
            let row = ((self.at - a) / NAME_COLS) as f32;
            nearest(
                self.y,
                row * (NAME_H + GAP),
                NAME_H,
                0.0,
                NAMES_VIEW.min(content),
                content,
            )
        };
    }

    fn focus(&mut self, at: usize) {
        self.at = at;
        self.reveal();
    }
}

impl Emojis {
    fn searching(&self) -> bool {
        self.typing || !self.edit.text.is_empty()
    }

    /// The tiles shown; an empty one is No emoji.
    fn shown(&self) -> Vec<String> {
        if self.searching() {
            return emojis::search(&self.edit.text);
        }
        let mut v = vec![String::new()];
        v.extend(
            emojis::CATEGORIES[self.category]
                .1
                .iter()
                .map(|(e, _)| e.to_string()),
        );
        v
    }

    fn focused(&self) -> Option<usize> {
        self.at.filter(|_| self.at_query == self.edit.text)
    }

    fn focus(&mut self, at: Option<usize>) {
        self.at = at;
        self.at_query = self.edit.text.clone();
        let content = emojis_content(self.shown().len());
        self.y = match at {
            Some(k) => nearest(
                self.y,
                6.0 + (k / EMOJI_COLS) as f32 * (EMOJI_H + GAP),
                EMOJI_H,
                8.0,
                EMOJIS_VIEW,
                content,
            ),
            None => 0.0,
        };
    }

    /// Where a category opens: on their emoji when it's in there, else the first; on No emoji when they have none.
    fn start_in(&self, category: usize) -> usize {
        match &self.current {
            None => 0,
            Some(c) => emojis::CATEGORIES[category]
                .1
                .iter()
                .position(|(e, _)| e == c)
                .map_or(1, |i| i + 1),
        }
    }

    fn open_category(&mut self, i: usize) {
        self.typing = false;
        self.edit = TextEdit::new("");
        self.category = i;
        self.y = 0.0;
        self.focus(Some(self.start_in(i)));
    }

    /// Back to the grid on the first emoji found; an empty search goes back to the category.
    fn searched(&mut self) {
        if self.edit.text.is_empty() {
            return self.open_category(self.category);
        }
        self.typing = false;
        self.focus(Some(0));
    }
}

fn people_content(n: usize) -> f32 {
    (n as f32 * (PEOPLE_H + GAP) - GAP).max(0.0)
}

impl People {
    fn focus(&mut self, at: usize) {
        self.at = at.min(self.sessions.len());
        let content = people_content(self.sessions.len());
        self.y = match self.at.checked_sub(1) {
            None => 0.0,
            Some(k) => nearest(
                self.y,
                k as f32 * (PEOPLE_H + GAP),
                PEOPLE_H,
                0.0,
                PEOPLE_VIEW.min(content),
                content,
            ),
        };
    }
}

/* ---------------- Opening and input ---------------- */

#[allow(clippy::too_many_arguments)]
pub fn open_names(
    app: &mut EncoreApp,
    color: String,
    names: Vec<String>,
    current: Option<String>,
    taken: HashMap<String, String>,
    emoji: Option<String>,
    more: (bool, bool),
    on: impl Fn(&mut EncoreApp, NameEvent) + 'static,
) {
    let mut n = Names {
        color,
        names,
        current,
        taken,
        emoji,
        can_emoji: more.0,
        can_mic: more.1,
        on: Rc::new(on),
        typing: false,
        edit: TextEdit::new(""),
        at: 0,
        key: 0,
        y: 0.0,
    };
    let a = n.actions().len();
    let i = n
        .current
        .as_ref()
        .and_then(|c| n.names.iter().position(|x| x == c));
    n.focus(match i {
        Some(i) => a + i,
        None if n.names.is_empty() => 0,
        None => a,
    });
    app.picker = Some(Picker::Names(n));
}

pub fn open_mics(
    app: &mut EncoreApp,
    title: String,
    mics: Vec<MicChoice>,
    current: Option<u32>,
    on: impl Fn(&mut EncoreApp, u32) + 'static,
) {
    let at = mics
        .iter()
        .position(|m| Some(m.number) != current)
        .unwrap_or(0);
    app.picker = Some(Picker::Mics(Mics {
        title,
        mics,
        current,
        on: Rc::new(on),
        at,
        heard: app.voiced.clone(),
    }));
}

pub fn open_emojis(
    app: &mut EncoreApp,
    name: String,
    color: String,
    current: Option<String>,
    taken: HashMap<String, String>,
    on: impl Fn(&mut EncoreApp, Option<String>) + 'static,
) {
    let category = current
        .as_deref()
        .and_then(emojis::category_of)
        .unwrap_or(0);
    let mut e = Emojis {
        name,
        color,
        current,
        taken,
        on: Rc::new(on),
        edit: TextEdit::new(""),
        typing: false,
        category,
        at: None,
        at_query: String::new(),
        key: 0,
        y: 0.0,
    };
    e.open_category(category);
    app.picker = Some(Picker::Emojis(e));
}

pub fn open_people(
    app: &mut EncoreApp,
    sessions: Vec<SessionRecord>,
    on: impl Fn(&mut EncoreApp, Option<String>) + 'static,
) {
    app.picker = Some(Picker::People(People {
        sessions,
        on: Rc::new(on),
        at: 0,
        y: 0.0,
    }));
}

/// Whether a picker's text field takes the typing.
pub fn field_wanted(app: &EncoreApp) -> bool {
    app.input.glyph_is_key()
        && match &app.picker {
            Some(Picker::Names(n)) => n.typing,
            Some(Picker::Emojis(e)) => e.typing,
            _ => false,
        }
}

/// The mics hearing a voice changed: one that starts takes Which mic?'s cursor.
pub fn on_voices(app: &mut EncoreApp, voiced: &[u32]) {
    if let Some(Picker::Mics(p)) = &mut app.picker {
        let started = voiced
            .iter()
            .find(|n| !p.heard.contains(n) && Some(**n) != p.current);
        if let Some(i) = started.and_then(|n| p.mics.iter().position(|m| m.number == *n)) {
            p.at = i;
        }
        p.heard = voiced.to_vec();
    }
}

fn name_event(app: &mut EncoreApp, ev: NameEvent) {
    let Some(Picker::Names(n)) = &mut app.picker else {
        return;
    };
    let on = n.on.clone();
    if let NameEvent::Delete(name) = &ev {
        // The list gets shorter by one; focus stays on the same place
        n.names.retain(|x| x != name);
        let a = n.actions().len();
        let at = if n.names.is_empty() {
            0
        } else {
            n.at.min(a + n.names.len() - 1)
        };
        n.focus(at);
    } else {
        app.picker = None;
    }
    on(app, ev);
}

fn choose_name(app: &mut EncoreApp, i: usize) {
    let Some(Picker::Names(n)) = &mut app.picker else {
        return;
    };
    let acts = n.actions();
    let ev = match acts.get(i) {
        Some(Act::Type) => {
            n.typing = true;
            app.focus_field = Some(FIELD);
            return;
        }
        Some(Act::Guest) => NameEvent::Pick(None),
        Some(Act::Emoji) => NameEvent::Emoji,
        Some(Act::Mic) => NameEvent::ChangeMic,
        None => match n.names.get(i - acts.len()) {
            Some(x) => NameEvent::Pick(Some(x.clone())),
            None => return,
        },
    };
    name_event(app, ev);
}

fn choose_mic(app: &mut EncoreApp, i: usize) {
    let Some(Picker::Mics(p)) = &app.picker else {
        return;
    };
    let Some(n) = p
        .mics
        .get(i)
        .map(|m| m.number)
        .filter(|n| Some(*n) != p.current)
    else {
        return;
    };
    let on = p.on.clone();
    app.picker = None;
    on(app, n);
}

fn choose_people(app: &mut EncoreApp, i: usize) {
    let Some(Picker::People(p)) = &app.picker else {
        return;
    };
    let from = i.checked_sub(1).and_then(|k| p.sessions.get(k));
    let (on, from) = (p.on.clone(), from.map(|s| s.id.clone()));
    app.picker = None;
    on(app, from);
}

fn choose_emoji(app: &mut EncoreApp, i: usize) {
    let Some(Picker::Emojis(p)) = &app.picker else {
        return;
    };
    let Some(e) = p
        .shown()
        .get(i)
        .cloned()
        .filter(|e| !p.taken.contains_key(e))
    else {
        return;
    };
    let on = p.on.clone();
    app.picker = None;
    on(app, (!e.is_empty()).then_some(e));
}

fn search_emojis(app: &mut EncoreApp) {
    if let Some(Picker::Emojis(p)) = &mut app.picker {
        p.typing = true;
        p.focus(None);
        app.focus_field = Some(FIELD);
    }
}

/// Enter in the field, Done on the letters.
fn typed(app: &mut EncoreApp) {
    match &mut app.picker {
        Some(Picker::Names(n)) if n.typing => {
            let name = n.edit.text.split_whitespace().collect::<Vec<_>>().join(" ");
            // Someone on the list stays spelled as they are there
            let lower = name.to_lowercase();
            let known = n.names.iter().find(|x| x.to_lowercase() == lower);
            let name = known.cloned().unwrap_or(name);
            if !name.is_empty() {
                name_event(app, NameEvent::Pick(Some(name)));
            }
        }
        Some(Picker::Emojis(p)) if p.typing => p.searched(),
        _ => {}
    }
}

fn press_key(app: &mut EncoreApp, k: usize) {
    let more = match &mut app.picker {
        Some(Picker::Names(n)) => type_letter(&mut n.edit, k, NAME_MAX),
        Some(Picker::Emojis(p)) => {
            let more = type_letter(&mut p.edit, k, QUERY_MAX);
            if more {
                p.edit = TextEdit::new(p.edit.text.to_lowercase());
            }
            more
        }
        _ => return,
    };
    if !more {
        typed(app);
    }
}

fn back(app: &mut EncoreApp) {
    match &mut app.picker {
        Some(Picker::Names(n)) if n.typing => n.typing = false,
        Some(Picker::Emojis(p)) if p.typing => p.searched(),
        _ => app.picker = None,
    }
}

/// The open picker's input; whether one was open to take it.
pub fn handle(app: &mut EncoreApp, action: &SemanticAction) -> bool {
    let pad = app.input.glyph_device == InputDevice::Pad;
    let typing = match &app.picker {
        None => return false,
        Some(Picker::Names(n)) => n.typing,
        Some(Picker::Emojis(p)) => p.typing,
        Some(Picker::Mics(_) | Picker::People(_)) => false,
    };
    if *action == SemanticAction::Back {
        back(app);
        return true;
    }
    if typing {
        let key = match &app.picker {
            Some(Picker::Names(n)) => n.key,
            Some(Picker::Emojis(p)) => p.key,
            _ => 0,
        };
        match action {
            SemanticAction::Confirm if pad => press_key(app, key),
            SemanticAction::Confirm => typed(app),
            SemanticAction::Menu if pad => typed(app),
            SemanticAction::Search if pad => press_key(app, dialog::LETTERS),
            SemanticAction::Secondary if pad => press_key(app, dialog::LETTERS + 1),
            SemanticAction::Move(d) if pad => match &mut app.picker {
                Some(Picker::Names(n)) => n.key = move_letters(key, *d),
                Some(Picker::Emojis(p)) => p.key = move_letters(key, *d),
                _ => {}
            },
            _ => {}
        }
        return true;
    }
    match &mut app.picker {
        Some(Picker::Names(n)) => match action {
            SemanticAction::Move(d) => {
                let at = move_names(n.at, *d, n.names.len(), n.actions().len(), NAME_COLS);
                n.focus(at);
            }
            SemanticAction::Confirm => {
                let at = n.at;
                choose_name(app, at);
            }
            SemanticAction::Search => {
                let name =
                    n.at.checked_sub(n.actions().len())
                        .and_then(|k| n.names.get(k))
                        .cloned();
                if let Some(name) = name {
                    name_event(app, NameEvent::Delete(name));
                }
            }
            _ => {}
        },
        Some(Picker::Mics(p)) => match action {
            SemanticAction::Move(d) => {
                let step = match d {
                    Direction::Left => -1,
                    Direction::Right => 1,
                    Direction::Up => -(MIC_COLS as i32),
                    Direction::Down => MIC_COLS as i32,
                };
                p.at =
                    (p.at as i32 + step).clamp(0, p.mics.len().saturating_sub(1) as i32) as usize;
            }
            SemanticAction::Confirm => {
                let at = p.at;
                choose_mic(app, at);
            }
            _ => {}
        },
        Some(Picker::People(p)) => match action {
            SemanticAction::Move(Direction::Up) => p.focus(p.at.saturating_sub(1)),
            SemanticAction::Move(Direction::Down) => p.focus(p.at + 1),
            SemanticAction::Confirm => {
                let at = p.at;
                choose_people(app, at);
            }
            _ => {}
        },
        Some(Picker::Emojis(p)) => match action {
            SemanticAction::Move(d) => {
                let n = p.shown().len();
                let next = match p.focused() {
                    _ if n == 0 => return true,
                    None => 0,
                    Some(k) if *d == Direction::Up && k < EMOJI_COLS => k,
                    Some(k) => move_names(k, *d, n, 0, EMOJI_COLS),
                };
                p.focus(Some(next));
            }
            SemanticAction::Confirm => {
                if let Some(k) = p.focused() {
                    choose_emoji(app, k);
                }
            }
            SemanticAction::Search => search_emojis(app),
            SemanticAction::Prev if p.searching() => {}
            SemanticAction::Prev if p.category > 0 => p.open_category(p.category - 1),
            SemanticAction::Prev => search_emojis(app),
            SemanticAction::Next => {
                let next = if p.searching() {
                    0
                } else {
                    (p.category + 1).min(emojis::CATEGORIES.len() - 1)
                };
                p.open_category(next);
            }
            _ => {}
        },
        None => {}
    }
    true
}

/* ---------------- Drawing ---------------- */

/// An emoji at a font size, as `Emoji` draws it: the bundled art at 1.2em, else the system's.
fn emoji_at(m: StageMetrics, assets: &AssetBank, e: &str, size: f32) -> El {
    match assets.emoji_pixels(e) {
        Some(px) => emoji(&px, m.px(size * 1.2)),
        None => text(e).font(body(m.px(size), 400.0)).nowrap(),
    }
}

/// `MicTag` variant dot.
fn dot(m: StageMetrics, assets: &AssetBank, color: Color, e: Option<&str>, size: f32) -> El {
    el().size(m.px(size), m.px(size))
        .radius(R_PILL)
        .fill(color)
        .center()
        .child(match e {
            Some(e) => emoji_at(m, assets, e, (size * 0.56).round()),
            None => mic_glyph(m, size, tokens::ink()),
        })
}

/// `theMic`: "the light red mic".
fn the_mic(color: &str) -> String {
    format!("the {} mic", mic_color_name(color).to_lowercase())
}

fn panel(m: StageMetrics, w: f32, gap: f32) -> El {
    col().w(m.px(w)).padding(m.px(40.0)).gap(m.px(gap))
}

fn heading(m: StageMetrics, lead: Option<El>, title: &str) -> El {
    let mut h = row().w_full().gap(m.px(16.0)).center_y();
    if let Some(l) = lead {
        h = h.child(l);
    }
    h.child(
        text(title)
            .min_w(0.0)
            .font(display_tracked(m.px(40.0), 800.0, -0.03))
            .color(tokens::ivory())
            .nowrap()
            .truncate(),
    )
}

fn hints(m: StageMetrics, input: &InputState, list: &[(&[&str], &str)]) -> El {
    let mut r = row().gap(m.px(28.0));
    for (a, l) in list {
        r = r.child(hint_el(m, input, a, l, false));
    }
    r
}

fn typing_hints(m: StageMetrics, input: &InputState, back: &str) -> El {
    if input.glyph_is_key() {
        hints(m, input, &[(&[], "Enter Done"), (&["back"], back)])
    } else {
        hints(
            m,
            input,
            &[
                (&["confirm"], "Type"),
                (&["menu"], "Done"),
                (&["back"], back),
            ],
        )
    }
}

/// The text as typed, with the field itself on a keyboard.
fn field(
    m: StageMetrics,
    input: &InputState,
    edit: &TextEdit,
    placeholder: &str,
    max: usize,
    lead: Option<El>,
) -> El {
    let font = display_tracked(m.px(40.0), 800.0, -0.02);
    let mut f = row()
        .w_full()
        .h(m.px(84.0))
        .px(m.px(28.0))
        .gap(m.px(if lead.is_some() { 16.0 } else { 0.0 }))
        .radius(m.px(R_L))
        .fill(tokens::raised())
        .center_y();
    if let Some(l) = lead {
        f = f.child(l);
    }
    if input.glyph_is_key() {
        return f.child(
            rune::text_input(edit, font)
                .key(FIELD)
                .single_line()
                .max_len(max)
                .grow(1.0)
                .min_w(0.0)
                .color(tokens::ivory())
                .caret_color(tokens::ivory())
                .placeholder(placeholder, tokens::text_off())
                .on_edit(|s: &mut EncoreApp| match &mut s.picker {
                    Some(Picker::Names(n)) => &mut n.edit,
                    Some(Picker::Emojis(p)) => &mut p.edit,
                    _ => &mut s.spare_edit,
                })
                .on_submit(|s: &mut EncoreApp, _tx| typed(s)),
        );
    }
    let mut t = row()
        .center_y()
        .child(text(&edit.text).font(font).color(tokens::ivory()).nowrap())
        .child(
            el().mx(m.px(3.0))
                .size(m.px(3.0), m.px(36.0))
                .fill(tokens::ivory()),
        );
    if edit.text.is_empty() {
        t = t.child(
            text(placeholder)
                .font(font)
                .color(tokens::text_off())
                .nowrap(),
        );
    }
    f.child(t)
}

/// A scrolling grid's box: only its rows in view are drawn, its edges fade where more is hidden.
fn scroller(m: StageMetrics, key: &str, w: f32, view: f32, content: f32, y: f32) -> El {
    let up = if y > 1.0 { FADE } else { 0.0 };
    let down = if y + view < content - 1.0 { FADE } else { 0.0 };
    el().key(key)
        .w(m.px(w))
        .h(m.px(view))
        .clip_fade_linear(0.0, m.px(up), 0.0, m.px(down))
        .on_wheel(move |a: &mut EncoreApp, e: rune::WheelEvent, _tx| {
            if e.phase != GesturePhase::Ended {
                let max = (content - view).max(0.0);
                match &mut a.picker {
                    Some(Picker::Names(n)) => n.y = (n.y - e.dy / m.scale).clamp(0.0, max),
                    Some(Picker::Emojis(p)) => p.y = (p.y - e.dy / m.scale).clamp(0.0, max),
                    Some(Picker::People(p)) => p.y = (p.y - e.dy / m.scale).clamp(0.0, max),
                    _ => {}
                }
            }
            true
        })
}

fn hover_name(a: &mut EncoreApp, i: usize) {
    if let Some(Picker::Names(n)) = &mut a.picker {
        n.at = i;
    }
}

fn names(m: StageMetrics, assets: &AssetBank, input: &InputState, n: &Names) -> El {
    let mcol = mic_color(&n.color);
    let title = if n.typing {
        "Type a name".to_string()
    } else {
        format!("Who sings on {}?", the_mic(&n.color))
    };
    let p = panel(m, 860.0, 24.0).child(heading(
        m,
        Some(dot(m, assets, mcol, n.emoji.as_deref(), 48.0)),
        &title,
    ));
    if n.typing {
        let mut p = p.child(field(m, input, &n.edit, "Name", NAME_MAX, None));
        if !input.glyph_is_key() {
            p = p.child(letter_grid(m, input, n.key, press_key));
        }
        return p.child(typing_hints(m, input, "Back to the list"));
    }
    let acts = n.actions();
    let label = |s: &str, fg: Color| {
        text(s)
            .font(display_tracked(m.px(20.0), 700.0, 0.0))
            .color(fg)
            .nowrap()
    };
    let mut line = row().w_full().gap(m.px(GAP));
    for (i, a) in acts.iter().enumerate() {
        let on = i == n.at;
        let fg = if on {
            tokens::ink()
        } else if *a == Act::Guest {
            tokens::text_2()
        } else {
            tokens::ivory()
        };
        let mut b = row()
            .key(format!("names_act_{i}"))
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .h(m.px(NAME_H))
            .gap(m.px(GAP))
            .radius(m.px(R_L))
            .center()
            .fill(if on {
                tokens::ivory()
            } else if *a == Act::Type {
                tokens::TRANSPARENT
            } else {
                tokens::raised()
            })
            .cursor(Cursor::Pointer)
            .on_mouse_enter(move |s: &mut EncoreApp| hover_name(s, i))
            .on_press(move |s: &mut EncoreApp| choose_name(s, i));
        if *a == Act::Type && !on {
            b = b
                .border(m.px(2.0), tokens::text_3())
                .border_dash(m.px(6.0), m.px(4.0));
        }
        b = match a {
            Act::Type => b
                .child(
                    canvas(Shape::new().view_box(18.0, 18.0).stroke_svg(
                        "M9 2v14M2 9h14",
                        m.px(2.6),
                        LineCap::Round,
                        fg,
                    ))
                    .size(m.px(18.0), m.px(18.0)),
                )
                .child(label("New name", fg)),
            Act::Guest => b.child(label("Guest", fg)),
            Act::Emoji => b
                .child(emoji_at(
                    m,
                    assets,
                    n.emoji.as_deref().unwrap_or("🙂"),
                    24.0,
                ))
                .child(label("Emoji", fg)),
            Act::Mic => b
                .child(icon("mic", m.px(20.0), fg))
                .child(label("Change mic", fg)),
        };
        line = line.child(b);
    }
    let mut p = p.child(line);
    let can_delete = n.at >= acts.len();
    if !n.names.is_empty() {
        let content = names_content(n.names.len());
        let view = content.min(NAMES_VIEW);
        let w = (780.0 - GAP * (NAME_COLS - 1) as f32) / NAME_COLS as f32;
        let mut grid = scroller(m, "names_list", 780.0, view, content, n.y);
        for (k, name) in n.names.iter().enumerate() {
            let top = (k / NAME_COLS) as f32 * (NAME_H + GAP) - n.y;
            if top > view || top + NAME_H < 0.0 {
                continue;
            }
            let i = acts.len() + k;
            let on = i == n.at;
            let fg = if on { tokens::ink() } else { tokens::ivory() };
            let mut c = row()
                .key(format!("name_{name}"))
                .size(m.px(w), m.px(NAME_H))
                .pl(m.px(18.0))
                .pr(m.px(48.0))
                .gap(m.px(GAP))
                .radius(m.px(R_L))
                .fill(if on {
                    tokens::ivory()
                } else {
                    tokens::raised()
                })
                .center_y()
                .cursor(Cursor::Pointer)
                .on_mouse_enter(move |s: &mut EncoreApp| hover_name(s, i))
                .on_press(move |s: &mut EncoreApp| choose_name(s, i))
                .child(
                    label(name, fg)
                        .grow(1.0)
                        .flex_basis(0.0)
                        .min_w(0.0)
                        .truncate(),
                );
            if n.current.as_ref() == Some(name) {
                c = c.border(m.px(2.0), mcol);
            }
            if let Some(color) = n.taken.get(name) {
                c = c.child(dot(m, assets, mic_color(color), None, 26.0));
            }
            if on {
                let gone = name.clone();
                let x = Shape::new().view_box(14.0, 14.0).stroke_svg(
                    "M2 2l10 10M12 2 2 12",
                    m.px(2.4 * 12.0 / 14.0),
                    LineCap::Round,
                    tokens::ink(),
                );
                c = c.child(
                    el().size(m.px(36.0), m.px(36.0))
                        .radius(R_PILL)
                        .hover_fill(hexa("#FF6B4A", 0.18))
                        .center()
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut EncoreApp| {
                            name_event(s, NameEvent::Delete(gone.clone()))
                        })
                        .child(canvas(x).size(m.px(12.0), m.px(12.0)))
                        .absolute(m.px(w - 44.0), m.px(10.0)),
                );
            }
            grid = grid.child(c.absolute(m.px((k % NAME_COLS) as f32 * (w + GAP)), m.px(top)));
        }
        p = p.child(grid);
    }
    let mut h: Vec<(&[&str], &str)> = vec![(&["move"], "Move"), (&["confirm"], "Choose")];
    if can_delete {
        h.push((&["search"], "Take off the list"));
    }
    h.push((&["back"], "Cancel"));
    p.child(hints(m, input, &h))
}

fn mics(m: StageMetrics, assets: &AssetBank, input: &InputState, p: &Mics) -> El {
    let mut grid = col().w_full().gap(m.px(GAP));
    for start in (0..p.mics.len()).step_by(MIC_COLS) {
        let mut line = row().w_full().gap(m.px(GAP));
        for i in start..start + MIC_COLS {
            let Some(c) = p.mics.get(i) else { break };
            let on = i == p.at;
            let now = Some(c.number) == p.current;
            let note = match &c.holder {
                _ if now => Some("Now".to_string()),
                Some(h) => Some(format!("Swap with {}", h.as_deref().unwrap_or("the guest"))),
                None => None,
            };
            let fg = if on { tokens::ink() } else { tokens::ivory() };
            let mut words = col()
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(0.0)
                .gap(m.px(2.0))
                .child(
                    text(mic_color_name(&c.color))
                        .w_full()
                        .font(display_tracked(m.px(24.0), 700.0, 0.0))
                        .color(fg)
                        .nowrap()
                        .truncate(),
                );
            if let Some(t) = note {
                let c = if on {
                    with_alpha(tokens::ink(), 0.7)
                } else {
                    tokens::text_3()
                };
                words = words.child(
                    text(t)
                        .w_full()
                        .font(body(m.px(15.0), 600.0))
                        .color(c)
                        .nowrap()
                        .truncate(),
                );
            }
            let mut b = row()
                .key(format!("mic_pick_{}", c.number))
                .w(m.px((780.0 - 2.0 * GAP) / 3.0))
                .h(m.px(72.0))
                .pl(m.px(20.0))
                .pr(m.px(16.0))
                .gap(m.px(GAP))
                .radius(m.px(R_L))
                .fill(if on {
                    tokens::ivory()
                } else {
                    tokens::raised()
                })
                .center_y()
                .on_mouse_enter(move |s: &mut EncoreApp| {
                    if let Some(Picker::Mics(p)) = &mut s.picker {
                        p.at = i;
                    }
                })
                .on_press(move |s: &mut EncoreApp| choose_mic(s, i))
                .child(dot(m, assets, mic_color(&c.color), None, 48.0))
                .child(words);
            if p.heard.contains(&c.number) {
                b = b.border(m.px(3.0), mic_color(&c.color));
            }
            b = if now {
                b.opacity(0.5)
            } else {
                b.cursor(Cursor::Pointer)
            };
            line = line.child(b);
        }
        grid = grid.child(line);
    }
    panel(m, 860.0, 24.0)
        .child(heading(m, None, &p.title))
        .child(
            text("Say something into the mic you're holding")
                .mt(m.px(-12.0))
                .font(body(m.px(18.0), 400.0))
                .color(tokens::text_2())
                .nowrap(),
        )
        .child(grid)
        .child(hints(
            m,
            input,
            &[
                (&["move"], "Move"),
                (&["confirm"], "Choose"),
                (&["back"], "Cancel"),
            ],
        ))
}

/// "Anna, Ben, Cleo +3".
fn some_names(s: &SessionRecord) -> String {
    let names: Vec<&str> = s.here().map(|p| p.name.as_str()).collect();
    let few = names[..names.len().min(3)].join(", ");
    match names.len().saturating_sub(3) {
        0 => few,
        more => format!("{few} +{more}"),
    }
}

fn people(m: StageMetrics, assets: &AssetBank, input: &InputState, p: &People) -> El {
    let line = |i: usize, title: &str, note: String, end: El| {
        let on = i == p.at;
        let (fg, quiet) = if on {
            (tokens::ink(), with_alpha(tokens::ink(), 0.7))
        } else {
            (tokens::ivory(), tokens::text_3())
        };
        row()
            .key(format!("people_{i}"))
            .size(m.px(780.0), m.px(PEOPLE_H))
            .px(m.px(24.0))
            .gap(m.px(20.0))
            .radius(m.px(R_L))
            .fill(if on {
                tokens::ivory()
            } else {
                tokens::raised()
            })
            .center_y()
            .cursor(Cursor::Pointer)
            .on_mouse_enter(move |s: &mut EncoreApp| {
                if let Some(Picker::People(p)) = &mut s.picker {
                    p.at = i;
                }
            })
            .on_press(move |s: &mut EncoreApp| choose_people(s, i))
            .child(
                col()
                    .grow(1.0)
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .child(
                        text(title)
                            .w_full()
                            .font(display_tracked(m.px(26.0), 700.0, -0.01))
                            .color(fg)
                            .nowrap()
                            .truncate(),
                    )
                    .child(
                        text(note)
                            .w_full()
                            .font(body(m.px(20.0), 400.0))
                            .color(quiet)
                            .nowrap()
                            .truncate(),
                    ),
            )
            .child(end)
    };
    let content = people_content(p.sessions.len());
    let view = content.min(PEOPLE_VIEW);
    let mut list = scroller(m, "people_list", 780.0, view, content, p.y);
    for (k, s) in p.sessions.iter().enumerate() {
        let top = k as f32 * (PEOPLE_H + GAP) - p.y;
        if top > view || top + PEOPLE_H < 0.0 {
            continue;
        }
        let mut faces = row().gap(m.px(8.0)).center_y();
        for e in s.here().filter_map(|p| p.emoji.as_deref()).take(5) {
            faces = faces.child(emoji_at(m, assets, e, 28.0));
        }
        let r = line(k + 1, &s.name, some_names(s), faces);
        list = list.child(r.absolute(0.0, m.px(top)));
    }
    let empty = "Everyone gets a name as they sing";
    panel(m, 860.0, 24.0)
        .child(heading(m, None, "Who’s here?"))
        .child(line(0, "Start empty", empty.into(), el()))
        .child(section_overline(m, "OR THE PEOPLE OF AN EARLIER SESSION"))
        .child(list.mt(m.px(-8.0)))
        .child(hints(
            m,
            input,
            &[
                (&["move"], "Move"),
                (&["confirm"], "Choose"),
                (&["back"], "Cancel"),
            ],
        ))
}

/// The tabs: Search, then the categories, sharing the width.
fn emoji_tabs(m: StageMetrics, input: &InputState, p: &Emojis) -> El {
    let on_search = p.searching();
    let active = if on_search {
        "search"
    } else {
        emojis::CATEGORIES.get(p.category).map_or("", |c| c.0)
    };
    let track = motion::tab_track("emojis", Some(active), |tabs| {
        let over = tabs == Tabs::Over;
        let copy = if over { "over_" } else { "" };
        let (fill, fg) = tabs.colors(on_search);
        let mut lead = el()
            .key(format!("{copy}emoji_tab_search"))
            .size(m.px(58.0), m.px(46.0))
            .shrink()
            .radius(R_PILL)
            .fill(fill)
            .motion(rune::Spring::NONE)
            .center()
            .child(icon("search", m.px(20.0), fg));
        if !over {
            lead = motion::tab_at(lead, "emojis", "search".into())
                .cursor(Cursor::Pointer)
                .on_press(search_emojis);
        }
        let ground = if over {
            tokens::TRANSPARENT
        } else {
            tokens::raised()
        };
        let mut track = row()
            .grow(1.0)
            .min_w(0.0)
            .gap(m.px(4.0))
            .padding(m.px(6.0))
            .radius(R_PILL)
            .fill(ground)
            .center_y()
            .child(lead);
        for (i, (name, _)) in emojis::CATEGORIES.iter().enumerate() {
            let (fill, fg) = tabs.colors(!on_search && i == p.category);
            let mut tab = el()
                .key(format!("{copy}emoji_tab_{i}"))
                .grow(1.0)
                .h(m.px(46.0))
                .px(m.px(10.0))
                .radius(R_PILL)
                .fill(fill)
                .motion(rune::Spring::NONE)
                .center()
                .child(text(*name).font(body(m.px(17.0), 600.0)).color(fg).nowrap());
            if !over {
                tab = motion::tab_at(tab, "emojis", name.to_string())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut EncoreApp| {
                        if let Some(Picker::Emojis(p)) = &mut s.picker {
                            p.open_category(i);
                        }
                    });
            }
            track = track.child(tab);
        }
        track
    });
    row()
        .w_full()
        .gap(m.px(12.0))
        .center_y()
        .child(glyph_el(
            m,
            input,
            &["prev"],
            GlyphKind::SmallBox,
            false,
            tokens::text_3(),
        ))
        .child(track)
        .child(glyph_el(
            m,
            input,
            &["next"],
            GlyphKind::SmallBox,
            false,
            tokens::text_3(),
        ))
}

/// The tip over (or, on the top row, under) the focused tile.
pub fn emoji_tip(m: StageMetrics, words: &str, x: f32, top: f32) -> El {
    const W: f32 = 500.0;
    const H: f32 = 80.0;
    let below = top < EMOJI_H;
    let tail = {
        let (fill, edge) = if below {
            ("M0 9 L8.5 0.5 L17 9Z", "M0 9 L8.5 0.5 L17 9")
        } else {
            ("M0 0 L8.5 8.5 L17 0Z", "M0 0 L8.5 8.5 L17 0")
        };
        let s = Shape::new()
            .view_box(17.0, 9.0)
            .fill_svg(fill, tokens::raised_2())
            .stroke_svg(edge, m.px(1.0), LineCap::Butt, tokens::line());
        canvas(s).size(m.px(17.0), m.px(9.0))
    };
    let label = el()
        .px(m.px(17.0))
        .py(m.px(11.0))
        .radius(m.px(R_M))
        .border(m.px(1.0), tokens::line())
        .fill(tokens::raised_2())
        .drop_shadow(0.0, m.px(12.0), m.px(28.0), hexa("#000000", 0.55))
        .child(
            text(words)
                .font(body(m.px(18.0), 600.0))
                .color(tokens::ivory())
                .nowrap(),
        );
    let c = col().w(m.px(W)).h(m.px(H)).items_center();
    if below {
        c.child(label)
            .child(tail.absolute(m.px(W / 2.0 - 8.5), m.px(-8.0)))
            .absolute(m.px(x - W / 2.0), m.px(top + EMOJI_H + 12.0))
    } else {
        c.justify_end()
            .child(label)
            .child(tail.absolute(m.px(W / 2.0 - 8.5), m.px(H - 1.0)))
            .absolute(m.px(x - W / 2.0), m.px(top - 12.0 - H))
    }
}

fn emoji_grid(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    p: &Emojis,
    shown: &[String],
    at: Option<usize>,
) -> El {
    let query = &p.edit.text;
    if shown.is_empty() || (p.typing && query.is_empty()) {
        let words = if query.is_empty() {
            "Type to find an emoji".to_string()
        } else {
            format!("No emoji found for “{query}”")
        };
        return el().w_full().h(m.px(EMOJIS_VIEW - 12.0)).center().child(
            text(words)
                .font(body(m.px(18.0), 400.0))
                .color(tokens::text_2())
                .nowrap(),
        );
    }
    let mouse = !input.show_focus_ring();
    let content = emojis_content(shown.len());
    // The list got shorter while typing
    let y = p.y.min((content - EMOJIS_VIEW).max(0.0));
    let w = (880.0 - GAP * (EMOJI_COLS - 1) as f32) / EMOJI_COLS as f32;
    let mcol = mic_color(&p.color);
    let mut grid = scroller(m, "emoji_list", 892.0, EMOJIS_VIEW, content, y);
    let mut tip = None;
    for (k, e) in shown.iter().enumerate() {
        let (x, top) = (
            6.0 + (k % EMOJI_COLS) as f32 * (w + GAP),
            6.0 + (k / EMOJI_COLS) as f32 * (EMOJI_H + GAP) - y,
        );
        if top > EMOJIS_VIEW || top + EMOJI_H < -6.0 {
            continue;
        }
        let on = at == Some(k);
        let holder = p.taken.get(e);
        let none = e.is_empty();
        let mut t = el()
            .key(format!("emoji_{e}"))
            .size(m.px(w), m.px(EMOJI_H))
            .radius(m.px(R_L))
            .fill(if on && mouse && holder.is_none() {
                tokens::raised_2()
            } else {
                tokens::raised()
            })
            .center()
            .cursor(if holder.is_some() {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            })
            .on_mouse_enter(move |s: &mut EncoreApp| {
                if let Some(Picker::Emojis(p)) = &mut s.picker {
                    p.at = Some(k);
                    p.at_query = p.edit.text.clone();
                }
            })
            .on_press(move |s: &mut EncoreApp| choose_emoji(s, k));
        if on && !mouse {
            t = t
                .focus_outline(m.px(3.0), m.px(3.0), tokens::ivory())
                .in_place();
        }
        if if none {
            p.current.is_none()
        } else {
            p.current.as_ref() == Some(e)
        } {
            t = t.border(m.px(3.0), mcol);
        }
        t = if none {
            // An empty slot (a dashed circle) with a slash through it
            let d = 23.0 * std::f32::consts::FRAC_1_SQRT_2;
            let slash = Shape::new().view_box(46.0, 46.0).stroke_svg(
                &format!("M{} {}L{} {}", 23.0 + d, 23.0 - d, 23.0 - d, 23.0 + d),
                m.px(2.0),
                LineCap::Butt,
                tokens::text_3(),
            );
            t.child(
                el().size(m.px(36.0), m.px(36.0))
                    .radius(R_PILL)
                    .border(m.px(2.0), tokens::text_3())
                    .border_dash(m.px(6.0), m.px(4.0)),
            )
            .child(
                canvas(slash)
                    .size(m.px(46.0), m.px(46.0))
                    .absolute(m.px((w - 46.0) / 2.0), m.px((EMOJI_H - 46.0) / 2.0)),
            )
        } else {
            let art = emoji_at(m, assets, e, 34.0);
            t.child(if holder.is_some() {
                art.opacity(0.3).grayscale(0.6)
            } else {
                art
            })
        };
        if on {
            let words = match holder {
                Some(h) => Some(format!("Already used by {h}")),
                None if none => Some("No emoji".into()),
                None => None,
            };
            tip = words.map(|t| emoji_tip(m, &t, x + w / 2.0, top));
        }
        grid = grid.child(t.absolute(m.px(x), m.px(top)));
    }
    let mut wrap = el()
        .w_full()
        .h(m.px(EMOJIS_VIEW - 12.0))
        .child(grid.absolute(m.px(-6.0), m.px(-6.0)));
    if let Some(t) = tip {
        wrap = wrap.child(t);
    }
    wrap
}

fn emoji_panel(m: StageMetrics, assets: &AssetBank, input: &InputState, p: &Emojis) -> El {
    let key = input.glyph_is_key();
    let shown = p.shown();
    let at = p.focused();
    // The circle tries the focused tile on, unless another singer has the emoji
    let preview = match at.and_then(|k| shown.get(k)) {
        _ if p.typing && !key => p.current.clone(),
        Some(e) if e.is_empty() => None,
        Some(e) if !p.taken.contains_key(e) => Some(e.clone()),
        _ => p.current.clone(),
    };
    let mut c = panel(m, 960.0, 20.0)
        .child(heading(
            m,
            Some(dot(
                m,
                assets,
                mic_color(&p.color),
                preview.as_deref(),
                56.0,
            )),
            &format!("Emoji for {}", p.name),
        ))
        .child(emoji_tabs(m, input, p));
    if p.typing {
        c = c.child(field(
            m,
            input,
            &p.edit,
            "Search",
            QUERY_MAX,
            Some(crate::design::kit::icon_stroke(
                "search",
                m.px(28.0),
                tokens::text_3(),
                2.6,
            )),
        ));
        c = c.child(if key {
            emoji_grid(m, assets, input, p, &shown, at)
        } else {
            letter_grid(m, input, p.key, press_key)
        });
        return c.child(typing_hints(m, input, "Back to the emojis"));
    }
    c.child(emoji_grid(m, assets, input, p, &shown, at))
        .child(hints(
            m,
            input,
            &[
                (&["move"], "Move"),
                (&["confirm"], "Choose"),
                (&["prev", "next"], "Categories"),
                (&["search"], "Search"),
                (&["back"], "Cancel"),
            ],
        ))
}

pub fn render(m: StageMetrics, assets: &AssetBank, input: &InputState, p: &Picker) -> El {
    let (kind, body) = match p {
        Picker::Names(n) => ("names", names(m, assets, input, n)),
        Picker::Mics(p) => ("mics", mics(m, assets, input, p)),
        Picker::Emojis(p) => ("emojis", emoji_panel(m, assets, input, p)),
        Picker::People(p) => ("people", people(m, assets, input, p)),
    };
    let body = body.key(kind);
    // Following another picker, the veil and the panel stay and only the content comes in
    let body = if motion::continues(kind) {
        motion::enter(m, body, (18.0, 0.0), 0.22, motion::EASE_OUT)
    } else {
        body
    };
    let body = el()
        .radius(m.px(R_CARD))
        .fill(tokens::panel())
        .shadow(m.px(30.0), m.px(70.0), hexa("#000000", 0.55))
        .child(body);
    dialog::overlay(m, assets, false, body, back)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_between_actions_and_names() {
        // Four actions over ten names in four columns
        assert_eq!(move_names(1, Direction::Down, 10, 4, 4), 5);
        assert_eq!(move_names(5, Direction::Up, 10, 4, 4), 1);
        assert_eq!(move_names(0, Direction::Down, 0, 4, 4), 0);
        // A shorter last row takes its last name; the edges stop
        assert_eq!(move_names(4 + 7, Direction::Down, 10, 4, 4), 13);
        assert_eq!(move_names(13, Direction::Down, 10, 4, 4), 13);
        assert_eq!(move_names(7, Direction::Right, 10, 4, 4), 7);
    }

    #[test]
    fn scrolls_only_as_far_as_needed() {
        assert_eq!(nearest(0.0, 66.0, 56.0, 0.0, 320.0, 650.0), 0.0);
        assert_eq!(nearest(0.0, 330.0, 56.0, 0.0, 320.0, 650.0), 66.0);
        assert_eq!(nearest(200.0, 66.0, 56.0, 0.0, 320.0, 650.0), 66.0);
    }
}
