//! The CSS's animations and transitions: entrances and loops the renderer runs by itself, without drawing the view
//! anew for each frame. Everything stands still under Reduce Motion and in frozen test runs.

use crate::app::EncoreApp;
use crate::design::stage::StageMetrics;
use rune::{el, Beat, Curve, Easing, El, LoopSpec, Sequence, Spring};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// `--enc-ease-out`.
pub const EASE_OUT: Easing = Easing::cubic(0.2, 0.8, 0.2, 1.0);
/// CSS `ease`.
pub const EASE: Easing = Easing::EASE;

/// The colour changes of the CSS (`outline-color 0.15s ease` and its like), as a spring without overshoot.
pub fn colors(seconds: f32) -> Spring {
    Spring::new(seconds * 1.25, 0.0)
}

thread_local! {
    static STILL: Cell<bool> = const { Cell::new(false) };
    static NOW: Cell<f64> = const { Cell::new(0.0) };
    static FRAME: Cell<u64> = const { Cell::new(0) };
    /// The picker of the last frame that had one, that frame, and whether it followed another.
    static PICKER: Cell<(&'static str, u64, bool)> = const { Cell::new(("", 0, false)) };
    static DEVICE_SCALE: Cell<f32> = const { Cell::new(1.0) };
    /// The box and text widths of each marquee, as they were laid out.
    static RUNS: RefCell<HashMap<String, (f32, f32)>> = RefCell::new(HashMap::new());
    static PILLS: RefCell<HashMap<&'static str, Pill>> = RefCell::new(HashMap::new());
    /// A sequence keeps its poses for the life of the app; each distinct one is made once.
    static BEATS: RefCell<HashMap<Vec<i32>, &'static [Beat]>> = RefCell::new(HashMap::new());
}

/// Set by the view before it draws: the time, whether nothing moves, and the screen's pixels per point.
pub fn begin(now: f64, still: bool, device_scale: f32) {
    NOW.set(now);
    FRAME.set(FRAME.get() + 1);
    STILL.set(still);
    DEVICE_SCALE.set(device_scale);
}

/// Whether the picker `kind`, on screen now, took the place of another one (`.is-continued`).
pub fn continues(kind: &'static str) -> bool {
    let (was, at, continued) = PICKER.get();
    let open = at + 1 >= FRAME.get();
    let continued = open && if was == kind { continued } else { true };
    PICKER.set((kind, FRAME.get(), continued));
    continued && !still()
}

pub fn device_scale() -> f32 {
    DEVICE_SCALE.get()
}

pub fn now() -> f64 {
    NOW.get()
}

pub fn still() -> bool {
    STILL.get()
}

fn beats(id: Vec<i32>, make: impl FnOnce() -> Vec<Beat>) -> &'static [Beat] {
    BEATS.with_borrow_mut(|b| {
        *b.entry(id)
            .or_insert_with(|| Box::leak(make().into_boxed_slice()))
    })
}

/// Plays once when `e` appears: from transparent and moved by (`dx`, `dy`) design px to its place. The element needs a
/// key of its own; a new key plays it again.
pub fn enter(m: StageMetrics, e: El, (dx, dy): (f32, f32), seconds: f64, easing: Easing) -> El {
    if still() {
        return e;
    }
    // Whole points: resizing the window must not make new poses without end
    let (x, y) = (m.px(dx).round(), m.px(dy).round());
    let ease = if easing == EASE_OUT { 0 } else { 1 };
    let frames = beats(
        vec![0, x as i32, y as i32, (seconds * 1000.0) as i32, ease],
        || {
            vec![
                Beat::new(0.0).opacity(0.0).translate(x, y),
                Beat::new(seconds).easing(easing),
            ]
        },
    );
    e.looping(LoopSpec::sequence(Sequence::new(frames)))
}

/// `from { opacity: 0 }`.
pub fn fade_in(m: StageMetrics, e: El, seconds: f64) -> El {
    enter(m, e, (0.0, 0.0), seconds, EASE)
}

/// `50% { opacity; scale }`, in and out for ever.
pub fn pulse(e: El, seconds: f64, opacity: f32, scale: f32) -> El {
    if still() {
        return e;
    }
    let frames = beats(
        vec![
            1,
            (seconds * 1000.0) as i32,
            (opacity * 1000.0) as i32,
            (scale * 1000.0) as i32,
        ],
        || {
            vec![
                Beat::new(0.0),
                Beat::new(seconds / 2.0).opacity(opacity).scale(scale),
                Beat::new(seconds),
            ]
        },
    );
    e.looping(LoopSpec::sequence(Sequence::new(frames).repeating()))
}

/// `enck-ident`: a ring that grows 6 px out from under a mic's dot of `size` stage px and back.
pub fn ident_ring(m: StageMetrics, color: rune::Color, size: f32) -> El {
    let ring = el()
        .key("ident")
        .absolute(0.0, 0.0)
        .size(m.px(size), m.px(size))
        .radius(size);
    pulse(
        ring.fill(crate::design::tokens::with_alpha(color, 0.35)),
        1.2,
        1.0,
        (size + 12.0) / size,
    )
}

