//! The Library: the shelf of covers, the song's card and the row of actions, on the song stage frame. Px at 1920×1080.

use crate::app::EncoreApp;
use crate::backend::shelves::{sorts_for, CardDetail, Section, DEFAULT_SHELVES, DOWNLOADS_SHELF};
use crate::backend::{AppBackend, LibrarySongItem};
use crate::design::assets::AssetBank;
use crate::design::kit::{glyph_el, hint_el, icon, GlyphKind};
use crate::design::kit::{FocusRing, MouseEnter};
use crate::design::motion::{self, Tabs};
use crate::design::stage::StageMetrics;
use crate::design::stage::{stage_h, stage_w};
use crate::design::tokens::{
    self, body, card_color, display_tracked, hexa, ls, tnum, R_CARD, R_L, R_M, R_PILL,
};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::cover_lift::{CoverLift, ROOM};
use crate::screens::library_search::{self, Focus, Search};
use crate::screens::moves::Parts;
use crate::screens::store_card::{self, busy, percent, primary_of, Primary};
use crate::shell::{OverlayId, ScreenRoute, ShellAction, ShellTransition, TabRoute, ToastKind};
use encore_plugins::{DownloadJob, DownloadState, StoreSong};
use rune::{
    canvas, col, el, row, text, Color, Cursor, El, GesturePhase, LineCap, Shape, SurfaceFit, Tx,
};
use std::cell::RefCell;
use std::collections::HashMap;

/// Covers to a row (`CoverShelf` COLS).
pub const COLS: usize = 7;
const COL_GAP: f32 = 20.0;
const ROW_GAP: f32 = 26.0;
/// The body's width: the stage less its sides (96 + 96) and the card with its gap.
pub fn body_w() -> f32 {
    stage_w() - 192.0 - 496.0
}
/// The shelf window's inner height: main (1080 − 48 − 44 − 64 − 30 − 2·36) less the heading and its gap, with the
/// window's 14 px bottom bleed, less the 20 px CoverShelf leaves (`viewH`).
fn view_h() -> f32 {
    window_h() - 20.0
}
/// The shelf window with that bleed: the last row's artist needs it.
fn window_h() -> f32 {
    body_h() - 40.0 - 20.0 + BLEED
}
/// How far the shelf shows covers above and below its content.
const BLEED: f32 = 14.0;
/// The body under the bar and over the hints.
pub fn body_h() -> f32 {
    stage_h() - 48.0 - 44.0 - 64.0 - 30.0 - 72.0
}

fn tile_w() -> f32 {
    (body_w() - COL_GAP * (COLS as f32 - 1.0)) / COLS as f32
}
/// A tile's height: the cover, 10 gap, title (17 × 1.5), 2 gap, artist (15 × 1.5).
fn tile_h() -> f32 {
    tile_w() + 10.0 + 25.5 + 2.0 + 22.5
}
fn pitch() -> f32 {
    tile_h() + ROW_GAP
}

/// The Library's own state (LibraryView + LibraryScreen).
#[derive(Debug, Default)]
pub struct LibraryState {
    pub shelf: String,
    pub sort: String,
    /// The shelf's songs in order, as indices into `EncoreApp::songs`, and their ids.
    pub order: Vec<usize>,
    ids: Vec<String>,
    by_id: HashMap<String, usize>,
    pub sections: Vec<Section>,
    pub shelves: Vec<String>,
    pub idx: usize,
    /// The sort list is open, with its focused row (-1: none, the mouse).
    pub sort_menu: Option<i32>,
    /// The song menu is open, with its focused row.
    pub song_menu: Option<i32>,
    /// Where the song menu was opened with the pointer (window points).
    menu_at: Option<(f32, f32)>,
    /// The shelf's scroll, where it is and where it glides to (px at 1080p).
    pub scroll_y: f32,
    pub scroll_target: f32,
    /// When the focus last jumped or scrolled by rows: where it is shows large then.
    jumped_at: Option<f64>,
    /// When the wheel last turned.
    wheeled_at: Option<f64>,
    /// The card's song detail (lane notes, difficulty, best), loaded once per song.
    pub card: RefCell<Option<(String, CardDetail)>>,
    /// The song whose preview is playing and when it started (app time).
    pub preview: Option<(String, f64)>,
    /// The card song changed at this time; its preview starts once focus rests.
    pub focus_since: f64,
    /// What the card shows, to notice a change.
    card_key: String,
    pub search: Search,
    /// The search field had the keyboard on the last frame.
    field_on: bool,
    /// The focused source song's sample has been asked for.
    source_asked: bool,
    /// Every download job, as last reported.
    pub jobs: Vec<DownloadJob>,
    /// Songs that came in a moment ago, and when.
    fresh: HashMap<String, f64>,
    /// Pending rows that became songs.
    renamed: HashMap<String, String>,
    /// A new shelf slides in from this side (1 right, -1 left) since this time.
    enter: Option<(f32, motion::Start)>,
    /// The side the last shelf came from: it comes in from there again when search closes.
    enter_side: Option<f32>,
    /// The cover that is up, with the ring, and those on their way back.
    lift: CoverLift,
}

/// How long a song that just came in keeps its closing ring and brightening cover.
const FRESH_S: f64 = 1.2;
const ENTER_S: f64 = 0.34;
/// The letter or decade stays this long after the last jump.
const JUMP_SHOWS_S: f64 = 0.8;
/// About what the shelf shows at once.
const PAGE_ROWS: i32 = 3;
/// The wheel rests this long after its last turn.
const WHEEL_REST_S: f64 = 0.15;

/// What the card shows and the buttons act on.
pub enum Target {
    None,
    Song(usize),
    Source(StoreSong),
    Job(DownloadJob),
}

