//! Howl suppression and emergency duck for feedback protection (doc-35, component 5).
//!
//! A 1024-point FFT every 10 ms hop detects narrow resonant peaks (~15 dB over neighbours)
//! with growth tracking over 150 ms, placing peaking notches (Q 30, -12 dB, deepening if needed)
//! that release after 10 s without the peak. If the send level continues to rise 300 ms post-notch,
//! an emergency duck drops that mic by 12 dB (recovering over 5 s) and lowers the learned ceiling
//! by 3 dB (down to -12 dB minimum) until the mic's lease ends.

use crate::dsp::Biquad;
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const MAX_NOTCHES: usize = 8;
pub const NOTCH_Q: f32 = 30.0;
pub const NOTCH_INITIAL_GAIN_DB: f32 = -12.0;
pub const NOTCH_DEEPEN_GAIN_DB: f32 = -24.0;
pub const NOTCH_RELEASE_SECS: f64 = 10.0;
pub const FFT_LEN: usize = 1024;
pub const HOP_MS: f32 = 10.0;
pub const EMERGENCY_DUCK_DB: f32 = -12.0;
pub const DUCK_RECOVERY_SECS: f64 = 5.0;
pub const CEILING_STEP_DB: f32 = -3.0;
pub const CEILING_MIN_DB: f32 = -30.0;
/// A howl the notch can't hold: if a notched frequency still stands as a narrow peak this long
/// after its notch, the mic ducks again, at most once per this interval, until the peak is gone.
/// Catches a howl that settles at a steady level, which the growth check never sees.
pub const SUSTAINED_HOWL_SECS: f64 = 1.0;
/// Gap between duck checks while the send keeps growing after a duck (doc-35, component 5).
pub const DUCK_REPEAT_SECS: f64 = 0.3;
/// The send counts as still growing when it is this much louder than at the last duck (about +2 dB).
pub const DUCK_GROWTH_RATIO: f32 = 1.26;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceProtectionKind {
    Notch,
    Duck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceProtectionEvent {
    pub mic_number: u32,
    pub kind: VoiceProtectionKind,
}

#[derive(Debug, Clone)]
struct TrackedCandidate {
    bin: usize,
    freq_hz: f32,
    hops_present: usize,
    initial_mag: f32,
    current_mag: f32,
    age_hops: usize,
}

#[derive(Debug, Clone)]
pub struct NotchSlot {
    filter: Biquad,
    pub center_hz: f32,
    pub gain_db: f32,
    pub active: bool,
    last_seen_secs: f64,
    placed_secs: f64,
    notch_level_rms: f32,
    checked_post_notch_duck: bool,
    /// Last hop where a narrow peak (not just energy) stood at this notch's frequency.
    last_peak_secs: f64,
}

impl NotchSlot {
    fn new() -> Self {
        Self {
            filter: Biquad::bypass(),
            center_hz: 0.0,
            gain_db: 0.0,
            active: false,
            last_seen_secs: 0.0,
            placed_secs: 0.0,
            notch_level_rms: 0.0,
            checked_post_notch_duck: true,
            last_peak_secs: 0.0,
        }
    }
}

pub struct HowlSuppressor {
    sample_rate: u32,
    mic_number: u32,
    hop_samples: usize,
    hop_counter: usize,
    input_ring: Vec<f32>,
    input_write_pos: usize,
    hann_window: Vec<f32>,
    fft_complex: Vec<Complex<f32>>,
    fft_scratch: Vec<Complex<f32>>,
    fwd_fft: Arc<dyn Fft<f32>>,
    magnitudes: Vec<f32>,
    tracked_candidates: Vec<TrackedCandidate>,
    notches: [NotchSlot; MAX_NOTCHES],
    event_sender: Option<crossbeam_channel::Sender<VoiceProtectionEvent>>,
    ceiling_db: f32,
    duck_gain: f64,
    duck_recovery_step: f64,
    recent_rms: f32,
    /// Send level at the last duck, and when it happened, for the repeat duck while it keeps growing.
    duck_ref_rms: f32,
    last_duck_secs: Option<f64>,
    /// When the last duck for a sustained howl happened.
    last_sustain_duck_secs: f64,
    sum_sq: f64,
    sample_count: usize,
    elapsed_secs: f64,
}

impl Clone for HowlSuppressor {
    fn clone(&self) -> Self {
        Self {
            sample_rate: self.sample_rate,
            mic_number: self.mic_number,
            hop_samples: self.hop_samples,
            hop_counter: self.hop_counter,
            input_ring: self.input_ring.clone(),
            input_write_pos: self.input_write_pos,
            hann_window: self.hann_window.clone(),
            fft_complex: self.fft_complex.clone(),
            fft_scratch: self.fft_scratch.clone(),
            fwd_fft: Arc::clone(&self.fwd_fft),
            magnitudes: self.magnitudes.clone(),
            tracked_candidates: self.tracked_candidates.clone(),
            notches: self.notches.clone(),
            event_sender: self.event_sender.clone(),
            ceiling_db: self.ceiling_db,
            duck_gain: self.duck_gain,
            duck_recovery_step: self.duck_recovery_step,
            recent_rms: self.recent_rms,
            duck_ref_rms: self.duck_ref_rms,
            last_duck_secs: self.last_duck_secs,
            last_sustain_duck_secs: self.last_sustain_duck_secs,
            sum_sq: self.sum_sq,
            sample_count: self.sample_count,
            elapsed_secs: self.elapsed_secs,
        }
    }
}

impl std::fmt::Debug for HowlSuppressor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HowlSuppressor")
            .field("sample_rate", &self.sample_rate)
            .field("mic_number", &self.mic_number)
            .field("ceiling_db", &self.ceiling_db)
            .field("duck_gain", &self.duck_gain)
            .field("active_notches", &self.active_notches())
            .finish()
    }
}

