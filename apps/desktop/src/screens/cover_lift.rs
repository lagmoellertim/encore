//! The song that has the focus on the shelf, as on a TV. Its cover rises toward the player over a deep shadow, and one
//! ring glides from cover to cover and moves with the one it is around. Under a thumb on a pad's trackpad or left stick
//! it slides and tilts the way that is heading (the side under the thumb sinks) with a sheen across it, and the
//! trackpad's click pushes it in. The mouse does the same as a thumb. A cover that was left settles back. Px at 1920×1080.

use crate::design::motion::{Start, EASE_OUT};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{self, hexa, R_M};
use crate::input::{Thumb, Touch};
use rune::{el, Color, Easing, El, Shadow};

/// How far out of the shelf's slots a cover and its ring reach, leaning all the way: the shelf cuts off beyond that.
pub const ROOM: f32 = 32.0;

const LIFT: f32 = 1.07;
const PUSHED: f32 = 0.96;
/// How far it slides under a thumb, all the way toward the next step.
const LEAN_REACH: f32 = 12.0;
const TILT_DEG: f32 = 12.0;
const PERSPECTIVE: f32 = 800.0;
/// The text under a cover steps down out of its way.
const TEXT_DOWN: f32 = 12.0;
/// The ring, and its gap to the cover.
const RING: (f32, f32) = (4.0, 5.0);

const RISE_S: f64 = 0.5;
const PUSH_S: f64 = 0.06;
const GLIDE_S: f64 = 0.3;
/// To a cover further away than this (the next row's start, another page) the ring doesn't glide: it would streak across.
const GLIDE_REACH: f32 = 500.0;
const UPRIGHT_S: f64 = 0.35;
/// A stick is still pushed as the next cover rises: it leans over this fast.
const LEAN_S: f64 = 0.12;
/// Up past its place, and back to it.
const SPRINGY: Easing = Easing::cubic(0.18, 0.89, 0.32, 1.12);
const PUSH: Easing = Easing::cubic(0.3, 0.0, 0.6, 1.0);
const GLIDE: Easing = Easing::cubic(0.2, 0.9, 0.3, 1.04);

/// A place in the shelf's content: left and top.
type Place = [f32; 2];

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// A number on its way to another.
#[derive(Debug)]
struct Tween {
    from: f32,
    to: f32,
    secs: f64,
    curve: Easing,
    start: Start,
}

impl Tween {
    fn new(from: f32, to: f32, secs: f64, curve: Easing) -> Self {
        Self {
            from,
            to,
            secs,
            curve,
            start: Start::default(),
        }
    }

    fn at(&self, now: f64) -> f32 {
        mix(
            self.from,
            self.to,
            eased(&self.start, now, self.secs, self.curve),
        )
    }

    fn turn_to(&mut self, to: f32, secs: f64, curve: Easing, now: f64) {
        if self.to != to {
            *self = Self::new(self.at(now), to, secs, curve);
        }
    }

    fn moves(&self, now: f64) -> bool {
        self.from != self.to && !over(&self.start, now, self.secs)
    }
}

/// Whether it has moved for `secs`. The clock runs on here too: a cover scrolled out of sight isn't drawn.
fn over(start: &Start, now: f64, secs: f64) -> bool {
    start.age(now);
    start.over(now, secs)
}

fn eased(start: &Start, now: f64, secs: f64, curve: Easing) -> f32 {
    curve.eval((start.age(now) / secs).clamp(0.0, 1.0) as f32)
}

/// How something lies on the shelf.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// 0 in its slot, 1 risen.
    rise: f32,
    /// 1 pushed in by a click.
    push: f32,
    thumb: Thumb,
}

impl Pose {
    pub fn scale(&self) -> f32 {
        mix(mix(1.0, LIFT, self.rise), PUSHED, self.push)
    }

    /// How dark the click makes the cover.
    pub fn brightness(&self) -> f32 {
        1.0 - 0.18 * self.push.clamp(0.0, 1.0)
    }