/// Encore's ease-out: cubic-bezier(0.2, 0.8, 0.2, 1).
pub fn ease_out(p: f32) -> f32 {
    if p <= 0.0 || p >= 1.0 {
        return p.clamp(0.0, 1.0);
    }
    let axis = |t: f32, a: f32, b: f32| {
        3.0 * (1.0 - t).powi(2) * t * a + 3.0 * (1.0 - t) * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..20 {
        let mid = (lo + hi) / 2.0;
        if axis(mid, 0.2, 0.2) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    axis((lo + hi) / 2.0, 0.8, 1.0)
}

impl LibraryState {
    /// The song that has the focus. None while a list lies over the shelf.
    pub fn spot(&self) -> Option<usize> {
        let list =
            self.sort_menu.is_some() || self.song_menu.is_some() || self.search.versions.is_some();
        (!list).then_some(self.idx)
    }

    pub fn new() -> Self {
        Self {
            shelf: "All songs".into(),
            sort: "Relevance".into(),
            ..Default::default()
        }
    }

    pub fn focused<'a>(&self, songs: &'a [LibrarySongItem]) -> Option<&'a LibrarySongItem> {
        self.order.get(self.idx).and_then(|&i| songs.get(i))
    }

    pub fn song<'a>(&self, songs: &'a [LibrarySongItem], id: &str) -> Option<&'a LibrarySongItem> {
        self.by_id.get(id).and_then(|&i| songs.get(i))
    }

    /// The last job for a source song.
    pub fn job_of_source(&self, key: &str) -> Option<&DownloadJob> {
        self.jobs.iter().rev().find(|j| j.song.key == key)
    }

    /// The job of a song on its way or failed; one the store hasn't listed yet waits.
    fn job_of(&self, s: &LibrarySongItem) -> Option<DownloadJob> {
        let id = s.job_id.as_ref()?;
        if let Some(j) = self.jobs.iter().find(|j| j.id == *id) {
            return (j.state != DownloadState::Done).then(|| j.clone());
        }
        s.pending.then(|| DownloadJob {
            id: id.clone(),
            song: StoreSong {
                key: s.id.clone(),
                source_id: String::new(),
                source_name: String::new(),
                title: s.title.clone(),
                artist: s.artist.clone(),
                cover: s.cover_path.clone(),
                color: s.accent_hex.clone(),
                genre: None,
                year: None,
                edition: None,
                golden_notes: None,
                languages: None,
                creator: None,
                rating: None,
                views: None,
                duet: None,
                duration_ms: None,
                has_video: None,
                has_preview: false,
                versions: Vec::new(),
                in_library: None,
                added_at: None,
            },
            result_id: String::new(),
            state: DownloadState::Waiting,
            step: String::new(),
            fraction: None,
            message: None,
            warnings: Vec::new(),
            song_id: None,
        })
    }

    pub fn target(&self, songs: &[LibrarySongItem], searching: bool) -> Target {
        if searching {
            if let Some(s) = self.search.focused_source() {
                return Target::Source(s.clone());
            }
            return self
                .search
                .focused_lib()
                .and_then(|id| self.by_id.get(id))
                .map_or(Target::None, |&i| Target::Song(i));
        }
        let Some(s) = self.focused(songs) else {
            return Target::None;
        };
        match self.job_of(s) {
            Some(j) => Target::Job(j),
            None if s.pending => Target::None,
            None => Target::Song(self.order[self.idx]),
        }
    }

    pub fn close_menu(&mut self) {
        self.song_menu = None;
        self.menu_at = None;
    }

    /// Closes the sort list and the song menu. Tells whether one was open.
    fn close_lists(&mut self) -> bool {
        let open = self.sort_menu.is_some() || self.song_menu.is_some();
        self.sort_menu = None;
        self.close_menu();
        open
    }

    pub fn open_menu_at(&mut self, at: (f32, f32)) {
        self.song_menu = Some(-1);
        self.menu_at = Some(at);
    }

    /// Reloads the shelf (`load` in LibraryScreen), keeping the focused song when it is still on it.
    pub fn refresh(&mut self, backend: &AppBackend, songs: &[LibrarySongItem]) {
        let keep = self
            .ids
            .get(self.idx)
            .map(|id| self.renamed.get(id).unwrap_or(id).clone());
        self.load(backend, songs, keep);
    }

    fn load(&mut self, backend: &AppBackend, songs: &[LibrarySongItem], keep: Option<String>) {
        let downloads = self.jobs.iter().any(|j| j.state != DownloadState::Done);
        if self.shelf.is_empty() || (self.shelf == DOWNLOADS_SHELF && !downloads) {
            self.shelf = "All songs".into();
        }
        if self.sort.is_empty() {
            self.sort = "Relevance".into();
        }
        self.by_id = songs
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id.clone(), i))
            .collect();
        let ids = backend.shelf_song_ids(&self.shelf, &self.sort, None);
        self.order = match ids {
            Some(ids) => ids
                .iter()
                .filter_map(|id| self.by_id.get(id).copied())
                .collect(),
            None => fallback_order(songs, &self.shelf, &self.sort),
        };
        self.ids = self.order.iter().map(|&i| songs[i].id.clone()).collect();
        self.sections = backend.shelf_sections(&self.shelf, &self.sort);
        if self.sections.len() == 1 {
            // Nowhere to jump to
            self.sections.clear();
        }
        let counts = backend.shelf_counts();
        self.shelves = DEFAULT_SHELVES
            .iter()
            .filter(|s| {
                counts.is_empty()
                    || **s == "All songs"
                    || **s == "Favorites"
                    || **s == self.shelf
                    || counts.iter().any(|(l, c)| l == *s && *c > 0)
            })
            .map(|s| s.to_string())
            .collect();
        if downloads {
            self.shelves.push(DOWNLOADS_SHELF.into());
        }
        // A focused song that left leaves its place to the one now there.
        self.idx = keep
            .and_then(|id| self.ids.iter().position(|x| *x == id))
            .unwrap_or(self.idx)
            .min(self.order.len().saturating_sub(1));
        self.scroll_target = target_for(self.idx, self.order.len());
        self.scroll_y = self.scroll_target;
        if self.search.active {
            self.search.find_own(backend, songs);
        }
    }

    fn set_index(&mut self, k: usize) {
        if k != self.idx {
            self.idx = k;
            self.close_menu();
        }
        self.scroll_target = target_for(self.idx, self.order.len());
    }

    /// The letter, decade or time of the focused song, in a sort that has them.
    fn section(&self) -> Option<&Section> {
        let has = |s: &&Section| (s.offset..s.offset + s.count).contains(&self.idx);
        self.sections.iter().find(has)
    }

    fn jumping(&self, now: f64) -> bool {
        self.jumped_at.is_some_and(|at| now - at < JUMP_SHOWS_S)
    }

    /// Moves the focus `rows` down, in its column. A last row that ends before it has its last song.
    fn go_rows(&mut self, rows: i32) {
        let Some(last) = self.order.len().checked_sub(1) else {
            return;
        };
        let row = (self.idx / COLS) as i32;
        let to = row.saturating_add(rows).clamp(0, (last / COLS) as i32);
        if to != row {
            self.set_index((to as usize * COLS + self.idx % COLS).min(last));
        }
    }

    /// Focus by the pointer: the shelf stays where it is, or for a click moves only as far as needed.
    fn point_at(&mut self, k: usize, clicked: bool) {
        if k != self.idx {
            self.idx = k;
            self.close_menu();
        }
        if clicked {
            let p = pitch();
            let top = (k / COLS) as f32 * p;
            let bottom = top + p - ROW_GAP;
            if top < self.scroll_target {
                self.scroll_target = top;
            } else if bottom > self.scroll_target + view_h() {
                self.scroll_target = bottom - view_h();
            }
        }
    }

    /// The wheel turned by `dy`, down the shelf below 0. A trackpad (`precise`) moves smoothly by itself, and gliding
    /// after it would lag; a wheel's steps are glided over.
    /// Tells whether there was further to go.
    pub fn wheel(&mut self, dy: f32, precise: bool, now: f64) -> bool {
        let to = (self.scroll_target - dy).clamp(0.0, self.max_scroll());
        if to == self.scroll_target {
            return false;
        }
        self.wheeled_at = Some(now);
        self.scroll_target = to;
        if precise {
            self.scroll_y = to;
        }
        true
    }

    /// The wheel moves the shelf. The songs that pass under the mouse don't take the focus then: each would load its card.
    fn wheeling(&self, now: f64) -> bool {
        self.wheeled_at.is_some_and(|at| now - at < WHEEL_REST_S)
    }

    /// The song at `x` and `y` of the shelf's content, and where on its cover that is (-1 to 1 from the middle, or further
    /// off). Its title is its own as well, and the gap around it: half, or all for the cover that is up and reaches out there.
    fn song_at(&self, x: f32, y: f32) -> Option<(usize, [f32; 2])> {
        let (w, p) = (tile_w(), pitch());
        let cell = |at: f32, size: f32, gap: f32| ((at + gap / 2.0) / size).floor().max(0.0);
        let up = [(self.idx % COLS) as f32, (self.idx / COLS) as f32];
        let (dx, dy) = (x - up[0] * (w + COL_GAP), y - up[1] * p);
        let on_up = (-COL_GAP..w + COL_GAP).contains(&dx) && (-ROW_GAP..p).contains(&dy);
        let [across, down] = if on_up {
            up
        } else {
            [
                cell(x, w + COL_GAP, COL_GAP).min(COLS as f32 - 1.0),
                cell(y, p, ROW_GAP),
            ]
        };
        let k = down as usize * COLS + across as usize;
        let from_middle = |at: f32| at / w * 2.0 - 1.0;
        let on = [
            from_middle(x - across * (w + COL_GAP)),
            from_middle(y - down * p),
        ];
        (k < self.order.len()).then_some((k, on))
    }

    fn max_scroll(&self) -> f32 {
        let rows = self.order.len().div_ceil(COLS);
        (rows as f32 * pitch() - ROW_GAP - view_h()).max(0.0)
    }

    /// Advances the shelf's glide (CoverShelf GLIDE: a fifth of the way each frame). True while it moves.
    pub fn tick(&mut self, dt: f64, still: bool) -> bool {
        if still || (self.scroll_target - self.scroll_y).abs() < 0.5 {
            let moved = self.scroll_y != self.scroll_target;
            self.scroll_y = self.scroll_target;
            return moved;
        }
        let k = 1.0 - 0.8f32.powf((dt as f32 * 60.0).max(0.0));
        self.scroll_y += (self.scroll_target - self.scroll_y) * k;
        true
    }

    /// The jobs changed: the ones that have just failed, and whether the shelf's songs changed with them.
    pub fn set_jobs(&mut self, jobs: Vec<DownloadJob>) -> (Vec<DownloadJob>, bool) {
        let shape = |v: &[DownloadJob]| -> Vec<(String, DownloadState)> {
            v.iter()
                .map(|j| {
                    (
                        j.id.clone(),
                        if j.state == DownloadState::Running {
                            DownloadState::Waiting
                        } else {
                            j.state
                        },
                    )
                })
                .collect()
        };
        let failed = jobs
            .iter()
            .filter(|j| j.state == DownloadState::Failed)
            .filter(|j| {
                !self
                    .jobs
                    .iter()
                    .any(|o| o.id == j.id && o.state == DownloadState::Failed)
            })
            .cloned()
            .collect();
        let changed = shape(&self.jobs) != shape(&jobs);
        self.jobs = jobs;
        (failed, changed)
    }

    /// A download became a song: focus on its pending row moves to it.
    pub fn song_added(&mut self, pending: String, id: String, now: f64) {
        self.renamed.insert(pending, id.clone());
        self.fresh.insert(id, now);
    }
}

/// Search is open over the shelf.
pub fn searching(app: &EncoreApp) -> bool {
    matches!(app.shell.route, ScreenRoute::Library { .. })
        && app.shell.overlays.contains(&OverlayId::Search)
}

/// The search field takes the keyboard: letters type instead of acting.
pub fn field_wanted(app: &EncoreApp) -> bool {
    searching(app)
        && app.input.glyph_is_key()
        && matches!(app.library.search.focus, Focus::Keys(_))
        && app.library.search.versions.is_none()
        && app.library.song_menu.is_none()
        && app.dialog.is_none()
}

/// A pad or key move brings the focused row second from the top (CoverShelf).
fn target_for(idx: usize, total: usize) -> f32 {
    let rows = total.div_ceil(COLS);
    let max_y = (rows as f32 * pitch() - ROW_GAP - view_h()).max(0.0);
    (((idx / COLS) as f32 - 1.0).max(0.0) * pitch()).min(max_y)
}

/// Without a store (seed data): the shelf filtered and sorted in memory.
fn fallback_order(songs: &[LibrarySongItem], shelf: &str, sort: &str) -> Vec<usize> {
    let mut v: Vec<usize> = (0..songs.len())
        .filter(|&i| match shelf {
            "Favorites" => songs[i].favorite,
            "Duets" => songs[i].is_duet,
            "Recently played" => songs[i].plays > 0,
            "Never sung" => songs[i].plays == 0 && songs[i].best_score.is_none(),
            _ => true,
        })
        .collect();
    let key = |i: &usize| {
        (
            songs[*i].title.to_lowercase(),
            songs[*i].artist.to_lowercase(),
        )
    };
    match sort {
        "Artist A–Z" => v.sort_by_key(|i| {
            (
                songs[*i].artist.to_lowercase(),
                songs[*i].title.to_lowercase(),
            )
        }),
        "Newest first" => v.sort_by(|a, b| {
            songs[*b]
                .year
                .cmp(&songs[*a].year)
                .then(key(a).cmp(&key(b)))
        }),
        "Oldest first" => v.sort_by(|a, b| {
            songs[*a]
                .year
                .cmp(&songs[*b].year)
                .then(key(a).cmp(&key(b)))
        }),
        _ => v.sort_by_key(key),
    }
    v
}

