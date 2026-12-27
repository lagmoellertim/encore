//! Sessions: the hub (start one, see it while it runs, end it), a session's summary and what is counted for them, on
//! the store's own sessions and rounds.

use crate::app::EncoreApp;
use crate::design::assets::AssetBank;
use crate::design::dialog;
use crate::design::emojis::emoji_of;
use crate::design::kit::{
    button, cover_art, emoji, focus_ring, hint_bar_el, icon, mic_glyph, ringed_button,
    screen_frame, screen_top, section_overline, stage_shell, star, ButtonKind, ButtonSize,
    MouseEnter,
};
use crate::design::motion::{self, Tabs};
use crate::design::pickers;
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, display_tracked, lh, tnum, R_CARD, R_L, R_M, R_PILL, R_XL,
};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::results::ease_out;
use crate::screens::sing::format_thousands;
use crate::shell::{ScreenRoute, ShellAction, ShellTransition, TabRoute, ToastKind};
use chrono::TimeZone;
use encore_store::{SessionDetail, SessionRecord, SessionRound, SessionScore, SessionSinger};
use rune::{col, el, row, text, Color, Cursor, El};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/* ---------------- The model ---------------- */

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum SessionSort {
    #[default]
    Total,
    Average,
    Best,
}

const SORTS: [(SessionSort, &str); 3] = [
    (SessionSort::Total, "Total"),
    (SessionSort::Average, "Average"),
    (SessionSort::Best, "Best round"),
];

#[derive(Clone, Debug, Default)]
pub struct Standing {
    pub name: String,
    /// 1 for the first; singers level on the sorted value share the rank.
    pub rank: u32,
    pub total: u32,
    pub rounds: u32,
    pub average: u32,
    pub best: u32,
    pub golden: u32,
}

pub struct Highlight {
    id: &'static str,
    label: &'static str,
    who: String,
    value: String,
    detail: Option<String>,
    quote: Option<String>,
}

/// The scores sung with a name: only these count.
fn named(r: &SessionRound) -> Vec<(&str, &SessionScore)> {
    r.scores
        .iter()
        .filter_map(|s| {
            s.singer_name
                .as_deref()
                .filter(|n| !n.trim().is_empty())
                .map(|n| (n, s))
        })
        .collect()
}

/// Names are matched without regard to case, as the name lists match them.
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn counted_rounds(rounds: &[SessionRound]) -> Vec<&SessionRound> {
    rounds.iter().filter(|r| !named(r).is_empty()).collect()
}

/// "Mila", "Mila & Jonas", "Mila, Jonas & Ava".
fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} & {last}", rest.join(", ")),
    }
}

