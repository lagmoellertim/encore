//! Get Ready: the song's card, the parts with their singer rows, and the bench with Start, on the song stage frame.
//! Px at 1920×1080.

use crate::app::EncoreApp;
use crate::backend::get_ready_data::{mic_color_name, mic_ready, GetReadyData};
use crate::backend::mics::{Mic, MicStatus};
use crate::backend::LibrarySongItem;
use crate::commands::stems;
use crate::design::assets::AssetBank;
use crate::design::emojis;
use crate::design::kit::{
    emoji, glyph_el, hint_el, icon, mic_glyph, slider_track, stage_shell, GlyphKind,
};
use crate::design::kit::{FocusRing, MouseEnter};
use crate::design::motion;
use crate::design::pickers::{self, MicChoice, NameEvent};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, card_color, display_tracked, hex, hexa, lh, ls, mic_color, R_CARD, R_L, R_PILL,
    R_XL,
};
use crate::focus::geometry::{nearest_in_direction, FocusRect};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::library::stage_part;
use crate::screens::moves::Parts;
use crate::screens::{moves, singer_rows};
use crate::shell::{ShellAction, ShellTransition};
use crate::stems::queue::SongStemsState;
use encore_core::{Difficulty, GetReadyPart, GetReadySlot};
use encore_store::StemsMode;
use rune::{canvas, col, el, row, text, Color, Cursor, El, LineCap, Shape, SurfaceFit};

const KEY_RANGE: i32 = 6;
const VOCAL_STEP: i32 = 10;
const LEVELS: [&str; 3] = ["Easy", "Normal", "Hard"];

fn level_of(d: Difficulty) -> usize {
    match d {
        Difficulty::Easy => 0,
        Difficulty::Normal => 1,
        Difficulty::Hard => 2,
    }
}
fn level_diff(i: usize) -> Difficulty {
    [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard][i.min(2)]
}

/// What the pad's focus is on (`Focus` in GetReadyView).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GrFocus {
    Key,
    Vocals,
    Singers,
    Preview,
    Slot(u32),
    Add(usize),
    #[default]
    Start,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adjust {
    Key,
    Vocals,
    Singers,
}

#[derive(Debug, Clone)]
pub struct GetReadyState {
    /// Where each singer's row is (window points), for the flight into Sing.
    pub row_rects: std::collections::HashMap<u32, [f32; 4]>,
    /// The Vocals row of a song without a guide vocal.
    pub split: Option<Split>,
    pub now: f64,
    // Read by Sing and Results
    pub duet: bool,
    pub key_shift: i32,
    pub player_names: [String; 2],

    /// The song this setup was loaded for.
    pub song_id: String,
    pub data: GetReadyData,
    pub focus: GrFocus,
    /// A value being adjusted, with what it was (Back puts it back).
    pub adjusting: Option<(Adjust, i32)>,
    /// A lifted singer row (X picks up, X places, B puts back), with the slots before.
    pub held: Option<(u32, Vec<GetReadySlot>)>,
    pub preview_playing: bool,
    pub guide_vocal_pct: i32,
    pub singers_pct: i32,
    /// Each mic's live voice level (meterLevel), drawn behind its row (VoiceFill).
    pub levels: std::collections::HashMap<u32, f32>,
    /// The level lease while Get Ready is open.
    pub lease: Option<crate::backend::LevelLease>,
    /// The singer rows on their way.
    pub rows: singer_rows::RowMotion,
}

impl Default for GetReadyState {
    fn default() -> Self {
        Self {
            row_rects: Default::default(),
            split: None,
            now: 0.0,
            duet: false,
            key_shift: 0,
            player_names: ["Player 1".into(), "Player 2".into()],
            song_id: String::new(),
            data: GetReadyData::default(),
            focus: GrFocus::Start,
            adjusting: None,
            held: None,
            preview_playing: false,
            guide_vocal_pct: 50,
            singers_pct: 50,
            levels: Default::default(),
            lease: None,
            rows: Default::default(),
        }
    }
}

impl GetReadyState {
    /// Loads the song's setup (GetReadyScreen's first effects).
    pub fn open(&mut self, app_backend: &crate::backend::AppBackend, song: &LibrarySongItem) {
        self.song_id = song.id.clone();
        self.split = None;
        self.data = app_backend.get_ready_data(song);
        self.key_shift = self.data.key;
        self.duet = self.data.parts.len() > 1;
        self.focus = GrFocus::Start;
        self.adjusting = None;
        self.held = None;
        self.preview_playing = false;
        self.guide_vocal_pct = (app_backend.settings.guide_vocal_volume * 100.0).round() as i32;
        self.singers_pct = (app_backend.settings.voice_volume * 100.0).round() as i32;
        if self.lease.is_none() {
            self.lease = app_backend.listen_levels();
        }
        self.sync_names();
        self.rows.reset();
        self.settle();
    }

    /// After every change of the slots or the held row: the rows glide to their new places.
    pub fn settle(&mut self) {
        let held = self.held.as_ref().map(|h| h.0);
        self.rows.settle(
            &self.data.slots,
            self.data.parts.len(),
            held,
            motion::still(),
        );
    }

    fn sync_names(&mut self) {
        for p in 0..2 {
            let name = self
                .data
                .slots
                .iter()
                .find(|s| s.part_index == p)
                .and_then(|s| s.singer.clone())
                .unwrap_or_else(|| format!("Player {}", p + 1));
            self.player_names[p] = name;
        }
    }

    fn mic(&self, n: u32) -> Option<&Mic> {
        self.data.mics.iter().find(|m| m.number == n)
    }

    /// Each mic's emoji in this round.
    fn round_emojis(&self) -> std::collections::HashMap<u32, String> {
        emojis::round_emojis(
            self.data
                .slots
                .iter()
                .map(|s| (s.mic_number, s.singer.as_deref())),
            &self.data.emojis,
        )
    }

    fn free_mics(&self) -> Vec<&Mic> {
        self.data
            .mics
            .iter()
            .filter(|m| mic_ready(m) && !self.data.slots.iter().any(|s| s.mic_number == m.number))
            .collect()
    }

    fn has_vocals_row(&self) -> bool {
        self.data.has_vocal_track || self.split.is_some()
    }

    /// Focus order: the card's controls, each part's rows then its Add, then Start.
    fn order(&self) -> Vec<GrFocus> {
        let mut o = vec![GrFocus::Key];
        if self.has_vocals_row() {
            o.push(GrFocus::Vocals);
        }
        o.push(GrFocus::Singers);
        o.push(GrFocus::Preview);
        for p in 0..self.data.parts.len() {
            for s in self.data.slots.iter().filter(|s| s.part_index == p) {
                o.push(GrFocus::Slot(s.mic_number));
            }
            o.push(GrFocus::Add(p));
        }
        o.push(GrFocus::Start);
        o
    }

    pub fn focused(&self) -> GrFocus {
        let o = self.order();
        if o.contains(&self.focus) {
            self.focus
        } else {
            o[0]
        }
    }

    fn commit(&mut self, backend: &crate::backend::AppBackend, slots: Vec<GetReadySlot>) {
        self.data.slots = slots;
        backend.get_ready_save(&self.data.slots);
        self.sync_names();
        self.settle();
    }
}

/// Where each focus stop sits on the stage (1080p px), for the arrows' spatial move.
fn layout_rects(st: &GetReadyState) -> Vec<(GrFocus, FocusRect, &'static str)> {
    let mut v = Vec::new();
    let (sw, sh) = (
        crate::design::stage::stage_w(),
        crate::design::stage::stage_h(),
    );
    // The card: x 96..536, its controls at the bottom (padding 24, bottom 946 on a 1080 stage)
    let rows: Vec<GrFocus> = if st.has_vocals_row() {
        vec![GrFocus::Key, GrFocus::Vocals, GrFocus::Singers]
    } else {
        vec![GrFocus::Key, GrFocus::Singers]
    };
    let preview_top = sh - 134.0 - 56.0;
    let adjust_bottom = preview_top - 10.0;
    let n = rows.len() as f32;
    let adjust_top = adjust_bottom - (52.0 * n + 8.0 * (n - 1.0));
    for (i, f) in rows.iter().enumerate() {
        v.push((
            *f,
            FocusRect::from_xywh(120.0, adjust_top + i as f32 * 60.0, 392.0, 52.0),
            "card",
        ));
    }
    v.push((
        GrFocus::Preview,
        FocusRect::from_xywh(120.0, preview_top, 392.0, 56.0),
        "card",
    ));
    // The singers: x 584..1824; parts from y 208
    let parts = st.data.parts.len().max(1);
    let pw = singer_rows::part_w(parts);
    let can_add = !st.free_mics().is_empty();
    for p in 0..parts {
        let x = 584.0 + p as f32 * (pw + 20.0) + 20.0;
        let mut y = 208.0 + 20.0 + 51.0 + 10.0;
        let slots: Vec<&GetReadySlot> =
            st.data.slots.iter().filter(|s| s.part_index == p).collect();
        for s in &slots {
            v.push((
                GrFocus::Slot(s.mic_number),
                FocusRect::from_xywh(x, y, pw - 40.0, 68.0),
                "singers",
            ));
            y += 78.0;
        }
        if slots.is_empty() {
            y += 74.0;
        }
        if can_add {
            v.push((
                GrFocus::Add(p),
                FocusRect::from_xywh(x, y, pw - 40.0, 52.0),
                "singers",
            ));
        }
    }
    v.push((
        GrFocus::Start,
        FocusRect::from_xywh(sw - 420.0, sh - 172.0, 314.0, 52.0),
        "singers",
    ));
    v
}

