//! A pad's trackpad as the touch surface of a TV remote: each of the two on a Steam Controller, the touchpad of a
//! PlayStation pad. The gamepad thread (`gamepad.rs`) feeds it and sends on what it makes of the finger.

use crate::backend::gamepad::{PadButton, PadFamily};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Finger travel, as a share of the trackpad's width or height, that moves the focus one step.
const TRACKPAD_STEP: f32 = 0.30;
/// The finger's speed is averaged over about this long, so one jittery report doesn't count.
const TRACKPAD_VELOCITY_SMOOTHING_S: f32 = 0.05;
/// A swipe within this many degrees of straight across or straight up and down moves straight;
/// further off, it moves diagonally.
const TRACKPAD_STRAIGHT_DEG: f32 = 20.0;
/// A finger slower than this (steps a second) only rests on the trackpad.
const TRACKPAD_REST_ROWS_PER_S: f32 = 0.5;
/// A finger that stood still this long before lifting was placed, not flicked.
const TRACKPAD_FLING_MAX_PAUSE: Duration = Duration::from_millis(60);
/// A flick a little off straight coasts straight: its slower axis must reach this share of the
/// faster one to count.
const TRACKPAD_DRIFT: f32 = 0.5;
/// A flick faster than this (steps a second) keeps moving after the finger lifts...
const TRACKPAD_FLING_MIN_ROWS_PER_S: f32 = 3.0;
/// ...starting at no more than this...
const TRACKPAD_FLING_MAX_ROWS_PER_S: f32 = 10.0;
/// ...losing speed by a factor e every this many seconds...
const TRACKPAD_FLING_DECAY_S: f32 = 0.3;
/// ...until it's slower than this.
const TRACKPAD_FLING_STOP_ROWS_PER_S: f32 = 3.0;

/// Steps to move the focus, of the trackpad or the left stick. `dx` is positive to the right, `dy` down; both are non-zero on a diagonal,
/// which lists that go one way only take the way it mostly goes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PadSwipeEvent {
    pub dx: i32,
    pub dy: i32,
    /// It goes rather up or down than across.
    pub upright: bool,
    /// It is the left stick, or the D-pad held diagonally...
    pub stick: bool,
    /// ...still held from the step before.
    pub repeat: bool,
    pub family: PadFamily,
}

/// Where a thumb resting on the trackpad is heading: how far along x and y it is toward the next
/// step, -1 to 1, so the focused item can lean that way. `touching` false lets it go back.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PadNudgeEvent {
    pub x: f32,
    pub y: f32,
    pub touching: bool,
    /// It is the left stick, and how far that is pushed.
    pub stick: bool,
}

/// A thumb that slides a value on the trackpad: how far it went to the right since the last one, as a share of the pad's
/// width. `touching` false: it lifted.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PadSlideEvent {
    pub dx: f32,
    pub touching: bool,
    /// As it lifted: how fast it went, in widths a second. 0 for a thumb that had come to rest.
    pub speed: f32,
    pub family: PadFamily,
}

/// Turns a finger on a trackpad into focus steps, the way a TV remote's touch surface does:
/// swipes step in any direction and a flick coasts on; a click anywhere selects.
#[derive(Default)]
pub struct Trackpad {
    /// The finger's last position (x left to right, y top to bottom, both 0 to 1) and when it
    /// got there.
    finger: Option<([f32; 2], Instant)>,
    /// Steps travelled along x and y that don't make a whole step yet.
    carry: [f32; 2],
    /// The finger's speed in steps a second along x and y, smoothed.
    velocity: [f32; 2],
    /// After a flick: its speed along x and y, and when it last moved.
    fling: Option<([f32; 2], Instant)>,
    /// What the held click sent, so its release matches.
    clicked: Option<PadButton>,
    /// The last step, and the travel along x and y that made it.
    last: ([i32; 2], [f32; 2]),
    /// Along x and y: the way in which nothing comes after the focused item, 0 for none.
    ends: [i32; 2],
}