    /// Slides, tilts and scales `e`.
    fn put(&self, m: StageMetrics, e: El) -> El {
        let k = self.scale();
        let Thumb { x, y, .. } = self.thumb;
        let tilt = TILT_DEG.to_radians();
        e.scale(k)
            .offset(m.px(x * LEAN_REACH), m.px(y * LEAN_REACH))
            // The tilt comes before the scale, so the eye is that much further away
            .perspective(m.px(PERSPECTIVE) * k)
            .rotate_y(x * tilt)
            .rotate_x(-y * tilt)
    }

    /// The text under the cover.
    pub fn text(&self, m: StageMetrics, text: El) -> El {
        text.offset(0.0, m.px(TEXT_DOWN * self.rise))
    }

    /// `cover`, `size` px wide and high, on the ground that fills the gap to its ring, so no neighbour shows through.
    pub fn cover(&self, m: StageMetrics, cover: El, size: f32) -> El {
        let up = self.rise.clamp(0.0, 1.0);
        let push = self.push.clamp(0.0, 1.0);
        let gap = RING.1 * up;
        let wide = size + 2.0 * gap;
        let ground = el()
            .size(m.px(wide), m.px(wide))
            .radius(m.px(R_M + gap))
            .fill(tokens::ink())
            .box_shadow(Shadow {
                y: m.px(mix(26.0, 2.0, push)),
                blur: m.px(mix(38.0, 4.0, push)),
                spread: m.px(mix(-12.0, -2.0, push) - gap),
                color: hexa("#000000", mix(0.85, 0.6, push) * up),
                ..Shadow::default()
            })
            .absolute(m.px(-gap), m.px(-gap));
        let mut lifted = el().size(m.px(size), m.px(size)).child(ground).child(cover);
        let Thumb { x, y, rest } = self.thumb;
        if rest > 0.0 {
            // On the side that rises toward the player
            lifted = lifted.child(sheen(m, size, [0.5 - x * 0.6, -y * 0.4], rest));
        }
        self.put(m, lifted)
    }
}

/// A broad, soft light around `at` (0 to 1) of a cover.
fn sheen(m: StageMetrics, size: f32, at: [f32; 2], strength: f32) -> El {
    let white = |a: f32| hexa("#ffffff", a * strength);
    el().size(m.px(size), m.px(size))
        .radius(m.px(R_M))
        .radial_gradient(
            at,
            [m.px(size * 1.2), m.px(size * 0.9)],
            [
                (0.0, white(0.22)),
                (0.5, white(0.05)),
                (0.75, white(0.0)),
                (1.0, white(0.0)),
            ],
        )
        .absolute(0.0, 0.0)
}

/// The ring on its way from the cover it was around, leaning as it did there.
#[derive(Debug)]
struct Glide {
    from: Place,
    lean: [f32; 2],
    start: Start,
}

/// The cover that is up, with the ring.
#[derive(Debug)]
struct Up {
    song: String,
    place: Place,
    rise: Tween,
    ring_rise: Tween,
    push: Tween,
    /// Since when it leans over to the thumb, if it doesn't yet.
    lean: Option<Start>,
    glide: Option<Glide>,
}

impl Up {
    /// Rises from `from` (1: it is up).
    fn new(song: &str, place: Place, from: f32) -> Self {
        let rise = || Tween::new(from, 1.0, RISE_S, SPRINGY);
        Self {
            song: song.into(),
            place,
            rise: rise(),
            ring_rise: rise(),
            push: Tween::new(0.0, 0.0, RISE_S, SPRINGY),
            lean: None,
            glide: None,
        }
    }

    fn pose(&self, thumb: Thumb, now: f64) -> Pose {
        let over = |start| eased(start, now, LEAN_S, EASE_OUT);
        let lean = self.lean.as_ref().map_or(1.0, over);
        Pose {
            rise: self.rise.at(now),
            push: self.push.at(now),
            thumb: Thumb {
                x: thumb.x * lean,
                y: thumb.y * lean,
                rest: thumb.rest,
            },
        }
    }

    /// Where the ring is, and how it lies.
    fn ring(&self, thumb: Thumb, now: f64) -> (Place, Pose) {
        let mut pose = self.pose(thumb, now);
        pose.rise = self.ring_rise.at(now);
        let Some(g) = &self.glide else {
            return (self.place, pose);
        };
        let k = eased(&g.start, now, GLIDE_S, GLIDE);
        pose.thumb.x = mix(g.lean[0], thumb.x, k);
        pose.thumb.y = mix(g.lean[1], thumb.y, k);
        let at = std::array::from_fn(|i| mix(g.from[i], self.place[i], k));
        (at, pose)
    }
}