pub fn standings(rounds: &[SessionRound], sort: SessionSort) -> Vec<Standing> {
    let mut list: Vec<Standing> = Vec::new();
    for round in rounds {
        // A singer on two mics of one round (rare) counts with their better one
        let mut best: Vec<(&str, &SessionScore)> = Vec::new();
        for (n, s) in named(round) {
            match best.iter_mut().find(|b| same_name(b.0, n)) {
                Some(b) if s.score > b.1.score => b.1 = s,
                Some(_) => {}
                None => best.push((n, s)),
            }
        }
        for (n, s) in best {
            let i = list
                .iter()
                .position(|x| same_name(&x.name, n))
                .unwrap_or_else(|| {
                    list.push(Standing {
                        name: n.into(),
                        ..Default::default()
                    });
                    list.len() - 1
                });
            let st = &mut list[i];
            st.total += s.score;
            st.rounds += 1;
            st.best = st.best.max(s.score);
            st.golden += s.golden_hit;
        }
    }
    for s in &mut list {
        s.average = (s.total as f64 / s.rounds as f64).round() as u32;
    }
    let key = |s: &Standing| match sort {
        SessionSort::Total => s.total,
        SessionSort::Average => s.average,
        SessionSort::Best => s.best,
    };
    list.sort_by(|a, b| {
        key(b)
            .cmp(&key(a))
            .then(b.total.cmp(&a.total))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    for i in 0..list.len() {
        list[i].rank = if i > 0 && key(&list[i - 1]) == key(&list[i]) {
            list[i - 1].rank
        } else {
            i as u32 + 1
        };
    }
    list
}

/// Everyone level on the top value; nobody when the top is 0.
fn leaders(list: &[Standing], value: impl Fn(&Standing) -> u32) -> Vec<&Standing> {
    let top = list.iter().map(&value).max().unwrap_or(0);
    if top == 0 {
        Vec::new()
    } else {
        list.iter().filter(|s| value(s) == top).collect()
    }
}

pub fn highlights(rounds: &[SessionRound]) -> Vec<Highlight> {
    let counted = counted_rounds(rounds);
    let all: Vec<(&str, &SessionScore, &SessionRound)> = counted
        .iter()
        .flat_map(|r| named(r).into_iter().map(move |(n, s)| (n, s, *r)))
        .collect();
    let mut out = Vec::new();
    let mut add =
        |id, label, who: String, value: String, detail: Option<String>, quote: Option<String>| {
            out.push(Highlight {
                id,
                label,
                who,
                value,
                detail,
                quote,
            });
        };
    // The first of the best, as reduce keeps it
    let top = |v: &dyn Fn(&SessionScore) -> f64| {
        all.iter()
            .copied()
            .reduce(|a, b| if v(b.1) > v(a.1) { b } else { a })
    };
    let Some(best) = top(&|s| s.score as f64) else {
        return Vec::new();
    };
    let table = standings(rounds, SessionSort::Total);
    add(
        "best-round",
        "Best performance",
        best.0.into(),
        format_thousands(best.1.score),
        Some(best.2.title.clone()),
        None,
    );

    let busiest = leaders(&table, |s| s.rounds);
    if busiest.first().is_some_and(|b| b.rounds > 1) && busiest.len() < table.len() {
        let who: Vec<String> = busiest.iter().map(|s| s.name.clone()).collect();
        add(
            "most-songs",
            "Most songs",
            join_names(&who),
            format!("{} songs", busiest[0].rounds),
            None,
            None,
        );
    }
    let golden = leaders(&table, |s| s.golden);
    if !golden.is_empty() && golden.len() <= 2 {
        let who: Vec<String> = golden.iter().map(|s| s.name.clone()).collect();
        add(
            "golden",
            "Golden voice",
            join_names(&who),
            format!("{} golden notes", golden[0].golden),
            None,
            None,
        );
    }
    if let Some(s) = top(&|s| s.max_combo as f64).filter(|s| s.1.max_combo > 1) {
        add(
            "streak",
            "Longest streak",
            s.0.into(),
            format!("{} notes", s.1.max_combo),
            Some(s.2.title.clone()),
            None,
        );
    }
    let line = all
        .iter()
        .copied()
        .filter(|x| {
            x.1.best_line_ratio.is_some()
                && x.1
                    .best_line_text
                    .as_deref()
                    .is_some_and(|t| !t.trim().is_empty())
        })
        .reduce(|a, b| {
            if b.1.best_line_ratio > a.1.best_line_ratio {
                b
            } else {
                a
            }
        });
    if let Some(l) = line {
        add(
            "best-line",
            "Best line",
            l.0.into(),
            format!("{}%", (l.1.best_line_ratio.unwrap_or(0.0) * 100.0).round()),
            Some(l.2.title.clone()),
            l.1.best_line_text.as_ref().map(|t| t.trim().to_string()),
        );
    }
    // The best duet: the parts' best named singers, averaged
    let mut duet: Option<(u32, Vec<String>, String)> = None;
    for r in counted.iter().filter(|r| r.is_duet) {
        let mut parts: Vec<(&str, &SessionScore)> = Vec::new();
        for (n, s) in named(r) {
            match parts.iter_mut().find(|p| p.1.part == s.part) {
                Some(p) if s.score > p.1.score => *p = (n, s),
                Some(_) => {}
                None => parts.push((n, s)),
            }
        }
        if parts.len() < 2 {
            continue;
        }
        let score = (parts.iter().map(|p| p.1.score as f64).sum::<f64>() / parts.len() as f64)
            .round() as u32;
        if duet.as_ref().is_none_or(|d| score > d.0) {
            let mut names: Vec<String> = Vec::new();
            for (n, _) in &parts {
                if !names.iter().any(|x| same_name(x, n)) {
                    names.push(n.to_string());
                }
            }
            duet = Some((score, names, r.title.clone()));
        }
    }
    if let Some((score, names, title)) = duet {
        add(
            "duet",
            "Best duet",
            join_names(&names),
            format_thousands(score),
            Some(title),
            None,
        );
    }
    // The closest finish between two named singers on the same song
    let mut close: Option<(u32, &str, &str, &str)> = None;
    for r in &counted {
        let mut s = named(r);
        s.sort_by_key(|a| std::cmp::Reverse(a.1.score));
        if s.len() < 2 || same_name(s[0].0, s[1].0) {
            continue;
        }
        let gap = s[0].1.score - s[1].1.score;
        if close.is_none_or(|c| gap < c.0) {
            close = Some((gap, s[0].0, s[1].0, &r.title));
        }
    }
    if let Some((gap, win, lose, title)) = close.filter(|c| c.0 <= 500) {
        if gap == 0 {
            add(
                "closest",
                "Closest finish",
                format!("{win} & {lose}"),
                "A tie".into(),
                Some(title.into()),
                None,
            );
        } else {
            add(
                "closest",
                "Closest finish",
                win.into(),
                format!("by {}", format_thousands(gap)),
                Some(format!("over {lose} · {title}")),
                None,
            );
        }
    }
    // The song sung most often, when one was sung more than once
    let mut plays: HashMap<&str, (u32, &SessionRound)> = HashMap::new();
    for r in &counted {
        plays.entry(&r.song_id).or_insert((0, r)).0 += 1;
    }
    let most = plays.values().map(|p| p.0).max().unwrap_or(0);
    let tops: Vec<_> = plays.values().filter(|p| p.0 == most).collect();
    if tops.len() == 1 && most > 1 {
        add(
            "top-song",
            "Favourite song",
            tops[0].1.title.clone(),
            format!("{most}×"),
            Some(tops[0].1.artist.clone()),
            None,
        );
    }
    out
}

/// "2 h 15 min", "45 min", "less than a minute".
fn span_label(sec: i64) -> String {
    let min = sec / 60;
    if min < 1 {
        return "less than a minute".into();
    }
    match (min / 60, min % 60) {
        (0, x) => format!("{x} min"),
        (h, 0) => format!("{h} h"),
        (h, x) => format!("{h} h {x} min"),
    }
}

fn at_local(sec: i64, fmt: &str) -> String {
    chrono::Local
        .timestamp_opt(sec, 0)
        .single()
        .map(|d| d.format(fmt).to_string())
        .unwrap_or_default()
}

fn clock_of(sec: i64) -> String {
    at_local(sec, "%-I:%M %p")
}

fn day_of(sec: i64) -> String {
    at_local(sec, "%a, %b %-d, %Y")
}

fn now_sec() -> i64 {
    chrono::Utc::now().timestamp()
}

fn count(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/* ---------------- State ---------------- */

#[derive(Default)]
pub struct SessionsState {
    /// The route these were loaded for: `Some(None)` the hub, `Some(Some(id))` a summary.
    loaded: Option<Option<String>>,
    /// Something changed: load again.
    stale: bool,
    active: Option<SessionRecord>,
    active_detail: Option<SessionDetail>,
    past: Vec<SessionRecord>,
    detail: Option<SessionDetail>,
    /// The hub's focus; see [`focus_of`].
    at: Hub,
    /// Where the list was left, to come back to.
    last_past: Option<String>,
    top: Top,
    sort: SessionSort,
    /// The session ended a moment ago: its summary opens with the celebration.
    just_ended: Option<String>,
    celebrate: bool,
    now_sec: i64,
    entered_at: f64,
    now: f64,
    pub scroll: Rc<Cell<f32>>,
    /// Where the last scroll down began: still there, it is the end.
    down_from: Option<f32>,
    pub scroll_to: Option<f32>,
    /// The row of the list to bring into view.
    pub reveal: Option<String>,
}

impl SessionsState {
    /// Everything a move can change here.
    pub fn mark(&self) -> String {
        let place = (&self.at, self.top, self.sort, self.scroll_to);
        format!("{place:?}")
    }
}

pub const SCROLLER: &str = "session_summary";
pub const PAST: &str = "past_sessions";

/// What can have the focus in the hub.
#[derive(Clone, PartialEq, Default, Debug)]
enum Hub {
    #[default]
    Start,
    Scores,
    End,
    Past(String),
}

/// What can have the focus in a summary: both are in the top line, which never scrolls away.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Top {
    #[default]
    Sort,
    /// End session or Delete.
    Action,
}

/// The sessions that ended, the newest first.
fn ended(st: &SessionsState) -> impl Iterator<Item = &SessionRecord> {
    st.past.iter().filter(|e| e.ended_at.is_some())
}

/// The hub's buttons on the left, left to right.
fn hub_buttons(st: &SessionsState) -> &'static [Hub] {
    if st.active.is_some() {
        &[Hub::Scores, Hub::End]
    } else {
        &[Hub::Start]
    }
}

/// The hub's focus: where it was left, or on the first button when that is gone.
fn focus_of(st: &SessionsState) -> Hub {
    let there = match &st.at {
        Hub::Past(id) => ended(st).any(|e| e.id == *id),
        h => hub_buttons(st).contains(h),
    };
    if there {
        st.at.clone()
    } else {
        hub_buttons(st)[0].clone()
    }
}

fn load(app: &mut EncoreApp, id: Option<String>) {
    let demo = app.backend.store.is_none().then(|| demo_details(app));
    let st = &mut app.sessions_ui;
    st.now_sec = now_sec();
    if let Some(store) = &app.backend.store {
        match &id {
            Some(id) => st.detail = store.session_detail(id).ok().flatten(),
            None => {
                st.active = store.session_active().ok().flatten();
                st.past = store.session_list().unwrap_or_default();
                st.active_detail = st
                    .active
                    .as_ref()
                    .and_then(|a| store.session_detail(&a.id).ok().flatten());
            }
        }
    }
    if let Some(all) = demo {
        st.detail = all
            .iter()
            .find(|d| Some(&d.session.id) == id.as_ref())
            .cloned();
        st.active_detail = all.iter().find(|d| d.session.ended_at.is_none()).cloned();
        st.active = st.active_detail.as_ref().map(|d| d.session.clone());
        st.past = all.into_iter().map(|d| d.session).collect();
    } else {
        app.sessions = app.backend.load_sessions();
    }
    app.sessions_ui.loaded = Some(id);
    app.sessions_ui.stale = false;
}

/// Loads what the route shows and keeps the times moving; whether the screen still moves.
pub fn poll(app: &mut EncoreApp) -> bool {
    let ScreenRoute::Sessions { session_id } = app.shell.route.clone() else {
        app.sessions_ui.loaded = None;
        return false;
    };
    let t = app.last_t;
    let mut dirty = false;
    if app.sessions_ui.stale || app.sessions_ui.loaded.as_ref() != Some(&session_id) {
        let st = &mut app.sessions_ui;
        st.entered_at = t;
        if session_id.is_some() {
            st.top = Top::Sort;
            st.sort = SessionSort::Total;
            st.celebrate = st.just_ended == session_id;
            st.just_ended = None;
            st.scroll.set(0.0);
        } else if st.loaded.is_none() {
            st.at = Hub::default();
            st.last_past = None;
        } else if let Hub::Past(id) = &st.at {
            // Back from a summary: the list is where it was left
            st.reveal = Some(id.clone());
        }
        load(app, session_id);
        dirty = true;
    } else if now_sec() - app.sessions_ui.now_sec >= 30 {
        app.sessions_ui.now_sec = now_sec();
        dirty = true;
    }
    let st = &mut app.sessions_ui;
    st.now = t;
    // Everything comes in once, then the screen rests
    let still = app.backend.settings.reduce_motion;
    dirty || (!still && t - st.entered_at < 3.0)
}

/// Whether the screen counts the time of a running session.
pub fn counts_time(app: &EncoreApp) -> bool {
    let st = &app.sessions_ui;
    let shown = match &app.shell.route {
        ScreenRoute::Sessions { session_id: None } => st.active.as_ref(),
        ScreenRoute::Sessions { .. } => st.detail.as_ref().map(|d| &d.session),
        _ => None,
    };
    shown.is_some_and(|s| s.ended_at.is_none())
}

fn open(app: &mut EncoreApp, id: Option<String>) {
    app.dispatch(ShellAction::Navigate(ShellTransition::SwitchTab {
        tab: TabRoute::Sessions,
        get_songs_tab: None,
        section: None,
        shelf: None,
        session_id: id,
    }));
}

/// A session started, ended or went: the library's best scores and its Never sung shelf go by the running one.
fn changed(app: &mut EncoreApp) {
    app.sessions_ui.stale = true;
    app.sessions = app.backend.load_sessions();
    app.reload_songs();
}

fn ask_start(app: &mut EncoreApp) {
    let suggestion = at_local(now_sec(), "%A, %b %-d");
    dialog::prompt(
        app,
        "Name the session",
        "Session name",
        &suggestion,
        |a, name| {
            let earlier: Vec<SessionRecord> = ended(&a.sessions_ui)
                .filter(|s| s.here().next().is_some())
                .cloned()
                .collect();
            if earlier.is_empty() {
                start(a, &name, None);
            } else {
                pickers::open_people(a, earlier, move |a, from| start(a, &name, from.as_deref()));
            }
        },
    );
}

/// `people_of`: the earlier session whose people are here again.
fn start(app: &mut EncoreApp, name: &str, people_of: Option<&str>) {
    let store = app.backend.store.as_ref();
    match store.map(|s| s.session_start(name, people_of)) {
        Some(Ok(_)) => {
            changed(app);
            app.push_toast(
                format!("{name} is running: songs sung with a name count for it."),
                ToastKind::Success,
            );
        }
        _ => app.push_toast("Could not start the session.", ToastKind::Error),
    }
}

/// Ends a session; false (and a toast) when that failed.
fn end(app: &mut EncoreApp, id: &str) -> bool {
    let store = app.backend.store.as_ref();
    let done = store.is_some_and(|s| s.session_end(id).is_ok());
    if done {
        changed(app);
    } else {
        app.push_toast("Could not end the session.", ToastKind::Error);
    }
    done
}

fn ask_end(app: &mut EncoreApp, id: String, name: String) {
    dialog::confirm(
        app,
        format!("{name} ends now: songs sung later won't count for it."),
        "End session",
        move |a| {
            if end(a, &id) {
                a.sessions_ui.just_ended = Some(id.clone());
                open(a, Some(id.clone()));
            }
        },
    );
}

fn ask_delete(app: &mut EncoreApp, id: String, name: String) {
    dialog::confirm(
        app,
        format!("{name} and its scores are deleted for good."),
        "Delete",
        move |a| {
            // The list closes up: the focus goes to the one that takes its place
            let ids: Vec<&str> = ended(&a.sessions_ui).map(|e| e.id.as_str()).collect();
            let i = ids.iter().position(|x| *x == id);
            let next = i.and_then(|i| ids.get(i + 1).or(ids.get(i.checked_sub(1)?)));
            let next = next.map(|x| x.to_string());
            let store = a.backend.store.as_ref();
            if store.is_some_and(|s| s.session_delete(&id).is_ok()) {
                a.sessions_ui.at = next.clone().map_or(Hub::Start, Hub::Past);
                a.sessions_ui.last_past = next;
                changed(a);
                open(a, None);
            } else {
                a.push_toast("Could not delete the session.", ToastKind::Error);
            }
        },
    );
}

/// As Encore opens: a session nobody ended is asked about once its last song is long ago.
pub fn ask_forgotten(app: &mut EncoreApp) {
    let store = app.backend.store.as_ref();
    let Some(s) = store.and_then(|s| s.session_active().ok().flatten()) else {
        return;
    };
    if s.forgotten(now_sec()) {
        ask_continue(app, s);
    }
}

fn ask_continue(app: &mut EncoreApp, s: SessionRecord) {
    let when = at_local(s.last_at(), "%A, %b %-d at %-I:%M %p");
    let last = match s.last_round_at {
        Some(_) => format!("Its last song was on {when}."),
        None => format!("It started on {when}, and nobody has sung yet."),
    };
    dialog::choice(
        app,
        format!("{} is still running. {last}", s.name),
        Some("Until it ends, only its people can be picked."),
        "End session",
        "Continue",
        move |a| {
            if end(a, &s.id) {
                a.push_toast(
                    format!("{} ended. Its scores are under Session.", s.name),
                    ToastKind::Success,
                );
            }
        },
    );
}

/// The question of [`ask_forgotten`] about the demo's running session, for the previews.
pub fn show_forgotten(app: &mut EncoreApp) {
    let all = demo_details(app);
    if let Some(mut d) = all.into_iter().find(|d| d.session.ended_at.is_none()) {
        d.session.last_round_at = Some(now_sec() - 20 * 3600);
        ask_continue(app, d.session);
    }
}

/// Who's here? with the demo's sessions, for the previews.
pub fn show_people(app: &mut EncoreApp) {
    let all = demo_details(app).into_iter().map(|d| d.session).collect();
    pickers::open_people(app, all, |_, _| {});
}

/// The summary's button: ends the session, or deletes one that has ended.
fn act_on_shown(app: &mut EncoreApp) {
    if let Some(e) = app.sessions_ui.detail.as_ref().map(|d| d.session.clone()) {
        if e.ended_at.is_none() {
            ask_end(app, e.id, e.name)
        } else {
            ask_delete(app, e.id, e.name)
        }
    }
}

fn act(app: &mut EncoreApp, h: Hub) {
    if let Hub::Past(id) = &h {
        app.sessions_ui.last_past = Some(id.clone());
    }
    app.sessions_ui.at = h.clone();
    match h {
        Hub::Start => ask_start(app),
        Hub::Scores => {
            if let Some(id) = app.sessions_ui.active.as_ref().map(|a| a.id.clone()) {
                open(app, Some(id));
            }
        }
        Hub::End => {
            if let Some(a) = app.sessions_ui.active.clone() {
                ask_end(app, a.id, a.name);
            }
        }
        Hub::Past(id) => open(app, Some(id)),
    }
}

/// A step in the hub: the buttons on the left, the list of earlier sessions on the right.
fn move_hub(st: &SessionsState, d: Direction) -> Hub {
    let at = focus_of(st);
    let list: Vec<&str> = ended(st).map(|e| e.id.as_str()).collect();
    let past = |i: usize| Hub::Past(list[i].to_string());
    let buttons = hub_buttons(st);
    if let Hub::Past(id) = &at {
        let i = list.iter().position(|x| x == id).unwrap_or(0);
        return match d {
            Direction::Up => past(i.saturating_sub(1)),
            Direction::Down => past((i + 1).min(list.len() - 1)),
            Direction::Left => buttons[buttons.len() - 1].clone(),
            Direction::Right => at,
        };
    }
    let i = buttons.iter().position(|b| *b == at).unwrap_or(0);
    match d {
        Direction::Left => buttons[i.saturating_sub(1)].clone(),
        Direction::Right if i + 1 < buttons.len() => buttons[i + 1].clone(),
        Direction::Right if !list.is_empty() => {
            let left = st.last_past.as_deref();
            past(list.iter().position(|x| Some(*x) == left).unwrap_or(0))
        }
        _ => at,
    }
}

fn has_scores(st: &SessionsState) -> bool {
    let rounds = st.detail.as_ref().map(|d| &d.rounds);
    rounds.is_some_and(|r| !counted_rounds(r).is_empty())
}

/// The summary's focus: without scores there is nothing to sort.
fn top_of(st: &SessionsState) -> Top {
    if has_scores(st) {
        st.top
    } else {
        Top::Action
    }
}

fn handle_summary(app: &mut EncoreApp, action: SemanticAction) {
    let scored = has_scores(&app.sessions_ui);
    let st = &mut app.sessions_ui;
    let i = SORTS.iter().position(|s| s.0 == st.sort).unwrap_or(0);
    let at = top_of(st);
    match action {
        SemanticAction::Prev | SemanticAction::Next if scored => {
            let step = if action == SemanticAction::Next {
                1
            } else {
                SORTS.len() - 1
            };
            st.sort = SORTS[(i + step) % SORTS.len()].0;
            st.top = Top::Sort;
        }
        SemanticAction::Move(Direction::Left) => match at {
            Top::Action => st.top = Top::Sort,
            Top::Sort => st.sort = SORTS[i.saturating_sub(1)].0,
        },
        SemanticAction::Move(Direction::Right) if at == Top::Sort => match SORTS.get(i + 1) {
            Some(s) => st.sort = s.0,
            None => st.top = Top::Action,
        },
        SemanticAction::Move(d @ (Direction::Up | Direction::Down)) => {
            let step = if d == Direction::Up { -240.0 } else { 240.0 };
            let (w, h) = app.viewport;
            let step = step * StageMetrics::fit(w.max(1.0), h.max(1.0)).scale;
            let from = st.scroll_to.unwrap_or(st.scroll.get());
            let end = step > 0.0 && st.scroll_to.is_none() && st.down_from == Some(from);
            st.down_from = (step > 0.0).then_some(from);
            let to = (from + step).max(0.0);
            if !end && to != from {
                st.scroll_to = Some(to);
            }
        }
        SemanticAction::Confirm if at == Top::Action => act_on_shown(app),
        SemanticAction::Menu => act_on_shown(app),
        _ => {}
    }
}

pub fn handle(app: &mut EncoreApp, action: SemanticAction) {
    if matches!(
        &app.shell.route,
        ScreenRoute::Sessions {
            session_id: Some(_)
        }
    ) {
        return handle_summary(app, action);
    }
    match action {
        SemanticAction::Move(d) => {
            let st = &mut app.sessions_ui;
            st.at = move_hub(st, d);
            if let Hub::Past(id) = &st.at {
                st.last_past = Some(id.clone());
                st.reveal = Some(id.clone());
            }
        }
        SemanticAction::Confirm => {
            let at = focus_of(&app.sessions_ui);
            act(app, at);
        }
        SemanticAction::Secondary => {
            let st = &app.sessions_ui;
            if let Hub::Past(id) = focus_of(st) {
                let name = ended(st).find(|e| e.id == id).map(|e| e.name.clone());
                ask_delete(app, id, name.unwrap_or_default());
            }
        }
        _ => {}
    }
}

/* ---------------- Drawing ---------------- */

/// The emojis the people of a session have in it.
fn emojis_of(s: &SessionRecord) -> HashMap<String, String> {
    s.people
        .iter()
        .filter_map(|p| Some((p.name.clone(), p.emoji.clone()?)))
        .collect()
}

/// Someone's emoji in a circle, or the mic a singer without one has everywhere.
fn face(m: StageMetrics, assets: &AssetBank, e: Option<&str>, size: f32, on_light: bool) -> El {
    let (ground, ink) = if on_light {
        (tokens::with_alpha(tokens::ink(), 0.14), tokens::ink())
    } else {
        (tokens::with_alpha(tokens::ivory(), 0.1), tokens::text_3())
    };
    el().size(m.px(size), m.px(size))
        .shrink()
        .radius(R_PILL)
        .fill(ground)
        .center()
        .child(match e.and_then(|e| assets.emoji_pixels(e)) {
            Some(px) => emoji(&px, m.px(size * 0.66)),
            None => mic_glyph(m, size, ink),
        })
}

/// How long the screen has been there. Standing still (Reduce Motion), everything has already come in.
fn age(st: &SessionsState) -> f64 {
    if motion::still() {
        60.0
    } else {
        st.now - st.entered_at
    }
}

/// `ence-rise`: in from 16 px below.
fn rise(m: StageMetrics, st: &SessionsState, e: El, delay: f64, dur: f64) -> El {
    let k = ease_out(age(st), delay, dur);
    if k >= 1.0 {
        e
    } else {
        e.opacity(k).offset(0.0, m.px(16.0 * (1.0 - k)))
    }
}

/// "Running since 3:05 PM", and what follows it: that it runs is said in the accent, as nothing else here is.
fn running_line(m: StageMetrics, since: i64, rest: &str) -> El {
    let part =
        |s: &str, weight: f32, c: Color| text(s).font(body(m.px(20.0), weight)).color(c).nowrap();
    let since = format!("since {}{rest}", clock_of(since));
    row()
        .gap(m.px(6.0))
        .child(part("Running", 700.0, tokens::accent_bright()))
        .child(part(&since, 400.0, tokens::text_2()))
}

pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    st: &SessionsState,
    session_id: Option<&str>,
    covered: bool,
) -> El {
    let content = match (session_id, &st.detail) {
        (Some(id), Some(d)) if d.session.id == id => summary(m, assets, input, st, d, covered),
        (Some(_), _) => el(),
        (None, _) if st.loaded != Some(None) => el(),
        (None, _) => hub(m, assets, input, st, covered),
    };
    stage_shell(assets, true, content)
}

