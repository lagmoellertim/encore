//! Settings › About's cards: What's new, Credits, Licences, the Install card with what an update brings, and the
//! "Encore is updated" toast that opens What's new.

use crate::app::EncoreApp;
use crate::backend::about::{self, AboutInfo, ChangeKind, Credits, Licences, Release};
use crate::backend::commands;
use crate::design::assets::AssetBank;
use crate::design::dialog::overlay;
use crate::design::kit::{focus_ring, hint_el, icon, ringed_button, ButtonKind};
use crate::design::kit::{FocusRing, MouseEnter};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, display_tracked, lh, overline, tnum, R_CARD, R_L, R_M, R_PILL,
};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::update_row::{self, UpdateAction};
use rune::{col, el, row, text, Cursor, El, ScrollSource, Span};

/// How far Up/Down scroll, in px at 1080p.
const SCROLL_STEP: f32 = 140.0;
const NOTES_W: f32 = 1160.0 - 112.0;
const TEXT_W: f32 = 1480.0 - 112.0 - 404.0 - 40.0;
const LIST: &str = "abt_licences";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Btn {
    Older,
    Newer,
    Done,
    Later,
    Install,
}

enum Card {
    /// `info.releases` starts with the ones an update would bring.
    WhatsNew {
        info: AboutInfo,
        at: usize,
        btn: Btn,
        from_update: bool,
    },
    Install {
        version: String,
        brings: Vec<Release>,
        note: String,
        btn: Btn,
    },
    Credits(Credits),
    Licences {
        all: Licences,
        sel: usize,
        ring: usize,
        reading: bool,
    },
}

/// `useCardScroller`: where the card's text stands, in px at 1080p.
#[derive(Debug, Clone, Copy, Default)]
struct Scroller {
    y: f32,
    max: f32,
    view: f32,
    /// Where a step or page is heading while it glides there.
    target: Option<f32>,
    /// The next frame starts the glide.
    go: bool,
}

impl Scroller {
    fn by(&mut self, d: f32) {
        self.target = Some((self.target.unwrap_or(self.y) + d).clamp(0.0, self.max));
        self.go = true;
    }
    fn page(&mut self, dir: f32) {
        self.by(dir * (self.view - 80.0).max(SCROLL_STEP));
    }
}

/// The open card.
pub struct AboutCard {
    card: Card,
    scroll: Scroller,
}

impl AboutCard {
    /// Everything a move can change here.
    pub fn mark(&self) -> String {
        let on = match &self.card {
            Card::WhatsNew { btn, .. } | Card::Install { btn, .. } => format!("{btn:?}"),
            Card::Licences { ring, reading, .. } => format!("{ring} {reading}"),
            Card::Credits(_) => String::new(),
        };
        let y = self.scroll.target.unwrap_or(self.scroll.y);
        format!("{} {on} {y}", self.key())
    }

    /// What's new: LB and RB step through the versions.
    pub fn has_versions(&self) -> bool {
        matches!(self.card, Card::WhatsNew { .. })
    }

    /// The text's scroller: a new one, from the top, for every version and licence.
    fn key(&self) -> String {
        match &self.card {
            Card::WhatsNew { at, .. } => format!("abt_notes_{at}"),
            Card::Install { .. } => "abt_install".into(),
            Card::Credits(_) => "abt_credits".into(),
            Card::Licences { sel, .. } => format!("abt_text_{sel}"),
        }
    }
}

/// "Encore is updated", once per launch.
#[derive(Default)]
pub struct UpdatedToast {
    greeted: bool,
    pub id: Option<String>,
}

fn info(app: &EncoreApp) -> AboutInfo {
    about::about_info(env!("CARGO_PKG_VERSION"), app.backend.updated_from())
}

pub fn open_whats_new(app: &mut EncoreApp, from_update: bool) {
    let mut info = info(app);
    let mut releases = upcoming(app);
    releases.append(&mut info.releases);
    info.releases = releases;
    let at = info
        .releases
        .iter()
        .position(|r| r.version == info.version)
        .unwrap_or(0);
    app.about_card = Some(AboutCard {
        card: Card::WhatsNew {
            info,
            at,
            btn: Btn::Done,
            from_update,
        },
        scroll: Scroller::default(),
    });
}

/// What the update found brings, newest first.
fn upcoming(app: &EncoreApp) -> Vec<Release> {
    app.update_status
        .as_ref()
        .map(|s| s.notes.clone())
        .unwrap_or_default()
}