/// The Library's input (LibraryView `useAction`s). Returns true when it handled the action.
pub fn handle(app: &mut EncoreApp, action: SemanticAction) -> bool {
    // Versions hold the input while open.
    if let Some((song, at)) = &mut app.library.search.versions {
        match action {
            SemanticAction::Move(Direction::Up) => *at = at.saturating_sub(1),
            SemanticAction::Move(Direction::Down) => {
                *at = (*at + 1).min(song.versions.len().saturating_sub(1))
            }
            SemanticAction::Confirm => {
                let i = *at;
                pick_version(app, i);
            }
            SemanticAction::Back => app.library.search.versions = None,
            _ => {}
        }
        return true;
    }
    // The sort list holds the input while open (DropdownMenu, toggle "options").
    if let Some(at) = app.library.sort_menu {
        let sorts = sorts_for(&app.library.shelf);
        let selected = sorts
            .iter()
            .position(|s| *s == app.library.sort)
            .unwrap_or(0) as i32;
        let n = sorts.len() as i32;
        let step = |d: i32| {
            if at >= 0 {
                (at + d).clamp(0, n - 1)
            } else {
                selected
            }
        };
        match action {
            SemanticAction::Move(Direction::Up) => app.library.sort_menu = Some(step(-1)),
            SemanticAction::Move(Direction::Down) => app.library.sort_menu = Some(step(1)),
            SemanticAction::Confirm if at >= 0 => pick_sort(app, at as usize),
            SemanticAction::Back | SemanticAction::Options => app.library.sort_menu = None,
            _ => {}
        }
        return true;
    }
    if let Some(at) = app.library.song_menu {
        match action {
            SemanticAction::Move(Direction::Up) => app.library.song_menu = Some((at - 1).max(0)),
            SemanticAction::Move(Direction::Down) => app.library.song_menu = Some((at + 1).min(1)),
            SemanticAction::Confirm if at >= 0 => pick_song_menu(app, at as usize),
            SemanticAction::Back | SemanticAction::Menu => app.library.close_menu(),
            _ => {}
        }
        return true;
    }
    if searching(app) {
        return handle_search(app, action);
    }
    let total = app.library.order.len();
    let at = app.library.idx;
    let downloads = app.library.shelf == DOWNLOADS_SHELF;
    match action {
        SemanticAction::Move(dir) => {
            // A swipe or the stick stops at the end of the row, as on a TV remote; the D-pad and keys run on to the next one
            let ends = match dir {
                Direction::Left => at.is_multiple_of(COLS),
                Direction::Right => at % COLS == COLS - 1,
                _ => false,
            };
            let next = match dir {
                _ if ends && app.input.swiping => None,
                Direction::Left if at > 0 => Some(at - 1),
                Direction::Right if at + 1 < total => Some(at + 1),
                Direction::Up if at >= COLS => Some(at - COLS),
                Direction::Down if at + COLS < total => Some(at + COLS),
                _ => None,
            };
            if let Some(k) = next {
                app.library.set_index(k);
            }
        }
        SemanticAction::Confirm => act_on_card(app),
        SemanticAction::Secondary => match app.library.target(&app.songs, false) {
            Target::Job(j) if j.state == DownloadState::Failed => {
                app.backend.remove_download_live(j.id)
            }
            Target::Song(_) => toggle_favorite(app),
            _ => {}
        },
        SemanticAction::Search => open_search(app),
        SemanticAction::Prev => {
            let i = app
                .library
                .shelves
                .iter()
                .position(|s| *s == app.library.shelf)
                .unwrap_or(0);
            if i > 0 {
                let s = app.library.shelves[i - 1].clone();
                select_shelf(app, s);
            } else {
                open_search(app);
            }
        }
        SemanticAction::Next => {
            let i = app
                .library
                .shelves
                .iter()
                .position(|s| *s == app.library.shelf)
                .unwrap_or(0);
            if i + 1 < app.library.shelves.len() {
                let s = app.library.shelves[i + 1].clone();
                select_shelf(app, s);
            }
        }
        SemanticAction::Options if !downloads => {
            let sorts = sorts_for(&app.library.shelf);
            let sel = sorts
                .iter()
                .position(|s| *s == app.library.sort)
                .unwrap_or(0) as i32;
            app.library.sort_menu = Some(if app.input.show_focus_ring() { sel } else { -1 });
        }
        SemanticAction::Menu => open_song_menu(app),
        SemanticAction::Random if !downloads => {
            let cur = app.library.focused(&app.songs).map(|s| s.id.clone());
            if let Some(k) = app.backend.random_position(
                &app.library.shelf,
                &app.library.sort,
                cur.as_deref(),
                total,
            ) {
                app.library.set_index(k);
            }
        }
        SemanticAction::Scroll(rows) => {
            app.library.jumped_at = Some(app.last_t);
            app.library.go_rows(rows);
        }
        SemanticAction::JumpPrev | SemanticAction::JumpNext if !downloads => {
            let d: i32 = if action == SemanticAction::JumpPrev {
                -1
            } else {
                1
            };
            app.library.jumped_at = Some(app.last_t);
            let secs = &app.library.sections;
            if secs.is_empty() {
                // No letters in this order: a page
                app.library.go_rows(d * PAGE_ROWS);
            } else if let Some(cur) = secs
                .iter()
                .position(|s| at >= s.offset && at < s.offset + s.count)
            {
                let t = cur as i32 + d;
                if t >= 0 && (t as usize) < secs.len() {
                    let off = secs[t as usize].offset;
                    app.library.set_index(off);
                }
            }
        }
        _ => return false,
    }
    true
}

fn handle_search(app: &mut EncoreApp, action: SemanticAction) -> bool {
    // On the keyboard, search is a text field to type in; on a pad, an on-screen letter grid.
    let typing = app.input.glyph_is_key();
    let key = match app.library.search.focus {
        Focus::Keys(k) => Some(k),
        Focus::Row(_) => None,
    };
    match action {
        SemanticAction::Move(Direction::Up) if typing => library_search::move_typing(app, false),
        SemanticAction::Move(Direction::Down) if typing => library_search::move_typing(app, true),
        SemanticAction::Move(_) if typing => {}
        SemanticAction::Move(dir) => library_search::move_pad(app, dir),
        SemanticAction::Confirm => match key {
            Some(k) if !typing => library_search::press_key(app, k),
            Some(_) => {
                // Enter in the field sings the first of your songs
                if let Some(id) = app.library.search.lib.first().cloned() {
                    app.library.search.focus = Focus::Row(library_search::RowId::Lib(id));
                    pick_focused_result(app);
                }
            }
            None => pick_focused_result(app),
        },
        SemanticAction::Secondary => match key {
            Some(_) if !typing => library_search::press_key(app, library_search::LETTERS + 1),
            Some(_) => {}
            None if app.library.search.focused_source().is_some() => open_versions(app),
            None => toggle_favorite(app),
        },
        SemanticAction::Search if !typing => {
            library_search::press_key(app, library_search::LETTERS)
        }
        SemanticAction::Next if !typing => close_search(app),
        SemanticAction::Back => close_search(app),
        SemanticAction::Menu => open_song_menu(app),
        _ => {}
    }
    true
}

fn open_song_menu(app: &mut EncoreApp) {
    let search = searching(app);
    if matches!(app.library.target(&app.songs, search), Target::Song(_)) {
        app.library.close_menu();
        app.library.song_menu = Some(if app.input.show_focus_ring() { 0 } else { -1 });
    }
}

pub fn open_search(app: &mut EncoreApp) {
    if !searching(app) {
        app.dispatch(ShellAction::PushOverlay(OverlayId::Search));
        library_search::open(app);
    }
}

pub fn close_search(app: &mut EncoreApp) {
    if searching(app) {
        app.library.close_menu();
        app.library.enter = app
            .library
            .enter_side
            .map(|side| (side, motion::Start::default()));
        app.dispatch(ShellAction::PopOverlay);
    }
}

pub fn open_downloads(app: &mut EncoreApp) {
    close_search(app);
    if app.library.shelf != DOWNLOADS_SHELF
        && app.library.shelves.iter().any(|s| s == DOWNLOADS_SHELF)
    {
        select_shelf(app, DOWNLOADS_SHELF.into());
    }
}

/// The versions of the focused source song, when it has more than one and isn't on its way.
pub fn open_versions(app: &mut EncoreApp) {
    let lib = &mut app.library;
    if let Some(s) = lib.search.focused_source().cloned() {
        if s.versions.len() > 1 && lib.job_of_source(&s.key).is_none() {
            lib.search.versions = Some((s, 0));
        }
    }
}

pub fn close_versions(app: &mut EncoreApp) {
    app.library.search.versions = None;
}

pub fn pick_version(app: &mut EncoreApp, i: usize) {
    if let Some((song, _)) = app.library.search.versions.take() {
        if let Some(v) = song.versions.get(i) {
            app.backend
                .queue_download_live(song.source_id.clone(), v.result_id.clone());
        }
    }
}

/// A on a search result sings yours; on a source's it gets it, cancels it, tries it again, or sings it once it is in.
pub fn pick_focused_result(app: &mut EncoreApp) {
    act_on_card(app);
}

/// The card's big button.
pub fn act_on_card(app: &mut EncoreApp) {
    let search = searching(app);
    match app.library.target(&app.songs, search) {
        Target::None => {}
        Target::Song(i) => {
            let id = app.songs[i].id.clone();
            sing(app, &id);
        }
        Target::Job(j) => act_on_job(app, &j),
        Target::Source(s) => match app.library.job_of_source(&s.key).cloned() {
            Some(j) if j.state == DownloadState::Done => {
                if let Some(id) = &j.song_id {
                    sing(app, id);
                }
            }
            Some(j) => act_on_job(app, &j),
            None => {
                let result = s
                    .versions
                    .first()
                    .map(|v| v.result_id.clone())
                    .unwrap_or(s.key);
                app.backend.queue_download_live(s.source_id, result);
            }
        },
    }
}

fn act_on_job(app: &mut EncoreApp, j: &DownloadJob) {
    match j.state {
        DownloadState::Waiting | DownloadState::Running => {
            app.backend.cancel_download_live(j.id.clone())
        }
        DownloadState::Failed => app.backend.retry_download_live(j.id.clone()),
        DownloadState::Done => {}
    }
}

/// Opens Get Ready; an open search stays behind it.
fn sing(app: &mut EncoreApp, id: &str) {
    let Some(song) = app.library.song(&app.songs, id).cloned() else {
        return;
    };
    if song.broken {
        app.push_toast(
            "This song cannot be played: broken or missing files",
            ToastKind::Error,
        );
        return;
    }
    app.active_song_id = song.id.clone();
    app.get_ready.duet = song.is_duet;
    app.dispatch(ShellAction::Navigate(ShellTransition::OpenGetReady {
        song_id: song.id,
        from: None,
    }));
}