/// Everyone who is here, as chips; past `max` only how many more.
fn people_el(m: StageMetrics, assets: &AssetBank, s: &SessionRecord, max: usize) -> El {
    let here: Vec<_> = s.here().collect();
    let shown = if here.len() > max {
        max - 1
    } else {
        here.len()
    };
    let chip = || {
        row()
            .h(m.px(44.0))
            .radius(R_PILL)
            .fill(tokens::raised_2())
            .center_y()
    };
    let label = |s: &str, c: Color| text(s).font(body(m.px(20.0), 600.0)).color(c).nowrap();
    let mut r = row().w_full().flex_wrap().gaps(m.px(10.0), m.px(10.0));
    for p in &here[..shown] {
        r = r.child(
            chip()
                .pl(m.px(7.0))
                .pr(m.px(18.0))
                .gap(m.px(10.0))
                .child(face(m, assets, p.emoji.as_deref(), 30.0, false))
                .child(
                    label(&p.name, tokens::ivory())
                        .max_w(m.px(200.0))
                        .truncate(),
                ),
        );
    }
    if shown < here.len() {
        let more = format!("+{}", here.len() - shown);
        r = r.child(chip().px(m.px(18.0)).child(label(&more, tokens::text_2())));
    }
    r
}

fn hub(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    st: &SessionsState,
    covered: bool,
) -> El {
    let focus = focus_of(st);
    let now_w = (1728.0 - 48.0) * 1.15 / 2.15;
    let past_w = 1728.0 - 48.0 - now_w;
    let name = |s: &str| {
        text(s)
            .w_full()
            .font(lh(display_tracked(m.px(64.0), 800.0, -0.04), 1.0))
            .color(tokens::ivory())
    };
    let para = |s: String, c: Color| {
        text(s)
            .w(m.px(720.0))
            .wrap()
            .font(lh(body(m.px(20.0), 400.0), 1.45))
            .color(c)
    };
    let btn = |label: &str, kind: ButtonKind, ic: Option<&str>, h: Hub| {
        let hovered = h.clone();
        ringed_button(m, input, label, kind, ic, focus == h && !covered)
            .key(format!("session_{h:?}"))
            .on_mouse_enter(move |a| a.sessions_ui.at = hovered.clone())
            .on_press(move |a: &mut EncoreApp| act(a, h.clone()))
    };
    let mut now = col()
        .w(m.px(now_w))
        .h_full()
        .padding(m.px(48.0))
        .gap(m.px(18.0))
        .radius(m.px(R_CARD))
        .fill(tokens::raised());
    if let Some(a) = &st.active {
        now = now.child(name(&a.name)).child(running_line(
            m,
            a.started_at,
            &format!(
                " · {} · {}",
                span_label(st.now_sec - a.started_at),
                count(a.rounds, "song", "songs")
            ),
        ));
        if a.here().next().is_some() {
            now = now.child(people_el(m, assets, a, 9));
        }
        let top = st
            .active_detail
            .as_ref()
            .map(|d| standings(&d.rounds, SessionSort::Total))
            .unwrap_or_default();
        if top.is_empty() {
            now = now.child(para(
                "Whoever gets a name on a mic joins in, and every song they sing counts. Singers without a name don’t count.".into(),
                tokens::text_3(),
            ));
        } else {
            let emojis = emojis_of(a);
            let mut list = col()
                .w_full()
                .max_w(m.px(640.0))
                .gap(m.px(10.0))
                .mt(m.px(8.0));
            for s in top.iter().take(3) {
                let first = s.rank == 1;
                let fg = if first {
                    tokens::ink()
                } else {
                    tokens::ivory()
                };
                let e = emoji_of(&emojis, Some(&s.name));
                list = list.child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(m.px(16.0))
                        .px(m.px(22.0))
                        .py(m.px(12.0))
                        .radius(m.px(R_L))
                        .fill(if first {
                            tokens::gold()
                        } else {
                            tokens::raised_2()
                        })
                        .child(el().w(m.px(26.0)).center().child(if first {
                            star(m.px(24.0), fg)
                        } else {
                            text(s.rank.to_string())
                                .font(display_tracked(m.px(24.0), 800.0, 0.0))
                                .color(fg)
                        }))
                        .child(face(m, assets, e.as_deref(), 38.0, first))
                        .child(
                            text(&s.name)
                                .grow(1.0)
                                .min_w(0.0)
                                .font(body(m.px(24.0), 700.0))
                                .color(fg)
                                .nowrap()
                                .truncate(),
                        )
                        .child(
                            text(format_thousands(s.total))
                                .font(tnum(display_tracked(m.px(28.0), 800.0, 0.0)))
                                .color(fg)
                                .nowrap(),
                        ),
                );
            }
            now = now.child(list);
        }
        now = now.child(el().grow(1.0)).child(
            row()
                .gap(m.px(16.0))
                .child(btn("Show scores", ButtonKind::Primary, None, Hub::Scores))
                .child(btn("End session", ButtonKind::Secondary, None, Hub::End)),
        );
    } else {
        now = now
            .child(icon("party", m.px(64.0), tokens::ivory()))
            .child(name("Start a session"))
            .child(para(
                "For a party or a get-together. Only the people who are there can be picked, and every song sung with a name counts until you end it. Then see who won, the highlights and every song.".into(),
                tokens::text_2(),
            ))
            .child(para(
                "Just singing a song in between needs no session.".into(),
                tokens::text_3(),
            ))
            .child(el().grow(1.0))
            .child(row().child(btn(
                "Start a session",
                ButtonKind::Primary,
                Some("plus"),
                Hub::Start,
            )));
    }

    let mut past = col()
        .w(m.px(past_w))
        .h_full()
        .gap(m.px(16.0))
        .child(section_overline(m, "EARLIER SESSIONS"));
    if ended(st).next().is_none() {
        past = past.child(para(
            "Sessions that ended show here, with their scores.".into(),
            tokens::text_3(),
        ));
    } else {
        let mut list = col()
            .key(PAST)
            // The ring's room is outside the column, so the rows line up with its title
            .w(m.px(past_w + 12.0))
            .ml(m.px(-6.0))
            .grow(1.0)
            .min_h(0.0)
            .padding(m.px(6.0))
            .gap(m.px(10.0))
            .scroll(rune::ScrollSpec::default())
            .scroll_margin(m.px(8.0));
        for e in ended(st) {
            let (id, hovered) = (e.id.clone(), e.id.clone());
            let on = !covered && matches!(&focus, Hub::Past(x) if *x == e.id);
            let r = row()
                .key(format!("past_{}", e.id))
                .w_full()
                .px(m.px(24.0))
                .py(m.px(16.0))
                .gap(m.px(16.0))
                .center_y()
                .radius(m.px(R_XL))
                .fill(tokens::raised())
                .hover_fill(tokens::raised_2())
                .cursor(Cursor::Pointer)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(m.px(2.0))
                        .child(
                            text(&e.name)
                                .font(display_tracked(m.px(28.0), 800.0, -0.02))
                                .color(tokens::ivory())
                                .nowrap()
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{} · {} · {}",
                                day_of(e.started_at),
                                count(e.rounds, "song", "songs"),
                                count(e.singers, "singer", "singers")
                            ))
                            .font(body(m.px(20.0), 400.0))
                            .color(tokens::text_3())
                            .nowrap()
                            .truncate(),
                        ),
                )
                .child(icon("forward", m.px(22.0), tokens::text_3()));
            list = list.child(
                focus_ring(m, input, r, on)
                    // The first one lies at the list's very edge
                    .offset(0.0, 0.0)
                    .on_mouse_enter(move |a| {
                        a.sessions_ui.at = Hub::Past(hovered.clone());
                        a.sessions_ui.last_past = Some(hovered.clone());
                    })
                    .on_press(move |a: &mut EncoreApp| act(a, Hub::Past(id.clone()))),
            );
        }
        past = past.child(list);
    }
    let hints = (!covered).then(|| {
        let confirm = match focus {
            Hub::Start => "Start a session",
            Hub::End => "End session",
            _ => "Show scores",
        };
        let mut list = vec![("move", "Move"), ("confirm", confirm)];
        if matches!(focus, Hub::Past(_)) {
            list.push(("secondary", "Delete"));
        }
        list.push(("back", "Back"));
        hint_bar_el(m, input, &list, None)
    });
    let body_el = row()
        .w_full()
        .h_full()
        .gap(m.px(48.0))
        .child(rise(m, st, now, 0.0, 0.5))
        .child(rise(m, st, past, 0.08, 0.5));
    screen_frame(
        m,
        Some(screen_top(
            m,
            "Session",
            |a| a.dispatch(ShellAction::Back),
            None,
        )),
        body_el,
        hints,
    )
}