/// What the update brings, with Not now and Install.
pub fn open_install(app: &mut EncoreApp) {
    let Some(status) = &app.update_status else {
        return;
    };
    let Some(version) = status.state.version().map(str::to_string) else {
        return;
    };
    let note = match status.install.manager() {
        Some(m) => format!("{} installs it. Restart Encore when it is done.", m.name()),
        None => "Encore restarts when it is done.".into(),
    };
    let card = Card::Install {
        version,
        brings: upcoming(app),
        note,
        btn: Btn::Install,
    };
    app.about_card = Some(AboutCard {
        card,
        scroll: Scroller::default(),
    });
}

pub fn open_credits(app: &mut EncoreApp) {
    app.about_card = Some(AboutCard {
        card: Card::Credits(commands::about::about_credits()),
        scroll: Scroller::default(),
    });
}

pub fn open_licences(app: &mut EncoreApp) {
    app.about_card = Some(AboutCard {
        card: Card::Licences {
            all: commands::about::about_licences(),
            sel: 0,
            ring: 0,
            reading: false,
        },
        scroll: Scroller::default(),
    });
}

pub fn close(app: &mut EncoreApp) {
    app.about_card = None;
}

/// Called every frame: the toast after an update, and the card's glides. True when something moves.
pub fn poll(app: &mut EncoreApp, tx: &mut rune::Tx) -> bool {
    if !app.updated_toast.greeted {
        app.updated_toast.greeted = true;
        if app.backend.updated_from().is_some() {
            app.updated_toast.id = Some(app.push_toast_for(
                format!(
                    "Encore is updated to {}. See what's new",
                    env!("CARGO_PKG_VERSION")
                ),
                crate::shell::ToastKind::Info,
                8000,
            ));
        }
    }
    let still = crate::screens::main_menu::frozen_for_tests() || app.backend.settings.reduce_motion;
    let Some(c) = &mut app.about_card else {
        return false;
    };
    if !std::mem::take(&mut c.scroll.go) {
        return false;
    }
    let y = c.scroll.target.unwrap_or(c.scroll.y) * tokens::stage_scale();
    let key = c.key();
    if still {
        tx.scroll_to_instant(key, 0.0, y);
    } else {
        tx.scroll_to(key, 0.0, y);
    }
    true
}

/// Shows the version `by` places older.
fn step_version(app: &mut EncoreApp, by: i32) {
    if let Some(c) = &mut app.about_card {
        if let Card::WhatsNew { info, at, .. } = &mut c.card {
            let to = (*at as i32 + by).clamp(0, info.releases.len().max(1) as i32 - 1) as usize;
            if to != *at {
                *at = to;
                c.scroll = Scroller::default();
            }
        }
    }
}

fn usable(info: &AboutInfo, at: usize) -> Vec<Btn> {
    let mut v = Vec::new();
    if at + 1 < info.releases.len() {
        v.push(Btn::Older);
    }
    if at > 0 {
        v.push(Btn::Newer);
    }
    v.push(Btn::Done);
    v
}

/// The focused button: Done when the last one can't be pressed any more.
fn focused(info: &AboutInfo, at: usize, btn: Btn) -> Btn {
    if usable(info, at).contains(&btn) {
        btn
    } else {
        Btn::Done
    }
}

fn press(app: &mut EncoreApp, b: Btn) {
    match b {
        Btn::Older => step_version(app, 1),
        Btn::Newer => step_version(app, -1),
        Btn::Done | Btn::Later => close(app),
        Btn::Install => {
            close(app);
            update_row::run(app, UpdateAction::Install);
        }
    }
}

fn pick(app: &mut EncoreApp, i: usize) {
    if let Some(c) = &mut app.about_card {
        if let Card::Licences {
            sel, ring, reading, ..
        } = &mut c.card
        {
            *ring = i;
            *reading = false;
            if *sel != i {
                *sel = i;
                c.scroll = Scroller::default();
            }
            app.settings_ui.reveal = Some((LIST.into(), format!("abt_lic_{i}")));
        }
    }
}