impl Trackpad {
    /// A finger report: `down` while it touches, `pos` where. Returns the steps to move now.
    pub fn touch(&mut self, down: bool, pos: [f32; 2], now: Instant) -> [i32; 2] {
        match (down, self.finger) {
            (true, None) => {
                // A new touch stops a coasting flick, like a hand on a spinning wheel.
                self.fling = None;
                self.finger = Some((pos, now));
                self.carry = [0.0; 2];
                self.velocity = [0.0; 2];
                self.last = Default::default();
                self.went_on();
                [0, 0]
            }
            (true, Some((last, last_t))) => {
                self.finger = Some((pos, now));
                if self.clicked.is_some() {
                    // A pressing finger is clicking, not swiping.
                    return [0, 0];
                }
                let steps = [
                    (pos[0] - last[0]) / TRACKPAD_STEP,
                    (pos[1] - last[1]) / TRACKPAD_STEP,
                ];
                let dt = now.duration_since(last_t).as_secs_f32();
                if dt > 0.0 {
                    let weight = dt / (dt + TRACKPAD_VELOCITY_SMOOTHING_S);
                    for (velocity, step) in self.velocity.iter_mut().zip(steps) {
                        *velocity += (step / dt - *velocity) * weight;
                    }
                }
                let heading = self.velocity;
                self.take(steps, heading)
            }
            (false, Some((_, last_t))) => {
                self.finger = None;
                let paused = now.duration_since(last_t) > TRACKPAD_FLING_MAX_PAUSE;
                // A flick a little off straight coasts straight, like a swipe.
                let mut speed = self.velocity;
                for axis in 0..2 {
                    if speed[axis].abs() < TRACKPAD_DRIFT * speed[1 - axis].abs() {
                        speed[axis] = 0.0;
                    }
                }
                let magnitude = speed[0].hypot(speed[1]);
                if !paused && self.clicked.is_none() && magnitude >= TRACKPAD_FLING_MIN_ROWS_PER_S {
                    let scale = (TRACKPAD_FLING_MAX_ROWS_PER_S / magnitude).min(1.0);
                    self.fling = Some(([speed[0] * scale, speed[1] * scale], now));
                }
                [0, 0]
            }
            (false, None) => [0, 0],
        }
    }

    /// Advances a flick to `now`. Returns the steps to move now.
    pub fn tick(&mut self, now: Instant) -> [i32; 2] {
        let Some((speed, last)) = self.fling else {
            return [0, 0];
        };
        let dt = now.duration_since(last).as_secs_f32();
        let moved = self.take([speed[0] * dt, speed[1] * dt], speed);
        let decay = (-dt / TRACKPAD_FLING_DECAY_S).exp();
        let slower = [speed[0] * decay, speed[1] * decay];
        self.fling =
            (slower[0].hypot(slower[1]) >= TRACKPAD_FLING_STOP_ROWS_PER_S).then_some((slower, now));
        moved
    }

    /// How far a resting thumb is toward the next step along x and y, -1 to 1. None while no
    /// finger rests on the pad, or while it clicks.
    pub fn nudge(&self) -> Option<[f32; 2]> {
        if self.finger.is_none() || self.clicked.is_some() {
            return None;
        }
        Some([
            self.carry[0].clamp(-1.0, 1.0),
            self.carry[1].clamp(-1.0, 1.0),
        ])
    }

    /// The last step went nowhere: nothing comes after the focused item. It stays leaned over that way, as if the step
    /// was still to come, until the thumb goes elsewhere or anew. A flick ends there.
    pub fn went_nowhere(&mut self) {
        self.fling = None;
        let (step, travel) = self.last;
        for axis in 0..2 {
            if step[axis] != 0 {
                self.ends[axis] = step[axis];
            }
            self.carry[axis] += travel[axis];
        }
        self.last = Default::default();
        self.lean_at_most();
    }

    /// The focus moved, or may move again: there may be something every way.
    pub fn went_on(&mut self) {
        self.ends = [0; 2];
    }

    /// All the way toward a step is the most it leans. Each way for itself, or leaning on one would hold back the other.
    fn lean_at_most(&mut self) {
        self.carry = self.carry.map(|c| c.clamp(-1.0, 1.0));
    }

    /// Whether the finger is going somewhere, rather than resting.
    pub fn moves(&self) -> bool {
        self.velocity[0].hypot(self.velocity[1]) > TRACKPAD_REST_ROWS_PER_S
    }

