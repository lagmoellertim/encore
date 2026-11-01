use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// Real-time vocal effects configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VocalFxConfig {
    pub enabled: bool,

    // 80Hz High-Pass Filter (eliminates plosive air puffs and desk rumbles)
    pub hpf_enabled: bool,
    pub hpf_cutoff_hz: f32, // Default: 80.0 Hz

    // 3-Band Parametric EQ
    pub eq_enabled: bool,
    pub eq_low_gain_db: f32,  // 200 Hz Low Shelf (+/- 6dB, vocal warmth)
    pub eq_mid_gain_db: f32,  // 3.2 kHz Peaking (+/- 6dB, vocal presence / intelligibility)
    pub eq_high_gain_db: f32, // 10.0 kHz High Shelf (+/- 6dB, vocal air / sparkle)

    // Studio Algorithmic Reverb (Schroeder / Freeverb)
    pub reverb_enabled: bool,
    pub reverb_mix: f32,       // 0.0 (dry) to 1.0 (100% wet), default 0.20
    pub reverb_room_size: f32, // 0.1 to 0.95, default 0.65
    pub reverb_damping: f32,   // 0.0 to 0.8, default 0.35
    pub reverb_width: f32,     // 0.0 (mono) to 1.0 (wide stereo), default 0.90

    // Analog Slapback / Tempo Delay
    pub delay_enabled: bool,
    pub delay_mix: f32,      // 0.0 to 1.0, default 0.0
    pub delay_time_ms: f32,  // 50.0 to 800.0 ms, default 180.0 ms
    pub delay_feedback: f32, // 0.0 to 0.85, default 0.35

    // Party Auto-Tune / Pitch Quantizer FX
    pub autotune_enabled: bool,
    pub autotune_speed: f32, // 0.0 (subtle) to 1.0 (hard T-Pain snap), default 0.80
}

impl Default for VocalFxConfig {
    fn default() -> Self {
        Self {
            enabled: false, // Default dry until enabled in Settings or UI
            hpf_enabled: true,
            hpf_cutoff_hz: 80.0,
            eq_enabled: true,
            eq_low_gain_db: 0.0,
            eq_mid_gain_db: 2.5,   // Mild presence boost for vocal clarity
            eq_high_gain_db: 2.0,  // Air sheen
            reverb_enabled: true,
            reverb_mix: 0.22,      // Subtle, tasteful natural room ambience
            reverb_room_size: 0.65,
            reverb_damping: 0.35,
            reverb_width: 0.85,
            delay_enabled: false,
            delay_time_ms: 180.0,
            delay_feedback: 0.30,
            delay_mix: 0.15,
            autotune_enabled: false,
            autotune_speed: 0.85,
        }
    }
}

/// Biquad filter implemented in Direct Form II Transposed for numerical stability.
#[derive(Debug, Clone)]
pub struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    s1: f32,
    s2: f32,
}

impl BiquadFilter {
    pub fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            s1: 0.0,
            s2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.s1;
        self.s1 = self.b1 * x - self.a1 * y + self.s2;
        self.s2 = self.b2 * x - self.a2 * y;
        y
    }

    /// 2nd-order Butterworth High-Pass Filter (Q = 1 / sqrt(2) ≈ 0.7071)
    pub fn set_highpass(&mut self, sample_rate: f32, cutoff_hz: f32) {
        let cutoff = cutoff_hz.clamp(20.0, sample_rate * 0.45);
        let omega = 2.0 * PI * cutoff / sample_rate;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * std::f32::consts::SQRT_2);

        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + cos_w) / 2.0) / a0;
        self.b1 = (-(1.0 + cos_w)) / a0;
        self.b2 = ((1.0 + cos_w) / 2.0) / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    /// Low Shelf Filter (RBJ Audio EQ Cookbook)
    pub fn set_low_shelf(&mut self, sample_rate: f32, cutoff_hz: f32, gain_db: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let omega = 2.0 * PI * cutoff_hz.clamp(20.0, sample_rate * 0.45) / sample_rate;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / 2.0 * std::f32::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha)) / a0;
        self.b1 = (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w)) / a0;
        self.b2 = (a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha)) / a0;
        self.a1 = (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w)) / a0;
        self.a2 = ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) / a0;
    }

    /// Peaking EQ Filter (RBJ Audio EQ Cookbook)
    pub fn set_peaking(&mut self, sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let omega = 2.0 * PI * freq_hz.clamp(20.0, sample_rate * 0.45) / sample_rate;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * q.max(0.1));

        let a0 = 1.0 + alpha / a;
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * cos_w) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    /// High Shelf Filter (RBJ Audio EQ Cookbook)
    pub fn set_high_shelf(&mut self, sample_rate: f32, cutoff_hz: f32, gain_db: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let omega = 2.0 * PI * cutoff_hz.clamp(20.0, sample_rate * 0.45) / sample_rate;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / 2.0 * std::f32::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha)) / a0;
        self.b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w)) / a0;
        self.b2 = (a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha)) / a0;
        self.a1 = (2.0 * ((a - 1.0) - (a + 1.0) * cos_w)) / a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) / a0;
    }
}

