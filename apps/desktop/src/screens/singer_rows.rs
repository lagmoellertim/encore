//! How the singer rows of Get Ready move: a row that changes its place glides there, a picked up row
//! is raised, and the mouse drags a row by a copy under the pointer while a gap shows where it lands.
use crate::design::stage::stage_w;
use crate::screens::results::bezier;
use encore_core::GetReadySlot;
use rune::Spring;
use std::collections::HashMap;

/// Stage px (1080p), as the board lays the rows out.
pub const ROW_H: f32 = 68.0;
const ROW_STEP: f32 = 78.0;
const PARTS_X: f32 = 584.0;
const PARTS_Y: f32 = 208.0;
const GAP: f32 = 20.0;
const PAD: f32 = 20.0;
/// From a part's top to its first row.
const FIRST_ROW: f32 = 81.0;

/// A row on its way to its place. It keeps its speed when it is sent elsewhere before it is there.
const GLIDE: Spring = Spring::new(0.25, 0.0);
/// The mouse let go of it: it has further to go, and comes down.
const DROP: Spring = Spring::new(0.36, 0.0);
/// A singer who was just added, from this far to the right.
const ARRIVE: Spring = Spring::new(0.4, 0.0);
const ARRIVE_X: f32 = 36.0;
/// After this many of its durations a spring rests.
const REST: f64 = 1.8;
/// From one difficulty bar of a new row to the next.
const BAR_S: f64 = 0.07;
const LIFT_S: f64 = 0.18;
/// How far the pointer moves before a press is a drag.
const DRAG_FROM: f32 = 6.0;

/// A row away from its rest: moved by (`x`, `y`) stage px, and `lift` of the way up from the list (0 to 1).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub lift: f32,
    /// How much of it can be seen (0 to 1): a new one fades in.
    pub shown: f32,
    /// How many of its difficulty bars may be lit: a new one's light up one by one.
    pub bars: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            lift: 0.0,
            shown: 1.0,
            bars: f32::INFINITY,
        }
    }
}

/// An animation starts with the first frame that shows it.
type Since = Option<f64>;

#[derive(Debug, Clone)]
struct Glide {
    from: (f32, f32),
    /// Its speed at the start, stage px a second.
    speed: (f32, f32),
    since: Since,
    /// Let go of by the mouse: it comes down as it arrives.
    dropped: bool,
}

impl Glide {
    fn spring(&self) -> Spring {
        if self.dropped {
            DROP
        } else {
            GLIDE
        }
    }

    /// Where it is, from its new place, and how fast.
    fn at(&self, now: f64) -> ((f32, f32), (f32, f32)) {
        let t = age(now, self.since);
        let (x, vx) = self.spring().sample(self.from.0, self.speed.0, 0.0, t);
        let (y, vy) = self.spring().sample(self.from.1, self.speed.1, 0.0, t);
        ((x, y), (vx, vy))
    }
}

#[derive(Debug, Clone)]
pub struct Drag {
    pub mic: u32,
    /// The part whose list holds the copy: the one the drag began in, so the press stays with its element.
    pub home: usize,
    start: (f32, f32),
    grab: (f32, f32),
    by: (f32, f32),
    /// Past the first few px.
    pub active: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RowMotion {
    now: f64,
    places: HashMap<u32, (usize, usize)>,
    glides: HashMap<u32, Glide>,
    held: Option<u32>,
    lifts: HashMap<u32, (bool, Since)>,
    /// Singers who were just added.
    arrivals: HashMap<u32, Since>,
    /// The rows of this song are there; more are new.
    open: bool,
    pub drag: Option<Drag>,
    /// The press that ends a drag isn't a press.
    pub skip_press: bool,
}

pub fn part_w(parts: usize) -> f32 {
    let n = parts.max(1) as f32;
    (stage_w() - 96.0 - PARTS_X - GAP * (n - 1.0)) / n
}

pub fn row_w(parts: usize) -> f32 {
    part_w(parts) - 2.0 * PAD
}

fn part_x(part: usize, parts: usize) -> f32 {
    PARTS_X + part as f32 * (part_w(parts) + GAP)
}

fn spot((part, i): (usize, usize), parts: usize) -> (f32, f32) {
    (
        part_x(part, parts) + PAD,
        PARTS_Y + FIRST_ROW + i as f32 * ROW_STEP,
    )
}

fn places(slots: &[GetReadySlot]) -> HashMap<u32, (usize, usize)> {
    let mut n: HashMap<usize, usize> = HashMap::new();
    slots
        .iter()
        .map(|s| {
            let i = n.entry(s.part_index).or_default();
            *i += 1;
            (s.mic_number, (s.part_index, *i - 1))
        })
        .collect()
}

fn age(now: f64, since: Since) -> f32 {
    since.map_or(0.0, |t| (now - t).max(0.0) as f32)
}

fn rests(spring: Spring) -> f64 {
    spring.response() as f64 * REST
}

fn progress(now: f64, since: Since, dur: f64) -> f32 {
    since.map_or(0.0, |t| ((now - t) / dur).clamp(0.0, 1.0) as f32)
}

impl RowMotion {
    /// Another song: the rows are simply there.
    pub fn reset(&mut self) {
        *self = Self {
            now: self.now,
            ..Self::default()
        };
    }

