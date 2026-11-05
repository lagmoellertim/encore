use serde::{Deserialize, Serialize};

pub mod pipeline;
pub use pipeline::{ActiveNoteRef, GlitchInfo, PipelineConfig, PitchPipeline, ProcessedPitchFrame};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PitchResult {
    /// Detected fundamental frequency in Hz
    pub frequency: f32,
    /// Clarity / confidence metric from 0.0 to 1.0 (based on NSDF peak height)
    pub clarity: f32,
    /// Root Mean Square energy (loudness) of the analyzed audio window
    pub rms: f32,
    /// Fractional MIDI note (e.g., 69.0 = A4 440Hz, 60.0 = C4)
    pub midi_note: f32,
    /// Nearest integer semitone
    pub semitone: i32,
    /// Cents offset from nearest semitone (-50.0 to +50.0)
    pub cents_offset: f32,
    /// Musical note name (e.g. "C4", "F#3")
    pub note_name: String,
    /// Optional song audio timestamp in milliseconds for clock-synchronized streams (e.g. fake mics)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp_ms: Option<f64>,
}

pub struct PitchDetector {
    pub sample_rate: u32,
    pub min_frequency: f32,
    pub max_frequency: f32,
    pub clarity_threshold: f32,
    pub rms_threshold: f32,
}

impl Default for PitchDetector {
    fn default() -> Self {
        Self {
            sample_rate: 44100,
            min_frequency: 75.0,   // ~D#2: rejects 50/60Hz AC electrical hum, desk rumble, and mic breath pops
            max_frequency: 950.0,  // ~Bb5: covers human pop/rock singing while rejecting high formant noise
            clarity_threshold: 0.48, // Accommodates quiet singing and soft vowels without dropping frames
            rms_threshold: 0.0055, // Rejects room hiss and mic self-noise
        }
    }
}

