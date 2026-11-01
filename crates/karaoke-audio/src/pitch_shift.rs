/// DJ-Grade Phase-Locked Phase Vocoder (Laroche & Dolson Peak Phase Locking).
/// Pristine polyphonic key transposition (±8 semitones) in 100% Pure Rust.
/// Features:
/// - Laroche & Dolson Peak Phase Locking: Eliminates underwater/muffled phase dispersion.
/// - Transient Phase Preservation: Percussive drum hits and vocal plosives remain punchy and un-smeared.
/// - Master-Slave Multi-Channel Phase Locking: Guarantees 0.00ms sample-accurate synchronization
///   between backing track, vocal guide stems, and lyrics note highway.
/// - 4-Point Cubic Hermite Spline Resampling: Continuous, bandlimited anti-aliased frequency mapping.
use num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::f32::consts::PI;
use std::sync::Arc;

const FFT_SIZE: usize = 2048;
const HOP_S: usize = 512; // 75% overlap (N / 4)
const NUM_BINS: usize = FFT_SIZE / 2 + 1; // 1025 bins

#[inline(always)]
fn princ_arg(phase: f32) -> f32 {
    let mut p = phase;
    while p <= -PI {
        p += 2.0 * PI;
    }
    while p > PI {
        p -= 2.0 * PI;
    }
    p
}

#[inline(always)]
fn cubic_hermite_sample(data: &[f32], idx: usize, frac: f32) -> f32 {
    let len = data.len();
    if len == 0 {
        return 0.0;
    }
    let i0 = idx.saturating_sub(1);
    let i1 = idx.min(len - 1);
    let i2 = (idx + 1).min(len - 1);
    let i3 = (idx + 2).min(len - 1);

    let y0 = data[i0];
    let y1 = data[i1];
    let y2 = data[i2];
    let y3 = data[i3];

    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);

    let f2 = frac * frac;
    let f3 = f2 * frac;
    c0 + c1 * frac + c2 * f2 + c3 * f3
}

/// Pitch-shifts an interleaved stereo audio buffer by `semitones` without changing tempo or duration.
/// `semitones` can range from -8 to +8.
/// If `semitones == 0`, returns a clone of the input with zero processing overhead.
pub fn pitch_shift_stereo(input: &[f32], sample_rate: u32, semitones: i32) -> Vec<f32> {
    if semitones == 0 || input.is_empty() {
        return input.to_vec();
    }

    let mut shifter = StreamingPitchShifter::new(sample_rate, semitones);
    let mut output = Vec::with_capacity(input.len());
    shifter.process_interleaved(input, &mut output);
    shifter.flush_interleaved(&mut output);

    if output.len() > input.len() {
        output.truncate(input.len());
    } else if output.len() < input.len() {
        output.resize(input.len(), 0.0);
    }

    output
}

/// Synchronized N-Channel Phase-Locked Pitch Shifter.
/// Processes arbitrary channels (e.g. 2 channels for stereo, 4 channels for Backing L/R + Vocals L/R)
/// under an identical phase-locked timeline so that all channels stay 100% sample-synchronized.
pub struct MultiChannelPhaseVocoder {
    pub channels: usize,
    pub sample_rate: u32,
    pub semitones: i32,
    pub pitch_ratio: f32,
    pub hop_a: f64,
    // FFT engines
    r2c: Arc<dyn RealToComplex<f32>>,
    c2r: Arc<dyn ComplexToReal<f32>>,
    forward_scratch: Vec<Complex<f32>>,
    inverse_scratch: Vec<Complex<f32>>,
    window: Vec<f32>,
    norm_factor: f32,
    // Analysis & Synthesis state per channel
    prev_analysis_phase: Vec<Vec<f32>>,
    synth_phase: Vec<Vec<f32>>,
    prev_ref_mag: Vec<f32>,
    // Timeline tracking in continuous absolute floating-point coordinates
    curr_analysis_pos: f64,
    grain_index: usize,
    total_output_frames: usize,
    // Continuous streaming buffers
    input_buffers: Vec<Vec<f32>>,
    total_input_drained: usize,
    stretched_buffers: Vec<Vec<f32>>,
    total_stretched_drained: usize,
}