impl HowlSuppressor {
    pub fn new(sample_rate: u32, mic_number: u32) -> Self {
        let sr = sample_rate.max(1);
        let hop_samples = ((sr as f32) * (HOP_MS / 1000.0)).round().max(1.0) as usize;

        let mut planner = FftPlanner::<f32>::new();
        let fwd_fft = planner.plan_fft_forward(FFT_LEN);
        let scratch_len = fwd_fft.get_inplace_scratch_len();

        let hann_window: Vec<f32> = (0..FFT_LEN)
            .map(|i| {
                0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_LEN as f32 - 1.0)).cos())
            })
            .collect();

        let recovery_samples = (DUCK_RECOVERY_SECS * sr as f64).max(1.0);
        let duck_recovery_step = 1.0 / recovery_samples;

        Self {
            sample_rate: sr,
            mic_number,
            hop_samples,
            hop_counter: 0,
            input_ring: vec![0.0f32; FFT_LEN],
            input_write_pos: 0,
            hann_window,
            fft_complex: vec![Complex::new(0.0, 0.0); FFT_LEN],
            fft_scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            fwd_fft,
            magnitudes: vec![0.0f32; FFT_LEN / 2 + 1],
            tracked_candidates: Vec::with_capacity(16),
            notches: std::array::from_fn(|_| NotchSlot::new()),
            event_sender: None,
            ceiling_db: 0.0,
            duck_gain: 1.0,
            duck_recovery_step,
            recent_rms: 0.0,
            duck_ref_rms: 0.0,
            last_duck_secs: None,
            last_sustain_duck_secs: f64::NEG_INFINITY,
            sum_sq: 0.0,
            sample_count: 0,
            elapsed_secs: 0.0,
        }
    }

    pub fn set_event_sender(&mut self, sender: Option<crossbeam_channel::Sender<VoiceProtectionEvent>>) {
        self.event_sender = sender;
    }

    pub fn set_mic_number(&mut self, mic_number: u32) {
        self.mic_number = mic_number;
    }

    pub fn ceiling_db(&self) -> f32 {
        self.ceiling_db
    }

    pub fn reset_ceiling(&mut self) {
        self.ceiling_db = 0.0;
        self.duck_gain = 1.0;
    }

    pub fn duck_gain(&self) -> f32 {
        self.duck_gain as f32
    }

    pub fn active_notches(&self) -> usize {
        self.notches.iter().filter(|n| n.active).count()
    }

    pub fn notches(&self) -> &[NotchSlot; MAX_NOTCHES] {
        &self.notches
    }

    pub fn magnitudes(&self) -> &[f32] {
        &self.magnitudes
    }

    pub fn trigger_emergency_duck(&mut self) {
        self.ceiling_db = (self.ceiling_db + CEILING_STEP_DB).max(CEILING_MIN_DB);
        let duck_target = 10.0f64.powf((self.ceiling_db + EMERGENCY_DUCK_DB) as f64 / 20.0);
        self.duck_gain = duck_target;
        if let Some(ref tx) = self.event_sender {
            let _ = tx.try_send(VoiceProtectionEvent {
                mic_number: self.mic_number,
                kind: VoiceProtectionKind::Duck,
            });
        }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        // Track RMS and buffer samples
        self.input_ring[self.input_write_pos] = x;
        self.input_write_pos = (self.input_write_pos + 1) % FFT_LEN;

        self.sum_sq += (x as f64) * (x as f64);
        self.sample_count += 1;
        self.hop_counter += 1;

        if self.hop_counter >= self.hop_samples {
            self.hop_counter = 0;
            self.recent_rms = (self.sum_sq / self.sample_count.max(1) as f64).sqrt() as f32;
            self.sum_sq = 0.0;
            self.sample_count = 0;
            self.elapsed_secs += self.hop_samples as f64 / self.sample_rate as f64;
            self.process_hop();
        }

        // Apply active notch filters in series
        let mut y = x;
        for notch in self.notches.iter_mut() {
            if notch.active {
                y = notch.filter.process(y);
            }
        }

        // Apply emergency duck gain with recovery towards current ceiling
        let target_ceiling_gain = 10.0f64.powf(self.ceiling_db as f64 / 20.0);
        if self.duck_gain < target_ceiling_gain {
            self.duck_gain = (self.duck_gain + self.duck_recovery_step).min(target_ceiling_gain);
        } else if self.duck_gain > target_ceiling_gain {
            self.duck_gain = target_ceiling_gain;
        }

        y * (self.duck_gain as f32)
    }

    fn process_hop(&mut self) {
        // Check notch release (10 s without peak) and post-notch duck (300 ms)
        let mut should_duck = false;
        for notch in self.notches.iter_mut() {
            if notch.active {
                if self.elapsed_secs - notch.last_seen_secs >= NOTCH_RELEASE_SECS {
                    notch.active = false;
                    notch.filter = Biquad::bypass();
                } else if !notch.checked_post_notch_duck
                    && self.elapsed_secs - notch.placed_secs >= 0.300
                {
                    notch.checked_post_notch_duck = true;
                    // If send level is still elevated/rising 300 ms post-notch, notching did not stop growth -> emergency duck
                    if self.recent_rms > notch.notch_level_rms * 0.5 || self.recent_rms >= 0.1 {
                        should_duck = true;
                    }
                }
            }
        }
        // While the send keeps growing after a duck, duck again every 300 ms, in 3 dB ceiling
        // steps down to -30 dB, until it stops (doc-35, component 5).
        if let Some(last) = self.last_duck_secs {
            if self.elapsed_secs - last >= DUCK_REPEAT_SECS {
                if self.recent_rms > self.duck_ref_rms * DUCK_GROWTH_RATIO {
                    should_duck = true;
                } else {
                    self.last_duck_secs = None;
                }
            }
        }
        // A howl that settled at a steady level: its notched frequency still stands as a narrow peak
        // a while after the notch, so duck again (doc-35, component 5).
        if self.elapsed_secs - self.last_sustain_duck_secs >= SUSTAINED_HOWL_SECS {
            let elapsed = self.elapsed_secs;
            let sustained = self.notches.iter().any(|n| {
                n.active
                    && n.checked_post_notch_duck
                    && elapsed - n.placed_secs >= SUSTAINED_HOWL_SECS
                    && elapsed - n.last_peak_secs <= 0.05
            });
            if sustained {
                should_duck = true;
                self.last_sustain_duck_secs = elapsed;
            }
        }
        if should_duck {
            self.trigger_emergency_duck();
            self.duck_ref_rms = self.recent_rms;
            self.last_duck_secs = Some(self.elapsed_secs);
        }

        // Window and compute 1024-point FFT
        let r_pos = self.input_write_pos;
        for i in 0..FFT_LEN {
            let sample = self.input_ring[(r_pos + i) % FFT_LEN];
            let w = self.hann_window[i];
            self.fft_complex[i] = Complex::new(sample * w, 0.0);
        }

        self.fwd_fft.process_with_scratch(&mut self.fft_complex, &mut self.fft_scratch);

        let num_bins = FFT_LEN / 2 + 1;
        let scale = 1.0 / FFT_LEN as f32;
        for k in 0..num_bins {
            let c = self.fft_complex[k];
            self.magnitudes[k] = (c.re * c.re + c.im * c.im).sqrt() * scale;
        }

        // Search for narrow peaks ~15 dB over neighbours in ~100 Hz .. 16 kHz
        let sr = self.sample_rate as f32;
        let bin_hz = sr / FFT_LEN as f32;
        let min_bin = ((100.0 / bin_hz).ceil() as usize).max(4);
        let max_bin = ((16_000.0 / bin_hz).floor() as usize).min(num_bins - 5);

        let mut hop_candidates = [(0usize, 0.0f32); 8];
        let mut num_hop_candidates = 0;

        for k in min_bin..=max_bin {
            let m = self.magnitudes[k];
            // Must be local peak and above quiet threshold (-54 dBFS = 0.002)
            if m > self.magnitudes[k - 1] && m > self.magnitudes[k + 1] && m >= 0.002 {
                let left_floor = (self.magnitudes[k - 4] + self.magnitudes[k - 3]) * 0.5;
                let right_floor = (self.magnitudes[k + 3] + self.magnitudes[k + 4]) * 0.5;
                let floor = (left_floor + right_floor) * 0.5;
                // Narrow peak: ~15 dB over neighbours (5.62x)
                if floor > 0.0 && (m / floor) >= 5.62 {
                    if num_hop_candidates < hop_candidates.len() {
                        let alpha = self.magnitudes[k - 1];
                        let beta = m;
                        let gamma = self.magnitudes[k + 1];
                        let denom = alpha - 2.0 * beta + gamma;
                        let delta = if denom.abs() > 1e-9 {
                            (0.5 * (alpha - gamma) / denom).clamp(-0.5, 0.5)
                        } else {
                            0.0
                        };
                        let freq = (k as f32 + delta) * bin_hz;
                        hop_candidates[num_hop_candidates] = (k, freq);
                        num_hop_candidates += 1;
                    }
                }
            }
        }

        // Update active notches' last_seen: a frequency is present if candidate matched or
        // if energy at the notch bin remains elevated (since active notch attenuates the peak)
        for notch in self.notches.iter_mut() {
            if notch.active {
                let k_notch = ((notch.center_hz / bin_hz).round() as usize).min(num_bins - 1);
                let mag = self.magnitudes[k_notch];
                let matched_candidate = hop_candidates[..num_hop_candidates]
                    .iter()
                    .any(|&(_, f)| (f - notch.center_hz).abs() <= bin_hz * 1.5);
                if matched_candidate || mag >= 0.002 {
                    notch.last_seen_secs = self.elapsed_secs;
                }
                if matched_candidate {
                    notch.last_peak_secs = self.elapsed_secs;
                }
            }
        }

        // Update candidate tracking with growth tracking
        let mut matched_existing = [false; 16];
        for &(k, f) in &hop_candidates[..num_hop_candidates] {
            let mag = self.magnitudes[k];
            let mut found = false;
            for (idx, c) in self.tracked_candidates.iter_mut().enumerate() {
                if c.bin.abs_diff(k) <= 1 {
                    c.bin = k;
                    c.freq_hz = f;
                    c.current_mag = mag;
                    c.hops_present += 1;
                    c.age_hops += 1;
                    // Update initial_mag at hop 4 after FFT window has fully filled with onset
                    if c.age_hops == 4 {
                        c.initial_mag = mag;
                    }
                    matched_existing[idx] = true;
                    found = true;
                    break;
                }
            }
            if !found && self.tracked_candidates.len() < 16 {
                self.tracked_candidates.push(TrackedCandidate {
                    bin: k,
                    freq_hz: f,
                    hops_present: 1,
                    initial_mag: mag,
                    current_mag: mag,
                    age_hops: 1,
                });
            }
        }

        for (idx, c) in self.tracked_candidates.iter_mut().enumerate() {
            if !matched_existing[idx] {
                c.age_hops += 1;
            }
        }

        // Check for howl condition: holds for 150 ms (15 hops) with net growth >= 5.0 dB post-onset
        let mut to_notch: Option<f32> = None;
        self.tracked_candidates.retain(|c| {
            if c.age_hops >= 15 {
                let growth_db = 20.0 * (c.current_mag / c.initial_mag.max(1e-6)).log10();
                if c.hops_present >= 12 {
                    if growth_db >= 5.0 {
                        to_notch = Some(c.freq_hz);
                        return false;
                    }
                }
                false // age exceeded 15 hops without meeting criteria
            } else {
                // Drop if missed more than 3 hops
                c.age_hops.saturating_sub(c.hops_present) <= 3
            }
        });

        if let Some(freq_hz) = to_notch {
            self.place_or_deepen_notch(freq_hz);
        }
    }

    fn place_or_deepen_notch(&mut self, freq_hz: f32) {
        let sr = self.sample_rate as f32;
        // Check if an existing notch can be deepened
        for notch in self.notches.iter_mut() {
            if notch.active && (notch.center_hz - freq_hz).abs() < notch.center_hz * 0.05 {
                if notch.gain_db > NOTCH_DEEPEN_GAIN_DB {
                    notch.gain_db = NOTCH_DEEPEN_GAIN_DB;
                    notch.filter = Biquad::peaking_eq(sr, notch.center_hz, NOTCH_Q, NOTCH_DEEPEN_GAIN_DB);
                    notch.last_seen_secs = self.elapsed_secs;
                    notch.placed_secs = self.elapsed_secs;
                    notch.notch_level_rms = self.recent_rms;
                    notch.checked_post_notch_duck = false;
                }
                notch.last_peak_secs = self.elapsed_secs;
                return;
            }
        }

        // Allocate a free slot or replace oldest
        let mut target_idx = None;
        for (i, notch) in self.notches.iter().enumerate() {
            if !notch.active {
                target_idx = Some(i);
                break;
            }
        }
        if target_idx.is_none() {
            let mut oldest_idx = 0;
            let mut oldest_time = f64::MAX;
            for (i, notch) in self.notches.iter().enumerate() {
                if notch.last_seen_secs < oldest_time {
                    oldest_time = notch.last_seen_secs;
                    oldest_idx = i;
                }
            }
            target_idx = Some(oldest_idx);
        }

        if let Some(idx) = target_idx {
            let notch = &mut self.notches[idx];
            notch.filter = Biquad::peaking_eq(sr, freq_hz, NOTCH_Q, NOTCH_INITIAL_GAIN_DB);
            notch.center_hz = freq_hz;
            notch.gain_db = NOTCH_INITIAL_GAIN_DB;
            notch.active = true;
            notch.last_seen_secs = self.elapsed_secs;
            notch.placed_secs = self.elapsed_secs;
            notch.notch_level_rms = self.recent_rms;
            notch.checked_post_notch_duck = false;
            notch.last_peak_secs = self.elapsed_secs;

            if let Some(ref tx) = self.event_sender {
                let _ = tx.try_send(VoiceProtectionEvent {
                    mic_number: self.mic_number,
                    kind: VoiceProtectionKind::Notch,
                });
            }
        }
    }
}