/// A cover on its way back into its slot.
#[derive(Debug)]
struct Down {
    song: String,
    from: Pose,
    start: Start,
}

impl Down {
    fn pose(&self, now: f64) -> Pose {
        let back = 1.0 - eased(&self.start, now, RISE_S, SPRINGY);
        let lean = 1.0 - eased(&self.start, now, UPRIGHT_S, EASE_OUT);
        Pose {
            rise: self.from.rise * back,
            push: self.from.push * back,
            thumb: Thumb {
                x: self.from.thumb.x * lean,
                y: self.from.thumb.y * lean,
                rest: self.from.thumb.rest * lean,
            },
        }
    }
}

#[derive(Debug, Default)]
pub struct CoverLift {
    /// The shelf the songs are on, and its order.
    shelf: [String; 2],
    up: Option<Up>,
    down: Vec<Down>,
    /// The thumb as last drawn.
    thumb: Thumb,
}

impl CoverLift {
    /// Follows the focus, on the song `focused` in its place on the shelf, and the thumb while the shelf
    /// `listens` to it, with nothing over it. True while something moves.
    pub fn follow(
        &mut self,
        touch: &Touch,
        listens: bool,
        shelf: [&str; 2],
        focused: Option<(&str, Place)>,
        now: f64,
        still: bool,
    ) -> bool {
        if still || self.shelf != shelf {
            // Another shelf comes in with its cover up
            self.shelf = shelf.map(str::to_string);
            self.down.clear();
            self.up = focused.map(|(song, place)| Up::new(song, place, 1.0));
            self.thumb = if still || !listens {
                Thumb::default()
            } else {
                touch.thumb()
            };
            return false;
        }
        match (&mut self.up, focused) {
            // The focus stayed, and the song there is a new one: it came in, or got its own id
            (Some(up), Some((song, place))) if up.place == place => {
                if up.song != song {
                    up.song = song.to_string();
                }
            }
            (Some(up), Some((song, place))) if up.song == song => up.place = place,
            (None, None) => {}
            _ => {
                let left = self.up.take();
                self.up = focused.map(|(song, place)| self.raise(song, place, left.as_ref(), now));
                if let Some(left) = left {
                    self.down.push(Down {
                        from: left.pose(self.thumb, now),
                        song: left.song,
                        start: Start::default(),
                    });
                }
            }
        }
        let mut stands_up = false;
        if listens {
            self.thumb = touch.thumb();
        } else if self.thumb != Thumb::default() {
            let Thumb { x, y, rest } = self.thumb;
            self.thumb = Thumb {
                x: x * 0.75,
                y: y * 0.75,
                rest: rest * 0.75,
            };
            if x.abs().max(y.abs()).max(rest) < 0.01 {
                self.thumb = Thumb::default();
            }
            stands_up = true;
        }
        self.down.retain(|d| !over(&d.start, now, RISE_S));
        let mut moves = stands_up || !self.down.is_empty();
        if let Some(up) = &mut self.up {
            if touch.held() && listens {
                up.push.turn_to(1.0, PUSH_S, PUSH, now);
            } else {
                up.push.turn_to(0.0, RISE_S, SPRINGY, now);
            }
            up.glide.take_if(|g| over(&g.start, now, GLIDE_S));
            up.lean.take_if(|start| over(start, now, LEAN_S));
            moves |= up.glide.is_some() || up.lean.is_some();
            for tween in [&up.rise, &up.ring_rise, &up.push] {
                moves |= tween.moves(now);
            }
        }
        moves
    }

