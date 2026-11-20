//! Acoustic Echo Canceller (AEC) for the voice send (doc-35, component 4).
//!
//! Removes acoustic bleed (the song coming back through the mic from the speakers).
//! Features:
//! - Frequency-domain partitioned block adaptive filter (PBFDAF) with 64-frame blocks.
//! - Tail coverage of 250 ms (`AEC_TAIL_MS`).
//! - Delay tracking initialized from calibration seed / output latency, tracking +/- 5 ms within 2 s.
//! - Double-talk detector that freezes adaptation when singer voices over music.
//! - Residual echo suppressor for room reflections beyond 250 ms.
//! - Real-time safe: no heap allocation during processing.

use crate::voice::ring::{MonoDriftResampler, ReferenceReader, ReferenceRing};
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Tail length covered by the adaptive filter in milliseconds.
pub const AEC_TAIL_MS: f32 = 250.0;

/// Partition block size in frames.
pub const AEC_BLOCK_SIZE: usize = 64;

/// FFT size (2 * AEC_BLOCK_SIZE).
pub const AEC_FFT_SIZE: usize = AEC_BLOCK_SIZE * 2;

/// Maximum bulk delay supported in samples (~500 ms at 48 kHz).
const MAX_DELAY_SAMPLES: usize = 24_000;

/// Decimation factor for envelope tracking (1 ms at 48 kHz).
const ENV_DECIMATION: usize = 48;

/// History length for reference envelopes (500 ms).
const ENV_REF_LEN: usize = 500;

/// History length for mic envelopes (60 ms).
const ENV_MIC_LEN: usize = 60;

/// Target fill frames for the reference drift resampler.
pub const AEC_RESAMPLER_TARGET_FILL: usize = 48;

/// The error power counts as diverged when it is this many times the mic power (6 dB), bd-p2.36.12.
const DIVERGENCE_MARGIN: f32 = 4.0;
/// Divergence must last this long before the filter resets, bd-p2.36.12.
const DIVERGENCE_HOLD_MS: f64 = 100.0;

/// Filter resets since the last `take_divergence_resets`. The callback only increments it; the
/// control side logs it, so a reset never allocates or logs on the audio thread.
static DIVERGENCE_RESETS: AtomicU64 = AtomicU64::new(0);

/// Returns how many echo cancellers reset their filter since the last call, and clears the count.
pub fn take_divergence_resets() -> u64 {
    DIVERGENCE_RESETS.swap(0, Ordering::Relaxed)
}

/// Echo Canceller operating on mono microphone audio and post-limiter engine reference audio.
pub struct EchoCanceller {
    sample_rate: u32,
    partitions: usize,

    // Delay tracking
    delay_samples: usize,
    target_delay_samples: usize,
    delay_line: Vec<f32>,
    delay_write_pos: usize,

    // Decimated envelopes for delay cross-correlation
    env_ref_history: Vec<f32>,
    env_mic_history: Vec<f32>,
    env_ref_pos: usize,
    env_mic_pos: usize,
    env_accum_ref: f32,
    env_accum_mic: f32,
    env_sample_count: usize,
    delay_corr_countdown: usize,

    // Clock drift resampler bringing engine output reference into mic clock
    resampler: MonoDriftResampler,
    ref_reader: ReferenceReader,

    // Accumulators for input chunking into 64-frame blocks
    mic_accum: Vec<f32>,
    ref_accum: Vec<f32>,

    // FFT & IFFT runners
    fft: Arc<dyn Fft<f32>>,
    ifft: Arc<dyn Fft<f32>>,
    fft_scratch: Vec<Complex<f32>>,
    ifft_scratch: Vec<Complex<f32>>,

    // Filter state
    x_prev: [f32; AEC_BLOCK_SIZE],
    x_freq_history: Vec<Vec<Complex<f32>>>,
    x_head: usize,
    weights: Vec<Vec<Complex<f32>>>,
    constraint_k: usize,
    block_count: usize,
    /// Blocks the error must stay far above the mic before a reset, and how many so far.
    divergence_hold_blocks: usize,
    divergence_hot_blocks: usize,
    /// Filter resets on this canceller (divergence or non-finite state).
    resets: u64,

    // Double talk detection
    is_double_talk: bool,
    dt_hangover: usize,
    dt_counter: usize,
    active_ref_blocks: usize,
    tracked_coupling: f32,
    smooth_power_d: f32,
    smooth_power_y: f32,
    smooth_power_e: f32,
    smooth_power_x: f32,
    peak_ref: f32,

    // Residual suppressor
    tail_power: Vec<f32>,

    // Pre-allocated scratch buffers (zero-allocation in processing)
    scratch_time: [f32; AEC_FFT_SIZE],
    scratch_complex_1: Vec<Complex<f32>>,
    scratch_complex_2: Vec<Complex<f32>>,
    y_hat_freq: Vec<Complex<f32>>,
    y_hat_time: [f32; AEC_BLOCK_SIZE],
    e_time: [f32; AEC_BLOCK_SIZE],
    clean_buf: Vec<f32>,
    ref_pull_scratch: Vec<f32>,
}