/// True when a card is open: it takes every action.
pub fn handle(app: &mut EncoreApp, action: &SemanticAction) -> bool {
    let Some(c) = &mut app.about_card else {
        return false;
    };
    match action {
        SemanticAction::Back => {
            close(app);
            return true;
        }
        SemanticAction::JumpPrev => {
            c.scroll.page(-1.0);
            return true;
        }
        SemanticAction::JumpNext => {
            c.scroll.page(1.0);
            return true;
        }
        _ => {}
    }
    let overflows = c.scroll.max > 0.0;
    match &mut c.card {
        Card::WhatsNew { info, at, btn, .. } => match action {
            SemanticAction::Move(Direction::Up) => c.scroll.by(-SCROLL_STEP),
            SemanticAction::Move(Direction::Down) => c.scroll.by(SCROLL_STEP),
            SemanticAction::Move(d) => {
                let u = usable(info, *at);
                let i = u
                    .iter()
                    .position(|b| *b == focused(info, *at, *btn))
                    .unwrap_or(0);
                let to = if *d == Direction::Left {
                    i.checked_sub(1)
                } else {
                    Some(i + 1)
                };
                if let Some(b) = to.and_then(|i| u.get(i)) {
                    *btn = *b;
                }
            }
            SemanticAction::Prev => step_version(app, 1),
            SemanticAction::Next => step_version(app, -1),
            SemanticAction::Confirm => {
                let b = focused(info, *at, *btn);
                press(app, b);
            }
            _ => {}
        },
        Card::Install { btn, .. } => match action {
            SemanticAction::Move(Direction::Up) => c.scroll.by(-SCROLL_STEP),
            SemanticAction::Move(Direction::Down) => c.scroll.by(SCROLL_STEP),
            SemanticAction::Move(Direction::Left) => *btn = Btn::Later,
            SemanticAction::Move(Direction::Right) => *btn = Btn::Install,
            SemanticAction::Confirm => {
                let b = *btn;
                press(app, b);
            }
            _ => {}
        },
        Card::Credits(_) => match action {
            SemanticAction::Move(Direction::Up) => c.scroll.by(-SCROLL_STEP),
            SemanticAction::Move(Direction::Down) => c.scroll.by(SCROLL_STEP),
            SemanticAction::Confirm => close(app),
            _ => {}
        },
        Card::Licences {
            all,
            sel,
            ring,
            reading,
        } => match action {
            SemanticAction::Move(d) if *reading => match d {
                Direction::Up => c.scroll.by(-SCROLL_STEP),
                Direction::Down => c.scroll.by(SCROLL_STEP),
                Direction::Left => *reading = false,
                Direction::Right => {}
            },
            SemanticAction::Move(Direction::Up) => {
                let to = ring.saturating_sub(1);
                pick(app, to);
            }
            SemanticAction::Move(Direction::Down) => {
                let to = (*ring + 1).min(all.groups.len().saturating_sub(1));
                pick(app, to);
            }
            SemanticAction::Move(Direction::Right) if overflows => *reading = true,
            SemanticAction::Confirm if !*reading => {
                if ring != sel {
                    let to = *ring;
                    pick(app, to);
                } else if overflows {
                    *reading = true;
                }
            }
            _ => {}
        },
    }
    true
}

/* ---------------- Drawing ---------------- */

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// "2026-12-13" -> "13 December 2026".
fn long_date(date: Option<&str>) -> String {
    let Some(date) = date else {
        return String::new();
    };
    let mut p = date.split('-').map(|n| n.parse::<usize>().ok());
    match (p.next().flatten(), p.next().flatten(), p.next().flatten()) {
        (Some(y), Some(mo), Some(d)) if (1..=12).contains(&mo) => {
            format!("{d} {} {y}", MONTHS[mo - 1])
        }
        _ => date.to_string(),
    }
}

/// Text that wraps at `w` px.
fn para(m: StageMetrics, s: &str, w: f32, font: rune::TextStyle, color: rune::Color) -> El {
    text(s).font(font).color(color).w(m.px(w)).wrap()
}

fn title(m: StageMetrics, s: String) -> El {
    text(s)
        .font(lh(display_tracked(m.px(48.0), 800.0, -0.03), 1.05))
        .color(tokens::ivory())
        .nowrap()
}

/// `.abt-card`, `w` wide.
fn card(m: StageMetrics, w: f32, full: bool) -> El {
    let c = col()
        .w(m.px(w))
        .pt(m.px(44.0))
        .px(m.px(56.0))
        .pb(m.px(40.0))
        .gap(m.px(32.0))
        .radius(m.px(R_CARD))
        .fill(tokens::raised());
    if full {
        c.h(m.px(880.0))
    } else {
        c.max_h(m.px(880.0))
    }
}