    fn raise(&mut self, song: &str, place: Place, left: Option<&Up>, now: f64) -> Up {
        // It may still be on its way down
        let from = self
            .down
            .iter()
            .position(|d| d.song == song)
            .map_or(0.0, |i| self.down.swap_remove(i).pose(now).rise);
        let mut up = Up::new(song, place, from);
        up.lean = Some(Start::default());
        let ring = left.map(|l| l.ring(self.thumb, now));
        let near = |from: &Place| (place[0] - from[0]).hypot(place[1] - from[1]) <= GLIDE_REACH;
        if let Some((from, pose)) = ring.filter(|(from, _)| near(from)) {
            up.ring_rise = Tween::new(pose.rise, 1.0, RISE_S, SPRINGY);
            up.glide = Some(Glide {
                from,
                lean: [pose.thumb.x, pose.thumb.y],
                start: Start::default(),
            });
        }
        up
    }

    /// How a song's cover lies. `None` for one in its slot.
    pub fn pose(&self, song: &str, now: f64) -> Option<Pose> {
        match &self.up {
            Some(up) if up.song == song => Some(up.pose(self.thumb, now)),
            _ => self
                .down
                .iter()
                .find(|d| d.song == song)
                .map(|d| d.pose(now)),
        }
    }

    /// Covers that are out of their slots lie over the others, the focused one over those.
    pub fn order(&self, song: &str) -> i16 {
        if self.up.as_ref().is_some_and(|u| u.song == song) {
            2
        } else {
            self.down.iter().any(|d| d.song == song).into()
        }
    }

