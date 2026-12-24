//! The singing screen's sparkles: a port of `finale.ts`, `FinaleSparkles.tsx`, `SingHud.tsx`'s gold pop and the hit
//! particles of `HighwayCanvas.tsx`. Everything is a pure function of the time since it started and a seed, so nothing
//! is kept per sparkle.

use crate::design::stage::{stage_h, stage_w, StageMetrics};
use crate::design::tokens::{hex, hexa, with_alpha};
use crate::screens::moves::at;
use rune::{canvas, el, Color, El, Shape};

/// Where a lane is (design px): x, y, w, h, now-line x.
#[derive(Clone, Copy)]
pub struct Lane {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub now_x: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Fly,
    Twinkle,
    Flash,
}

struct Spark {
    kind: Kind,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    delay: f32,
    duration: f32,
    size: f32,
    color: Color,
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

const BURST_PER_LANE: usize = 20;
const WAVE_PER_LANE: usize = 10;
const TWINKLES: usize = 24;
const MAX_LANES: usize = 3;
/// The last sparkle is over by then.
pub const FINALE_S: f64 = 2.0;
/// A step of playback longer than this is a seek, not singing.
const MAX_STEP_MS: f64 = 1500.0;

/// Playback just went past the last note while playing (not by a seek, not backwards).
pub fn crossed(prev_ms: f64, now_ms: f64, end_ms: Option<f64>) -> bool {
    end_ms.is_some_and(|end| prev_ms < end && now_ms >= end && now_ms - prev_ms < MAX_STEP_MS)
}

/// How lit the lane panel is, seconds after the finale started: up in 150 ms, held to half a second, out by 1.6 s.
pub fn glow(s: f64) -> f32 {
    let ms = s * 1000.0;
    if !(0.0..1600.0).contains(&ms) {
        0.0
    } else if ms < 150.0 {
        (1.0 - (1.0 - ms / 150.0).powi(2)) as f32
    } else if ms < 500.0 {
        1.0
    } else {
        let t = (ms - 500.0) / 1100.0;
        (1.0 - t * t * (3.0 - 2.0 * t)) as f32
    }
}

fn spawn(lanes: &[Lane], colors: &[Color], seed: u32) -> Vec<Spark> {
    let mut r = Rand(seed);
    let (gold, ivory) = (hex("#FFC23D"), hex("#F4EFE6"));
    let palette: Vec<Color> = [gold, gold, ivory, ivory]
        .into_iter()
        .chain(colors.iter().copied())
        .collect();
    let mut out = Vec::new();
    let shown = &lanes[..lanes.len().min(MAX_LANES)];
    for lane in shown {
        let y = lane.y + lane.h / 2.0;
        out.push(Spark {
            kind: Kind::Flash,
            x: lane.now_x,
            y,
            dx: 0.0,
            dy: 0.0,
            delay: 0.0,
            duration: 0.6,
            size: (lane.h * 0.9).min(260.0),
            color: gold,
        });
        for (count, reach, size, start) in [
            (BURST_PER_LANE, (110.0, 330.0), (12.0, 28.0), 0.0),
            (WAVE_PER_LANE, (50.0, 160.0), (8.0, 16.0), 0.25),
        ] {
            for i in 0..count {
                let angle = (i as f32 + r.next() * 0.7) / count as f32 * std::f32::consts::TAU;
                let far = reach.0 + r.next() * (reach.1 - reach.0);
                out.push(Spark {
                    kind: Kind::Fly,
                    x: lane.now_x,
                    y,
                    dx: angle.cos() * far,
                    dy: angle.sin() * far * 0.7,
                    delay: start + r.next() * 0.12,
                    duration: 0.85 + r.next() * 0.35,
                    size: size.0 + r.next() * (size.1 - size.0),
                    color: palette[(r.next() * palette.len() as f32) as usize % palette.len()],
                });
            }
        }
    }
    if !shown.is_empty() {
        for i in 0..TWINKLES {
            let lane = shown[i % shown.len()];
            out.push(Spark {
                kind: Kind::Twinkle,
                x: lane.x + lane.w * (0.05 + r.next() * 0.9),
                y: lane.y + lane.h * (0.1 + r.next() * 0.8),
                dx: 0.0,
                dy: 0.0,
                delay: 0.1 + r.next(),
                duration: 0.6 + r.next() * 0.3,
                size: 10.0 + r.next() * 18.0,
                color: palette[(r.next() * palette.len() as f32) as usize % palette.len()],
            });
        }
    }
    out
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

/// The finale's sparkles over the whole stage, `s` seconds after it started.
pub fn sparkles(m: StageMetrics, lanes: &[Lane], colors: &[Color], s: f64, seed: u32) -> El {
    let (w, h) = (m.px(stage_w()), m.px(stage_h()));
    let mut root = el().absolute(0.0, 0.0).size(w, h).clip_rounded(0.0).inert();
    let mut stars = Shape::new().view_box(w, h);
    let mut any = false;
    for k in spawn(lanes, colors, seed) {
        let x = ((s as f32 - k.delay) / k.duration).clamp(0.0, 1.0);
        if x <= 0.0 || x >= 1.0 {
            continue;
        }
        let (px, py, size, turn, o) = match k.kind {
            Kind::Flash => {
                let e = at(x, 0.0, 1.0, [0.0, 0.0, 0.58, 1.0]);
                let d = m.px(k.size * (0.3 + 1.1 * e));
                root = root.child(
                    el().absolute(m.px(k.x) - d / 2.0, m.px(k.y) - d / 2.0)
                        .size(d, d)
                        .radial_gradient(
                            [0.5, 0.5],
                            [d / 2.0, d / 2.0],
                            [
                                (0.0, with_alpha(k.color, 0.7)),
                                (0.65, with_alpha(k.color, 0.0)),
                                (1.0, with_alpha(k.color, 0.0)),
                            ],
                        )
                        .opacity(0.9 * (1.0 - e)),
                );
                continue;
            }
            Kind::Fly => {
                // One curve per keyframe step; the way out has no stop of its own, the opacity has one at 12%
                let e = at(x, 0.0, 1.0, [0.2, 0.7, 0.3, 1.0]);
                let o = if x < 0.12 {
                    at(x, 0.0, 0.12, [0.2, 0.7, 0.3, 1.0])
                } else {
                    1.0 - at(x, 0.12, 0.88, [0.2, 0.7, 0.3, 1.0])
                };
                (
                    k.x + k.dx * e,
                    k.y + k.dy * e,
                    k.size * (0.3 + 0.4 * e),
                    120.0 * e,
                    o,
                )
            }
            Kind::Twinkle => {
                const IO: [f32; 4] = [0.42, 0.0, 0.58, 1.0];
                if x < 0.45 {
                    let e = at(x, 0.0, 0.45, IO);
                    (k.x, k.y, k.size * e, 45.0 * e, e)
                } else {
                    let e = at(x, 0.45, 0.55, IO);
                    (k.x, k.y, k.size * (1.0 - e), 45.0 + 45.0 * e, 1.0 - e)
                }
            }
        };
        if o > 0.004 && size > 0.2 {
            stars = stars.fill_svg(
                &star(m.px(px), m.px(py), m.px(size), turn),
                with_alpha(k.color, o),
            );
            any = true;
        }
    }
    if any {
        root = root.child(canvas(stars).size(w, h).absolute(0.0, 0.0));
    }
    root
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

/// A dot thrown from a marker on a hit note.
#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub mic: u32,
    pub at: f64,
    pub pitch: f32,
    pub gold: bool,
    pub vx: f32,
    pub vy: f32,
}

pub const PARTICLE_S: f64 = 0.5;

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
    fn a_finale_is_small_and_over_in_two_seconds() {
        let lane = Lane {
            x: 96.0,
            y: 200.0,
            w: 1728.0,
            h: 500.0,
            now_x: 450.0,
        };
        let all = spawn(&[lane; 5], &[hex("#ff0000")], 7);
        assert_eq!(all.len(), 3 * 31 + 24);
        assert!(all
            .iter()
            .all(|s| (s.delay + s.duration) as f64 <= FINALE_S + 1e-3));
        assert!(all
            .iter()
            .filter(|s| s.kind == Kind::Flash)
            .all(|s| s.size == 260.0));
    }

    #[test]
    fn the_panel_lights_up_and_goes_out() {
        assert_eq!((glow(-0.1), glow(0.3), glow(1.6)), (0.0, 1.0, 0.0));
        assert!(glow(0.05) > 0.5 && glow(1.0) < 0.7);
    }
}
