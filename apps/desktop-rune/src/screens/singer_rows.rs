//! How the singer rows of Get Ready move (GetReadyView.tsx): a row that changes its place glides there, a picked up row
//! is raised, and the mouse drags a row by a copy under the pointer while a gap shows where it lands.
use crate::design::stage::stage_w;
use crate::screens::results::bezier;
use encore_core::GetReadySlot;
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

const GLIDE_S: f64 = 0.2;
const DROP_S: f64 = 0.32;
const LIFT_S: f64 = 0.18;
/// How far the pointer moves before a press is a drag.
const DRAG_FROM: f32 = 6.0;

/// A row away from its rest: moved by (`x`, `y`) stage px, and `lift` of the way up from the list (0 to 1).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub lift: f32,
}

/// An animation starts with the first frame that shows it.
type Since = Option<f64>;

#[derive(Debug, Clone)]
struct Glide {
    from: (f32, f32),
    since: Since,
    /// Let go of by the mouse: it comes down as it arrives.
    dropped: bool,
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
            if let Some(was) = self.places.get(mic).filter(|w| *w != at) {
                if !still
                    && !self
                        .glides
                        .get(mic)
                        .is_some_and(|g| g.dropped && g.since.is_none())
                {
                    self.glides.insert(
                        *mic,
                        Glide {
                            from: spot(*was, parts),
                            since: None,
                            dropped: false,
                        },
                    );
                }
            }
        }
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

    /// The clock moves on. True while something moves.
    pub fn tick(&mut self, now: f64) -> bool {
        self.now = now;
        self.glides.retain(|_, g| {
            now - *g.since.get_or_insert(now) < if g.dropped { DROP_S } else { GLIDE_S }
        });
        self.lifts
            .retain(|_, l| now - *l.1.get_or_insert(now) < LIFT_S);
        !self.glides.is_empty() || !self.lifts.is_empty()
    }

    pub fn pose(&self, mic: u32, parts: usize) -> Pose {
        let mut p = Pose {
            lift: if self.held == Some(mic) { 1.0 } else { 0.0 },
            ..Pose::default()
        };
        if let Some((up, since)) = self.lifts.get(&mic) {
            let k = bezier(progress(self.now, *since, LIFT_S), [0.2, 0.8, 0.2, 1.0]);
            p.lift = if *up { k } else { 1.0 - k };
        }
        if let (Some(g), Some(at)) = (self.glides.get(&mic), self.places.get(&mic)) {
            let k = if g.dropped {
                bezier(progress(self.now, g.since, DROP_S), [0.22, 1.0, 0.36, 1.0])
            } else {
                bezier(progress(self.now, g.since, GLIDE_S), [0.2, 0.8, 0.2, 1.0])
            };
            let to = spot(*at, parts);
            (p.x, p.y) = ((g.from.0 - to.0) * (1.0 - k), (g.from.1 - to.1) * (1.0 - k));
            if g.dropped {
                p.lift = 1.0 - k;
            }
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
    pub fn let_go(&mut self, still: bool) -> bool {
        let Some(d) = self.drag.take().filter(|d| d.active) else {
            return false;
        };
        self.skip_press = true;
        if !still {
            let from = (d.start.0 + d.by.0, d.start.1 + d.by.1);
            self.glides.insert(
                d.mic,
                Glide {
                    from,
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
        assert!(!r.tick(1.0));
        r.settle(&slots(&[(2, 0), (1, 0)]), 2, None, false);
        assert_eq!(
            (r.pose(1, 2).y.round(), r.pose(2, 2).y.round()),
            (-78.0, 78.0)
        );
        assert!(r.tick(5.0) && r.tick(5.1));
        assert!(r.pose(1, 2).y > -40.0);
        assert!(!r.tick(5.3));
        assert_eq!(r.pose(1, 2), Pose::default());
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
        assert!(r.let_go(false) && r.skip_press);
        r.settle(&s, 2, None, false);
        let p = r.pose(1, 2);
        assert_eq!((p.x.round(), p.y.round(), p.lift.round()), (10.0, 0.0, 1.0));
        r.tick(9.0);
        assert!(!r.tick(9.4));
        assert_eq!(r.pose(1, 2), Pose::default());
    }
}
