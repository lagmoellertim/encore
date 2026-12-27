//! The Library's search: your songs, then the ones on your song sources.

use crate::app::EncoreApp;
use crate::backend::{AppBackend, LibrarySongItem};
use crate::design::kit::{glyph_el, icon, FocusRing, GlyphKind};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, card_color, display_tracked, ls, tnum, R_L, R_PILL, R_S, R_XL,
};
use crate::screens::library::{self, body_h, body_w, ease_out, search_icon};
use crate::screens::store_card::{cover_or_letter, fraction, percent, state_badge};
use encore_plugins::{DownloadJob, DownloadState, StoreSong};
use rune::{col, el, row, text, Cursor, El, GesturePhase, TextEdit};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub const FIELD: &str = "lib_search_input";
pub const LETTERS: usize = 26;
const WIDE: [&str; 3] = ["Space", "Delete", "Clear"];
const KEY_COLS: usize = 7;
const KEY_COUNT: usize = LETTERS + WIDE.len();
const LETTER_ROWS: usize = LETTERS.div_ceil(KEY_COLS);
/// The next page loads when focus is this many rows from the end.
const NEAR_END: usize = 5;
/// The results box keeps this padding for the focus ring.
const RING: f32 = 6.0;
const ROW_H: f32 = 80.0;
const ROW_GAP: f32 = 8.0;
/// The body (822) less the heading, the field and their gaps.
fn view_h() -> f32 {
    body_h() - 40.0 - 20.0 - 76.0 - 20.0
}
/// The letter grid and its gap, on a pad.
pub const KEYS_W: f32 = 590.0;
const KEYS_GAP: f32 = 28.0;
const DEBOUNCE_S: f64 = 0.25;
const GLIDE_S: f64 = 0.22;

/// Focus in search: a key of the letter grid (or the field), or a result.
#[derive(Debug, Clone, PartialEq)]
pub enum Focus {
    Keys(usize),
    Row(RowId),
}

/// A result by its song: yours by id, a source's by key.
#[derive(Debug, Clone, PartialEq)]
pub enum RowId {
    Lib(String),
    Src(String),
}

impl Default for Focus {
    fn default() -> Self {
        Focus::Keys(0)
    }
}

#[derive(Debug, Default)]
pub struct Search {
    /// Search has been opened and not closed (it stays behind Get Ready).
    pub active: bool,
    /// The trimmed query the results are for.
    pub query: String,
    /// Your songs that match, by id.
    pub lib: Vec<String>,
    pub src: Vec<StoreSong>,
    pub loading: bool,
    cursor: Option<String>,
    /// Goes up with every new query; pages of an earlier one are dropped.
    seq: Arc<AtomicU64>,
    /// When the sources are asked, once the query has rested.
    due: Option<f64>,
    /// Every source cover that has come in, by song key: its file and colour.
    covers: HashMap<String, (String, String)>,
    pub ready: HashSet<String>,
    pub focus: Focus,
    last_row: usize,
    /// The list's scroll: it glides from `y0` (at `y_since`) to `y`.
    y: f32,
    y0: f32,
    y_since: f64,
    pub versions: Option<(StoreSong, usize)>,
    recent: Vec<String>,
    /// Songs in the whole library.
    pub size: usize,
    /// The key of the source song whose sample plays.
    pub previewing: Option<String>,
}

impl Search {
    pub fn rows(&self) -> usize {
        self.lib.len() + self.src.len()
    }

    pub fn row_id(&self, i: usize) -> Option<RowId> {
        match self.lib.get(i) {
            Some(id) => Some(RowId::Lib(id.clone())),
            None => self
                .src
                .get(i - self.lib.len())
                .map(|s| RowId::Src(s.key.clone())),
        }
    }

    fn position(&self, id: &RowId) -> Option<usize> {
        match id {
            RowId::Lib(id) => self.lib.iter().position(|x| x == id),
            RowId::Src(k) => self
                .src
                .iter()
                .position(|s| s.key == *k)
                .map(|i| i + self.lib.len()),
        }
    }

    pub fn focus_row(&self) -> Option<usize> {
        match &self.focus {
            Focus::Row(id) => self.position(id),
            Focus::Keys(_) => None,
        }
    }