fn select_shelf(app: &mut EncoreApp, shelf: String) {
    let place = |lib: &LibraryState, s: &str| lib.shelves.iter().position(|x| x == s);
    if shelf != app.library.shelf {
        let right = place(&app.library, &shelf) >= place(&app.library, &app.library.shelf);
        let side = if right { 1.0 } else { -1.0 };
        app.library.enter = Some((side, motion::Start::default()));
        app.library.enter_side = Some(side);
        app.library.idx = 0;
    }
    app.library.close_menu();
    app.library.shelf = shelf;
    let lib = &mut app.library;
    if lib.shelf == "Recently played" && lib.sort == "Relevance" {
        lib.sort = "Last played".into();
    } else if !sorts_for(&lib.shelf).contains(&lib.sort.as_str()) {
        lib.sort = "Relevance".into();
    }
    app.library.load(&app.backend, &app.songs, None);
}

fn pick_sort(app: &mut EncoreApp, i: usize) {
    app.library.sort_menu = None;
    if let Some(s) = sorts_for(&app.library.shelf).get(i) {
        if *s != app.library.sort {
            app.library.sort = s.to_string();
            app.library.idx = 0;
            app.library.load(&app.backend, &app.songs, None);
        }
    }
}

fn pick_song_menu(app: &mut EncoreApp, i: usize) {
    app.library.close_menu();
    let search = searching(app);
    let Target::Song(k) = app.library.target(&app.songs, search) else {
        return;
    };
    if i == 0 {
        toggle_favorite(app);
        return;
    }
    let s = &app.songs[k];
    let (id, title) = (s.id.clone(), s.title.clone());
    let question = format!(
        "Delete “{title}” by {}? Its files go to the Trash.",
        s.artist
    );
    crate::design::dialog::confirm(app, question, "Delete", move |app| {
        if app.backend.delete_song(&id) {
            app.push_toast(format!("Deleted “{title}”"), ToastKind::Info);
            app.reload_songs();
        } else {
            app.push_toast("Could not delete this song", ToastKind::Error);
        }
    });
}

pub fn toggle_favorite(app: &mut EncoreApp) {
    let search = searching(app);
    let Target::Song(i) = app.library.target(&app.songs, search) else {
        return;
    };
    let song = &mut app.songs[i];
    song.favorite = !song.favorite;
    app.backend.set_favorite(&song.id, song.favorite);
    if app.library.shelf == "Favorites" {
        app.library.refresh(&app.backend, &app.songs);
    }
}

/// The covers follow the focus, and the thumb on a pad's trackpad or stick. Returns whether frames must keep coming.
pub fn lift(app: &mut EncoreApp, still: bool) -> bool {
    let shown = !searching(app);
    let listens = app.on_shelf();
    let lib = &mut app.library;
    let place = [
        (lib.idx % COLS) as f32 * (tile_w() + COL_GAP),
        (lib.idx / COLS) as f32 * pitch(),
    ];
    let song = lib.ids.get(lib.idx).filter(|_| shown);
    let focused = song.map(|id| (id.as_str(), place));
    lib.lift.follow(
        &app.input.touch,
        listens,
        [&lib.shelf, &lib.sort],
        focused,
        app.last_t,
        still,
    )
}

/// The Library's clock: search, the card's preview, the slides. Returns whether frames must keep coming.
pub fn poll(app: &mut EncoreApp, still: bool, tx: &mut Tx) -> bool {
    let now = app.last_t;
    let mut moving = library_search::poll(app);
    let search = searching(app);

    // The field has the keyboard while focus is in it; on a result, keys reach the app.
    let wanted = field_wanted(app);
    if wanted != app.library.field_on {
        app.library.field_on = wanted;
        if wanted {
            tx.focus(library_search::FIELD, false);
        } else {
            tx.blur();
        }
        moving = true;
    }

    if app.library.jumped_at.is_some() {
        // Once more after its time, without the label
        moving = true;
        if !app.library.jumping(now) {
            app.library.jumped_at = None;
        }
    }
    app.library.fresh.retain(|_, t| now - *t < FRESH_S);
    if app
        .library
        .enter
        .as_ref()
        .is_some_and(|(_, t)| still || t.over(now, ENTER_S))
    {
        app.library.enter = None;
    }
    let waiting = app
        .library
        .jobs
        .iter()
        .any(|j| j.state == DownloadState::Waiting);
    moving |= !app.library.fresh.is_empty() || app.library.enter.is_some() || (waiting && !still);

    let target = app.library.target(&app.songs, search);
    let key = match &target {
        Target::Song(i) => format!("lib:{}", app.songs[*i].id),
        Target::Source(s) => format!("src:{}", s.key),
        _ => String::new(),
    };
    if key != app.library.card_key {
        app.library.card_key = key;
        app.library.focus_since = now;
        app.library.source_asked = false;
        let was_source = app.library.search.previewing.take().is_some();
        if was_source || (app.library.preview.is_some() && !matches!(target, Target::Song(_))) {
            app.library.preview = None;
            app.backend.preview_stop();
        }
    }
    // A preview starts once focus has rested 150 ms (PREVIEW_DEBOUNCE_MS).
    let rested = now - app.library.focus_since >= 0.15;
    match target {
        Target::Song(i) => {
            let song = &app.songs[i];
            if !app
                .library
                .preview
                .as_ref()
                .is_some_and(|(id, _)| *id == song.id)
            {
                if rested {
                    app.backend.preview_from(song, song.preview_start_ms);
                    app.library.preview = Some((song.id.clone(), now));
                }
                moving = true;
            }
            // The preview lane runs on with the preview.
            moving |= !still;
        }
        Target::Source(s) if s.has_preview && !app.library.source_asked => {
            if rested {
                app.library.source_asked = true;
                let result = s
                    .versions
                    .first()
                    .map(|v| v.result_id.clone())
                    .unwrap_or_else(|| s.key.clone());
                app.backend.store_preview_live(s.key, s.source_id, result);
            } else {
                moving = true;
            }
        }
        _ => {}
    }
    moving
}

/// A source song's sample plays: the card says so, or it stops when focus has moved on.
pub fn on_source_preview(app: &mut EncoreApp, key: String) {
    if app.library.card_key == format!("src:{key}") {
        app.library.search.previewing = Some(key);
    } else if app.library.preview.is_none() {
        app.backend.preview_stop();
    }
}

fn sort_icon(m: StageMetrics, color: Color) -> El {
    canvas(Shape::new().view_box(14.0, 12.0).stroke_svg(
        "M1 1h12M1 6h8M1 11h4",
        m.px(2.0),
        LineCap::Round,
        color,
    ))
    .size(m.px(14.0), m.px(12.0))
}

pub fn search_icon(m: StageMetrics, size: f32, color: Color) -> El {
    canvas(Shape::new().view_box(24.0, 24.0).stroke_svg(
        "M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13z M15.5 15.5l5 5",
        m.px(2.4 * size / 24.0),
        LineCap::Round,
        color,
    ))
    .size(m.px(size), m.px(size))
}

fn heart_icon(m: StageMetrics, filled: bool, color: Color, size: f32) -> El {
    let d = "M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z";
    let mut s = Shape::new().view_box(24.0, 24.0);
    if filled {
        s = s.fill_svg(d, color);
    }
    s = s.stroke_svg(d, m.px(2.0), LineCap::Round, color);
    canvas(s).size(m.px(size), m.px(size))
}

/// The heart of the song `id`: it pops as the song becomes a favorite, and only fades when it no longer is one.
fn heart(m: StageMetrics, id: &str, on: bool, color: Color, size: f32) -> El {
    let full = motion::fading(
        heart_icon(m, true, color, size).key(format!("heart:{id}")),
        if on { 1.0 } else { 0.0 },
    );
    let heart = el()
        .key("heart")
        .child(heart_icon(m, false, color, size))
        .child(full.absolute(0.0, 0.0));
    motion::popping(heart, &format!("fav:{id}"), on)
}

fn chevron(m: StageMetrics, up: bool, color: Color) -> El {
    let d = if up { "M6 15l6-6 6 6" } else { "M6 9l6 6 6-6" };
    canvas(
        Shape::new()
            .view_box(24.0, 24.0)
            .stroke_svg(d, m.px(1.8), LineCap::Round, color),
    )
    .size(m.px(18.0), m.px(18.0))
}

fn check_icon(m: StageMetrics, color: Color) -> El {
    canvas(Shape::new().view_box(24.0, 24.0).stroke_svg(
        "M5 12l5 5 9-10",
        m.px(1.8),
        LineCap::Round,
        color,
    ))
    .size(m.px(18.0), m.px(18.0))
}

/// A list of options, the chosen one checked, the focused one ivory.
fn dropdown(
    m: StageMetrics,
    label: Option<&str>,
    options: &[String],
    selected: i32,
    at: i32,
    on_pick: fn(&mut EncoreApp, usize),
    on_hover: fn(&mut EncoreApp, i32),
) -> El {
    let mut list = col()
        .min_w(m.px(240.0))
        .padding(m.px(8.0))
        .radius(m.px(R_L))
        .fill(tokens::raised())
        .border(m.px(1.0), tokens::rule())
        .drop_shadow(0.0, m.px(24.0), m.px(50.0), hexa("#000000", 0.55))
        .gap(m.px(2.0));
    if let Some(l) = label {
        list = list.child(
            el().pt(m.px(8.0)).px(m.px(14.0)).pb(m.px(6.0)).child(
                text(l.to_uppercase())
                    .font(ls(body(m.px(13.0), 600.0), 0.06))
                    .color(tokens::text_4())
                    .nowrap(),
            ),
        );
    }
    for (i, o) in options.iter().enumerate() {
        let i32_ = i as i32;
        let focus = i32_ == at;
        let on = i32_ == selected;
        let fg = if focus {
            tokens::ink()
        } else if on {
            tokens::ivory()
        } else {
            tokens::text_2()
        };
        let mut item = row()
            .key(format!("dd_{label:?}_{i}"))
            .h(m.px(44.0))
            .px(m.px(14.0))
            .radius(m.px(R_M))
            .gap(m.px(16.0))
            .justify_between()
            .center_y()
            .cursor(Cursor::Pointer)
            .on_mouse_enter(move |s: &mut EncoreApp| on_hover(s, i32_))
            .on_press(move |s: &mut EncoreApp| on_pick(s, i))
            .child(
                text(o)
                    .font(body(m.px(17.0), if on { 600.0 } else { 400.0 }))
                    .color(fg)
                    .nowrap(),
            );
        if focus {
            item = item.fill(tokens::ivory());
        }
        if on {
            item = item.child(check_icon(m, fg));
        }
        list = list.child(item);
    }
    motion::enter(m, list.key("dropdown"), (0.0, -6.0), 0.16, motion::EASE_OUT)
}

