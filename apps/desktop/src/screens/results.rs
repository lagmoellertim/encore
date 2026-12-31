//! Results: the singers' rows, the standings, the bench, the song's card and the score chart. Px at 1920×1080.

use crate::app::EncoreApp;
use crate::backend::get_ready_data::mic_color_name;
use crate::backend::singing::{SingSessionResult, SingSlotResult, Singer};
use crate::backend::LibrarySongItem;
use crate::design::assets::AssetBank;
use crate::design::emojis::round_emojis;
use crate::design::kit::{emoji, hint_el, icon, mic_glyph, stage_shell, star, FocusRing};
use crate::design::pickers::{self, NameEvent};
use crate::design::stage::{stage_h, stage_w, StageMetrics};
use crate::design::tokens::{
    self, body, card_color, display_tracked, hexa, lh, ls, mic_color, R_CARD, R_L, R_M, R_PILL,
    R_XL,
};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::sing::format_thousands;
use crate::shell::{ShellAction, ShellTransition};
use encore_core::scoring::RatingGrade;
use encore_core::Difficulty;
use rune::{canvas, col, el, row, text, Color, Cursor, El, LineCap, Shape, SurfaceFit};
use std::collections::HashMap;
const COLUMNS: usize = 140;
const SMOOTH: usize = 4;

pub fn sample_series(points: &[(f64, u32)], duration_ms: f64, final_score: u32) -> Vec<f32> {
    let dur = duration_ms.max(1.0);
    let mut raw = Vec::with_capacity(COLUMNS + 1);
    let mut k = 0usize;
    let mut v = 0.0_f32;
    let fin = final_score as f32;
    for i in 0..=COLUMNS {
        let t = (i as f64 / COLUMNS as f64) * dur;
        while k < points.len() && points[k].0 <= t {
            v = points[k].1 as f32;
            k += 1;
        }
        raw.push(v.clamp(0.0, fin));
    }
    raw[COLUMNS] = fin;
    for i in 1..=COLUMNS {
        raw[i] = raw[i].max(raw[i - 1].min(fin));
    }
    // Two passes of a moving average: one alone leaves a corner at every step
    let n = raw.len() - 1;
    let mut out = raw;
    for _ in 0..2 {
        let from = out.clone();
        for (i, o) in out.iter_mut().enumerate() {
            let r = SMOOTH.min(i).min(n - i);
            *o = from[i - r..=i + r].iter().sum::<f32>() / (2 * r + 1) as f32;
        }
    }
    for i in 1..=n {
        out[i] = out[i].max(out[i - 1]);
    }
    out
}

pub fn scale_top(best: u32) -> u32 {
    for step in [1000, 2000, 3000, 4000, 5000, 6000, 8000, 10000] {
        if step as f32 >= best as f32 * 1.06 {
            return step;
        }
    }
    10000
}

/// A grid line's label: 2,500 is "2.5k", 750 is "750" (at most two decimals, no trailing zeros).
pub fn grid_label(v: u32) -> String {
    if v < 1000 {
        return v.to_string();
    }
    let k = format!("{:.2}", v as f32 / 1000.0);
    format!("{}k", k.trim_end_matches('0').trim_end_matches('.'))
}

/// The score at sweep position `p` (0 at the song's start, 1 at its end), on a straight line between two samples.
pub fn value_at(vals: &[f32], p: f32) -> f32 {
    let at = p.clamp(0.0, 1.0) * COLUMNS as f32;
    let i = at.floor() as usize;
    let a = vals.get(i.min(COLUMNS)).copied().unwrap_or(0.0);
    let b = vals.get((i + 1).min(COLUMNS)).copied().unwrap_or(a);
    a + (b - a) * (at - i as f32)
}