/// What the leaderboard goes by: tabs in the top line, so they stay in sight while the page scrolls.
fn sort_tabs(m: StageMetrics, input: &InputState, st: &SessionsState, on: bool) -> El {
    let name = SORTS.iter().find(|s| s.0 == st.sort).map(|s| s.1);
    let track = motion::tab_track("session_sort", name, |tabs| {
        let over = tabs == Tabs::Over;
        let mut track = row()
            .gap(m.px(4.0))
            .padding(m.px(6.0))
            .radius(R_PILL)
            .fill(if over {
                tokens::TRANSPARENT
            } else {
                tokens::raised()
            })
            .center_y();
        for (s, label) in SORTS {
            let (fill, fg) = tabs.colors(s == st.sort);
            let copy = if over { "over_" } else { "" };
            let mut tab = el()
                .key(format!("{copy}sort_{label}"))
                .h(m.px(46.0))
                .px(m.px(20.0))
                .radius(R_PILL)
                .fill(fill)
                .motion(rune::Spring::NONE)
                .center()
                .child(text(label).font(body(m.px(18.0), 600.0)).color(fg).nowrap());
            if !over {
                tab = focus_ring(m, input, tab, on && s == st.sort);
                tab = motion::tab_at(tab, "session_sort", label.to_string())
                    .cursor(Cursor::Pointer)
                    .on_press(move |a: &mut EncoreApp| {
                        a.sessions_ui.sort = s;
                        a.sessions_ui.top = Top::Sort;
                    });
            }
            track = track.child(tab);
        }
        track
    });
    row()
        .gap(m.px(14.0))
        .center_y()
        .child(
            text("Leaderboard by")
                .font(body(m.px(18.0), 400.0))
                .color(tokens::text_3())
                .nowrap(),
        )
        .child(track)
}