/// Turns clockwise for ever, once round in `seconds`.
pub fn turning(e: El, seconds: f64) -> El {
    if still() {
        return e;
    }
    let frames = beats(vec![2, (seconds * 1000.0) as i32], || {
        vec![
            Beat::new(0.0),
            Beat::new(seconds)
                .rotate(std::f32::consts::TAU)
                .easing(Easing::LINEAR),
        ]
    });
    e.looping(LoopSpec::sequence(Sequence::new(frames).repeating()))
}

/// The marquee's way there and back (`Marquee`): rests 2 s, moves at 45 px/s, rests 1.5 s, moves back.
pub fn run_along(m: StageMetrics, e: El, dist: f32) -> El {
    let d = dist.round();
    let go = (dist / m.px(1.0) / 45.0) as f64;
    let frames = beats(vec![3, d as i32, (go * 1000.0) as i32], || {
        vec![
            Beat::new(0.0),
            Beat::new(2.0),
            Beat::new(2.0 + go).translate(-d, 0.0),
            Beat::new(3.5 + go).translate(-d, 0.0),
            Beat::new(3.5 + 2.0 * go),
        ]
    });
    e.looping(LoopSpec::sequence(Sequence::new(frames).repeating()))
}

/// `transition: transform`, for an element whose `scale` changes.
pub fn scaling(e: El, seconds: f32) -> El {
    if still() {
        e
    } else {
        e.animated_changes()
            .scale_motion(Curve::tween(seconds, EASE_OUT))
    }
}

/// `transition: width` (or left), for an element whose own place changes.
pub fn sliding(e: El, seconds: f32) -> El {
    if still() {
        e
    } else {
        e.animated_changes()
            .frame_motion(Curve::tween(seconds, EASE_OUT))
    }
}

/// `transition: transform linear`, for a level that comes in steps.
pub fn levelling(e: El, seconds: f32) -> El {
    if still() {
        e
    } else {
        e.animated_changes()
            .frame_motion(Curve::tween(seconds, Easing::LINEAR))
    }
}

/// The height of one bar of an equaliser (`encl-eq`, `encg-eq`), 0.35 to 1 and back in `seconds`, `ahead` into its beat.
pub fn eq_bar(now: f64, seconds: f64, ahead: f64) -> f32 {
    let p = ((now + ahead) / seconds).rem_euclid(1.0);
    let half = if p < 0.5 { p * 2.0 } else { 2.0 - p * 2.0 };
    0.35 + 0.65 * Easing::EASE_IN_OUT.eval(half as f32)
}

/// `Marquee`: text too long for its line rests, runs along until its end shows, rests, and runs back. `line` is the
/// text on one line, `key` names it with its words, so new words start from the beginning.
pub fn marquee(m: StageMetrics, key: String, line: El) -> El {
    if still() {
        return el().w_full().clip_rounded(0.0).child(line);
    }
    let (room, needed) = RUNS
        .with_borrow(|r| r.get(&key).copied())
        .unwrap_or((0.0, 0.0));
    let (a, b) = (key.clone(), key.clone());
    let mut inner =
        el().key(format!("{key}:run"))
            .child(line)
            .on_layout(move |_: &mut EncoreApp, r| {
                RUNS.with_borrow_mut(|m| m.entry(a.clone()).or_default().1 = r[2]);
            });
    let over = needed - room;
    if room > 0.0 && over > m.px(1.0) {
        inner = run_along(m, inner, over);
    }
    rune::row()
        .key(key)
        .w_full()
        .min_w(0.0)
        .clip_rounded(0.0)
        .child(inner)
        .on_layout(move |_: &mut EncoreApp, r| {
            RUNS.with_borrow_mut(|m| m.entry(b.clone()).or_default().0 = r[2]);
        })
}

/// When a movement began. What sets it off can take several frames to draw first (a new screen of content); the movement
/// starts when that is on screen, as a CSS transition does, or its beginning would be missed.
#[derive(Debug, Default)]
pub struct Start {
    at: Cell<f64>,
    drawn: Cell<u8>,
}

impl Start {
    /// How long it has been moving, for a view that draws it at `now`.
    pub fn age(&self, now: f64) -> f64 {
        match self.drawn.get() {
            0 => self.at.set(now),
            1 => self.at.set(self.at.get().max(now - 1.0 / 60.0)),
            _ => {}
        }
        // A view can be built twice for one frame
        if self.drawn.get() == 0 || (self.drawn.get() == 1 && now > self.at.get()) {
            self.drawn.set(self.drawn.get() + 1);
        }
        now - self.at.get()
    }

    /// Whether it has moved for `secs`.
    pub fn over(&self, now: f64, secs: f64) -> bool {
        self.drawn.get() >= 2 && now - self.at.get() >= secs
    }
}