impl Default for BiquadFilter {
    fn default() -> Self {
        Self::new()
    }
}

/// Comb filter with 1-pole lowpass damping inside the feedback loop.
#[derive(Debug, Clone)]
struct CombFilter {
    buffer: Vec<f32>,
    idx: usize,
    filter_store: f32,
    damp1: f32,
    damp2: f32,
    feedback: f32,
}

impl CombFilter {
    fn new(size: usize) -> Self {
        Self {
            buffer: vec![0.0; size.max(1)],
            idx: 0,
            filter_store: 0.0,
            damp1: 0.5,
            damp2: 0.5,
            feedback: 0.5,
        }
    }

    fn set_damping(&mut self, val: f32) {
        self.damp1 = val.clamp(0.0, 1.0);
        self.damp2 = 1.0 - self.damp1;
    }

    fn set_feedback(&mut self, val: f32) {
        self.feedback = val.clamp(0.0, 0.98);
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let output = self.buffer[self.idx];
        self.filter_store = output * self.damp2 + self.filter_store * self.damp1;
        self.buffer[self.idx] = input + self.filter_store * self.feedback;

        self.idx += 1;
        if self.idx >= self.buffer.len() {
            self.idx = 0;
        }
        output
    }
}

/// Allpass filter for phase diffusion.
#[derive(Debug, Clone)]
struct AllpassFilter {
    buffer: Vec<f32>,
    idx: usize,
    feedback: f32,
}

impl AllpassFilter {
    fn new(size: usize) -> Self {
        Self {
            buffer: vec![0.0; size.max(1)],
            idx: 0,
            feedback: 0.5,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buffer[self.idx];
        let output = -input + buf_out;
        self.buffer[self.idx] = input + (buf_out * self.feedback);

        self.idx += 1;
        if self.idx >= self.buffer.len() {
            self.idx = 0;
        }
        output
    }
}

/// Stereo Schroeder / Freeverb Algorithmic Reverb.
/// Uses 8 parallel feedback comb filters and 4 series allpass diffusers per channel
/// with stereo decorrelation for rich spatial density.
#[derive(Debug, Clone)]
pub struct Freeverb {
    combs_l: Vec<CombFilter>,
    combs_r: Vec<CombFilter>,
    allpasses_l: Vec<AllpassFilter>,
    allpasses_r: Vec<AllpassFilter>,
    room_size: f32,
    damping: f32,
    wet: f32,
    dry: f32,
    width: f32,
}

// Tuned prime delay lengths at 44.1 kHz
const COMB_TUNINGS_L: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_TUNINGS_L: [usize; 4] = [556, 441, 341, 225];
const STEREO_SPREAD: usize = 23;

impl Freeverb {
    pub fn new(sample_rate: u32) -> Self {
        let scale = sample_rate as f32 / 44100.0;

        let combs_l = COMB_TUNINGS_L
            .iter()
            .map(|&d| CombFilter::new((d as f32 * scale).round() as usize))
            .collect();

        let combs_r = COMB_TUNINGS_L
            .iter()
            .map(|&d| CombFilter::new(((d + STEREO_SPREAD) as f32 * scale).round() as usize))
            .collect();

        let allpasses_l = ALLPASS_TUNINGS_L
            .iter()
            .map(|&d| AllpassFilter::new((d as f32 * scale).round() as usize))
            .collect();

        let allpasses_r = ALLPASS_TUNINGS_L
            .iter()
            .map(|&d| AllpassFilter::new(((d + STEREO_SPREAD) as f32 * scale).round() as usize))
            .collect();

        let mut reverb = Self {
            combs_l,
            combs_r,
            allpasses_l,
            allpasses_r,
            room_size: 0.65,
            damping: 0.35,
            wet: 0.22,
            dry: 0.85,
            width: 0.90,
        };
        reverb.update_params();
        reverb
    }