/// `.abt-scroll`: the text, with fades at the edges and a pill while there is more. `body` gets the text's width.
fn scroller(
    m: StageMetrics,
    c: &AboutCard,
    w: f32,
    full: bool,
    content: impl FnOnce(f32) -> El,
) -> El {
    let s = c.scroll;
    let pill = s.max > 0.0;
    let bg = tokens::raised();
    let clear = tokens::with_alpha(bg, 0.0);
    let scale = m.scale;
    let view = col()
        .key(c.key())
        .w_full()
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .on_scroll_offset_state(move |app: &mut EncoreApp, p, _tx| {
            if let Some(c) = &mut app.about_card {
                let s = &mut c.scroll;
                (s.y, s.max, s.view) =
                    (p.offset[1] / scale, p.max[1] / scale, p.viewport[1] / scale);
                // Line heights rounded to device pixels: a sliver is no overflow
                if s.max < 2.0 {
                    s.max = 0.0;
                }
                if p.source == ScrollSource::Direct
                    || s.target.is_some_and(|t| (t - s.y).abs() < 1.0)
                {
                    s.target = None;
                }
            }
        })
        .child(content(if pill { w - 40.0 } else { w }));
    let mut b = row().w(m.px(w)).min_h(0.0).shrink().child(view);
    if full {
        b = b.grow(1.0);
    }
    let edge = |e: El| e.h(m.px(56.0)).inert();
    if s.y > 0.0 {
        b = b.child(
            edge(el())
                .gradient(bg, clear)
                .pin(Some(0.0), Some(0.0), Some(0.0), None),
        );
    }
    if s.y < s.max - 0.5 {
        b = b.child(
            edge(el())
                .gradient(clear, bg)
                .pin(Some(0.0), None, Some(0.0), Some(0.0)),
        );
    }
    if pill {
        let track = s.view - 16.0;
        let thumb = (track * s.view / (s.view + s.max)).max(48.0);
        let top = (s.y / s.max).clamp(0.0, 1.0) * (track - thumb);
        b = b.child(
            el().w(m.px(6.0))
                .radius(R_PILL)
                .fill(tokens::rule())
                .inert()
                .pin(None, Some(m.px(8.0)), Some(0.0), Some(m.px(8.0)))
                .child(
                    el().size(m.px(6.0), m.px(thumb))
                        .radius(R_PILL)
                        .fill(tokens::text_4())
                        .absolute(0.0, m.px(top)),
                ),
        );
    }
    b
}

/// `ReleaseNotes`: the breaking changes as a note on top, then New, Improved and Fixed.
fn notes(m: StageMetrics, r: &Release, w: f32) -> El {
    let empty = |s: &str| {
        text(s)
            .font(body(m.px(24.0), 400.0))
            .color(tokens::text_2())
    };
    let font = || lh(body(m.px(26.0), 400.0), 1.35);
    let of = |k: ChangeKind| {
        r.groups
            .iter()
            .find(|g| g.kind == k)
            .filter(|g| !g.items.is_empty())
    };
    let mut out = col().w(m.px(w)).gap(m.px(36.0)).pb(m.px(8.0));
    let mut any = false;
    if let Some(g) = of(ChangeKind::Breaking) {
        any = true;
        let mut lines = col().gap(m.px(8.0));
        for b in &g.items {
            lines = lines.child(para(m, b, w - 48.0 - 24.0 - 16.0, font(), tokens::ivory()));
        }
        out = out.child(
            row()
                .items_start()
                .gap(m.px(16.0))
                .py(m.px(20.0))
                .px(m.px(24.0))
                .radius(m.px(R_L))
                .fill(tokens::raised_2())
                .child(
                    el().mt(m.px(2.0))
                        .child(icon("warning", m.px(24.0), tokens::ivory())),
                )
                .child(lines),
        );
    }
    for (kind, label, glyph) in [
        (ChangeKind::New, "New", "star"),
        (ChangeKind::Improved, "Improved", "sliders"),
        (ChangeKind::Fixed, "Fixed", "check"),
    ] {
        let Some(g) = of(kind) else { continue };
        any = true;
        let head = if kind == ChangeKind::New {
            tokens::ivory()
        } else {
            tokens::text_2()
        };
        let fg = if kind == ChangeKind::Fixed {
            tokens::text_2()
        } else {
            tokens::text_1()
        };
        let mut items = col().gap(m.px(12.0));
        for it in &g.items {
            items = items.child(
                el().pl(m.px(36.0))
                    .child(
                        el().size(m.px(8.0), m.px(8.0))
                            .radius(R_PILL)
                            .fill(tokens::text_4())
                            .absolute(m.px(12.0), m.px(26.0 * 0.62)),
                    )
                    .child(para(m, it, w - 36.0, font(), fg)),
            );
        }
        out = out.child(
            col()
                .gap(m.px(14.0))
                .child(
                    row()
                        .center_y()
                        .gap(m.px(12.0))
                        .child(icon(glyph, m.px(24.0), head))
                        .child(
                            text(label)
                                .font(display_tracked(m.px(24.0), 800.0, -0.01))
                                .color(head)
                                .nowrap(),
                        ),
                )
                .child(items),
        );
    }
    if any {
        out
    } else {
        empty("Smaller changes and fixes.")
    }
}