    /// The finger is at `pos` and slides a value: it makes no steps, and leans nothing.
    pub fn slide(&mut self, pos: [f32; 2], now: Instant) {
        let before = self.finger.replace((pos, now));
        self.fling = None;
        self.carry = [0.0; 2];
        self.last = Default::default();
        let Some((from, at)) = before else {
            self.velocity = [0.0; 2];
            return;
        };
        let dt = now.duration_since(at).as_secs_f32();
        if dt > 0.0 {
            let weight = dt / (dt + TRACKPAD_VELOCITY_SMOOTHING_S);
            for axis in 0..2 {
                let speed = (pos[axis] - from[axis]) / dt;
                self.velocity[axis] += (speed - self.velocity[axis]) * weight;
            }
        }
    }

    /// The finger that slid a value lifts. Returns how fast it still went to the right.
    pub fn slide_off(&mut self, now: Instant) -> f32 {
        let moving = self
            .finger
            .is_some_and(|(_, at)| now.duration_since(at) <= TRACKPAD_FLING_MAX_PAUSE);
        let speed = if moving { self.velocity[0] } else { 0.0 };
        self.lift();
        speed
    }

    /// The finger lifts without a flick.
    pub fn lift(&mut self) {
        self.finger = None;
        self.velocity = [0.0; 2];
    }

    /// Whether the last step went rather up or down than across.
    pub fn upright(&self) -> bool {
        let [x, y] = self.last.1;
        y.abs() > x.abs()
    }

    /// Its click is held down.
    pub fn clicking(&self) -> bool {
        self.clicked.is_some()
    }

    /// The trackpad's click went down or up. Returns the button to press or release.
    pub fn click(&mut self, pressed: bool) -> Option<(PadButton, bool)> {
        if !pressed {
            return self.clicked.take().map(|button| (button, false));
        }
        if self.clicked.is_some() {
            return None;
        }
        self.fling = None;
        self.carry = [0.0; 2];
        self.velocity = [0.0; 2];
        self.last = Default::default();
        self.clicked = Some(PadButton::TouchpadClick);
        Some((PadButton::TouchpadClick, true))
    }

    /// Adds travel and returns the step it makes, as on a TV remote: once the thumb has travelled
    /// a step's distance in any direction, the focus moves one item the way it's `heading` (its
    /// speed along x and y): straight when that's within TRACKPAD_STRAIGHT_DEG of an axis,
    /// diagonally otherwise. Then the travel starts over, as the newly focused item starts
    /// upright; only a report that covers more than a step carries the rest on. Where nothing comes
    /// after the focused item, it doesn't step.
    fn take(&mut self, steps: [f32; 2], heading: [f32; 2]) -> [i32; 2] {
        self.carry[0] += steps[0];
        self.carry[1] += steps[1];
        let mut moved = [0, 0];
        loop {
            let ends = self.ends;
            let open = |axis: usize| {
                let c = self.carry[axis];
                if c * ends[axis] as f32 > 0.0 {
                    0.0
                } else {
                    c
                }
            };
            let travel = open(0).hypot(open(1));
            if travel < 1.0 {
                break;
            }
            // Which way: where the thumb is heading, or where it has gone if it's still.
            let [hx, hy] = if heading[0].hypot(heading[1]) > f32::EPSILON {
                heading
            } else {
                self.carry
            };
            let angle = hy.abs().atan2(hx.abs()).to_degrees(); // 0 across, 90 up and down
            let step = [
                if angle <= 90.0 - TRACKPAD_STRAIGHT_DEG {
                    hx.signum()
                } else {
                    0.0
                },
                if angle >= TRACKPAD_STRAIGHT_DEG {
                    hy.signum()
                } else {
                    0.0
                },
            ];
            let step: [i32; 2] = std::array::from_fn(|axis| match step[axis] as i32 {
                way if way == ends[axis] => 0,
                way => way,
            });
            if step == [0, 0] {
                break;
            }
            moved[0] += step[0];
            moved[1] += step[1];
            let rest = (travel - 1.0) / travel;
            self.last = (step, self.carry.map(|c| c * (1.0 - rest)));
            self.carry = self.carry.map(|c| c * rest);
        }
        self.lean_at_most();
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    /// Moves a finger from `from` to `to` over `ms_total`, in 4 ms reports. Returns the steps.
    fn swipe(
        pad: &mut Trackpad,
        start: Instant,
        from: [f32; 2],
        to: [f32; 2],
        ms_total: u64,
    ) -> [i32; 2] {
        let mut sum = pad.touch(true, from, start);
        let reports = ms_total / 4;
        for i in 1..=reports {
            let f = i as f32 / reports as f32;
            let pos = [
                from[0] + (to[0] - from[0]) * f,
                from[1] + (to[1] - from[1]) * f,
            ];
            let [dx, dy] = pad.touch(true, pos, ms(start, i * 4));
            sum = [sum[0] + dx, sum[1] + dy];
        }
        sum
    }

    /// Runs a flick for `ms_total` after `start`, in 4 ms ticks. Returns the steps.
    fn coast(pad: &mut Trackpad, start: Instant, ms_total: u64) -> [i32; 2] {
        (1..=ms_total / 4).fold([0, 0], |sum, i| {
            let [dx, dy] = pad.tick(ms(start, i * 4));
            [sum[0] + dx, sum[1] + dy]
        })
    }

    /// A position on the trackpad `n` steps from `from`, so the tests follow TRACKPAD_STEP.
    fn steps_from(from: f32, n: f32) -> f32 {
        from + n * TRACKPAD_STEP
    }

    #[test]
    fn test_trackpad_slow_swipe_steps_per_stretch_and_stops_on_lift() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        // 2.5 steps down, slowly: two whole steps, the rest carried.
        let end = steps_from(0.05, 2.5);
        assert_eq!(swipe(&mut pad, t, [0.5, 0.05], [0.5, end], 1000), [0, 2]);
        // Held still, then lifted: no flick.
        assert_eq!(pad.touch(false, [0.5, end], ms(t, 1200)), [0, 0]);
        assert_eq!(coast(&mut pad, ms(t, 1200), 1000), [0, 0]);
    }

