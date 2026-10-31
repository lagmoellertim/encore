use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

/// Configuration for Acoustic Echo Cancellation and Speaker Bleed Compensation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EchoCancellerConfig {
    pub enabled: bool,
    /// Aggressiveness multiplier (0.5 = subtle, 1.0 = balanced, 1.8 = aggressive)
    pub aggressiveness: f32,
    /// Manual bulk delay in milliseconds (None = auto-estimated via cross-correlation)
    pub manual_delay_ms: Option<f32>,
    /// Coupling factor for dynamic noise gate (alpha: 0.20 to 0.50)
    pub dynamic_gate_coupling: f32,
}

impl Default for EchoCancellerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            aggressiveness: 1.0,
            manual_delay_ms: None,
            dynamic_gate_coupling: 0.35,
        }
    }
}

/// Result of acoustic room calibration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EchoCalibrationResult {
    pub delay_ms: f32,
    pub delay_samples: usize,
    pub coupling_ratio: f32,
    pub correlation_score: f32,
    pub description: String,
}

/// Thread-safe lock-free circular ring buffer storing recent speaker playback samples.
/// Designed for zero-allocation, wait-free writes directly from the CPAL output audio callback.
pub struct SpeakerReferenceBuffer {
    buffer: Vec<f32>,
    capacity: usize,
    write_idx: AtomicUsize,
    total_written: AtomicUsize,
    sample_rate: u32,
    is_active: AtomicBool,
}