/// The card's preview lane (`PreviewLane`): the notes around the preview's start past a playhead at 36 %, the ones
/// behind it ink and the ones ahead faint.
fn preview_lane(m: StageMetrics, notes: &[(f64, f64, i32)], start_ms: f64, pos_ms: f64) -> El {
    const WINDOW_MS: f64 = 10_000.0;
    const PLAYHEAD: f32 = 0.36;
    const FIT_MS: f64 = 40_000.0;
    let w = 392.0f32;
    let h = 52.0f32;
    let bar = 7.0f32;
    let px_per_ms = w as f64 / WINDOW_MS;
    let ph = w * PLAYHEAD;
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for n in notes {
        if n.1 > start_ms - WINDOW_MS && n.0 < start_ms + FIT_MS {
            lo = lo.min(n.2 as f64);
            hi = hi.max(n.2 as f64);
        }
    }
    let (lo, hi) = if lo.is_finite() {
        let pad = (8.0 - (hi - lo)).max(0.0) / 2.0;
        (lo - pad, hi + pad)
    } else {
        (58.0, 66.0)
    };
    let usable = h - bar - 12.0;
    let shift = ph as f64 - (pos_ms - start_ms) * px_per_ms;
    let mut lane = el()
        .w_full()
        .h(m.px(h))
        .radius(m.px(R_M))
        .fill(tokens::on_song_veil())
        .clip_rounded(m.px(R_M))
        .motion(rune::Spring::NONE);
    let ahead = hexa(tokens::INK_HEX, 0.32);
    // Keyed, so a note that leaves doesn't hand its color to the next one.
    for (i, n) in notes.iter().enumerate() {
        let x0 = (n.0 - start_ms) * px_per_ms + shift;
        let bw = ((n.1 - n.0) * px_per_ms).max(4.0);
        let x1 = x0 + bw;
        if x1 < 0.0 || x0 > w as f64 {
            continue;
        }
        let p = (n.2 as f64).clamp(lo, hi);
        let top = 6.0 + (1.0 - (p - lo) / (hi - lo)) as f32 * usable;
        let ph64 = ph as f64;
        // Each side of the playhead is a copy of the notes clipped to it.
        if x0 < ph64 {
            let e = x1.min(ph64);
            lane = lane.child(
                el().key(format!("past_{i}"))
                    .size(m.px((e - x0) as f32), m.px(bar))
                    .radius(m.px(4.0))
                    .fill(tokens::ink())
                    .absolute(m.px(x0 as f32), m.px(top)),
            );
        }
        if x1 > ph64 {
            let s = x0.max(ph64);
            lane = lane.child(
                el().key(format!("next_{i}"))
                    .size(m.px((x1 - s) as f32), m.px(bar))
                    .radius(m.px(4.0))
                    .fill(ahead)
                    .absolute(m.px(s as f32), m.px(top)),
            );
        }
    }
    lane.child(
        el().key("playhead")
            .size(m.px(3.0), m.px(h))
            .fill(tokens::ink())
            .absolute(m.px(ph - 1.0), 0.0),
    )
}

#[allow(clippy::too_many_arguments)]
fn song_card(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    song: Option<&LibrarySongItem>,
    detail: Option<&CardDetail>,
    previewing: bool,
    takes: bool,
    pos_ms: f64,
    now: f64,
) -> El {
    let card_w = m.px(440.0);
    let Some(s) = song else {
        return el()
            .w(card_w)
            .h_full()
            .radius(m.px(R_CARD))
            .fill(tokens::raised());
    };
    let bg = card_color(Some(&s.accent_hex));
    let ink = tokens::ink();
    let cover_px = s.cover_path.as_deref().and_then(|p| assets.load_cover(p));

    let mut cover = el().size(m.px(392.0), m.px(392.0));
    cover = cover.child(if let Some(px) = cover_px.as_ref() {
        el().size(m.px(392.0), m.px(392.0))
            .radius(m.px(R_L))
            .clip_rounded(m.px(R_L))
            .fill(tokens::on_song_veil())
            .pixels_fit(px, SurfaceFit::Fill)
    } else {
        el().size(m.px(392.0), m.px(392.0))
            .radius(m.px(R_L))
            .fill(tokens::on_song_veil())
    });
    if previewing {
        cover = cover.child(previewing_pill(m, bg, "Previewing chorus", now));
    }

    let parts: Vec<String> = [s.genre.clone(), s.year.clone(), s.duration_label.clone()]
        .into_iter()
        .filter(|p| !p.is_empty() && p != "0")
        .collect();
    let meta = meta_line(m, &parts);
    let title = text(&s.title)
        .font(tokens::lh(display_tracked(m.px(48.0), 800.0, -0.035), 1.04))
        .color(ink)
        .nowrap();
    let artist = text(&s.artist)
        .font(display_tracked(m.px(24.0), 500.0, 0.0))
        .color(ink)
        .nowrap();

    let lane = preview_lane(
        m,
        detail.map(|d| d.notes.as_slice()).unwrap_or(&[]),
        s.preview_start_ms,
        pos_ms,
    );

    let difficulty = detail.map(|d| d.difficulty).unwrap_or(0);
    let mut dots = row().gap(m.px(5.0)).center_y().h(m.px(22.0));
    for n in 1..=5u8 {
        dots = dots.child(el().size(m.px(18.0), m.px(7.0)).radius(m.px(4.0)).fill(
            if n <= difficulty {
                ink
            } else {
                tokens::on_song_faint()
            },
        ));
    }
    let dt = |l: &str| {
        text(l.to_uppercase())
            .font(ls(body(m.px(13.0), 700.0), 0.06))
            .color(ink)
            .nowrap()
    };
    let dd = |v: El| row().h(m.px(22.0)).gap(m.px(8.0)).center_y().child(v);
    let best = detail.and_then(|d| d.best);
    let best_el = match best {
        Some(b) => {
            let medal = if b >= 9000 {
                "Platinum"
            } else if b >= 8000 {
                "Gold"
            } else if b >= 7000 {
                "Silver"
            } else {
                "Bronze"
            };
            dd(text(group_thousands(b as u64))
                .font(body(m.px(17.0), 600.0))
                .color(ink))
            .child(text(medal).font(body(m.px(14.0), 500.0)).color(ink))
        }
        None => dd(text("Not sung yet")
            .font(body(m.px(17.0), 600.0))
            .color(ink)
            .nowrap()),
    };
    let fact = |label: &str, v: El| {
        col()
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .gap(m.px(6.0))
            .child(dt(label))
            .child(v)
    };
    let facts = row()
        .w_full()
        .gap(m.px(16.0))
        .child(fact("Difficulty", dots))
        .child(fact(
            "Sing as",
            dd(text(if s.is_duet { "Solo · Duet" } else { "Solo" })
                .font(body(m.px(17.0), 600.0))
                .color(ink)
                .nowrap()),
        ))
        .child(fact("Your best", best_el));

    // The actions: Sing (the badge in the song's colour) and Favorite
    let is_key = input.glyph_is_key();
    let badge = confirm_badge(m, input, bg);
    let sing = row()
        .key("lib_sing")
        .grow(1.0)
        .h(m.px(64.0))
        .pl(m.px(12.0))
        .pr(m.px(28.0))
        .radius(R_PILL)
        .fill(ink)
        .gap(m.px(14.0))
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(act_on_card)
        .child(badge)
        .child(
            text("Sing")
                .font(display_tracked(m.px(28.0), 800.0, -0.02))
                .color(tokens::ivory())
                .nowrap(),
        );
    let fav_glyph = if is_key {
        glyph_el(m, input, &["secondary"], GlyphKind::Ring, true, ink)
            .w(m.px(32.0))
            .h(m.px(32.0))
            .px(0.0)
    } else {
        glyph_el(m, input, &["secondary"], GlyphKind::Ring, true, ink).size(m.px(32.0), m.px(32.0))
    };
    let fav = row()
        .key("lib_fav")
        .h(m.px(64.0))
        // Padding 12 / 20, and the 2 px border inside it
        .pl(m.px(14.0))
        .pr(m.px(22.0))
        .radius(R_PILL)
        .border(m.px(2.0), ink)
        .gap(m.px(10.0))
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(toggle_favorite)
        .child(fav_glyph)
        .child(heart(m, &s.id, s.favorite, ink, 30.0));
    let sing = motion::gives(sing, "lib_sing", takes);
    let fav = motion::gives(fav, "lib_fav", false);

    col()
        .w(card_w)
        .h_full()
        .padding(m.px(24.0))
        .gap(m.px(16.0))
        .radius(m.px(R_CARD))
        .fill(bg)
        .motion(motion::colors(0.3))
        .child(cover)
        .child(
            col()
                .gap(m.px(4.0))
                .min_w(0.0)
                .child(meta)
                .child(motion::marquee(m, format!("card_title:{}", s.title), title))
                .child(motion::marquee(
                    m,
                    format!("card_artist:{}", s.artist),
                    artist,
                )),
        )
        .child(lane)
        .child(facts)
        .child(el().grow(1.0))
        .child(row().w_full().gap(m.px(12.0)).child(sing).child(fav))
}

/// The pill on the cover while its sample plays.
pub fn previewing_pill(m: StageMetrics, bg: Color, label: &str, now: f64) -> El {
    // Each bar bounces on its own beat; still, they rest at 8, 14 and 10 px
    let bar = |rest: f32, seconds: f64, ahead: f64| {
        let h = if motion::still() {
            rest
        } else {
            14.0 * motion::eq_bar(now, seconds, ahead)
        };
        el().size(m.px(3.0), m.px(h)).radius(m.px(2.0)).fill(bg)
    };
    row()
        .gap(m.px(10.0))
        .py(m.px(8.0))
        .pl(m.px(10.0))
        .pr(m.px(14.0))
        .radius(R_PILL)
        .fill(tokens::ink())
        .center_y()
        .child(
            row()
                .gap(m.px(3.0))
                .items_end()
                .h(m.px(14.0))
                .child(bar(8.0, 0.9, 0.3))
                .child(bar(14.0, 0.8, 0.6))
                .child(bar(10.0, 1.0, 0.15)),
        )
        .child(
            text(label)
                .font(body(m.px(15.0), 600.0))
                .color(tokens::ivory())
                .nowrap(),
        )
        .pin(Some(m.px(14.0)), None, None, Some(m.px(14.0)))
}