fn pager_button(m: StageMetrics, input: &InputState, b: Btn, on: bool, focus: bool) -> El {
    let fg = if focus {
        tokens::ivory()
    } else {
        tokens::text_2()
    };
    let label = text(if b == Btn::Older { "Older" } else { "Newer" })
        .font(body(m.px(21.0), 700.0))
        .color(fg)
        .nowrap();
    let mut r = row()
        .min_w(m.px(150.0))
        .h(m.px(48.0))
        .px(m.px(14.0))
        .radius(R_PILL)
        .fill(tokens::raised_2())
        .center()
        .gap(m.px(6.0));
    r = if b == Btn::Older {
        r.child(icon("back", m.px(22.0), fg)).child(label)
    } else {
        r.child(label).child(icon("forward", m.px(22.0), fg))
    };
    if !on {
        return r.opacity(0.35);
    }
    let id = if b == Btn::Older {
        "abt_older"
    } else {
        "abt_newer"
    };
    let r = crate::design::motion::gives(hover_button(r.key(id), b), id, focus);
    focus_ring(m, input, r, focus)
        .cursor(Cursor::Pointer)
        .on_press(move |app: &mut EncoreApp| press(app, b))
}

/// The pointer over a button takes the focus along.
fn hover_button(e: El, b: Btn) -> El {
    e.on_mouse_enter(move |app: &mut EncoreApp| {
        if let Some(AboutCard {
            card: Card::WhatsNew { btn, .. } | Card::Install { btn, .. },
            ..
        }) = &mut app.about_card
        {
            *btn = b;
        }
    })
}

fn foot(m: StageMetrics, input: &InputState, focus: bool) -> El {
    row()
        .w_full()
        .justify_end()
        .child(ringed_button(m, input, "Done", ButtonKind::Primary, None, focus).on_press(close))
}

fn whats_new(
    m: StageMetrics,
    input: &InputState,
    c: &AboutCard,
    info: &AboutInfo,
    at: usize,
    btn: Btn,
    from_update: bool,
) -> El {
    let release = info.releases.get(at);
    let f = focused(info, at, btn);
    let since = info
        .updated_from
        .as_deref()
        .filter(|u| from_update && release.is_some_and(|r| about::is_newer(&r.version, u)));
    let not_installed = |r: &Release| about::is_newer(&r.version, &info.version);
    let waiting = release.is_some_and(not_installed);
    let over = match since {
        Some(u) if !waiting => format!("Updated from {u}"),
        _ if waiting => "Not installed yet".to_string(),
        _ => "What's new".to_string(),
    };
    let u = usable(info, at);
    let mut dots = row().center_y().gap(m.px(8.0));
    for i in (0..info.releases.len()).rev() {
        let dot = el().size(m.px(10.0), m.px(10.0)).radius(R_PILL);
        dots = dots.child(if i == at {
            dot.fill(tokens::ivory())
        } else if not_installed(&info.releases[i]) {
            dot.border(m.px(2.0), tokens::line())
        } else {
            dot.fill(tokens::line())
        });
    }
    let head = row()
        .w_full()
        .items_end()
        .justify_between()
        .gap(m.px(32.0))
        .child(
            col()
                .child(
                    text(over.to_uppercase())
                        .mb(m.px(10.0))
                        .font(overline(m.px(16.0)))
                        .color(tokens::text_3())
                        .nowrap(),
                )
                .child(title(
                    m,
                    format!("Encore {}", release.map_or(&info.version, |r| &r.version)),
                ))
                .child(
                    text(if waiting {
                        format!("You have {}", info.version)
                    } else {
                        long_date(release.and_then(|r| r.date.as_deref()))
                    })
                    .mt(m.px(8.0))
                    .min_h(m.px(0.0))
                    .font(body(m.px(22.0), 400.0))
                    .color(tokens::text_3())
                    .nowrap(),
                ),
        )
        .child(
            row()
                .center_y()
                .gap(m.px(14.0))
                .child(pager_button(
                    m,
                    input,
                    Btn::Older,
                    u.contains(&Btn::Older),
                    f == Btn::Older,
                ))
                .child(dots)
                .child(pager_button(
                    m,
                    input,
                    Btn::Newer,
                    u.contains(&Btn::Newer),
                    f == Btn::Newer,
                )),
        );
    card(m, 1160.0, true)
        .child(head)
        .child(scroller(m, c, NOTES_W, true, |w| match release {
            Some(r) => notes(m, r, w),
            None => text("No notes for this version.")
                .font(body(m.px(24.0), 400.0))
                .color(tokens::text_2()),
        }))
        .child(hover_button(foot(m, input, f == Btn::Done), Btn::Done))
}