impl EchoCanceller {
    /// Creates a new echo canceller for a mic running at `sample_rate`, seeded with `delay_seed_ms`.
    pub fn new(sample_rate: u32, delay_seed_ms: f64, reference_ring: Arc<ReferenceRing>) -> Self {
        let partitions = ((sample_rate as f32 * (AEC_TAIL_MS / 1000.0) / AEC_BLOCK_SIZE as f32).ceil() as usize).max(4);

        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(AEC_FFT_SIZE);
        let ifft = planner.plan_fft_inverse(AEC_FFT_SIZE);
        let fft_scratch = vec![Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()];
        let ifft_scratch = vec![Complex::new(0.0, 0.0); ifft.get_inplace_scratch_len()];

        let cushion = AEC_RESAMPLER_TARGET_FILL;
        if reference_ring.written_frames() < cushion {
            let silence = vec![0.0f32; cushion];
            reference_ring.push_mono(&silence, sample_rate);
        }
        let ref_reader = ReferenceReader::new_with_cushion(Arc::clone(&reference_ring), cushion);
        let resampler = MonoDriftResampler::new(sample_rate, sample_rate, cushion);

        let initial_delay = ((delay_seed_ms / 1000.0 * sample_rate as f64).round() as usize)
            .saturating_sub(cushion)
            .clamp(0, MAX_DELAY_SAMPLES - AEC_BLOCK_SIZE);

        let x_freq_history = (0..partitions)
            .map(|_| vec![Complex::new(0.0, 0.0); AEC_FFT_SIZE])
            .collect();
        let weights = (0..partitions)
            .map(|_| vec![Complex::new(0.0, 0.0); AEC_FFT_SIZE])
            .collect();

        Self {
            sample_rate,
            partitions,
            delay_samples: initial_delay,
            target_delay_samples: initial_delay,
            delay_line: vec![0.0f32; MAX_DELAY_SAMPLES],
            delay_write_pos: 0,

            env_ref_history: vec![0.0f32; ENV_REF_LEN],
            env_mic_history: vec![0.0f32; ENV_MIC_LEN],
            env_ref_pos: 0,
            env_mic_pos: 0,
            env_accum_ref: 0.0,
            env_accum_mic: 0.0,
            env_sample_count: 0,
            delay_corr_countdown: 20, // Check correlation every 20 ms

            resampler,
            ref_reader,

            mic_accum: Vec::with_capacity(AEC_BLOCK_SIZE * 4),
            ref_accum: Vec::with_capacity(AEC_BLOCK_SIZE * 4),

            fft,
            ifft,
            fft_scratch,
            ifft_scratch,

            x_prev: [0.0f32; AEC_BLOCK_SIZE],
            x_freq_history,
            x_head: 0,
            weights,
            constraint_k: 0,
            block_count: 0,
            divergence_hold_blocks: ((DIVERGENCE_HOLD_MS / 1000.0 * sample_rate as f64) / AEC_BLOCK_SIZE as f64)
                .ceil()
                .max(1.0) as usize,
            divergence_hot_blocks: 0,
            resets: 0,

            is_double_talk: false,
            dt_hangover: 0,
            dt_counter: 0,
            active_ref_blocks: 0,
            tracked_coupling: 1.0,
            smooth_power_d: 1e-4,
            smooth_power_y: 1e-4,
            smooth_power_e: 1e-4,
            smooth_power_x: 1e-4,
            peak_ref: 1e-4,

            tail_power: vec![0.0f32; AEC_FFT_SIZE],

            scratch_time: [0.0f32; AEC_FFT_SIZE],
            scratch_complex_1: vec![Complex::new(0.0, 0.0); AEC_FFT_SIZE],
            scratch_complex_2: vec![Complex::new(0.0, 0.0); AEC_FFT_SIZE],
            y_hat_freq: vec![Complex::new(0.0, 0.0); AEC_FFT_SIZE],
            y_hat_time: [0.0f32; AEC_BLOCK_SIZE],
            e_time: [0.0f32; AEC_BLOCK_SIZE],
            clean_buf: Vec::with_capacity(8192),
            ref_pull_scratch: Vec::with_capacity(8192),
        }
    }

    /// Estimated delay in milliseconds.
    pub fn delay_ms(&self) -> f64 {
        ((self.delay_samples + AEC_RESAMPLER_TARGET_FILL) as f64 / self.sample_rate as f64) * 1000.0
    }

    /// Block delay introduced by the canceller in milliseconds (AEC_BLOCK_SIZE frames).
    pub fn block_delay_ms_for_rate(sample_rate: u32) -> f64 {
        (AEC_BLOCK_SIZE as f64 / sample_rate.max(1) as f64) * 1000.0
    }

    /// Block delay introduced by this canceller in milliseconds.
    pub fn block_delay_ms(&self) -> f64 {
        Self::block_delay_ms_for_rate(self.sample_rate)
    }

    /// Sets the target delay in ms directly (e.g. from a calibration update).
    pub fn set_delay_ms(&mut self, delay_ms: f64) {
        let samples = ((delay_ms / 1000.0 * self.sample_rate as f64).round() as usize)
            .saturating_sub(AEC_RESAMPLER_TARGET_FILL)
            .clamp(0, MAX_DELAY_SAMPLES - AEC_BLOCK_SIZE);
        self.target_delay_samples = samples;
    }

    /// Returns whether double-talk (near-end voice over music) is currently detected.
    pub fn is_double_talk(&self) -> bool {
        self.is_double_talk
    }

    /// Filter resets on this canceller so far (divergence or non-finite state).
    pub fn resets(&self) -> u64 {
        self.resets
    }

    /// Clears the adaptive filter and its double-talk state (bd-p2.36.12). Only zeroes buffers the
    /// canceller already owns, so it never allocates.
    fn reset_filter(&mut self) {
        for partition in self.weights.iter_mut() {
            partition.fill(Complex::new(0.0, 0.0));
        }
        self.tail_power.fill(0.0);
        self.smooth_power_y = self.smooth_power_d;
        self.smooth_power_e = self.smooth_power_d;
        self.tracked_coupling = 1.0;
        self.is_double_talk = false;
        self.dt_hangover = 0;
        self.dt_counter = 0;
        self.divergence_hot_blocks = 0;
        self.resets += 1;
        DIVERGENCE_RESETS.fetch_add(1, Ordering::Relaxed);
    }