fn summary(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    st: &SessionsState,
    d: &SessionDetail,
    covered: bool,
) -> El {
    let e = &d.session;
    let live = e.ended_at.is_none();
    let since = age(st);
    let emojis = emojis_of(e);
    let podium: Vec<Standing> = standings(&d.rounds, SessionSort::Total)
        .into_iter()
        .take(3)
        .collect();
    let counted = counted_rounds(&d.rounds);
    let first: Vec<String> = podium
        .iter()
        .filter(|s| s.rank == 1)
        .map(|s| s.name.clone())
        .collect();
    let winners = join_names(&first);
    // The first place is told once the podium is up
    let told = !st.celebrate || since >= 1.4;
    let headline = if counted.is_empty() {
        if live {
            "No songs with a name yet".into()
        } else {
            "No songs with a name".into()
        }
    } else if st.celebrate {
        if told {
            format!(
                "{winners} {}!",
                if first.len() > 1 { "win" } else { "wins" }
            )
        } else {
            format!("{} is over", e.name)
        }
    } else if live {
        "The scores so far".into()
    } else {
        format!("{winners} won")
    };
    let mut h2 = text(headline)
        .font(lh(display_tracked(m.px(56.0), 800.0, -0.04), 1.0))
        .color(tokens::ivory())
        .nowrap();
    if st.celebrate && told {
        let k = ((since - 1.4) / 0.55).clamp(0.0, 1.0) as f32;
        h2 = h2.opacity((k * 2.0).min(1.0)).scale(0.85 + 0.15 * k);
    }
    let line = match e.ended_at {
        None => running_line(m, e.started_at, ""),
        Some(end) => text(format!(
            "{} · {} to {}",
            day_of(e.started_at),
            clock_of(e.started_at),
            clock_of(end)
        ))
        .font(body(m.px(20.0), 400.0))
        .color(tokens::text_3())
        .nowrap(),
    };

    let seen = st.scroll.clone();
    let mut page = col()
        .key(SCROLLER)
        .w_full()
        .h_full()
        .pt(m.px(4.0))
        .pr(m.px(8.0))
        .pb(m.px(40.0))
        .pl(m.px(4.0))
        .gap(m.px(40.0))
        .scroll(rune::ScrollSpec::default())
        .on_scroll_offset(move |p| seen.set(p.offset[1]))
        .child(col().gap(m.px(14.0)).child(row().child(h2)).child(line));

    if counted.is_empty() {
        page = page.child(
            text(if live {
                "Sing a song with a name and it shows here. Singers without a name don’t count."
            } else {
                "Nobody with a name sang while this session ran."
            })
            .font(body(m.px(22.0), 400.0))
            .color(tokens::text_3()),
        );
    } else {
        page = page
            .child(
                row()
                    .w_full()
                    .gap(m.px(48.0))
                    .items_end()
                    .child(podium_el(m, assets, st, &podium, &emojis, since))
                    .child(board(m, assets, st, &d.rounds, &emojis)),
            )
            .child(numbers_el(m, st, d, &counted, live))
            .child(lights_el(m, st, &d.rounds))
            .child(songs_el(m, assets, &counted, &emojis));
    }

    let at = top_of(st);
    let end = if live { "End session" } else { "Delete" };
    let mut status = row().gap(m.px(20.0)).center_y();
    if !counted.is_empty() {
        status = status.child(sort_tabs(m, input, st, at == Top::Sort && !covered));
    }
    let status = status.child(
        focus_ring(
            m,
            input,
            motion::gives(
                button(m, end, ButtonKind::Secondary, ButtonSize::M, None),
                "session_end",
                at == Top::Action && !covered,
            ),
            at == Top::Action && !covered,
        )
        .key("session_action")
        .on_mouse_enter(|a| a.sessions_ui.top = Top::Action)
        .on_press(act_on_shown),
    );
    let hints = (!covered).then(|| {
        let mut list = Vec::new();
        if !counted.is_empty() {
            list.extend([("move", "Scroll"), ("next", "Sort")]);
        }
        list.push(if at == Top::Action {
            ("confirm", end)
        } else {
            ("menu", end)
        });
        list.push(("back", "Back"));
        hint_bar_el(m, input, &list, None)
    });
    screen_frame(
        m,
        Some(screen_top(
            m,
            &e.name,
            |a| a.dispatch(ShellAction::Back),
            Some(status),
        )),
        page,
        hints,
    )
}