    #[test]
    fn test_trackpad_swipes_step_in_every_direction() {
        let t = Instant::now();
        let mut pad = Trackpad::default();
        let up = steps_from(0.95, -2.5);
        assert_eq!(swipe(&mut pad, t, [0.5, 0.95], [0.5, up], 1000), [0, -2]);
        let mut pad = Trackpad::default();
        let right = steps_from(0.1, 2.5);
        assert_eq!(swipe(&mut pad, t, [0.1, 0.5], [right, 0.5], 1000), [2, 0]);
        let mut pad = Trackpad::default();
        let left = steps_from(0.9, -2.5);
        assert_eq!(swipe(&mut pad, t, [0.9, 0.5], [left, 0.5], 1000), [-2, 0]);
    }

    #[test]
    fn test_trackpad_swipe_a_little_off_straight_stays_straight() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        // Right with some drift down (about 16°): only right.
        let right = steps_from(0.1, 2.5);
        let drift = steps_from(0.4, 0.7);
        assert_eq!(swipe(&mut pad, t, [0.1, 0.4], [right, drift], 1000), [2, 0]);
    }

    #[test]
    fn test_trackpad_diagonal_swipe_steps_diagonally() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        let d = steps_from(0.1, 1.2);
        assert_eq!(swipe(&mut pad, t, [0.1, 0.1], [d, d], 1000), [1, 1]);
        let mut pad = Trackpad::default();
        assert_eq!(
            swipe(&mut pad, t, [0.9, 0.1], [steps_from(0.9, -1.2), d], 1000),
            [-1, 1]
        );
        // About 35° off across is still diagonal.
        let mut pad = Trackpad::default();
        let (x, y) = (steps_from(0.1, 1.6), steps_from(0.3, 1.1));
        assert_eq!(swipe(&mut pad, t, [0.1, 0.3], [x, y], 1000), [1, 1]);
    }

    #[test]
    fn test_trackpad_swipe_can_turn_a_corner() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        let x = steps_from(0.1, 1.5);
        let right = swipe(&mut pad, t, [0.1, 0.1], [x, 0.1], 1000);
        let mut down = [0, 0];
        for i in 1..=250u64 {
            let y = steps_from(0.1, 2.5 * i as f32 / 250.0);
            let [dx, dy] = pad.touch(true, [x, y], ms(t, 1000 + i * 4));
            down = [down[0] + dx, down[1] + dy];
        }
        assert_eq!(right, [1, 0]);
        assert_eq!(down, [0, 2]);
    }

    #[test]
    fn test_trackpad_a_sliding_thumb_keeps_its_speed_unless_it_rested() {
        let t = Instant::now();
        let slid = |rest: u64| {
            let mut pad = Trackpad::default();
            for i in 0..=50u64 {
                pad.slide([0.2 + 0.008 * i as f32, 0.5], ms(t, i * 4));
            }
            assert_eq!(pad.nudge(), Some([0.0, 0.0]), "it leans nothing");
            pad.slide_off(ms(t, 200 + rest))
        };
        assert!((1.8..2.1).contains(&slid(4)), "{}", slid(4));
        assert_eq!(slid(100), 0.0);
    }

    #[test]
    fn test_trackpad_a_trembling_thumb_rests_and_a_slow_swipe_moves() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        pad.touch(true, [0.5, 0.5], t);
        for i in 1..=200u64 {
            let x = 0.5 + if i % 2 == 0 { 0.001 } else { 0.0 };
            pad.touch(true, [x, 0.5], ms(t, i * 4));
            assert!(!pad.moves(), "after {i}");
        }
        let mut pad = Trackpad::default();
        swipe(&mut pad, t, [0.2, 0.5], [steps_from(0.2, 0.9), 0.5], 900);
        assert!(pad.moves());
    }

    #[test]
    fn test_trackpad_leans_on_where_nothing_comes_after() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        let far = steps_from(0.05, 1.05);
        assert_eq!(swipe(&mut pad, t, [0.05, 0.5], [far, 0.5], 400), [1, 0]);
        pad.went_nowhere();
        assert_eq!(pad.nudge(), Some([1.0, 0.0]));
        // On and on: it neither steps again nor lets go
        for i in 1..=100u64 {
            let x = steps_from(far, 1.8 * i as f32 / 100.0);
            assert_eq!(pad.touch(true, [x, 0.5], ms(t, 400 + i * 4)), [0, 0]);
            assert_eq!(pad.nudge(), Some([1.0, 0.0]));
        }
        // Back: it follows at once, and steps the other way
        let end = steps_from(far, 1.8);
        pad.touch(true, [steps_from(end, -0.5), 0.5], ms(t, 1000));
        let [x, _] = pad.nudge().unwrap();
        assert!((x - 0.5).abs() < 0.01, "{x}");
        let back = [steps_from(end, -2.1), 0.5];
        assert_eq!(pad.touch(true, back, ms(t, 1400)), [-1, 0]);
    }

    #[test]
    fn test_trackpad_turns_away_from_an_end_and_tries_anew() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        let far = steps_from(0.05, 1.05);
        swipe(&mut pad, t, [0.05, 0.1], [far, 0.1], 400);
        pad.went_nowhere();
        // Down from there takes a whole step's way, too
        let mut down = [0, 0];
        for i in 1..=100u64 {
            let y = steps_from(0.1, 1.05 * i as f32 / 100.0);
            let [dx, dy] = pad.touch(true, [far, y], ms(t, 400 + i * 4));
            down = [down[0] + dx, down[1] + dy];
            assert!(i > 90 || down == [0, 0], "after {i}");
        }
        assert_eq!(down, [0, 1]);
        // A new touch tries again: songs may have come in
        pad.touch(false, [far, 0.5], ms(t, 1000));
        let again = swipe(&mut pad, ms(t, 2000), [0.05, 0.5], [far, 0.5], 400);
        assert_eq!(again, [1, 0]);
    }

    #[test]
    fn test_trackpad_flick_ends_where_nothing_comes_after() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        let end = steps_from(0.1, 2.5);
        swipe(&mut pad, t, [0.1, 0.5], [end, 0.5], 80);
        pad.touch(false, [end, 0.5], ms(t, 84));
        assert!(pad.fling.is_some());
        pad.went_nowhere();
        assert_eq!(coast(&mut pad, ms(t, 84), 1000), [0, 0]);
    }

    #[test]
    fn test_trackpad_flick_coasts_and_slows_to_a_stop() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        let end = steps_from(0.1, 2.5);
        assert_eq!(swipe(&mut pad, t, [0.5, 0.1], [0.5, end], 80), [0, 2]);
        assert_eq!(pad.touch(false, [0.5, end], ms(t, 84)), [0, 0]);
        let after = coast(&mut pad, ms(t, 84), 3000);
        // Starts at the 10 steps/s cap and decays: about 14 × 0.3 s, less the stop threshold.
        assert_eq!(after[0], 0);
        assert!((1..=5).contains(&after[1]), "flick moved {after:?}");
        assert!(pad.fling.is_none());
        assert_eq!(coast(&mut pad, ms(t, 3100), 500), [0, 0]);
    }

    #[test]
    fn test_trackpad_sideways_flick_coasts_sideways() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        let end = steps_from(0.9, -2.5);
        swipe(&mut pad, t, [0.9, 0.5], [end, 0.5], 80);
        pad.touch(false, [end, 0.5], ms(t, 84));
        let after = coast(&mut pad, ms(t, 84), 3000);
        assert_eq!(after[1], 0);
        assert!(after[0] <= -1, "flick moved {after:?}");
    }

    #[test]
    fn test_trackpad_diagonal_flick_coasts_diagonally() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        let d = steps_from(0.1, 1.5);
        swipe(&mut pad, t, [0.1, 0.1], [d, d], 80);
        pad.touch(false, [d, d], ms(t, 84));
        let after = coast(&mut pad, ms(t, 84), 3000);
        assert!(after[0] >= 1 && after[1] >= 1, "flick moved {after:?}");
    }

    #[test]
    fn test_trackpad_touch_stops_a_flick() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        let end = steps_from(0.1, 2.5);
        swipe(&mut pad, t, [0.5, 0.1], [0.5, end], 80);
        pad.touch(false, [0.5, end], ms(t, 84));
        pad.tick(ms(t, 120));
        assert_eq!(pad.touch(true, [0.5, 0.5], ms(t, 124)), [0, 0]);
        assert!(pad.fling.is_none());
        assert_eq!(coast(&mut pad, ms(t, 124), 500), [0, 0]);
    }

    #[test]
    fn test_trackpad_nudge_follows_the_resting_thumb() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        assert_eq!(pad.nudge(), None);
        pad.touch(true, [0.5, 0.5], t);
        assert_eq!(pad.nudge(), Some([0.0, 0.0]));
        pad.touch(
            true,
            [steps_from(0.5, 0.5), steps_from(0.5, -0.3)],
            ms(t, 4),
        );
        let [x, y] = pad.nudge().unwrap();
        assert!(
            (x - 0.5).abs() < 0.01 && (y + 0.3).abs() < 0.01,
            "nudge {x}, {y}"
        );
        // Clicking or lifting lets the item go back.
        pad.click(true);
        assert_eq!(pad.nudge(), None);
        pad.click(false);
        pad.touch(false, [0.6, 0.44], ms(t, 200));
        assert_eq!(pad.nudge(), None);
    }

    #[test]
    fn test_trackpad_click_anywhere_is_one_click() {
        let t = Instant::now();
        for pos in [[0.5, 0.5], [0.5, 0.05], [0.95, 0.6], [0.05, 0.5]] {
            let mut pad = Trackpad::default();
            pad.touch(true, pos, t);
            let click = PadButton::TouchpadClick;
            assert_eq!(pad.click(true), Some((click, true)), "click at {pos:?}");
            // Held: no second press. Released: it lets go once.
            assert_eq!(pad.click(true), None);
            assert_eq!(pad.click(false), Some((click, false)));
            assert_eq!(pad.click(false), None);
        }
    }

    #[test]
    fn test_trackpad_finger_moving_while_clicked_does_not_swipe() {
        let mut pad = Trackpad::default();
        let t = Instant::now();
        pad.touch(true, [0.5, 0.5], t);
        pad.click(true);
        assert_eq!(
            swipe(&mut pad, ms(t, 4), [0.5, 0.5], [0.5, 0.9], 80),
            [0, 0]
        );
        pad.click(false);
        assert_eq!(pad.touch(false, [0.5, 0.9], ms(t, 90)), [0, 0]);
        assert!(pad.fling.is_none());
    }
}
