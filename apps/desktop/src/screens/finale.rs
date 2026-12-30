//! What the singing screen celebrates with: confetti after the last note, and the sparkles of a Perfect line. Everything
//! is a pure function of the time since it started and a seed, so nothing is kept per piece.

use crate::design::stage::{stage_h, stage_w, StageMetrics};
use crate::design::tokens::{hex, hexa, mic_color, with_alpha};
use crate::screens::moves::{at, mix};
use rune::{canvas, el, Color, El, LineCap, Shape};
use std::f32::consts::TAU;

/// A piece of confetti: paper that is shot up from a lower corner, slows down in the air and flutters to the ground.
struct Piece {
    shape: Paper,
    color: Color,
    /// Where it starts, and how fast (design px, and per second).
    from: (f32, f32),
    speed: (f32, f32),
    delay: f32,
    size: (f32, f32),
    /// How fast it sinks once the shot is spent.
    sink: f32,
    /// How far it swings to the sides, how often, and where in the swing it starts.
    sway: (f32, f32, f32),
    /// Its turn on the screen, and how it tumbles over itself: where it starts (radians) and how fast.
    turn: (f32, f32),
    tumble: (f32, f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Paper {
    Sheet,
    Disc,
    Ribbon,
}

/// `Math.random` with a seed (xorshift).
pub struct Rand(pub u32);

impl Rand {
    pub fn next(&mut self) -> f32 {
        self.0 = if self.0 == 0 { 0x9E37_79B9 } else { self.0 };
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Pieces out of each corner.
const PER_CORNER: usize = 85;
/// The colors of the paper, always all of them, whoever sang.
const PAPERS: [&str; 7] = ["red", "orange", "yellow", "green", "cyan", "purple", "pink"];
/// How much the air slows a piece, per second.
const DRAG: f32 = 2.3;
/// The last piece is on the ground by then, or has faded.
pub const FINALE_S: f64 = 6.0;
const FADE_S: f32 = 0.8;
/// A step of playback longer than this is a seek, not singing.
const MAX_STEP_MS: f64 = 1500.0;

/// Playback just went past the last note while playing (not by a seek, not backwards).
pub fn crossed(prev_ms: f64, now_ms: f64, end_ms: Option<f64>) -> bool {
    end_ms.is_some_and(|end| prev_ms < end && now_ms >= end && now_ms - prev_ms < MAX_STEP_MS)
}

fn throw(seed: u32) -> Vec<Piece> {
    let mut r = Rand(seed);
    let (w, h) = (stage_w(), stage_h());
    let palette = PAPERS.map(mic_color);
    let mut out = Vec::new();
    for (corner, inward) in [(-10.0, 1.0), (w + 10.0, -1.0)] {
        for i in 0..PER_CORNER {
            let mut within = |lo: f32, hi: f32| lo + r.next() * (hi - lo);
            let shape = match i % 17 {
                0 => Paper::Ribbon,
                1..=4 => Paper::Disc,
                _ => Paper::Sheet,
            };
            let size = match shape {
                Paper::Sheet => (within(11.0, 17.0), within(18.0, 28.0)),
                Paper::Disc => (within(13.0, 18.0), 0.0),
                Paper::Ribbon => (within(4.0, 5.0), within(56.0, 84.0)),
            };
            // Up to 76 degrees steep, the fast ones reach the top
            let angle = within(38.0, 76.0).to_radians();
            let speed = within(0.42, 1.0) * h * 3.1;
            out.push(Piece {
                shape,
                color: palette[(within(0.0, 1.0) * palette.len() as f32) as usize % palette.len()],
                from: (corner, h * within(0.92, 1.02)),
                speed: (inward * angle.cos() * speed, -angle.sin() * speed),
                delay: within(0.0, 0.28),
                size,
                sink: within(190.0, 330.0),
                sway: (within(14.0, 46.0), within(2.0, 3.8), within(0.0, TAU)),
                turn: (within(0.0, TAU), within(-1.6, 1.6)),
                tumble: (within(0.0, TAU), within(4.0, 9.5)),
            });
        }
    }
    out
}

impl Piece {
    /// Where it is `t` seconds after it was shot.
    fn at(&self, t: f32) -> (f32, f32) {
        let spent = 1.0 - (-DRAG * t).exp();
        let (swing, often, phase) = self.sway;
        (
            // It only swings once it is slow
            self.from.0 + self.speed.0 / DRAG * spent + swing * spent * (often * t + phase).sin(),
            self.from.1 + self.sink * t + (self.speed.1 - self.sink) / DRAG * spent,
        )
    }

    fn draw(&self, m: StageMetrics, stage: Shape, t: f32, opacity: f32) -> Shape {
        let (x, y) = self.at(t);
        let face = (self.tumble.0 + self.tumble.1 * t).cos();
        // The back of the paper is in the shade
        let shade = if face < 0.0 { 0.3 } else { 0.0 };
        let color = with_alpha(mix(self.color, hex("#14110F"), shade), opacity);
        let (s, c) = (self.turn.0 + self.turn.1 * t).sin_cos();
        let place = |u: f32, v: f32| (m.px(x + u * c - v * s), m.px(y + u * s + v * c));
        // Seen from the edge there is still a sliver of it
        let flat = face.abs().max(0.12);
        let outline = |points: &mut dyn Iterator<Item = (f32, f32)>| {
            let mut d = String::new();
            for (i, (u, v)) in points.enumerate() {
                let (px, py) = place(u, v);
                d += &format!("{}{px:.2} {py:.2}", if i == 0 { 'M' } else { 'L' });
            }
            d
        };
        match self.shape {
            Paper::Sheet => {
                let (a, b) = (self.size.0 / 2.0, self.size.1 / 2.0 * flat);
                let corners = [(-a, -b), (a, -b), (a, b), (-a, b)];
                stage.fill_svg(&(outline(&mut corners.into_iter()) + "Z"), color)
            }
            Paper::Disc => {
                let a = self.size.0 / 2.0;
                let mut round = (0..16).map(|i| {
                    let (s, c) = (i as f32 / 16.0 * TAU).sin_cos();
                    (a * c, a * flat * s)
                });
                stage.fill_svg(&(outline(&mut round) + "Z"), color)
            }
            Paper::Ribbon => {
                let mut curl = (0..=40).map(|i| {
                    let k = i as f32 / 40.0;
                    let wave = (k * 1.6 * TAU + self.tumble.0 + self.tumble.1 * 0.7 * t).sin();
                    (wave * 8.0, (k - 0.5) * self.size.1)
                });
                stage.stroke_svg(
                    &outline(&mut curl),
                    m.px(self.size.0),
                    LineCap::Round,
                    with_alpha(self.color, opacity),
                )
            }
        }
    }
}

/// The four-point star of the clip-path, `size` across and turned.
fn star(cx: f32, cy: f32, size: f32, turn_deg: f32) -> String {
    let (s, c) = turn_deg.to_radians().sin_cos();
    let mut d = String::new();
    for (i, (x, y)) in [
        (50, 0),
        (61, 39),
        (100, 50),
        (61, 61),
        (50, 100),
        (39, 61),
        (0, 50),
        (39, 39),
    ]
    .into_iter()
    .enumerate()
    {
        let (x, y) = (
            (x as f32 / 100.0 - 0.5) * size,
            (y as f32 / 100.0 - 0.5) * size,
        );
        d += &format!(
            "{}{:.2} {:.2}",
            if i == 0 { 'M' } else { 'L' },
            cx + x * c - y * s,
            cy + x * s + y * c
        );
    }
    d + "Z"
}

/// The finale's confetti over the whole stage, `s` seconds after the last note.
pub fn confetti(m: StageMetrics, s: f64, seed: u32) -> El {
    let (w, h) = (m.px(stage_w()), m.px(stage_h()));
    let left = ((FINALE_S - s) as f32 / FADE_S).clamp(0.0, 1.0);
    let mut air = Shape::new().view_box(w, h);
    for piece in throw(seed) {
        let t = s as f32 - piece.delay;
        if t > 0.0 && piece.at(t).1 < stage_h() + 60.0 {
            air = piece.draw(m, air, t, left);
        }
    }
    el().absolute(0.0, 0.0)
        .size(w, h)
        .clip_rounded(0.0)
        .inert()
        .child(canvas(air).size(w, h).absolute(0.0, 0.0))
}

/// How long the card's sparkles take, the latest one included.
pub const CARD_S: f64 = 1.02;

/// Ten sparkles out of a score pill (`w` × `h` window points) for a Perfect line with its golden notes sung through.
pub fn card_sparkles(m: StageMetrics, w: f32, h: f32, s: f64, seed: u32) -> El {
    let pad = m.px(70.0);
    let mut r = Rand(seed);
    let mut shape = Shape::new().view_box(w + 2.0 * pad, h + 2.0 * pad);
    for i in 0..10 {
        let (x, y) = ((0.1 + 0.8 * r.next()) * w, (0.2 + 0.6 * r.next()) * h);
        let angle = i as f32 / 10.0 * std::f32::consts::TAU + r.next() * 0.6;
        let dist = m.px(24.0 + r.next() * 30.0);
        let (duration, delay) = (0.55 + r.next() * 0.35, r.next() * 0.12);
        if s as f32 >= delay + duration {
            continue;
        }
        let e = at(s as f32, delay, duration, [0.2, 0.7, 0.3, 1.0]);
        let d = star(
            pad + x + angle.cos() * dist * e,
            pad + y + angle.sin() * dist * 0.8 * e,
            m.px(11.0) * (0.3 + 0.7 * e),
            90.0 * e,
        );
        shape = shape.fill_svg(&d, hexa("#ffe7a0", 1.0 - e));
    }
    canvas(shape)
        .size(w + 2.0 * pad, h + 2.0 * pad)
        .absolute(-pad, -pad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_finale_starts_only_by_singing_past_the_end() {
        assert!(crossed(990.0, 1006.0, Some(1000.0)));
        assert!(!crossed(1006.0, 1022.0, Some(1000.0)));
        assert!(!crossed(200.0, 5000.0, Some(1000.0)));
        assert!(!crossed(1100.0, 900.0, Some(1000.0)));
        assert!(!crossed(990.0, 1006.0, None));
    }

    #[test]
    fn the_confetti_rises_over_the_whole_stage_and_comes_down() {
        let all = throw(7);
        assert_eq!(all.len(), 2 * PER_CORNER);
        for paper in PAPERS.map(mic_color) {
            let of_it = all.iter().filter(|p| p.color == paper).count();
            assert!(of_it > 10, "only {of_it} of a color");
        }
        let (w, h) = (stage_w(), stage_h());
        let top = |p: &Piece| (0..60).map(|i| p.at(i as f32 / 20.0).1).fold(h, f32::min);
        assert!(all.iter().any(|p| top(p) < h * 0.2), "some reach the top");
        for side in [0.0..w / 3.0, w / 3.0..w * 2.0 / 3.0, w * 2.0 / 3.0..w] {
            let there = all.iter().filter(|p| side.contains(&p.at(1.5).0));
            assert!(there.count() > 20, "at {side:?}");
        }
        // They sink at the end, none hangs in the air
        assert!(all.iter().all(|p| p.at(4.0).1 > p.at(3.0).1 + 100.0));
    }
}
