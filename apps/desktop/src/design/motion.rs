//! Animations and transitions: entrances and loops the renderer runs by itself, without drawing the view
//! anew for each frame. Everything stands still under Reduce Motion and in frozen test runs.
//!
//! The app's root lands every change at once (`instant_changes`); what should move says so here. A thing that goes from
//! one state to another moves on a spring, so it carries on smoothly when it is sent elsewhere on its way: held keys on
//! a slider, focus running over the covers. A thing that only appears plays a sequence.

use crate::app::EncoreApp;
use crate::design::stage::StageMetrics;
use rune::tok::motion as springs;
use rune::{
    el, Anim, Beat, Curve, Easing, El, LoopSpec, Sequence, Spring, SpringPair, Transition, Tx,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// Encore's own ease-out.
pub const EASE_OUT: Easing = Easing::cubic(0.2, 0.8, 0.2, 1.0);
/// CSS `ease`.
pub const EASE: Easing = Easing::EASE;

/// Changes of colour (0.15 s), as a spring without overshoot.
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
    /// The values that were drawn, by the name of their control.
    static VALUES: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
    /// The button that would take a press now: the topmost one with the focus.
    static FOCUSED: RefCell<String> = const { RefCell::new(String::new()) };
    /// The button the keys or the pad pressed last, and when.
    static PRESSED: RefCell<(String, f64)> = const { RefCell::new((String::new(), f64::NEG_INFINITY)) };
    /// The side (1 right, -1 left) on which the adjusted value could go no further, and when.
    static STOPPED: Cell<(f32, f64)> = const { Cell::new((0.0, f64::NEG_INFINITY)) };
    /// What is done now comes from something held down.
    static REPEATS: Cell<bool> = const { Cell::new(false) };
    /// When what is held down now springs back; the view has to be drawn then.
    static RELEASE: Cell<Option<f64>> = const { Cell::new(None) };
    /// [`poll`] hasn't heard of it yet.
    static NEW_RELEASE: Cell<bool> = const { Cell::new(false) };
}

