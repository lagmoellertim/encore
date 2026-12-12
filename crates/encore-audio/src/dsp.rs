/// Smooth, click-free audio soft limiter with continuous first derivative (C^1 smooth).
/// Passes signals up to +/- 0.70 with 100% linear transparency.
/// For loud signals above 0.70, smoothly and asymptotically saturates up to +/- 0.98 using tanh.
/// Zero discontinuity, zero slope cliff-edges, zero digital clicks.
/// Retained for the mic input path.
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

/// C^1-smooth safety clip that only acts above 0.95 and asymptotically saturates up to 0.99.
/// Signals up to +/- 0.95 pass bit-exact.
#[inline]
pub fn safety_clip(x: f32) -> f32 {
    const THRESHOLD: f32 = 0.95;
    const CEILING: f32 = 0.99;
    const MARGIN: f32 = CEILING - THRESHOLD; // 0.04

    let ax = x.abs();
    if ax <= THRESHOLD {
        x
    } else {
        let sign = if x > 0.0 { 1.0 } else { -1.0 };
        sign * (THRESHOLD + MARGIN * ((ax - THRESHOLD) / MARGIN).tanh())
    }
}

/// 4-point cubic Hermite (Catmull-Rom) interpolation.
/// Evaluates the curve between y0 (at frac = 0.0) and y1 (at frac = 1.0)
/// with tangents matched to adjacent points y_prev and y_next.
#[inline]
pub fn hermite_interpolate(y_prev: f32, y0: f32, y1: f32, y_next: f32, frac: f32) -> f32 {
    let c0 = y0;
    let c1 = 0.5 * (y1 - y_prev);
    let c2 = y_prev - 2.5 * y0 + 2.0 * y1 - 0.5 * y_next;
    let c3 = 0.5 * (y_next - y_prev) + 1.5 * (y0 - y1);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

/// 4-point cubic Hermite (Catmull-Rom) audio resampling helper for stereo f32 interleaved PCM buffers.
/// Edge points are clamped at buffer boundaries.
pub fn resample_hermite(input: &[f32], in_rate: u32, out_rate: u32) -> Vec<f32> {
    if in_rate == out_rate || input.is_empty() {
        return input.to_vec();
    }
    let in_frames = input.len() / 2;
    let ratio = in_rate as f64 / out_rate as f64;
    let out_frames = ((in_frames as f64) / ratio).round() as usize;
    let mut out = Vec::with_capacity(out_frames * 2);

    for f in 0..out_frames {
        let in_pos = f as f64 * ratio;
        let idx0 = in_pos.floor() as usize;
        let frac = (in_pos - idx0 as f64) as f32;

        let idx_prev = idx0.saturating_sub(1);
        let idx1 = (idx0 + 1).min(in_frames.saturating_sub(1));
        let idx2 = (idx0 + 2).min(in_frames.saturating_sub(1));

        let l_prev = input.get(idx_prev * 2).copied().unwrap_or(0.0);
        let r_prev = input.get(idx_prev * 2 + 1).copied().unwrap_or(l_prev);

        let l0 = input.get(idx0 * 2).copied().unwrap_or(0.0);
        let r0 = input.get(idx0 * 2 + 1).copied().unwrap_or(l0);

        let l1 = input.get(idx1 * 2).copied().unwrap_or(l0);
        let r1 = input.get(idx1 * 2 + 1).copied().unwrap_or(r0);

        let l2 = input.get(idx2 * 2).copied().unwrap_or(l1);
        let r2 = input.get(idx2 * 2 + 1).copied().unwrap_or(r1);

        let l = hermite_interpolate(l_prev, l0, l1, l2, frac);
        let r = hermite_interpolate(r_prev, r0, r1, r2, frac);

        out.push(l);
        out.push(r);
    }

    out
}

pub const LIMITER_LOOKAHEAD_SECS: f64 = 0.0015;
pub const LIMITER_CEILING: f32 = 0.891; // -1 dBFS
/// Fixed trim on every song and preview before the master. Modern masters decode to peaks of 1.5
/// to 1.8 and sit at about -9 to -10 LUFS (measured on three Chainsmokers songs). Untrimmed, a third
/// of all 10 ms blocks were over the ceiling by up to 5 dB, which kept the 1.5 ms limiter pumping the
/// whole song. At 0.85 (-1.4 dB) the songs play at about -11 LUFS, the level of a streaming
/// service's "loud" setting, and the limiter touches about 16% of the blocks, by about 1 dB on
/// average (3.6 dB at worst), as a safety net. Lower it for less limiting, raise it for more level.
pub const MUSIC_HEADROOM: f32 = 0.85;
pub const LIMITER_RELEASE_SECS: f32 = 0.080;
pub const MAX_LOOKAHEAD_FRAMES: usize = 288; // 1.5 ms at 192 kHz

/// Replaces a non-finite sample with silence. Used before the limiter and the voice path so that
/// NaN or infinity never reaches the device or the limiter's gain state.
#[inline]
pub fn finite_or_zero(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

/// Lookahead peak limiter with bit-exact passthrough below -1 dBFS (0.891).
/// Lookahead is 1.5 ms, delay line is preallocated for up to 192 kHz without callback allocations.
/// Target gain is the minimum over the lookahead window of ceiling / max(|l|, |r|).
/// Attack reaches target within the lookahead window; release is an ~80 ms one-pole filter.
/// Followed by a C^1-smooth safety clip that only acts above 0.95.
#[derive(Debug, Clone)]
pub struct Limiter {
    sample_rate: u32,
    lookahead_frames: usize,
    delay_line: Vec<f32>,
    target_history: Vec<f32>,
    write_pos: usize,
    current_gain: f32,
    target_gain: f32,
    ramp: Ramp,
    release_alpha: f32,
}

impl Limiter {
    pub fn new(sample_rate: u32) -> Self {
        let mut limiter = Self {
            sample_rate: 0,
            lookahead_frames: 0,
            delay_line: vec![0.0f32; MAX_LOOKAHEAD_FRAMES * 2],
            target_history: vec![1.0f32; MAX_LOOKAHEAD_FRAMES],
            write_pos: 0,
            current_gain: 1.0,
            target_gain: 1.0,
            ramp: Ramp::new(1.0),
            release_alpha: 0.0,
        };
        limiter.reset(sample_rate);
        limiter
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn lookahead_frames(&self) -> usize {
        self.lookahead_frames
    }

    pub fn lookahead_ms(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            (self.lookahead_frames as f64 / self.sample_rate as f64) * 1000.0
        }
    }

    pub fn reset(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate;
        self.lookahead_frames = ((LIMITER_LOOKAHEAD_SECS * sample_rate as f64).round() as usize)
            .clamp(1, MAX_LOOKAHEAD_FRAMES);
        self.delay_line[..self.lookahead_frames * 2].fill(0.0);
        self.target_history[..self.lookahead_frames].fill(1.0);
        self.write_pos = 0;
        self.current_gain = 1.0;
        self.target_gain = 1.0;
        self.ramp = Ramp::new(1.0);
        self.release_alpha = 1.0 - (-1.0 / (sample_rate as f32 * LIMITER_RELEASE_SECS)).exp();
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        // A non-finite input would sit in the delay line and poison the gain: treat it as silence.
        let in_l = finite_or_zero(in_l);
        let in_r = finite_or_zero(in_r);
        let l = self.lookahead_frames;
        if l == 0 {
            return (safety_clip(in_l), safety_clip(in_r));
        }

        // 1. Read delayed sample written l frames ago
        let del_l = self.delay_line[self.write_pos * 2];
        let del_r = self.delay_line[self.write_pos * 2 + 1];

        // 2. Apply current gain to the delayed sample.
        // Below ceiling, samples pass bit-exact.
        let out_l = if self.current_gain >= 1.0 {
            del_l
        } else {
            del_l * self.current_gain
        };
        let out_r = if self.current_gain >= 1.0 {
            del_r
        } else {
            del_r * self.current_gain
        };

        // 3. Write new sample into delay line
        self.delay_line[self.write_pos * 2] = in_l;
        self.delay_line[self.write_pos * 2 + 1] = in_r;

        // 4. Compute static target for new sample
        let peak = in_l.abs().max(in_r.abs());
        let static_target = if peak > LIMITER_CEILING {
            LIMITER_CEILING / peak
        } else {
            1.0
        };
        self.target_history[self.write_pos] = static_target;

        // 5. Advance write pointer
        self.write_pos = (self.write_pos + 1) % l;

        // 6. Find minimum target across the entire lookahead window
        let mut min_target = 1.0f32;
        for &t in &self.target_history[..l] {
            if t < min_target {
                min_target = t;
            }
        }

        // 7. Update gain towards target: attack reaches target within lookahead, release is 80 ms one-pole
        if min_target < self.target_gain {
            self.ramp.current = self.current_gain;
            self.ramp.set_target(min_target, l);
            self.target_gain = min_target;
            self.current_gain = self.ramp.next();
        } else if self.ramp.frames_remaining > 0 {
            self.current_gain = self.ramp.next();
        } else if min_target > self.current_gain {
            self.current_gain += self.release_alpha * (min_target - self.current_gain);
            if (1.0 - self.current_gain).abs() < 1e-6 {
                self.current_gain = 1.0;
            }
            self.target_gain = min_target;
            self.ramp.current = self.current_gain;
            self.ramp.target = self.current_gain;
        } else {
            self.current_gain = min_target;
            self.target_gain = min_target;
            self.ramp.current = min_target;
            self.ramp.target = min_target;
        }

        // 8. Safety clip on output (acts only above 0.95)
        (safety_clip(out_l), safety_clip(out_r))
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
    #[allow(clippy::should_implement_trait)] // Advances one smoothed audio sample, not an Iterator.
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

/// Maps a volume setting (0..=1, as the Settings slider shows it) to a linear bus gain.
/// Loudness is heard on a log scale, so a linear slider barely changes until it nears 0;
/// a cubic taper gives even steps by ear: 80% ≈ −6 dB, 50% ≈ −18 dB, 20% ≈ −42 dB, 0 is silent.
#[inline]
pub fn volume_to_gain(volume: f32) -> f32 {
    volume.clamp(0.0, 1.0).powi(3)
}

/// Maps the preview volume slider (0..=1) to the preview bus gain: the music taper, so at 100% a preview plays as loud
/// as the song does while singing. The default slider (0.6) is about 13 dB quieter.
pub fn preview_volume_to_gain(volume: f32) -> f32 {
    volume_to_gain(volume)
}

/// Maximum linear voice bus gain: +6 dB. It was 0 dB (the voice at the song's level), but real
/// masters are much louder than a mic, so a quiet singer could not be heard even at 100%. Raised
/// Added together with the voice leveler and 5 dB of music headroom; the leveler
/// only boosts while the singer sings, so the extra gain is not spent on noise or feedback.
pub const VOICE_MAX_GAIN: f32 = 2.0;

/// Maps a voice volume slider setting (0..=1) to linear voice bus gain.
///
/// The voice gain is `VOICE_MAX_GAIN * voice_volume^3`, the same taper as the music volume.
/// 100% (1.0) is +6 dB (gain 2.0), 50% (0.5) is −12 dB (gain 0.25), and 0% is silent (0.0).
#[inline]
pub fn voice_volume_to_gain(volume: f32) -> f32 {
    let v = volume.clamp(0.0, 1.0);
    VOICE_MAX_GAIN * v.powi(3)
}

/// Second-order IIR biquad filter (Transposed Direct Form II, `f64` coefficients and state).
/// Real-time safe: zero allocations, constant-time per sample. Used for the voice send high-pass
/// and howl suppression notches.
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    /// Unity passthrough filter.
    pub fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// 2nd-order high-pass filter (RBJ Audio EQ Cookbook).
    /// With `q = std::f32::consts::FRAC_1_SQRT_2`, this is a Butterworth filter with −3.01 dB at `cutoff_hz`.
    pub fn high_pass(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let sr = (sample_rate as f64).max(1.0);
        let fc = (cutoff_hz as f64).clamp(1.0, sr * 0.49);
        let q = (q as f64).max(1e-4);
        let w0 = std::f64::consts::TAU * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = ((1.0 + cos_w0) * 0.5) / a0;
        let b1 = -(1.0 + cos_w0) / a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) / a0;
        let a2 = (1.0 - alpha) / a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// 2nd-order notch filter (RBJ Audio EQ Cookbook).
    pub fn notch(sample_rate: f32, center_hz: f32, q: f32) -> Self {
        let sr = (sample_rate as f64).max(1.0);
        let fc = (center_hz as f64).clamp(1.0, sr * 0.49);
        let q = (q as f64).max(1e-4);
        let w0 = std::f64::consts::TAU * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = 1.0 / a0;
        let b1 = (-2.0 * cos_w0) / a0;
        let b2 = b0;
        let a1 = b1;
        let a2 = (1.0 - alpha) / a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// 2nd-order peaking EQ / parametric notch filter (RBJ Audio EQ Cookbook).
    /// `gain_db` is the gain at `center_hz` (e.g. −12.0 dB).
    pub fn peaking_eq(sample_rate: f32, center_hz: f32, q: f32, gain_db: f32) -> Self {
        let sr = (sample_rate as f64).max(1.0);
        let fc = (center_hz as f64).clamp(1.0, sr * 0.49);
        let q = (q as f64).max(1e-4);
        let a = 10.0f64.powf(gain_db as f64 / 40.0);
        let w0 = std::f64::consts::TAU * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let a0 = 1.0 + alpha / a;
        let b0 = (1.0 + alpha * a) / a0;
        let b1 = (-2.0 * cos_w0) / a0;
        let b2 = (1.0 - alpha * a) / a0;
        let a1 = (-2.0 * cos_w0) / a0;
        let a2 = (1.0 - alpha / a) / a0;

        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Clears internal filter state without changing coefficients.
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Processes a single mono sample.
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let x = x as f64;
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_recovers_after_non_finite_input() {
        let sr = 48_000u32;
        let mut limiter = Limiter::new(sr);
        for _ in 0..500 {
            let (l, r) = limiter.process_frame(f32::NAN, f32::INFINITY);
            assert!(
                l.is_finite() && r.is_finite(),
                "non-finite output from non-finite input"
            );
        }
        let mut peak = 0.0f32;
        for i in 0..sr as usize {
            let s = 0.5 * (i as f32 * 2.0 * std::f32::consts::PI * 440.0 / sr as f32).sin();
            let (l, r) = limiter.process_frame(s, s);
            assert!(
                l.is_finite() && r.is_finite(),
                "limiter stayed poisoned after non-finite input"
            );
            peak = peak.max(l.abs()).max(r.abs());
        }
        assert!(peak > 0.45, "limiter did not recover: peak {peak}");
    }

    #[test]
    fn volume_to_gain_is_a_monotonic_perceptual_taper() {
        assert_eq!(volume_to_gain(0.0), 0.0);
        assert_eq!(volume_to_gain(1.0), 1.0);
        assert_eq!(volume_to_gain(1.5), 1.0);
        assert_eq!(volume_to_gain(-0.2), 0.0);
        let db = |v: f32| 20.0 * volume_to_gain(v).log10();
        assert!((db(0.5) - -18.06).abs() < 0.1);
        // Each 10% step is audible: at least 2.5 dB apart across the slider's range.
        for step in 1..10 {
            let (a, b) = (step as f32 / 10.0, (step + 1) as f32 / 10.0);
            assert!(db(b) - db(a) > 2.5, "{a} -> {b}");
        }
    }

    #[test]
    fn voice_volume_to_gain_tops_out_at_6_db_with_cubic_taper() {
        assert_eq!(voice_volume_to_gain(0.0), 0.0);
        assert_eq!(voice_volume_to_gain(-0.5), 0.0);
        assert_eq!(voice_volume_to_gain(1.5), VOICE_MAX_GAIN);

        // 100% is +6 dB (gain 2.0)
        assert_eq!(voice_volume_to_gain(1.0), 2.0);

        // 50% is -12 dB (gain 0.25)
        let g50 = voice_volume_to_gain(0.5);
        assert_eq!(g50, 0.25);
        let db50 = 20.0 * g50.log10();
        assert!(
            (db50 - -12.04).abs() < 0.01,
            "expected -12.04 dB, got {db50:.3} dB"
        );

        // 0% is silent
        assert_eq!(voice_volume_to_gain(0.0), 0.0);
    }

    #[test]
    fn peaking_eq_attenuates_center_frequency_by_specified_gain_db() {
        let sr = 48_000.0f32;
        let center = 1000.0f32;
        let mut filter = Biquad::peaking_eq(sr, center, 30.0, -12.0);

        // Measure response at center frequency (1000 Hz)
        let total = 48_000;
        let settle = total / 2;
        let mut in_sq = 0.0f64;
        let mut out_sq = 0.0f64;
        for i in 0..total {
            let t = i as f64 / sr as f64;
            let s = (t * center as f64 * std::f64::consts::TAU).sin() as f32;
            let y = filter.process(s);
            if i >= settle {
                in_sq += (s as f64) * (s as f64);
                out_sq += (y as f64) * (y as f64);
            }
        }
        let db_center = 20.0 * (out_sq / in_sq).sqrt().log10();
        assert!(
            (db_center - -12.0).abs() < 0.1,
            "center frequency response was {db_center:.2} dB, expected -12 dB"
        );

        // Far away from center frequency (e.g. 200 Hz and 5000 Hz), gain should be ~0 dB
        let measure_db = |freq: f32| -> f64 {
            let mut f = Biquad::peaking_eq(sr, center, 30.0, -12.0);
            let mut i_sq = 0.0f64;
            let mut o_sq = 0.0f64;
            for i in 0..total {
                let t = i as f64 / sr as f64;
                let s = (t * freq as f64 * std::f64::consts::TAU).sin() as f32;
                let y = f.process(s);
                if i >= settle {
                    i_sq += (s as f64) * (s as f64);
                    o_sq += (y as f64) * (y as f64);
                }
            }
            20.0 * (o_sq / i_sq).sqrt().log10()
        };
        assert!(measure_db(200.0).abs() < 0.1, "passband should be 0 dB");
        assert!(measure_db(5000.0).abs() < 0.1, "passband should be 0 dB");
    }

    #[test]
    fn test_soft_clip_continuous_and_monotonic() {
        let mut prev = -10.0f32;
        for i in -500..=500 {
            let x = i as f32 / 100.0;
            let y = soft_clip(x);
            assert!(
                y >= prev,
                "Non-monotonic at x={}: y={} < prev={}",
                x,
                y,
                prev
            );
            assert!(
                (-0.981..=0.981).contains(&y),
                "Exceeded ceiling at x={}: y={}",
                x,
                y
            );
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

    #[test]
    fn test_safety_clip_continuous_and_monotonic() {
        let mut prev = -10.0f32;
        for i in -500..=500 {
            let x = i as f32 / 100.0;
            let y = safety_clip(x);
            assert!(
                y >= prev,
                "Non-monotonic at x={}: y={} < prev={}",
                x,
                y,
                prev
            );
            assert!(
                (-0.991..=0.991).contains(&y),
                "Exceeded ceiling at x={}: y={}",
                x,
                y
            );
            prev = y;
        }

        // Exact bit-exact transparency up to 0.95
        assert_eq!(safety_clip(0.95), 0.95);
        assert_eq!(safety_clip(-0.95), -0.95);
        assert_eq!(safety_clip(0.50), 0.50);
        assert_eq!(safety_clip(0.0), 0.0);
        assert!((safety_clip(0.9501) - 0.9501).abs() < 1e-4);
    }

    #[test]
    fn test_hermite_reproduces_1khz_sine_error_under_1e3() {
        let in_rate = 44_100;
        let out_rate = 48_000;
        let freq = 1_000.0f64;
        let duration = 0.1; // 100 ms
        let in_frames = (duration * in_rate as f64) as usize;
        let mut input = Vec::with_capacity(in_frames * 2);

        for i in 0..in_frames {
            let t = i as f64 / in_rate as f64;
            let s = (t * freq * std::f64::consts::TAU).sin() as f32;
            input.push(s);
            input.push(s);
        }

        let resampled = resample_hermite(&input, in_rate, out_rate);
        let out_frames = resampled.len() / 2;

        // Ignore the first and last 4 frames where clamped edges affect derivative calculation
        let mut max_err = 0.0f32;
        for f in 4..out_frames.saturating_sub(4) {
            let t = f as f64 / out_rate as f64;
            let expected = (t * freq * std::f64::consts::TAU).sin() as f32;
            let actual_l = resampled[f * 2];
            let actual_r = resampled[f * 2 + 1];
            let err_l = (actual_l - expected).abs();
            let err_r = (actual_r - expected).abs();
            if err_l > max_err {
                max_err = err_l;
            }
            if err_r > max_err {
                max_err = err_r;
            }
        }

        assert!(
            max_err < 1e-3,
            "Hermite 44.1 -> 48 kHz max error {max_err} is not under 1e-3"
        );
    }

    #[test]
    fn test_limiter_never_exceeds_ceiling_on_step() {
        let sr = 48_000;
        let mut limiter = Limiter::new(sr);
        let amp_0db = 1.0f32;
        let amp_12db = 1.0 * 10.0f32.powf(12.0 / 20.0); // ~3.98107

        let mut max_out = 0.0f32;

        // Run 0 dBFS signal until settled
        for _ in 0..500 {
            let (l, r) = limiter.process_frame(amp_0db, amp_0db);
            max_out = max_out.max(l.abs()).max(r.abs());
        }

        // Sudden +12 dB step
        for _ in 0..1000 {
            let (l, r) = limiter.process_frame(amp_12db, amp_12db);
            max_out = max_out.max(l.abs()).max(r.abs());
        }

        let limit = LIMITER_CEILING + 0.005;
        assert!(
            max_out <= limit,
            "Limiter max output {max_out} exceeded 0.891 + 0.005 ({limit})"
        );
    }

    #[test]
    fn test_limiter_passes_minus_3dbfs_sine_bit_exact() {
        let sr = 48_000;
        let mut limiter = Limiter::new(sr);
        let amp_minus_3db = 10.0f32.powf(-3.0 / 20.0); // ~0.707946
        let freq = 440.0f32;
        let n_frames = 1000;
        let lookahead = limiter.lookahead_frames();

        let mut input = Vec::with_capacity(n_frames);
        for i in 0..n_frames {
            let s = (i as f32 * freq * std::f32::consts::TAU / sr as f32).sin() * amp_minus_3db;
            input.push(s);
        }

        let mut output = Vec::with_capacity(n_frames);
        for &s in &input {
            let (l, r) = limiter.process_frame(s, s);
            assert_eq!(l, r);
            output.push(l);
        }

        // Verify delayed samples match bit-exact
        for i in 0..(n_frames - lookahead) {
            let in_sample = input[i];
            let out_sample = output[i + lookahead];
            assert_eq!(
                in_sample.to_bits(),
                out_sample.to_bits(),
                "Frame {i}: input {in_sample} != output {out_sample} (bit-exact mismatch)"
            );
        }
    }

    fn measure_biquad_gain_db(mut filter: Biquad, sample_rate: u32, freq_hz: f32) -> f32 {
        let total = sample_rate as usize; // 1 s: plenty of settling time even at 30 Hz
        let settle = total / 2;
        let mut in_sq = 0.0f64;
        let mut out_sq = 0.0f64;
        for i in 0..total {
            let s = (i as f64 * freq_hz as f64 * std::f64::consts::TAU / sample_rate as f64).sin()
                as f32;
            let y = filter.process(s);
            if i >= settle {
                in_sq += (s as f64) * (s as f64);
                out_sq += (y as f64) * (y as f64);
            }
        }
        let ratio = (out_sq / in_sq.max(1e-30)).sqrt();
        (20.0 * ratio.max(1e-12).log10()) as f32
    }

    #[test]
    fn high_pass_biquad_is_minus_3_db_at_100_hz() {
        for sr in [44_100u32, 48_000] {
            let hp = || Biquad::high_pass(sr as f32, 100.0, std::f32::consts::FRAC_1_SQRT_2);
            let gain_95 = measure_biquad_gain_db(hp(), sr, 95.0);
            let gain_100 = measure_biquad_gain_db(hp(), sr, 100.0);
            let gain_105 = measure_biquad_gain_db(hp(), sr, 105.0);
            let gain_1k = measure_biquad_gain_db(hp(), sr, 1_000.0);
            let gain_30 = measure_biquad_gain_db(hp(), sr, 30.0);

            // -3 dB point lies within 100 Hz ±5 Hz (below -3 dB at 95 Hz, above -3 dB at 105 Hz, ~-3.01 dB at 100 Hz)
            assert!(
                (gain_100 - -3.01).abs() < 0.2,
                "sr {sr}: gain at 100 Hz was {gain_100:.2} dB, expected ~-3.01 dB"
            );
            assert!(
                gain_95 < -3.0,
                "sr {sr}: gain at 95 Hz was {gain_95:.2} dB, expected < -3 dB"
            );
            assert!(
                gain_105 > -3.0,
                "sr {sr}: gain at 105 Hz was {gain_105:.2} dB, expected > -3 dB"
            );
            assert!(
                gain_1k.abs() < 0.1,
                "sr {sr}: passband at 1 kHz was {gain_1k:.2} dB"
            );
            assert!(
                gain_30 < -18.0,
                "sr {sr}: stopband at 30 Hz was {gain_30:.2} dB"
            );
        }
    }
}