fn move_spatially(st: &mut GetReadyState, dir: Direction) {
    let rects = layout_rects(st);
    let cur = st.focused();
    let Some((_, here, group)) = rects.iter().find(|(f, _, _)| *f == cur).cloned() else {
        if let Some((f, _, _)) = rects.first() {
            st.focus = *f;
        }
        return;
    };
    let others: Vec<(GrFocus, FocusRect, &'static str)> =
        rects.into_iter().filter(|(f, _, _)| *f != cur).collect();
    if let Some(next) = nearest_in_direction(here, &others, dir, group) {
        st.focus = next;
    }
}

fn set_key(app: &mut EncoreApp, k: i32) {
    let next = k.clamp(-KEY_RANGE, KEY_RANGE);
    if next != app.get_ready.key_shift {
        app.get_ready.key_shift = next;
        if app.get_ready.preview_playing {
            app.backend.preview_set_key(next);
        }
    }
}

fn set_vocals(app: &mut EncoreApp, pct: i32) {
    if app.get_ready.data.has_vocal_track {
        let v = pct.clamp(0, 100);
        app.get_ready.guide_vocal_pct = v;
        app.backend.settings.guide_vocal_volume = v as f32 / 100.0;
        let s = app.backend.settings.clone();
        app.backend.save_settings(&s);
        app.backend.preview_set_vocal_volume(v as f32 / 100.0);
    }
}

fn set_singers(app: &mut EncoreApp, pct: i32) {
    let v = pct.clamp(0, 100);
    app.get_ready.singers_pct = v;
    app.backend.settings.voice_volume = v as f32 / 100.0;
    let s = app.backend.settings.clone();
    app.backend.apply_settings(&s);
}

fn toggle_preview(app: &mut EncoreApp) {
    if app.get_ready.preview_playing {
        app.backend.preview_stop();
        app.get_ready.preview_playing = false;
    } else {
        let song = app.active_song().clone();
        let chart = app.backend.load_chart(&song);
        app.backend.preview_song(
            &song,
            &chart,
            app.get_ready.key_shift,
            app.get_ready.guide_vocal_pct as f32 / 100.0,
        );
        app.get_ready.preview_playing = true;
    }
}

pub fn start(app: &mut EncoreApp) {
    app.backend.preview_stop();
    app.get_ready.preview_playing = false;
    let song = app.active_song().clone();
    app.chart = app.backend.load_chart(&song);
    crate::screens::sing::begin(app);
    app.backend.start_sing_live(
        &song,
        &app.chart,
        app.get_ready.key_shift,
        &app.get_ready.data.slots,
    );
    app.dispatch(ShellAction::Navigate(ShellTransition::StartSinging {
        song_id: song.id,
        key_shift: app.get_ready.key_shift,
        duet: app.get_ready.duet,
    }));
}

fn step_level(app: &mut EncoreApp, mic: u32, d: i32) {
    let mut slots = app.get_ready.data.slots.clone();
    if let Some(s) = slots.iter_mut().find(|s| s.mic_number == mic) {
        let at = level_of(s.difficulty) as i32 + d;
        if (0..3).contains(&at) {
            s.difficulty = level_diff(at as usize);
            let b = &app.backend;
            app.get_ready.commit(b, slots);
        }
    }
}

fn remove(app: &mut EncoreApp, mic: u32) {
    let order = app.get_ready.order();
    let at = order
        .iter()
        .position(|f| *f == app.get_ready.focused())
        .unwrap_or(0);
    let slots: Vec<GetReadySlot> = app
        .get_ready
        .data
        .slots
        .iter()
        .filter(|s| s.mic_number != mic)
        .cloned()
        .collect();
    let b = &app.backend;
    app.get_ready.commit(b, slots);
    let rest: Vec<GrFocus> = order
        .into_iter()
        .filter(|f| *f != GrFocus::Slot(mic))
        .collect();
    if let Some(f) = rest.get(at.min(rest.len().saturating_sub(1))) {
        app.get_ready.focus = *f;
    }
}

/// Add singer: Which mic? when more than one is free (the mic is handed to whoever sings), then Who sings?
fn add_singer(app: &mut EncoreApp, part: usize) {
    let free: Vec<MicChoice> = app
        .get_ready
        .free_mics()
        .iter()
        .map(|m| MicChoice {
            number: m.number,
            color: mic_color_name(m),
            holder: None,
        })
        .collect();
    match free.len() {
        0 => {}
        1 => add_on_mic(app, part, free[0].number),
        _ => pickers::open_mics(app, "Which mic?".into(), free, None, move |a, mic| {
            add_on_mic(a, part, mic)
        }),
    }
}

fn add_on_mic(app: &mut EncoreApp, part: usize, mic: u32) {
    app.backend
        .play_ui_sound(encore_audio::UiSoundKind::Confirm);
    let mut slots = app.get_ready.data.slots.clone();
    slots.push(GetReadySlot {
        mic_number: mic,
        part_index: part,
        singer: None,
        difficulty: Difficulty::Normal,
    });
    let b = &app.backend;
    app.get_ready.commit(b, slots);
    app.get_ready.focus = GrFocus::Slot(mic);
    open_names(app, mic);
}

/// Change mic: every connected mic, with who sings on it (picking one of those swaps), the singer's own marked.
fn open_change_mic(app: &mut EncoreApp, mic: u32) {
    let st = &app.get_ready;
    let Some(slot) = st.data.slots.iter().find(|s| s.mic_number == mic) else {
        return;
    };
    let title = match &slot.singer {
        Some(n) => format!("Which mic for {n}?"),
        None => "Which mic for the guest?".into(),
    };
    let choices = st
        .data
        .mics
        .iter()
        .filter(|m| m.number == mic || mic_ready(m))
        .map(|m| MicChoice {
            number: m.number,
            color: mic_color_name(m),
            holder: st
                .data
                .slots
                .iter()
                .find(|s| s.mic_number == m.number)
                .map(|s| s.singer.clone()),
        })
        .collect();
    pickers::open_mics(app, title, choices, Some(mic), move |a, to| {
        let slots = with_changed_mic(&a.get_ready.data.slots, mic, to);
        a.get_ready.rows.stay(&slots);
        let b = &a.backend;
        a.get_ready.commit(b, slots);
        a.get_ready.focus = GrFocus::Slot(to);
    });
}

/// A free mic is taken; a mic someone sings on swaps, so the two singers trade mics.
fn with_changed_mic(slots: &[GetReadySlot], from: u32, to: u32) -> Vec<GetReadySlot> {
    let mut v = slots.to_vec();
    for s in &mut v {
        if s.mic_number == from {
            s.mic_number = to;
        } else if s.mic_number == to {
            s.mic_number = from;
        }
    }
    v
}

pub fn open_names(app: &mut EncoreApp, mic: u32) {
    let st = &app.get_ready;
    let Some(slot) = st.data.slots.iter().find(|s| s.mic_number == mic) else {
        return;
    };
    let color_of = |n: u32| {
        st.mic(n)
            .map(mic_color_name)
            .unwrap_or_else(|| "grey".into())
    };
    let taken = st
        .data
        .slots
        .iter()
        .filter(|s| s.mic_number != mic)
        .filter_map(|s| s.singer.clone().map(|n| (n, color_of(s.mic_number))))
        .collect();
    let (color, names, current) = (color_of(mic), st.data.names.clone(), slot.singer.clone());
    let emoji = st.round_emojis().remove(&mic);
    let more = (current.is_some(), true);
    pickers::open_names(
        app,
        color,
        names,
        current,
        taken,
        emoji,
        more,
        move |a, ev| match ev {
            NameEvent::Pick(name) => pick_name(a, mic, name),
            NameEvent::Delete(name) => {
                a.backend.name_removed(&name);
                a.get_ready.data.names.retain(|n| *n != name);
            }
            NameEvent::ChangeMic => open_change_mic(a, mic),
            NameEvent::Emoji => open_emoji(a, mic),
        },
    );
}

fn open_emoji(app: &mut EncoreApp, mic: u32) {
    let st = &app.get_ready;
    let Some(name) = st
        .data
        .slots
        .iter()
        .find(|s| s.mic_number == mic)
        .and_then(|s| s.singer.clone())
    else {
        return;
    };
    let color = st
        .mic(mic)
        .map(mic_color_name)
        .unwrap_or_else(|| "grey".into());
    let current = emojis::emoji_of(&st.data.emojis, Some(&name));
    let taken = emojis::taken_emojis(
        st.data.slots.iter().map(|s| s.singer.as_deref()),
        &st.data.emojis,
        &name,
    );
    pickers::open_emojis(app, name.clone(), color, current, taken, move |a, e| {
        a.backend.name_set_emoji(&name, e.clone());
        let map = &mut a.get_ready.data.emojis;
        let lower = name.to_lowercase();
        map.retain(|n, _| n.to_lowercase() != lower);
        if let Some(e) = e {
            map.insert(name.clone(), e);
        }
    });
}

fn move_held(app: &mut EncoreApp, mic: u32, dir: Direction) {
    let slots = &app.get_ready.data.slots;
    let Some(at) = slots.iter().position(|s| s.mic_number == mic) else {
        return;
    };
    let s = slots[at].clone();
    let mut next = slots.clone();
    match dir {
        Direction::Up | Direction::Down => {
            let same: Vec<usize> = (0..slots.len())
                .filter(|&k| slots[k].part_index == s.part_index)
                .collect();
            let i = same.iter().position(|&k| k == at).unwrap_or(0) as i32
                + if dir == Direction::Up { -1 } else { 1 };
            if i < 0 || i as usize >= same.len() {
                return;
            }
            let to = same[i as usize];
            next.swap(at, to);
        }
        _ => {
            let part = s.part_index as i32 + if dir == Direction::Left { -1 } else { 1 };
            if !app.get_ready.duet || part < 0 || part as usize >= app.get_ready.data.parts.len() {
                return;
            }
            next[at].part_index = part as usize;
        }
    }
    app.get_ready.data.slots = next;
    app.get_ready.settle();
}

fn pick_name(app: &mut EncoreApp, mic: u32, name: Option<String>) {
    let slots: Vec<GetReadySlot> = app
        .get_ready
        .data
        .slots
        .iter()
        .map(|s| {
            let mut s = s.clone();
            if s.mic_number == mic {
                s.singer = name.clone();
            } else if name.is_some() && s.singer == name {
                s.singer = None;
            }
            s
        })
        .collect();
    let b = &app.backend;
    app.get_ready.commit(b, slots);
    if let Some(n) = &name {
        let new = !app.get_ready.data.names.contains(n);
        app.backend.name_used(n);
        app.get_ready.data.names = app.backend.names();
        // A new player picks their emoji next (Back skips it)
        if new && emojis::emoji_of(&app.get_ready.data.emojis, Some(n)).is_none() {
            open_emoji(app, mic);
        }
    }
}

fn pick_up(app: &mut EncoreApp, mic: u32) {
    let st = &mut app.get_ready;
    st.focus = GrFocus::Slot(mic);
    st.held = Some((mic, st.data.slots.clone()));
    st.settle();
}

/// The mouse on a singer row: pressing and moving it a few px lifts it, a copy follows the pointer and the row's place
/// in the list is a gap that moves to where the copy would land; letting go places it, Esc puts it back.
fn drags_row(m: StageMetrics, e: El, mic: u32, x: f32) -> El {
    let k = m.px(1.0).max(1e-3);
    e.on_drag(move |a: &mut EncoreApp, d, tx| {
        a.last_t = a.last_t.max(tx.clock());
        drag_row(a, mic, d, k, x);
    })
}

/// `x`: where the pressed part of the row begins; it is centred in the row's height.
fn drag_row(app: &mut EncoreApp, mic: u32, d: &rune::Drag, k: f32, x: f32) {
    let parts = app.get_ready.data.parts.len();
    match d.phase {
        rune::Phase::Down => app.get_ready.rows.press(
            mic,
            (
                x + d.start_x / k,
                (singer_rows::ROW_H - d.h / k) / 2.0 + d.start_y / k,
            ),
            parts,
        ),
        rune::Phase::Move => {
            if app.get_ready.rows.drag_by((d.dx / k, d.dy / k)) {
                app.get_ready.adjusting = None;
                pick_up(app, mic);
            }
            if let Some(slots) = app.get_ready.rows.placed(&app.get_ready.data.slots, parts) {
                app.get_ready.data.slots = slots;
                app.get_ready.settle();
            }
        }
        rune::Phase::Up => {
            if !app
                .get_ready
                .rows
                .let_go(app.get_ready.data.parts.len(), motion::still())
            {
                return;
            }
            let held = app.get_ready.held.take();
            if let (true, Some((_, before))) = (d.cancelled(), held) {
                app.get_ready.data.slots = before;
                app.get_ready.settle();
            } else {
                let slots = app.get_ready.data.slots.clone();
                app.get_ready.commit(&app.backend, slots);
            }
        }
    }
}

/// A press on a row or its buttons, unless it ended a drag or a row is held.
fn row_pressed(app: &mut EncoreApp, mic: u32) -> bool {
    let st = &mut app.get_ready;
    if std::mem::take(&mut st.rows.skip_press) || st.held.is_some() {
        return false;
    }
    st.adjusting = None;
    st.focus = GrFocus::Slot(mic);
    true
}

/// Get Ready's input (the View's `useAction`s).
pub fn handle(app: &mut EncoreApp, action: SemanticAction) {
    let focused = app.get_ready.focused();
    let focused_slot = if let GrFocus::Slot(m) = focused {
        Some(m)
    } else {
        None
    };
    let held = app.get_ready.held.as_ref().map(|h| h.0);
    let adjusting = app.get_ready.adjusting;
    match action {
        SemanticAction::Move(dir) => {
            if let Some(m) = held {
                return move_held(app, m, dir);
            }
            if let Some((a, _)) = adjusting {
                let d = match dir {
                    Direction::Left => -1,
                    Direction::Right => 1,
                    _ => return,
                };
                let g = &app.get_ready;
                let (v, min, max) = match a {
                    Adjust::Key => (g.key_shift, -KEY_RANGE, KEY_RANGE),
                    Adjust::Vocals => (g.guide_vocal_pct, 0, 100),
                    Adjust::Singers => (g.singers_pct, 0, 100),
                };
                if v == if d < 0 { min } else { max } {
                    motion::stop(d, app.last_t);
                }
                match a {
                    Adjust::Key => set_key(app, app.get_ready.key_shift + d),
                    Adjust::Vocals => {
                        set_vocals(app, app.get_ready.guide_vocal_pct + d * VOCAL_STEP)
                    }
                    Adjust::Singers => set_singers(app, app.get_ready.singers_pct + d * VOCAL_STEP),
                }
                return;
            }
            move_spatially(&mut app.get_ready, dir);
        }
        SemanticAction::Confirm => {
            if held.is_some() {
                let b = &app.backend;
                let slots = app.get_ready.data.slots.clone();
                app.get_ready.held = None;
                app.get_ready.commit(b, slots);
                return;
            }
            if adjusting.is_some() {
                app.get_ready.adjusting = None;
                return;
            }
            match focused {
                GrFocus::Key => {
                    app.get_ready.adjusting = Some((Adjust::Key, app.get_ready.key_shift))
                }
                GrFocus::Vocals => {
                    if app.get_ready.data.has_vocal_track {
                        app.get_ready.adjusting =
                            Some((Adjust::Vocals, app.get_ready.guide_vocal_pct));
                    } else if app.get_ready.split == Some(Split::NotQueued) {
                        split_now(app);
                    }
                }
                GrFocus::Singers => {
                    app.get_ready.adjusting = Some((Adjust::Singers, app.get_ready.singers_pct))
                }
                GrFocus::Preview => toggle_preview(app),
                GrFocus::Add(p) => add_singer(app, p),
                GrFocus::Start => start(app),
                GrFocus::Slot(m) => open_names(app, m),
            }
        }
        SemanticAction::Secondary => {
            if held.is_some() {
                let b = &app.backend;
                let slots = app.get_ready.data.slots.clone();
                app.get_ready.held = None;
                app.get_ready.commit(b, slots);
            } else if let Some(m) = focused_slot {
                pick_up(app, m);
            }
        }
        SemanticAction::Search => {
            if held.is_none() {
                if let Some(m) = focused_slot {
                    remove(app, m);
                }
            }
        }
        SemanticAction::Back => {
            if let Some((_, before)) = app.get_ready.held.take() {
                app.get_ready.rows.drag = None;
                app.get_ready.data.slots = before;
                app.get_ready.settle();
                return;
            }
            if let Some((a, was)) = app.get_ready.adjusting.take() {
                match a {
                    Adjust::Key => set_key(app, was),
                    Adjust::Vocals => set_vocals(app, was),
                    Adjust::Singers => set_singers(app, was),
                }
                return;
            }
            app.backend.preview_stop();
            app.get_ready.preview_playing = false;
            app.dispatch(ShellAction::Back);
        }
        SemanticAction::Prev | SemanticAction::Next => {
            if held.is_none() && adjusting.is_none() {
                if let Some(m) = focused_slot {
                    step_level(
                        app,
                        m,
                        if action == SemanticAction::Prev {
                            -1
                        } else {
                            1
                        },
                    );
                }
            }
        }
        SemanticAction::JumpPrev if adjusting.is_none() => {
            set_key(app, app.get_ready.key_shift - 1)
        }
        SemanticAction::JumpNext if adjusting.is_none() => {
            set_key(app, app.get_ready.key_shift + 1)
        }
        SemanticAction::Options => toggle_preview(app),
        SemanticAction::Menu if held.is_none() && adjusting.is_none() => start(app),
        _ => {}
    }
}

/* ---------------- Drawing ---------------- */

fn first_genre(g: &str) -> String {
    g.split([',', ';', '/', '|'])
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

fn key_label(v: i32) -> String {
    if v == 0 {
        "Original".into()
    } else if v > 0 {
        format!("+{v}")
    } else {
        format!("−{}", v.abs())
    }
}

/// A step button in ink on the card: a 40 px circle with − or +.
fn step_btn(
    m: StageMetrics,
    id: &str,
    label: &str,
    enabled: bool,
    filled: bool,
    on_press: impl Fn(&mut EncoreApp) + 'static,
) -> El {
    let ink = tokens::ink();
    let fg = if filled { tokens::ivory() } else { ink };
    let mut b = el()
        .size(m.px(40.0), m.px(40.0))
        .radius(R_PILL)
        .border(m.px(2.0), ink)
        .center()
        .child(text(label).font(lh(body(m.px(20.0), 600.0), 1.0)).color(fg));
    if filled && enabled {
        b = b.fill(ink);
    }
    if enabled {
        b = b.cursor(Cursor::Pointer).on_press(on_press);
    } else {
        b = b.opacity(0.3);
    }
    motion::stepping(b, id, if label == "+" { 1 } else { -1 })
}

/// The words of the value `v` of the control `id`.
fn value_text(m: StageMetrics, id: &str, v: i32, words: String) -> El {
    let draw = |s: &str| {
        text(s)
            .font(tokens::tnum(display_tracked(m.px(22.0), 800.0, -0.02)))
            .color(tokens::ink())
            .nowrap()
    };
    el().min_w(m.px(90.0))
        .center()
        .instant_changes()
        .child(motion::turning_to(
            m, id, v as f32, None, &words, 18.0, draw,
        ))
}

/// A song without a guide vocal yet (`VocalSplitState`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Split {
    NotQueued,
    /// Being split or waiting for it; when it should be ready (app seconds).
    Waiting {
        ready_at: f64,
    },
}

/// `formatVocalSplitTime`.
fn split_time(s: f64) -> String {
    let s = s.max(0.0).ceil() as u64;
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{} min", s.div_ceil(60))
    }
}