/// The version an update installs, and all it brings.
fn install(
    m: StageMetrics,
    input: &InputState,
    c: &AboutCard,
    version: &str,
    brings: &[Release],
    note: &str,
    btn: Btn,
) -> El {
    let mut others: Vec<&str> = brings
        .iter()
        .map(|r| r.version.as_str())
        .filter(|v| *v != version)
        .collect();
    others.reverse();
    let current = env!("CARGO_PKG_VERSION");
    let sub = if others.is_empty() {
        format!("You have {current}")
    } else {
        format!(
            "You have {current}. This also brings {}.",
            others.join(" and ")
        )
    };
    let head = col()
        .child(
            text("READY TO INSTALL")
                .mb(m.px(10.0))
                .font(overline(m.px(16.0)))
                .color(tokens::text_3())
                .nowrap(),
        )
        .child(title(m, format!("Encore {version}")))
        .child(
            text(sub)
                .mt(m.px(8.0))
                .font(body(m.px(22.0), 400.0))
                .color(tokens::text_3())
                .nowrap(),
        );
    let choice = |label: &str, kind, b| {
        hover_button(ringed_button(m, input, label, kind, None, btn == b), b)
            .on_press(move |app: &mut EncoreApp| press(app, b))
    };
    card(m, 1160.0, false)
        .child(head)
        .child(scroller(m, c, NOTES_W, false, |w| match brings {
            [] => text("This version came without notes.")
                .font(body(m.px(24.0), 400.0))
                .color(tokens::text_2()),
            [one] => notes(m, one, w),
            all => all
                .iter()
                .fold(col().w(m.px(w)).gap(m.px(48.0)), |list, r| {
                    let mut line = row()
                        .w(m.px(w))
                        .pb(m.px(14.0))
                        .items_baseline()
                        .gap(m.px(14.0))
                        .child(
                            text(format!("Encore {}", r.version))
                                .font(display_tracked(m.px(30.0), 800.0, -0.02))
                                .color(tokens::ivory())
                                .nowrap(),
                        );
                    if r.version == version {
                        line = line.child(
                            text("The new version")
                                .font(body(m.px(21.0), 500.0))
                                .color(tokens::text_3())
                                .nowrap(),
                        );
                    }
                    let rule = el()
                        .w(m.px(w))
                        .h(m.px(1.0))
                        .fill(tokens::rule())
                        .mb(m.px(22.0));
                    list.child(col().child(line).child(rule).child(notes(m, r, w)))
                }),
        }))
        .child(
            row()
                .w_full()
                .center_y()
                .gap(m.px(14.0))
                .child(
                    text(note)
                        .font(body(m.px(21.0), 400.0))
                        .color(tokens::text_3())
                        .nowrap(),
                )
                .child(el().grow(1.0))
                .child(choice("Not now", ButtonKind::Secondary, Btn::Later))
                .child(choice(
                    &format!("Install {version}"),
                    ButtonKind::Primary,
                    Btn::Install,
                )),
        )
}

fn credits(m: StageMetrics, input: &InputState, c: &AboutCard, cr: &Credits) -> El {
    let person = |name: &str, detail: Option<String>| {
        let font = |w| lh(body(m.px(26.0), w), 1.35);
        let mut r = row()
            .mb(m.px(8.0))
            .gap(m.px(14.0))
            .items_baseline()
            .child(text(name).font(font(600.0)).color(tokens::ivory()).nowrap());
        if let Some(d) = detail {
            r = r.child(text(d).font(font(400.0)).color(tokens::text_3()).nowrap());
        }
        r
    };
    let group = |t: &str, people: El| {
        col()
            .gap(m.px(12.0))
            .child(
                text(t)
                    .font(display_tracked(m.px(24.0), 800.0, -0.01))
                    .color(tokens::text_2())
                    .nowrap(),
            )
            .child(people)
    };
    card(m, 1160.0, false)
        .child(title(m, "Credits".into()))
        .child(scroller(m, c, NOTES_W, false, |w| {
            let list = |v: Vec<El>| v.into_iter().fold(col(), |l, e| l.child(e));
            let mut out = col().w(m.px(w)).gap(m.px(36.0)).child(group(
                "Made by",
                list(cr.made_by.iter().map(|n| person(n, None)).collect()),
            ));
            if !cr.contributors.is_empty() {
                let all = cr.contributors.iter().fold(
                    row().w(m.px(w)).flex_wrap().gaps(m.px(4.0), m.px(36.0)),
                    |l, n| l.child(person(n, None)),
                );
                out = out.child(group("Contributors", all));
            }
            out.child(group(
                "Typefaces",
                list(
                    cr.typefaces
                        .iter()
                        .map(|t| person(&t.name, Some(format!("by {}", t.by))))
                        .collect(),
                ),
            ))
            .child(group(
                "Thanks to",
                list(
                    cr.thanks
                        .iter()
                        .map(|t| person(&t.name, Some(t.detail.clone())))
                        .collect(),
                ),
            ))
        }))
        .child(foot(m, input, true))
}