/// Set by the view before it draws: the time, whether nothing moves, and the screen's pixels per point.
pub fn begin(now: f64, still: bool, device_scale: f32) {
    NOW.set(now);
    FRAME.set(FRAME.get() + 1);
    STILL.set(still);
    DEVICE_SCALE.set(device_scale);
    FOCUSED.with_borrow_mut(String::clear);
    let frame = FRAME.get();
    if frame.is_multiple_of(1024) {
        VALUES.with_borrow_mut(|v| v.retain(|_, v| v.drawn + 2 > frame));
    }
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

/// A ring that grows 6 px out from under a mic's dot of `size` stage px and back.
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

/// `e` on the spring `spring` when its own place, size, scale or offset changes.
fn springing(e: El, spring: Spring) -> El {
    e.animated_changes()
        .frame_motion(spring)
        .scale_motion(spring)
        .offset_motion(spring)
        // It and its children are there whole when a screen or a row of covers comes in
        .instant_entrances()
        .transition(Transition::none())
}

/// An element that is `k` times its size, and springs there when `k` changes.
pub fn scaling(e: El, k: f32) -> El {
    let e = e.scale(k);
    if still() {
        e
    } else {
        springing(e, springs::SNAP).frame_motion(Anim::INSTANT)
    }
}

/// An element whose own place or size changes: a slider's fill, a knob.
pub fn sliding(e: El) -> El {
    if still() {
        e
    } else {
        springing(e, springs::SNAP)
    }
}

/// Like [`sliding`], for what shows a value: it swings a little past it. Under the mouse that drags it, it is right there.
pub fn valued(e: El) -> El {
    if still() {
        e
    } else if crate::design::kit::dragged() {
        e.frame_motion(Anim::INSTANT)
    } else {
        springing(e, Spring::new(0.28, 0.35))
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

/// Fades in and out as it comes and goes, rising (`dx`, `dy`) design px into its place. What is in it lands at once.
/// `key` is its own among what lies beside it.
pub fn arriving(
    m: StageMetrics,
    key: impl Into<String>,
    e: El,
    (dx, dy): (f32, f32),
    pair: SpringPair,
) -> El {
    // Rune keeps the entrance only of an element that isn't itself `instant_changes`
    let e = el().key(key.into()).child(e.instant_changes());
    if still() {
        return e;
    }
    let rise = Transition::offset(m.px(dx), m.px(dy)).combined(Transition::opacity());
    e.animated_changes()
        .frame_motion(Anim::INSTANT)
        .transition(Transition::asymmetric(rise, Transition::opacity()).springs(pair))
}

/// A layer over the screen: it fades in and out, and what is in it may have entrances of its own.
pub fn layer(e: El) -> El {
    if still() {
        return e;
    }
    e.animated_changes()
        .frame_motion(Anim::INSTANT)
        .transition(Transition::opacity().springs(springs::pair::SNAP))
}

/* ---------------- Presses and values ---------------- */

/// How long a press by keys or pad holds a button down before it springs back: they press and let go at once.
const HELD_S: f64 = 0.08;
/// Values that change faster than this are a held key: they don't slide in one by one.
const REPEAT_S: f64 = 0.12;
/// How far a button goes in under a press.
const GIVE: f32 = 0.96;

fn hold(at: f64) {
    let until = at + HELD_S;
    RELEASE.set(Some(RELEASE.get().map_or(until, |r| r.max(until))));
    NEW_RELEASE.set(true);
}

fn held(at: f64) -> bool {
    !still() && (at..at + HELD_S - 1e-6).contains(&NOW.get())
}

/// Confirm on the keys or the pad, before it does anything: the focused button goes in.
pub fn press(now: f64) {
    let on = FOCUSED.with_borrow(String::clone);
    if !still() && !on.is_empty() {
        PRESSED.set((on, now));
        hold(now);
    }
}

/// Set around what a held key or stick does again: one push bumps against an end once.
pub fn repeats(on: bool) {
    REPEATS.set(on);
}

/// An adjusted value was asked to go on to `side` (1 right, -1 left) and is at its end.
pub fn stop(side: i32, now: f64) {
    if !still() && !REPEATS.get() {
        STOPPED.set((side.signum() as f32, now));
        hold(now);
    }
}

/// What is drawn from here on lies over all before it, whose buttons no longer take a press.
pub fn covered() {
    crate::design::kit::next_layer();
    FOCUSED.with_borrow_mut(String::clear);
}

/// Whether [`poll`] has to run once more: a view pressed something in.
pub fn wants_poll() -> bool {
    NEW_RELEASE.get()
}

/// Whether something held down springs back now; until then, wakes the app for it.
pub fn poll(now: f64, tx: &mut Tx) -> bool {
    NEW_RELEASE.set(false);
    let Some(at) = RELEASE.get() else {
        return false;
    };
    if now < at {
        tx.wake_after(std::time::Duration::from_secs_f64(at - now));
        return false;
    }
    RELEASE.set(None);
    true
}

/// A button that gives under a press, by the mouse as by the keys and the pad. `id` is its own on the screen.
pub fn gives(e: El, id: &str, focused: bool) -> El {
    if still() {
        return e;
    }
    if focused {
        FOCUSED.with_borrow_mut(|f| {
            f.clear();
            f.push_str(id);
        });
    }
    let clicked = focused && crate::design::kit::clicked();
    let down = clicked || PRESSED.with_borrow(|(on, at)| on == id && held(*at));
    springing(e.press_scale(GIVE), springs::POP)
        .frame_motion(Anim::INSTANT)
        // It leans with a thumb on the pad, which has no lag of its own
        .offset_motion(Anim::INSTANT)
        .scale(if down { GIVE } else { 1.0 })
}

/// A value as it was drawn last.
struct Value {
    value: f32,
    /// Its words, and those before them.
    words: String,
    was: String,
    at: f64,
    side: f32,
    /// It came by a held key, one of many.
    repeated: bool,
    n: u32,
    drawn: u64,
}

/// The value of the control `id`, drawn now. `around`: how many there are, when the last leads on to the first.
fn drawn<R>(
    id: &str,
    value: f32,
    around: Option<usize>,
    words: &str,
    f: impl FnOnce(&Value) -> R,
) -> R {
    let (now, frame) = (NOW.get(), FRAME.get());
    VALUES.with_borrow_mut(|all| {
        if !all.contains_key(id) {
            let first = Value {
                value,
                words: words.to_string(),
                was: String::new(),
                at: f64::NEG_INFINITY,
                side: 0.0,
                repeated: false,
                n: 0,
                drawn: frame,
            };
            all.insert(id.to_string(), first);
        }
        let v = all.get_mut(id).expect("just put there");
        if v.drawn + 1 < frame {
            // It was away: whatever it is now, it doesn't come from what it was
            (v.value, v.at, v.side) = (value, f64::NEG_INFINITY, 0.0);
        } else if v.value != value {
            let by = value - v.value;
            let round = around.is_some_and(|n| n > 2 && by.abs() as usize == n - 1);
            v.side = if round { -by.signum() } else { by.signum() };
            v.repeated = now - v.at < REPEAT_S;
            (v.value, v.at, v.n) = (value, now, v.n + 1);
            v.was = std::mem::take(&mut v.words);
            if !still() {
                hold(now);
            }
        }
        if v.words != words {
            v.words = words.to_string();
        }
        v.drawn = frame;
        f(v)
    })
}

/// The `words` of the control `id`'s value, as `draw` draws them: what stood there goes out to one side as the new words
/// come in from the other, the way the value moved. `around`: as in [`drawn`]. `far` design px.
pub fn turning_to(
    m: StageMetrics,
    id: &str,
    value: f32,
    around: Option<usize>,
    words: &str,
    far: f32,
    draw: impl Fn(&str) -> El,
) -> El {
    let (n, side, was) = drawn(id, value, around, words, |v| {
        let side = if v.repeated { 0.0 } else { v.side };
        (v.n, side, (side != 0.0).then(|| draw(&v.was)))
    });
    let place = el().w_full().min_w(0.0).center();
    let new = draw(words).key(format!("{id}:{n}"));
    let Some(was) = was.filter(|_| !still()) else {
        return place.child(new);
    };
    let x = -(m.px(side * far).round());
    let out = beats(vec![4, x as i32], || {
        vec![
            Beat::new(0.0),
            Beat::new(0.16)
                .opacity(0.0)
                .translate(x, 0.0)
                .easing(EASE_OUT),
        ]
    });
    let old = el()
        .key(format!("{id}:{n}:was"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(was)
        .looping(LoopSpec::sequence(Sequence::new(out)));
    place
        .child(old)
        .child(enter(m, new, (side * far, 0.0), 0.26, EASE_OUT))
}

/// The ‹ (`side` -1) or › (1) of the picker `id`: it leans the way the options turn.
pub fn leaning(m: StageMetrics, e: El, id: &str, side: i32) -> El {
    if still() {
        return e;
    }
    let by = if went(id, side) {
        side as f32 * 3.0
    } else {
        0.0
    };
    springing(e, springs::SNAP)
        .frame_motion(Anim::INSTANT)
        .offset(m.px(by), 0.0)
}

/// Whether the control `id` was just moved to `side`.
fn went(id: &str, side: i32) -> bool {
    VALUES.with_borrow(|all| {
        all.get(id)
            .is_some_and(|v| v.side == side as f32 && held(v.at))
    })
}

/// The − (`side` -1) or + (1) of the control `id`, which goes in as the value moves to its side.
pub fn stepping(e: El, id: &str, side: i32) -> El {
    if still() {
        return e;
    }
    let down = went(id, side);
    springing(e, springs::POP)
        .frame_motion(Anim::INSTANT)
        .scale(if down { 0.86 } else { 1.0 })
}

/// A control being adjusted. A stick or trackpad pulls at it: a little on its way to the next value, and like a rubber band
/// at the `ends` of its values (the first, the last), for as long as the thumb pulls. A key bumps against them once.
pub fn bumping(m: StageMetrics, e: El, adjusting: bool, ends: [bool; 2]) -> El {
    if still() {
        return e;
    }
    let (side, at) = STOPPED.get();
    let by = if adjusting && held(at) {
        side * 6.0
    } else {
        let pull = crate::design::kit::pull(adjusting);
        if ends[usize::from(pull > 0.0)] {
            // The further, the harder
            22.0 * pull / (1.0 + 1.2 * pull.abs())
        } else {
            pull * 2.0
        }
    };
    let pull = crate::design::kit::pull(adjusting);
    pulled(
        springing(e, springs::SNAP).frame_motion(Anim::INSTANT),
        m.px(by),
        pull,
    )
}

/// `e`, moved `by` points across under a thumb's `pull`: it sticks to the thumb, and springs back once that lets go.
pub fn pulled(e: El, by: f32, pull: f32) -> El {
    if still() {
        return e;
    }
    let e = e.offset(by, 0.0);
    if pull == 0.0 {
        e.offset_motion(Spring::new(0.34, 0.5))
    } else {
        e.offset_motion(Anim::INSTANT)
    }
}

/// Pops when `on` comes true, and springs back.
pub fn popping(e: El, id: &str, on: bool) -> El {
    let up = drawn(id, f32::from(u8::from(on)), None, "", |v| {
        v.side > 0.0 && held(v.at)
    });
    if still() {
        return e;
    }
    springing(e, Spring::new(0.3, 0.3))
        .frame_motion(Anim::INSTANT)
        .scale(if up { 1.35 } else { 1.0 })
}

/// Fades to `opacity` when that changes.
pub fn fading(e: El, opacity: f32) -> El {
    let e = e.opacity(opacity);
    if still() {
        e
    } else {
        springing(e, springs::SNAP).opacity_motion(springs::SNAP)
    }
}

/// How big something is `since` seconds after a beat: a quick kick, `by` at its highest, that springs back.
pub fn beat(since: f32, by: f32) -> f32 {
    const KICK: Spring = Spring::new(0.4, 0.2);
    // A kick of speed 1 goes this far
    const REACH: f32 = 0.027;
    if still() {
        return 1.0;
    }
    1.0 + KICK.sample(0.0, by / REACH, 0.0, since.max(0.0)).0
}

/// The height of one bar of an equaliser, 0.35 to 1 and back in `seconds`, `ahead` into its beat.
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