/// When the song should be ready after a new estimate. The pill only counts down: a later estimate counts only when
/// it's a big change (at least 15 s and half the new wait), e.g. when the song now waits behind another one.
fn ready_at(current: Option<f64>, now: f64, ready_in_s: f64) -> f64 {
    let proposed = now + ready_in_s;
    match current {
        Some(c) if proposed > c && (proposed - c < 15.0 || proposed - c < ready_in_s / 2.0) => c,
        _ => proposed,
    }
}

/// Debug builds: `ENCORE_DEBUG_SONG_STEMS='{"state":"waiting","ready_in_s":95,"split_by_hand":false}'` stands in for the queue.
fn made_up_state() -> Option<SongStemsState> {
    if !cfg!(debug_assertions) {
        return None;
    }
    serde_json::from_str(&std::env::var("ENCORE_DEBUG_SONG_STEMS").ok()?).ok()
}

/// Opening a song has it split next; with Split automatically off only one queued by hand goes first.
pub fn ask_split(app: &mut EncoreApp) {
    let id = app.get_ready.song_id.clone();
    if let Some(s) = made_up_state() {
        return on_split_state(app, &id, s);
    }
    let off = app.backend.settings.stems_mode == StemsMode::Off;
    let (a, b) = (id.clone(), id);
    app.backend.work(
        move |_, st| match stems::stems_song_state(a.clone(), st) {
            Ok(s) if off && !matches!(s, SongStemsState::Waiting { .. }) => Some(s),
            _ => stems::stems_split_song(a, st).ok(),
        },
        move |app, s| {
            if let Some(s) = s {
                on_split_state(app, &b, s);
            }
        },
    );
}