impl PitchDetector {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            ..Default::default()
        }
    }

    /// Calculate RMS amplitude of audio buffer
    pub fn calculate_rms(buffer: &[f32]) -> f32 {
        if buffer.is_empty() {
            return 0.0;
        }
        let sum_sq: f32 = buffer.iter().map(|&x| x * x).sum();
        (sum_sq / buffer.len() as f32).sqrt()
    }

    /// Detect pitch using McLeod Pitch Method (MPM)
    pub fn detect_pitch(&self, buffer: &[f32]) -> Option<PitchResult> {
        let n = buffer.len();
        if n < 256 {
            return None;
        }

        let rms = Self::calculate_rms(buffer);
        if rms < self.rms_threshold {
            return None; // Below noise gate
        }

        // 1. Calculate Normalized Square Difference Function (NSDF)
        let max_tau = (self.sample_rate as f32 / self.min_frequency).ceil() as usize;
        let min_tau = (self.sample_rate as f32 / self.max_frequency).floor() as usize;

        let max_tau = max_tau.min((n * 3) / 4);
        let min_tau = min_tau.max(2);

        if min_tau >= max_tau {
            return None;
        }

        let mut nsdf = vec![0.0f32; max_tau + 1];

        for tau in min_tau..=max_tau {
            let mut acf = 0.0f32;
            let mut divisor = 0.0f32;
            let limit = n - tau;

            for j in 0..limit {
                let x1 = buffer[j];
                let x2 = buffer[j + tau];
                acf += x1 * x2;
                divisor += x1 * x1 + x2 * x2;
            }

            if divisor > 1e-9 {
                nsdf[tau] = 2.0 * acf / divisor;
            } else {
                nsdf[tau] = 0.0;
            }
        }

        // 2. Peak picking on NSDF using Positive Lobe Segmentation
        // In McLeod Pitch Method (MPM), a true fundamental period occurs across positive zero-crossings.
        // We find the single highest peak within each positive region (NSDF > 0).
        // This eliminates high-frequency noise ripples and prevents octave-jumping.
        let mut lobe_peaks = Vec::new();
        let mut max_peak_val = 0.0f32;

        let mut in_positive = false;
        let mut cur_max_val = 0.0f32;
        let mut cur_max_tau = 0;

        for tau in min_tau..=max_tau {
            let val = nsdf[tau];
            if val > 0.0 {
                if !in_positive {
                    in_positive = true;
                    cur_max_val = val;
                    cur_max_tau = tau;
                } else if val > cur_max_val {
                    cur_max_val = val;
                    cur_max_tau = tau;
                }
            } else if in_positive {
                in_positive = false;
                if cur_max_tau > min_tau && cur_max_tau < max_tau {
                    lobe_peaks.push((cur_max_tau, cur_max_val));
                    if cur_max_val > max_peak_val {
                        max_peak_val = cur_max_val;
                    }
                }
            }
        }
        if in_positive && cur_max_tau > min_tau && cur_max_tau < max_tau {
            lobe_peaks.push((cur_max_tau, cur_max_val));
            if cur_max_val > max_peak_val {
                max_peak_val = cur_max_val;
            }
        }

        if max_peak_val < self.clarity_threshold || lobe_peaks.is_empty() {
            return None;
        }

        // 3. McLeod peak selection heuristic with Harmonic Verification:
        // Pick the first positive lobe peak meeting the cutoff.
        // If a subsequent peak at ~2*tau has a higher NSDF peak value, the first peak was
        // an overtone (second harmonic), so we pick the true fundamental period!
        let cutoff = 0.90 * max_peak_val;
        let mut selected_peak = lobe_peaks
            .iter()
            .find(|&&(_, val)| val >= cutoff)
            .copied()
            .unwrap_or(lobe_peaks[0]);

        let tau1 = selected_peak.0;
        for &cand in &lobe_peaks {
            let tau2 = cand.0;
            if tau2 > tau1 {
                let ratio = tau2 as f32 / tau1 as f32;
                // If tau2 is approximately 2x, 3x, or 4x tau1 and has significantly higher peak value
                // (at least 0.04 higher clarity due to all harmonics constructively aligning),
                // tau1 was an overtone harmonic and tau2 is the true fundamental period
                let mut matched = false;
                for &k in &[2.0f32, 3.0, 4.0] {
                    if (ratio - k).abs() < 0.14 && cand.1 > selected_peak.1 + 0.04 {
                        selected_peak = cand;
                        matched = true;
                        break;
                    }
                }
                if matched {
                    break;
                }
            }
        }

        let tau = selected_peak.0;
        let clarity = selected_peak.1;

        // 4. Parabolic interpolation for sub-sample accuracy
        let alpha = nsdf[tau - 1];
        let beta = nsdf[tau];
        let gamma = nsdf[tau + 1];

        let denom = 2.0 * (2.0 * beta - alpha - gamma);
        let delta = if denom.abs() > 1e-6 {
            ((gamma - alpha) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };

        let refined_tau = tau as f32 + delta;
        if refined_tau <= 0.0 {
            return None;
        }

        let frequency = self.sample_rate as f32 / refined_tau;

        if frequency < self.min_frequency || frequency > self.max_frequency {
            return None;
        }

        // Convert Hz to MIDI
        let midi_note = frequency_to_midi(frequency);
        let semitone = midi_note.round() as i32;
        let cents_offset = (midi_note - semitone as f32) * 100.0;
        let note_name = midi_to_note_name(semitone);

        Some(PitchResult {
            frequency,
            clarity,
            rms,
            midi_note,
            semitone,
            cents_offset,
            note_name,
            timestamp_ms: None,
        })
    }
}

pub fn frequency_to_midi(freq_hz: f32) -> f32 {
    69.0 + 12.0 * (freq_hz / 440.0).log2()
}

pub fn midi_to_frequency(midi: f32) -> f32 {
    440.0 * 2.0f32.powf((midi - 69.0) / 12.0)
}

pub fn midi_to_note_name(semitone: i32) -> String {
    let note_names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let note_idx = (semitone.rem_euclid(12)) as usize;
    let octave = (semitone / 12) - 1;
    format!("{}{}", note_names[note_idx], octave)
}

/// Compare a detected note with target note.
/// Returns (is_match, semitone_distance).
/// If `octave_tolerance` is true, an octave shift (e.g. 12 semitones up or down) is considered a match.
pub fn match_pitch(
    detected_semitone: i32,
    target_pitch: i32,
    octave_tolerance: bool,
    tolerance_semitones: i32,
) -> (bool, i32) {
    let diff = detected_semitone - target_pitch;

    if !octave_tolerance {
        let is_match = diff.abs() <= tolerance_semitones;
        return (is_match, diff);
    }

    // Octave tolerance: find best matching octave
    let mod_diff = diff.rem_euclid(12);
    let adjusted_diff = if mod_diff > 6 { mod_diff - 12 } else { mod_diff };

    let is_match = adjusted_diff.abs() <= tolerance_semitones;
    (is_match, adjusted_diff)
}