/// Second, first, third, left to right; the blocks rise in that order.
fn podium_el(
    m: StageMetrics,
    assets: &AssetBank,
    st: &SessionsState,
    top: &[Standing],
    emojis: &HashMap<String, String>,
    since: f64,
) -> El {
    let w = (640.0 - 28.0) / 3.0;
    let mut r = row()
        .size(m.px(640.0), m.px(460.0))
        .gap(m.px(14.0))
        .items_end();
    for (place, idx) in [(2, 1), (1, 0), (3, 2)] {
        let mut c = col().w(m.px(w)).items_center().gap(m.px(6.0));
        if let Some(s) = top.get(idx) {
            // Gold is only the winner's, with a star; the others are quiet
            let (tone, ink) = match s.rank {
                1 => (tokens::gold(), tokens::ink()),
                2 => (tokens::text_3(), tokens::ink()),
                _ => (tokens::line(), tokens::ivory()),
            };
            let h = [260.0, 205.0, 170.0][place - 1];
            let first = place == 1;
            let (delay, dur) = match (place, st.celebrate) {
                (1, true) => (0.8, 1.0),
                (1, false) => (0.3, 0.7),
                (2, c) => (0.15, if c { 1.0 } else { 0.7 }),
                (_, c) => (0.05, if c { 1.0 } else { 0.7 }),
            };
            let x = ((since - delay) / dur).clamp(0.0, 1.0) as f32;
            let k = crate::screens::results::bezier(x, [0.65, 0.0, 0.25, 1.0]);
            let text_delay = match (first, st.celebrate) {
                (true, true) => 1.5,
                (true, false) => 0.85,
                _ => 0.6,
            };
            let mut block = col()
                .w_full()
                .h(m.px(h * k))
                .corners([m.px(R_XL), m.px(R_XL), m.px(6.0), m.px(6.0)])
                .clip_corners([m.px(R_XL), m.px(R_XL), m.px(6.0), m.px(6.0)])
                .fill(tone)
                .items_center()
                .gap(m.px(8.0))
                .pt(m.px(18.0))
                .child(
                    text(s.rank.to_string())
                        .font(lh(display_tracked(m.px(72.0), 800.0, 0.0), 1.0))
                        .color(ink),
                );
            if s.rank == 1 {
                block = block.child(star(m.px(40.0), ink));
            }
            let e = emoji_of(emojis, Some(&s.name));
            let who = face(
                m,
                assets,
                e.as_deref(),
                if first { 60.0 } else { 48.0 },
                false,
            );
            let name = text(&s.name)
                .max_w(m.px(w))
                .font(display_tracked(
                    m.px(if first { 38.0 } else { 30.0 }),
                    800.0,
                    -0.02,
                ))
                .color(tokens::ivory())
                .nowrap()
                .truncate();
            let total = text(format_thousands(s.total))
                .font(tnum(body(m.px(20.0), 700.0)))
                .color(tokens::text_2())
                .nowrap();
            c = c
                .child(rise(m, st, who, text_delay, 0.45))
                .child(rise(m, st, name, text_delay, 0.45))
                .child(rise(m, st, total, text_delay, 0.45))
                .child(
                    col()
                        .w_full()
                        .h(m.px(h))
                        .mt(m.px(8.0))
                        .justify_end()
                        .child(block),
                );
        }
        r = r.child(c);
    }
    r
}