    pub fn focused_source(&self) -> Option<&StoreSong> {
        match &self.focus {
            Focus::Row(RowId::Src(k)) => self.src.iter().find(|s| s.key == *k),
            _ => None,
        }
    }

    pub fn focused_lib(&self) -> Option<&str> {
        match &self.focus {
            Focus::Row(RowId::Lib(id)) => self.lib.iter().find(|x| *x == id).map(String::as_str),
            _ => None,
        }
    }

    fn to_row(&self, i: usize) -> Focus {
        match self.rows() {
            0 => Focus::Keys(0),
            n => self
                .row_id(i.min(n - 1))
                .map(Focus::Row)
                .unwrap_or_default(),
        }
    }

    fn more(&self) -> bool {
        self.cursor.is_some()
    }

    fn with_cover(&self, mut s: StoreSong) -> StoreSong {
        if let Some((cover, color)) = self.covers.get(&s.key) {
            s.cover = Some(cover.clone());
            s.color = color.clone();
        }
        s
    }

    /// Where the list is drawn now.
    fn list_y(&self, now: f64) -> f32 {
        let p = ((now - self.y_since) / GLIDE_S).clamp(0.0, 1.0) as f32;
        self.y0 + (self.y - self.y0) * ease_out(p)
    }

    fn scroll_to(&mut self, y: f32, now: f64, glide: bool) {
        let y = y.clamp(0.0, self.max_y());
        if y != self.y {
            self.y0 = if glide { self.list_y(now) } else { y };
            self.y_since = now;
            self.y = y;
        }
    }

    pub fn gliding(&self, now: f64) -> bool {
        self.y0 != self.y && now - self.y_since < GLIDE_S
    }

    fn max_y(&self) -> f32 {
        (self.layout().last().map_or(0.0, |(_, y, h)| y + h) + RING - view_h()).max(0.0)
    }

    /// The list's pieces, top to bottom, each with its place and height.
    fn layout(&self) -> Vec<(Piece, f32, f32)> {
        let mut out: Vec<(Piece, f32, f32)> = Vec::new();
        let mut y = 0.0;
        let mut push = |out: &mut Vec<(Piece, f32, f32)>, p: Piece, h: f32| {
            out.push((p, y, h));
            y += h + ROW_GAP;
        };
        let q = !self.query.is_empty();
        let sources = q && !self.ready.is_empty();
        if !q && !self.recent.is_empty() {
            push(&mut out, Piece::Recent, 16.0 + 19.5 + 14.0 + 44.0);
        }
        if !self.lib.is_empty() {
            push(&mut out, Piece::YourSongs, 29.0);
        }
        for i in 0..self.lib.len() {
            push(&mut out, Piece::Row(i), ROW_H);
        }
        if q && self.lib.is_empty() && (!sources || !self.src.is_empty() || !self.loading) {
            push(&mut out, Piece::None, 42.0);
        }
        if sources && (!self.src.is_empty() || (self.loading && !self.lib.is_empty())) {
            let h = if out.is_empty() { 29.0 } else { 39.0 };
            push(&mut out, Piece::Sources, h);
        }
        for i in 0..self.src.len() {
            push(&mut out, Piece::Row(self.lib.len() + i), ROW_H);
        }
        if sources && self.loading {
            push(&mut out, Piece::Ghost, ROW_H);
            push(&mut out, Piece::Ghost, ROW_H);
        }
        out
    }

    /// Moves the list only as far as needed to show the focused row with its whole ring.
    fn reveal(&mut self, now: f64) {
        let Some(i) = self.focus_row() else { return };
        let Some(&(_, top, h)) = self.layout().iter().find(|(p, ..)| *p == Piece::Row(i)) else {
            return;
        };
        let bottom = top + h + RING;
        let top = if i == 0 { 0.0 } else { top - RING };
        let y = self.y;
        self.scroll_to(
            if top < y {
                top
            } else if bottom > y + view_h() {
                bottom - view_h()
            } else {
                y
            },
            now,
            true,
        );
    }

    /// Where the focused row is drawn, from the body's top left: x, y, width, height.
    pub fn focus_rect(&self, now: f64, typing: bool) -> Option<(f32, f32, f32, f32)> {
        let i = self.focus_row()?;
        let (_, y, h) = *self.layout().iter().find(|(p, ..)| *p == Piece::Row(i))?;
        let x = if typing { 0.0 } else { KEYS_W + KEYS_GAP };
        Some((x, 156.0 + y - self.list_y(now), body_w() - x, h))
    }