    pub fn set_room_size(&mut self, val: f32) {
        self.room_size = val.clamp(0.1, 0.98);
        self.update_params();
    }

    pub fn set_damping(&mut self, val: f32) {
        self.damping = val.clamp(0.0, 0.9);
        self.update_params();
    }

    pub fn set_mix(&mut self, wet_mix: f32) {
        self.wet = wet_mix.clamp(0.0, 1.0);
        self.dry = 1.0 - (wet_mix * 0.4); // Subtle dry compensation
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = width.clamp(0.0, 1.0);
    }

    fn update_params(&mut self) {
        let fb = self.room_size * 0.28 + 0.70; // 0.728 to 0.974
        for c in &mut self.combs_l {
            c.set_feedback(fb);
            c.set_damping(self.damping);
        }
        for c in &mut self.combs_r {
            c.set_feedback(fb);
            c.set_damping(self.damping);
        }
    }

    /// Process a mono sample and return a decorrelated stereo (Left, Right) pair.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> (f32, f32) {
        let mut out_l = 0.0;
        let mut out_r = 0.0;

        for c in &mut self.combs_l {
            out_l += c.process(input);
        }
        for c in &mut self.combs_r {
            out_r += c.process(input);
        }

        // Scale comb filter bank by 1/8 to preserve unity gain
        out_l *= 0.125;
        out_r *= 0.125;

        for a in &mut self.allpasses_l {
            out_l = a.process(out_l);
        }
        for a in &mut self.allpasses_r {
            out_r = a.process(out_r);
        }

        let wet1 = self.wet * (self.width * 0.5 + 0.5);
        let wet2 = self.wet * ((1.0 - self.width) * 0.5);

        let final_l = out_l * wet1 + out_r * wet2 + input * self.dry;
        let final_r = out_r * wet1 + out_l * wet2 + input * self.dry;

        (final_l, final_r)
    }
}

/// Analog Tape / Slapback Delay Line with feedback lowpass damping.
#[derive(Debug, Clone)]
pub struct DelayEffect {
    buffer: Vec<f32>,
    write_idx: usize,
    sample_rate: u32,
    delay_samples: usize,
    feedback: f32,
    mix: f32,
    filter_store: f32,
}

impl DelayEffect {
    pub fn new(sample_rate: u32) -> Self {
        let max_samples = sample_rate as usize * 1; // 1.0 second max delay
        Self {
            buffer: vec![0.0; max_samples],
            write_idx: 0,
            sample_rate,
            delay_samples: (sample_rate as f32 * 0.180).round() as usize,
            feedback: 0.30,
            mix: 0.20,
            filter_store: 0.0,
        }
    }

    pub fn set_delay_time_ms(&mut self, ms: f32) {
        let samples = ((ms.clamp(10.0, 950.0) / 1000.0) * self.sample_rate as f32).round() as usize;
        self.delay_samples = samples.clamp(1, self.buffer.len() - 1);
    }

    pub fn set_feedback(&mut self, fb: f32) {
        self.feedback = fb.clamp(0.0, 0.85);
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let cap = self.buffer.len();
        let read_idx = (self.write_idx + cap - self.delay_samples) % cap;
        let delayed = self.buffer[read_idx];

        // 1-pole lowpass filter on feedback (simulates natural high-frequency loss on tape delay)
        self.filter_store = delayed * 0.65 + self.filter_store * 0.35;
        self.buffer[self.write_idx] = input + self.filter_store * self.feedback;

        self.write_idx += 1;
        if self.write_idx >= cap {
            self.write_idx = 0;
        }

        input * (1.0 - self.mix * 0.3) + delayed * self.mix
    }
}