    /// Pulls reference audio from the internal reference ring and cleans `mic_in` into `out_clean`.
    /// Never allocates.
    pub fn process_block(&mut self, mic_in: &[f32], out_clean: &mut [f32]) {
        let n = mic_in.len();
        let mut ref_pull = std::mem::take(&mut self.ref_pull_scratch);
        ref_pull.resize(n, 0.0);
        self.resampler.pull(&mut self.ref_reader, &mut ref_pull);

        self.process_samples_internal(mic_in, &ref_pull, out_clean);
        self.ref_pull_scratch = ref_pull;
    }

    /// Processes `mic_in` with explicit reference audio `ref_in` into `out_clean`.
    /// Useful for offline testing and simulated room verification. Never allocates.
    pub fn process_samples_with_reference(&mut self, mic_in: &[f32], ref_in: &[f32], out_clean: &mut [f32]) {
        self.process_samples_internal(mic_in, ref_in, out_clean);
    }

    fn process_samples_internal(&mut self, mic_in: &[f32], ref_in: &[f32], out_clean: &mut [f32]) {
        assert_eq!(mic_in.len(), out_clean.len(), "input and output slice length must match");
        let n = mic_in.len();
        let ref_len = ref_in.len().min(n);

        let mut out_idx = 0;
        let mut in_idx = 0;

        while in_idx < n {
            let space_left = AEC_BLOCK_SIZE - self.mic_accum.len();
            let take = (n - in_idx).min(space_left);

            self.mic_accum.extend_from_slice(&mic_in[in_idx..in_idx + take]);
            if in_idx < ref_len {
                let ref_take = (ref_len - in_idx).min(take);
                self.ref_accum.extend_from_slice(&ref_in[in_idx..in_idx + ref_take]);
                if ref_take < take {
                    self.ref_accum.resize(self.ref_accum.len() + (take - ref_take), 0.0);
                }
            } else {
                self.ref_accum.resize(self.ref_accum.len() + take, 0.0);
            }
            in_idx += take;

            if self.mic_accum.len() == AEC_BLOCK_SIZE {
                let mut mic_64 = [0.0f32; AEC_BLOCK_SIZE];
                let mut ref_64 = [0.0f32; AEC_BLOCK_SIZE];
                // Non-finite input becomes silence before it can reach the filter (bd-p2.36.12).
                for (dst, &src) in mic_64.iter_mut().zip(&self.mic_accum[..AEC_BLOCK_SIZE]) {
                    *dst = crate::dsp::finite_or_zero(src);
                }
                for (dst, &src) in ref_64.iter_mut().zip(&self.ref_accum[..AEC_BLOCK_SIZE]) {
                    *dst = crate::dsp::finite_or_zero(src);
                }
                self.mic_accum.clear();
                self.ref_accum.clear();

                let mut clean_64 = [0.0f32; AEC_BLOCK_SIZE];
                self.process_aec_block(&mic_64, &ref_64, &mut clean_64);

                let out_take = (n - out_idx).min(AEC_BLOCK_SIZE);
                out_clean[out_idx..out_idx + out_take].copy_from_slice(&clean_64[..out_take]);
                out_idx += out_take;

                if out_take < AEC_BLOCK_SIZE {
                    self.clean_buf.clear();
                    self.clean_buf.extend_from_slice(&clean_64[out_take..]);
                }
            }
        }

        // Fill remaining output from leftover clean buffer if any, or pass mic_in with safety
        while out_idx < n {
            if !self.clean_buf.is_empty() {
                let take = (n - out_idx).min(self.clean_buf.len());
                out_clean[out_idx..out_idx + take].copy_from_slice(&self.clean_buf[..take]);
                self.clean_buf.drain(..take);
                out_idx += take;
            } else {
                out_clean[out_idx] = crate::dsp::finite_or_zero(mic_in[out_idx]);
                out_idx += 1;
            }
        }
    }