    /// The sources' part starts over for the query: the first page comes once the query rests.
    fn start_sources(&mut self, now: f64) {
        self.seq.fetch_add(1, Ordering::Relaxed);
        self.src.clear();
        self.cursor = None;
        self.loading = !self.query.is_empty() && !self.ready.is_empty();
        self.due = self.loading.then_some(now + DEBOUNCE_S);
    }

    /// Which sources are ready now; one that has just come up is asked too.
    pub fn set_ready(&mut self, ids: Vec<String>, now: f64) {
        let added = ids.iter().any(|id| !self.ready.contains(id));
        self.ready = ids.into_iter().collect();
        if added && !self.query.is_empty() {
            self.start_sources(now);
        }
    }

    pub fn on_page(
        &mut self,
        seq: u64,
        first: bool,
        songs: Vec<StoreSong>,
        cursor: Option<String>,
    ) {
        if seq != self.seq.load(Ordering::Relaxed) {
            return;
        }
        if first {
            self.src.clear();
        }
        for s in songs {
            if !self.src.iter().any(|x| x.key == s.key) {
                let s = self.with_cover(s);
                self.src.push(s);
            }
        }
        self.cursor = cursor;
        self.loading = false;
    }

    pub fn on_covers(&mut self, covers: Vec<encore_plugins::StoreCover>) {
        for c in covers {
            self.covers.insert(c.key, (c.cover, c.color));
        }
        let src = std::mem::take(&mut self.src);
        self.src = src.into_iter().map(|s| self.with_cover(s)).collect();
    }

    /// Your songs for the query, without the ones on their way.
    pub fn find_own(&mut self, backend: &AppBackend, songs: &[LibrarySongItem]) {
        self.size = backend
            .shelf_page("All songs", "Relevance", None, 1)
            .map_or(songs.len(), |p| p.1);
        self.lib = if self.query.is_empty() {
            Vec::new()
        } else {
            let known: HashSet<&str> = songs
                .iter()
                .filter(|s| s.job_id.is_none())
                .map(|s| s.id.as_str())
                .collect();
            match backend.shelf_song_ids("All songs", "Relevance", Some(&self.query)) {
                Some(ids) => ids
                    .into_iter()
                    .filter(|id| known.contains(id.as_str()))
                    .take(500)
                    .collect(),
                None => {
                    let q = self.query.to_lowercase();
                    songs
                        .iter()
                        .filter(|s| {
                            s.title.to_lowercase().contains(&q)
                                || s.artist.to_lowercase().contains(&q)
                        })
                        .map(|s| s.id.clone())
                        .collect()
                }
            }
        };
    }