    /// Rows that changed hands in place (Change mic) don't glide.
    pub fn stay(&mut self, slots: &[GetReadySlot]) {
        self.places = places(slots);
    }

    /// After every change of the slots or of the held row.
    pub fn settle(&mut self, slots: &[GetReadySlot], parts: usize, held: Option<u32>, still: bool) {
        let new = places(slots);
        for (mic, at) in &new {
            let Some(was) = self.places.get(mic) else {
                if self.open && !still {
                    self.arrivals.insert(*mic, None);
                }
                continue;
            };
            if was == at || still {
                continue;
            }
            let (old, new) = (spot(*was, parts), spot(*at, parts));
            let going = self.glides.get_mut(mic);
            if let Some(g) = going.filter(|g| g.dropped && g.since.is_none()) {
                g.from = (old.0 + g.from.0 - new.0, old.1 + g.from.1 - new.1);
                continue;
            }
            // It goes on from where it is now, as fast as it is
            let going = self.glides.get(mic);
            let (by, speed) = going.map_or(Default::default(), |g| g.at(self.now));
            self.glides.insert(
                *mic,
                Glide {
                    from: (old.0 + by.0 - new.0, old.1 + by.1 - new.1),
                    speed,
                    since: None,
                    dropped: false,
                },
            );
        }
        self.open = true;
        self.arrivals.retain(|mic, _| new.contains_key(mic));
        self.glides.retain(|mic, _| new.contains_key(mic));
        self.places = new;
        if self.held != held {
            // The mouse's copy is up at once, and comes down with its glide
            if self.drag.is_none() && !still {
                if let Some(m) = self
                    .held
                    .filter(|m| !self.glides.get(m).is_some_and(|g| g.dropped))
                {
                    self.lifts.insert(m, (false, None));
                }
                if let Some(m) = held {
                    self.lifts.insert(m, (true, None));
                }
            }
            self.held = held;
        }
    }

    /// The clock moves on; new rows wait while something `covered` them. True while something moves.
    pub fn tick(&mut self, now: f64, covered: bool) -> bool {
        self.now = now;
        // Also in the frame where something ends, which draws it at rest
        let moving = !self.glides.is_empty()
            || !self.lifts.is_empty()
            || (!covered && !self.arrivals.is_empty());
        self.glides
            .retain(|_, g| now - *g.since.get_or_insert(now) < rests(g.spring()));
        self.lifts
            .retain(|_, l| now - *l.1.get_or_insert(now) < LIFT_S);
        if !covered {
            self.arrivals
                .retain(|_, since| now - *since.get_or_insert(now) < rests(ARRIVE));
        }
        moving
    }

    pub fn pose(&self, mic: u32) -> Pose {
        let mut p = Pose {
            lift: if self.held == Some(mic) { 1.0 } else { 0.0 },
            ..Pose::default()
        };
        if let Some((up, since)) = self.lifts.get(&mic) {
            let k = bezier(progress(self.now, *since, LIFT_S), [0.2, 0.8, 0.2, 1.0]);
            p.lift = if *up { k } else { 1.0 - k };
        }
        if let Some(g) = self.glides.get(&mic) {
            (p.x, p.y) = g.at(self.now).0;
            if g.dropped {
                p.lift = DROP.sample(1.0, 0.0, 0.0, age(self.now, g.since)).0;
            }
        }
        if let Some(since) = self.arrivals.get(&mic) {
            let t = age(self.now, *since);
            let away = ARRIVE.sample(1.0, 0.0, 0.0, t).0;
            p.x += ARRIVE_X * away;
            p.shown = 1.0 - away;
            p.bars = t / BAR_S as f32 - 1.0;
        }
        p
    }