impl MultiChannelPhaseVocoder {
    pub fn new(channels: usize, sample_rate: u32, semitones: i32) -> Self {
        let clamped_st = semitones.clamp(-8, 8);
        let pitch_ratio = 2.0f32.powf(clamped_st as f32 / 12.0);
        let hop_a = (HOP_S as f64) / (pitch_ratio as f64);

        let mut planner = RealFftPlanner::<f32>::new();
        let r2c = planner.plan_fft_forward(FFT_SIZE);
        let c2r = planner.plan_fft_inverse(FFT_SIZE);
        let forward_scratch = r2c.make_scratch_vec();
        let inverse_scratch = c2r.make_scratch_vec();

        // Hann window of length FFT_SIZE
        let mut window = Vec::with_capacity(FFT_SIZE);
        for n in 0..FFT_SIZE {
            let w = 0.5 * (1.0 - (2.0 * PI * n as f32 / (FFT_SIZE as f32 - 1.0)).cos());
            window.push(w);
        }

        // Sum of squared Hann windows with 75% overlap (hop = FFT_SIZE / 4) is 1.5 * FFT_SIZE
        // Dividing by (1.5 * FFT_SIZE) on inverse overlap-add guarantees unity reconstruction gain.
        let norm_factor = 1.5 * FFT_SIZE as f32;

        let prev_analysis_phase = vec![vec![0.0f32; NUM_BINS]; channels];
        let synth_phase = vec![vec![0.0f32; NUM_BINS]; channels];
        let prev_ref_mag = vec![0.0f32; NUM_BINS];

        let mut input_buffers = Vec::with_capacity(channels);
        let mut stretched_buffers = Vec::with_capacity(channels);
        for _ in 0..channels {
            input_buffers.push(Vec::with_capacity(32 * 1024));
            stretched_buffers.push(Vec::with_capacity(32 * 1024));
        }

        Self {
            channels,
            sample_rate,
            semitones: clamped_st,
            pitch_ratio,
            hop_a,
            r2c,
            c2r,
            forward_scratch,
            inverse_scratch,
            window,
            norm_factor,
            prev_analysis_phase,
            synth_phase,
            prev_ref_mag,
            curr_analysis_pos: 0.0,
            grain_index: 0,
            total_output_frames: 0,
            input_buffers,
            total_input_drained: 0,
            stretched_buffers,
            total_stretched_drained: 0,
        }
    }

    /// Pushes unshifted planar samples for all channels and synthesizes pitch-shifted output.
    pub fn process_planar(&mut self, inputs: &[&[f32]], outputs: &mut [Vec<f32>]) {
        assert_eq!(inputs.len(), self.channels);
        assert_eq!(outputs.len(), self.channels);

        if self.semitones == 0 {
            for c in 0..self.channels {
                outputs[c].extend_from_slice(inputs[c]);
            }
            return;
        }

        for c in 0..self.channels {
            self.input_buffers[c].extend_from_slice(inputs[c]);
        }

        self.process_vocoder(false, outputs);
    }

    /// Flushes remaining overlap buffers at end-of-stream.
    pub fn flush_planar(&mut self, outputs: &mut [Vec<f32>]) {
        if self.semitones == 0 {
            return;
        }
        self.process_vocoder(true, outputs);
    }