/// Genre · year · length.
pub fn meta_line(m: StageMetrics, parts: &[String]) -> El {
    let font = ls(body(m.px(14.0), 700.0), 0.06);
    let mut meta = row().gap(m.px(10.0));
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            meta = meta.child(text("·").font(font).color(tokens::ink()));
        }
        meta = meta.child(
            text(p.to_uppercase())
                .font(font)
                .color(tokens::ink())
                .nowrap(),
        );
    }
    meta
}

/// The confirm button's legend straight on the song-coloured disc or pill.
pub fn confirm_badge(m: StageMetrics, input: &InputState, bg: Color) -> El {
    let label = input.glyph_name(crate::input::GlyphAction::Confirm);
    let face = !input.glyph_is_key() && crate::input::router::FACE_GLYPHS.contains(&label);
    let badge = el().h(m.px(42.0)).radius(R_PILL).fill(bg).center();
    let badge = if face {
        badge.w(m.px(42.0))
    } else {
        badge.min_w(m.px(42.0)).px(m.px(12.0))
    };
    badge.child(
        text(label)
            .font(tokens::lh(
                body(m.px(if face { 17.0 } else { 15.0 }), 700.0),
                1.0,
            ))
            .color(tokens::ink())
            .nowrap(),
    )
}

pub fn group_thousands(n: u64) -> String {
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

/// The letter, decade or time the focus jumped to, large over the covers and below the focused one.
fn jump_label(m: StageMetrics, label: &str) -> El {
    let label = el()
        .h(m.px(120.0))
        .px(m.px(48.0))
        .radius(m.px(R_CARD))
        .center()
        .fill(tokens::with_alpha(tokens::stage(), 0.94))
        .child(
            text(label)
                .font(display_tracked(m.px(72.0), 800.0, -0.02))
                .color(tokens::ivory())
                .nowrap(),
        );
    let place = col()
        .w_full()
        .h_full()
        .pb(m.px(60.0))
        .items_center()
        .justify_end()
        .child(label);
    let pair = rune::tok::motion::pair::SNAP;
    motion::arriving(m, "lib_jump", place, (0.0, 0.0), pair)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .inert()
}

/// One cover of the shelf, with its ring while the song is on its way.
fn tile(
    m: StageMetrics,
    app: &EncoreApp,
    s: &LibrarySongItem,
    k: usize,
    tw: f32,
    still: bool,
) -> El {
    let lib = &app.library;
    let on = k == lib.idx;
    let job = lib.job_of(s);
    let age = lib
        .fresh
        .get(&s.id)
        .map(|t| (app.last_t - t) as f32)
        .filter(|_| !still);
    let cover_px = s
        .cover_path
        .as_deref()
        .and_then(|p| app.assets.load_thumb(p));
    let mut cover = el()
        .size(m.px(tw), m.px(tw))
        .radius(m.px(R_M))
        .fill(tokens::raised());
    if let Some(px) = cover_px.as_ref() {
        cover = cover
            .clip_rounded(m.px(R_M))
            .pixels_fit(px, SurfaceFit::Fill);
    }
    if let Some(j) = &job {
        let failed = j.state == DownloadState::Failed;
        cover = cover
            .grayscale(if failed { 1.0 } else { 0.7 })
            .brightness(if failed { 0.32 } else { 0.42 });
    } else if let Some(p) = age.map(|a| ease_out(a / 0.6)).filter(|p| *p < 1.0) {
        cover = cover.grayscale(0.7 * (1.0 - p)).brightness(0.42 + 0.58 * p);
    }
    let pose = lib.lift.pose(&s.id, app.last_t);
    if let Some(dark) = pose.map(|p| p.brightness()).filter(|b| *b < 1.0) {
        cover = cover.brightness(dark);
    }
    // The ring sits on a wrapper: the cover's own clip would cut it off.
    let mut art = el().size(m.px(tw), m.px(tw)).radius(m.px(R_M)).child(cover);
    let part = |f: f32| store_card::ring(m, 88.0, 72.0, 30.0, 6.0, f);
    let mark = match &job {
        Some(j) => Some(match j.state {
            DownloadState::Failed => icon("warning", m.px(40.0), tokens::text_2()),
            DownloadState::Running => part(store_card::fraction(j)),
            _ if still => store_card::wait_pill(m),
            _ => motion::turning(part(0.22).key("turn"), 1.6),
        }),
        None => age.filter(|a| *a < 0.7).map(|a| {
            let p = ease_out(a / 0.7);
            part(1.0).opacity(1.0 - p).scale(1.0 + 0.3 * p)
        }),
    };
    if let Some(mark) = mark {
        art = art.child(
            el().size(m.px(tw), m.px(tw))
                .center()
                .child(mark)
                .absolute(0.0, 0.0),
        );
    }
    let mut ring = None;
    if on {
        let c = if job.is_some() {
            tokens::ivory()
        } else {
            card_color(Some(&s.accent_hex))
        };
        ring = lib.lift.ring(m, &s.id, tw, c, app.last_t);
        if ring.is_none() {
            art = art.focus_outline(m.px(4.0), m.px(5.0), c);
        }
    }
    if let Some(pose) = &pose {
        art = pose.cover(m, art, tw);
    }
    let mut slot = el().size(m.px(tw), m.px(tw)).child(art);
    if let Some(ring) = ring {
        slot = slot.child(ring);
    }
    let under = match &job {
        Some(j) => match j.state {
            DownloadState::Failed => "Failed".to_string(),
            DownloadState::Running => format!("{} {}", j.step, percent(store_card::fraction(j))),
            _ => "Waiting".to_string(),
        },
        None => s.artist.clone(),
    };
    let title = text(&s.title)
        .font(body(m.px(17.0), if on { 700.0 } else { 600.0 }))
        .color(if on {
            tokens::ivory()
        } else {
            tokens::text_2()
        })
        .nowrap();
    let artist = text(under)
        .font(body(m.px(15.0), 400.0))
        .color(tokens::text_4())
        .nowrap();
    // The focused tile's text runs as a marquee (clipped, still); the others end in "…".
    let (title, artist) = if on {
        (
            motion::marquee(m, format!("tile_title:{}:{}", s.id, s.title), title),
            motion::marquee(m, format!("tile_artist:{}", s.id), artist),
        )
    } else {
        (title.truncate().w_full(), artist.truncate().w_full())
    };
    let mut words = col()
        .w_full()
        .gap(m.px(2.0))
        .min_w(0.0)
        .child(title)
        .child(artist);
    if let Some(pose) = &pose {
        words = pose.text(m, words);
    }
    let menu = job.is_none() && !s.pending && s.job_id.is_none();
    col()
        .key(format!("tile_{}", s.id))
        .paint_order(lib.lift.order(&s.id))
        .w(m.px(tw))
        .gap(m.px(10.0))
        .cursor(Cursor::Pointer)
        .on_press(move |app: &mut EncoreApp| {
            if app.library.close_lists() {
                // A click beside an open list only closes it
            } else if app.library.idx != k {
                app.library.point_at(k, true);
            } else if matches!(app.library.target(&app.songs, false), Target::Song(_)) {
                // A click on a focused song on its way does nothing: cancelling is A or the card's button.
                act_on_card(app);
            }
        })
        .on_secondary_press(move |app: &mut EncoreApp, p, _tx| {
            if menu {
                app.library.point_at(k, false);
                app.library.open_menu_at((p.x, p.y));
            }
        })
        .child(slot)
        .child(words)
}

/// The session running now; a press opens its scores.
fn session_chip(m: StageMetrics, id: &str, name: &str, songs: u32) -> El {
    let id = id.to_string();
    row()
        .key("lib_session")
        .h(m.px(44.0))
        .max_w(m.px(360.0))
        .px(m.px(16.0))
        .gap(m.px(10.0))
        .radius(R_PILL)
        .fill(tokens::raised())
        .hover_fill(tokens::raised_2())
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(move |a: &mut EncoreApp| {
            a.dispatch(ShellAction::Navigate(ShellTransition::SwitchTab {
                tab: TabRoute::Sessions,
                get_songs_tab: None,
                section: None,
                shelf: None,
                session_id: Some(id.clone()),
            }))
        })
        .child(icon("party", m.px(20.0), tokens::accent_bright()))
        .child(
            text(name)
                .font(body(m.px(16.0), 700.0))
                .color(tokens::ivory())
                .truncate()
                .min_w(0.0),
        )
        .child(
            text(songs.to_string())
                .font(tnum(body(m.px(16.0), 700.0)))
                .color(tokens::text_3())
                .nowrap(),
        )
}

fn top_line(m: StageMetrics, app: &EncoreApp, search: bool) -> El {
    // Q, the bar (search stop, then the shelves), E; the session and the downloads on the right
    let (lib, input) = (&app.library, &app.input);
    const SEARCH: &str = "\u{0}search";
    let active = if search {
        Some(SEARCH)
    } else {
        lib.shelves
            .iter()
            .find(|s| **s == lib.shelf)
            .map(|s| s.as_str())
    };
    let track = motion::tab_track("shelves", active, |tabs| {
        let ground = if tabs == Tabs::Over {
            tokens::TRANSPARENT
        } else {
            tokens::raised()
        };
        let copy = if tabs == Tabs::Over { "over_" } else { "" };
        let mut track = row()
            .gap(m.px(4.0))
            .padding(m.px(6.0))
            .radius(R_PILL)
            .fill(ground)
            .center_y();
        let (fill, fg) = tabs.colors(search);
        let mut lead = el()
            .key(format!("{copy}shelf_search"))
            .w(m.px(58.0))
            .h(m.px(46.0))
            .radius(R_PILL)
            .fill(fill)
            // The pill brings the colour along; it doesn't fade in
            .motion(rune::Spring::NONE)
            .center()
            .child(search_icon(m, 20.0, fg));
        if tabs != Tabs::Over {
            lead = motion::tab_at(lead, "shelves", SEARCH.into())
                .cursor(Cursor::Pointer)
                .on_press(open_search);
        }
        track = track.child(lead);
        for sh in &lib.shelves {
            let (fill, fg) = tabs.colors(!search && *sh == lib.shelf);
            let mut tab = el()
                .key(format!("{copy}shelf_{sh}"))
                .h(m.px(46.0))
                .px(m.px(22.0))
                .radius(R_PILL)
                .fill(fill)
                .motion(rune::Spring::NONE)
                .center()
                .child(text(sh).font(body(m.px(17.0), 600.0)).color(fg).nowrap());
            if tabs != Tabs::Over {
                let name = sh.clone();
                tab = motion::tab_at(tab, "shelves", sh.clone())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut EncoreApp| {
                        close_search(s);
                        if s.library.shelf != name {
                            select_shelf(s, name.clone());
                        }
                    });
            }
            track = track.child(tab);
        }
        track
    });
    let nav = row()
        .gap(m.px(14.0))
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
        ));
    let mut right = row().h(m.px(64.0)).gap(m.px(12.0)).center_y();
    if let Some(e) = app.sessions.iter().find(|e| e.active) {
        right = right.child(session_chip(m, &e.id, &e.name, e.songs_sung));
    }
    if let Some(chip) =
        store_card::downloads_chip(m, &lib.jobs, lib.shelf == DOWNLOADS_SHELF && !search)
    {
        right = right.child(chip);
    }
    el().w_full()
        .h(m.px(64.0))
        .center()
        .child(nav)
        .child(right.pin(None, Some(0.0), Some(0.0), None))
}

