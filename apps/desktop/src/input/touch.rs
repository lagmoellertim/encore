//! The thumb on a pad's trackpad or left stick, as the screen follows it, like a TV remote's: the focused item leans the
//! way the thumb is heading, and the trackpad's click pushes it in. Any other input stands it up again.

use super::Direction;

/// How fast the screen follows the thumb: most of the way in about 35 ms, quick enough to feel attached to it.
const FOLLOW_S: f32 = 0.018;
/// How far a bump goes, of the way toward a step, and how long it pushes.
const BUMP: f32 = 0.5;
const BUMP_S: f64 = 0.07;
/// No D-pad pushes longer: its release got lost.
const BUMP_HELD_S: f64 = 5.0;
/// Nearer than this it is there.
const THERE: f32 = 0.004;

/// Where the thumb is heading: -1 to 1 toward the next step along x and y, and 0 to 1 whether it rests on the
/// trackpad or pushes the stick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Thumb {
    pub x: f32,
    pub y: f32,
    pub rest: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Touch {
    held: bool,
    /// How long a bump still pushes.
    bump: f64,
    to: Thumb,
    at: Thumb,
}

impl Touch {
    /// The trackpad's click is held down.
    pub fn held(&self) -> bool {
        self.held
    }

    /// Where the screen has the thumb.
    pub fn thumb(&self) -> Thumb {
        self.at
    }

    /// A swipe moved the focus, and its travel starts over: the item that has it now starts upright. A stick is still
    /// pushed, so there it leans on.
    pub fn swiped(&mut self) {
        for t in [&mut self.to, &mut self.at] {
            (t.x, t.y) = (0.0, 0.0);
        }
    }

    /// The thumb rests there, or (`touching` false) has lifted.
    pub fn nudged(&mut self, x: f32, y: f32, touching: bool) {
        self.bump = 0.0;
        if touching {
            // The trackpad is quiet while its click is down, so a release got lost
            self.held = false;
            self.to = Thumb { x, y, rest: 1.0 };
        } else {
            self.to = Thumb::default();
        }
    }

    /// The trackpad's click went down or up. Tells whether that was a whole click.
    pub fn clicked(&mut self, down: bool) -> bool {
        let whole = self.held && !down;
        self.held = down;
        whole
    }

    /// The thumb, or the mouse that stands in for it, goes. Tells whether it was there.
    pub fn lifted(&mut self) -> bool {
        std::mem::take(&mut self.to).rest > 0.0
    }

    /// A key or the D-pad pushed where nothing comes. The D-pad pushes for as long as it is `held`.
    pub fn bump(&mut self, way: Direction, held: bool) {
        let (x, y) = match way {
            Direction::Left => (-BUMP, 0.0),
            Direction::Right => (BUMP, 0.0),
            Direction::Up => (0.0, -BUMP),
            Direction::Down => (0.0, BUMP),
        };
        self.to = Thumb { x, y, rest: 0.0 };
        self.bump = if held { BUMP_HELD_S } else { BUMP_S };
    }

    /// Something ran into its end and swings back, `x` of the way it can stretch.
    pub fn swing(&mut self, x: f32) {
        self.to = Thumb {
            x,
            ..Thumb::default()
        };
        self.bump = BUMP_S;
    }

    /// The D-pad was let go.
    pub fn let_go(&mut self) {
        self.bump = self.bump.min(BUMP_S);
    }

    /// Something pushes now, rather than swinging back.
    pub fn pushes(&self) -> bool {
        self.to != Thumb::default()
    }

    pub fn bumps(&self) -> bool {
        self.bump > 0.0
    }

    /// Something else is in use.
    pub fn end(&mut self) {
        self.bump = 0.0;
        self.held = false;
        self.to = Thumb::default();
    }

    /// Follows the thumb for `dt` seconds. True while it hasn't caught up.
    pub fn follow(&mut self, dt: f64) -> bool {
        if self.bump > 0.0 {
            self.bump -= dt;
            if self.bump <= 0.0 {
                self.to = Thumb::default();
            }
        }
        if self.at == self.to {
            return self.bump > 0.0;
        }
        let k = 1.0 - (-dt as f32 / FOLLOW_S).exp();
        let ease = |at: &mut f32, to: f32| *at += (to - *at) * k;
        ease(&mut self.at.x, self.to.x);
        ease(&mut self.at.y, self.to.y);
        ease(&mut self.at.rest, self.to.rest);
        let left = [
            self.to.x - self.at.x,
            self.to.y - self.at.y,
            self.to.rest - self.at.rest,
        ];
        if left.iter().all(|d| d.abs() < THERE) {
            self.at = self.to;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_follows_the_thumb_and_comes_back_when_it_lifts() {
        let mut t = Touch::default();
        assert!(!t.follow(0.016));
        t.nudged(0.8, -0.4, true);
        assert!(t.follow(0.016));
        let first = t.thumb();
        assert!(first.x > 0.2 && first.x < 0.8 && first.y < 0.0);
        for _ in 0..30 {
            t.follow(0.016);
        }
        let there = Thumb {
            x: 0.8,
            y: -0.4,
            rest: 1.0,
        };
        assert_eq!(t.thumb(), there);
        assert!(!t.follow(0.016), "nothing moves once it is there");
        t.nudged(0.0, 0.0, false);
        for _ in 0..30 {
            t.follow(0.016);
        }
        assert_eq!(t.thumb(), Thumb::default());
    }

    #[test]
    fn a_bump_swings_back_by_itself() {
        let mut t = Touch::default();
        t.bump(Direction::Right, false);
        let way: Vec<_> = (0..60).map(|_| (t.follow(0.016), t.thumb())).collect();
        let most = way.iter().map(|(_, at)| at.x).fold(0.0, f32::max);
        assert!((0.35..=BUMP).contains(&most), "{most}");
        assert!(way.iter().all(|(_, at)| at.rest == 0.0), "no light");
        assert_eq!(way[59], (false, Thumb::default()));
        // A held one stays until it is let go
        t.bump(Direction::Left, true);
        for _ in 0..60 {
            t.follow(0.016);
        }
        assert_eq!(t.thumb().x, -BUMP);
        t.let_go();
        for _ in 0..60 {
            t.follow(0.016);
        }
        assert_eq!(t.thumb(), Thumb::default());
    }

    #[test]
    fn a_swipe_starts_upright() {
        let mut t = Touch::default();
        t.nudged(1.0, 1.0, true);
        t.follow(1.0);
        t.swiped();
        assert_eq!((t.thumb().x, t.thumb().y), (0.0, 0.0));
        assert_eq!(t.thumb().rest, 1.0, "the thumb is still down");
    }

    #[test]
    fn only_a_whole_click_counts() {
        let mut t = Touch::default();
        assert!(!t.clicked(false), "a release alone");
        assert!(!t.clicked(true) && t.held());
        assert!(t.clicked(false) && !t.held());
        t.clicked(true);
        t.end();
        assert!(!t.clicked(false), "another input came between");
        t.clicked(true);
        t.nudged(0.0, 0.0, true);
        assert!(!t.held(), "a lost release");
    }
}