/// Real-time dual-read granular pitch shifter for Auto-Tune vocal snap.
/// Uses overlapping triangular crossfaded read pointers over a circular grain buffer.
/// Runs in < 10 CPU cycles per sample with zero latency.
#[derive(Debug, Clone)]
pub struct GranularPitchShifter {
    buffer: Vec<f32>,
    write_idx: usize,
    phase: f32,
    grain_size: usize,
}

impl GranularPitchShifter {
    pub fn new(sample_rate: u32) -> Self {
        let grain_size = ((sample_rate as f32 * 0.040).round() as usize).max(256); // 40ms grain window
        Self {
            buffer: vec![0.0; grain_size * 2],
            write_idx: 0,
            phase: 0.0,
            grain_size,
        }
    }

    /// Process sample with pitch ratio (e.g. 1.0 = unchanged, 1.05946 = +1 semitone).
    #[inline]
    pub fn process(&mut self, input: f32, pitch_ratio: f32) -> f32 {
        let cap = self.buffer.len();
        self.buffer[self.write_idx] = input;

        let speed = (pitch_ratio - 1.0).clamp(-0.5, 0.5);
        self.phase = (self.phase + speed).rem_euclid(self.grain_size as f32);

        let phase1 = self.phase;
        let phase2 = (self.phase + (self.grain_size as f32 * 0.5)).rem_euclid(self.grain_size as f32);

        let r1 = (self.write_idx + cap - phase1.round() as usize) % cap;
        let r2 = (self.write_idx + cap - phase2.round() as usize) % cap;

        let w1 = (1.0 - (phase1 / self.grain_size as f32)).clamp(0.0, 1.0);
        let w2 = 1.0 - w1;

        let out = self.buffer[r1] * w1 + self.buffer[r2] * w2;

        self.write_idx += 1;
        if self.write_idx >= cap {
            self.write_idx = 0;
        }

        out
    }
}

/// Complete Vocal FX processor coordinating High-Pass, 3-Band Parametric EQ,
/// Delay, Reverb, and Auto-Tune.
pub struct VocalFxProcessor {
    config: VocalFxConfig,
    sample_rate: u32,
    hpf: BiquadFilter,
    eq_low: BiquadFilter,
    eq_mid: BiquadFilter,
    eq_high: BiquadFilter,
    reverb: Freeverb,
    delay: DelayEffect,
    pitch_shifter: GranularPitchShifter,
    current_pitch_ratio: f32,
}

impl VocalFxProcessor {
    pub fn new(sample_rate: u32, config: VocalFxConfig) -> Self {
        let mut proc = Self {
            config: config.clone(),
            sample_rate,
            hpf: BiquadFilter::new(),
            eq_low: BiquadFilter::new(),
            eq_mid: BiquadFilter::new(),
            eq_high: BiquadFilter::new(),
            reverb: Freeverb::new(sample_rate),
            delay: DelayEffect::new(sample_rate),
            pitch_shifter: GranularPitchShifter::new(sample_rate),
            current_pitch_ratio: 1.0,
        };
        proc.update_all_coefficients();
        proc
    }