/// The leaderboard, sorted by the chosen column.
fn board(
    m: StageMetrics,
    assets: &AssetBank,
    st: &SessionsState,
    rounds: &[SessionRound],
    emojis: &HashMap<String, String>,
) -> El {
    let table = standings(rounds, st.sort);
    // The number columns are as wide as their widest cell, the name takes the rest
    let digits = |n: u32| {
        let s = format_thousands(n);
        s.chars()
            .map(|c| if c == ',' { 6.6 } else { 14.2 })
            .sum::<f32>()
    };
    type Cells = fn(&Standing) -> u32;
    let columns: [(&str, f32, Cells, Option<SessionSort>); 4] = [
        ("TOTAL", 50.0, |s| s.total, Some(SessionSort::Total)),
        ("SONGS", 52.0, |s| s.rounds, None),
        ("AVERAGE", 69.5, |s| s.average, Some(SessionSort::Average)),
        ("BEST", 39.0, |s| s.best, Some(SessionSort::Best)),
    ];
    let widths: Vec<f32> = columns
        .iter()
        .map(|(_, head, v, _)| table.iter().map(|s| digits(v(s))).fold(*head, f32::max) + 36.0)
        .collect();
    let label = |s: &str, on: bool| {
        section_overline(m, s)
            .color(if on {
                tokens::ivory()
            } else {
                tokens::text_3()
            })
            .nowrap()
    };
    let mut head = row()
        .w_full()
        .pb(m.px(4.0))
        .child(el().w(m.px(50.0)))
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .px(m.px(8.0))
                .child(label("SINGER", false)),
        );
    for ((name, _, _, sort), w) in columns.iter().zip(&widths) {
        head = head.child(
            row()
                .w(m.px(*w))
                .px(m.px(18.0))
                .justify_end()
                .child(label(name, *sort == Some(st.sort))),
        );
    }
    let mut rows = col().w_full().gap(m.px(6.0)).child(head);
    for (i, s) in table.iter().enumerate() {
        let e = emoji_of(emojis, Some(&s.name));
        let mut r = row()
            .w_full()
            .py(m.px(12.0))
            .center_y()
            .radius(m.px(R_L))
            .fill(tokens::raised())
            .child(
                row().w(m.px(50.0)).justify_center().child(
                    text(s.rank.to_string())
                        .font(tnum(display_tracked(m.px(22.0), 800.0, 0.0)))
                        .color(tokens::text_3()),
                ),
            )
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .px(m.px(8.0))
                    .gap(m.px(14.0))
                    .center_y()
                    .child(face(m, assets, e.as_deref(), 36.0, false))
                    .child(
                        text(&s.name)
                            .min_w(0.0)
                            .font(display_tracked(m.px(22.0), 800.0, 0.0))
                            .color(tokens::ivory())
                            .nowrap()
                            .truncate(),
                    ),
            );
        for ((_, _, v, sort), w) in columns.iter().zip(&widths) {
            let on = *sort == Some(st.sort);
            r = r.child(
                row().w(m.px(*w)).px(m.px(18.0)).justify_end().child(
                    text(format_thousands(v(s)))
                        .font(tnum(body(m.px(22.0), if on { 800.0 } else { 600.0 })))
                        .color(if on {
                            tokens::ivory()
                        } else {
                            tokens::text_2()
                        })
                        .nowrap(),
                ),
            );
        }
        rows = rows.child(rise(m, st, r, 0.12 + i as f64 * 0.05, 0.4));
    }
    col().grow(1.0).min_w(0.0).h_full().child(rows)
}

fn numbers_el(
    m: StageMetrics,
    st: &SessionsState,
    d: &SessionDetail,
    counted: &[&SessionRound],
    live: bool,
) -> El {
    let songs = counted.len();
    let distinct = counted
        .iter()
        .map(|r| &r.song_id)
        .collect::<HashSet<_>>()
        .len();
    let all: Vec<(&str, &SessionScore)> = counted.iter().flat_map(|r| named(r)).collect();
    let singers = all
        .iter()
        .map(|x| x.0.to_lowercase())
        .collect::<HashSet<_>>()
        .len();
    let sung_s = counted.iter().map(|r| r.duration_ms as i64).sum::<i64>() / 1000;
    let length = (d.session.ended_at.unwrap_or(st.now_sec) - d.session.started_at).max(0);
    let cells: [(&str, String); 6] = [
        (
            "SONGS",
            if distinct == songs {
                songs.to_string()
            } else {
                format!("{songs}, {distinct} different")
            },
        ),
        ("SINGERS", singers.to_string()),
        ("SUNG FOR", span_label(sung_s)),
        (
            "NOTES HIT",
            format_thousands(all.iter().map(|x| x.1.notes_hit).sum()),
        ),
        (
            "GOLDEN NOTES",
            format_thousands(all.iter().map(|x| x.1.golden_hit).sum()),
        ),
        (
            if live { "RUNNING FOR" } else { "LASTED" },
            span_label(length),
        ),
    ];
    let mut r = row().w_full().gap(m.px(12.0));
    for (label, value) in cells {
        let c = col()
            .flex_basis(0.0)
            .grow(1.0)
            .min_w(0.0)
            .gap(m.px(4.0))
            .px(m.px(20.0))
            .py(m.px(18.0))
            .radius(m.px(R_XL))
            .fill(tokens::raised())
            .child(section_overline(m, label).nowrap())
            .child(
                text(value)
                    .font(display_tracked(m.px(30.0), 800.0, -0.02))
                    .color(tokens::ivory())
                    .nowrap()
                    .truncate(),
            );
        r = r.child(rise(m, st, c, 0.2, 0.45));
    }
    r
}

fn lights_el(m: StageMetrics, st: &SessionsState, rounds: &[SessionRound]) -> El {
    let cell_w = (1716.0 - 3.0 * 14.0) / 4.0;
    // Four to a line; the best line takes two places
    let mut lines: Vec<(usize, Vec<El>)> = Vec::new();
    for (i, h) in highlights(rounds).into_iter().enumerate() {
        let gold = h.id == "best-round";
        let (fg, quiet) = if gold {
            (tokens::ink(), tokens::ink())
        } else {
            (tokens::ivory(), tokens::text_3())
        };
        let size = m.px(18.0);
        let ic = match h.id {
            "best-round" => star(size, fg),
            "golden" => star(size, tokens::gold()),
            "most-songs" => icon("mic", size, fg),
            "streak" => icon("gauge", size, fg),
            "best-line" => icon("speaker", size, fg),
            "duet" => icon("swap", size, fg),
            "closest" => icon("split", size, fg),
            _ => icon("heart", size, fg),
        };
        let span = if h.id == "best-line" { 2 } else { 1 };
        let mut c = col()
            .w(m.px(cell_w * span as f32 + 14.0 * (span as f32 - 1.0)))
            .gap(m.px(6.0))
            .px(m.px(24.0))
            .py(m.px(22.0))
            .radius(m.px(R_XL))
            .fill(if gold {
                tokens::gold()
            } else {
                tokens::raised()
            })
            .child(
                row().gap(m.px(8.0)).center_y().child(ic).child(
                    section_overline(m, &h.label.to_uppercase())
                        .color(quiet)
                        .nowrap(),
                ),
            )
            .child(
                text(h.who)
                    .font(display_tracked(m.px(30.0), 800.0, -0.02))
                    .color(fg)
                    .nowrap()
                    .truncate(),
            )
            .child(
                text(h.value)
                    .font(body(m.px(20.0), 700.0))
                    .color(fg)
                    .nowrap(),
            );
        if let Some(q) = h.quote {
            c = c.child(
                text(format!("“{q}”"))
                    .w_full()
                    .font(lh(display_tracked(m.px(24.0), 700.0, 0.0), 1.25))
                    .color(fg),
            );
        }
        if let Some(t) = h.detail {
            c = c.child(
                text(t)
                    .font(body(m.px(20.0), 400.0))
                    .color(quiet)
                    .nowrap()
                    .truncate(),
            );
        }
        let c = rise(m, st, c, 0.2 + i as f64 * 0.07, 0.45);
        match lines.last_mut() {
            Some((used, l)) if *used + span <= 4 => {
                *used += span;
                l.push(c);
            }
            _ => lines.push((span, vec![c])),
        }
    }
    let mut grid = col().w_full().gap(m.px(14.0));
    for (_, l) in lines {
        let mut r = row().w_full().gap(m.px(14.0));
        for c in l {
            r = r.child(c);
        }
        grid = grid.child(r);
    }
    col()
        .w_full()
        .gap(m.px(16.0))
        .child(section_overline(m, "HIGHLIGHTS"))
        .child(grid)
}