/// "Split vocals" on the row.
fn split_now(app: &mut EncoreApp) {
    let id = app.get_ready.song_id.clone();
    let a = id.clone();
    app.backend.work(
        move |_, st| stems::stems_split_song(a, st).ok(),
        move |app, s| {
            if let Some(s) = s {
                on_split_state(app, &id, s);
            }
        },
    );
}

/// The queue's word on a song; one that is ready gets its volume slider.
pub fn on_split_state(app: &mut EncoreApp, song_id: &str, state: SongStemsState) {
    if app.get_ready.song_id != song_id {
        return;
    }
    let now = app.last_t;
    let st = &mut app.get_ready;
    st.split = match state {
        SongStemsState::Waiting { ready_in_s, .. } => {
            let current = match st.split {
                Some(Split::Waiting { ready_at }) => Some(ready_at),
                _ => None,
            };
            Some(Split::Waiting {
                ready_at: ready_at(current, now, ready_in_s as f64),
            })
        }
        SongStemsState::NotQueued => Some(Split::NotQueued),
        SongStemsState::Ready => {
            st.data.has_vocal_track = true;
            None
        }
        SongStemsState::None => None,
    };
    if st.focus == GrFocus::Vocals && !st.has_vocals_row() {
        st.focus = GrFocus::Key;
    }
}

/// The clock of the split pill runs on. True while it needs drawing.
pub fn poll(app: &mut EncoreApp) -> bool {
    app.get_ready.now = app.last_t;
    // A singer who was just added comes in once the question for the name is out of the way
    let covered = app.picker.is_some() || app.dialog.is_some();
    app.get_ready.rows.tick(app.last_t, covered)
        || (app.get_ready.preview_playing && !motion::still())
        || (matches!(app.get_ready.split, Some(Split::Waiting { .. }))
            && !app.get_ready.data.has_vocal_track)
}

/// What the Vocals row shows instead of the slider: the time left, a turning ring once it ran out, or "Split vocals".
fn split_pill(m: StageMetrics, st: &GetReadyState, split: Split) -> El {
    let ink = tokens::ink();
    let pill = || row().center_y().radius(R_PILL).border(m.px(2.0), ink);
    let left = match split {
        Split::Waiting { ready_at } => ready_at - st.now,
        Split::NotQueued => {
            return pill()
                .gap(m.px(8.0))
                .px(m.px(16.0))
                .py(m.px(6.0))
                .cursor(Cursor::Pointer)
                .on_press(|a: &mut EncoreApp| {
                    a.get_ready.focus = GrFocus::Vocals;
                    split_now(a);
                })
                .child(icon("split", m.px(20.0), ink))
                .child(
                    text("Split vocals")
                        .font(body(m.px(22.0), 700.0))
                        .color(ink)
                        .nowrap(),
                );
        }
    };
    if left <= 0.0 {
        return pill()
            .px(m.px(12.0))
            .py(m.px(6.0))
            .child(crate::screens::sing::spinner(
                m.px(20.0),
                m.px(3.0),
                ink,
                st.now,
                false,
            ));
    }
    pill()
        .gap(m.px(6.0))
        .pl(m.px(10.0))
        .pr(m.px(14.0))
        .py(m.px(3.0))
        .child(icon("hourglass", m.px(20.0), ink))
        .child(
            text(split_time(left))
                .font(tokens::tnum(body(m.px(20.0), 700.0)))
                .color(ink)
                .nowrap(),
        )
}