    /// A press on a row, at `grab` within it.
    pub fn press(&mut self, mic: u32, grab: (f32, f32), parts: usize) {
        self.skip_press = false;
        if let (None, Some(at)) = (self.held, self.places.get(&mic)) {
            self.drag = Some(Drag {
                mic,
                home: at.0,
                start: spot(*at, parts),
                grab,
                by: (0.0, 0.0),
                active: false,
            });
        }
    }

    /// The pointer moved by `by` since the press. True when this makes it a drag.
    pub fn drag_by(&mut self, by: (f32, f32)) -> bool {
        let Some(d) = &mut self.drag else {
            return false;
        };
        d.by = by;
        let begins = !d.active && by.0.hypot(by.1) >= DRAG_FROM;
        d.active |= begins;
        begins
    }

    /// The mouse lets go: the row comes from where the copy was. False when it never moved.
    pub fn let_go(&mut self, parts: usize, still: bool) -> bool {
        let Some(d) = self.drag.take().filter(|d| d.active) else {
            return false;
        };
        self.skip_press = true;
        if !still {
            let from = (d.start.0 + d.by.0, d.start.1 + d.by.1);
            let to = self
                .places
                .get(&d.mic)
                .map_or(d.start, |at| spot(*at, parts));
            self.glides.insert(
                d.mic,
                Glide {
                    from: (from.0 - to.0, from.1 - to.1),
                    speed: (0.0, 0.0),
                    since: None,
                    dropped: true,
                },
            );
        }
        true
    }

    /// Where the copy lies within its part's box.
    pub fn copy_at(&self, parts: usize) -> Option<(u32, usize, f32, f32)> {
        let d = self.drag.as_ref().filter(|d| d.active)?;
        Some((
            d.mic,
            d.home,
            d.start.0 + d.by.0 - part_x(d.home, parts),
            d.start.1 + d.by.1 - PARTS_Y,
        ))
    }