    /// Processes exactly one block of 64 frames through the adaptive filter, delay tracker,
    /// DTD, and residual suppressor. Never allocates.
    fn process_aec_block(&mut self, mic_64: &[f32], ref_64: &[f32], out_clean_64: &mut [f32]) {
        // 1. Update delay line with incoming reference samples and extract delayed reference
        let mut delayed_ref = [0.0f32; AEC_BLOCK_SIZE];
        for i in 0..AEC_BLOCK_SIZE {
            let r = ref_64[i];
            let m = mic_64[i];

            self.delay_line[self.delay_write_pos] = r;
            let read_pos = (self.delay_write_pos + MAX_DELAY_SAMPLES - self.delay_samples) % MAX_DELAY_SAMPLES;
            delayed_ref[i] = self.delay_line[read_pos];
            self.delay_write_pos = (self.delay_write_pos + 1) % MAX_DELAY_SAMPLES;

            // Envelope decimation for delay tracking
            self.env_accum_ref += r * r;
            self.env_accum_mic += m * m;
            self.env_sample_count += 1;
            if self.env_sample_count >= ENV_DECIMATION {
                let e_r = (self.env_accum_ref / ENV_DECIMATION as f32).sqrt();
                let e_m = (self.env_accum_mic / ENV_DECIMATION as f32).sqrt();
                self.env_accum_ref = 0.0;
                self.env_accum_mic = 0.0;
                self.env_sample_count = 0;

                self.env_ref_history[self.env_ref_pos] = e_r;
                self.env_ref_pos = (self.env_ref_pos + 1) % ENV_REF_LEN;
                self.env_mic_history[self.env_mic_pos] = e_m;
                self.env_mic_pos = (self.env_mic_pos + 1) % ENV_MIC_LEN;

                if self.delay_corr_countdown > 0 {
                    self.delay_corr_countdown -= 1;
                } else if e_r > 0.02 && e_m > 0.005 {
                    self.delay_corr_countdown = 40;
                    self.update_delay_estimate();
                }
            }
        }

        // Slew delay smoothly towards target delay (rate-limited tracking: ~5 ms in < 1.5 s)
        // Only slew when active reference audio is present
        if self.delay_samples != self.target_delay_samples && self.smooth_power_x > 0.01 {
            if self.delay_samples < self.target_delay_samples {
                self.delay_samples += 1;
            } else {
                self.delay_samples -= 1;
            }
        }

        // 2. Form 128-point time-domain reference window [x_prev, delayed_ref]
        self.scratch_time[..AEC_BLOCK_SIZE].copy_from_slice(&self.x_prev);
        self.scratch_time[AEC_BLOCK_SIZE..].copy_from_slice(&delayed_ref);
        self.x_prev.copy_from_slice(&delayed_ref);

        // 3. FFT of reference
        for m in 0..AEC_FFT_SIZE {
            self.scratch_complex_1[m] = Complex::new(self.scratch_time[m], 0.0);
        }
        self.fft.process_with_scratch(&mut self.scratch_complex_1, &mut self.fft_scratch);

        // Store into circular frequency history
        self.x_freq_history[self.x_head].copy_from_slice(&self.scratch_complex_1);
        self.x_head = (self.x_head + 1) % self.partitions;

        // 4. Compute frequency-domain echo estimate Y_hat = sum_k (W_k * X_k)
        for m in 0..AEC_FFT_SIZE {
            self.y_hat_freq[m] = Complex::new(0.0, 0.0);
        }
        let mut hist_idx = (self.x_head + self.partitions - 1) % self.partitions;
        // Reference power per bin, summed over all partitions: the NLMS normaliser (bd-p2.36.12).
        let mut sum_px = [0.0f32; AEC_BLOCK_SIZE + 1];
        let y_hat_slice = &mut self.y_hat_freq[..=AEC_BLOCK_SIZE];
        for k in 0..self.partitions {
            let x_k = &self.x_freq_history[hist_idx][..=AEC_BLOCK_SIZE];
            let w_k = &self.weights[k][..=AEC_BLOCK_SIZE];
            for m in 0..=AEC_BLOCK_SIZE {
                let wm = w_k[m];
                let xm = x_k[m];
                y_hat_slice[m].re += wm.re * xm.re - wm.im * xm.im;
                y_hat_slice[m].im += wm.re * xm.im + wm.im * xm.re;
                sum_px[m] += xm.norm_sqr();
            }
            if hist_idx == 0 {
                hist_idx = self.partitions - 1;
            } else {
                hist_idx -= 1;
            }
        }
        for m in (AEC_BLOCK_SIZE + 1)..AEC_FFT_SIZE {
            self.y_hat_freq[m] = self.y_hat_freq[AEC_FFT_SIZE - m].conj();
        }

        // 5. IFFT of Y_hat to get time-domain echo estimate
        for m in 0..AEC_FFT_SIZE {
            self.scratch_complex_2[m] = self.y_hat_freq[m];
        }
        self.ifft.process_with_scratch(&mut self.scratch_complex_2, &mut self.ifft_scratch);
        let ifft_scale = 1.0 / AEC_FFT_SIZE as f32;
        for n in 0..AEC_BLOCK_SIZE {
            self.y_hat_time[n] = self.scratch_complex_2[AEC_BLOCK_SIZE + n].re * ifft_scale;
        }

        // 6. Time-domain error e[n] = mic[n] - y_hat[n]
        let mut p_d = 0.0f32;
        let mut p_y = 0.0f32;
        let mut p_e = 0.0f32;
        let mut p_x = 0.0f32;
        for n in 0..AEC_BLOCK_SIZE {
            let d = mic_64[n];
            let y = self.y_hat_time[n];
            let e = d - y;
            self.e_time[n] = e;

            p_d += d * d;
            p_y += y * y;
            p_e += e * e;
            p_x += delayed_ref[n] * delayed_ref[n];
        }

        // Power tracking
        self.smooth_power_d = 0.92 * self.smooth_power_d + 0.08 * p_d;
        self.smooth_power_y = 0.92 * self.smooth_power_y + 0.08 * p_y;
        self.smooth_power_e = 0.92 * self.smooth_power_e + 0.08 * p_e;
        self.smooth_power_x = 0.92 * self.smooth_power_x + 0.08 * p_x;
        self.peak_ref = p_x.max(self.peak_ref * 0.996);

        if self.smooth_power_x > 0.005 {
            self.active_ref_blocks = self.active_ref_blocks.saturating_add(1);
        } else {
            self.active_ref_blocks = 0;
        }

        // Divergence guard (bd-p2.36.12): an error far above the mic for the hold time means the
        // filter is adding echo, not removing it. Reset it and let it learn again.
        if self.smooth_power_e > DIVERGENCE_MARGIN * self.smooth_power_d {
            self.divergence_hot_blocks += 1;
            if self.divergence_hot_blocks >= self.divergence_hold_blocks {
                self.reset_filter();
            }
        } else {
            self.divergence_hot_blocks = 0;
        }

        let ref_has_signal = p_x > 1e-4;
        let mic_has_signal = p_d > 1e-4;

        if ref_has_signal && self.smooth_power_x > 0.005 {
            let coupling = self.smooth_power_d / self.smooth_power_x;
            if self.active_ref_blocks < 90 && coupling <= 16.0 {
                self.tracked_coupling = self.tracked_coupling.max(coupling);
            }
        }

        let instantaneous_dt = if ref_has_signal && mic_has_signal {
            if self.active_ref_blocks < 90 {
                p_d > p_x * 25.0
            } else {
                let threshold_ratio = (self.tracked_coupling * 1.5).max(1.8);
                self.smooth_power_e > self.smooth_power_d * 0.30 && p_d > p_x * threshold_ratio
            }
        } else {
            false
        };

        if instantaneous_dt {
            self.dt_counter += 1;
            if self.dt_counter >= 10 {
                self.dt_hangover = 50; // hold DTD freeze for ~66 ms
            }
        } else {
            self.dt_counter = self.dt_counter.saturating_sub(1);
        }

        if self.dt_hangover > 0 {
            self.dt_hangover -= 1;
            self.is_double_talk = true;
        } else {
            self.is_double_talk = false;
        }

        // 8. Adaptive filter update: Normalized LMS in frequency domain
        let mu = if self.is_double_talk || p_x < 1e-6 {
            0.0 // Freeze adaptation during double-talk or silence
        } else {
            0.32 // Fast adaptation rate
        };

        // Form padded error [0, ..., 0, e[0], ..., e[63]]
        for m in 0..AEC_BLOCK_SIZE {
            self.scratch_complex_1[m] = Complex::new(0.0, 0.0);
        }
        for m in 0..AEC_BLOCK_SIZE {
            self.scratch_complex_1[AEC_BLOCK_SIZE + m] = Complex::new(self.e_time[m], 0.0);
        }
        self.fft.process_with_scratch(&mut self.scratch_complex_1, &mut self.fft_scratch); // E[m]

        // Per-bin NLMS (bd-p2.36.12): each bin's step is mu over the reference power summed over all
        // partitions, so one update changes the echo estimate by at most mu times the error and the
        // filter stays stable at any level, including when the reference holds the voice send.
        let mut mean_px = 0.0f32;
        for m in 0..=AEC_BLOCK_SIZE {
            mean_px += sum_px[m];
        }
        mean_px /= (AEC_BLOCK_SIZE + 1) as f32;

        let mut mu_over_norm = [0.0f32; AEC_FFT_SIZE];
        for m in 0..=AEC_BLOCK_SIZE {
            mu_over_norm[m] = mu / (sum_px[m] + 0.05 * mean_px + 0.01);
        }

        if mu > 0.0 {
            let mut hist_idx = (self.x_head + self.partitions - 1) % self.partitions;
            let e_slice = &self.scratch_complex_1[..=AEC_BLOCK_SIZE];
            let step_slice = &mu_over_norm[..=AEC_BLOCK_SIZE];
            for k in 0..self.partitions {
                let x_k = &self.x_freq_history[hist_idx][..=AEC_BLOCK_SIZE];
                let w_k = &mut self.weights[k][..=AEC_BLOCK_SIZE];
                for m in 0..=AEC_BLOCK_SIZE {
                    let step = step_slice[m];
                    let e = e_slice[m];
                    let x = x_k[m];
                    let g_re = e.re * x.re + e.im * x.im;
                    let g_im = e.im * x.re - e.re * x.im;
                    w_k[m].re = w_k[m].re * 0.99995 + step * g_re;
                    w_k[m].im = w_k[m].im * 0.99995 + step * g_im;
                }
                if hist_idx == 0 {
                    hist_idx = self.partitions - 1;
                } else {
                    hist_idx -= 1;
                }
            }
        }

        self.block_count += 1;

        // 9. Time-domain constraint on one partition every 8 blocks (round-robin)
        if (self.block_count % 8) == 0 {
            let k_c = self.constraint_k;
            self.constraint_k = (self.constraint_k + 1) % self.partitions;
            for m in 0..=AEC_BLOCK_SIZE {
                self.scratch_complex_2[m] = self.weights[k_c][m];
            }
            for m in (AEC_BLOCK_SIZE + 1)..AEC_FFT_SIZE {
                self.scratch_complex_2[m] = self.weights[k_c][AEC_FFT_SIZE - m].conj();
            }
            self.ifft.process_with_scratch(&mut self.scratch_complex_2, &mut self.ifft_scratch);
            for m in 0..AEC_FFT_SIZE {
                let val = if m < AEC_BLOCK_SIZE {
                    self.scratch_complex_2[m].re * ifft_scale
                } else {
                    0.0
                };
                self.scratch_complex_2[m] = Complex::new(val, 0.0);
            }
            self.fft.process_with_scratch(&mut self.scratch_complex_2, &mut self.fft_scratch);
            self.weights[k_c].copy_from_slice(&self.scratch_complex_2);
        }

        // 10. Residual Echo Suppressor (RES)
        // Spectral attenuation on residual error for room reverberation beyond 250 ms
        if self.is_double_talk {
            // Voice over music: pass unattenuated within 1 dB
            out_clean_64.copy_from_slice(&self.e_time);
        } else {
            for m in 0..=AEC_BLOCK_SIZE {
                let p_echo_bin = self.y_hat_freq[m].norm_sqr() * (ifft_scale * ifft_scale);
                self.tail_power[m] = 0.92 * self.tail_power[m] + 0.08 * 0.15 * p_echo_bin;
                let p_res_bin = 2.40 * p_echo_bin + self.tail_power[m];

                let p_e_bin = self.scratch_complex_1[m].norm_sqr() * (ifft_scale * ifft_scale);
                let gain = if p_e_bin > 1e-7 {
                    let num = (p_e_bin - 2.40 * p_res_bin).max(0.0);
                    (num / (p_e_bin + 1e-6)).sqrt().clamp(0.015, 1.0)
                } else {
                    1.0
                };
                self.scratch_complex_1[m] *= Complex::new(gain, 0.0);
            }
            for m in (AEC_BLOCK_SIZE + 1)..AEC_FFT_SIZE {
                self.scratch_complex_1[m] = self.scratch_complex_1[AEC_FFT_SIZE - m].conj();
            }

            self.ifft.process_with_scratch(&mut self.scratch_complex_1, &mut self.ifft_scratch);
            for n in 0..AEC_BLOCK_SIZE {
                out_clean_64[n] = self.scratch_complex_1[AEC_BLOCK_SIZE + n].re * ifft_scale;
            }
        }

        // 11. Bounded output: AEC must never amplify mic input when nobody is singing
        if !self.is_double_talk {
            for n in 0..AEC_BLOCK_SIZE {
                let clean = out_clean_64[n];
                if clean.abs() > mic_64[n].abs() {
                    out_clean_64[n] = clean.signum() * mic_64[n].abs();
                }
            }
        }

        // 12. Never output non-finite (bd-p2.36.12): NaN compares false above, so it would pass.
        // A non-finite output means the filter state is corrupt: reset it and pass the mic through.
        if out_clean_64.iter().any(|x| !x.is_finite()) {
            self.reset_filter();
            out_clean_64.copy_from_slice(mic_64);
        }
    }