/// `hoverFocus`: the pointer takes the focus, except while a singer is carried, a value adjusted or a layer is open.
fn hover_focus(a: &mut EncoreApp, at: GrFocus) {
    if a.get_ready.held.is_none()
        && a.get_ready.adjusting.is_none()
        && a.picker.is_none()
        && a.dialog.is_none()
    {
        a.get_ready.focus = at;
    }
}

/// A pill row on the card with its label and control; ringed when focused, the control ringed
/// while it is adjusted.
fn setting_row(
    m: StageMetrics,
    label: &str,
    control: El,
    at: GrFocus,
    focus: bool,
    adjusting: bool,
    on_press: impl Fn(&mut EncoreApp) + 'static,
) -> El {
    let mut r = row()
        .w_full()
        .h(m.px(52.0))
        .pl(m.px(20.0))
        .pr(m.px(6.0))
        .gap(m.px(6.0))
        .radius(R_PILL)
        .fill(tokens::on_song_veil())
        .center_y()
        .cursor(Cursor::Pointer)
        .on_mouse_enter(move |a| hover_focus(a, at))
        .on_press(on_press)
        .child(
            text(label.to_uppercase())
                .font(ls(body(m.px(13.0), 700.0), 0.06))
                .color(tokens::ink())
                .nowrap()
                .grow(1.0),
        )
        .child(control);
    if focus && !adjusting {
        r = r.focus_outline(m.px(3.0), m.px(3.0), tokens::ink());
    } else if adjusting {
        r = r.focus_outline(m.px(3.0), m.px(3.0), tokens::on_song_faint());
    }
    r
}

fn stepper(m: StageMetrics, v: i32, adjusting: bool) -> El {
    const ID: &str = "gr_key";
    // The value comes first: the buttons go in as it moves
    let value = value_text(m, ID, v, key_label(v));
    let mut s = row()
        .gap(m.px(10.0))
        .center_y()
        .child(step_btn(m, ID, "−", v > -KEY_RANGE, adjusting, |a| {
            set_key(a, a.get_ready.key_shift - 1)
        }))
        .child(value)
        .child(step_btn(m, ID, "+", v < KEY_RANGE, adjusting, |a| {
            set_key(a, a.get_ready.key_shift + 1)
        }));
    if adjusting {
        s = s
            .radius(R_PILL)
            .outline(m.px(3.0), m.px(1.0), tokens::ink());
    }
    motion::bumping(m, s, adjusting)
}

fn slider(m: StageMetrics, v: i32, adjusting: bool, which: Adjust) -> El {
    let set = move |a: &mut EncoreApp, d: i32| match which {
        Adjust::Vocals => set_vocals(a, a.get_ready.guide_vocal_pct + d),
        _ => set_singers(a, a.get_ready.singers_pct + d),
    };
    let id = match which {
        Adjust::Vocals => "gr_vocals",
        _ => "gr_singers",
    };
    let ink = tokens::ink();
    let words = if v == 0 {
        "Off".to_string()
    } else {
        format!("{v}%")
    };
    let value = value_text(m, id, v, words);
    let mut s = row()
        .gap(m.px(8.0))
        .center_y()
        .child(step_btn(m, id, "−", v > 0, adjusting, move |a| {
            set(a, -VOCAL_STEP)
        }))
        .child(slider_track(
            m,
            100.0,
            v as f32 / 100.0,
            tokens::on_song_faint(),
            ink,
        ))
        .child(step_btn(m, id, "+", v < 100, adjusting, move |a| {
            set(a, VOCAL_STEP)
        }))
        .child(value);
    if adjusting {
        s = s.radius(R_PILL).outline(m.px(3.0), m.px(1.0), ink);
    }
    motion::bumping(m, s, adjusting)
}

fn card(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    song: &LibrarySongItem,
    st: &GetReadyState,
    show_focus: bool,
) -> El {
    let ink = tokens::ink();
    let bg = card_color(Some(&song.accent_hex));
    let focused = if show_focus { Some(st.focused()) } else { None };
    let adj = st.adjusting.map(|a| a.0);
    let cover_px = song
        .cover_path
        .as_deref()
        .and_then(|p| assets.load_cover(p));
    let cover = {
        // With the Vocals row the card is 6 px too full: the cover gives them up, as the flex item it is in the page
        let side = m.px(if st.has_vocals_row() { 386.0 } else { 392.0 });
        let c = el()
            .size(side, side)
            .radius(m.px(R_L))
            .fill(tokens::on_song_veil());
        match cover_px.as_ref() {
            Some(px) => c.clip_rounded(m.px(R_L)).pixels_fit(px, SurfaceFit::Fill),
            None => c,
        }
    };
    let meta_font = ls(body(m.px(14.0), 700.0), 0.06);
    let mut meta = row().gap(m.px(10.0));
    let parts = [
        first_genre(&song.genre),
        song.year.clone(),
        song.duration_label.clone(),
        if st.duet {
            "Duet".into()
        } else {
            "Solo".into()
        },
    ];
    for (i, p) in parts.iter().filter(|p| !p.is_empty()).enumerate() {
        if i > 0 {
            meta = meta.child(text("·").font(meta_font).color(ink));
        }
        meta = meta.child(text(p.to_uppercase()).font(meta_font).color(ink).nowrap());
    }
    let title = text(&song.title)
        .font(lh(display_tracked(m.px(48.0), 800.0, -0.035), 1.04))
        .color(ink)
        .nowrap();
    let artist = text(&song.artist)
        .font(display_tracked(m.px(24.0), 500.0, 0.0))
        .color(ink)
        .nowrap();

    let mut adjust = col().w_full().gap(m.px(8.0));
    adjust = adjust.child(setting_row(
        m,
        "Key",
        stepper(m, st.key_shift, adj == Some(Adjust::Key)),
        GrFocus::Key,
        focused == Some(GrFocus::Key),
        adj == Some(Adjust::Key),
        |a| {
            a.get_ready.focus = GrFocus::Key;
            if a.get_ready.adjusting.map(|x| x.0) != Some(Adjust::Key) {
                a.get_ready.adjusting = Some((Adjust::Key, a.get_ready.key_shift));
            }
        },
    ));
    if let (false, Some(split)) = (st.data.has_vocal_track, st.split) {
        adjust = adjust.child(setting_row(
            m,
            "Vocals",
            split_pill(m, st, split),
            GrFocus::Vocals,
            focused == Some(GrFocus::Vocals),
            false,
            |a| {
                a.get_ready.focus = GrFocus::Vocals;
            },
        ));
    } else if st.has_vocals_row() {
        adjust = adjust.child(setting_row(
            m,
            "Vocals",
            slider(
                m,
                st.guide_vocal_pct,
                adj == Some(Adjust::Vocals),
                Adjust::Vocals,
            ),
            GrFocus::Vocals,
            focused == Some(GrFocus::Vocals),
            adj == Some(Adjust::Vocals),
            |a| {
                a.get_ready.focus = GrFocus::Vocals;
                a.get_ready.adjusting = Some((Adjust::Vocals, a.get_ready.guide_vocal_pct));
            },
        ));
    }
    adjust = adjust.child(setting_row(
        m,
        "Singers",
        slider(
            m,
            st.singers_pct,
            adj == Some(Adjust::Singers),
            Adjust::Singers,
        ),
        GrFocus::Singers,
        focused == Some(GrFocus::Singers),
        adj == Some(Adjust::Singers),
        |a| {
            a.get_ready.focus = GrFocus::Singers;
            a.get_ready.adjusting = Some((Adjust::Singers, a.get_ready.singers_pct));
        },
    ));
    let on = st.preview_playing;
    let pfg = if on { tokens::ivory() } else { ink };
    let mut preview = row()
        .key("gr_preview")
        .w_full()
        .h(m.px(56.0))
        .radius(R_PILL)
        .gap(m.px(12.0))
        .center()
        .cursor(Cursor::Pointer)
        .on_mouse_enter(|a| hover_focus(a, GrFocus::Preview))
        .on_press(toggle_preview)
        .child(
            glyph_el(m, input, &["options"], GlyphKind::Ring, !on, pfg)
                .size(m.px(28.0), m.px(28.0))
                .px(0.0),
        );
    preview = if on {
        preview.fill(ink)
    } else {
        preview.border(m.px(2.0), ink)
    };
    if on {
        let mut eq = row().gap(m.px(3.0)).items_end().h(m.px(18.0));
        for (rest, ahead) in [(10.0, 0.0), (18.0, 0.3), (8.0, 0.6), (14.0, 0.15)] {
            let h = if motion::still() {
                rest
            } else {
                18.0 * motion::eq_bar(st.now, 0.9, ahead)
            };
            eq = eq.child(el().size(m.px(4.0), m.px(h)).radius(m.px(2.0)).fill(bg));
        }
        preview = preview.child(eq);
    }
    preview = preview.child(
        text("Preview")
            .font(body(m.px(17.0), 700.0))
            .color(pfg)
            .nowrap(),
    );
    if focused == Some(GrFocus::Preview) {
        preview = preview.focus_outline(m.px(3.0), m.px(3.0), ink);
    }

    col()
        .w(m.px(440.0))
        .h_full()
        .padding(m.px(24.0))
        .gap(m.px(18.0))
        .radius(m.px(R_CARD))
        .fill(bg)
        .child(row().w_full().justify_center().child(cover))
        .child(
            col()
                .gap(m.px(4.0))
                .min_w(0.0)
                .child(meta)
                .child(motion::marquee(
                    m,
                    format!("gr_title:{}", song.title),
                    title,
                ))
                .child(motion::marquee(
                    m,
                    format!("gr_artist:{}", song.artist),
                    artist,
                )),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .justify_end()
                .gap(m.px(10.0))
                .child(adjust)
                .child(preview),
        )
}