    /// The slots with the dragged row where the pointer is (`placeAt`), if that changes them.
    pub fn placed(&self, slots: &[GetReadySlot], parts: usize) -> Option<Vec<GetReadySlot>> {
        let d = self.drag.as_ref().filter(|d| d.active)?;
        let (x, y) = (d.start.0 + d.grab.0 + d.by.0, d.start.1 + d.grab.1 + d.by.1);
        let part = (0..parts.max(1))
            .rev()
            .find(|p| x >= part_x(*p, parts) - GAP / 2.0)
            .unwrap_or(0);
        let moving = slots.iter().find(|s| s.mic_number == d.mic)?;
        // Before the first other row whose middle is below the pointer, else after the part's last
        let before = slots
            .iter()
            .filter(|s| s.part_index == part)
            .enumerate()
            .find(|(i, s)| s.mic_number != d.mic && y < spot((part, *i), parts).1 + ROW_H / 2.0)
            .map(|(_, s)| s.mic_number);
        let mut next: Vec<GetReadySlot> = slots
            .iter()
            .filter(|s| s.mic_number != d.mic)
            .cloned()
            .collect();
        let at = match before {
            Some(m) => next.iter().position(|s| s.mic_number == m)?,
            None => next
                .iter()
                .rposition(|s| s.part_index == part)
                .map_or(next.len(), |i| i + 1),
        };
        next.insert(
            at,
            GetReadySlot {
                part_index: part,
                ..moving.clone()
            },
        );
        let changed = next
            .iter()
            .zip(slots)
            .any(|(a, b)| (a.mic_number, a.part_index) != (b.mic_number, b.part_index));
        changed.then_some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use encore_core::Difficulty;

    fn slots(of: &[(u32, usize)]) -> Vec<GetReadySlot> {
        of.iter()
            .map(|(mic, part)| GetReadySlot {
                mic_number: *mic,
                part_index: *part,
                singer: None,
                difficulty: Difficulty::Normal,
            })
            .collect()
    }
    fn order(s: &[GetReadySlot]) -> Vec<(u32, usize)> {
        s.iter().map(|s| (s.mic_number, s.part_index)).collect()
    }

    #[test]
    fn rows_glide_from_their_old_place() {
        let mut r = RowMotion::default();
        r.settle(&slots(&[(1, 0), (2, 0)]), 2, None, false);
        assert!(!r.tick(1.0, false));
        r.settle(&slots(&[(2, 0), (1, 0)]), 2, None, false);
        assert_eq!((r.pose(1).y.round(), r.pose(2).y.round()), (-78.0, 78.0));
        assert!(r.tick(5.0, false) && r.tick(5.1, false));
        assert!(r.pose(1).y > -40.0);
        assert!(r.tick(5.5, false), "it is drawn at rest once");
        assert!(!r.tick(5.5, false));
        assert_eq!(r.pose(1), Pose::default());
    }

    #[test]
    fn a_row_sent_on_before_it_is_there_doesnt_jump() {
        let mut r = RowMotion::default();
        r.settle(&slots(&[(1, 0), (2, 0), (3, 0)]), 1, None, false);
        r.settle(&slots(&[(2, 0), (1, 0), (3, 0)]), 1, None, false);
        r.tick(5.0, false);
        r.tick(5.08, false);
        let (at, speed) = r.glides[&1].at(5.08);
        assert!(at.1 < -10.0 && speed.1 > 100.0);
        r.settle(&slots(&[(2, 0), (3, 0), (1, 0)]), 1, None, false);
        // A place further down, seen from there it is as much further up
        assert!((r.pose(1).y - (at.1 - ROW_STEP)).abs() < 0.01);
        assert_eq!(r.glides[&1].speed, speed);
    }

    #[test]
    fn a_new_singer_comes_in_once_the_name_is_chosen() {
        let mut r = RowMotion::default();
        r.settle(&slots(&[(1, 0)]), 1, None, false);
        assert_eq!(r.pose(1), Pose::default(), "the song's own are there");
        r.settle(&slots(&[(1, 0), (2, 0)]), 1, None, false);
        assert!(!r.tick(5.0, true) && !r.tick(6.0, true));
        assert_eq!((r.pose(2).x, r.pose(2).shown), (ARRIVE_X, 0.0));
        assert!(r.tick(7.0, false) && r.tick(7.15, false));
        let p = r.pose(2);
        assert!(p.shown > 0.5 && p.x < 15.0 && p.bars > 1.0 && p.bars < 3.0);
        assert!(r.tick(7.9, false), "it is drawn at rest once");
        assert!(!r.tick(7.9, false));
        assert_eq!(r.pose(2), Pose::default());
    }

    #[test]
    fn a_dragged_row_lands_under_the_pointer() {
        let mut s = slots(&[(1, 0), (2, 0), (3, 1)]);
        let mut r = RowMotion::default();
        r.settle(&s, 2, None, false);
        r.press(1, (30.0, 30.0), 2);
        assert!(!r.drag_by((3.0, 0.0)) && r.placed(&s, 2).is_none());
        assert!(r.drag_by((0.0, 90.0)));
        s = r.placed(&s, 2).unwrap();
        assert_eq!(order(&s), [(2, 0), (1, 0), (3, 1)]);
        r.settle(&s, 2, Some(1), false);
        // Over the other part, above its row
        r.drag_by((640.0, 0.0));
        s = r.placed(&s, 2).unwrap();
        assert_eq!(order(&s), [(2, 0), (1, 1), (3, 1)]);
        r.settle(&s, 2, Some(1), false);
        assert!(r.placed(&s, 2).is_none());
        assert!(r.let_go(2, false) && r.skip_press);
        r.settle(&s, 2, None, false);
        let p = r.pose(1);
        assert_eq!((p.x.round(), p.y.round(), p.lift.round()), (10.0, 0.0, 1.0));
        r.tick(9.0, false);
        assert!(r.tick(9.7, false), "it is drawn at rest once");
        assert!(!r.tick(9.7, false));
        assert_eq!(r.pose(1), Pose::default());
    }
}