fn sort_button(m: StageMetrics, lib: &LibraryState) -> El {
    let open = lib.sort_menu.is_some();
    let (quiet, strong) = if open {
        (tokens::ink(), tokens::ink())
    } else {
        (tokens::text_3(), tokens::ivory())
    };
    row()
        .key("lib_sort")
        .h(m.px(40.0))
        // Padding 16 / 12, and the 2 px border inside it
        .pl(m.px(18.0))
        .pr(m.px(14.0))
        .radius(R_PILL)
        .border(
            m.px(2.0),
            if open {
                tokens::ivory()
            } else {
                tokens::line()
            },
        )
        .fill(if open {
            tokens::ivory()
        } else {
            tokens::TRANSPARENT
        })
        .gap(m.px(10.0))
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut EncoreApp| {
            s.library.sort_menu = if s.library.sort_menu.is_some() {
                None
            } else {
                Some(-1)
            };
        })
        .child(sort_icon(m, quiet))
        .child(
            text("Sort")
                .font(body(m.px(17.0), 400.0))
                .color(quiet)
                .nowrap(),
        )
        .child(
            text(&lib.sort)
                .font(body(m.px(17.0), 600.0))
                .color(strong)
                .nowrap(),
        )
        .child(chevron(m, open, quiet))
}

/// The shelf: the rows in view and one either side, gliding to the scroll position; or why it is empty.
fn shelf_body(m: StageMetrics, app: &EncoreApp, still: bool) -> El {
    let lib = &app.library;
    let total = lib.order.len();
    if total == 0 {
        let note = |t: &str| {
            text(t)
                .font(body(m.px(18.0), 400.0))
                .color(tokens::text_3())
        };
        let glyph =
            |a: &[&str]| glyph_el(m, &app.input, a, GlyphKind::Ring, false, tokens::text_3());
        let line = row().gap(m.px(8.0)).center_y();
        let line = if lib.shelf == "Favorites" {
            line.child(note("Press"))
                .child(glyph(&["secondary"]))
                .child(note("on any song to keep it here."))
        } else {
            line.child(note("Pick another shelf with"))
                .child(glyph(&["prev", "next"]))
        };
        return col()
            .py(m.px(40.0))
            .px(m.px(8.0))
            .gap(m.px(10.0))
            .child(
                text("Nothing on this shelf yet")
                    .font(display_tracked(m.px(34.0), 800.0, -0.02))
                    .color(tokens::text_2()),
            )
            .child(line);
    }
    let p = pitch();
    let tw = tile_w();
    let y = lib.scroll_y;
    let rows = total.div_ceil(COLS);
    let first_row = ((y / p).floor() as isize - 1).max(0) as usize;
    let last_row = (((y + view_h()) / p).ceil() as usize + 1).min(rows);
    let mut grid = col().gap(m.px(ROW_GAP)).w_full();
    for r in first_row..last_row {
        let mut line = row().key(format!("row_{r}")).gap(m.px(COL_GAP)).w_full();
        let mut order = 0;
        for (k, &at) in lib
            .order
            .iter()
            .enumerate()
            .take(total)
            .skip(r * COLS)
            .take(COLS)
        {
            if let Some(s) = app.songs.get(at) {
                line = line.child(tile(m, app, s, k, tw, still));
                order = order.max(lib.lift.order(&s.id));
            }
        }
        grid = grid.child(line.paint_order(order));
    }
    let off = first_row as f32 * p - y;
    // Lifted covers need more room than the shelf shows. Above and below there is none while covers go on there: it
    // comes with the shelf's start and end.
    let more = |hidden: f32| (ROOM - BLEED - hidden).max(0.0);
    let (above, below) = (more(y), more(lib.max_scroll() - y));
    let window = el().grow(1.0).min_w(0.0).h_full().child(
        el().key("lib_shelf")
            .mx(m.px(-ROOM))
            .mt(m.px(-above))
            .h(m.px(window_h() + above + below))
            .px(m.px(ROOM))
            .pt(m.px(BLEED + above))
            .pb(m.px(BLEED + below))
            .clip_rounded(0.0)
            .on_pointer_move_local(move |a: &mut EncoreApp, p, tx| {
                let lib = &a.library;
                // On its way into an open list the mouse crosses other songs
                let list = lib.sort_menu.is_some() || lib.song_menu.is_some();
                if a.input.show_focus_ring() || list || lib.wheeling(tx.clock()) {
                    tx.live_only();
                    return;
                }
                let x = p.x / m.scale - ROOM;
                let y = p.y / m.scale - BLEED - above + lib.scroll_y;
                if let Some((k, [x, y])) = lib.song_at(x, y) {
                    a.library.point_at(k, false);
                    a.input.pointer_on(x, y);
                }
            })
            .on_press(|a: &mut EncoreApp| {
                a.library.close_lists();
            })
            // The wheel scrolls freely without moving focus
            .on_wheel(move |a: &mut EncoreApp, e: rune::WheelEvent, tx| {
                if e.phase != GesturePhase::Ended {
                    let moves = a.library.wheel(e.dy / m.scale, e.precise, tx.clock());
                    if moves {
                        // The covers move away under the pointer
                        a.input.pointer_left();
                    }
                }
                true
            })
            .child(grid.mt(m.px(off))),
    );
    let shelf = row()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(m.px(28.0))
        .child(window);
    match lib.section().filter(|_| lib.jumping(app.last_t)) {
        Some(at) => shelf.child(jump_label(m, &at.label)),
        None => shelf,
    }
}

/// The song menu: beside a tile on the side with room, under a search result (over it near the bottom), or at the
/// pointer.
fn song_menu(
    m: StageMetrics,
    app: &EncoreApp,
    song: &LibrarySongItem,
    at: i32,
    search: bool,
) -> Option<El> {
    const LIST_W: f32 = 280.0;
    const LIST_H: f32 = 160.0;
    let lib = &app.library;
    let (x, y, w, h) = match lib.menu_at {
        Some((px, py)) => (px / m.scale - 96.0, py / m.scale - 148.0, 0.0, 0.0),
        None if search => lib
            .search
            .focus_rect(app.last_t, app.input.glyph_is_key())?,
        None => {
            let x = (lib.idx % COLS) as f32 * (tile_w() + COL_GAP);
            (
                x,
                74.0 + (lib.idx / COLS) as f32 * pitch() - lib.scroll_y,
                tile_w(),
                tile_h(),
            )
        }
    };
    let pointer = lib.menu_at.is_some();
    let right = x + w + LIST_W <= body_w();
    let below = !pointer && (search || (!right && x - LIST_W < 0.0));
    let up = if pointer {
        y + LIST_H > body_h()
    } else {
        below && y + h + LIST_H > body_h()
    };
    let opts = [
        if song.favorite {
            "Remove from favorites".to_string()
        } else {
            "Add to favorites".to_string()
        },
        "Delete song".to_string(),
    ];
    let list = dropdown(m, None, &opts, -1, at, pick_song_menu, |s, i| {
        s.library.song_menu = Some(i)
    });
    let gap = if pointer { 0.0 } else { 12.0 };
    let (l, r) = if below {
        (Some(x), None)
    } else if right {
        (Some(x + w + gap), None)
    } else {
        (None, Some(body_w() - x + gap))
    };
    let (t, b) = match (below, up) {
        (true, false) => (Some(y + h + 8.0), None),
        (true, true) => (None, Some(body_h() - y + 8.0)),
        (false, false) => (Some(y), None),
        (false, true) => (None, Some(body_h() - y - h)),
    };
    let px = |v: Option<f32>| v.map(|v| m.px(v));
    Some(list.pin(px(l), px(t), px(r), px(b)))
}

/// One piece of the song stage in its place, moved and faded while the
/// Library and Get Ready change over. A piece that isn't shown keeps its place.
pub fn stage_part(m: StageMetrics, place: El, piece: El, opacity: f32, x: f32) -> El {
    if opacity <= 0.0 {
        return place;
    }
    let mut p = place.child(piece);
    if opacity < 1.0 {
        p = p.opacity(opacity);
    }
    if x != 0.0 {
        p = p.offset(m.px(x), 0.0);
    }
    p
}