    /// The ring, `size` px inside, for the tile of the song that is up.
    pub fn ring(
        &self,
        m: StageMetrics,
        song: &str,
        size: f32,
        color: Color,
        now: f64,
    ) -> Option<El> {
        let up = self.up.as_ref().filter(|u| u.song == song)?;
        let ([x, y], pose) = up.ring(self.thumb, now);
        let (width, gap) = (m.px(RING.0), m.px(RING.1));
        let ring = el()
            .size(m.px(size), m.px(size))
            .radius(m.px(R_M))
            .outline(width, gap, color)
            .test_id(format!("focus-ring:{}", width + gap))
            .absolute(m.px(x - up.place[0]), m.px(y - up.place[1]));
        Some(pose.put(m, ring))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 60.0;
    const SHELF: [&str; 2] = ["All songs", "Relevance"];

    /// The shelf with a hand on the trackpad.
    #[derive(Default)]
    struct Hand {
        touch: Touch,
        lift: CoverLift,
        now: f64,
    }

    impl Hand {
        fn frame(&mut self, song: &str, x: f32) -> bool {
            self.now += DT;
            let eases = self.touch.follow(DT);
            let moves = self.lift.follow(
                &self.touch,
                true,
                SHELF,
                Some((song, [x, 0.0])),
                self.now,
                false,
            );
            eases || moves
        }

        fn rest(&mut self, song: &str, x: f32) {
            for _ in 0..120 {
                if !self.frame(song, x) {
                    return;
                }
            }
            panic!("it never rests");
        }

        fn pose(&self, song: &str) -> Pose {
            self.lift.pose(song, self.now).unwrap()
        }

        fn ring(&self) -> Option<(Place, Pose)> {
            let up = self.lift.up.as_ref()?;
            Some(up.ring(self.lift.thumb, self.now))
        }
    }

    #[test]
    fn the_focused_cover_rises_and_the_one_it_left_settles() {
        let mut h = Hand::default();
        h.frame("a", 0.0);
        assert_eq!(h.pose("a").scale(), LIFT, "the shelf comes in with it up");
        assert_eq!(h.lift.order("a"), 2);

        h.frame("b", 100.0);
        h.frame("b", 100.0);
        assert!(h.pose("b").scale() < LIFT && h.pose("a").scale() > 1.0);
        assert_eq!([h.lift.order("a"), h.lift.order("b")], [1, 2]);
        h.rest("b", 100.0);
        assert_eq!(h.lift.pose("a", h.now), None);
        assert_eq!(h.pose("b").scale(), LIFT);
    }

    #[test]
    fn the_ring_glides_from_where_it_leaned() {
        let mut h = Hand::default();
        h.touch.nudged(0.9, 0.0, true);
        h.rest("a", 0.0);
        let (_, before) = h.ring().unwrap();
        assert_eq!(before.thumb.x, 0.9);
        h.touch.swiped();
        h.frame("b", 100.0);
        let (at, pose) = h.ring().unwrap();
        assert!(at[0] < 20.0, "it is still at the first cover: {at:?}");
        assert!(pose.thumb.x > 0.7, "and leans as it did there");
        assert_eq!(pose.scale(), LIFT, "and stays up");
        assert_eq!(h.pose("b").thumb.x, 0.0, "the new cover starts upright");
        h.rest("b", 100.0);
        assert_eq!(h.ring().unwrap().0, [100.0, 0.0]);
    }

    #[test]
    fn a_held_stick_never_leans_the_ring_further_than_it_is_pushed() {
        let mut h = Hand::default();
        h.touch.nudged(1.0, 0.0, true);
        h.rest("s0", 0.0);
        // It steps on and on, and each cover leans as the one before
        for i in 1..6 {
            let (song, x) = (format!("s{i}"), 100.0 * i as f32);
            h.frame(&song, x);
            assert!(h.pose(&song).thumb.x < 0.5, "it starts upright");
            for _ in 0..7 {
                h.frame(&song, x);
                let (_, ring) = h.ring().unwrap();
                assert!((0.95..1.05).contains(&ring.thumb.x), "{ring:?}");
            }
            assert!(h.pose(&song).thumb.x > 0.9);
        }
    }

    #[test]
    fn a_click_pushes_in_at_once_and_springs_back() {
        let mut h = Hand::default();
        h.rest("a", 0.0);
        h.touch.clicked(true);
        for _ in 0..6 {
            h.frame("a", 0.0);
        }
        let held = h.pose("a");
        assert!((held.scale() - PUSHED).abs() < 1e-4, "{}", held.scale());
        assert!(held.brightness() < 0.83);
        assert!(h.touch.clicked(false));
        let mut highest = 0.0f32;
        for _ in 0..60 {
            h.frame("a", 0.0);
            highest = highest.max(h.pose("a").scale());
        }
        assert!(highest > LIFT, "it springs up past its place: {highest}");
        assert_eq!(h.pose("a").scale(), LIFT);
    }

    #[test]
    fn a_far_jump_and_another_shelf_dont_send_the_ring_across() {
        let mut h = Hand::default();
        h.rest("a", 0.0);
        h.frame("z", 1080.0);
        let (at, pose) = h.ring().unwrap();
        assert_eq!(at, [1080.0, 0.0]);
        assert!(pose.scale() < LIFT, "it rises with its cover");
        h.rest("z", 1080.0);

        let new = ["New", "Relevance"];
        let on = Some(("n", [0.0; 2]));
        assert!(!h.lift.follow(&h.touch, true, new, on, h.now, false));
        assert_eq!(h.ring().unwrap().0, [0.0, 0.0]);
        assert_eq!(h.pose("n").scale(), LIFT);
        assert_eq!(h.lift.pose("z", h.now), None);
    }

    #[test]
    fn a_new_song_under_the_focus_takes_the_place_as_it_is() {
        let mut h = Hand::default();
        h.rest("pending", 0.0);
        assert!(!h.frame("song", 0.0));
        assert_eq!(h.pose("song").scale(), LIFT);
        // Another order, the same song: it is simply there
        assert!(!h.frame("song", 300.0));
        assert_eq!(h.ring().unwrap().0, [300.0, 0.0]);
    }

    #[test]
    fn other_input_stands_it_up_and_reduced_motion_keeps_it_still() {
        let mut h = Hand::default();
        h.touch.nudged(1.0, 0.0, true);
        h.rest("a", 0.0);
        h.touch.end();
        h.frame("a", 0.0);
        let x = h.pose("a").thumb.x;
        assert!(x > 0.3 && x < 1.0, "not at once: {x}");
        h.rest("a", 0.0);
        assert_eq!(h.pose("a").thumb, Thumb::default());
        assert_eq!(h.pose("a").scale(), LIFT);

        h.touch.nudged(1.0, 1.0, true);
        h.frame("a", 0.0);
        let next = Some(("b", [100.0, 0.0]));
        assert!(!h.lift.follow(&h.touch, true, SHELF, next, h.now, true));
        assert_eq!(h.lift.pose("a", h.now), None);
        let pose = h.pose("b");
        assert_eq!((pose.scale(), pose.thumb), (LIFT, Thumb::default()));
        assert_eq!(h.ring().unwrap().0, [100.0, 0.0]);
    }
}
