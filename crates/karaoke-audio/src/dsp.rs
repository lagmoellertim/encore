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
}