fn songs_el(
    m: StageMetrics,
    assets: &AssetBank,
    counted: &[&SessionRound],
    emojis: &HashMap<String, String>,
) -> El {
    let mut list = col().w_full().gap(m.px(8.0));
    for r in counted {
        let cover = r.cover_path.as_deref().and_then(|p| assets.load_cover(p));
        let mut singers = named(r);
        singers.sort_by_key(|a| std::cmp::Reverse(a.1.score));
        let mut pills = row().gap(m.px(10.0)).justify_end();
        for (i, (n, s)) in singers.iter().enumerate() {
            let top = i == 0 && singers.len() > 1;
            let fg = if top { tokens::ink() } else { tokens::ivory() };
            let e = emoji_of(emojis, Some(n));
            pills = pills.child(
                row()
                    .h(m.px(44.0))
                    .gap(m.px(10.0))
                    .pl(m.px(7.0))
                    .pr(m.px(18.0))
                    .center_y()
                    .radius(R_PILL)
                    .fill(if top {
                        tokens::ivory()
                    } else {
                        tokens::raised_2()
                    })
                    .child(face(m, assets, e.as_deref(), 30.0, top))
                    .child(
                        text(*n)
                            .max_w(m.px(180.0))
                            .font(body(m.px(20.0), 600.0))
                            .color(fg)
                            .nowrap()
                            .truncate(),
                    )
                    .child(
                        text(format_thousands(s.score))
                            .font(tnum(body(m.px(20.0), 700.0)))
                            .color(fg)
                            .nowrap(),
                    ),
            );
        }
        list = list.child(
            row()
                .w_full()
                .center_y()
                .gap(m.px(20.0))
                .px(m.px(20.0))
                .py(m.px(12.0))
                .radius(m.px(R_L))
                .fill(tokens::raised())
                .child(
                    el().w(m.px(104.0)).child(
                        text(clock_of(r.played_at))
                            .font(tnum(body(m.px(20.0), 600.0)))
                            .color(tokens::text_3())
                            .nowrap(),
                    ),
                )
                .child(cover_art(m, cover.as_ref(), 60.0, R_M, false).fill(tokens::raised_2()))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(&r.title)
                                .font(body(m.px(22.0), 700.0))
                                .color(tokens::ivory())
                                .nowrap()
                                .truncate(),
                        )
                        .child(
                            text(&r.artist)
                                .font(body(m.px(20.0), 400.0))
                                .color(tokens::text_3())
                                .nowrap()
                                .truncate(),
                        ),
                )
                .child(pills),
        );
    }
    col()
        .w_full()
        .gap(m.px(16.0))
        .child(section_overline(m, "EVERY SONG"))
        .child(list)
}

/* ---------------- The demo's sessions ---------------- */

type Person = (&'static str, Option<&'static str>);

/// The sessions of `seed_sessions` with made-up rounds, for the previews and tests, which have no store.
fn demo_details(app: &EncoreApp) -> Vec<SessionDetail> {
    const FRIENDS: &[Person] = &[
        ("Mila", Some("🐼")),
        ("Jonas", Some("🦊")),
        ("Ava", Some("🌵")),
        ("Theo", None),
        ("Lena", Some("🐙")),
    ];
    const FAMILY: &[Person] = &[
        ("Grandma", Some("🌻")),
        ("Ben", Some("🐸")),
        ("Clara", None),
        ("Mila", Some("⭐")),
    ];
    let now = now_sec();
    let about = |id: &str| match id {
        "friday-couch" => (now - 8_100, FRIENDS),
        "new-years-encore" => (now - 340 * 86_400, FAMILY),
        _ => (now - 150 * 86_400, &FRIENDS[..3]),
    };
    let songs = &app.songs;
    let detail = |s: &crate::backend::SessionItem| {
        let (started_at, people) = about(&s.id);
        demo_session(songs, s, started_at, people)
    };
    app.sessions.iter().map(detail).collect()
}

fn demo_session(
    songs: &[crate::backend::LibrarySongItem],
    s: &crate::backend::SessionItem,
    started_at: i64,
    people: &[Person],
) -> SessionDetail {
    let rounds: Vec<SessionRound> = (0..if songs.is_empty() { 0 } else { s.songs_sung })
        .map(|i| {
            let song = &songs[(i as usize * 3) % songs.len()];
            let singers = if song.is_duet { 2 } else { 1 + i % 3 };
            let score = |k: u32| {
                let who = (i + k) as usize % people.len();
                let score = 5_200 + (i * 37 + who as u32 * 29 + k * 11) % 43 * 100 + i * 13 % 100;
                SessionScore {
                    mic_number: k + 1,
                    part: if song.is_duet { k % 2 } else { 0 },
                    singer_name: Some(people[who].0.into()),
                    profile_id: None,
                    difficulty: "normal".into(),
                    score,
                    notes_hit: score / 40,
                    notes_total: 250,
                    golden_hit: score / 800,
                    golden_total: 14,
                    max_combo: score / 150,
                    accuracy: score as f64 / 10_000.0,
                    rating: "Star".into(),
                    best_line_text: Some("Hold the light until the morning comes".into()),
                    best_line_ratio: Some(score as f64 / 10_000.0),
                }
            };
            SessionRound {
                id: format!("{}-{i}", s.id),
                song_id: song.id.clone(),
                title: song.title.clone(),
                artist: song.artist.clone(),
                cover_path: song.cover_path.clone(),
                is_duet: song.is_duet,
                duration_ms: song.duration_ms as u32,
                key_shift: 0,
                played_at: started_at + 600 + i as i64 * 960,
                scores: (0..singers).map(score).collect(),
            }
        })
        .collect();
    let last = rounds.last().map(|r| r.played_at);
    let singers = standings(&rounds, SessionSort::Total).len() as u32;
    SessionDetail {
        session: SessionRecord {
            id: s.id.clone(),
            name: s.name.clone(),
            started_at,
            ended_at: (!s.active).then_some(last.unwrap_or(started_at) + 900),
            rounds: s.songs_sung,
            singers,
            last_round_at: last,
            people: people
                .iter()
                .map(|(name, emoji)| SessionSinger {
                    name: (*name).into(),
                    emoji: emoji.map(String::from),
                    here: true,
                })
                .collect(),
        },
        rounds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(name: &str, score: u32, part: u32) -> SessionScore {
        SessionScore {
            mic_number: 1,
            part,
            singer_name: (!name.is_empty()).then(|| name.into()),
            profile_id: None,
            difficulty: "normal".into(),
            score,
            notes_hit: 10,
            notes_total: 20,
            golden_hit: 1,
            golden_total: 2,
            max_combo: 5,
            accuracy: 0.5,
            rating: "Hopeful".into(),
            best_line_text: None,
            best_line_ratio: None,
        }
    }

    fn round(scores: Vec<SessionScore>) -> SessionRound {
        SessionRound {
            id: "r".into(),
            song_id: "s".into(),
            title: "Song".into(),
            artist: "Band".into(),
            cover_path: None,
            is_duet: false,
            duration_ms: 1000,
            key_shift: 0,
            played_at: 0,
            scores,
        }
    }

    #[test]
    fn standings_share_ranks_and_skip_the_unnamed() {
        let rounds = vec![
            round(vec![
                score("Mila", 5000, 0),
                score("Jonas", 5000, 0),
                score("", 9000, 0),
            ]),
            round(vec![score("Ava", 3000, 0)]),
        ];
        let t = standings(&rounds, SessionSort::Total);
        assert_eq!(
            t.iter()
                .map(|s| (s.name.as_str(), s.rank))
                .collect::<Vec<_>>(),
            [("Jonas", 1), ("Mila", 1), ("Ava", 3)]
        );
    }

    #[test]
    fn averages_count_rounds() {
        let rounds = vec![
            round(vec![score("Mila", 5000, 0)]),
            round(vec![score("Mila", 6001, 0)]),
        ];
        let t = standings(&rounds, SessionSort::Average);
        assert_eq!(
            (t[0].rounds, t[0].total, t[0].average, t[0].best),
            (2, 11001, 5501, 6001)
        );
    }

    #[test]
    fn spans_read_as_words() {
        assert_eq!(span_label(30), "less than a minute");
        assert_eq!(span_label(45 * 60), "45 min");
        assert_eq!(span_label(135 * 60), "2 h 15 min");
        assert_eq!(
            join_names(&["A".into(), "B".into(), "C".into()]),
            "A, B & C"
        );
    }
}