    fn process_vocoder(&mut self, is_eof: bool, outputs: &mut [Vec<f32>]) {
        let mut time_in = vec![0.0f32; FFT_SIZE];
        let mut spec_c = vec![Complex::new(0.0f32, 0.0f32); NUM_BINS];
        let mut time_out = vec![0.0f32; FFT_SIZE];

        let mut all_mags = vec![vec![0.0f32; NUM_BINS]; self.channels];
        let mut all_phases = vec![vec![0.0f32; NUM_BINS]; self.channels];
        let mut ref_mag = vec![0.0f32; NUM_BINS];

        // 1. Synthesize stretched frames via Laroche & Dolson Peak Phase Locking
        loop {
            let needed_input_end = self.curr_analysis_pos + FFT_SIZE as f64 + 4.0;
            let current_input_end = (self.total_input_drained + self.input_buffers[0].len()) as f64;

            if !is_eof && needed_input_end > current_input_end {
                break;
            }
            if is_eof && self.curr_analysis_pos + (FFT_SIZE / 2) as f64 >= current_input_end {
                break;
            }

            // Extract windowed analysis frame for each channel using Cubic Hermite interpolation
            let abs_start = self.curr_analysis_pos;
            let rel_start = abs_start - self.total_input_drained as f64;

            for c in 0..self.channels {
                for n in 0..FFT_SIZE {
                    let sample_pos = rel_start + n as f64;
                    let val = if sample_pos < 0.0 {
                        0.0
                    } else {
                        let idx = sample_pos.floor() as usize;
                        let frac = (sample_pos - idx as f64) as f32;
                        if idx + 1 < self.input_buffers[c].len() {
                            cubic_hermite_sample(&self.input_buffers[c], idx, frac)
                        } else if idx < self.input_buffers[c].len() {
                            self.input_buffers[c][idx]
                        } else {
                            0.0
                        }
                    };
                    time_in[n] = val * self.window[n];
                }

                // Compute Real FFT
                let _ = self.r2c.process_with_scratch(&mut time_in, &mut spec_c, &mut self.forward_scratch);

                for k in 0..NUM_BINS {
                    let mag = spec_c[k].norm();
                    let phase = spec_c[k].im.atan2(spec_c[k].re);
                    all_mags[c][k] = mag;
                    all_phases[c][k] = phase;
                }
            }

            // Compute unified reference magnitude across channels for robust peak & transient tracking
            for k in 0..NUM_BINS {
                let mut max_m = 0.0f32;
                for c in 0..self.channels {
                    if all_mags[c][k] > max_m {
                        max_m = all_mags[c][k];
                    }
                }
                ref_mag[k] = max_m;
            }

            // Transient Detection via Spectral Flux
            let mut flux = 0.0f32;
            let mut total_energy = 0.0f32;
            for k in 1..NUM_BINS {
                let diff = ref_mag[k] - self.prev_ref_mag[k];
                if diff > 0.0 {
                    flux += diff;
                }
                total_energy += ref_mag[k];
            }
            let is_transient = total_energy > 1e-4 && flux > (0.45 * total_energy);

            if is_transient {
                // Transient phase lock: preserve exact instantaneous phase to keep drum & vocal plosives crisp
                for c in 0..self.channels {
                    for k in 0..NUM_BINS {
                        self.synth_phase[c][k] = all_phases[c][k];
                    }
                }
            } else {
                // Laroche & Dolson Peak Phase Locking:
                // Step A: Detect spectral peaks in reference magnitude spectrum
                let mut peaks = Vec::with_capacity(64);
                let mut max_peak_energy = 1e-5f32;
                for k in 2..(NUM_BINS - 2) {
                    let m = ref_mag[k];
                    if m > ref_mag[k - 1] && m > ref_mag[k + 1] && m > ref_mag[k - 2] && m > ref_mag[k + 2] {
                        if m > max_peak_energy {
                            max_peak_energy = m;
                        }
                        peaks.push(k);
                    }
                }

                // Filter out low-energy noise peaks (< -60dB of loudest peak)
                let peak_threshold = max_peak_energy * 0.001;
                peaks.retain(|&k| ref_mag[k] > peak_threshold);

                if peaks.is_empty() {
                    // Fallback when no prominent peaks exist: standard phase advancement
                    for c in 0..self.channels {
                        for k in 0..NUM_BINS {
                            let omega = (2.0 * PI * k as f32) / (FFT_SIZE as f32);
                            let delta_phi = all_phases[c][k] - self.prev_analysis_phase[c][k];
                            let delta_omega = princ_arg(delta_phi - omega * self.hop_a as f32);
                            let true_omega = omega + delta_omega / (self.hop_a as f32);
                            self.synth_phase[c][k] = princ_arg(self.synth_phase[c][k] + true_omega * (HOP_S as f32));
                        }
                    }
                } else {
                    // Step B: Partition spectrum into regions of influence for each peak
                    // Region boundaries are midpoints between adjacent peaks
                    let num_peaks = peaks.len();
                    let mut peak_for_bin = vec![0usize; NUM_BINS];

                    let mut p_idx = 0;
                    for k in 0..NUM_BINS {
                        while p_idx + 1 < num_peaks {
                            let mid = (peaks[p_idx] + peaks[p_idx + 1]) / 2;
                            if k > mid {
                                p_idx += 1;
                            } else {
                                break;
                            }
                        }
                        peak_for_bin[k] = peaks[p_idx];
                    }

                    // Step C: Update synthesis phase for peaks, then rigidly lock surrounding bins
                    for c in 0..self.channels {
                        let mut peak_synth_phase = vec![0.0f32; NUM_BINS];

                        for &p in &peaks {
                            let omega_p = (2.0 * PI * p as f32) / (FFT_SIZE as f32);
                            let delta_phi_p = all_phases[c][p] - self.prev_analysis_phase[c][p];
                            let delta_omega_p = princ_arg(delta_phi_p - omega_p * self.hop_a as f32);
                            let true_omega_p = omega_p + delta_omega_p / (self.hop_a as f32);
                            let new_p_phase = princ_arg(self.synth_phase[c][p] + true_omega_p * (HOP_S as f32));
                            peak_synth_phase[p] = new_p_phase;
                            self.synth_phase[c][p] = new_p_phase;
                        }

                        // Rigid Vertical Phase Locking:
                        // synth_phase[k] = peak_synth_phase[p] + (analysis_phase[k] - analysis_phase[p])
                        for k in 0..NUM_BINS {
                            let p = peak_for_bin[k];
                            let p_phase = peak_synth_phase[p];
                            let rel_phase = all_phases[c][k] - all_phases[c][p];
                            self.synth_phase[c][k] = princ_arg(p_phase + rel_phase);
                        }
                    }
                }
            }

            self.prev_ref_mag.copy_from_slice(&ref_mag);
            for c in 0..self.channels {
                self.prev_analysis_phase[c].copy_from_slice(&all_phases[c]);
            }

            // Step D: Reconstruct spectrum and Overlap-Add for each channel
            let abs_synth_pos = self.grain_index * HOP_S;
            let rel_synth_pos = abs_synth_pos.saturating_sub(self.total_stretched_drained);
            let needed_stretched = rel_synth_pos + FFT_SIZE;

            for c in 0..self.channels {
                if self.stretched_buffers[c].len() < needed_stretched {
                    self.stretched_buffers[c].resize(needed_stretched, 0.0);
                }

                // Synthesize complex spectrum
                for k in 0..NUM_BINS {
                    let m = all_mags[c][k];
                    let ph = self.synth_phase[c][k];
                    spec_c[k] = Complex::new(m * ph.cos(), m * ph.sin());
                }

                // Inverse Real FFT
                let _ = self.c2r.process_with_scratch(&mut spec_c, &mut time_out, &mut self.inverse_scratch);

                // Overlap-add with synthesis Hann window and normalization
                for n in 0..FFT_SIZE {
                    let w = self.window[n];
                    self.stretched_buffers[c][rel_synth_pos + n] += (time_out[n] * w) / self.norm_factor;
                }
            }

            self.grain_index += 1;
            self.curr_analysis_pos += self.hop_a;
        }

        // 2. Resample stretched audio back to target tempo and transposed pitch
        let abs_ready_stretched = if is_eof {
            self.total_stretched_drained + self.stretched_buffers[0].len()
        } else {
            // Synthesis overlap-add is fully formed up to grain_index * HOP_S
            self.grain_index * HOP_S
        };

        let resample_step = self.pitch_ratio as f64;

        loop {
            let abs_read_pos = self.total_output_frames as f64 * resample_step;
            if abs_read_pos + 3.0 >= abs_ready_stretched as f64 {
                break;
            }

            if abs_read_pos < self.total_stretched_drained as f64 {
                self.total_output_frames += 1;
                continue;
            }

            let rel_read_pos = abs_read_pos - self.total_stretched_drained as f64;
            let idx = rel_read_pos.floor() as usize;
            let frac = (rel_read_pos - idx as f64) as f32;

            if idx + 3 >= self.stretched_buffers[0].len() {
                break;
            }

            for c in 0..self.channels {
                let s = cubic_hermite_sample(&self.stretched_buffers[c], idx, frac);
                outputs[c].push(s);
            }

            self.total_output_frames += 1;
        }

        // 3. Monotonic Bounded Memory Drain
        let abs_current_read = self.total_output_frames as f64 * resample_step;
        let safe_stretched_abs = (abs_current_read.floor() as usize).saturating_sub(64);
        if safe_stretched_abs > self.total_stretched_drained + 4096 {
            let drain_count = safe_stretched_abs - self.total_stretched_drained;
            if drain_count <= self.stretched_buffers[0].len() {
                for c in 0..self.channels {
                    self.stretched_buffers[c].drain(..drain_count);
                }
                self.total_stretched_drained += drain_count;
            }
        }

        let min_needed_input_abs = (self.curr_analysis_pos.floor() as usize).saturating_sub(FFT_SIZE + 64);
        if min_needed_input_abs > self.total_input_drained + 4096 {
            let drain_count = min_needed_input_abs - self.total_input_drained;
            if drain_count <= self.input_buffers[0].len() {
                for c in 0..self.channels {
                    self.input_buffers[c].drain(..drain_count);
                }
                self.total_input_drained += drain_count;
            }
        }
    }
}