fn licences(
    m: StageMetrics,
    input: &InputState,
    c: &AboutCard,
    all: &Licences,
    sel: usize,
    ring: usize,
    reading: bool,
) -> El {
    let total = all
        .groups
        .iter()
        .flat_map(|g| g.components.iter().map(|c| c.name.as_str()))
        .collect::<std::collections::HashSet<_>>()
        .len();
    let owner = all
        .own_copyright
        .strip_prefix("Copyright (c) ")
        .map_or(all.own_copyright.clone(), |r| format!("© {r}"));
    let lead = format!("Encore {owner}, free software under the {} licence. It uses {total} components under these licences.", all.own_licence);
    let mut list = col()
        .key(LIST)
        .w(m.px(420.0))
        .mx(m.px(-8.0))
        .my(m.px(-8.0))
        .padding(m.px(8.0))
        .gap(m.px(6.0))
        .scroll(rune::ScrollSpec::default())
        .scroll_margin(m.px(8.0));
    for (i, g) in all.groups.iter().enumerate() {
        let fg = if i == sel {
            tokens::ivory()
        } else {
            tokens::text_2()
        };
        let mut r = row()
            .key(format!("abt_lic_{i}"))
            .w(m.px(404.0))
            .h(m.px(52.0))
            .px(m.px(18.0))
            .radius(m.px(R_M))
            .center_y()
            .justify_between()
            .gap(m.px(16.0))
            .cursor(Cursor::Pointer)
            .on_mouse_enter(move |app: &mut EncoreApp| {
                if let Some(AboutCard {
                    card: Card::Licences { ring, .. },
                    ..
                }) = &mut app.about_card
                {
                    *ring = i;
                }
            })
            .on_press(move |app: &mut EncoreApp| pick(app, i))
            .child(
                text(&g.name)
                    .font(body(m.px(22.0), 600.0))
                    .color(fg)
                    .nowrap()
                    .truncate(),
            )
            .child(
                text(g.components.len().to_string())
                    .font(tnum(body(m.px(22.0), 400.0)))
                    .color(tokens::text_3())
                    .nowrap(),
            );
        if i == sel {
            r = r.fill(tokens::raised_2());
        }
        if !reading && i == ring && input.show_focus_ring() {
            r = r
                .focus_outline(m.px(3.0), m.px(2.0), tokens::ivory())
                .in_place();
        }
        list = list.child(r);
    }
    let mut detail = col().w(m.px(TEXT_W)).h_full().min_h(0.0).radius(m.px(R_L));
    if reading && input.show_focus_ring() {
        detail = detail
            .focus_outline(m.px(3.0), m.px(8.0), tokens::ivory())
            .in_place();
    }
    if let Some(g) = all.groups.get(sel) {
        let n = g.components.len();
        detail = detail
            .child(
                row()
                    .mt(m.px(4.0))
                    .mb(m.px(6.0))
                    .items_baseline()
                    .gap(m.px(16.0))
                    .child(
                        text(&g.name)
                            .font(display_tracked(m.px(30.0), 800.0, -0.02))
                            .color(tokens::ivory())
                            .nowrap(),
                    )
                    .child(
                        text(if n == 1 {
                            "1 component".into()
                        } else {
                            format!("{n} components")
                        })
                        .font(body(m.px(21.0), 500.0))
                        .color(tokens::text_3())
                        .nowrap(),
                    ),
            )
            .child(scroller(m, c, TEXT_W, true, |w| {
                let mut parts = col().mb(m.px(32.0)).gap(m.px(6.0));
                for p in &g.components {
                    let mut s = p.name.clone();
                    let mut spans =
                        vec![Span::new(0, s.len()).weight(600.0).color(tokens::text_1())];
                    if let Some(v) = &p.version {
                        s = format!("{s} {v}");
                    }
                    if let Some(c) = &p.copyright {
                        let from = s.len();
                        s = format!("{s} · {c}");
                        spans.push(Span::new(from, s.len()).color(tokens::text_3()));
                    }
                    parts = parts.child(
                        rune::rich(s, spans)
                            .font(lh(body(m.px(20.0), 400.0), 1.4))
                            .color(tokens::text_2())
                            .w(m.px(w))
                            .wrap(),
                    );
                }
                let mut out = col().w(m.px(w)).child(parts);
                let names: Vec<&str> = g.name.split(" or ").collect();
                for (i, t) in g.texts.iter().enumerate() {
                    if g.texts.len() > 1 {
                        out = out.child(
                            text(*names.get(i).unwrap_or(&g.name.as_str()))
                                .mb(m.px(12.0))
                                .font(body(m.px(21.0), 700.0))
                                .color(tokens::text_2())
                                .nowrap(),
                        );
                    }
                    out = out.child(
                        para(m, t.trim(), w, body(m.px(20.0), 400.0), tokens::text_2())
                            .mb(m.px(32.0)),
                    );
                }
                out
            }));
    }
    card(m, 1480.0, true)
        .child(
            col().child(title(m, "Licences".into())).child(
                para(m, &lead, 1368.0, body(m.px(22.0), 400.0), tokens::text_3()).mt(m.px(8.0)),
            ),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(m.px(40.0))
                .child(list)
                .child(detail),
        )
        .child(foot(m, input, false))
}