fn arrow(m: StageMetrics, left: bool, color: Color) -> El {
    canvas(Shape::new().view_box(12.0, 14.0).stroke_svg(
        if left { "M9 1 3 7l6 6" } else { "m3 1 6 6-6 6" },
        m.px(2.6 * 10.0 / 12.0),
        LineCap::Round,
        color,
    ))
    .size(m.px(10.0), m.px(12.0))
}

/// `MicTag` variant dot: the mic's colour with a mic, or the singer's emoji.
fn mic_tag(
    m: StageMetrics,
    assets: &AssetBank,
    color: Color,
    emoji_ch: Option<&str>,
    size: f32,
    missing: bool,
    identify: bool,
) -> El {
    let mut d = el().size(m.px(size), m.px(size)).radius(R_PILL).center();
    d = if missing {
        d.border(m.px(2.0), color).border_dash(m.px(5.0), m.px(4.0))
    } else {
        d.fill(color)
    };
    if identify {
        d = el()
            .size(m.px(size), m.px(size))
            .child(motion::ident_ring(m, color, size))
            .child(d);
    }
    let ink = if missing { color } else { tokens::ink() };
    if let Some(px) = emoji_ch.and_then(|e| assets.emoji_pixels(e)) {
        d = d.child(emoji(&px, m.px(size * 0.62)));
    } else {
        d = d.child(mic_glyph(m, size, ink));
    }
    d
}

/// The row a dragged one left behind, where it will land.
fn gap_row(m: StageMetrics, mcol: Color) -> El {
    el().key("gr_gap")
        .w_full()
        .h(m.px(68.0))
        .radius(m.px(R_L))
        .border(m.px(2.0), tokens::with_alpha(mcol, 0.55))
        .border_dash(m.px(6.0), m.px(4.0))
}

/// `copy`: the one under the mouse.
pub fn singer_row(
    m: StageMetrics,
    assets: &AssetBank,
    st: &GetReadyState,
    slot: &GetReadySlot,
    focus: bool,
    copy: bool,
) -> El {
    let mic = st.mic(slot.mic_number);
    let mcol = mic
        .map(|x| mic_color(&mic_color_name(x)))
        .unwrap_or_else(|| mic_color("grey"));
    let missing = mic.is_none_or(|x| !x.connected || x.status == MicStatus::Missing);
    let identify = mic.is_some_and(|x| x.status == MicStatus::NeedsIdentifying);
    let is_held = st.held.as_ref().is_some_and(|h| h.0 == slot.mic_number);
    let pose = if copy {
        singer_rows::Pose {
            lift: 1.0,
            ..Default::default()
        }
    } else {
        st.rows.pose(slot.mic_number)
    };
    let level = level_of(slot.difficulty);
    let who = slot.singer.clone().unwrap_or_else(|| "Guest".into());
    let emojis = st.round_emojis();
    let emoji_ch = emojis.get(&slot.mic_number).map(String::as_str);
    let mut grip = Shape::new().view_box(14.0, 22.0);
    for (x, y) in [
        (4.0, 4.0),
        (10.0, 4.0),
        (4.0, 11.0),
        (10.0, 11.0),
        (4.0, 18.0),
        (10.0, 18.0),
    ] {
        grip = grip.fill_svg(
            &format!("M{} {}a2 2 0 1 0 0.001 0z", x - 2.0, y),
            if is_held { mcol } else { tokens::line() },
        );
    }
    let mic_n = slot.mic_number;
    let mut name_col = drags_row(m, col(), mic_n, 96.0)
        .key("name")
        .cursor(Cursor::Pointer)
        .on_press(move |a: &mut EncoreApp| {
            if row_pressed(a, mic_n) {
                open_names(a, mic_n);
            }
        })
        .grow(1.0)
        .min_w(0.0)
        .px(m.px(10.0))
        .py(m.px(2.0))
        .child(
            text(&who)
                .font(display_tracked(m.px(24.0), 800.0, -0.02))
                .color(if slot.singer.is_some() {
                    tokens::ivory()
                } else {
                    tokens::text_2()
                })
                .nowrap()
                .truncate(),
        );
    if missing {
        name_col = name_col.child(
            text("Mic not connected")
                .font(body(m.px(14.0), 600.0))
                .color(mcol)
                .nowrap(),
        );
    } else if identify {
        name_col = name_col.child(
            text("Say something into it to find it")
                .font(body(m.px(14.0), 600.0))
                .color(mcol)
                .nowrap(),
        );
    }
    let mut bars = row().gap(m.px(3.0));
    for k in 0..3 {
        bars = bars.child(el().size(m.px(16.0), m.px(4.0)).radius(m.px(2.0)).fill(
            if k <= level && pose.bars > k as f32 {
                tokens::ivory()
            } else {
                hex("#3a342f")
            },
        ));
    }
    let diff = row()
        .w(m.px(176.0))
        .gap(m.px(2.0))
        .center_y()
        .child(
            el().size(m.px(28.0), m.px(36.0))
                .center()
                .opacity(if level == 0 { 0.3 } else { 1.0 })
                .cursor(Cursor::Pointer)
                .on_press(move |a: &mut EncoreApp| step_level(a, mic_n, -1))
                .child(arrow(m, true, tokens::text_4())),
        )
        .child(
            col()
                .grow(1.0)
                .items_center()
                .gap(m.px(5.0))
                .child(
                    text(LEVELS[level])
                        .font(body(m.px(16.0), 700.0))
                        .color(tokens::ivory())
                        .nowrap(),
                )
                .child(bars),
        )
        .child(
            el().size(m.px(28.0), m.px(36.0))
                .center()
                .opacity(if level == 2 { 0.3 } else { 1.0 })
                .cursor(Cursor::Pointer)
                .on_press(move |a: &mut EncoreApp| step_level(a, mic_n, 1))
                .child(arrow(m, false, tokens::text_4())),
        );
    let remove_btn = el()
        .size(m.px(36.0), m.px(36.0))
        .radius(m.px(10.0))
        .fill(tokens::raised_2())
        .center()
        .cursor(Cursor::Pointer)
        .on_press(move |a: &mut EncoreApp| remove(a, mic_n))
        .child(
            canvas(Shape::new().view_box(14.0, 14.0).stroke_svg(
                "M2 2l10 10M12 2 2 12",
                m.px(2.2),
                LineCap::Round,
                hex("#CFC7BC"),
            ))
            .size(m.px(14.0), m.px(14.0)),
        );
    let mut r = row()
        .key(format!("gr_slot_{mic_n}"))
        .w_full()
        .h(m.px(68.0))
        .gap(m.px(10.0))
        .pl(m.px(4.0))
        .pr(m.px(12.0))
        .radius(m.px(R_L))
        .fill(moves::mix(tokens::raised(), hex("#3a3330"), pose.lift))
        .center_y()
        .cursor(if is_held {
            Cursor::Grabbing
        } else {
            Cursor::Grab
        })
        .on_mouse_enter(move |a| hover_focus(a, GrFocus::Slot(mic_n)))
        .on_press(move |a: &mut EncoreApp| {
            row_pressed(a, mic_n);
        });
    r = drags_row(m, r, mic_n, 0.0);
    if !copy && !missing {
        r = r.child(
            motion::levelling(el().key("voice"), 0.12)
                .absolute(0.0, 0.0)
                .w_frac(
                    st.levels
                        .get(&mic_n)
                        .copied()
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0),
                )
                .h_full()
                .radius(m.px(R_L))
                .fill(tokens::with_alpha(mcol, 0.38)),
        );
    }
    let mut mic_btn = drags_row(m, el(), mic_n, 46.0)
        .key("mic")
        .radius(R_PILL)
        .cursor(Cursor::Pointer)
        .on_press(move |a: &mut EncoreApp| {
            if row_pressed(a, mic_n) {
                open_change_mic(a, mic_n);
            }
        })
        .child(mic_tag(m, assets, mcol, emoji_ch, 40.0, missing, identify));
    if st.held.is_none() {
        mic_btn = mic_btn.hover_scale(1.06);
    }
    r = r
        .child(
            drags_row(m, el(), mic_n, 4.0)
                .key("grip")
                .size(m.px(32.0), m.px(44.0))
                .center()
                .cursor(Cursor::Grab)
                .on_press(move |a: &mut EncoreApp| {
                    if a.get_ready.held.as_ref().is_some_and(|h| h.0 == mic_n) {
                        a.get_ready.held = None;
                        let slots = a.get_ready.data.slots.clone();
                        a.get_ready.commit(&a.backend, slots);
                    } else if row_pressed(a, mic_n) {
                        pick_up(a, mic_n);
                    }
                })
                .child(canvas(grip).size(m.px(14.0), m.px(22.0))),
        )
        .child(mic_btn)
        .child(name_col)
        .child(diff)
        .child(remove_btn);
    if pose.lift > 0.0 {
        r = r
            .outline(
                m.px(3.0),
                m.px(2.0),
                moves::mix(
                    if focus {
                        tokens::ivory()
                    } else {
                        tokens::with_alpha(mcol, 0.0)
                    },
                    mcol,
                    pose.lift,
                ),
            )
            .drop_shadow(
                0.0,
                m.px(18.0),
                m.px(36.0),
                hexa("#000000", 0.55 * pose.lift),
            )
            .scale(1.0 + 0.015 * pose.lift);
    } else if focus {
        r = r.focus_outline(m.px(3.0), m.px(2.0), tokens::ivory());
    }
    if pose != Default::default() {
        r = r
            .offset(m.px(pose.x), m.px(pose.y - 4.0 * pose.lift))
            .opacity(pose.shown);
    }
    r
}