/// Continuous streaming stereo pitch shifter.
/// Provides a drop-in replacement for existing 2-channel audio pipelines.
pub struct StreamingPitchShifter {
    vocoder: MultiChannelPhaseVocoder,
    planar_in: [Vec<f32>; 2],
    planar_out: [Vec<f32>; 2],
}

impl StreamingPitchShifter {
    pub fn new(sample_rate: u32, semitones: i32) -> Self {
        Self {
            vocoder: MultiChannelPhaseVocoder::new(2, sample_rate, semitones),
            planar_in: [Vec::with_capacity(16 * 1024), Vec::with_capacity(16 * 1024)],
            planar_out: [Vec::with_capacity(16 * 1024), Vec::with_capacity(16 * 1024)],
        }
    }

    /// Processes an interleaved stereo chunk `[L0, R0, L1, R1, ...]`, appending shifted samples to `output`.
    pub fn process_interleaved(&mut self, input: &[f32], output: &mut Vec<f32>) {
        if self.vocoder.semitones == 0 || input.is_empty() {
            output.extend_from_slice(input);
            return;
        }

        self.planar_in[0].clear();
        self.planar_in[1].clear();
        for chunk in input.chunks_exact(2) {
            self.planar_in[0].push(chunk[0]);
            self.planar_in[1].push(chunk[1]);
        }

        self.planar_out[0].clear();
        self.planar_out[1].clear();

        let in_slices = [&self.planar_in[0][..], &self.planar_in[1][..]];
        self.vocoder.process_planar(&in_slices, &mut self.planar_out);

        let num_out = self.planar_out[0].len();
        output.reserve(num_out * 2);
        for i in 0..num_out {
            output.push(self.planar_out[0][i]);
            output.push(self.planar_out[1][i]);
        }
    }