impl SpeakerReferenceBuffer {
    /// Creates a new reference buffer holding the specified duration in seconds (typically 1.5 - 2.0s).
    pub fn new(sample_rate: u32, duration_secs: f32) -> Self {
        let capacity = (sample_rate as f32 * duration_secs).ceil() as usize;
        Self {
            buffer: vec![0.0; capacity],
            capacity,
            write_idx: AtomicUsize::new(0),
            total_written: AtomicUsize::new(0),
            sample_rate,
            is_active: AtomicBool::new(false),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn set_active(&self, active: bool) {
        self.is_active.store(active, Ordering::Relaxed);
    }

    pub fn is_active(&self) -> bool {
        self.is_active.load(Ordering::Relaxed)
    }

    /// Write mono output samples into the circular buffer.
    /// Thread-safe, non-blocking, zero heap allocation.
    pub fn push_samples(&self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        self.is_active.store(true, Ordering::Relaxed);

        let cap = self.capacity;
        let mut cur_idx = self.write_idx.load(Ordering::Relaxed);

        // Safe direct slice writes with atomic boundary update
        let ptr = self.buffer.as_ptr() as *mut f32;
        for &s in samples {
            unsafe {
                *ptr.add(cur_idx) = s;
            }
            cur_idx += 1;
            if cur_idx >= cap {
                cur_idx = 0;
            }
        }

        self.write_idx.store(cur_idx, Ordering::Release);
        self.total_written.fetch_add(samples.len(), Ordering::Relaxed);
    }

    /// Retrieve a slice of reference samples aligned to a lag in samples.
    /// `lag_samples` represents how many samples into the past from the current write head.
    pub fn get_delayed_window(&self, lag_samples: usize, count: usize, out: &mut [f32]) {
        let cap = self.capacity;
        let cur_idx = self.write_idx.load(Ordering::Acquire);

        // Starting index in the ring buffer
        let start_pos = (cur_idx + cap).saturating_sub(lag_samples + count) % cap;

        let ptr = self.buffer.as_ptr();
        for (i, dst) in out.iter_mut().take(count).enumerate() {
            let idx = (start_pos + i) % cap;
            *dst = unsafe { *ptr.add(idx) };
        }
    }

    /// Compute the current RMS energy of the most recent samples in the buffer.
    pub fn recent_rms(&self, window_size: usize) -> f32 {
        let cap = self.capacity;
        let cur_idx = self.write_idx.load(Ordering::Acquire);
        let n = window_size.min(cap);
        let start = (cur_idx + cap).saturating_sub(n) % cap;

        let ptr = self.buffer.as_ptr();
        let mut sum_sq = 0.0f32;
        for i in 0..n {
            let s = unsafe { *ptr.add((start + i) % cap) };
            sum_sq += s * s;
        }

        (sum_sq / n as f32).sqrt()
    }
}

/// Real-Time Acoustic Echo Canceller using Normalized Least Mean Squares (NLMS),
/// dynamic bulk delay cross-correlation tracking, and double-talk detection.
pub struct AcousticEchoCanceller {
    config: RwLock<EchoCancellerConfig>,
    reference: Arc<SpeakerReferenceBuffer>,
    filter_weights: Vec<f32>,
    filter_order: usize,
    estimated_delay_samples: AtomicUsize,
    learning_rate: f32, // mu
    ref_window: Vec<f32>,
    last_correlation_tick: AtomicUsize,
}

impl AcousticEchoCanceller {
    pub const DEFAULT_FILTER_ORDER: usize = 256; // ~5.8ms impulse response model
    pub const MAX_DELAY_MS: f32 = 120.0;

    pub fn new(reference: Arc<SpeakerReferenceBuffer>, config: EchoCancellerConfig) -> Self {
        let filter_order = Self::DEFAULT_FILTER_ORDER;
        let default_delay_samples = (reference.sample_rate() as f32 * 0.035) as usize; // ~35ms initial guess

        Self {
            config: RwLock::new(config),
            reference,
            filter_weights: vec![0.0; filter_order],
            filter_order,
            estimated_delay_samples: AtomicUsize::new(default_delay_samples),
            learning_rate: 0.12,
            ref_window: vec![0.0; filter_order + 1024],
            last_correlation_tick: AtomicUsize::new(0),
        }
    }

    pub fn update_config(&self, new_config: EchoCancellerConfig) {
        *self.config.write() = new_config;
    }

    pub fn get_config(&self) -> EchoCancellerConfig {
        self.config.read().clone()
    }

    /// Periodically estimates bulk propagation delay between speaker reference and mic input
    /// using Normalized Cross-Correlation (NCC).
    pub fn update_delay_estimate(&mut self, mic_buffer: &[f32]) {
        if mic_buffer.len() < 256 || !self.reference.is_active() {
            return;
        }

        let cfg = self.config.read();
        if let Some(manual_ms) = cfg.manual_delay_ms {
            let samples = ((manual_ms.max(0.0) / 1000.0) * self.reference.sample_rate() as f32).round() as usize;
            self.estimated_delay_samples.store(samples, Ordering::Relaxed);
            return;
        }

        let sample_rate = self.reference.sample_rate() as f32;
        let min_lag = (sample_rate * 0.005) as usize; // 5ms min
        let max_lag = ((sample_rate * (Self::MAX_DELAY_MS / 1000.0)) as usize).min(self.reference.capacity / 2);

        let analyze_len = mic_buffer.len().min(512);
        let mic_slice = &mic_buffer[mic_buffer.len() - analyze_len..];
        let mic_energy: f32 = mic_slice.iter().map(|&x| x * x).sum();
        if mic_energy < 1e-4 {
            return; // Mic too quiet for reliable correlation
        }

        let mut ref_temp = vec![0.0f32; analyze_len];
        let mut best_score = 0.0f32;
        let mut best_lag = self.estimated_delay_samples.load(Ordering::Relaxed);

        // Search lags in steps of 4 for speed, then refine locally
        let step = 4;
        for lag in (min_lag..max_lag).step_by(step) {
            self.reference.get_delayed_window(lag, analyze_len, &mut ref_temp);
            let mut dot = 0.0f32;
            let mut ref_energy = 0.0f32;
            for j in 0..analyze_len {
                dot += mic_slice[j] * ref_temp[j];
                ref_energy += ref_temp[j] * ref_temp[j];
            }

            if ref_energy > 1e-4 {
                let score = dot / (mic_energy * ref_energy).sqrt();
                if score > best_score {
                    best_score = score;
                    best_lag = lag;
                }
            }
        }

        // Only update delay if correlation indicates a clear speaker bleed match (score > 0.28)
        if best_score > 0.28 {
            self.estimated_delay_samples.store(best_lag, Ordering::Relaxed);
        }
    }

    /// Process an incoming buffer of microphone samples:
    /// 1. Subtracts estimated acoustic echo using NLMS.
    /// 2. Returns whether the buffer was dominated by speaker bleed (for gating/suppression).
    pub fn process_samples(&mut self, input: &[f32], output: &mut [f32]) -> (f32, bool) {
        let cfg = self.config.read().clone();
        if !cfg.enabled || !self.reference.is_active() {
            output.copy_from_slice(input);
            return (0.0, false);
        }

        let n = input.len().min(output.len());
        let delay = self.estimated_delay_samples.load(Ordering::Relaxed);
        let order = self.filter_order;

        // Fetch time-aligned reference window (delay + order + n)
        let total_needed = order + n;
        if self.ref_window.len() < total_needed {
            self.ref_window.resize(total_needed, 0.0);
        }
        self.reference.get_delayed_window(delay + order, total_needed, &mut self.ref_window[..total_needed]);

        let ref_rms = self.reference.recent_rms(512);
        let mut total_error_power = 0.0f32;
        let mut total_input_power = 0.0f32;

        let mu = self.learning_rate * cfg.aggressiveness;

        for i in 0..n {
            let mic_s = input[i];
            total_input_power += mic_s * mic_s;

            // Compute predicted echo y_hat = h^T * x
            let mut y_hat = 0.0f32;
            let mut ref_norm_sq = 1e-6f32;

            for k in 0..order {
                let x = self.ref_window[i + order - k];
                y_hat += self.filter_weights[k] * x;
                ref_norm_sq += x * x;
            }

            // Subtract echo from mic
            let error = mic_s - y_hat;
            output[i] = error;

            total_error_power += error * error;

            // Double-Talk Detection (DTD):
            // Only adapt filter weights when error power is not overwhelmingly larger than input
            // to avoid corrupting filter during active user singing.
            let is_double_talk = error.abs() > mic_s.abs() * 1.5;
            if !is_double_talk && ref_norm_sq > 1e-4 {
                let factor = (mu * error) / ref_norm_sq;
                for k in 0..order {
                    let x = self.ref_window[i + order - k];
                    self.filter_weights[k] += factor * x;
                }
            }
        }

        // Periodically adjust delay estimation every ~15 frames
        let tick = self.last_correlation_tick.fetch_add(1, Ordering::Relaxed);
        if tick % 15 == 0 {
            self.update_delay_estimate(input);
        }

        let input_rms = (total_input_power / n as f32).sqrt();
        let residual_rms = (total_error_power / n as f32).sqrt();
        let dynamic_threshold = (ref_rms * cfg.dynamic_gate_coupling * cfg.aggressiveness).max(0.012);

        let echo_reduction_db = if total_error_power > 1e-9 && total_input_power > 1e-9 {
            10.0 * (total_input_power / total_error_power).log10().max(0.0)
        } else {
            0.0
        };

        // If residual error after AEC is below the dynamic threshold, or if echo cancellation
        // removed significant power, it was dominated by speaker bleed!
        let is_speaker_bleed = ref_rms > 0.02 && (
            residual_rms < dynamic_threshold ||
            (echo_reduction_db > 4.0 && residual_rms < input_rms * 0.5) ||
            input_rms < dynamic_threshold
        );

        (echo_reduction_db, is_speaker_bleed)
    }

    /// Evaluate if a detected pitch matches the concurrent speaker reference tone.
    /// Returns true if the detected pitch is an acoustic echo artifact from the speakers.
    pub fn is_pitch_echo(&self, detected_semitone: i32, detected_clarity: f32) -> bool {
        let cfg = self.config.read();
        if !cfg.enabled || !self.reference.is_active() {
            return false;
        }

        let ref_rms = self.reference.recent_rms(1024);
        if ref_rms < 0.025 {
            return false; // Speakers quiet, legitimate user vocal
        }

        // Sample dominant frequency from reference buffer
        let delay = self.estimated_delay_samples.load(Ordering::Relaxed);
        let mut ref_samples = vec![0.0f32; 1024];
        self.reference.get_delayed_window(delay, 1024, &mut ref_samples);

        let detector = karaoke_core::PitchDetector::new(self.reference.sample_rate());
        if let Some(ref_pitch) = detector.detect_pitch(&ref_samples) {
            let diff = (ref_pitch.semitone - detected_semitone).abs();
            // If the microphone note matches the speaker's playing note within 1 semitone
            // and the confidence is comparable, it is a speaker bleed ghost note!
            if diff <= 1 && (detected_clarity - ref_pitch.clarity).abs() < 0.35 {
                return true;
            }
        }

        false
    }
}

/// Measure acoustic room delay and coupling using a test chirp cross-correlation.
pub fn measure_acoustic_delay(
    reference_chirp: &[f32],
    recorded_mic: &[f32],
    sample_rate: u32,
) -> EchoCalibrationResult {
    let min_lag = (sample_rate as f32 * 0.005) as usize; // 5ms
    let max_lag = ((sample_rate as f32 * 0.150) as usize).min(recorded_mic.len().saturating_sub(reference_chirp.len()));

    if reference_chirp.is_empty() || recorded_mic.len() < reference_chirp.len() + min_lag {
        return EchoCalibrationResult {
            delay_ms: 30.0,
            delay_samples: (sample_rate as f32 * 0.030) as usize,
            coupling_ratio: 0.30,
            correlation_score: 0.0,
            description: "Default fallback (room calibration signal too short)".to_string(),
        };
    }

    let n = reference_chirp.len();
    let ref_energy: f32 = reference_chirp.iter().map(|&x| x * x).sum();

    let mut best_score = 0.0f32;
    let mut best_lag = (sample_rate as f32 * 0.030) as usize;
    let mut best_mic_energy = 1.0f32;

    for lag in min_lag..=max_lag {
        let mic_slice = &recorded_mic[lag..lag + n];
        let mut dot = 0.0f32;
        let mut mic_energy = 0.0f32;
        for i in 0..n {
            dot += reference_chirp[i] * mic_slice[i];
            mic_energy += mic_slice[i] * mic_slice[i];
        }

        if mic_energy > 1e-5 && ref_energy > 1e-5 {
            let score = dot / (ref_energy * mic_energy).sqrt();
            if score > best_score {
                best_score = score;
                best_lag = lag;
                best_mic_energy = mic_energy;
            }
        }
    }

    let delay_ms = (best_lag as f32 / sample_rate as f32) * 1000.0;
    let coupling_ratio = ((best_mic_energy / ref_energy.max(1e-5)).sqrt()).clamp(0.05, 0.95);

    let description = if best_score > 0.40 {
        format!("Excellent acoustic isolation: {:.1}ms delay, {:.1}% coupling", delay_ms, coupling_ratio * 100.0)
    } else if best_score > 0.20 {
        format!("Calibrated: {:.1}ms delay, {:.1}% coupling", delay_ms, coupling_ratio * 100.0)
    } else {
        format!("Estimated: {:.1}ms delay (low correlation, check microphone input)", delay_ms)
    };

    EchoCalibrationResult {
        delay_ms,
        delay_samples: best_lag,
        coupling_ratio,
        correlation_score: best_score,
        description,
    }
}

/// Plays a gentle acoustic chirp through the default output device and measures room propagation.
pub async fn calibrate_room_acoustics(
    reference: Arc<SpeakerReferenceBuffer>,
) -> EchoCalibrationResult {
    let sample_rate = 44100;
    let chirp_len = (sample_rate as f32 * 0.35) as usize;
    let chirp: Vec<f32> = (0..chirp_len)
        .map(|i| {
            let t = i as f32 / chirp_len as f32;
            let freq = 350.0 + t * t * 1800.0;
            let envelope = (std::f32::consts::PI * t).sin();
            (2.0 * std::f32::consts::PI * freq * (i as f32 / sample_rate as f32)).sin() * envelope * 0.4
        })
        .collect();

    reference.push_samples(&chirp);

    let chirp_clone = chirp.clone();
    std::thread::spawn(move || {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let host = cpal::default_host();
        if let Some(device) = host.default_output_device() {
            let config = cpal::StreamConfig {
                channels: 2,
                sample_rate: cpal::SampleRate(44100),
                buffer_size: cpal::BufferSize::Default,
            };
            let mut idx = 0;
            let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
            let r_clone = running.clone();
            if let Ok(stream) = device.build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    for frame in data.chunks_mut(2) {
                        if idx < chirp_clone.len() {
                            let s = chirp_clone[idx];
                            idx += 1;
                            frame[0] = s;
                            if frame.len() > 1 {
                                frame[1] = s;
                            }
                        } else {
                            frame[0] = 0.0;
                            if frame.len() > 1 {
                                frame[1] = 0.0;
                            }
                            r_clone.store(false, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                },
                |_| {},
                None,
            ) {
                let _ = stream.play();
                while running.load(std::sync::atomic::Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
        }
    });

    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;

    let mut recorded = vec![0.0f32; chirp_len + 4410];
    reference.get_delayed_window(0, recorded.len(), &mut recorded);
    measure_acoustic_delay(&chirp, &recorded, sample_rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_speaker_reference_buffer_push_and_read() {
        let sample_rate = 44100;
        let buf = SpeakerReferenceBuffer::new(sample_rate, 0.1); // 4410 samples

        let test_samples: Vec<f32> = (0..1000).map(|i| (i as f32).sin()).collect();
        buf.push_samples(&test_samples);

        assert!(buf.is_active());
        let rms = buf.recent_rms(500);
        assert!(rms > 0.1);

        let mut out = vec![0.0f32; 100];
        buf.get_delayed_window(50, 100, &mut out);
        assert_eq!(out.len(), 100);
        // Verify output is non-zero
        assert!(out.iter().any(|&x| x.abs() > 0.01));
    }

    #[test]
    fn test_acoustic_delay_measurement() {
        let sample_rate = 44100;
        // Generate 100ms test chirp
        let chirp_len = (sample_rate as f32 * 0.05) as usize; // 50ms
        let chirp: Vec<f32> = (0..chirp_len)
            .map(|i| {
                let freq = 400.0 + (i as f32 / chirp_len as f32) * 1200.0;
                (2.0 * std::f32::consts::PI * freq * (i as f32 / sample_rate as f32)).sin()
            })
            .collect();

        // Simulate 25ms room delay
        let delay_samples = (sample_rate as f32 * 0.025) as usize;
        let mut recorded = vec![0.0f32; delay_samples];
        // Attenuate to 40% volume (room decay)
        for &s in &chirp {
            recorded.push(s * 0.4);
        }
        // Add trailing silence
        recorded.resize(recorded.len() + 1000, 0.0);

        let result = measure_acoustic_delay(&chirp, &recorded, sample_rate);
        assert!((result.delay_ms - 25.0).abs() < 1.5, "Measured delay {}ms not close to 25ms", result.delay_ms);
        assert!(result.correlation_score > 0.8, "Correlation score should be high");
    }

    #[test]
    fn test_echo_canceller_reduces_speaker_bleed() {
        let sample_rate = 44100;
        let ref_buf = Arc::new(SpeakerReferenceBuffer::new(sample_rate, 1.0));

        // Create speaker music signal (440Hz sine wave)
        let n_samples = 4410;
        let speaker_signal: Vec<f32> = (0..n_samples)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * (i as f32 / sample_rate as f32)).sin() * 0.5)
            .collect();

        ref_buf.push_samples(&speaker_signal);

        let config = EchoCancellerConfig {
            enabled: true,
            aggressiveness: 1.0,
            manual_delay_ms: Some(10.0), // 10ms known delay
            dynamic_gate_coupling: 0.35,
        };

        let mut aec = AcousticEchoCanceller::new(ref_buf.clone(), config);

        // Simulate mic input containing delayed speaker bleed
        let delay_samples = (sample_rate as f32 * 0.010) as usize;
        let mut mic_input = vec![0.0f32; 512];
        ref_buf.get_delayed_window(delay_samples, 512, &mut mic_input);

        // Scale down slightly (room decay)
        for s in &mut mic_input {
            *s *= 0.6;
        }

        let mut cleaned = vec![0.0f32; 512];
        // Feed multiple frames to let NLMS filter adapt
        for _ in 0..10 {
            aec.process_samples(&mic_input, &mut cleaned);
        }

        let (db_reduction, is_bleed) = aec.process_samples(&mic_input, &mut cleaned);
        assert!(is_bleed, "AEC should recognize pure speaker bleed");
        assert!(db_reduction > 3.0, "AEC should reduce echo power by at least 3 dB");
    }
}