fn singers(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    st: &GetReadyState,
    show_focus: bool,
    event_name: Option<&str>,
    rows_away: bool,
) -> El {
    let focused = if show_focus { Some(st.focused()) } else { None };
    let held_slot = st
        .held
        .as_ref()
        .and_then(|h| st.data.slots.iter().find(|s| s.mic_number == h.0));
    let head_hint = match held_slot {
        Some(s) => row()
            .gap(m.px(8.0))
            .center_y()
            .child(
                text(format!(
                    "Moving {} — place with",
                    s.singer.clone().unwrap_or_else(|| "the guest".into())
                ))
                .font(body(m.px(17.0), 400.0))
                .color(tokens::text_3())
                .nowrap(),
            )
            .child(glyph_el(
                m,
                input,
                &["secondary"],
                GlyphKind::Ring,
                false,
                tokens::text_3(),
            )),
        None => row().child(
            text("Each singer picks a mic")
                .font(body(m.px(17.0), 400.0))
                .color(tokens::text_3())
                .nowrap(),
        ),
    };
    let head = row()
        .w_full()
        .h(m.px(40.0))
        .justify_between()
        .items_baseline()
        .child(
            text("Who sings what?")
                .font(display_tracked(m.px(34.0), 800.0, -0.02))
                .color(tokens::ivory())
                .nowrap(),
        )
        .child(head_hint);

    let can_add = !st.free_mics().is_empty();
    let n = st.data.parts.len().max(1);
    let copy = st.rows.copy_at(n);
    let mut parts_row = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(m.px(20.0))
        .items_start();
    let fallback = [GetReadyPart {
        part_index: 0,
        name_from_file: None,
        voice_label: None,
    }];
    let parts: &[GetReadyPart] = if st.data.parts.is_empty() {
        &fallback
    } else {
        &st.data.parts
    };
    for (p, part) in parts.iter().enumerate() {
        let (name, note) = if n == 1 {
            (
                "Everyone".to_string(),
                "one melody, sung together".to_string(),
            )
        } else {
            (
                part.name_from_file
                    .clone()
                    .unwrap_or_else(|| format!("Part {}", p + 1)),
                part.voice_label
                    .as_ref()
                    .map(|v| format!("{} voice", v.as_str()))
                    .unwrap_or_default(),
            )
        };
        let rows: Vec<&GetReadySlot> = st.data.slots.iter().filter(|s| s.part_index == p).collect();
        let count = format!(
            "{} {}",
            rows.len(),
            if rows.len() == 1 { "singer" } else { "singers" }
        );
        let mut left = row().gap(m.px(12.0)).items_baseline().min_w(0.0).child(
            text(&name)
                .font(display_tracked(m.px(30.0), 800.0, -0.02))
                .color(tokens::ivory())
                .nowrap(),
        );
        if !note.is_empty() {
            left = left.child(
                text(&note)
                    .font(body(m.px(15.0), 400.0))
                    .color(tokens::text_3())
                    .nowrap(),
            );
        }
        let part_head = row()
            .w_full()
            .px(m.px(4.0))
            .pb(m.px(6.0))
            .justify_between()
            .items_baseline()
            .child(left)
            .child(
                text(count)
                    .font(body(m.px(15.0), 600.0))
                    .color(tokens::text_3())
                    .nowrap(),
            );
        let target = held_slot.is_some_and(|h| st.duet && h.part_index == p);
        let mut box_ = col()
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .radius(m.px(24.0))
            .padding(m.px(20.0))
            .gap(m.px(10.0))
            .fill(if target {
                hex("#241f1b")
            } else {
                tokens::panel()
            })
            .child(part_head);
        for s in &rows {
            let mic = s.mic_number;
            let dragged = copy.is_some_and(|c| c.0 == mic);
            let r = if dragged {
                let at = st.rows.pose(mic);
                gap_row(
                    m,
                    st.mic(mic)
                        .map_or_else(|| mic_color("grey"), |x| mic_color(&mic_color_name(x))),
                )
                .offset(m.px(at.x), m.px(at.y))
            } else {
                singer_row(m, assets, st, s, focused == Some(GrFocus::Slot(mic)), false)
            };
            let r = r.on_layout(move |a: &mut EncoreApp, r| {
                a.get_ready.row_rects.insert(mic, r);
            });
            box_ = box_.child(if rows_away { r.opacity(0.0) } else { r });
        }
        // The copy stays in the box where the press began, so the drag keeps its element
        if let (Some((mic, home, x, y)), Some(s)) = (copy, held_slot) {
            if home == p && s.mic_number == mic {
                let w = singer_rows::row_w(n);
                box_ = box_.child(
                    singer_row(m, assets, st, s, false, true)
                        .absolute(m.px(x), m.px(y))
                        .w(m.px(w))
                        .raise(),
                );
            }
        }
        if rows.is_empty() {
            box_ = box_.child(
                el().w_full().h(m.px(64.0)).center().child(
                    text("Nobody on this part yet")
                        .font(body(m.px(16.0), 400.0))
                        .color(tokens::text_4())
                        .nowrap(),
                ),
            );
        }
        let add_focus = focused == Some(GrFocus::Add(p));
        let mut add = el()
            .key(format!("gr_add_{p}"))
            .w_full()
            .h(m.px(52.0))
            .radius(m.px(R_L))
            .border(
                m.px(2.0),
                if can_add {
                    tokens::line()
                } else {
                    tokens::rule()
                },
            )
            .border_dash(m.px(6.0), m.px(4.0))
            .center()
            .child(
                text(if can_add {
                    "+ Add singer"
                } else {
                    "All mics are taken"
                })
                .font(body(m.px(16.0), 600.0))
                .color(if can_add {
                    tokens::text_2()
                } else {
                    tokens::line()
                })
                .nowrap(),
            );
        if can_add {
            add = add
                .cursor(Cursor::Pointer)
                .on_mouse_enter(move |a| hover_focus(a, GrFocus::Add(p)))
                .on_press(move |a: &mut EncoreApp| add_singer(a, p));
        }
        if add_focus && can_add {
            add = add.focus_outline(m.px(3.0), m.px(2.0), tokens::ivory());
        }
        box_ = box_.child(add);
        parts_row = parts_row.child(box_);
    }

    let free = st.free_mics().len();
    let mut bench = row()
        .w_full()
        .gap(m.px(16.0))
        .pt(m.px(10.0))
        .pb(m.px(10.0))
        .pr(m.px(10.0))
        .pl(m.px(20.0))
        .radius(m.px(R_XL))
        .fill(tokens::panel())
        .center_y()
        .child(
            text(if free > 0 {
                format!("{free} {} free", if free == 1 { "mic" } else { "mics" })
            } else {
                "All mics in use".into()
            })
            .font(body(m.px(15.0), 400.0))
            .color(tokens::text_4())
            .nowrap()
            .grow(1.0),
        );
    if let Some(ev) = event_name {
        let guests = st.data.slots.iter().any(|s| s.singer.is_none());
        bench = bench.child(
            row()
                .gap(m.px(8.0))
                .center_y()
                .child(
                    el().size(m.px(8.0), m.px(8.0))
                        .radius(R_PILL)
                        .fill(hex("#3ecf8e")),
                )
                .child(
                    text(if guests {
                        format!("Guests don't count for {ev}")
                    } else {
                        format!("Counts for {ev}")
                    })
                    .font(body(m.px(15.0), 400.0))
                    .color(tokens::text_3())
                    .nowrap(),
                ),
        );
    }
    // The start glyph: a dark pill with the legend
    let glyph_label = input.glyph_name(crate::input::GlyphAction::Menu);
    let start_glyph = el()
        .h(m.px(34.0))
        .min_w(m.px(34.0))
        .px(m.px(10.0))
        .radius(R_PILL)
        .fill(tokens::ink())
        .center()
        .child(
            text(glyph_label)
                .font(ls(lh(body(m.px(12.0), 700.0), 1.0), 0.06))
                .color(tokens::ivory())
                .nowrap(),
        );
    let mut start_btn = row()
        .key("gr_start")
        .h(m.px(52.0))
        .pl(m.px(8.0))
        .pr(m.px(24.0))
        .gap(m.px(12.0))
        .radius(R_PILL)
        .fill(tokens::ivory())
        .center_y()
        .cursor(Cursor::Pointer)
        .on_mouse_enter(|a| hover_focus(a, GrFocus::Start))
        .on_press(start)
        .child(start_glyph)
        .child(
            text(if st.data.slots.is_empty() {
                "Start without singers"
            } else {
                "Start singing"
            })
            .font(display_tracked(m.px(22.0), 800.0, -0.02))
            .color(tokens::ink())
            .nowrap(),
        );
    if focused == Some(GrFocus::Start) {
        start_btn = start_btn.focus_outline(m.px(4.0), m.px(4.0), tokens::ivory());
    }
    bench = bench.child(motion::gives(
        start_btn,
        "gr_start",
        focused == Some(GrFocus::Start),
    ));

    col()
        .w_full()
        .h_full()
        .gap(m.px(20.0))
        .child(head)
        .child(parts_row)
        .child(bench)
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    song: &LibrarySongItem,
    st: &GetReadyState,
    event_name: Option<&str>,
    parts: Parts,
) -> El {
    // The mouse shows no rings here
    let show_focus = st.held.is_none() && input.show_focus_ring();
    let steps = {
        let rule = || el().size(m.px(28.0), m.px(2.0)).fill(tokens::rule());
        let step = |l: &str| {
            text(l)
                .font(body(m.px(18.0), 600.0))
                .color(tokens::text_4())
                .nowrap()
        };
        row()
            .gap(m.px(14.0))
            .center_y()
            .child(step("Pick a song"))
            .child(rule())
            .child(
                el().px(m.px(18.0))
                    .py(m.px(8.0))
                    .radius(R_PILL)
                    .fill(tokens::raised_2())
                    .child(
                        text("Get ready")
                            .font(body(m.px(18.0), 600.0))
                            .color(tokens::ivory())
                            .nowrap(),
                    ),
            )
            .child(rule())
            .child(step("Sing"))
    };
    let top = el().w_full().h(m.px(64.0)).center().child(steps);
    let main = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(m.px(48.0))
        .child(stage_part(
            m,
            el().w(m.px(440.0)).h_full(),
            card(m, assets, input, song, st, show_focus),
            parts.card,
            parts.card_x,
        ))
        .child(stage_part(
            m,
            el().grow(1.0).min_w(0.0).h_full(),
            singers(
                m,
                assets,
                input,
                st,
                show_focus,
                event_name,
                parts.rows_away,
            ),
            parts.body,
            parts.body_x,
        ));

    // Hints
    let focused = st.focused();
    let mut lh_ = row().gap(m.px(28.0)).center_y();
    if st.adjusting.is_some() {
        lh_ = lh_
            .child(hint_el(m, input, &["move"], "Adjust", false))
            .child(hint_el(m, input, &["confirm"], "Done", false))
            .child(hint_el(m, input, &["back"], "Cancel", false));
    } else if st.held.is_some() {
        lh_ = lh_
            .child(hint_el(
                m,
                input,
                &["move"],
                if st.duet {
                    "Move up, down, between parts"
                } else {
                    "Move up or down"
                },
                false,
            ))
            .child(hint_el(m, input, &["secondary"], "Place", false))
            .child(hint_el(m, input, &["back"], "Put back", false));
    } else {
        lh_ = lh_.child(hint_el(m, input, &["move"], "Move", false));
        match focused {
            GrFocus::Key | GrFocus::Singers => {
                lh_ = lh_.child(hint_el(m, input, &["confirm"], "Adjust", false))
            }
            GrFocus::Vocals if st.data.has_vocal_track => {
                lh_ = lh_.child(hint_el(m, input, &["confirm"], "Adjust", false))
            }
            GrFocus::Vocals if st.split == Some(Split::NotQueued) => {
                lh_ = lh_.child(hint_el(m, input, &["confirm"], "Split vocals", false))
            }
            GrFocus::Slot(_) => {
                lh_ = lh_
                    .child(hint_el(m, input, &["confirm"], "Singer", false))
                    .child(hint_el(m, input, &["prev", "next"], "Difficulty", false))
                    .child(hint_el(m, input, &["secondary"], "Pick up", false))
                    .child(hint_el(m, input, &["search"], "Remove", false));
            }
            GrFocus::Add(_) => {
                lh_ = lh_.child(hint_el(m, input, &["confirm"], "Add singer", false))
            }
            GrFocus::Start => lh_ = lh_.child(hint_el(m, input, &["confirm"], "Start", false)),
            _ => {}
        }
        lh_ = lh_.child(hint_el(m, input, &["back"], "Back", false));
    }
    let mut hints = row()
        .w_full()
        .h(m.px(30.0))
        .justify_between()
        .center_y()
        .child(lh_);
    if st.adjusting.is_none() {
        hints = hints.child(
            row()
                .gap(m.px(28.0))
                .center_y()
                .child(hint_el(m, input, &["jumpPrev", "jumpNext"], "Key", false))
                .child(hint_el(m, input, &["options"], "Preview", false))
                .child(hint_el(m, input, &["menu"], "Start", false)),
        );
    }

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
            top,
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
    let root = el().w_full().h_full().child(frame);
    if !parts.ground {
        return root;
    }
    stage_shell(assets, true, root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_only_counts_down() {
        assert_eq!(
            (split_time(0.2), split_time(59.4), split_time(61.0)),
            ("1 s".into(), "1 min".into(), "2 min".into())
        );
        // First estimate, a sooner one, a little later one, a much later one
        assert_eq!(ready_at(None, 100.0, 40.0), 140.0);
        assert_eq!(ready_at(Some(140.0), 105.0, 30.0), 135.0);
        assert_eq!(ready_at(Some(140.0), 110.0, 40.0), 140.0);
        assert_eq!(ready_at(Some(140.0), 110.0, 200.0), 310.0);
    }
}