/// The pill of a row of tabs (`TabTrack`), on its way to a newly chosen one.
#[derive(Default)]
struct Pill {
    track: [f32; 4],
    tabs: HashMap<String, [f32; 4]>,
    active: Option<String>,
    from: [f32; 4],
    since: Option<Start>,
}

const PILL_S: f64 = 0.32;

impl Pill {
    fn place(&self, now: f64) -> Option<[f32; 4]> {
        let to = *self.tabs.get(self.active.as_ref()?)?;
        let Some(start) = &self.since else {
            return Some(to);
        };
        let k = EASE_OUT.eval((start.age(now) / PILL_S).clamp(0.0, 1.0) as f32);
        Some(std::array::from_fn(|i| {
            self.from[i] + (to[i] - self.from[i]) * k
        }))
    }
}

/// Where the pill of the tabs `id` is while it slides, in points within the track; `None` once it rests on `active`.
pub fn sliding_pill(id: &'static str, active: Option<&str>) -> Option<[f32; 4]> {
    let now = NOW.get();
    PILLS.with_borrow_mut(|all| {
        let p = all.entry(id).or_default();
        if p.active.as_deref() != active {
            let from = p.place(now);
            p.active = active.map(str::to_string);
            p.since = from
                .filter(|_| active.is_some_and(|a| p.tabs.contains_key(a)))
                .map(|f| {
                    p.from = f;
                    Start::default()
                });
        }
        if still() || p.since.as_ref()?.over(now, PILL_S) {
            p.since = None;
            return None;
        }
        let r = p.place(now)?;
        Some([r[0] - p.track[0], r[1] - p.track[1], r[2], r[3]])
    })
}

/// Whether a pill still slides, for the poll.
pub fn pills_moving() -> bool {
    PILLS.with_borrow(|all| all.values().any(|p| p.since.is_some()))
}

/// The tabs of a screen that went away: its pill doesn't fly in when it opens again.
pub fn forget_pill(id: &'static str) {
    PILLS.with_borrow_mut(|all| all.remove(id));
}

/// Remembers where a tab lies.
pub fn tab_at(e: El, id: &'static str, tab: String) -> El {
    e.on_layout(move |_: &mut EncoreApp, r| {
        PILLS.with_borrow_mut(|all| all.entry(id).or_default().tabs.insert(tab.clone(), r));
    })
}

/// A row of tabs with the sliding pill: `row(chosen, plain)` draws the labels, in ink on the ivory pill when `chosen`,
/// and `resting` says the active tab wears the pill itself.
pub fn tab_track(id: &'static str, active: Option<&str>, row: impl Fn(Tabs) -> El) -> El {
    let Some([x, y, w, h]) = sliding_pill(id, active) else {
        return row(Tabs::Resting).on_layout(move |_: &mut EncoreApp, r| {
            PILLS.with_borrow_mut(|all| all.entry(id).or_default().track = r);
        });
    };
    let track = PILLS.with_borrow(|all| all.get(id).map_or([0.0; 4], |p| p.track));
    row(Tabs::Under).child(
        el().key("pill")
            .absolute(x, y)
            .size(w, h)
            .clip_rounded(h / 2.0)
            .fill(crate::design::tokens::ivory())
            .inert()
            .child(row(Tabs::Over).absolute(-x, -y).size(track[2], track[3])),
    )
}

/// How a row of tabs draws itself: the active tab on its pill, all of them plain (the pill is elsewhere), or the copy
/// in ink that shows inside the pill.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tabs {
    Resting,
    Under,
    Over,
}

impl Tabs {
    /// The ground and text colours of a tab.
    pub fn colors(self, active: bool) -> (rune::Color, rune::Color) {
        use crate::design::tokens;
        match self {
            Tabs::Resting if active => (tokens::ivory(), tokens::ink()),
            Tabs::Over => (tokens::TRANSPARENT, tokens::ink()),
            _ => (tokens::TRANSPARENT, tokens::text_3()),
        }
    }
}

#[cfg(test)]
mod start_tests {
    use super::Start;

    #[test]
    fn a_slow_first_frame_does_not_eat_the_movement() {
        let s = Start::default();
        assert_eq!(s.age(10.0), 0.0);
        assert_eq!(s.age(10.0), 0.0, "the same frame again");
        // The first frame took 200 ms: the next one is a step on, not two thirds of the way
        assert!((s.age(10.2) - 1.0 / 60.0).abs() < 1e-9);
        assert!((s.age(10.3) - (0.1 + 1.0 / 60.0)).abs() < 1e-9);
        assert!(!s.over(10.4, 0.32) && s.over(10.6, 0.32));
    }

    #[test]
    fn quick_frames_count_in_full() {
        let s = Start::default();
        s.age(1.0);
        assert!((s.age(1.008) - 0.008).abs() < 1e-9);
    }
}