pub fn render(m: StageMetrics, app: &EncoreApp, still: bool, parts: Parts) -> El {
    let (lib, input, assets) = (&app.library, &app.input, &app.assets);
    let search = searching(app);
    let target = lib.target(&app.songs, search);
    let song = match &target {
        Target::Song(i) => Some(&app.songs[*i]),
        _ => None,
    };
    let downloads = lib.shelf == DOWNLOADS_SHELF;
    let total = lib.order.len();
    let coming = lib.jobs.iter().filter(|j| busy(j)).count();
    let failed = lib
        .jobs
        .iter()
        .filter(|j| j.state == DownloadState::Failed)
        .count();

    // Heading line
    let count = if search {
        format!(
            "your {} songs and your song sources",
            group_thousands(lib.search.size as u64)
        )
    } else if downloads {
        let mut parts = Vec::new();
        if coming > 0 {
            parts.push(format!("{coming} coming in"));
        }
        if failed > 0 {
            parts.push(format!("{failed} failed"));
        }
        parts.join(" · ")
    } else if total == 1 {
        "1 song".into()
    } else {
        format!("{} songs", group_thousands(total as u64))
    };
    let slide = |e: El| match &lib.enter {
        Some((side, t)) if !search && !still => {
            let p = ease_out((t.age(app.last_t) / ENTER_S) as f32);
            e.opacity(p).offset(m.px(56.0 * side * (1.0 - p)), 0.0)
        }
        _ => e,
    };
    let mut head = row()
        .w_full()
        .h(m.px(40.0))
        .justify_between()
        .items_baseline()
        .child(slide(
            row()
                .gap(m.px(16.0))
                .items_baseline()
                .child(
                    text(if search { "Search" } else { &lib.shelf })
                        .font(display_tracked(m.px(34.0), 800.0, -0.02))
                        .color(tokens::ivory())
                        .nowrap(),
                )
                .child(
                    text(count)
                        .font(body(m.px(18.0), 400.0))
                        .color(tokens::text_3())
                        .nowrap(),
                ),
        ));
    if !search && !downloads {
        head = head.child(sort_button(m, lib));
    }
    let under = if search {
        library_search::render(m, app)
    } else {
        slide(shelf_body(m, app, still))
    };
    let mut left = col()
        .w_full()
        .h_full()
        .gap(m.px(20.0))
        .child(head)
        .child(under);

    // The sort list, under the sort button on the right
    if let Some(at) = lib.sort_menu {
        let sorts = sorts_for(&lib.shelf);
        let sel = sorts
            .iter()
            .position(|s| *s == lib.sort)
            .map(|i| i as i32)
            .unwrap_or(-1);
        let opts: Vec<String> = sorts.iter().map(|s| s.to_string()).collect();
        left = left.child(
            dropdown(m, Some("Sort by"), &opts, sel, at, pick_sort, |s, i| {
                s.library.sort_menu = Some(i)
            })
            .pin(None, Some(m.px(60.0)), Some(0.0), None),
        );
    }
    if let (Some(at), Some(s)) = (lib.song_menu, song) {
        if let Some(menu) = song_menu(m, app, s, at, search) {
            left = left.child(menu);
        }
    }

    // The card
    let source_job = match &target {
        Target::Source(s) => lib.job_of_source(&s.key),
        _ => None,
    };
    let card = match &target {
        Target::Source(s) => {
            let primary = source_job.map_or(Primary::Get, primary_of);
            let versions = if source_job.is_some() {
                1
            } else {
                s.versions.len()
            };
            let playing = lib.search.previewing.as_deref() == Some(s.key.as_str());
            store_card::store_card(
                m,
                assets,
                input,
                s,
                primary,
                playing,
                versions,
                act_on_card,
                open_versions,
            )
        }
        Target::Job(j) => store_card::store_card(
            m,
            assets,
            input,
            &j.song,
            primary_of(j),
            false,
            1,
            act_on_card,
            open_versions,
        ),
        _ => {
            let detail = song.map(|s| {
                let known = lib
                    .card
                    .borrow()
                    .as_ref()
                    .filter(|(id, _)| *id == s.id)
                    .map(|(_, d)| d.clone());
                known.unwrap_or_else(|| {
                    let d = app.backend.card_detail(s);
                    *lib.card.borrow_mut() = Some((s.id.clone(), d.clone()));
                    d
                })
            });
            let since = song
                .and_then(|s| lib.preview.as_ref().filter(|(id, _)| *id == s.id))
                .map(|(_, t)| *t);
            let start = song.map_or(0.0, |s| s.preview_start_ms);
            let pos_ms = match since {
                Some(t0) if !still => start + (app.last_t - t0) * 1000.0,
                _ => start,
            };
            song_card(
                m,
                assets,
                input,
                song,
                detail.as_ref(),
                since.is_some(),
                // While a menu is open, Confirm is for the menu
                lib.sort_menu.is_none() && lib.song_menu.is_none(),
                pos_ms,
                app.last_t,
            )
        }
    };

    let main = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(m.px(56.0))
        .child(stage_part(
            m,
            el().grow(1.0).min_w(0.0).h_full(),
            left,
            parts.body,
            parts.body_x,
        ))
        .child(stage_part(
            m,
            el().w(m.px(440.0)).h_full(),
            card,
            parts.card,
            parts.card_x,
        ));

    // Hints
    let hint = |a: &[&str], label: &str, main: bool| hint_el(m, input, a, label, main);
    let mut lh = row().gap(m.px(28.0)).center_y();
    let job_hints = |mut r: El, j: &DownloadJob| {
        if busy(j) {
            r = r.child(hint(&["confirm"], "Cancel", true));
        } else if j.state == DownloadState::Failed {
            r = r.child(hint(&["confirm"], "Retry", true));
        }
        r
    };
    match &target {
        Target::Job(j) => {
            lh = job_hints(lh, j);
            if j.state == DownloadState::Failed {
                lh = lh.child(hint(&["secondary"], "Remove", false));
            }
        }
        Target::Song(_) => {
            lh = lh.child(hint(&["confirm"], "Sing", true)).child(hint(
                &["secondary"],
                "Favorite",
                false,
            ));
        }
        Target::Source(s) => match source_job {
            Some(j) => lh = job_hints(lh, j),
            None => {
                lh = lh.child(hint(&["confirm"], "Get", true));
                if s.versions.len() > 1 {
                    lh = lh.child(hint(&["secondary"], "Versions", false));
                }
            }
        },
        // Enter in the field sings the first of your songs
        Target::None if search && input.glyph_is_key() && !lib.search.lib.is_empty() => {
            lh = lh.child(hint(&["confirm"], "Sing", true));
        }
        Target::None => {}
    }
    let mut rh = row().gap(m.px(28.0)).center_y();
    if search {
        lh = lh.child(hint(&["back"], "Close search", false));
    } else {
        lh =
            lh.child(hint(&["search"], "Search", false))
                .child(hint(&["back"], "Main menu", false));
        rh = rh.child(hint(&["prev", "next"], "Shelves", false));
        if !downloads {
            rh = rh.child(hint(&["jumpPrev", "jumpNext"], "Jump", false));
            if input.glyph_is_key() {
                rh = rh.child(hint(&["random"], "Random song", false));
            }
            rh = rh.child(hint(&["options"], "Sort by", false));
        }
    }
    if song.is_some() {
        rh = rh.child(hint(&["menu"], "More", false));
    }
    let hints = row()
        .w_full()
        .h(m.px(30.0))
        .justify_between()
        .center_y()
        .child(lh)
        .child(rh);

    let frame = col()
        .w_full()
        .h_full()
        .pt(m.px(48.0))
        .px(m.px(96.0))
        .pb(m.px(44.0))
        .gap(m.px(36.0))
        .child(stage_part(
            m,
            el().w_full().h(m.px(64.0)),
            top_line(m, app, search),
            parts.bands,
            0.0,
        ))
        .child(main)
        .child(stage_part(
            m,
            el().w_full().h(m.px(30.0)),
            hints,
            parts.bands,
            0.0,
        ));
    let mut root = el().w_full().h_full().child(frame);
    if let Some((s, at)) = &lib.search.versions {
        root = root.child(store_card::versions_overlay(m, assets, input, s, *at));
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    struct Lane {
        notes: Vec<(f64, f64, i32)>,
        pos_ms: f64,
    }

    fn lane_view(s: &Lane, cx: &mut Cx<Lane>) -> El {
        let (w, h) = cx.window_size();
        // The app's root moves colors the same way
        el().w_full()
            .h_full()
            .motion(motion::colors(0.15))
            .child(preview_lane(
                StageMetrics::fit(w, h),
                &s.notes,
                0.0,
                s.pos_ms,
            ))
    }

    /// The lane runs on in the poll, which marks its frames as the app's does.
    fn lane_poll(s: &mut Lane, t: f64, tx: &mut Tx) -> bool {
        s.pos_ms = t * 1000.0;
        tx.animated();
        true
    }

    #[test]
    fn preview_lane_notes_keep_their_color_when_earlier_notes_scroll_off() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let notes = (0..24)
            .map(|i| {
                let at = i as f64 * 700.0;
                (at, at + 400.0, 60 + i % 5)
            })
            .collect();
        let mut rt = Runtime::new(
            Lane { notes, pos_ms: 0.0 },
            lane_view,
            (1920.0, 1080.0),
            env,
        );
        rt.poll = Some(lane_poll);
        rt.core_mut().enable_motion_needs_cause();
        let (ink, ahead) = (tokens::ink(), hexa(tokens::INK_HEX, 0.32));
        let close = |a: Color, b: Color| {
            (a.r - b.r).abs() < 0.01
                && (a.g - b.g).abs() < 0.01
                && (a.b - b.b).abs() < 0.01
                && (a.a - b.a).abs() < 0.01
        };
        let playhead = 392.0 * 0.36;
        let mut blinks = Vec::new();
        let mut seen = 0;
        // Notes leave on the left from about 4 s on
        for step in 0..600 {
            rt.frame(1.0 / 60.0);
            for e in rt.elements() {
                // The bars alone are 7 px high
                if e.exiting || (e.rect[3] - 7.0).abs() > 0.1 {
                    continue;
                }
                let middle = e.rect[0] + e.rect[2] / 2.0;
                // A sliver on the playhead itself rounds to either side
                if (middle - playhead).abs() < 0.5 {
                    continue;
                }
                seen += 1;
                let behind = middle < playhead;
                let want = if behind { ink } else { ahead };
                if !close(e.fill, want) {
                    blinks.push((step, e.rect[0], e.fill.a));
                }
            }
        }
        assert!(seen > 1000, "saw only {seen} bars");
        assert!(
            blinks.is_empty(),
            "{} of {seen} bars off their color, first (step, x, alpha): {:?}",
            blinks.len(),
            &blinks[..blinks.len().min(5)]
        );
    }
}
