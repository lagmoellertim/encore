//! Deterministic 10-second model speed test (doc-37 decision 4).
//!
//! Runs a downloaded separation model on generated stereo 44.1 kHz audio (fixed-seed mix of
//! tones and noise) and reports steady-state throughput as a multiple of real time, excluding
//! ONNX session load and first-chunk warmup time.

use crate::catalog::{Family, ModelEntry};
use crate::providers::{Provider, RunOn, Speed};
use crate::separate::{separate_samples, SeparateOptions, SAMPLE_RATE, SCNET_SEG, SCNET_STRIDE};
use crate::{Error, Result};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Fixed PRNG seed so every speed test runs on identical deterministic audio.
const TEST_AUDIO_SEED: u64 = 0x5EED_CAFE_E4C0_2E01;

/// Result of running [`SpeedTest::run`] for a model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedTestResult {
    /// Separation throughput as a multiple of real time (e.g. `1.6` = 1.6× real time).
    pub speed_x: f64,
    /// Concrete execution provider that was benchmarked.
    pub provider: Provider,
}

/// Benchmarks a downloaded model on ~10 s of deterministic generated stereo audio and returns
/// its real-time speed factor, excluding session load time (doc-37 decision 4).
pub struct SpeedTest;

impl SpeedTest {
    /// Duration of the synthetic benchmark clip in seconds.
    pub const CLIP_SECONDS: usize = 10;

    /// Generates `seconds` of deterministic stereo 44.1 kHz audio (a fixed-seed mix of tones
    /// and noise) for repeatable speed tests.
    pub fn generate_test_audio(seconds: usize) -> [Vec<f32>; 2] {
        let frames = seconds.saturating_mul(SAMPLE_RATE as usize);
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);

        let mut state = TEST_AUDIO_SEED;
        let mut next_noise = || -> f32 {
            // xorshift64* -> deterministic sample in [-1.0, 1.0].
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            let v = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
            let unit = ((v >> 40) as f32) / ((1u32 << 24) as f32);
            unit * 2.0 - 1.0
        };

        let sr = SAMPLE_RATE as f32;
        let two_pi = 2.0 * std::f32::consts::PI;

        for i in 0..frames {
            let t = i as f32 / sr;
            let n_l = next_noise() * 0.12;
            let n_r = next_noise() * 0.12;

            let l = (two_pi * 220.0 * t).sin() * 0.30
                + (two_pi * 440.0 * t).sin() * 0.18
                + (two_pi * 659.25 * t).sin() * 0.12
                + n_l;
            let r = (two_pi * 277.18 * t).sin() * 0.30
                + (two_pi * 440.0 * t).sin() * 0.18
                + (two_pi * 554.37 * t).sin() * 0.12
                + n_r;

            left.push(l.clamp(-1.0, 1.0));
            right.push(r.clamp(-1.0, 1.0));
        }

        [left, right]
    }

    /// Runs the speed test for `model` located in `model_dir` using `run_on` and `speed`.
    /// Cancellable via `cancel`.
    ///
    /// Runs one warmup chunk (covering ONNX session load and first-chunk compilation/caching)
    /// followed by ~[`Self::CLIP_SECONDS`] of steady-state chunks, measuring throughput from
    /// the completion of chunk 0 to the completion of the last chunk.
    pub fn run(
        model: &ModelEntry,
        model_dir: &Path,
        run_on: RunOn,
        speed: Speed,
        cancel: Arc<AtomicBool>,
    ) -> Result<SpeedTestResult> {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }

        let provider = resolve_provider(model, run_on)?;
        let clip_seconds = benchmark_clip_seconds(model.family);
        let mix = Self::generate_test_audio(clip_seconds);

        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }

        let options = SeparateOptions::new(model_dir.to_path_buf())
            .with_provider(provider)
            .with_speed(speed)
            .with_cancel(Arc::clone(&cancel));

        let t_start = Instant::now();
        let mut t_after_first: Option<Instant> = None;
        let mut t_last = t_start;
        let mut stride_frames: usize = 0;
        let mut chunks_seen: usize = 0;

        separate_samples(&mix, model, &options, |_start_frame, vocals, _inst| {
            let now = Instant::now();
            chunks_seen += 1;
            if chunks_seen == 1 {
                stride_frames = vocals[0].len();
                t_after_first = Some(now);
            }
            t_last = now;
        })?;

        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }

        let speed_x = match t_after_first {
            Some(after_first) if chunks_seen > 1 && stride_frames > 0 => {
                let measured_chunks = chunks_seen - 1;
                let measured_audio_secs =
                    (measured_chunks * stride_frames) as f64 / SAMPLE_RATE as f64;
                let elapsed = t_last
                    .saturating_duration_since(after_first)
                    .as_secs_f64()
                    .max(1e-6);
                measured_audio_secs / elapsed
            }
            _ => {
                let audio_secs = mix[0].len() as f64 / SAMPLE_RATE as f64;
                let elapsed = t_last
                    .saturating_duration_since(t_start)
                    .as_secs_f64()
                    .max(1e-6);
                audio_secs / elapsed
            }
        };

        tracing::info!(
            model = model.id,
            provider = provider.as_str(),
            chunks = chunks_seen,
            speed_x,
            "model speed test complete"
        );

        Ok(SpeedTestResult { speed_x, provider })
    }
}

/// Resolves a [`RunOn`] choice to a concrete [`Provider`] supported by `model`.
fn resolve_provider(model: &ModelEntry, run_on: RunOn) -> Result<Provider> {
    match run_on.to_provider() {
        Some(provider) => {
            if model.runs_on.contains(&provider) {
                Ok(provider)
            } else {
                Err(Error::ProviderUnavailable(format!(
                    "provider `{}` is not supported by model `{}`",
                    provider.as_str(),
                    model.id
                )))
            }
        }
        None => {
            if model.runs_on.contains(&Provider::Cpu) {
                Ok(Provider::Cpu)
            } else {
                model.runs_on.first().copied().ok_or_else(|| {
                    Error::ProviderUnavailable(format!(
                        "model `{}` lists no execution providers",
                        model.id
                    ))
                })
            }
        }
    }
}

/// Picks a clip length that runs 1 warmup chunk plus ~[`SpeedTest::CLIP_SECONDS`] of
/// steady-state chunks for the model's overlap-add plan.
fn benchmark_clip_seconds(family: Family) -> usize {
    match family {
        // SCNet: 11 s window, 2.75 s stride -> 1 warmup + 4 measured chunks (11 s steady-state).
        Family::Scnet => {
            let measured_chunks =
                (SpeedTest::CLIP_SECONDS * SAMPLE_RATE as usize).div_ceil(SCNET_STRIDE);
            let total_frames = SCNET_SEG + measured_chunks * SCNET_STRIDE;
            total_frames.div_ceil(SAMPLE_RATE as usize)
        }
        // RoFormer core: ~11 s window, ~8.24 s stride -> 1 warmup + 1 measured chunk (8.24 s).
        Family::RoformerCore => 15,
        // Fake family: 4 s window, 2 s stride -> 10 s gives 1 warmup + 3 measured chunks (6 s).
        #[cfg(feature = "fake-model")]
        Family::Fake => SpeedTest::CLIP_SECONDS,
    }
}