/// The sweep's pace: slow off the start, quick through the middle, settling into the end.
pub fn ease_in_out(x: f32) -> f32 {
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

/// The race order: a row moves past the one above it only when it leads by more than `margin`.
pub fn race_order(prev: &[u32], value: impl Fn(u32) -> f32, margin: f32) -> Vec<u32> {
    let mut order = prev.to_vec();
    let mut moved = true;
    while moved {
        moved = false;
        for i in 0..order.len().saturating_sub(1) {
            if value(order[i + 1]) > value(order[i]) + margin {
                order.swap(i, i + 1);
                moved = true;
            }
        }
    }
    order
}

/// Moves labels apart so no two are closer than `gap`, keeping their order and staying inside [lo, hi].
pub fn spread(ys: &[f32], gap: f32, lo: f32, hi: f32) -> Vec<f32> {
    let mut order: Vec<(f32, usize)> = ys.iter().map(|y| y.max(lo)).zip(0..).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    for k in 1..order.len() {
        order[k].0 = order[k].0.max(order[k - 1].0 + gap);
    }
    let over = order.last().map(|o| o.0 - hi).unwrap_or(0.0);
    if over > 0.0 {
        order.iter_mut().for_each(|o| o.0 -= over);
    }
    for k in (0..order.len().saturating_sub(1)).rev() {
        order[k].0 = order[k].0.min(order[k + 1].0 - gap);
    }
    let mut out = vec![0.0; ys.len()];
    for (y, i) in order {
        out[i] = y.max(lo);
    }
    out
}

/// Moves a chart pill (its place and speed) towards `to` on a quick spring that settles in about 150 ms, in small
/// fixed steps so a slow frame doesn't throw it off.
pub fn spring_step((mut x, mut v): (f32, f32), to: f32, dt: f32) -> (f32, f32) {
    const PULL: f32 = 30.0;
    const DAMP: f32 = 0.62;
    let steps = (dt * 240.0).ceil().max(1.0);
    let h = dt / steps;
    for _ in 0..steps as usize {
        v += (PULL * PULL * (to - x) - 2.0 * DAMP * PULL * v) * h;
        x += v * h;
    }
    (x, v)
}

/* ---------------- State (ResultsScreen) ---------------- */

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResFocus {
    Mic(u32),
    Back,
    Again,
}

/// What Results shows: the session's result (`result_get`), each mic's colour and emoji, and how the scores went.
pub struct ResultsState {
    pub result: Option<SingSessionResult>,
    pub colors: HashMap<u32, Color>,
    pub color_names: HashMap<u32, String>,
    pub emojis: HashMap<u32, String>,
    pub progress: HashMap<u32, Vec<(f64, u32)>>,
    pub duration_ms: f64,
    pub part_names: Vec<String>,
    /// The song's play count and best ever (score, who, new this round) from `library_song`.
    pub plays: Option<u32>,
    pub best: Option<(u32, Option<String>, bool)>,
    pub focus: ResFocus,
    pub entered_at: f64,
    pub music_started: bool,
    /// The race: the sweep (0 to 1), when it ended, whether it was skipped, and the order shown per part.
    pub p: f32,
    pub skipped: bool,
    pub done_at: Option<f64>,
    pub order: Vec<Vec<u32>>,
    pub last_swap: f64,
    /// Rows changing places: the place each came from, when, and whether it moved up (drawn over the others).
    pub slides: HashMap<u32, (usize, f64, bool)>,
    /// Where each mic's score pill stands on the chart, in places from the top, and how fast it moves.
    pub pills: HashMap<u32, (f32, f32)>,
    /// The runtime clock, for the drawing.
    pub now: f64,
    /// The names shown for singers named here (a Guest shows the mic's colour), and the mics given a real one.
    pub named: HashMap<u32, String>,
    pub given: Vec<u32>,
    /// The saved round, when it was sung (a made-up one has none), and the session it counts for.
    pub round_id: Option<String>,
    pub session: Option<String>,
}

impl Default for ResultsState {
    fn default() -> Self {
        Self {
            result: None,
            colors: HashMap::new(),
            color_names: HashMap::new(),
            emojis: HashMap::new(),
            progress: HashMap::new(),
            duration_ms: 0.0,
            part_names: Vec::new(),
            plays: None,
            best: None,
            focus: ResFocus::Back,
            entered_at: 0.0,
            music_started: false,
            p: 0.0,
            skipped: false,
            done_at: None,
            order: Vec::new(),
            last_swap: 0.0,
            slides: HashMap::new(),
            pills: HashMap::new(),
            now: 0.0,
            named: HashMap::new(),
            given: Vec::new(),
            round_id: None,
            session: None,
        }
    }
}

const MAX_SCORE: f32 = 10_000.0;
const CROWDED: usize = 6;

/// The race: how long the sweep runs, how long an order holds after a swap, and the lead that overtakes.
const RACE_S: f64 = 8.0;
const HOLD_S: f64 = 0.5;
const LEAD: f32 = 0.015;
/// The share of the chart's scale somebody has to reach before its places count.
const SETTLED: f32 = 0.03;
const SLIDE_S: f64 = 0.5;

/// The sweep waits until the rows are in.
fn race_delay(singers: usize) -> f64 {
    0.45 + singers as f64 * 0.14
}

impl ResultsState {
    /// The scored singers and a song length: there is a chart, and the rows race along it.
    fn racing(&self) -> bool {
        self.duration_ms > 0.0
            && self
                .result
                .as_ref()
                .is_some_and(|r| r.slots.iter().any(|s| s.received_frames))
    }

    fn in_race(&self) -> bool {
        self.racing() && self.done_at.is_none()
    }

    fn samples(&self, slot: &SingSlotResult) -> Vec<f32> {
        let pts = self
            .progress
            .get(&slot.mic_number)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        sample_series(pts, self.duration_ms, slot.stats.score)
    }

    /// The best score of the round.
    fn best_score(&self) -> u32 {
        self.result
            .iter()
            .flat_map(|r| &r.slots)
            .filter(|s| s.received_frames)
            .map(|s| s.stats.score)
            .max()
            .unwrap_or(0)
    }

    /// The scored mics and their scores at the sweep.
    fn standing(&self) -> Vec<(u32, f32)> {
        self.result
            .iter()
            .flat_map(|r| &r.slots)
            .filter(|s| s.received_frames)
            .map(|s| {
                let v = if self.done_at.is_some() {
                    s.stats.score as f32
                } else {
                    value_at(&self.samples(s), self.p)
                };
                (s.mic_number, v)
            })
            .collect()
    }

    /// Whether somebody is really ahead on the chart: until then the places hold, so the start doesn't flicker.
    fn settled(&self) -> bool {
        let least = scale_top(self.best_score()) as f32 * SETTLED;
        self.standing().iter().any(|s| s.1 > least)
    }

    /// The chart's places now, first to last (in mic order until somebody is ahead).
    fn places(&self) -> Vec<u32> {
        let mut at = self.standing();
        at.sort_by_key(|s| s.0);
        if self.settled() {
            at.sort_by(|a, b| b.1.total_cmp(&a.1));
        }
        at.into_iter().map(|s| s.0).collect()
    }

    /// Moves the race on; whether anything on the screen still moves.
    fn tick(&mut self, t: f64, still: bool) -> bool {
        let dt = (t - self.now) as f32;
        let moves = self.run_race(t, still);
        for (place, mic) in self.places().into_iter().enumerate() {
            let to = place as f32;
            let pill = self.pills.entry(mic).or_insert((to, 0.0));
            // After a long gap (held, skipped) a pill is just in its place
            *pill = if still || dt > 0.1 {
                (to, 0.0)
            } else {
                spring_step(*pill, to, dt.max(0.0))
            };
        }
        moves
    }

    fn run_race(&mut self, t: f64, still: bool) -> bool {
        self.now = t;
        let Some(res) = self.result.clone() else {
            return false;
        };
        let since = t - self.entered_at;
        if !self.racing() {
            self.p = 1.0;
            if self.done_at.is_none() {
                self.done_at = Some(self.entered_at);
            }
            return !still && since < 3.0;
        }
        let parts = res.slots.iter().map(|s| s.part_index).max().unwrap_or(0) + 1;
        if self.order.len() != parts {
            self.order = (0..parts)
                .map(|p| {
                    let mut v: Vec<(bool, u32)> = res
                        .slots
                        .iter()
                        .filter(|s| s.part_index == p)
                        .map(|s| (!s.received_frames, s.mic_number))
                        .collect();
                    v.sort();
                    v.into_iter().map(|x| x.1).collect()
                })
                .collect();
        }
        if let Some(at) = self.done_at {
            return !still && t - at < 1.2;
        }
        let delay = race_delay(res.slots.len());
        let x = if still || self.skipped {
            1.0
        } else {
            ((since - delay) / RACE_S).clamp(0.0, 1.0)
        };
        self.p = ease_in_out(x as f32);
        let mut next = self.order.clone();
        if x >= 1.0 {
            self.p = 1.0;
            self.done_at = Some(t);
            let rk = ranks(&res.slots);
            // Singers who tie keep the order the race left them in (a stable sort)
            for ord in &mut next {
                ord.sort_by_key(|m| rk.get(m).copied().unwrap_or(99));
            }
        } else if t - self.last_swap >= HOLD_S {
            let live: HashMap<u32, f32> = res
                .slots
                .iter()
                .filter(|s| s.received_frames)
                .map(|s| (s.mic_number, value_at(&self.samples(s), self.p)))
                .collect();
            let best = res
                .slots
                .iter()
                .filter(|s| s.received_frames)
                .map(|s| s.stats.score)
                .max()
                .unwrap_or(0);
            let margin = scale_top(best) as f32 * LEAD;
            for ord in &mut next {
                // Unscored rows stay last: they never lead
                *ord = race_order(ord, |m| live.get(&m).copied().unwrap_or(-1.0), margin);
            }
        }
        if next != self.order {
            for (old, new) in self.order.iter().zip(&next) {
                for (to, mic) in new.iter().enumerate() {
                    let from = old.iter().position(|m| m == mic).unwrap_or(to);
                    if from != to && !still {
                        self.slides.insert(*mic, (from, t, to < from));
                    }
                }
            }
            self.order = next;
            self.last_swap = t;
        }
        !still
    }
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` at `x`.
pub fn bezier(x: f32, c: [f32; 4]) -> f32 {
    let f = |t: f32, a: f32, b: f32| {
        3.0 * (1.0 - t).powi(2) * t * a + 3.0 * (1.0 - t) * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..18 {
        let mid = (lo + hi) / 2.0;
        if f(mid, c[0], c[2]) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    f((lo + hi) / 2.0, c[1], c[3])
}

/// Encore's ease-out, from 0 to 1 over `dur` seconds after `delay`.
pub fn ease_out(since: f64, delay: f64, dur: f64) -> f32 {
    let x = ((since - delay) / dur).clamp(0.0, 1.0) as f32;
    if x >= 1.0 {
        1.0
    } else {
        bezier(x, [0.2, 0.8, 0.2, 1.0])
    }
}

/// `encr-pop-in`: a title popping in once the race is over.
fn pop_in(e: El, since: f64) -> El {
    let x = (since / 0.5).clamp(0.0, 1.0) as f32;
    if x >= 1.0 {
        return e;
    }
    let k = bezier(x, [0.2, 1.6, 0.4, 1.0]);
    e.opacity(k.clamp(0.0, 1.0)).scale(0.6 + 0.4 * k)
}

struct ResRow<'a> {
    slot: &'a SingSlotResult,
    name: String,
    anonymous: bool,
    scored: bool,
    notes: f32,
    rank: Option<u32>,
}

fn difficulty_label(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Easy",
        Difficulty::Normal => "Normal",
        Difficulty::Hard => "Hard",
    }
}

fn title_of(g: RatingGrade) -> &'static str {
    match g {
        RatingGrade::Superstar => "Superstar",
        RatingGrade::LeadSinger => "Amazing",
        RatingGrade::RisingStar => "Great",
        RatingGrade::Hopeful => "Good",
        RatingGrade::Wannabe => "Nice try",
        RatingGrade::Amateur => "Warming up",
        RatingGrade::ToneDeaf => "Brave effort",
    }
}

fn headline_of(slots: &[SingSlotResult], is_duet: bool) -> &'static str {
    let scored: Vec<&SingSlotResult> = slots.iter().filter(|s| s.received_frames).collect();
    let Some(best) = scored
        .iter()
        .map(|s| s.stats.rating)
        .max_by_key(|r| *r as u8)
    else {
        return "Results";
    };
    let parts: std::collections::HashSet<usize> = scored.iter().map(|s| s.part_index).collect();
    let duet = is_duet && parts.len() > 1;
    match best {
        RatingGrade::Superstar => {
            if duet {
                "Superstar duet!"
            } else {
                "Superstar performance!"
            }
        }
        RatingGrade::LeadSinger => {
            if duet {
                "What a duet!"
            } else {
                "What a performance!"
            }
        }
        RatingGrade::RisingStar => "Great singing!",
        RatingGrade::Hopeful => "Nice one!",
        RatingGrade::Wannabe | RatingGrade::Amateur => "Good warm-up!",
        RatingGrade::ToneDeaf => "That was brave!",
    }
}

/// Ranks within each part by score, ties sharing a place (`rankSlots`).
fn ranks(slots: &[SingSlotResult]) -> HashMap<u32, u32> {
    let mut out = HashMap::new();
    let parts: std::collections::BTreeSet<usize> = slots.iter().map(|s| s.part_index).collect();
    for p in parts {
        let mut scored: Vec<&SingSlotResult> = slots
            .iter()
            .filter(|s| s.part_index == p && s.received_frames)
            .collect();
        scored.sort_by_key(|a| std::cmp::Reverse(a.stats.score));
        for (i, s) in scored.iter().enumerate() {
            let r = if i > 0 && scored[i - 1].stats.score == s.stats.score {
                out[&scored[i - 1].mic_number]
            } else {
                i as u32 + 1
            };
            out.insert(s.mic_number, r);
        }
    }
    out
}

fn duet_score(slots: &[SingSlotResult]) -> Option<u32> {
    let parts: std::collections::BTreeSet<usize> = slots.iter().map(|s| s.part_index).collect();
    if parts.len() < 2 {
        return None;
    }
    let bests: Vec<u32> = parts
        .iter()
        .filter_map(|p| {
            slots
                .iter()
                .filter(|s| s.part_index == *p && s.received_frames)
                .map(|s| s.stats.score)
                .max()
        })
        .collect();
    if bests.is_empty() {
        return None;
    }
    Some((bests.iter().sum::<u32>() as f32 / bests.len() as f32).round() as u32)
}

fn key_label(shift: i32) -> String {
    if shift == 0 {
        "Original".into()
    } else {
        format!("{}{}", if shift > 0 { "+" } else { "−" }, shift.abs())
    }
}

fn clock(ms: f64) -> String {
    let s = (ms / 1000.0).round().max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn rows_of<'a>(st: &'a ResultsState, res: &'a SingSessionResult) -> Vec<ResRow<'a>> {
    let rk = ranks(&res.slots);
    res.slots
        .iter()
        .map(|slot| {
            let (name, anonymous) = match &slot.singer {
                Singer::Anonymous if st.named.contains_key(&slot.mic_number) => {
                    (st.named[&slot.mic_number].clone(), false)
                }
                Singer::Named { name, .. } => (name.clone(), false),
                Singer::Anonymous => (
                    st.color_names
                        .get(&slot.mic_number)
                        .map(|c| tokens::mic_color_name(c))
                        .unwrap_or_else(|| "Guest".into()),
                    true,
                ),
            };
            let t = slot.stats.notes_total;
            ResRow {
                slot,
                name,
                anonymous,
                scored: slot.received_frames,
                notes: if t > 0 {
                    slot.stats.notes_hit as f32 / t as f32
                } else {
                    0.0
                },
                rank: rk.get(&slot.mic_number).copied(),
            }
        })
        .collect()
}

fn ranked<'a>(mut rows: Vec<&'a ResRow<'a>>) -> Vec<&'a ResRow<'a>> {
    rows.sort_by(|a, b| {
        b.scored
            .cmp(&a.scored)
            .then(if a.scored {
                a.rank.unwrap_or(99).cmp(&b.rank.unwrap_or(99))
            } else {
                std::cmp::Ordering::Equal
            })
            .then(a.slot.mic_number.cmp(&b.slot.mic_number))
    });
    rows
}

fn focus_order(st: &ResultsState) -> Vec<ResFocus> {
    let mut v: Vec<ResFocus> = Vec::new();
    if let Some(res) = &st.result {
        let rows = rows_of(st, res);
        let parts = res.slots.iter().map(|s| s.part_index).max().unwrap_or(0) + 1;
        for p in 0..parts {
            let list = ranked(rows.iter().filter(|r| r.slot.part_index == p).collect());
            for r in list {
                if r.anonymous && r.scored {
                    v.push(ResFocus::Mic(r.slot.mic_number));
                }
            }
        }
    }
    v.push(ResFocus::Back);
    v.push(ResFocus::Again);
    v
}

/* ---------------- Actions ---------------- */

/// The song ended with singers: save their scores, load the result and go to Results (useSingSession finish).
pub fn open_from_sing(app: &mut EncoreApp) {
    let sid = app.active_song_id.clone();
    let result = app.backend.sing_finish();
    let data = &app.get_ready.data;
    let mut st = ResultsState::default();
    for m in &data.mics {
        let name = mic_color_name(m);
        st.colors.insert(m.number, mic_color(&name));
        st.color_names.insert(m.number, name);
    }
    st.progress = app.sing.progress.clone();
    st.duration_ms = app.sing.duration_ms;
    st.part_names = app
        .chart
        .parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if p.name.is_empty() {
                format!("Part {}", i + 1)
            } else {
                p.name.clone()
            }
        })
        .collect();
    st.entered_at = app.last_t;
    let id = result
        .as_ref()
        .map(|r| r.id.clone())
        .unwrap_or_else(|| format!("live-{sid}"));
    st.round_id = result.as_ref().map(|r| r.id.clone());
    st.session = app.active_session_name().map(String::from);
    st.result = result;
    app.results = st;
    set_best(app, &sid);
    set_emojis(app);
    if let Some(mut v) = app.sing.video_stream.take() {
        v.stop();
    }
    app.reload_songs();
    if app.backend.store.is_some() {
        app.sessions = app.backend.load_sessions();
    }
    app.dispatch(ShellAction::Navigate(ShellTransition::FinishSinging {
        result_id: id,
        song_id: sid,
    }));
}

/// The song's best score and how often it was sung; again after a name was given, since only named scores count.
fn set_best(app: &mut EncoreApp, song_id: &str) {
    let store = app.backend.store.as_ref();
    let Some(d) = store.and_then(|s| s.library_song(song_id).ok().flatten()) else {
        return;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let st = &mut app.results;
    st.plays = Some(d.play_count);
    st.best = d.best_score.map(|b| {
        let is_new = now - b.played_at < 600
            && st
                .result
                .as_ref()
                .is_some_and(|r| r.slots.iter().any(|s| s.stats.score == b.score));
        (b.score, b.singer_name, is_new)
    });
}

/// One emoji per round, as while singing; a guest's colour name has none.
fn set_emojis(app: &mut EncoreApp) {
    let by_name = app.backend.name_emojis();
    let st = &mut app.results;
    let Some(res) = &st.result else { return };
    let mut singers: Vec<(u32, Option<&str>)> = res
        .slots
        .iter()
        .map(|s| match &s.singer {
            Singer::Named { name, .. } => (s.mic_number, Some(name.as_str())),
            Singer::Anonymous if st.given.contains(&s.mic_number) => (
                s.mic_number,
                st.named.get(&s.mic_number).map(String::as_str),
            ),
            Singer::Anonymous => (s.mic_number, None),
        })
        .collect();
    singers.sort_by_key(|s| s.0);
    st.emojis = round_emojis(singers, &by_name);
}

/// Add a name to an anonymous singer.
fn open_names(app: &mut EncoreApp, mic: u32) {
    let color = app
        .results
        .color_names
        .get(&mic)
        .cloned()
        .unwrap_or_else(|| "grey".into());
    let names = app.backend.names();
    pickers::open_names(
        app,
        color.clone(),
        names,
        None,
        HashMap::new(),
        None,
        (false, false),
        move |a, ev| match ev {
            NameEvent::Pick(name) => {
                let shown = name
                    .clone()
                    .unwrap_or_else(|| tokens::mic_color_name(&color));
                a.results.named.insert(mic, shown);
                if let Some(n) = name {
                    a.backend.name_used(&n);
                    if let Some(id) = &a.results.round_id {
                        a.backend.round_named(id, mic, &n);
                    }
                    let song = a.active_song_id.clone();
                    set_best(a, &song);
                    a.reload_songs();
                    if a.backend.store.is_some() {
                        a.sessions = a.backend.load_sessions();
                    }
                    a.results.given.push(mic);
                }
                a.results.focus = ResFocus::Back;
                set_emojis(a);
            }
            NameEvent::Delete(name) => a.backend.name_removed(&name),
            NameEvent::ChangeMic | NameEvent::Emoji => {}
        },
    );
}

fn back(app: &mut EncoreApp) {
    app.backend.preview_stop();
    app.dispatch(ShellAction::Navigate(ShellTransition::BackToLibrary));
}

fn again(app: &mut EncoreApp) {
    app.backend.preview_stop();
    let song = app.active_song().clone();
    let key = app
        .results
        .result
        .as_ref()
        .map(|r| r.key_shift)
        .unwrap_or(app.get_ready.key_shift);
    app.get_ready.key_shift = key;
    app.chart = app.backend.load_chart(&song);
    crate::screens::sing::begin(app);
    let slots = app.get_ready.data.slots.clone();
    app.backend.start_sing_live(&song, &app.chart, key, &slots);
    let duet = app.sing.duet;
    app.dispatch(ShellAction::Navigate(ShellTransition::SingAgain {
        direct: Some((song.id, key, duet)),
    }));
}

pub fn handle(app: &mut EncoreApp, action: SemanticAction) {
    let order = focus_order(&app.results);
    let cur = if order.contains(&app.results.focus) {
        app.results.focus
    } else {
        ResFocus::Back
    };
    match action {
        SemanticAction::Move(d) => {
            let i = order.iter().position(|f| *f == cur).unwrap_or(0) as i32;
            let step = if matches!(d, Direction::Up | Direction::Left) {
                -1
            } else {
                1
            };
            app.results.focus = order[(i + step).clamp(0, order.len() as i32 - 1) as usize];
        }
        SemanticAction::Confirm if app.results.in_race() => app.results.skipped = true,
        SemanticAction::Confirm => match cur {
            ResFocus::Back => back(app),
            ResFocus::Again => again(app),
            ResFocus::Mic(mic) => open_names(app, mic),
        },
        SemanticAction::Back => back(app),
        _ => {}
    }
}

/// The song plays on under Results from its preview point, 600 ms in; the race runs. Whether the screen still moves.
pub fn poll(app: &mut EncoreApp) -> bool {
    if !app.results.music_started && app.last_t - app.results.entered_at >= 0.6 {
        app.results.music_started = true;
        let song = app.active_song().clone();
        app.backend.preview_from(&song, song.preview_start_ms);
    }
    let still = app.backend.settings.reduce_motion;
    app.results.tick(app.last_t, still)
}

/* ---------------- The debug round ---------------- */

/// The hidden debug end screen (Ctrl+Shift+E; with Alt, twelve singers): a made-up round on a random song,
/// so Results can be looked at without singing. Nothing of it is saved.
pub fn show_debug_round(app: &mut EncoreApp, singers: Option<usize>) {
    if matches!(app.shell.route, crate::shell::ScreenRoute::Sing { .. }) {
        return;
    }
    let seed = cfg!(debug_assertions)
        .then(|| std::env::var("ENCORE_DEBUG_SEED").ok())
        .flatten()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0)
        });
    made_up_round(app, singers, seed);
}

/// A made-up round for the pictures, held at `at` of the race (1 is its end).
pub fn show_round_at(app: &mut EncoreApp, singers: usize, seed: u64, at: f64) {
    made_up_round(app, Some(singers), seed);
    let st = &mut app.results;
    let delay = st
        .result
        .as_ref()
        .map_or(0.0, |r| race_delay(r.slots.len()));
    st.entered_at = app.last_t - delay - RACE_S * at;
    if at >= 1.0 {
        // The race is over and everything has settled
        st.entered_at -= 5.0;
        st.tick(app.last_t - 5.0, false);
    }
}

fn made_up_round(app: &mut EncoreApp, singers: Option<usize>, seed: u64) {
    if app.songs.is_empty() {
        return;
    }
    let mut a = seed as u32;
    // mulberry32
    let mut r = move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let mut t = (a ^ (a >> 15)).wrapping_mul(a | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4_294_967_296.0
    };
    let songs = app.songs.len().max(1) as u64;
    let Some(song) = app.songs.get(((seed / 7) % songs) as usize).cloned() else {
        return;
    };
    let roll = 1 + (r() * 4.0) as usize;
    let mut names = vec![
        "Mila", "Jonas", "Ava", "Theo", "Lena", "Noah", "Ida", "Finn", "Zoe", "Emil", "Clara",
        "Leon", "Maja", "Paul", "Nora", "Ben",
    ];
    let mut colors = vec![
        "red",
        "blue",
        "green",
        "yellow",
        "pink",
        "cyan",
        "purple",
        "orange",
        "mint",
        "magenta",
        "light-blue",
        "dark-red",
        "light-green",
        "dark-yellow",
        "white",
        "grey",
    ];
    for i in (1..names.len()).rev() {
        names.swap(i, (r() * (i + 1) as f64) as usize);
        colors.swap(i, (r() * (i + 1) as f64) as usize);
    }
    let lines = [
        "We were dancing under neon skies",
        "Hold the light until the morning comes",
        "Every heartbeat sings your name",
        "Turn it up and let the city hear",
        "One more chorus, one more time",
        "Far away but never really gone",
    ];
    let count = singers.unwrap_or(roll).clamp(1, names.len());
    let dur = if song.duration_ms > 0.0 {
        song.duration_ms
    } else {
        200_000.0
    };
    let parts = if song.is_duet { 2 } else { 1 };
    let total = 300.0;
    let per_part = (total / parts as f64).round().max(40.0);
    let golden = (per_part * 0.07).round().max(2.0);
    let mut ends = Vec::new();
    let mut at = dur * (0.03 + r() * 0.05);
    while at < dur * 0.96 {
        ends.push(at.round());
        at += dur * (0.012 + r() * 0.02);
    }
    ends.push((dur * 0.98).round());

    let mut st = ResultsState {
        duration_ms: dur,
        entered_at: app.last_t,
        ..Default::default()
    };
    st.part_names = song.parts.clone();
    let mut slots = Vec::new();
    for i in 0..count {
        let mic = i as u32 + 1;
        let skill = (0.35 + r() * 0.6 + if r() < 0.15 { 0.2 } else { 0.0 }
            - if r() < 0.15 { 0.25 } else { 0.0 })
        .clamp(0.08, 1.0);
        let score = (skill * 9_900.0).round() as u32;
        let hit = (per_part * (skill * (0.85 + r() * 0.2)).min(1.0)).round();
        let gold = (golden * skill * (0.6 + r() * 0.6)).round().min(golden);
        let named = r() >= 0.2;
        slots.push(SingSlotResult {
            singer: if named {
                Singer::Named {
                    name: names[i].into(),
                    profile_id: None,
                    is_guest: true,
                }
            } else {
                Singer::Anonymous
            },
            mic_number: mic,
            part_index: i % parts,
            difficulty: [
                Difficulty::Easy,
                Difficulty::Normal,
                Difficulty::Normal,
                Difficulty::Hard,
            ][(r() * 4.0) as usize],
            stats: encore_core::scoring::ScoreStats {
                score,
                combo: 0,
                max_combo: (hit * (0.1 + r() * 0.35)).round().max(1.0) as u32,
                regular_hits: (hit - gold).max(0.0) as u32,
                regular_total: (per_part - golden) as u32,
                golden_hits: gold as u32,
                golden_total: golden as u32,
                notes_hit: hit as u32,
                notes_total: per_part as u32,
                accuracy: (hit / per_part) as f32,
                rating: RatingGrade::from_score(score),
            },
            best_line: Some(encore_core::scoring::BestLineInfo {
                line_index: 0,
                text: lines[(r() * lines.len() as f64) as usize].into(),
                hit_ratio: (skill + r() * 0.3).min(1.0) as f32,
            }),
            received_frames: true,
        });
        st.colors.insert(mic, mic_color(colors[i]));
        st.color_names.insert(mic, colors[i].into());
        // Most singers with a name have an emoji
        if named && i % 4 != 3 {
            let pick = [
                "🦊", "🐸", "🦄", "🐙", "🐼", "🦁", "🐝", "🐧", "🌵", "🍕", "🚀", "👻",
            ];
            st.emojis.insert(mic, pick[i % pick.len()].into());
        }
        let tilt = (r() - 0.5) * 2.4;
        let weights: Vec<f64> = (0..ends.len())
            .map(|k| {
                (1.0 + tilt * (k as f64 / ends.len() as f64 - 0.5) + (r() - 0.5) * 0.8).max(0.05)
            })
            .collect();
        let sum: f64 = weights.iter().sum();
        let mut acc = 0.0;
        let pts = ends
            .iter()
            .zip(&weights)
            .map(|(e, w)| {
                acc += w;
                (*e, (acc / sum * score as f64).round() as u32)
            })
            .collect();
        st.progress.insert(mic, pts);
    }
    let id = format!("debug-{seed}");
    st.result = Some(SingSessionResult {
        id: id.clone(),
        song_id: song.id.clone(),
        key_shift: (r() * 5.0) as i32 - 2,
        slots,
    });
    if let Some(d) = app
        .backend
        .store
        .as_ref()
        .and_then(|s| s.library_song(&song.id).ok().flatten())
    {
        st.plays = Some(d.play_count);
        st.best = d.best_score.map(|b| (b.score, b.singer_name, false));
    }
    app.results = st;
    app.active_song_id = song.id.clone();
    app.shell.route = crate::shell::ScreenRoute::Results {
        result_id: id,
        song_id: song.id,
    };
}

/* ---------------- Drawing ---------------- */

fn veil() -> Color {
    tokens::on_song_veil()
}

fn tile(m: StageMetrics, label: &str, value: &str) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .px(m.px(10.0))
        .py(m.px(7.0))
        .radius(m.px(R_M))
        .fill(veil())
        .child(
            text(label.to_uppercase())
                .font(ls(body(m.px(10.0), 800.0), 0.08))
                .color(tokens::ink())
                .opacity(0.65)
                .nowrap(),
        )
        .child(
            text(value)
                .font(tokens::tnum(display_tracked(m.px(17.0), 800.0, -0.02)))
                .color(tokens::ink())
                .nowrap(),
        )
}

fn fact(m: StageMetrics, label: &str, value: El) -> El {
    col()
        .min_w(0.0)
        .gap(m.px(1.0))
        .child(
            text(label.to_uppercase())
                .font(ls(body(m.px(11.0), 700.0), 0.08))
                .color(tokens::ink())
                .opacity(0.7)
                .nowrap(),
        )
        .child(value)
}

fn b_text(m: StageMetrics, s: impl Into<String>) -> El {
    text(s.into())
        .font(tokens::tnum(display_tracked(m.px(19.0), 800.0, -0.02)))
        .color(tokens::ink())
        .nowrap()
}

fn dd_text(m: StageMetrics, s: impl Into<String>) -> El {
    text(s.into())
        .font(body(m.px(15.0), 500.0))
        .color(tokens::ink())
        .nowrap()
}

fn song_card(
    m: StageMetrics,
    assets: &AssetBank,
    song: &LibrarySongItem,
    st: &ResultsState,
    rows: &[ResRow],
) -> El {
    let res = st.result.as_ref();
    let mut cover = el()
        .size(m.px(392.0), m.px(392.0))
        .radius(m.px(R_L))
        .fill(veil())
        .shadow(m.px(18.0), m.px(40.0), hexa("#14110F", 0.28));
    if let Some(px) = song
        .cover_path
        .as_deref()
        .and_then(|p| assets.load_cover(p))
    {
        cover = cover.child(
            el().size(m.px(392.0), m.px(392.0))
                .radius(m.px(R_L))
                .clip_rounded(m.px(R_L))
                .pixels_fit(&px, SurfaceFit::Fill),
        );
    }
    let meta = col()
        .gap(m.px(4.0))
        .child(
            text(if song.is_duet { "DUET" } else { "SOLO" })
                .font(ls(body(m.px(13.0), 700.0), 0.08))
                .color(tokens::ink()),
        )
        .child(
            text(&song.title)
                .font(lh(display_tracked(m.px(36.0), 800.0, -0.03), 1.06))
                .color(tokens::ink())
                .mt(m.px(4.0))
                .truncate(),
        )
        .child(
            text(&song.artist)
                .font(display_tracked(m.px(20.0), 500.0, 0.0))
                .color(tokens::ink())
                .nowrap()
                .truncate(),
        );
    let mut chips = row().gap(m.px(8.0));
    let mut any_chip = false;
    for c in [
        song.year.as_str(),
        song.genre.as_str(),
        song.language.as_str(),
    ] {
        if !c.trim().is_empty() {
            any_chip = true;
            chips = chips.child(
                el().px(m.px(12.0))
                    .py(m.px(5.0))
                    .radius(R_PILL)
                    .fill(veil())
                    .child(
                        text(c)
                            .font(body(m.px(14.0), 700.0))
                            .color(tokens::ink())
                            .nowrap(),
                    ),
            );
        }
    }
    let mut tiles = row().w_full().gap(m.px(8.0));
    if song.duration_ms > 0.0 {
        tiles = tiles.child(tile(m, "Length", &clock(song.duration_ms)));
    }
    if let Some(p) = st.plays {
        tiles = tiles.child(tile(m, "Sung", &format!("{p}×")));
    }
    tiles = tiles.child(tile(
        m,
        "Key",
        &key_label(res.map(|r| r.key_shift).unwrap_or(0)),
    ));

    let scored: Vec<&ResRow> = rows.iter().filter(|r| r.scored).collect();
    let mut highlights = col().gap(m.px(10.0));
    if let Some(bl) = scored
        .iter()
        .filter(|r| {
            r.slot
                .best_line
                .as_ref()
                .is_some_and(|b| !b.text.trim().is_empty())
        })
        .max_by(|a, b| {
            let ha = a
                .slot
                .best_line
                .as_ref()
                .map(|x| x.hit_ratio)
                .unwrap_or(0.0);
            let hb = b
                .slot
                .best_line
                .as_ref()
                .map(|x| x.hit_ratio)
                .unwrap_or(0.0);
            ha.total_cmp(&hb)
        })
    {
        let line = bl.slot.best_line.as_ref().unwrap();
        highlights = highlights.child(
            col()
                .px(m.px(14.0))
                .py(m.px(10.0))
                .radius(m.px(R_M))
                .fill(veil())
                .child(
                    text(format!("“{}”", line.text.trim()))
                        .font(lh(display_tracked(m.px(19.0), 700.0, -0.01), 1.2))
                        .color(tokens::ink())
                        .max_lines(2),
                )
                .child(
                    text(format!(
                        "Best line · {} · {}%",
                        bl.name,
                        (line.hit_ratio * 100.0).round()
                    ))
                    .font(body(m.px(13.0), 700.0))
                    .color(tokens::ink())
                    .opacity(0.7)
                    .mt(m.px(6.0)),
                ),
        );
    }
    let mut facts: Vec<El> = Vec::new();
    if let Some(streak) = scored
        .iter()
        .max_by_key(|r| r.slot.stats.max_combo)
        .filter(|r| r.slot.stats.max_combo > 1)
    {
        let mut v = row()
            .gap(m.px(6.0))
            .items_baseline()
            .child(b_text(m, streak.slot.stats.max_combo.to_string()));
        v = v.child(dd_text(
            m,
            if scored.len() > 1 {
                format!("notes · {}", streak.name)
            } else {
                "notes".into()
            },
        ));
        facts.push(fact(m, "Longest streak", v));
    }
    let (nh, nt): (u32, u32) = scored.iter().fold((0, 0), |a, r| {
        (a.0 + r.slot.stats.notes_hit, a.1 + r.slot.stats.notes_total)
    });
    if nt > 0 {
        facts.push(fact(
            m,
            "Notes together",
            row()
                .gap(m.px(6.0))
                .items_baseline()
                .child(b_text(m, format_thousands(nh)))
                .child(dd_text(m, format!("of {}", format_thousands(nt)))),
        ));
    }
    let (gh, gt): (u32, u32) = scored.iter().fold((0, 0), |a, r| {
        (
            a.0 + r.slot.stats.golden_hits,
            a.1 + r.slot.stats.golden_total,
        )
    });
    if gt > 0 {
        facts.push(fact(
            m,
            "Golden notes",
            row()
                .gap(m.px(6.0))
                .items_baseline()
                .child(star(m.px(16.0), tokens::ink()))
                .child(b_text(m, gh.to_string()))
                .child(dd_text(m, format!("of {gt}"))),
        ));
    }
    let mut grid = col().gap(m.px(10.0));
    for pair in facts.chunks(2) {
        let mut r = row().w_full().gap(m.px(14.0));
        for f in pair {
            r = r.child(el().flex_basis(0.0).grow(1.0).min_w(0.0).child(f.clone()));
        }
        if pair.len() == 1 {
            r = r.child(el().flex_basis(0.0).grow(1.0));
        }
        grid = grid.child(r);
    }
    if let Some((best, who, is_new)) = st.best.clone() {
        let mut v = row()
            .gap(m.px(6.0))
            .center_y()
            .child(b_text(m, format_thousands(best)));
        if let Some(w) = who {
            v = v.child(dd_text(m, format!("· {w}")));
        }
        if is_new {
            v = v.child(
                el().px(m.px(9.0))
                    .py(m.px(2.0))
                    .radius(R_PILL)
                    .fill(tokens::ink())
                    .child(
                        text("New best!")
                            .font(body(m.px(12.0), 800.0))
                            .color(card_color(Some(&song.accent_hex)))
                            .nowrap(),
                    ),
            );
        }
        grid = grid.child(fact(m, "Best ever", v));
    }
    highlights = highlights.child(grid);
    if st.in_race() {
        // Until the end the highlights wait under a shimmer
        let shimmer = ((st.now - st.entered_at) / 1.6).fract() as f32;
        let wait = |w: f32, h: f32| {
            let x = w * (-1.0 + 3.0 * shimmer - 0.5);
            let clear = hexa("#FFFFFF", 0.0);
            let g = rune::ShapeGradient::linear(
                [m.px(x), 0.0],
                [m.px(x + w), 0.0],
                [(0.0, clear), (0.5, hexa("#FFFFFF", 0.28)), (1.0, clear)],
            );
            el().size(m.px(w), m.px(h))
                .radius(m.px(R_M))
                .clip_rounded(m.px(R_M))
                .fill(veil())
                .child(
                    canvas(
                        Shape::new()
                            .view_box(m.px(w), m.px(h))
                            .rounded_rect_gradient([0.0, 0.0, m.px(w), m.px(h)], m.px(R_M), g),
                    )
                    .size(m.px(w), m.px(h)),
                )
        };
        highlights = col()
            .gap(m.px(10.0))
            .child(wait(392.0, 54.0))
            .child(wait(392.0 * 0.65, 36.0));
    } else {
        let k = ease_out(st.now - st.done_at.unwrap_or(st.now), 0.0, 0.4);
        if k < 1.0 {
            highlights = highlights.opacity(k);
        }
    }
    let mut card = col()
        .w(m.px(440.0))
        .h_full()
        .padding(m.px(24.0))
        .gap(m.px(14.0))
        .radius(m.px(R_CARD))
        .fill(card_color(Some(&song.accent_hex)))
        .child(el().w_full().items_center().child(cover))
        .child(meta);
    if any_chip {
        card = card.child(chips);
    }
    card.child(tiles).child(highlights)
}

#[derive(Clone, Copy)]
struct RowSize {
    w: f32,
    h: f32,
    dense: bool,
    compact: bool,
}

/// What a row shows now: its score and place in the race, and how far it has risen in.
struct RowLive {
    score: f32,
    rank: Option<u32>,
    leader: bool,
    winner: bool,
    rise: f32,
}

/// One singer's row: the content twice, on the dark row and in ink on the mic's colour up to the score.
#[allow(clippy::too_many_arguments)]
fn singer_row(
    m: StageMetrics,
    assets: &AssetBank,
    st: &ResultsState,
    r: &ResRow,
    z: RowSize,
    live: RowLive,
    parts: bool,
    focused: bool,
) -> El {
    let RowSize {
        w: row_w,
        h,
        dense,
        compact,
    } = z;
    let revealed = !st.in_race();
    let with_line = !parts && revealed;
    let since_done = st.now - st.done_at.unwrap_or(st.now);
    let mic = r.slot.mic_number;
    let color = st
        .colors
        .get(&mic)
        .copied()
        .unwrap_or_else(|| mic_color("grey"));
    let score_w = if compact {
        84.0
    } else if parts {
        120.0
    } else {
        150.0
    };
    let pad_r = if compact { 18.0 } else { 28.0 };
    let fill_frac = if r.scored {
        (live.score / MAX_SCORE).min(1.0)
    } else {
        0.0
    };
    let fill_w = (row_w - score_w - pad_r - 10.0) * fill_frac;
    let leader = r.scored && live.leader;
    let c_ = |a: f32, b: f32| m.px(if compact { a } else { b });
    let emoji_px = st.emojis.get(&mic).and_then(|e| assets.emoji_pixels(e));
    let content = |ink: bool| -> El {
        let fg = |c: Color| if ink { tokens::ink() } else { c };
        let rank_txt = if r.scored {
            live.rank.map(|x| x.to_string()).unwrap_or_default()
        } else {
            "–".into()
        };
        let mut tag = el()
            .size(c_(34.0, 48.0), c_(34.0, 48.0))
            .radius(R_PILL)
            .fill(if ink { tokens::ivory() } else { color })
            .center();
        tag = match &emoji_px {
            Some(px) => tag.child(emoji(px, c_(21.0, 30.0))),
            None => tag.child(mic_glyph(
                m,
                if compact { 34.0 } else { 48.0 },
                if ink { color } else { tokens::ink() },
            )),
        };
        let mut name_line = row().gap(c_(8.0, 14.0)).center_y().min_w(0.0).child(
            text(&r.name)
                .font(display_tracked(
                    m.px(if compact {
                        21.0
                    } else if parts {
                        24.0
                    } else {
                        28.0
                    }),
                    700.0,
                    -0.02,
                ))
                .color(fg(tokens::ivory()))
                .nowrap()
                .truncate(),
        );
        if r.scored && revealed {
            name_line = name_line.child(pop_in(
                el().px(c_(8.0, 12.0))
                    .py(c_(2.0, 4.0))
                    .radius(R_PILL)
                    .fill(tokens::ivory())
                    .child(
                        text(title_of(r.slot.stats.rating).to_uppercase())
                            .font(ls(body(c_(11.0, 13.0), 800.0), 0.06))
                            .color(tokens::ink())
                            .nowrap(),
                    ),
                since_done,
            ));
        }
        let line_c = if ink { tokens::ink() } else { tokens::text_3() };
        let mut line = row().min_w(0.0).gap(c_(10.0, 18.0)).child(
            text(difficulty_label(r.slot.difficulty))
                .font(body(c_(13.0, 16.0), 500.0))
                .color(line_c)
                .nowrap(),
        );
        if !r.scored {
            line = line.child(
                text("Not scored")
                    .font(body(c_(13.0, 16.0), 500.0))
                    .color(line_c)
                    .nowrap(),
            );
        } else if revealed {
            line = line.child(
                text(format!("{}% of notes", (r.notes * 100.0).round()))
                    .font(body(c_(13.0, 16.0), 500.0))
                    .color(line_c)
                    .nowrap(),
            );
            if r.slot.stats.golden_total > 0 {
                // On the fill the star turns ivory, its count ink
                line = line.child(
                    row()
                        .gap(m.px(5.0))
                        .center_y()
                        .child(star(
                            m.px(15.0),
                            if ink { tokens::ivory() } else { tokens::gold() },
                        ))
                        .child(
                            text(format!(
                                "{}/{}",
                                r.slot.stats.golden_hits, r.slot.stats.golden_total
                            ))
                            .font(body(c_(13.0, 16.0), 700.0))
                            .color(if ink { tokens::ink() } else { tokens::gold() })
                            .nowrap(),
                        ),
                );
            }
        }
        if compact && with_line {
            if let Some(bl) = r
                .slot
                .best_line
                .as_ref()
                .filter(|b| r.scored && !b.text.trim().is_empty())
            {
                line = line.child(
                    text(format!(
                        "“{}” {}%",
                        bl.text.trim(),
                        (bl.hit_ratio * 100.0).round()
                    ))
                    .font(body(m.px(13.0), 500.0).italic())
                    .color(line_c)
                    .min_w(0.0)
                    .nowrap()
                    .truncate(),
                );
            }
        }
        let line = if ink { line.opacity(0.72) } else { line };
        let mut c = row()
            .size(m.px(row_w), m.px(h))
            .pl(c_(10.0, 20.0))
            .pr(m.px(pad_r))
            .py(c_(7.0, 12.0))
            .gap(c_(12.0, 20.0))
            .center_y()
            .child(
                el().w(c_(34.0, 52.0)).center().child(
                    text(rank_txt)
                        .font(tokens::tnum(display_tracked(c_(28.0, 44.0), 800.0, -0.04)))
                        .color(if leader {
                            tokens::ivory()
                        } else {
                            fg(tokens::text_3())
                        })
                        .nowrap(),
                ),
            )
            .child(tag)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(c_(2.0, 5.0))
                    .child(name_line)
                    .child(line),
            );
        if with_line && r.scored && !compact {
            if let Some(bl) = r
                .slot
                .best_line
                .as_ref()
                .filter(|b| !b.text.trim().is_empty())
            {
                c = c.child(
                    col()
                        .max_w(m.px(row_w * 0.44))
                        .items_end()
                        .gap(m.px(4.0))
                        .child(
                            text(format!("“{}”", bl.text.trim()))
                                .font(lh(display_tracked(m.px(19.0), 600.0, -0.01), 1.2))
                                .color(fg(tokens::text_2()))
                                .max_lines(if dense { 1 } else { 2 }),
                        )
                        .child(
                            text(format!("Best line · {}%", (bl.hit_ratio * 100.0).round()))
                                .font(body(m.px(14.0), 500.0))
                                .color(line_c)
                                .nowrap(),
                        ),
                );
            }
        }
        c.child(
            row().min_w(m.px(score_w)).justify_end().child(
                text(if r.scored {
                    format_thousands(live.score.round() as u32)
                } else {
                    String::new()
                })
                .font(tokens::tnum(display_tracked(
                    m.px(if compact {
                        30.0
                    } else if dense || parts {
                        38.0
                    } else {
                        48.0
                    }),
                    800.0,
                    -0.035,
                )))
                .color(fg(tokens::ivory()))
                .nowrap(),
            ),
        )
    };
    let mut row_el = el()
        .key(format!("res_row_{mic}"))
        .size(m.px(row_w), m.px(h))
        .radius(m.px(R_XL))
        .fill(tokens::raised())
        .child(content(false));
    if r.scored && fill_w > 0.0 {
        row_el = row_el.child(
            el().size(m.px(fill_w), m.px(h))
                .absolute(0.0, 0.0)
                .clip_x()
                .clip_corners([m.px(R_XL), 0.0, 0.0, m.px(R_XL)])
                .fill(color)
                .child(content(true)),
        );
    }
    if !r.scored {
        row_el = row_el.opacity(0.45 * live.rise);
    } else if live.rise < 1.0 {
        row_el = row_el.opacity(live.rise);
    }
    // The winner's pop as the race ends
    if live.winner && since_done < 0.5 && since_done > 0.0 {
        row_el = row_el.scale(1.0 + 0.02 * (std::f64::consts::PI * since_done / 0.5).sin() as f32);
    }
    if focused {
        row_el = row_el.focus_outline(m.px(3.0), m.px(3.0), tokens::ivory());
    }
    row_el
}

fn button(
    m: StageMetrics,
    label: &str,
    primary: bool,
    focused: bool,
    on_press: impl Fn(&mut EncoreApp) + 'static,
) -> El {
    let b = row()
        .h(m.px(64.0))
        .px(m.px(30.0))
        .radius(R_PILL)
        .center()
        .fill(if primary {
            tokens::ivory()
        } else {
            tokens::raised_2()
        })
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(
            text(label)
                .font(body(m.px(20.0), 700.0))
                .color(if primary {
                    tokens::ink()
                } else {
                    tokens::ivory()
                })
                .nowrap(),
        );
    let b = crate::design::motion::gives(b, &format!("res_{label}"), focused);
    if focused {
        b.focus_outline(m.px(3.0), m.px(3.0), tokens::ivory())
    } else {
        b
    }
}

/// Two colours mixed, `k` of the way from `a` to `b`.
fn mixed(a: Color, b: Color, k: f32) -> Color {
    let at = |x: f32, y: f32| x + (y - x) * k;
    Color {
        r: at(a.r, b.r),
        g: at(a.g, b.g),
        b: at(a.b, b.b),
        a: 1.0,
    }
}

/// A line of the score chart.
struct Series<'a> {
    mic: u32,
    vals: Vec<f32>,
    /// The score at the sweep.
    now: f32,
    color: Color,
    name: &'a str,
}

/// The score chart, flat on the rows' card: solid rules, and a line per singer in their mic's colour that grows
/// behind the sweep. Beside the heads the scores stand in pills with the singers' emojis, stacked by place; the
/// leader's line is on top and thicker. An ivory pill on the time line shows where the sweep is.
fn chart(
    m: StageMetrics,
    assets: &AssetBank,
    st: &ResultsState,
    rows: &[ResRow],
    w: f32,
    h: f32,
) -> El {
    const LEFT: f32 = 28.0;
    const RIGHT: f32 = 240.0;
    const PILL_GAP: f32 = 4.0;
    // How far a pill on its way up steps out to the right as it passes another
    const SIDESTEP: f32 = 14.0;
    // A low chart (many singers above it) gives its height to the plot
    let low = h < 200.0;
    let top = if low { 26.0 } else { 38.0 };
    let bottom = if low { 38.0 } else { 48.0 };
    let p = st.p;
    let done = !st.in_race();
    let running = p > 0.0 && !done;
    let plot_w = w - LEFT - RIGHT;
    let plot_h = h - top - bottom;
    let base = top + plot_h;
    let axis_y = h - if low { 18.0 } else { 23.0 };
    let series: Vec<Series> = rows
        .iter()
        .filter(|r| r.scored)
        .map(|r| {
            let mic = r.slot.mic_number;
            let vals = st.samples(r.slot);
            Series {
                mic,
                now: if done {
                    r.slot.stats.score as f32
                } else {
                    value_at(&vals, p)
                },
                vals,
                color: st
                    .colors
                    .get(&mic)
                    .copied()
                    .unwrap_or_else(|| mic_color("grey")),
                name: r.name.as_str(),
            }
        })
        .collect();
    let n = series.len();
    let y_max = scale_top(st.best_score());
    let y_of = |v: f32| base - v.min(y_max as f32) / y_max as f32 * plot_h;
    let x_of = |k: f32| LEFT + k * plot_w;
    let head_x = x_of(p);
    // Points in the canvas's units: strokes keep their width in points whatever the view box, so everything is scaled here
    let pt = |x: f32, y: f32| [m.px(x), m.px(y)];
    // Each with a key: they come and go as the sweep passes, and one must not turn into another
    let mut over: Vec<El> = Vec::new();

    let mut shape = Shape::new().view_box(m.px(w), m.px(h));
    let small = |s: String, c: Color, weight: f32| {
        text(s)
            .font(tokens::tnum(body(m.px(14.0), weight)))
            .color(c)
            .nowrap()
    };
    // The lines up to the sweep
    let place = st.places();
    let place_of = |mic: u32| place.iter().position(|x| *x == mic).unwrap_or(0);
    let mut order: Vec<(&Series, Vec<[f32; 2]>)> = series
        .iter()
        .map(|s| {
            let at = p * COLUMNS as f32;
            let mut line: Vec<[f32; 2]> = (0..=at.floor() as usize)
                .map(|i| {
                    pt(
                        x_of(i as f32 / COLUMNS as f32),
                        y_of(s.vals[i.min(COLUMNS)]),
                    )
                })
                .collect();
            if at.fract() > 0.001 {
                line.push(pt(head_x, y_of(s.now)));
            }
            (s, line)
        })
        .collect();

    // A low chart has room for half the rules
    for i in (0..=4).filter(|i| !low || i % 2 == 0) {
        let g = y_max * i / 4;
        let y = y_of(g as f32);
        shape = shape.line(
            pt(LEFT, y),
            pt(LEFT + plot_w, y),
            m.px(2.0),
            LineCap::Round,
            if i == 0 {
                tokens::line()
            } else {
                tokens::rule()
            },
        );
        if i > 0 {
            over.push(
                small(grid_label(g), tokens::text_4(), 600.0)
                    .key(format!("res_chart_rule_{i}"))
                    .absolute(m.px(LEFT), m.px(y - 22.0)),
            );
        }
    }

    // The minutes; one under the sweep's pill gives way to it
    let mut mark = |ms: f64, justify: u8| {
        let x = x_of((ms / st.duration_ms) as f32);
        let near = if justify == 1 { 56.0 } else { 78.0 };
        if running && (x - head_x).abs() < near {
            return;
        }
        let r = row().size(m.px(80.0), m.px(26.0)).center_y();
        let (r, dx) = match justify {
            0 => (r, 0.0),
            1 => (r.justify_center(), 40.0),
            _ => (r.justify_end(), 80.0),
        };
        over.push(
            r.key(format!("res_chart_time_{ms}"))
                .child(small(clock(ms), tokens::text_4(), 600.0))
                .absolute(m.px(x - dx), m.px(axis_y - 13.0)),
        );
    };
    mark(0.0, 0);
    let mut at = 60_000.0;
    while at < st.duration_ms - 20_000.0 {
        mark(at, 1);
        at += 60_000.0;
    }
    mark(st.duration_ms, 2);
    if running {
        shape = shape.line(
            pt(head_x, top - 8.0),
            pt(head_x, axis_y),
            m.px(2.0),
            LineCap::Round,
            tokens::text_4(),
        );
        over.push(
            el().key("res_chart_now")
                .size(m.px(60.0), m.px(26.0))
                .radius(R_PILL)
                .fill(tokens::ivory())
                .center()
                .child(small(
                    clock(p as f64 * st.duration_ms),
                    tokens::ink(),
                    800.0,
                ))
                .absolute(m.px(head_x - 30.0), m.px(axis_y - 13.0)),
        );
    }

    if p > 0.0 {
        // One singer alone leads nobody
        let leads = |s: &Series| n > 1 && st.settled() && place_of(s.mic) == 0;
        // Back to front: the last place first, the leader on top
        order.sort_by_key(|(s, _)| std::cmp::Reverse(place_of(s.mic)));

        let crowded = n > CROWDED;
        for (s, line) in &order {
            if line.len() < 2 {
                continue;
            }
            let width = match (crowded, leads(s) || n == 1) {
                (false, true) => 8.0,
                (false, false) | (true, true) => 6.0,
                (true, false) => 4.0,
            };
            // The others stand a step back from the leader
            let color = if n > 1 && st.settled() && !leads(s) {
                mixed(tokens::raised(), s.color, 0.7)
            } else {
                s.color
            };
            // A thin edge of the card keeps it apart from a line it crosses
            shape = shape
                .stroke(line.clone(), m.px(width + 3.0), tokens::raised())
                .stroke(line.clone(), m.px(width), color);
        }

        let disc = |sh: Shape, y: f32, r: f32, c: Color| {
            sh.rounded_rect(
                [m.px(head_x - r), m.px(y - r), m.px(2.0 * r), m.px(2.0 * r)],
                m.px(r),
                c,
            )
        };
        for (s, _) in &order {
            let r = if leads(s) || n == 1 { 9.0 } else { 7.0 };
            shape = disc(shape, y_of(s.now), r + 3.0, tokens::raised());
            shape = disc(shape, y_of(s.now), r, s.color);
        }

        // The pills' slots, top to bottom. Where they don't all fit, the first places have one.
        let room = plot_h + 16.0;
        let pill_h = (room / n as f32 - PILL_GAP).clamp(24.0, 30.0);
        let shown = (((room + PILL_GAP) / (pill_h + PILL_GAP)) as usize).clamp(1, n);
        let mut heads: Vec<f32> = series.iter().map(|s| y_of(s.now)).collect();
        heads.sort_by(f32::total_cmp);
        heads.truncate(shown);
        let slots = spread(
            &heads,
            pill_h + PILL_GAP,
            top - 8.0 + pill_h / 2.0,
            base + 8.0 - pill_h / 2.0,
        );
        // A pill on its way up passes over the others
        let rise = |s: &Series| {
            let to = place_of(s.mic) as f32;
            st.pills.get(&s.mic).map_or(0.0, |x| (x.0 - to).max(0.0))
        };
        order.sort_by(|a, b| rise(a.0).total_cmp(&rise(b.0)));
        for (s, _) in &order {
            let to = place_of(s.mic);
            if to >= shown {
                continue;
            }
            // Where the pill is between two slots, on its way to its own
            let pos = st
                .pills
                .get(&s.mic)
                .map_or(to as f32, |x| x.0)
                .clamp(0.0, (shown - 1) as f32);
            let i = pos.floor() as usize;
            let y = slots[i] + (slots[(i + 1).min(shown - 1)] - slots[i]) * pos.fract();
            let step = (rise(s) * 0.6 * (pill_h + PILL_GAP)).min(SIDESTEP);
            let emoji_px = st.emojis.get(&s.mic).and_then(|e| assets.emoji_pixels(e));
            let mut pill = row()
                .h(m.px(pill_h))
                .pl(m.px(if emoji_px.is_some() { 8.0 } else { 12.0 }))
                .pr(m.px(12.0))
                .gap(m.px(6.0))
                .radius(R_PILL)
                .fill(s.color)
                .center();
            if let Some(px) = &emoji_px {
                pill = pill.child(emoji(px, m.px(pill_h - 9.0)));
            }
            pill = pill.child(
                text(format_thousands(s.now.round() as u32))
                    .font(tokens::tnum(display_tracked(
                        m.px(if pill_h < 28.0 { 17.0 } else { 20.0 }),
                        800.0,
                        -0.01,
                    )))
                    .color(tokens::ink())
                    .nowrap(),
            );
            let mut l = row()
                .key(format!("res_chart_pill_{}", s.mic))
                .h(m.px(pill_h))
                .gap(m.px(10.0))
                .center_y()
                .child(pill);
            if done {
                l = l.child(
                    text(s.name)
                        .font(body(m.px(16.0), 600.0))
                        .color(tokens::text_2())
                        .max_w(m.px(90.0))
                        .nowrap()
                        .truncate(),
                );
            }
            over.push(l.absolute(m.px(head_x + 20.0 + step), m.px(y - pill_h / 2.0)));
        }
    }
    let k = ease_out(st.now - st.entered_at, 0.3, 0.5);
    let mut c = el()
        .size(m.px(w), m.px(h))
        .radius(m.px(R_XL))
        .fill(tokens::raised())
        .child(canvas(shape).size(m.px(w), m.px(h)).absolute(0.0, 0.0));
    for l in over {
        c = c.child(l);
    }
    if k < 1.0 {
        c.opacity(k)
    } else {
        c
    }
}

pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    song: &LibrarySongItem,
    st: &ResultsState,
) -> El {
    let empty = SingSessionResult {
        id: String::new(),
        song_id: String::new(),
        key_shift: 0,
        slots: Vec::new(),
    };
    let res = st.result.as_ref().unwrap_or(&empty);
    let rows = rows_of(st, res);
    let part_count = res
        .slots
        .iter()
        .map(|s| s.part_index)
        .max()
        .map(|p| p + 1)
        .unwrap_or(1)
        .max(if song.is_duet { 2 } else { 1 });
    let order = focus_order(st);
    let cur = if order.contains(&st.focus) {
        st.focus
    } else {
        ResFocus::Back
    };
    let standings_w = stage_w() - 192.0 - 440.0 - 48.0;
    let is_parts = part_count > 1;
    let part_w = if is_parts {
        (standings_w - 28.0 * (part_count as f32 - 1.0)) / part_count as f32
    } else {
        standings_w
    };
    let scored_any = rows.iter().any(|r| r.scored);
    let has_chart = scored_any && st.duration_ms > 0.0;
    let in_race = st.in_race();
    let since_done = st.now - st.done_at.unwrap_or(st.now);
    let samples: HashMap<u32, Vec<f32>> = if in_race {
        rows.iter()
            .filter(|r| r.scored)
            .map(|r| (r.slot.mic_number, st.samples(r.slot)))
            .collect()
    } else {
        HashMap::new()
    };
    let live_of = |mic: u32| samples.get(&mic).map(|v| value_at(v, st.p)).unwrap_or(0.0);

    let mut head = row()
        .w_full()
        .min_h(m.px(64.0))
        .gap(m.px(24.0))
        .center_y()
        .child({
            let h1 = text(if in_race {
                "Results"
            } else {
                headline_of(&res.slots, song.is_duet)
            })
            .font(lh(display_tracked(m.px(56.0), 800.0, -0.04), 1.0))
            .color(tokens::ivory())
            .nowrap();
            if has_chart && !in_race {
                pop_in(h1, since_done)
            } else {
                h1
            }
        });
    let together = duet_score(&res.slots).map(|t| {
        if !in_race {
            return t;
        }
        // The parts' best scores, as they stand now
        let bests: Vec<f32> = (0..part_count)
            .filter_map(|p| {
                rows.iter()
                    .filter(|r| r.scored && r.slot.part_index == p)
                    .map(|r| live_of(r.slot.mic_number))
                    .max_by(f32::total_cmp)
            })
            .collect();
        (bests.iter().sum::<f32>() / bests.len().max(1) as f32).round() as u32
    });
    if let Some(e) = &st.session {
        // Singers without a name don't count for the session until given one here
        let nameless = res.slots.iter().any(|s| {
            matches!(s.singer, Singer::Anonymous)
                && s.received_frames
                && !st.given.contains(&s.mic_number)
        });
        let on = ease_out(st.now - st.entered_at, 0.3, 0.4);
        head = head.child(
            row()
                .gap(m.px(10.0))
                .center_y()
                .opacity(on)
                .child(icon("party", m.px(20.0), tokens::accent_bright()))
                .child(
                    text(format!(
                        "Counts for {e}{}",
                        if nameless { ", with a name" } else { "" }
                    ))
                    .font(body(m.px(20.0), 400.0))
                    .color(tokens::text_2())
                    .nowrap(),
                ),
        );
    }
    if let Some(t) = together {
        head = head.child(el().grow(1.0)).child(
            row()
                .px(m.px(22.0))
                .py(m.px(10.0))
                .gap(m.px(16.0))
                .items_baseline()
                .radius(m.px(R_L))
                .fill(card_color(Some(&song.accent_hex)))
                .child(
                    text("TOGETHER")
                        .font(ls(body(m.px(13.0), 700.0), 0.08))
                        .color(tokens::ink())
                        .opacity(0.7),
                )
                .child(
                    text(format_thousands(t))
                        .font(tokens::tnum(display_tracked(m.px(40.0), 800.0, -0.03)))
                        .color(tokens::ink()),
                ),
        );
    }

    let mut parts_el = if is_parts {
        row().w_full().gap(m.px(28.0))
    } else {
        row().w_full()
    };
    let mut index = 0;
    for p in 0..part_count {
        let list = ranked(rows.iter().filter(|r| r.slot.part_index == p).collect());
        let mut part_col = col().w(m.px(part_w)).gap(m.px(12.0));
        if is_parts {
            let label = st
                .part_names
                .get(p)
                .cloned()
                .unwrap_or_else(|| format!("Part {}", p + 1));
            part_col = part_col.child(
                text(label.to_uppercase())
                    .font(ls(body(m.px(13.0), 700.0), 0.08))
                    .color(tokens::text_3())
                    .nowrap(),
            );
        }
        let (z, split) = row_size(list.len(), part_w, is_parts);
        // Many singers stand in two columns, filled downwards
        let per_col = if split {
            list.len().div_ceil(2)
        } else {
            list.len().max(1)
        };
        let spot = |i: usize| {
            (
                (i / per_col) as f32 * (z.w + 14.0),
                (i % per_col) as f32 * (z.h + 10.0),
            )
        };
        let mut rows_col = el().size(
            m.px(part_w),
            m.px(rows_height(list.len(), part_w, is_parts)),
        );
        let ord = st.order.get(p).filter(|_| has_chart);
        let mut drawn: Vec<(u8, El)> = Vec::new();
        let mut by_mic = list.clone();
        by_mic.sort_by_key(|r| r.slot.mic_number);
        for r in by_mic {
            let mic = r.slot.mic_number;
            let place = ord
                .and_then(|o| o.iter().position(|x| *x == mic))
                .unwrap_or_else(|| {
                    list.iter()
                        .position(|x| x.slot.mic_number == mic)
                        .unwrap_or(0)
                });
            let delay = 0.25 + index as f64 * 0.14;
            index += 1;
            let since = st.now - st.entered_at;
            let live = RowLive {
                score: if in_race {
                    live_of(mic)
                } else if has_chart {
                    r.slot.stats.score as f32
                } else {
                    // No chart: the score counts up on its own
                    let t = ((since - delay - 0.2) / 1.1).clamp(0.0, 1.0) as f32;
                    r.slot.stats.score as f32 * (1.0 - (1.0 - t).powi(3))
                },
                rank: if in_race {
                    Some(place as u32 + 1)
                } else {
                    r.rank
                },
                leader: if in_race {
                    place == 0 && live_of(mic) > 0.0
                } else {
                    r.rank == Some(1)
                },
                winner: r.scored && r.rank == Some(1) && !in_race,
                rise: ease_out(since, delay, 0.6),
            };
            let (mut x, mut y) = spot(place);
            let mut layer = 1;
            if let Some((from, at, up)) = st.slides.get(&mic).filter(|sl| st.now - sl.1 < SLIDE_S) {
                let (fx, fy) = spot(*from);
                let k = ease_out(st.now - at, 0.0, SLIDE_S);
                x = fx + (x - fx) * k;
                y = fy + (y - fy) * k;
                layer = if *up { 2 } else { 0 };
            }
            y += 26.0 * (1.0 - live.rise);
            let focused = cur == ResFocus::Mic(mic);
            drawn.push((
                layer,
                singer_row(m, assets, st, r, z, live, is_parts, focused).absolute(m.px(x), m.px(y)),
            ));
        }
        drawn.sort_by_key(|d| d.0);
        for (_, e) in drawn {
            rows_col = rows_col.child(e);
        }
        parts_el = parts_el.child(part_col.child(rows_col));
    }

    let mut standings = col()
        .w(m.px(standings_w))
        .h_full()
        .gap(m.px(22.0))
        .child(head);
    if has_chart {
        let rows_h: f32 = (0..part_count)
            .map(|p| {
                let n = rows.iter().filter(|r| r.slot.part_index == p).count();
                rows_height(n, part_w, is_parts) + if is_parts { 28.0 } else { 0.0 }
            })
            .fold(0.0, f32::max);
        let main_h = stage_h() - 48.0 - 44.0 - 32.0 - 30.0;
        let chart_h = (main_h - 64.0 - rows_h - 64.0 - 3.0 * 22.0).max(
            if (0..part_count)
                .any(|p| rows.iter().filter(|r| r.slot.part_index == p).count() > CROWDED)
            {
                120.0
            } else {
                170.0
            },
        );
        standings =
            standings
                .child(parts_el)
                .child(chart(m, assets, st, &rows, standings_w, chart_h));
    } else {
        standings = standings.child(parts_el).child(el().grow(1.0));
    }
    standings = standings.child(
        row()
            .w_full()
            .justify_end()
            .gap(m.px(14.0))
            .child(button(
                m,
                "Sing again",
                false,
                cur == ResFocus::Again,
                again,
            ))
            .child(button(
                m,
                "Back to library",
                true,
                cur == ResFocus::Back,
                back,
            )),
    );

    let confirm_label = match cur {
        _ if in_race => "Skip",
        ResFocus::Back => "Back to library",
        ResFocus::Again => "Sing again",
        ResFocus::Mic(_) => "Add a name",
    };
    let hints = row()
        .w_full()
        .h(m.px(30.0))
        .gap(m.px(28.0))
        .center_y()
        .child(hint_el(m, input, &["move"], "Move", false))
        .child(hint_el(m, input, &["confirm"], confirm_label, false))
        .child(hint_el(m, input, &["back"], "Library", false));

    let screen = col()
        .w_full()
        .h_full()
        .pt(m.px(48.0))
        .px(m.px(96.0))
        .pb(m.px(44.0))
        .gap(m.px(32.0))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(m.px(48.0))
                .child(song_card(m, assets, song, st, &rows))
                .child(standings),
        )
        .child(hints);
    let screen = if in_race {
        screen.on_press(|app: &mut EncoreApp| app.results.skipped = true)
    } else {
        screen
    };
    stage_shell(assets, true, screen)
}

/// A part's row size for its number of singers (`is-dense`, `is-compact`), and whether they stand in two columns.
fn row_size(n: usize, part_w: f32, is_parts: bool) -> (RowSize, bool) {
    let compact = n > CROWDED;
    let split = compact && !is_parts;
    let h = if compact {
        66.0
    } else if n > 4 {
        74.0
    } else {
        96.0
    };
    (
        RowSize {
            w: if split { (part_w - 14.0) / 2.0 } else { part_w },
            h,
            dense: n > 4,
            compact,
        },
        split,
    )
}

fn rows_height(n: usize, part_w: f32, is_parts: bool) -> f32 {
    let (z, split) = row_size(n, part_w, is_parts);
    let lines = if split { n.div_ceil(2) } else { n };
    lines as f32 * z.h + lines.saturating_sub(1) as f32 * 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_held_at_the_top_stay_apart() {
        let ys = spread(&[0.0, 5.0, 100.0], 30.0, 20.0, 200.0);
        assert_eq!(ys, [20.0, 50.0, 100.0]);
    }

    #[test]
    fn a_chart_pill_springs_to_its_place_quickly() {
        let mut pill = (1.0, 0.0);
        for _ in 0..15 {
            pill = spring_step(pill, 0.0, 1.0 / 60.0);
        }
        assert!(pill.0.abs() < 0.02, "{pill:?}");
        // A slow frame doesn't throw it off
        let slow = spring_step((1.0, 0.0), 0.0, 0.1);
        assert!((-0.2..1.0).contains(&slow.0), "{slow:?}");
    }

    #[test]
    fn a_line_climbs_smoothly_to_the_final_score() {
        let line = sample_series(&[(10_000.0, 400), (50_000.0, 900)], 100_000.0, 1_000);
        assert_eq!((line[0], line[COLUMNS]), (0.0, 1_000.0));
        assert!(line.windows(2).all(|w| w[1] >= w[0]));
    }
}
