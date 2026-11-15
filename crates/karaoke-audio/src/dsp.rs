/// Smooth, click-free audio soft limiter with continuous first derivative (C^1 smooth).
/// Passes signals up to +/- 0.70 with 100% linear transparency.
/// For loud signals above 0.70, smoothly and asymptotically saturates up to +/- 0.98 using tanh.
/// Zero discontinuity, zero slope cliff-edges, zero digital clicks.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    const THRESHOLD: f32 = 0.70;
    const CEILING: f32 = 0.98;
    const MARGIN: f32 = CEILING - THRESHOLD; // 0.28

    let ax = x.abs();
    if ax <= THRESHOLD {
        x
    } else {
        let sign = if x > 0.0 { 1.0 } else { -1.0 };
        sign * (THRESHOLD + MARGIN * ((ax - THRESHOLD) / MARGIN).tanh())
    }
}

/// Linear parameter and gain ramp that advances by a constant step each frame
/// and settles exactly on its target value without overshooting or floating-point drift.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ramp {
    pub current: f32,
    pub target: f32,
    pub step: f32,
    pub frames_remaining: usize,
}

impl Ramp {
    pub fn new(initial: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            step: 0.0,
            frames_remaining: 0,
        }
    }

    #[inline]
    pub fn value(&self) -> f32 {
        self.current
    }

    #[inline]
    pub fn target(&self) -> f32 {
        self.target
    }

    #[inline]
    pub fn is_settled(&self) -> bool {
        self.frames_remaining == 0 && self.current == self.target
    }

    /// Sets a new target to reach in `frames` frames.
    pub fn set_target(&mut self, target: f32, frames: usize) {
        self.target = target;
        if frames == 0 {
            self.current = target;
            self.step = 0.0;
            self.frames_remaining = 0;
        } else {
            self.step = (target - self.current) / frames as f32;
            self.frames_remaining = frames;
        }
    }

    /// Advances by one frame and returns the new value.
    /// Settles exactly on its target when reached.
    #[inline]
    pub fn next(&mut self) -> f32 {
        if self.frames_remaining == 0 {
            self.current = self.target;
            return self.current;
        }
        self.frames_remaining -= 1;
        if self.frames_remaining == 0 {
            self.current = self.target;
            self.step = 0.0;
        } else {
            self.current += self.step;
        }
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_soft_clip_continuous_and_monotonic() {
        let mut prev = -10.0f32;
        for i in -500..=500 {
            let x = i as f32 / 100.0;
            let y = soft_clip(x);
            assert!(y >= prev, "Non-monotonic at x={}: y={} < prev={}", x, y, prev);
            assert!(y <= 0.981 && y >= -0.981, "Exceeded ceiling at x={}: y={}", x, y);
            prev = y;
        }

        // Exact continuity at threshold
        assert_eq!(soft_clip(0.70), 0.70);
        assert_eq!(soft_clip(-0.70), -0.70);
        assert!((soft_clip(0.7001) - 0.7001).abs() < 1e-4);
        assert!((soft_clip(0.6999) - 0.6999).abs() < 1e-4);
    }

    #[test]
    fn test_ramp_settles_exactly_on_target() {
        let mut ramp = Ramp::new(0.0);
        assert!(ramp.is_settled());
        assert_eq!(ramp.value(), 0.0);

        ramp.set_target(1.0, 10);
        assert!(!ramp.is_settled());

        for i in 1..=9 {
            let v = ramp.next();
            assert!((v - (i as f32 * 0.1)).abs() < 1e-5);
            assert!(!ramp.is_settled());
        }

        let final_val = ramp.next();
        assert_eq!(final_val, 1.0);
        assert!(ramp.is_settled());
        assert_eq!(ramp.next(), 1.0);

        // Ramp down to 0 over 5 frames
        ramp.set_target(0.0, 5);
        for _ in 0..4 {
            ramp.next();
            assert!(!ramp.is_settled());
        }
        assert_eq!(ramp.next(), 0.0);
        assert!(ramp.is_settled());

        // Zero-frame jump
        ramp.set_target(0.75, 0);
        assert_eq!(ramp.value(), 0.75);
        assert!(ramp.is_settled());
    }
}