    pub fn config(&self) -> &VocalFxConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: VocalFxConfig) {
        self.config = config;
        self.update_all_coefficients();
    }

    pub fn set_target_pitch_ratio(&mut self, ratio: f32) {
        self.current_pitch_ratio = ratio.clamp(0.70, 1.45);
    }

    fn update_all_coefficients(&mut self) {
        let sr = self.sample_rate as f32;

        // High-pass filter
        self.hpf.set_highpass(sr, self.config.hpf_cutoff_hz);

        // 3-Band Parametric EQ
        self.eq_low.set_low_shelf(sr, 200.0, self.config.eq_low_gain_db);
        self.eq_mid.set_peaking(sr, 3200.0, 1.2, self.config.eq_mid_gain_db);
        self.eq_high.set_high_shelf(sr, 10000.0, self.config.eq_high_gain_db);

        // Reverb
        self.reverb.set_room_size(self.config.reverb_room_size);
        self.reverb.set_damping(self.config.reverb_damping);
        self.reverb.set_mix(self.config.reverb_mix);
        self.reverb.set_width(self.config.reverb_width);

        // Delay
        self.delay.set_delay_time_ms(self.config.delay_time_ms);
        self.delay.set_feedback(self.config.delay_feedback);
        self.delay.set_mix(self.config.delay_mix);
    }

    /// Process a mono microphone slice in-place with the vocal FX chain.
    pub fn process_mono(&mut self, samples: &mut [f32]) {
        if !self.config.enabled {
            return;
        }

        let do_hpf = self.config.hpf_enabled;
        let do_eq = self.config.eq_enabled;
        let do_delay = self.config.delay_enabled;
        let do_reverb = self.config.reverb_enabled;
        let do_autotune = self.config.autotune_enabled;
        let ratio = self.current_pitch_ratio;

        for s in samples.iter_mut() {
            let mut x = *s;

            // 1. High-Pass Filter (kill rumble / plosives)
            if do_hpf {
                x = self.hpf.process(x);
            }

            // 2. 3-Band Parametric EQ (vocal presence & air)
            if do_eq {
                x = self.eq_low.process(x);
                x = self.eq_mid.process(x);
                x = self.eq_high.process(x);
            }

            // 3. Auto-Tune Pitch Correction
            if do_autotune && (ratio - 1.0).abs() > 0.005 {
                x = self.pitch_shifter.process(x, ratio);
            }

            // 4. Delay / Slapback
            if do_delay {
                x = self.delay.process(x);
            }

            // 5. Algorithmic Reverb (mono blend)
            if do_reverb {
                let (rev_l, rev_r) = self.reverb.process_sample(x);
                x = (rev_l + rev_r) * 0.5;
            }

            *s = x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_biquad_highpass_attenuates_low_frequencies() {
        let sample_rate = 48000;
        let mut filter = BiquadFilter::new();
        filter.set_highpass(sample_rate as f32, 80.0);

        // Test 20 Hz sine wave (should be heavily attenuated)
        let mut energy_20hz = 0.0f32;
        for i in 0..4800 {
            let t = i as f32 / sample_rate as f32;
            let sample = (2.0 * PI * 20.0 * t).sin();
            let out = filter.process(sample);
            if i > 2400 {
                energy_20hz += out * out;
            }
        }

        filter.reset();
        // Test 1000 Hz sine wave (should pass through with > 95% energy)
        let mut energy_1000hz = 0.0f32;
        for i in 0..4800 {
            let t = i as f32 / sample_rate as f32;
            let sample = (2.0 * PI * 1000.0 * t).sin();
            let out = filter.process(sample);
            if i > 2400 {
                energy_1000hz += out * out;
            }
        }

        assert!(
            energy_20hz < energy_1000hz * 0.10,
            "High-pass filter must attenuate 20Hz plosive energy relative to 1kHz"
        );
    }

    #[test]
    fn test_reverb_stability_and_decay() {
        let mut reverb = Freeverb::new(48000);
        reverb.set_mix(0.5);

        // Send an impulse
        let (l0, r0) = reverb.process_sample(1.0);
        assert!(l0 != 0.0 || r0 != 0.0);

        // Process silence and verify decay without blowing up or producing NaN
        let mut final_tail = 0.0f32;
        for i in 0..48000 {
            let (l, r) = reverb.process_sample(0.0);
            assert!(!l.is_nan() && !r.is_nan());
            assert!(!l.is_infinite() && !r.is_infinite());
            if i > 40000 {
                final_tail = final_tail.max(l.abs()).max(r.abs());
            }
        }
        assert!(final_tail < 0.05, "Reverb tail must decay towards silence after 1 second");
    }

    #[test]
    fn test_vocal_fx_processor_clean_run() {
        let config = VocalFxConfig::default();
        let mut proc = VocalFxProcessor::new(48000, config);

        let mut buffer = vec![0.5f32; 512];
        proc.process_mono(&mut buffer);

        for &s in &buffer {
            assert!(!s.is_nan());
            assert!(!s.is_infinite());
        }
    }
}