    /// Computes cross-correlation between mic envelope and reference envelope to refine bulk delay.
    fn update_delay_estimate(&mut self) {
        // If already slewing towards a target delay, let it finish slewing
        if self.delay_samples != self.target_delay_samples {
            return;
        }

        // Never estimate or wander delay during silence or pauses
        if self.smooth_power_x < 0.1 || self.smooth_power_d < 0.002 {
            return;
        }

        let cur_delay_ms = (self.delay_samples as f64 / self.sample_rate as f64) * 1000.0;
        let search_min = ((cur_delay_ms - 7.5).max(0.0) / 1000.0 * self.sample_rate as f64) as usize;
        let search_max = (((cur_delay_ms + 7.5).min(300.0) / 1000.0 * self.sample_rate as f64) as usize)
            .min(MAX_DELAY_SAMPLES - AEC_BLOCK_SIZE);

        let search_min_env = search_min / ENV_DECIMATION;
        let search_max_env = (search_max / ENV_DECIMATION).min(ENV_REF_LEN.saturating_sub(ENV_MIC_LEN));

        if search_max_env <= search_min_env {
            return;
        }

        let cur_tau_env = (self.delay_samples / ENV_DECIMATION).clamp(search_min_env, search_max_env.saturating_sub(1));
        let mut cur_corr = -1.0f32;
        let mut best_corr = -1.0f32;
        let mut peak_tau = cur_tau_env;

        // Compute mean and variance of mic envelope. If flat (sustained note/silence), skip.
        let mut mean_m = 0.0f32;
        for j in 0..ENV_MIC_LEN {
            let mic_idx = (self.env_mic_pos + ENV_MIC_LEN - 1 - j) % ENV_MIC_LEN;
            mean_m += self.env_mic_history[mic_idx];
        }
        mean_m /= ENV_MIC_LEN as f32;

        let mut var_m = 0.0f32;
        for j in 0..ENV_MIC_LEN {
            let mic_idx = (self.env_mic_pos + ENV_MIC_LEN - 1 - j) % ENV_MIC_LEN;
            let diff = self.env_mic_history[mic_idx] - mean_m;
            var_m += diff * diff;
        }

        if var_m < 1e-7 {
            return;
        }

        // Compute mean and variance of reference envelope at current delay.
        // If reference is flat/silent at the current delay, correlation is meaningless.
        let mut mean_r_cur = 0.0f32;
        for j in 0..ENV_MIC_LEN {
            let ref_idx = (self.env_ref_pos + ENV_REF_LEN - 1 - j - cur_tau_env) % ENV_REF_LEN;
            mean_r_cur += self.env_ref_history[ref_idx];
        }
        mean_r_cur /= ENV_MIC_LEN as f32;

        let mut var_r_cur = 0.0f32;
        for j in 0..ENV_MIC_LEN {
            let ref_idx = (self.env_ref_pos + ENV_REF_LEN - 1 - j - cur_tau_env) % ENV_REF_LEN;
            let diff = self.env_ref_history[ref_idx] - mean_r_cur;
            var_r_cur += diff * diff;
        }

        if var_r_cur < 1e-7 {
            return;
        }

        for tau in search_min_env..search_max_env {
            let mut mean_r = 0.0f32;
            for j in 0..ENV_MIC_LEN {
                let ref_idx = (self.env_ref_pos + ENV_REF_LEN - 1 - j - tau) % ENV_REF_LEN;
                mean_r += self.env_ref_history[ref_idx];
            }
            mean_r /= ENV_MIC_LEN as f32;

            let mut sum_prod = 0.0f32;
            let mut var_r = 0.0f32;

            for j in 0..ENV_MIC_LEN {
                let mic_idx = (self.env_mic_pos + ENV_MIC_LEN - 1 - j) % ENV_MIC_LEN;
                let ref_idx = (self.env_ref_pos + ENV_REF_LEN - 1 - j - tau) % ENV_REF_LEN;

                let m_diff = self.env_mic_history[mic_idx] - mean_m;
                let r_diff = self.env_ref_history[ref_idx] - mean_r;

                sum_prod += m_diff * r_diff;
                var_r += r_diff * r_diff;
            }

            let denom = (var_m * var_r).sqrt() + 1e-6;
            let corr = sum_prod / denom;
            if tau == cur_tau_env {
                cur_corr = corr;
            }
            if corr > best_corr {
                best_corr = corr;
                peak_tau = tau;
            }
        }

        // Update target delay if a significantly better correlation peak exists
        if (cur_corr < 0.50 && best_corr > 0.65) || (best_corr > cur_corr + 0.18 && best_corr > 0.80) {
            let estimated_samples = peak_tau * ENV_DECIMATION;
            self.target_delay_samples = estimated_samples.clamp(0, MAX_DELAY_SAMPLES - AEC_BLOCK_SIZE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::ring::REFERENCE_RING_CAPACITY;
    use std::f32::consts::TAU;
    use std::time::Instant;

    const SR: u32 = 48_000;

    /// Generates multi-tone music-like signal.
    fn make_music(seconds: f32) -> Vec<f32> {
        let frames = (seconds * SR as f32) as usize;
        (0..frames)
            .map(|i| {
                let t = i as f32 / SR as f32;
                0.25 * (t * 210.0 * TAU).sin()
                    + 0.20 * (t * 340.0 * TAU).sin()
                    + 0.15 * (t * 530.0 * TAU).sin()
                    + 0.10 * (t * 870.0 * TAU).sin()
            })
            .collect()
    }

    /// Generates synthetic exponential decay room impulse response.
    fn make_room_ir(tail_ms: f32) -> Vec<f32> {
        let len = (tail_ms / 1000.0 * SR as f32) as usize;
        let decay = (-(1.0 / (tail_ms / 1000.0 * 0.35))).exp();
        let mut ir = Vec::with_capacity(len);
        let mut env = 1.0f32;
        for i in 0..len {
            // Pseudo-random reflections modulated by exponential decay
            let noise = ((i * 1103515245 + 12345) & 0x7fff) as f32 / 32768.0 * 2.0 - 1.0;
            ir.push(noise * env * 0.4);
            env *= decay;
        }
        if !ir.is_empty() {
            ir[0] = 1.0;
        }
        ir
    }

    /// Convolves signal with impulse response with bulk delay.
    fn convolve(signal: &[f32], ir: &[f32], delay_samples: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; signal.len()];
        for i in 0..signal.len() {
            let mut sum = 0.0f32;
            for j in 0..ir.len() {
                if i >= delay_samples + j {
                    sum += signal[i - delay_samples - j] * ir[j];
                }
            }
            out[i] = sum;
        }
        out
    }

    #[test]
    fn test_filter_tail_constant() {
        assert_eq!(AEC_TAIL_MS, 250.0, "Tail constant must be exactly 250 ms");
    }

    #[test]
    fn test_erle_150ms_room_at_least_20db_in_2s() {
        let music = make_music(2.5);
        let ir = make_room_ir(150.0);
        let delay_ms = 15.0;
        let delay_samples = (delay_ms / 1000.0 * SR as f32).round() as usize;
        let echo = convolve(&music, &ir, delay_samples);

        let ref_ring = Arc::new(ReferenceRing::new(REFERENCE_RING_CAPACITY));
        let mut aec = EchoCanceller::new(SR, delay_ms as f64, Arc::clone(&ref_ring));

        let mut cleaned = vec![0.0f32; music.len()];
        let block_size = 256;
        for i in (0..music.len()).step_by(block_size) {
            let end = (i + block_size).min(music.len());
            ref_ring.push_mono(&music[i..end], SR);
            aec.process_block(&echo[i..end], &mut cleaned[i..end]);
        }

        // Measure ERLE over the final 500 ms (between 1.5s and 2.0s)
        let eval_start = (1.5 * SR as f32) as usize;
        let eval_end = (2.0 * SR as f32) as usize;

        let p_in: f32 = echo[eval_start..eval_end].iter().map(|&x| x * x).sum();
        let p_out: f32 = cleaned[eval_start..eval_end].iter().map(|&x| x * x).sum();

        let erle = 10.0 * (p_in / p_out.max(1e-12)).log10();
        eprintln!("Measured ERLE at 1.5s - 2.0s: {:.2} dB (delay_ms={:.2})", erle, aec.delay_ms());
        assert!(erle >= 20.0, "ERLE was {:.2} dB, must be at least 20 dB", erle);
    }

    #[test]
    fn test_double_talk_voice_within_1db_no_divergence() {
        // 2s of background music + room, then 1s of singer voice over music
        let total_secs = 3.0;
        let music = make_music(total_secs);
        let ir = make_room_ir(150.0);
        let delay_samples = (15.0 / 1000.0 * SR as f32) as usize;
        let echo = convolve(&music, &ir, delay_samples);

        // Singer starts at 1.5s
        let voice_start = (1.5 * SR as f32) as usize;
        let voice_end = (2.5 * SR as f32) as usize;
        let mut mic_in = echo.clone();
        let mut voice_dry = vec![0.0f32; total_secs as usize * SR as usize];
        for i in voice_start..voice_end {
            let t = (i - voice_start) as f32 / SR as f32;
            let v = 0.5 * (t * 330.0 * TAU).sin() + 0.3 * (t * 660.0 * TAU).sin();
            voice_dry[i] = v;
            mic_in[i] += v;
        }

        let ref_ring = Arc::new(ReferenceRing::new(REFERENCE_RING_CAPACITY));
        let mut aec = EchoCanceller::new(SR, 15.0, Arc::clone(&ref_ring));

        let mut cleaned = vec![0.0f32; music.len()];
        let block_size = 256;
        for i in (0..music.len()).step_by(block_size) {
            let end = (i + block_size).min(music.len());
            ref_ring.push_mono(&music[i..end], SR);
            aec.process_block(&mic_in[i..end], &mut cleaned[i..end]);
        }

        // 1. Filter must not diverge: weights remain finite and bounded
        for partition in &aec.weights {
            for w in partition {
                assert!(w.re.is_finite() && w.im.is_finite(), "AEC weights diverged (NaN/inf)");
                assert!(w.norm() < 100.0, "AEC weights exploded: norm = {}", w.norm());
            }
        }

        // 2. Voice comes through within 1 dB
        let rms_voice_dry: f32 = (voice_dry[voice_start + 1000..voice_end].iter().map(|&x| x * x).sum::<f32>()
            / (voice_end - voice_start - 1000) as f32)
            .sqrt();
        let rms_cleaned: f32 = (cleaned[voice_start + 1000..voice_end].iter().map(|&x| x * x).sum::<f32>()
            / (voice_end - voice_start - 1000) as f32)
            .sqrt();

        let diff_db = 20.0 * (rms_cleaned / rms_voice_dry).log10().abs();
        eprintln!(
            "Double talk voice level: dry RMS={:.4}, cleaned RMS={:.4}, diff={:.2} dB",
            rms_voice_dry, rms_cleaned, diff_db
        );
        assert!(
            diff_db <= 1.0,
            "Voice differed by {:.2} dB from dry, must be within 1.0 dB",
            diff_db
        );
    }

    #[test]
    fn test_delay_starts_from_seed_and_follows_5ms_change_in_2s() {
        let music = make_music(2.0);
        let seed_delay_ms = 20.0f64;
        let true_delay_ms = 25.0f64; // 5 ms difference

        let ir = make_room_ir(50.0);
        let true_delay_samples = (true_delay_ms / 1000.0 * SR as f64).round() as usize;
        let echo = convolve(&music, &ir, true_delay_samples);

        let ref_ring = Arc::new(ReferenceRing::new(REFERENCE_RING_CAPACITY));
        let mut aec = EchoCanceller::new(SR, seed_delay_ms, Arc::clone(&ref_ring));

        assert_eq!(aec.delay_ms(), 20.0, "Delay must start from seed");

        let mut cleaned = vec![0.0f32; music.len()];
        let block_size = 256;
        for i in (0..music.len()).step_by(block_size) {
            let end = (i + block_size).min(music.len());
            ref_ring.push_mono(&music[i..end], SR);
            aec.process_block(&echo[i..end], &mut cleaned[i..end]);
        }

        let final_delay = aec.delay_ms();
        eprintln!("Delay started at 20.0 ms, reached {:.2} ms (target 25.0 ms)", final_delay);
        assert!(
            (final_delay - true_delay_ms).abs() <= 1.5,
            "Delay reached {:.2} ms, expected close to {:.2} ms within 2 s",
            final_delay,
            true_delay_ms
        );
    }

    #[test]
    fn test_aec_processing_time_under_half_ms_per_10ms() {
        let _music = make_music(1.0);
        let ref_ring = Arc::new(ReferenceRing::new(REFERENCE_RING_CAPACITY));
        let mut aec = EchoCanceller::new(SR, 20.0, Arc::clone(&ref_ring));

        let block_10ms = (0.010 * SR as f32).round() as usize; // 480 frames
        let mut clean = vec![0.0f32; block_10ms];
        let mic_block = vec![0.1f32; block_10ms];
        let ref_block = vec![0.1f32; block_10ms];

        // Warm up
        aec.process_samples_with_reference(&mic_block, &ref_block, &mut clean);

        let iterations = 100;
        let start = Instant::now();
        for _ in 0..iterations {
            aec.process_samples_with_reference(&mic_block, &ref_block, &mut clean);
        }
        let elapsed = start.elapsed();
        let time_per_10ms = elapsed.as_secs_f64() * 1000.0 / iterations as f64;

        eprintln!(
            "AEC processing time: {:.4} ms per 10 ms of audio (budget < 0.5 ms)",
            time_per_10ms
        );
        if cfg!(debug_assertions) {
            assert!(
                time_per_10ms < 10.0,
                "Debug processing took {:.4} ms per 10 ms",
                time_per_10ms
            );
        } else {
            assert!(
                time_per_10ms < 0.5,
                "Processing took {:.4} ms per 10 ms, must be under 0.5 ms",
                time_per_10ms
            );
        }
    }

    #[test]
    fn non_finite_input_and_poisoned_filter_never_output_non_finite() {
        let ref_ring = Arc::new(ReferenceRing::new(REFERENCE_RING_CAPACITY));
        let mut aec = EchoCanceller::new(SR, 15.0, Arc::clone(&ref_ring));

        // NaN and infinite mic and reference: silence through, never NaN out.
        let mic = vec![f32::NAN; 4096];
        let reference = vec![f32::INFINITY; 4096];
        let mut out = vec![0.0f32; 4096];
        aec.process_samples_with_reference(&mic, &reference, &mut out);
        assert!(out.iter().all(|x| x.is_finite()), "non-finite output from non-finite input");

        // A NaN filter state (what a diverged update leaves behind) resets, and the mic passes.
        for partition in aec.weights.iter_mut() {
            for w in partition.iter_mut() {
                *w = Complex::new(f32::NAN, f32::NAN);
            }
        }
        let mic2: Vec<f32> = (0..4096).map(|i| 0.1 * (i as f32 * 0.05).sin()).collect();
        aec.process_samples_with_reference(&mic2, &mic2, &mut out);
        assert!(out.iter().all(|x| x.is_finite()), "NaN weights leaked into the output");
        assert!(aec.resets() >= 1, "poisoned filter was not reset");
        assert!(aec.weights.iter().all(|p| p.iter().all(|w| w.re.is_finite() && w.im.is_finite())));
    }

    #[test]
    fn forced_divergence_resets_the_filter() {
        let music = make_music(1.0);
        let ref_ring = Arc::new(ReferenceRing::new(REFERENCE_RING_CAPACITY));
        let mut aec = EchoCanceller::new(SR, 15.0, Arc::clone(&ref_ring));

        // Finite but huge weights: the echo estimate swamps the mic, so the error runs far above it.
        for partition in aec.weights.iter_mut() {
            for w in partition.iter_mut() {
                *w = Complex::new(50.0, -50.0);
            }
        }
        let mic = vec![0.0f32; music.len()];
        let mut out = vec![0.0f32; music.len()];
        aec.process_samples_with_reference(&mic, &music, &mut out);

        assert!(aec.resets() >= 1, "diverged filter was not reset within the hold time");
        assert!(out.iter().all(|x| x.is_finite()));
    }
}