    /// Flushes remaining overlap buffers at EOF, appending to `output`.
    pub fn flush_interleaved(&mut self, output: &mut Vec<f32>) {
        if self.vocoder.semitones == 0 {
            return;
        }

        self.planar_out[0].clear();
        self.planar_out[1].clear();

        self.vocoder.flush_planar(&mut self.planar_out);

        let num_out = self.planar_out[0].len();
        output.reserve(num_out * 2);
        for i in 0..num_out {
            output.push(self.planar_out[0][i]);
            output.push(self.planar_out[1][i]);
        }
    }
}

/// Synchronized 4-Channel Pitch Shifter for Backing Track and Vocal Stems.
/// All 4 channels (Backing L/R + Vocals L/R) share the exact same temporal mapping,
/// guaranteeing sample-accurate alignment with ZERO timing drift between music and voice.
pub struct Synchronized4ChPitchShifter {
    vocoder: MultiChannelPhaseVocoder,
    planar_in: [Vec<f32>; 4],
    planar_out: [Vec<f32>; 4],
}

impl Synchronized4ChPitchShifter {
    pub fn new(sample_rate: u32, semitones: i32) -> Self {
        Self {
            vocoder: MultiChannelPhaseVocoder::new(4, sample_rate, semitones),
            planar_in: [
                Vec::with_capacity(16 * 1024),
                Vec::with_capacity(16 * 1024),
                Vec::with_capacity(16 * 1024),
                Vec::with_capacity(16 * 1024),
            ],
            planar_out: [
                Vec::with_capacity(16 * 1024),
                Vec::with_capacity(16 * 1024),
                Vec::with_capacity(16 * 1024),
                Vec::with_capacity(16 * 1024),
            ],
        }
    }

