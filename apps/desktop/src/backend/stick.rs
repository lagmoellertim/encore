//! A pad's left stick moves the focus with the trackpad's look (`trackpad.rs`), made for something that springs back:
//! most of its way tilts the focused item around, a push to the edge steps, and holding it there keeps stepping.

use std::time::{Duration, Instant};

/// Nearer to the middle than this is a stick at rest: worn ones don't quite come back.
const DEAD_ZONE: f32 = 0.15;
/// It steps this far out, where the item leans all the way...
const EDGE: f32 = 0.8;
/// ...and is held until it is back here.
const BACK: f32 = 0.65;
/// Thumbs don't push straight: this many degrees off straight across or straight up and down still is, further off it
/// goes diagonally...
const STRAIGHT_DEG: f32 = 28.0;
/// ...and a held one has to go this much further off to turn.
const TURN_DEG: f32 = 9.0;
/// A held stick steps again after this...
pub const REPEAT_DELAY: Duration = Duration::from_millis(320);
/// ...and then this often.
pub const REPEAT_EVERY: Duration = Duration::from_millis(110);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickStep {
    /// To the right, and down.
    pub to: [i32; 2],
    /// It is pushed rather up or down than across.
    pub upright: bool,
    /// The stick is still held from the step before.
    pub repeat: bool,
}

#[derive(Debug, Default)]
pub struct Stick {
    /// To the right and down, -1 to 1.
    at: [f32; 2],
    /// The way it is pushed, and when it steps again.
    held: Option<([i32; 2], Instant)>,
}

impl Stick {
    /// Pads report across (0) and down (1) one by one.
    pub fn moved(&mut self, axis: usize, value: f32) {
        self.at[axis] = value;
    }

    /// The step to make now.
    pub fn tick(&mut self, now: Instant) -> Option<StickStep> {
        let [x, y] = self.at;
        let needed = if self.held.is_some() { BACK } else { EDGE };
        if x.hypot(y) < needed {
            self.held = None;
            return None;
        }
        // 0 across, 90 up or down
        let angle = y.abs().atan2(x.abs()).to_degrees();
        let turn = |straight: bool| match self.held {
            Some(_) if straight => TURN_DEG,
            Some(_) => -TURN_DEG,
            None => 0.0,
        };
        let was = self.held.map(|(way, _)| way);
        let across = angle < STRAIGHT_DEG + turn(matches!(was, Some([_, 0])));
        let along = angle > 90.0 - STRAIGHT_DEG - turn(matches!(was, Some([0, _])));
        let to = [
            if along { 0 } else { x.signum() as i32 },
            if across { 0 } else { y.signum() as i32 },
        ];
        let (repeat, wait) = match self.held {
            Some((way, next)) if way == to => {
                if now < next {
                    return None;
                }
                (true, REPEAT_EVERY)
            }
            _ => (false, REPEAT_DELAY),
        };
        self.held = Some((to, now + wait));
        Some(StickStep {
            to,
            upright: angle > 45.0,
            repeat,
        })
    }

    /// How far it is on its way to a step to the right and down, -1 to 1. None at rest.
    pub fn nudge(&self) -> Option<[f32; 2]> {
        let pushed = self.at[0].hypot(self.at[1]);
        if pushed < DEAD_ZONE {
            return None;
        }
        let lean = ((pushed - DEAD_ZONE) / (EDGE - DEAD_ZONE)).min(1.0);
        Some(self.at.map(|v| v / pushed * lean))
    }
}

/// Nearer to the middle than this the right stick doesn't scroll.
const SCROLL_FROM: f32 = 0.25;
/// Rows a second, barely pushed and all the way.
const SCROLL_SPEED: [f32; 2] = [4.0, 16.0];

/// A pad's right stick scrolls row by row, faster the further it is pushed.
#[derive(Debug, Default)]
pub struct ScrollStick {
    /// Down, -1 to 1.
    at: f32,
    /// The way of the last row, down or up, and when that was.
    last: Option<(bool, Instant)>,
}

impl ScrollStick {
    pub fn moved(&mut self, value: f32) {
        self.at = value;
    }

