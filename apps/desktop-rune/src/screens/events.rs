//! Events: a Rune port of `components/events/` (EventsView's hub and summary, `eventsModel.ts`, `events.css`), on the
//! store's own events and rounds.

use crate::app::EncoreApp;
use crate::design::assets::AssetBank;
use crate::design::dialog;
use crate::design::kit::{
    button, focus_ring, hint_el, icon, screen_frame, screen_top, stage_shell, star, ButtonKind,
    ButtonSize,
};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, display_tracked, hex, hexa, lh, ls, tnum, R_CARD, R_L, R_M, R_PILL, R_XL,
};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::results::ease_out;
use crate::screens::sing::format_thousands;
use crate::shell::{ScreenRoute, ShellAction, ShellTransition, TabRoute, ToastKind};
use chrono::TimeZone;
use encore_store::{EventDetail, EventRecord, EventRound, EventScore};
use rune::{canvas, col, el, row, text, Color, Cursor, El, Shape};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/* ---------------- The model (eventsModel.ts) ---------------- */

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum EventSort {
    #[default]
    Total,
    Average,
    Best,
}

const SORTS: [(EventSort, &str); 3] = [
    (EventSort::Total, "Total"),
    (EventSort::Average, "Average"),
    (EventSort::Best, "Best round"),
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
fn named(r: &EventRound) -> Vec<(&str, &EventScore)> {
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

fn counted_rounds(rounds: &[EventRound]) -> Vec<&EventRound> {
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

pub fn standings(rounds: &[EventRound], sort: EventSort) -> Vec<Standing> {
    let mut list: Vec<Standing> = Vec::new();
    for round in rounds {
        // A singer on two mics of one round (rare) counts with their better one
        let mut best: Vec<(&str, &EventScore)> = Vec::new();
        for (n, s) in named(round) {
            match best.iter_mut().find(|b| b.0 == n) {
                Some(b) if s.score > b.1.score => b.1 = s,
                Some(_) => {}
                None => best.push((n, s)),
            }
        }
        for (n, s) in best {
            let i = list.iter().position(|x| x.name == n).unwrap_or_else(|| {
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
        EventSort::Total => s.total,
        EventSort::Average => s.average,
        EventSort::Best => s.best,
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

pub fn highlights(rounds: &[EventRound]) -> Vec<Highlight> {
    let counted = counted_rounds(rounds);
    let all: Vec<(&str, &EventScore, &EventRound)> = counted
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
    let top = |v: &dyn Fn(&EventScore) -> f64| {
        all.iter()
            .copied()
            .reduce(|a, b| if v(b.1) > v(a.1) { b } else { a })
    };
    let Some(best) = top(&|s| s.score as f64) else {
        return Vec::new();
    };
    let table = standings(rounds, EventSort::Total);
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
        let mut parts: Vec<(&str, &EventScore)> = Vec::new();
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
                if !names.iter().any(|x| x == n) {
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
        s.sort_by(|a, b| b.1.score.cmp(&a.1.score));
        if s.len() < 2 || s[0].0 == s[1].0 {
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
    let mut plays: HashMap<&str, (u32, &EventRound)> = HashMap::new();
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

/* ---------------- State (EventsScreen) ---------------- */

#[derive(Default)]
pub struct EventsState {
    /// The route these were loaded for: `Some(None)` the hub, `Some(Some(id))` a summary.
    loaded: Option<Option<String>>,
    active: Option<EventRecord>,
    active_detail: Option<EventDetail>,
    past: Vec<EventRecord>,
    detail: Option<EventDetail>,
    at: usize,
    sort: EventSort,
    /// The event ended a moment ago: its summary opens with the celebration.
    just_ended: Option<String>,
    celebrate: bool,
    now_sec: i64,
    entered_at: f64,
    now: f64,
    pub scroll: Rc<Cell<f32>>,
    pub scroll_to: Option<f32>,
}

pub const SCROLLER: &str = "event_summary";

#[derive(Clone, PartialEq)]
enum Hub {
    Start,
    Scores,
    End,
    Past(EventRecord),
}

fn hub_order(st: &EventsState) -> Vec<Hub> {
    let mut v = if st.active.is_some() {
        vec![Hub::Scores, Hub::End]
    } else {
        vec![Hub::Start]
    };
    v.extend(
        st.past
            .iter()
            .filter(|e| e.ended_at.is_some())
            .cloned()
            .map(Hub::Past),
    );
    v
}

fn load(app: &mut EncoreApp, id: Option<String>) {
    let st = &mut app.events_ui;
    st.now_sec = now_sec();
    if let Some(store) = &app.backend.store {
        match &id {
            Some(id) => st.detail = store.event_detail(id).ok().flatten(),
            None => {
                st.active = store.event_active().ok().flatten();
                st.past = store.event_list().unwrap_or_default();
                st.active_detail = st
                    .active
                    .as_ref()
                    .and_then(|a| store.event_detail(&a.id).ok().flatten());
            }
        }
    }
    st.loaded = Some(id);
    app.events = app.backend.load_events();
}

/// Loads what the route shows and keeps the times moving; whether the screen still moves.
pub fn poll(app: &mut EncoreApp) -> bool {
    let ScreenRoute::Events { event_id } = app.shell.route.clone() else {
        app.events_ui.loaded = None;
        return false;
    };
    let t = app.last_t;
    let mut dirty = false;
    if app.events_ui.loaded.as_ref() != Some(&event_id) {
        let st = &mut app.events_ui;
        st.entered_at = t;
        st.at = 0;
        st.sort = EventSort::Total;
        st.celebrate = event_id.is_some() && st.just_ended == event_id;
        st.just_ended = None;
        st.scroll.set(0.0);
        load(app, event_id);
        dirty = true;
    } else if now_sec() - app.events_ui.now_sec >= 30 {
        app.events_ui.now_sec = now_sec();
        dirty = true;
    }
    let st = &mut app.events_ui;
    st.now = t;
    let live = st.active.is_some()
        || st
            .detail
            .as_ref()
            .is_some_and(|d| d.event.ended_at.is_none());
    // The running dot pulses; everything else comes in once
    let still = app.backend.settings.reduce_motion;
    dirty || (!still && (live || t - st.entered_at < 3.0))
}

fn open(app: &mut EncoreApp, id: Option<String>) {
    app.dispatch(ShellAction::Navigate(ShellTransition::SwitchTab {
        tab: TabRoute::Events,
        get_songs_tab: None,
        section: None,
        shelf: None,
        event_id: id,
    }));
}

fn ask_start(app: &mut EncoreApp) {
    let suggestion = format!("Event, {}", at_local(now_sec(), "%b %-d"));
    dialog::prompt(
        app,
        "Name the event",
        "Event name",
        &suggestion,
        |a, name| {
            a.events_ui.at = 0;
            match a.backend.store.as_ref().map(|s| s.event_start(&name)) {
                Some(Ok(_)) => {
                    load(a, None);
                    a.push_toast(
                        format!("{name} is running: songs sung with a name count for it."),
                        ToastKind::Success,
                    );
                }
                _ => a.push_toast("Could not start the event.", ToastKind::Error),
            }
        },
    );
}

fn ask_end(app: &mut EncoreApp, id: String, name: String) {
    dialog::confirm(
        app,
        format!("{name} ends now: songs sung later won't count for it."),
        "End event",
        move |a| {
            a.events_ui.at = 0;
            if a.backend
                .store
                .as_ref()
                .is_some_and(|s| s.event_end(&id).is_ok())
            {
                a.events_ui.just_ended = Some(id.clone());
                // From its own summary too: loaded again, with the celebration
                a.events_ui.loaded = None;
                open(a, Some(id.clone()));
            } else {
                a.push_toast("Could not end the event.", ToastKind::Error);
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
            a.events_ui.at = 0;
            if a.backend
                .store
                .as_ref()
                .is_some_and(|s| s.event_delete(&id).is_ok())
            {
                a.events_ui.loaded = None;
                open(a, None);
            } else {
                a.push_toast("Could not delete the event.", ToastKind::Error);
            }
        },
    );
}

fn menu(app: &mut EncoreApp) {
    if let Some(e) = app.events_ui.detail.as_ref().map(|d| d.event.clone()) {
        if e.ended_at.is_none() {
            ask_end(app, e.id, e.name)
        } else {
            ask_delete(app, e.id, e.name)
        }
    }
}

fn act(app: &mut EncoreApp, h: Hub) {
    match h {
        Hub::Start => ask_start(app),
        Hub::Scores => {
            if let Some(id) = app.events_ui.active.as_ref().map(|a| a.id.clone()) {
                open(app, Some(id));
            }
        }
        Hub::End => {
            if let Some(a) = app.events_ui.active.clone() {
                ask_end(app, a.id, a.name);
            }
        }
        Hub::Past(e) => open(app, Some(e.id)),
    }
}

pub fn handle(app: &mut EncoreApp, action: SemanticAction) {
    if matches!(&app.shell.route, ScreenRoute::Events { event_id: Some(_) }) {
        let turn = |st: &mut EventsState, d: usize| {
            let i = SORTS.iter().position(|s| s.0 == st.sort).unwrap_or(0);
            st.sort = SORTS[(i + d) % SORTS.len()].0;
        };
        match action {
            SemanticAction::Prev | SemanticAction::Move(Direction::Left) => {
                turn(&mut app.events_ui, SORTS.len() - 1)
            }
            SemanticAction::Next | SemanticAction::Move(Direction::Right) => {
                turn(&mut app.events_ui, 1)
            }
            SemanticAction::Move(d) => {
                let step = if d == Direction::Up { -240.0 } else { 240.0 };
                let from = app
                    .events_ui
                    .scroll_to
                    .unwrap_or(app.events_ui.scroll.get());
                app.events_ui.scroll_to = Some(
                    (from
                        + step
                            * StageMetrics::fit(app.viewport.0.max(1.0), app.viewport.1.max(1.0))
                                .scale)
                        .max(0.0),
                );
            }
            SemanticAction::Menu => menu(app),
            _ => {}
        }
        return;
    }
    let order = hub_order(&app.events_ui);
    let at = app.events_ui.at.min(order.len() - 1);
    match action {
        SemanticAction::Move(d) => {
            app.events_ui.at = if matches!(d, Direction::Up | Direction::Left) {
                at.saturating_sub(1)
            } else {
                (at + 1).min(order.len() - 1)
            };
        }
        SemanticAction::Confirm => act(app, order[at].clone()),
        SemanticAction::Secondary => {
            if let Hub::Past(e) = &order[at] {
                ask_delete(app, e.id.clone(), e.name.clone());
            }
        }
        _ => {}
    }
}

/* ---------------- Drawing ---------------- */

const GOLD: &str = "#ffc23d";
const GREEN: &str = "#3ecf8e";

fn over(m: StageMetrics, s: &str) -> El {
    text(s.to_uppercase())
        .font(ls(body(m.px(13.0), 800.0), 0.08))
        .color(tokens::text_3())
        .nowrap()
}

/// `ence-rise`: in from 16 px below.
fn rise(m: StageMetrics, st: &EventsState, e: El, delay: f64, dur: f64) -> El {
    let k = ease_out(st.now - st.entered_at, delay, dur);
    if k >= 1.0 {
        e
    } else {
        e.opacity(k).offset(0.0, m.px(16.0 * (1.0 - k)))
    }
}

fn live_tag(m: StageMetrics, st: &EventsState) -> El {
    // ence-pulse: 1.6 s, at half way 0.35 and 0.7 of its size
    let w = 0.5 - 0.5 * ((st.now / 1.6).fract() * std::f64::consts::TAU).cos() as f32;
    row()
        .gap(m.px(10.0))
        .px(m.px(14.0))
        .py(m.px(6.0))
        .radius(R_PILL)
        .fill(hexa(GREEN, 0.16))
        .center_y()
        .child(
            el().size(m.px(10.0), m.px(10.0))
                .radius(R_PILL)
                .fill(hex(GREEN))
                .opacity(1.0 - 0.65 * w)
                .scale(1.0 - 0.3 * w),
        )
        .child(
            text("RUNNING")
                .font(ls(body(m.px(15.0), 800.0), 0.06))
                .color(hex(GREEN))
                .nowrap(),
        )
}

pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    st: &EventsState,
    event_id: Option<&str>,
    dialog_open: bool,
) -> El {
    let content = match (event_id, &st.detail) {
        (Some(id), Some(d)) if d.event.id == id => summary(m, assets, input, st, d, dialog_open),
        (Some(_), _) => el(),
        (None, _) if st.loaded != Some(None) => el(),
        (None, _) => hub(m, input, st, dialog_open),
    };
    stage_shell(assets, true, content)
}

fn hub(m: StageMetrics, input: &InputState, st: &EventsState, dialog_open: bool) -> El {
    let order = hub_order(st);
    let focus = &order[st.at.min(order.len() - 1)];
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
        focus_ring(
            m,
            input,
            button(m, label, kind, ButtonSize::L, ic),
            *focus == h,
        )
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
        // The running event's card has a green light from its top left corner
        now = now.child(
            el().w_full()
                .h_full()
                .shape_with(|s, _| {
                    let g = rune::ShapeGradient::radial(
                        [0.0, 0.0],
                        [s[0] * 1.2, s[1] * 0.9],
                        [(0.0, hexa(GREEN, 0.14)), (0.6, hexa(GREEN, 0.0))],
                    );
                    Shape::new().rounded_rect_gradient(
                        [0.0, 0.0, s[0], s[1]],
                        s[0] * R_CARD / ((1728.0 - 48.0) * 1.15 / 2.15),
                        g,
                    )
                })
                .absolute(0.0, 0.0),
        );
        now = now
            .child(row().child(live_tag(m, st)))
            .child(name(&a.name))
            .child(para(
                format!(
                    "Since {} · {} · {} · {}",
                    clock_of(a.started_at),
                    span_label(st.now_sec - a.started_at),
                    count(a.rounds, "song", "songs"),
                    count(a.singers, "singer", "singers")
                ),
                tokens::text_2(),
            ));
        let top = st
            .active_detail
            .as_ref()
            .map(|d| standings(&d.rounds, EventSort::Total))
            .unwrap_or_default();
        if top.is_empty() {
            now = now.child(para("Every song sung with a name counts from now on. Singers without a name don’t count.".into(), tokens::text_3()));
        } else {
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
                list = list.child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(m.px(18.0))
                        .px(m.px(22.0))
                        .py(m.px(14.0))
                        .radius(m.px(R_L))
                        .fill(if first { hex(GOLD) } else { tokens::raised_2() })
                        .child(
                            el().w(m.px(28.0)).child(
                                text(s.rank.to_string())
                                    .font(display_tracked(m.px(24.0), 800.0, 0.0))
                                    .color(fg),
                            ),
                        )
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
                .child(btn(
                    "Show scores",
                    ButtonKind::Primary,
                    Some("star"),
                    Hub::Scores,
                ))
                .child(btn("End event", ButtonKind::Secondary, None, Hub::End)),
        );
    } else {
        now = now
            .child(icon("party", m.px(64.0), tokens::ivory()))
            .child(name("Start an event"))
            .child(para(
                "For a party or a get-together: every song sung with a name counts until you end it. Then see who won, the highlights and every song.".into(),
                tokens::text_2(),
            ))
            .child(el().grow(1.0))
            .child(row().child(btn("Start an event", ButtonKind::Primary, Some("plus"), Hub::Start)));
    }

    let mut past = col()
        .w(m.px(past_w))
        .h_full()
        .gap(m.px(16.0))
        .child(over(m, "Past events"));
    let ended: Vec<&EventRecord> = st.past.iter().filter(|e| e.ended_at.is_some()).collect();
    if ended.is_empty() {
        past = past.child(
            text("Ended events show here, with their scores.")
                .font(body(m.px(18.0), 400.0))
                .color(tokens::text_3()),
        );
    } else {
        let mut list = col()
            .key("past_events")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(m.px(6.0))
            .gap(m.px(10.0))
            .scroll(rune::ScrollSpec::default());
        for e in ended {
            let h = Hub::Past(e.clone());
            let on = *focus == h;
            let r = row()
                .key(format!("past_{}", e.id))
                .w_full()
                .px(m.px(24.0))
                .py(m.px(18.0))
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
                        .gap(m.px(4.0))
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
                            .font(body(m.px(16.0), 400.0))
                            .color(tokens::text_3())
                            .nowrap(),
                        ),
                )
                .child(icon("forward", m.px(22.0), tokens::text_3()));
            list = list.child(
                focus_ring(m, input, r, on).on_press(move |a: &mut EncoreApp| act(a, h.clone())),
            );
        }
        past = past.child(list);
    }
    let hints = (!dialog_open).then(|| {
        let mut r = row()
            .w_full()
            .h(m.px(30.0))
            .gap(m.px(28.0))
            .center_y()
            .child(hint_el(m, input, &["move"], "Move", false))
            .child(hint_el(
                m,
                input,
                &["confirm"],
                match focus {
                    Hub::Start => "Start an event",
                    Hub::End => "End event",
                    _ => "Show scores",
                },
                false,
            ));
        if matches!(focus, Hub::Past(_)) {
            r = r.child(hint_el(m, input, &["secondary"], "Delete", false));
        }
        r.child(hint_el(m, input, &["back"], "Back", false))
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
            "Events",
            |a| a.dispatch(ShellAction::Back),
            None,
        )),
        body_el,
        hints,
    )
}

fn summary(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    st: &EventsState,
    d: &EventDetail,
    dialog_open: bool,
) -> El {
    let e = &d.event;
    let live = e.ended_at.is_none();
    let since = st.now - st.entered_at;
    let podium: Vec<Standing> = standings(&d.rounds, EventSort::Total)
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
        .child(row().child(h2));

    if counted.is_empty() {
        page = page.child(
            text(if live {
                "Sing a song with a name and it shows here. Singers without a name don’t count."
            } else {
                "Nobody with a name sang while this event ran."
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
                    .child(podium_el(m, st, &podium, since))
                    .child(board(m, st, &d.rounds)),
            )
            .child(numbers_el(m, st, d, &counted, live))
            .child(lights_el(m, st, &d.rounds))
            .child(songs_el(m, assets, &counted));
    }

    let tag = if live {
        live_tag(m, st)
    } else {
        text(day_of(e.started_at))
            .font(body(m.px(18.0), 400.0))
            .color(tokens::text_3())
            .nowrap()
    };
    let status = row().gap(m.px(16.0)).center_y().child(tag).child(
        button(
            m,
            if live { "End event" } else { "Delete event" },
            ButtonKind::Ghost,
            ButtonSize::M,
            None,
        )
        .on_press(menu),
    );
    let sort = SORTS
        .iter()
        .find(|s| s.0 == st.sort)
        .map(|s| s.1)
        .unwrap_or("Total");
    let hints = (!dialog_open).then(|| {
        row()
            .w_full()
            .h(m.px(30.0))
            .gap(m.px(28.0))
            .center_y()
            .child(hint_el(m, input, &["move"], "Scroll", false))
            .child(hint_el(
                m,
                input,
                &["next"],
                &format!("Sort: {sort}"),
                false,
            ))
            .child(hint_el(
                m,
                input,
                &["menu"],
                if live { "End event" } else { "Delete" },
                false,
            ))
            .child(hint_el(m, input, &["back"], "Back", false))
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
fn podium_el(m: StageMetrics, st: &EventsState, top: &[Standing], since: f64) -> El {
    let w = (640.0 - 28.0) / 3.0;
    let mut r = row()
        .size(m.px(640.0), m.px(420.0))
        .gap(m.px(14.0))
        .items_end();
    for (place, idx) in [(2, 1), (1, 0), (3, 2)] {
        let mut c = col().w(m.px(w)).items_center().gap(m.px(6.0));
        if let Some(s) = top.get(idx) {
            // The foot is the tone at 55 % over ink
            let (tone, foot) = match s.rank {
                1 => (hex(GOLD), hex("#957228")),
                2 => (hex("#cfd6de"), hex("#7b7d81")),
                _ => (hex("#e09a5a"), hex("#845c38")),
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
            let block = col()
                .w_full()
                .h(m.px(h * k))
                .corners([m.px(R_XL), m.px(R_XL), m.px(6.0), m.px(6.0)])
                .clip_corners([m.px(R_XL), m.px(R_XL), m.px(6.0), m.px(6.0)])
                .gradient(tone, foot)
                .items_center()
                .pt(m.px(18.0))
                .child(
                    text(s.rank.to_string())
                        .font(lh(display_tracked(m.px(72.0), 800.0, 0.0), 1.0))
                        .color(tokens::ink()),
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
                .color(tone)
                .nowrap();
            c = c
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

/// The leaderboard: the sort tabs and the table, sorted by the chosen column.
fn board(m: StageMetrics, st: &EventsState, rounds: &[EventRound]) -> El {
    let table = standings(rounds, st.sort);
    let mut tabs = row().gap(m.px(8.0));
    for (s, label) in SORTS {
        let on = s == st.sort;
        tabs = tabs.child(
            el().px(m.px(18.0))
                .py(m.px(8.0))
                .radius(R_PILL)
                .fill(if on {
                    tokens::ivory()
                } else {
                    tokens::raised()
                })
                .cursor(Cursor::Pointer)
                .on_press(move |a: &mut EncoreApp| a.events_ui.sort = s)
                .child(
                    text(label)
                        .font(body(m.px(16.0), 700.0))
                        .color(if on { tokens::ink() } else { tokens::text_2() })
                        .nowrap(),
                ),
        );
    }
    // The number columns are as wide as their widest cell, the name takes the rest (an HTML table's layout)
    let digits = |n: u32| {
        let s = format_thousands(n);
        s.chars()
            .map(|c| if c == ',' { 6.6 } else { 14.2 })
            .sum::<f32>()
    };
    type Cells = fn(&Standing) -> u32;
    let columns: [(&str, f32, Cells, Option<EventSort>); 4] = [
        ("Total", 50.0, |s| s.total, Some(EventSort::Total)),
        ("Songs", 52.0, |s| s.rounds, None),
        ("Average", 69.5, |s| s.average, Some(EventSort::Average)),
        ("Best", 39.0, |s| s.best, Some(EventSort::Best)),
    ];
    let widths: Vec<f32> = columns
        .iter()
        .map(|(_, head, v, _)| table.iter().map(|s| digits(v(s))).fold(*head, f32::max) + 36.0)
        .collect();
    let head_font = ls(body(m.px(13.0), 800.0), 0.08);
    let mut head = row()
        .w_full()
        .pb(m.px(4.0))
        .child(el().w(m.px(50.0)))
        .child(
            el().grow(1.0).min_w(0.0).px(m.px(18.0)).child(
                text("SINGER")
                    .font(head_font)
                    .color(tokens::text_4())
                    .nowrap(),
            ),
        );
    for ((label, _, _, sort), w) in columns.iter().zip(&widths) {
        let on = *sort == Some(st.sort);
        head = head.child(
            row().w(m.px(*w)).px(m.px(18.0)).justify_end().child(
                text(label.to_uppercase())
                    .font(head_font)
                    .color(if on {
                        tokens::ivory()
                    } else {
                        tokens::text_4()
                    })
                    .nowrap(),
            ),
        );
    }
    let mut rows = col().w_full().gap(m.px(6.0)).pt(m.px(6.0)).child(head);
    for (i, s) in table.iter().enumerate() {
        let mut r = row()
            .w_full()
            .py(m.px(14.0))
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
                el().grow(1.0).min_w(0.0).px(m.px(18.0)).child(
                    text(&s.name)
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
    col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(m.px(16.0))
        .child(tabs)
        .child(rows)
}

fn numbers_el(
    m: StageMetrics,
    st: &EventsState,
    d: &EventDetail,
    counted: &[&EventRound],
    live: bool,
) -> El {
    let songs = counted.len();
    let distinct = counted
        .iter()
        .map(|r| &r.song_id)
        .collect::<HashSet<_>>()
        .len();
    let all: Vec<(&str, &EventScore)> = counted.iter().flat_map(|r| named(r)).collect();
    let singers = all.iter().map(|x| x.0).collect::<HashSet<_>>().len();
    let sung_s = counted.iter().map(|r| r.duration_ms as i64).sum::<i64>() / 1000;
    let length = (d.event.ended_at.unwrap_or(st.now_sec) - d.event.started_at).max(0);
    let cells: [(&str, String, Option<String>); 6] = [
        (
            "Songs",
            songs.to_string(),
            (distinct != songs).then(|| format!("{distinct} different")),
        ),
        ("Singers", singers.to_string(), None),
        ("Sung for", span_label(sung_s), None),
        (
            "Notes hit",
            format_thousands(all.iter().map(|x| x.1.notes_hit).sum()),
            None,
        ),
        (
            "Golden notes",
            format_thousands(all.iter().map(|x| x.1.golden_hit).sum()),
            None,
        ),
        (
            if live { "Running for" } else { "Lasted" },
            span_label(length),
            None,
        ),
    ];
    let mut r = row().w_full().gap(m.px(12.0));
    for (label, value, sub) in cells {
        let mut c = col()
            .flex_basis(0.0)
            .grow(1.0)
            .min_w(0.0)
            .gap(m.px(4.0))
            .px(m.px(20.0))
            .py(m.px(18.0))
            .radius(m.px(R_XL))
            .fill(tokens::raised())
            .child(over(m, label))
            .child(
                text(value)
                    .font(display_tracked(m.px(32.0), 800.0, -0.02))
                    .color(tokens::ivory())
                    .nowrap(),
            );
        if let Some(s) = sub {
            c = c.child(
                text(s)
                    .font(body(m.px(14.0), 400.0))
                    .color(tokens::text_3())
                    .nowrap(),
            );
        }
        r = r.child(rise(m, st, c, 0.2, 0.45));
    }
    r
}

fn lights_el(m: StageMetrics, st: &EventsState, rounds: &[EventRound]) -> El {
    let cell_w = (1716.0 - 3.0 * 14.0) / 4.0;
    // Four to a line; the best line takes two places
    let mut lines: Vec<(usize, Vec<El>)> = Vec::new();
    for (i, h) in highlights(rounds).into_iter().enumerate() {
        let gold = h.id == "best-round";
        let fg = if gold { tokens::ink() } else { tokens::ivory() };
        let tone = match h.id {
            "best-round" => tokens::ink(),
            "golden" => hex(GOLD),
            "duet" | "closest" => hex("#7fb7ff"),
            "streak" => hex(GREEN),
            _ => tokens::ivory(),
        };
        let size = m.px(18.0);
        let ic = match h.id {
            "best-round" | "golden" => star(size, tone),
            "most-songs" => icon("mic", size, tone),
            "streak" => icon("gauge", size, tone),
            "best-line" => icon("speaker", size, tone),
            "duet" => icon("swap", size, tone),
            "closest" => icon("split", size, tone),
            _ => icon("heart", size, tone),
        };
        let span = if h.id == "best-line" { 2 } else { 1 };
        let mut c = col()
            .w(m.px(cell_w * span as f32 + 14.0 * (span as f32 - 1.0)))
            .gap(m.px(6.0))
            .px(m.px(24.0))
            .py(m.px(22.0))
            .radius(m.px(R_XL))
            .fill(if gold { hex(GOLD) } else { tokens::raised() })
            .child(
                row()
                    .gap(m.px(8.0))
                    .center_y()
                    .opacity(0.9)
                    .child(ic)
                    .child(
                        text(h.label.to_uppercase())
                            .font(ls(body(m.px(13.0), 800.0), 0.08))
                            .color(tone)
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
                    .color(tone)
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
                    .font(body(m.px(15.0), 400.0))
                    .color(fg)
                    .opacity(0.7)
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
        .child(over(m, "Highlights"))
        .child(grid)
}

fn songs_el(m: StageMetrics, assets: &AssetBank, counted: &[&EventRound]) -> El {
    let mut list = col().w_full().gap(m.px(8.0));
    for r in counted {
        let mut cover = el()
            .size(m.px(56.0), m.px(56.0))
            .radius(m.px(R_M))
            .fill(tokens::raised_2());
        if let Some(px) = r.cover_path.as_deref().and_then(|p| assets.load_cover(p)) {
            cover = cover
                .clip_rounded(m.px(R_M))
                .pixels_fit(&px, rune::SurfaceFit::Fill);
        }
        let mut singers = named(r);
        singers.sort_by(|a, b| b.1.score.cmp(&a.1.score));
        let mut pills = row().gap(m.px(10.0)).justify_end();
        for (i, (n, s)) in singers.iter().enumerate() {
            let top = i == 0 && singers.len() > 1;
            let fg = if top { tokens::ink() } else { tokens::ivory() };
            pills = pills.child(
                row()
                    .gap(m.px(5.0))
                    .px(m.px(14.0))
                    .py(m.px(6.0))
                    .radius(R_PILL)
                    .fill(if top {
                        tokens::ivory()
                    } else {
                        tokens::raised_2()
                    })
                    .child(text(*n).font(body(m.px(17.0), 600.0)).color(fg).nowrap())
                    .child(
                        text(format_thousands(s.score))
                            .font(tnum(body(m.px(17.0), 700.0)))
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
                    el().w(m.px(90.0)).child(
                        text(clock_of(r.played_at))
                            .font(tnum(body(m.px(17.0), 700.0)))
                            .color(tokens::text_3())
                            .nowrap(),
                    ),
                )
                .child(cover)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(&r.title)
                                .font(body(m.px(21.0), 700.0))
                                .color(tokens::ivory())
                                .nowrap()
                                .truncate(),
                        )
                        .child(
                            text(&r.artist)
                                .font(body(m.px(16.0), 400.0))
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
        .child(over(m, "Every song"))
        .child(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(name: &str, score: u32, part: u32) -> EventScore {
        EventScore {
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

    fn round(scores: Vec<EventScore>) -> EventRound {
        EventRound {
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
        let t = standings(&rounds, EventSort::Total);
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
        let t = standings(&rounds, EventSort::Average);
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