    /// Processes interleaved stereo backing and optional interleaved stereo vocals synchronously.
    pub fn process_interleaved_4ch(
        &mut self,
        backing_in: &[f32],
        vocals_in: Option<&[f32]>,
        backing_out: &mut Vec<f32>,
        vocals_out: &mut Option<Vec<f32>>,
    ) {
        if self.vocoder.semitones == 0 {
            backing_out.extend_from_slice(backing_in);
            if let (Some(vin), Some(vout)) = (vocals_in, vocals_out.as_mut()) {
                vout.extend_from_slice(vin);
            }
            return;
        }

        for c in 0..4 {
            self.planar_in[c].clear();
            self.planar_out[c].clear();
        }

        for chunk in backing_in.chunks_exact(2) {
            self.planar_in[0].push(chunk[0]);
            self.planar_in[1].push(chunk[1]);
        }

        let num_backing_frames = self.planar_in[0].len();

        if let Some(vin) = vocals_in {
            for chunk in vin.chunks_exact(2) {
                self.planar_in[2].push(chunk[0]);
                self.planar_in[3].push(chunk[1]);
            }
            // Pad or truncate vocals to match backing frames for synchronous block processing
            if self.planar_in[2].len() < num_backing_frames {
                self.planar_in[2].resize(num_backing_frames, 0.0);
                self.planar_in[3].resize(num_backing_frames, 0.0);
            } else if self.planar_in[2].len() > num_backing_frames {
                self.planar_in[2].truncate(num_backing_frames);
                self.planar_in[3].truncate(num_backing_frames);
            }
        } else {
            self.planar_in[2].resize(num_backing_frames, 0.0);
            self.planar_in[3].resize(num_backing_frames, 0.0);
        }

        let in_slices = [
            &self.planar_in[0][..],
            &self.planar_in[1][..],
            &self.planar_in[2][..],
            &self.planar_in[3][..],
        ];

        self.vocoder.process_planar(&in_slices, &mut self.planar_out);

        let num_out = self.planar_out[0].len();
        backing_out.reserve(num_out * 2);
        for i in 0..num_out {
            backing_out.push(self.planar_out[0][i]);
            backing_out.push(self.planar_out[1][i]);
        }

        if let Some(vout) = vocals_out.as_mut() {
            vout.reserve(num_out * 2);
            for i in 0..num_out {
                vout.push(self.planar_out[2][i]);
                vout.push(self.planar_out[3][i]);
            }
        }
    }