    fn close(&mut self) {
        self.seq.fetch_add(1, Ordering::Relaxed);
        let covers = std::mem::take(&mut self.covers);
        *self = Self {
            covers,
            seq: self.seq.clone(),
            ready: std::mem::take(&mut self.ready),
            ..Self::default()
        };
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Piece {
    Recent,
    YourSongs,
    Row(usize),
    None,
    Sources,
    Ghost,
}

pub fn open(app: &mut EncoreApp) {
    app.library.sort_menu = None;
    app.library.close_menu();
    app.library.search.close();
    app.search_edit = TextEdit::new("");
    let ready = app.backend.ready_source_ids();
    let recent = app
        .backend
        .shelf_page("Recently played", "Last played", None, 20)
        .map_or(Vec::new(), |p| p.0);
    let recent = recent
        .iter()
        .filter_map(|id| app.library.song(&app.songs, id))
        .take(3)
        .map(|s| s.title.clone())
        .collect();
    let s = &mut app.library.search;
    s.active = true;
    s.set_ready(ready, app.last_t);
    s.recent = recent;
    s.find_own(&app.backend, &app.songs);
}

/// Follows the query and the focus each frame; whether something moves on by itself.
pub fn poll(app: &mut EncoreApp) -> bool {
    let now = app.last_t;
    if !library::searching(app) {
        if app.library.search.active {
            app.library.search.close();
        }
        return false;
    }
    if !app.library.search.active {
        open(app);
    }
    if app.search_edit.text.chars().count() > 40 {
        app.search_edit = TextEdit::new(app.search_edit.text.chars().take(40).collect::<String>());
    }
    let s = &mut app.library.search;
    if app.search_edit.text.trim() != s.query {
        s.query = app.search_edit.text.trim().to_string();
        s.find_own(&app.backend, &app.songs);
        s.start_sources(now);
        s.y = 0.0;
        s.y0 = 0.0;
    }
    if s.due.is_some_and(|t| now >= t) {
        s.due = None;
        app.backend.store_page_live(
            s.seq.load(Ordering::Relaxed),
            s.seq.clone(),
            s.query.clone(),
            None,
        );
    }
    // A focused row that left the list: the row now at its place, or the field.
    if let Focus::Row(_) = s.focus {
        match s.focus_row() {
            Some(i) => s.last_row = i,
            None => s.focus = s.to_row(s.last_row),
        }
    }
    if s.focused_source().is_some() && s.focus_row().is_some_and(|i| s.rows() - 1 - i < NEAR_END) {
        load_more(app);
    }
    let s = &mut app.library.search;
    // A shorter list: stay inside it.
    let max = s.max_y();
    if s.y > max {
        s.y = max;
        s.y0 = max;
    }
    s.due.is_some() || s.gliding(now)
}

fn load_more(app: &mut EncoreApp) {
    let s = &mut app.library.search;
    if s.loading || s.query.is_empty() {
        return;
    }
    if let Some(cursor) = s.cursor.clone() {
        s.loading = true;
        app.backend.store_page_live(
            s.seq.load(Ordering::Relaxed),
            s.seq.clone(),
            s.query.clone(),
            Some(cursor),
        );
    }
}

/// Up and Down between the field and the results.
pub fn move_typing(app: &mut EncoreApp, down: bool) {
    let s = &mut app.library.search;
    let at = s.focus_row();
    s.focus = match (down, at) {
        (true, None) => s.to_row(0),
        (true, Some(i)) => s.to_row(i + 1),
        (false, Some(0)) => Focus::Keys(0),
        (false, Some(i)) => s.to_row(i - 1),
        (false, None) => return,
    };
    s.reveal(app.last_t);
}

pub fn move_pad(app: &mut EncoreApp, dir: crate::input::Direction) {
    use crate::input::Direction::*;
    let s = &mut app.library.search;
    s.focus = match s.focus.clone() {
        Focus::Keys(k) => {
            let (row, c) = (k / KEY_COLS, k % KEY_COLS);
            let results = |s: &Search, r: usize| {
                if s.rows() > 0 {
                    s.to_row(r)
                } else {
                    Focus::Keys(k)
                }
            };
            if k >= LETTERS {
                let w = k - LETTERS;
                match dir {
                    Left => Focus::Keys(LETTERS + w.saturating_sub(1)),
                    Right if w + 1 < WIDE.len() => Focus::Keys(k + 1),
                    Right => results(s, 0),
                    Up => Focus::Keys(
                        ((LETTER_ROWS - 1) * KEY_COLS + (w * (KEY_COLS - 1)).div_ceil(2))
                            .min(LETTERS - 1),
                    ),
                    Down => Focus::Keys(k),
                }
            } else {
                match dir {
                    Left => Focus::Keys(if c > 0 { k - 1 } else { k }),
                    Right if c + 1 < KEY_COLS && k + 1 < LETTERS => Focus::Keys(k + 1),
                    Right => results(s, row),
                    Up => Focus::Keys(if row > 0 { k - KEY_COLS } else { k }),
                    Down if k + KEY_COLS < LETTERS => Focus::Keys(k + KEY_COLS),
                    Down => {
                        let w = (c as f32 / (KEY_COLS - 1) as f32 * (WIDE.len() - 1) as f32).round()
                            as usize;
                        Focus::Keys(LETTERS + w.min(WIDE.len() - 1))
                    }
                }
            }
        }
        Focus::Row(_) => {
            let i = s.focus_row().unwrap_or(0);
            match dir {
                Left => Focus::Keys(
                    (i.min(LETTER_ROWS - 1) * KEY_COLS + KEY_COLS - 1).min(KEY_COUNT - 1),
                ),
                Up => s.to_row(i.saturating_sub(1)),
                Down => s.to_row(i + 1),
                Right => return,
            }
        }
    };
    s.reveal(app.last_t);
}

/// A key of the on-screen letters: a letter, Space, Delete or Clear.
pub fn press_key(app: &mut EncoreApp, k: usize) {
    app.library.search.focus = Focus::Keys(k);
    let mut t = app.search_edit.text.clone();
    match k {
        _ if k < LETTERS => t.push((b'a' + k as u8) as char),
        _ if k == LETTERS => t.push(' '),
        _ if k == LETTERS + 1 => {
            t.pop();
        }
        _ => t.clear(),
    }
    app.search_edit = TextEdit::new(t.chars().take(24).collect::<String>());
}

fn press_row(app: &mut EncoreApp, id: RowId) {
    let on = app.library.search.focus == Focus::Row(id.clone());
    if on {
        library::pick_focused_result(app);
    } else {
        app.library.search.focus = Focus::Row(id);
        app.library.search.reveal(app.last_t);
    }
}

pub fn render(m: StageMetrics, app: &EncoreApp) -> El {
    let s = &app.library.search;
    let typing = app.input.glyph_is_key();
    let in_field = matches!(s.focus, Focus::Keys(_));

    // The field
    let font = display_tracked(m.px(36.0), 800.0, -0.02);
    // As high as a typed line, so it is in the middle too
    let ghost = rune::TextStyle {
        line_height: font.line_height,
        ..display_tracked(m.px(28.0), 600.0, -0.02)
    };
    let query = if typing {
        rune::text_input(&app.search_edit, font)
            .key(FIELD)
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .color(tokens::ivory())
            .caret_color(tokens::ivory())
            .placeholder("Song or artist", tokens::line())
            .placeholder_font(ghost)
            .on_edit(|a: &mut EncoreApp| &mut a.search_edit)
            .on_key_preview(
                |a: &mut EncoreApp, ev, _tx| match a.input.translate_key_in_field(ev) {
                    Some(action) => {
                        a.handle_action(action);
                        true
                    }
                    None => false,
                },
            )
    } else {
        let empty = app.search_edit.text.is_empty();
        let mut q = row().grow(1.0).min_w(0.0).center_y();
        if !empty {
            q = q.child(
                text(&app.search_edit.text)
                    .font(font)
                    .color(tokens::ivory())
                    .nowrap(),
            );
        }
        q = q.child(
            el().ml(m.px(if empty { 0.0 } else { 3.0 }))
                .size(m.px(3.0), m.px(40.0))
                .fill(tokens::ivory()),
        );
        if empty {
            q = q.child(
                text("Song or artist")
                    .ml(m.px(2.0))
                    .font(ghost)
                    .color(tokens::line())
                    .nowrap(),
            );
        }
        q
    };
    let sources = !s.ready.is_empty();
    let src_count = format!(
        "{}{}",
        s.src.len(),
        if s.more() || s.loading { "+" } else { "" }
    );
    let count = match (s.query.is_empty(), sources) {
        (true, _) => String::new(),
        (_, true) => format!("{} yours · {src_count} to get", s.lib.len()),
        (_, false) => format!("{} yours", s.lib.len()),
    };
    let close = row()
        .key("lib_search_close")
        .h(m.px(52.0))
        .pl(m.px(10.0))
        .pr(m.px(18.0))
        .gap(m.px(10.0))
        .radius(m.px(14.0))
        .fill(tokens::raised_2())
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(library::close_search)
        .child(glyph_el(
            m,
            &app.input,
            &["back"],
            GlyphKind::Ring,
            false,
            tokens::ivory(),
        ))
        .child(
            text("Close")
                .font(body(m.px(16.0), 600.0))
                .color(tokens::ivory())
                .nowrap(),
        );
    let mut field = row()
        .key("lib_search_field")
        .w_full()
        .h(m.px(76.0))
        .pl(m.px(24.0))
        .pr(m.px(12.0))
        .gap(m.px(16.0))
        .radius(m.px(R_XL))
        .fill(tokens::raised())
        .center_y()
        .on_press(|a: &mut EncoreApp| {
            if !matches!(a.library.search.focus, Focus::Keys(_)) {
                a.library.search.focus = Focus::Keys(0);
            }
        })
        .child(search_icon(m, 28.0, tokens::ivory()))
        .child(query)
        .child(
            text(count)
                .font(body(m.px(17.0), 400.0))
                .color(tokens::text_3())
                .nowrap(),
        )
        .child(close);
    if in_field {
        field = field.focus_outline(m.px(3.0), 0.0, tokens::ivory());
    }

    // The list: only the pieces in view are drawn
    let y = s.list_y(app.last_t);
    let w = if typing {
        body_w()
    } else {
        body_w() - KEYS_W - KEYS_GAP
    };
    let mut list = el()
        .key("lib_results")
        .w(m.px(w + 2.0 * RING))
        .h(m.px(view_h() + 2.0 * RING))
        .mx(m.px(-RING))
        .mt(m.px(-RING))
        .clip_rounded(0.0)
        .on_wheel(move |a: &mut EncoreApp, e: rune::WheelEvent, _tx| {
            if e.phase == GesturePhase::Ended {
                return true;
            }
            let now = a.last_t;
            let s = &mut a.library.search;
            let y = s.y - e.dy / m.scale;
            s.scroll_to(y, now, false);
            if e.dy < 0.0 && s.max_y() - s.y < NEAR_END as f32 * (ROW_H + ROW_GAP) {
                load_more(a);
            }
            true
        });
    for (n, (piece, top, h)) in s.layout().into_iter().enumerate() {
        let at = top - y;
        if at > view_h() + RING || at + h < -RING {
            continue;
        }
        let first = n == 0;
        let group = |label: &str, count: String| {
            row()
                .w_full()
                .h(m.px(h))
                .pt(m.px(if first { 0.0 } else { 10.0 }))
                .px(m.px(8.0))
                .pb(m.px(2.0))
                .justify_between()
                .items_baseline()
                .child(
                    text(label.to_uppercase())
                        .font(ls(body(m.px(13.0), 700.0), 0.06))
                        .color(tokens::text_3())
                        .nowrap(),
                )
                .child(
                    text(count)
                        .font(tnum(body(m.px(18.0), 700.0)))
                        .color(tokens::text_3())
                        .nowrap(),
                )
        };
        let e = match piece {
            Piece::Recent => {
                let mut chips = row().gap(m.px(10.0));
                for (i, r) in s.recent.iter().enumerate() {
                    let t = r.clone();
                    chips = chips.child(
                        row()
                            .key(format!("recent_{i}"))
                            .h(m.px(44.0))
                            .px(m.px(18.0))
                            .radius(R_PILL)
                            .fill(tokens::raised())
                            .center()
                            .cursor(Cursor::Pointer)
                            .on_press(move |a: &mut EncoreApp| {
                                let mut edit = TextEdit::new(t.as_str());
                                edit.set_selection(t.len(), t.len());
                                a.search_edit = edit;
                                a.library.search.focus = Focus::Keys(0);
                            })
                            .child(
                                text(r)
                                    .font(body(m.px(17.0), 600.0))
                                    .color(tokens::ivory())
                                    .nowrap(),
                            ),
                    );
                }
                col()
                    .padding(m.px(8.0))
                    .gap(m.px(14.0))
                    .child(
                        text("RECENT SEARCHES")
                            .font(ls(body(m.px(13.0), 700.0), 0.06))
                            .color(tokens::text_3())
                            .nowrap(),
                    )
                    .child(chips)
            }
            Piece::YourSongs => group("Your songs", s.lib.len().to_string()),
            Piece::Sources => group("On your song sources", src_count.clone()),
            Piece::None => {
                let q = &s.query;
                let line = if !sources {
                    format!("Nothing matches “{q}”. Songs to get come from the plugins in Settings › Plugins.")
                } else if !s.src.is_empty() {
                    let coming = app
                        .library
                        .jobs
                        .iter()
                        .filter(|j| j.state != DownloadState::Done)
                        .count();
                    format!(
                        "None of your {} songs match “{q}”.",
                        library::group_thousands(s.size.saturating_sub(coming) as u64)
                    )
                } else {
                    format!("Nothing matches “{q}”. Try the artist's name, or fewer letters.")
                };
                el().py(m.px(6.0)).px(m.px(8.0)).child(
                    text(line)
                        .font(body(m.px(20.0), 400.0))
                        .color(tokens::text_3())
                        .nowrap(),
                )
            }
            Piece::Ghost => {
                let bar = |w: f32| {
                    el().size(m.px(w), m.px(14.0))
                        .radius(R_PILL)
                        .fill(tokens::raised_2())
                };
                row()
                    .w_full()
                    .h(m.px(h))
                    .pl(m.px(10.0))
                    .gap(m.px(16.0))
                    .radius(m.px(R_L))
                    .fill(tokens::raised())
                    .opacity(0.6)
                    .center_y()
                    .child(
                        el().size(m.px(60.0), m.px(60.0))
                            .radius(m.px(R_S))
                            .fill(tokens::raised_2()),
                    )
                    .child(col().gap(m.px(10.0)).child(bar(260.0)).child(bar(170.0)))
            }
            Piece::Row(i) => match result_row(m, app, i) {
                Some(r) => r,
                None => continue,
            },
        };
        list = list.child(
            el().w(m.px(w))
                .child(e)
                .absolute(m.px(RING), m.px(RING + at)),
        );
    }

    let mut under = row().w_full().h(m.px(view_h())).gap(m.px(KEYS_GAP));
    if !typing {
        under = under.child(letters(m, app));
    }
    col()
        .w_full()
        .gap(m.px(20.0))
        .child(field)
        .child(under.child(list))
}

fn result_row(m: StageMetrics, app: &EncoreApp, i: usize) -> Option<El> {
    let s = &app.library.search;
    let id = s.row_id(i)?;
    let on = s.focus == Focus::Row(id.clone());
    let (cover, title, sub, color, right) = match &id {
        RowId::Lib(song) => {
            let song = app.library.song(&app.songs, song)?;
            let cover = match song.cover_path.as_deref() {
                Some(c) if app.assets.load_cover(c).is_some() => {
                    cover_or_letter(m, &app.assets, Some(c), "", 60.0, 10.0, false)
                }
                _ => el().size(m.px(60.0), m.px(60.0)),
            };
            let right = text(if song.is_duet { "Solo · Duet" } else { "Solo" })
                .font(body(m.px(14.0), 600.0))
                .color(tokens::text_3())
                .nowrap();
            (
                cover,
                &song.title,
                [song.artist.clone(), song.genre.clone()],
                &song.accent_hex,
                right,
            )
        }
        RowId::Src(_) => {
            let song = &s.src[i - s.lib.len()];
            let cover = cover_or_letter(
                m,
                &app.assets,
                song.cover.as_deref(),
                &song.title,
                60.0,
                10.0,
                false,
            );
            let year = song
                .year
                .filter(|y| *y > 0)
                .map(|y| y.to_string())
                .unwrap_or_default();
            let right = source_state(m, app.library.job_of_source(&song.key), on);
            (
                cover,
                &song.title,
                [song.artist.clone(), year],
                &song.color,
                right,
            )
        }
    };
    let sub: Vec<String> = sub.into_iter().filter(|x| !x.is_empty()).collect();
    let (press, hover, menu) = (id.clone(), id.clone(), id);
    let mut r = row()
        .key(format!("result_{i}"))
        .w_full()
        .h(m.px(ROW_H))
        .pl(m.px(10.0))
        .pr(m.px(18.0))
        .gap(m.px(16.0))
        .radius(m.px(R_L))
        .fill(if on {
            tokens::raised_2()
        } else {
            tokens::panel()
        })
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(move |a: &mut EncoreApp| press_row(a, press.clone()))
        // Only a moving pointer takes focus; the list stays where it is.
        .on_pointer_move(move |a: &mut EncoreApp, _p| {
            if a.library.search.focus != Focus::Row(hover.clone()) {
                a.library.search.focus = Focus::Row(hover.clone());
            }
        })
        .on_secondary_press(move |a: &mut EncoreApp, p, _tx| {
            if let RowId::Lib(_) = &menu {
                a.library.search.focus = Focus::Row(menu.clone());
                a.library.open_menu_at((p.x, p.y));
            }
        })
        .child(cover)
        .child(
            col()
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(0.0)
                .gap(m.px(2.0))
                .child(
                    text(title)
                        .font(display_tracked(m.px(22.0), 800.0, -0.01))
                        .color(tokens::ivory())
                        .truncate()
                        .w_full(),
                )
                .child(
                    text(sub.join(" · "))
                        .font(body(m.px(15.0), 400.0))
                        .color(tokens::text_3())
                        .truncate()
                        .w_full(),
                ),
        )
        .child(right);
    if on {
        r = r
            .focus_outline(m.px(3.0), m.px(2.0), card_color(Some(color)))
            .in_place();
    }
    Some(r)
}

/// The right of a source row: Get, a bar with the step, or a state pill.
fn source_state(m: StageMetrics, job: Option<&DownloadJob>, on: bool) -> El {
    match job {
        None => {
            let (bg, fg) = if on {
                (tokens::ivory(), tokens::ink())
            } else {
                (tokens::raised_2(), tokens::text_2())
            };
            row()
                .h(m.px(40.0))
                .pl(m.px(12.0))
                .pr(m.px(16.0))
                .gap(m.px(8.0))
                .radius(R_PILL)
                .fill(bg)
                .center_y()
                .child(icon("download", m.px(20.0), fg))
                .child(text("Get").font(body(m.px(18.0), 700.0)).color(fg).nowrap())
        }
        Some(j) if j.state == DownloadState::Running => {
            let f = fraction(j);
            row()
                .gap(m.px(12.0))
                .center_y()
                .child(
                    el().size(m.px(72.0), m.px(6.0))
                        .radius(R_PILL)
                        .fill(tokens::raised_2())
                        .child(
                            el().size(m.px(72.0 * f.max(0.04)), m.px(6.0))
                                .radius(R_PILL)
                                .fill(tokens::ivory()),
                        ),
                )
                .child(
                    text(format!("{} {}", j.step, percent(f)))
                        .font(tnum(body(m.px(18.0), 600.0)))
                        .color(tokens::text_2())
                        .nowrap(),
                )
        }
        Some(j) => state_badge(m, j.state),
    }
}

/// The on-screen letters for a pad.
fn letters(m: StageMetrics, app: &EncoreApp) -> El {
    let key = |k: usize| {
        let on = app.library.search.focus == Focus::Keys(k);
        let fg = if on { tokens::ink() } else { tokens::ivory() };
        let wide = k >= LETTERS;
        let c = row()
            .key(format!("search_key_{k}"))
            .flex_basis(0.0)
            .grow(1.0)
            .h(m.px(if wide { 56.0 } else { 64.0 }))
            .radius(m.px(14.0))
            .gap(m.px(10.0))
            .center()
            .fill(if on {
                tokens::ivory()
            } else {
                tokens::raised()
            })
            .cursor(Cursor::Pointer)
            .on_press(move |a: &mut EncoreApp| press_key(a, k));
        if !wide {
            let ch = ((b'A' + k as u8) as char).to_string();
            return c.child(
                text(ch)
                    .font(display_tracked(m.px(26.0), 800.0, 0.0))
                    .color(fg),
            );
        }
        let act = ["search", "secondary", ""][k - LETTERS];
        let c = if act.is_empty() {
            c
        } else {
            c.child(glyph_el(m, &app.input, &[act], GlyphKind::Ring, on, fg).h(m.px(28.0)))
        };
        c.child(
            text(WIDE[k - LETTERS])
                .font(body(m.px(17.0), 600.0))
                .color(fg)
                .nowrap(),
        )
    };
    let mut grid = col().w(m.px(KEYS_W)).gap(m.px(10.0));
    for r in 0..LETTER_ROWS {
        let mut line = row().w_full().gap(m.px(10.0));
        for k in r * KEY_COLS..(r + 1) * KEY_COLS {
            line = line.child(if k < LETTERS {
                key(k)
            } else {
                el().flex_basis(0.0).grow(1.0)
            });
        }
        grid = grid.child(line);
    }
    let mut wide = row().w_full().gap(m.px(10.0));
    for k in LETTERS..KEY_COUNT {
        wide = wide.child(key(k));
    }
    grid.child(wide).child(
        text("Finds your songs and the songs on your song sources as you type. Press ▶ to jump to the results.")
            .w(m.px(KEYS_W))
            .wrap()
            .mt(m.px(8.0))
            .font(body(m.px(16.0), 400.0))
            .color(tokens::text_4()),
    )
}