pub fn render(m: StageMetrics, assets: &AssetBank, app: &EncoreApp) -> Option<El> {
    let c = app.about_card.as_ref()?;
    let input = &app.input;
    let overflows = c.scroll.max > 0.0;
    let mut hints: Vec<(&[&str], &str)> = Vec::new();
    let panel = match &c.card {
        Card::WhatsNew {
            info,
            at,
            btn,
            from_update,
        } => {
            hints.push((&["prev", "next"], "Older · Newer"));
            hints.push((&["move"], if overflows { "Move · Scroll" } else { "Move" }));
            hints.push((&["confirm"], "Select"));
            whats_new(m, input, c, info, *at, *btn, *from_update)
        }
        Card::Install {
            version,
            brings,
            note,
            btn,
        } => {
            hints.push((&["move"], if overflows { "Move · Scroll" } else { "Move" }));
            hints.push((&["confirm"], "Select"));
            install(m, input, c, version, brings, note, *btn)
        }
        Card::Credits(cr) => {
            if overflows {
                hints.push((&["move"], "Scroll"));
            }
            hints.push((&["confirm"], "Done"));
            credits(m, input, c, cr)
        }
        Card::Licences {
            all,
            sel,
            ring,
            reading,
        } => {
            hints.push((&["move"], if *reading { "Scroll" } else { "Move" }));
            if !*reading && ring != sel {
                hints.push((&["confirm"], "Show"));
            } else if !*reading && overflows {
                hints.push((&["confirm"], "Read"));
            }
            licences(m, input, c, all, *sel, *ring, *reading)
        }
    };
    hints.push((&["back"], "Close"));
    let mut bar = row().h(m.px(30.0)).gap(m.px(28.0)).center_y();
    for (a, l) in hints {
        bar = bar.child(hint_el(m, input, a, l, false));
    }
    Some(
        el().w_full()
            .h_full()
            .absolute(0.0, 0.0)
            .child(overlay(m, assets, false, panel, close))
            .child(bar.absolute(
                m.px(96.0),
                m.px(crate::design::stage::stage_h() - 44.0 - 30.0),
            )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_written_out() {
        assert_eq!(long_date(Some("2026-12-13")), "13 December 2026");
        assert_eq!(long_date(Some("2026-13-13")), "2026-13-13");
        assert_eq!(long_date(None), "");
    }

    #[test]
    fn steps_add_up_while_the_text_still_glides() {
        let mut s = Scroller {
            y: 0.0,
            max: 300.0,
            view: 200.0,
            ..Default::default()
        };
        s.by(SCROLL_STEP);
        s.by(SCROLL_STEP);
        assert_eq!(s.target, Some(280.0));
        s.page(1.0);
        assert_eq!(s.target, Some(300.0));
    }

    #[test]
    fn only_versions_that_exist_can_be_stepped_to() {
        let r = |v: &str| Release {
            version: v.into(),
            date: None,
            groups: vec![],
        };
        let info = AboutInfo {
            version: "2.0.0".into(),
            updated_from: None,
            releases: vec![r("2.0.0"), r("1.0.0")],
        };
        assert_eq!(usable(&info, 0), vec![Btn::Older, Btn::Done]);
        assert_eq!(usable(&info, 1), vec![Btn::Newer, Btn::Done]);
        assert_eq!(focused(&info, 1, Btn::Older), Btn::Done);
    }
}