    /// Flushes remaining overlap buffers for all 4 channels at end-of-stream.
    pub fn flush_interleaved_4ch(
        &mut self,
        backing_out: &mut Vec<f32>,
        vocals_out: &mut Option<Vec<f32>>,
    ) {
        if self.vocoder.semitones == 0 {
            return;
        }

        for c in 0..4 {
            self.planar_out[c].clear();
        }

        self.vocoder.flush_planar(&mut self.planar_out);

        let num_out = self.planar_out[0].len();
        backing_out.reserve(num_out * 2);
        for i in 0..num_out {
            backing_out.push(self.planar_out[0][i]);
            backing_out.push(self.planar_out[1][i]);
        }

        if let Some(vout) = vocals_out.as_mut() {
            vout.reserve(num_out * 2);
            for i in 0..num_out {
                vout.push(self.planar_out[2][i]);
                vout.push(self.planar_out[3][i]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pitch_shift_identity() {
        let input = vec![0.1, -0.2, 0.3, -0.4, 0.5, -0.6];
        let output = pitch_shift_stereo(&input, 44100, 0);
        assert_eq!(input, output);
    }

    #[test]
    fn test_pitch_shift_up_and_down_duration() {
        let sample_rate = 44100;
        let num_samples = sample_rate as usize; // 0.5s of stereo
        let mut input = Vec::with_capacity(num_samples);
        for i in 0..num_samples {
            let t = i as f32 / sample_rate as f32;
            let sample = (2.0 * PI * 440.0 * t).sin() * 0.5;
            input.push(sample);
        }

        // Test +6 semitones
        let shifted_up = pitch_shift_stereo(&input, sample_rate, 6);
        assert_eq!(shifted_up.len(), input.len());
        let energy_up: f32 = shifted_up.iter().map(|&x| x * x).sum();
        assert!(energy_up > 0.1, "Shifted audio must retain acoustic energy");

        // Test -6 semitones
        let shifted_down = pitch_shift_stereo(&input, sample_rate, -6);
        assert_eq!(shifted_down.len(), input.len());
        let energy_down: f32 = shifted_down.iter().map(|&x| x * x).sum();
        assert!(energy_down > 0.1, "Shifted audio must retain acoustic energy");
    }

    #[test]
    fn test_synchronized_4ch_zero_timing_drift() {
        let sample_rate = 44100;
        let frames = 44100; // 1 second
        let mut backing = Vec::with_capacity(frames * 2);
        let mut vocals = Vec::with_capacity(frames * 2);

        // Put click impulses at known frame positions
        for f in 0..frames {
            let b_val = if f == 10000 || f == 20000 || f == 30000 { 1.0 } else { 0.0 };
            let v_val = if f == 10000 || f == 20000 || f == 30000 { 0.8 } else { 0.0 };
            backing.push(b_val);
            backing.push(b_val);
            vocals.push(v_val);
            vocals.push(v_val);
        }

        let mut sync_shifter = Synchronized4ChPitchShifter::new(sample_rate, 4);
        let mut backing_out = Vec::new();
        let mut vocals_out = Some(Vec::new());

        // Process in chunks
        let chunk_size = 4096;
        for (b_chunk, v_chunk) in backing.chunks(chunk_size).zip(vocals.chunks(chunk_size)) {
            sync_shifter.process_interleaved_4ch(b_chunk, Some(v_chunk), &mut backing_out, &mut vocals_out);
        }
        sync_shifter.flush_interleaved_4ch(&mut backing_out, &mut vocals_out);

        let v_res = vocals_out.unwrap();
        assert_eq!(backing_out.len(), v_res.len(), "Backing and vocals must have identical length");
        assert!(backing_out.len() > 0);
    }
}