    /// The row to go on now: whether down, and whether the stick is still held from the row before.
    pub fn tick(&mut self, now: Instant) -> Option<(bool, bool)> {
        let pushed = self.at.abs();
        if pushed < SCROLL_FROM {
            self.last = None;
            return None;
        }
        let down = self.at > 0.0;
        let held = self.last.filter(|(way, _)| *way == down);
        if let Some((_, at)) = held {
            let k = (pushed - SCROLL_FROM) / (1.0 - SCROLL_FROM);
            let speed = SCROLL_SPEED[0] + (SCROLL_SPEED[1] - SCROLL_SPEED[0]) * k;
            if now.duration_since(at).as_secs_f32() < 1.0 / speed {
                return None;
            }
        }
        self.last = Some((down, now));
        Some((down, held.is_some()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: [i32; 2] = [1, 0];
    const DOWN: [i32; 2] = [0, 1];

    /// Holds the stick there for `ms`, read every 4 ms from `t` on. Returns the steps and when they came.
    fn hold(s: &mut Stick, t: &mut Instant, at: [f32; 2], ms: u64) -> Vec<(u64, StickStep)> {
        s.moved(0, at[0]);
        s.moved(1, at[1]);
        let mut steps = Vec::new();
        for i in 0..ms / 4 {
            steps.extend(s.tick(*t).map(|step| (i * 4, step)));
            *t += Duration::from_millis(4);
        }
        steps
    }

    fn ways(steps: &[(u64, StickStep)]) -> Vec<[i32; 2]> {
        steps.iter().map(|(_, s)| s.to).collect()
    }

    #[test]
    fn the_right_stick_scrolls_faster_the_further_it_is_pushed() {
        let rows = |at: f32| {
            let (mut s, t) = (ScrollStick::default(), Instant::now());
            s.moved(at);
            let ticks = (0..250u64).filter_map(|i| s.tick(t + Duration::from_millis(i * 4)));
            ticks.collect::<Vec<_>>()
        };
        assert!(rows(0.2).is_empty());
        let (slow, fast) = (rows(0.3), rows(-1.0));
        assert!((4..=6).contains(&slow.len()), "{}", slow.len());
        assert!((14..=17).contains(&fast.len()), "{}", fast.len());
        assert_eq!((slow[0], slow[1]), ((true, false), (true, true)));
        assert_eq!(fast[0], (false, false));
    }

    #[test]
    fn it_only_tilts_until_it_is_at_the_edge() {
        let (mut s, mut t) = (Stick::default(), Instant::now());
        for at in [[0.75, 0.0], [0.5, 0.5], [0.0, 0.75], [-0.6, -0.4]] {
            assert!(hold(&mut s, &mut t, at, 500).is_empty());
            let [x, y] = s.nudge().unwrap();
            assert!(x.hypot(y) > 0.8, "and leans nearly all the way: {x} {y}");
        }
    }

    #[test]
    fn a_push_steps_once_and_springs_back() {
        let (mut s, mut t) = (Stick::default(), Instant::now());
        let steps = hold(&mut s, &mut t, [0.9, 0.1], 200);
        assert_eq!(ways(&steps), [RIGHT]);
        assert!(!steps[0].1.repeat);
        // Past the middle on its way back
        assert!(hold(&mut s, &mut t, [-0.3, 0.0], 40).is_empty());
        assert!(hold(&mut s, &mut t, [0.0, 0.0], 500).is_empty());
        assert_eq!(ways(&hold(&mut s, &mut t, [0.0, 0.9], 100)), [DOWN]);
    }

    #[test]
    fn it_repeats_until_it_leaves_the_edge() {
        let (mut s, mut t) = (Stick::default(), Instant::now());
        let steps = hold(&mut s, &mut t, [1.0, 0.0], 600);
        let times: Vec<_> = steps.iter().map(|(ms, _)| *ms).collect();
        assert_eq!(times, [0, 320, 432, 544]);
        assert!(steps[1..].iter().all(|(_, s)| s.repeat && s.to == RIGHT));
        // A thumb that shakes at the edge doesn't push anew
        assert!(hold(&mut s, &mut t, [0.7, 0.0], 40).is_empty());
        assert!(hold(&mut s, &mut t, [0.6, 0.0], 500).is_empty());
        assert!(!hold(&mut s, &mut t, [0.9, 0.0], 40)[0].1.repeat);
    }

    #[test]
    fn a_crooked_push_goes_straight_and_a_slanted_one_diagonally() {
        let first = |x: f32, y: f32| {
            let (mut s, mut t) = (Stick::default(), Instant::now());
            hold(&mut s, &mut t, [x, y], 100)[0].1
        };
        assert_eq!(first(0.9, 0.4).to, RIGHT);
        assert_eq!(first(-0.35, 0.9).to, DOWN);
        assert_eq!(first(0.7, 0.7).to, [1, 1]);
        assert_eq!(first(-0.7, -0.55).to, [-1, -1]);
        assert!(!first(0.7, 0.55).upright && first(0.55, 0.7).upright);
    }

    #[test]
    fn a_roll_turns_only_once_it_is_clear() {
        let (mut s, mut t) = (Stick::default(), Instant::now());
        assert_eq!(ways(&hold(&mut s, &mut t, [0.95, 0.1], 100)), [RIGHT]);
        assert!(hold(&mut s, &mut t, [0.8, 0.5], 100).is_empty(), "32° off");
        let turned = hold(&mut s, &mut t, [0.7, 0.7], 100);
        assert_eq!(ways(&turned), [[1, 1]]);
        assert!(!turned[0].1.repeat, "a turn is a new push");
        assert!(hold(&mut s, &mut t, [0.87, 0.5], 100).is_empty(), "30° off");
        assert_eq!(ways(&hold(&mut s, &mut t, [0.0, 0.95], 100)), [DOWN]);
        // Thrown to the other side
        assert_eq!(ways(&hold(&mut s, &mut t, [0.0, -1.0], 100)), [[0, -1]]);
    }

    #[test]
    fn it_leans_all_the_way_as_it_steps() {
        let nudge = |x: f32, y: f32| {
            let at = [x, y];
            Stick { at, held: None }.nudge()
        };
        assert_eq!(nudge(0.1, -0.1), None, "at rest");
        assert_eq!(nudge(1.0, 0.0), Some([1.0, 0.0]));
        assert!(nudge(EDGE, 0.0).unwrap()[0] > 0.99);
        let half = nudge(0.0, -0.5).unwrap();
        assert!(half[0] == 0.0 && (-0.6..-0.5).contains(&half[1]));
        // Square corners, which some pads reach
        let [x, y] = nudge(1.0, 1.0).unwrap();
        assert!((x.hypot(y) - 1.0).abs() < 1e-5);
    }
}
