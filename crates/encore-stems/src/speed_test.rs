//! Deterministic model speed test.
//!
//! Runs a downloaded separation model on generated stereo 44.1 kHz audio (fixed-seed mix of tones
//! and noise) once per execution provider this computer can use with the model, and reports each
//! provider's steady-state throughput as a multiple of real time. ONNX session load and the first
//! chunk (warm-up) are excluded from the measurement.

use crate::catalog::{Family, ModelEntry};
use crate::providers::{Provider, Speed};
use crate::separate::{separate_samples, SeparateOptions, SAMPLE_RATE, SCNET_SEG, SCNET_STRIDE};
use crate::{Error, Result};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Fixed PRNG seed so every speed test runs on identical deterministic audio.
const TEST_AUDIO_SEED: u64 = 0x5EED_CAFE_E4C0_2E01;

/// Result of [`SpeedTest::run_all`]: the speed of every provider that could be measured, and the
/// one *Best* uses.
#[derive(Debug, Clone, PartialEq)]
pub struct SpeedTestResult {
    /// Separation throughput of `provider`, as a multiple of real time (e.g. `1.6`).
    pub speed_x: f64,
    /// The provider [`RunOn::Best`](crate::providers::RunOn::Best) uses, see [`best_of`].
    pub provider: Provider,
    /// Measured throughput per provider, in the order they were tested. Providers that failed
    /// are left out.
    pub provider_speeds: Vec<(Provider, f64)>,
}

/// Benchmarks a downloaded model on deterministic generated stereo audio, once per provider, and
/// returns real-time speed factors excluding session load time.
pub struct SpeedTest;

impl SpeedTest {
    /// Duration of the synthetic benchmark clip in seconds (used by families without a fixed plan).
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

    /// Tests every provider in `providers` in order and returns the best ([`best_of`]). A provider whose
    /// measurement fails is logged and skipped; the test fails only when no provider could be
    /// measured, or when `cancel` is set.
    pub fn run_all(
        model: &ModelEntry,
        model_dir: &Path,
        providers: &[Provider],
        speed: Speed,
        cancel: Arc<AtomicBool>,
    ) -> Result<SpeedTestResult> {
        Self::run_all_with(providers, &cancel, |provider| {
            Self::measure(model, model_dir, provider, speed, Arc::clone(&cancel))
        })
    }

    /// The per-option loop behind [`Self::run_all`], with the measurement injected so the loop
    /// can be tested without a model. `measure` returns the speed factor of one provider.
    pub fn run_all_with<F>(
        providers: &[Provider],
        cancel: &AtomicBool,
        mut measure: F,
    ) -> Result<SpeedTestResult>
    where
        F: FnMut(Provider) -> Result<f64>,
    {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if providers.is_empty() {
            return Err(Error::ProviderUnavailable(
                "no run on option works with this model on this computer".to_string(),
            ));
        }

        let mut measured: Vec<(Provider, f64)> = Vec::new();
        for &provider in providers {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            match measure(provider) {
                Ok(speed_x) if speed_x.is_finite() && speed_x > 0.0 => {
                    measured.push((provider, speed_x));
                }
                Ok(speed_x) => {
                    tracing::warn!(
                        provider = provider.as_str(),
                        speed_x,
                        "speed test gave no usable speed; skipping this option"
                    );
                }
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(err) => {
                    tracing::warn!(
                        provider = provider.as_str(),
                        error = %err,
                        "speed test failed on this option; skipping it"
                    );
                }
            }
        }

        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let (provider, speed_x) = best_of(&measured).ok_or_else(|| {
            Error::ProviderUnavailable(
                "none of the run on options could be measured on this computer".to_string(),
            )
        })?;

        tracing::info!(
            provider = provider.as_str(),
            speed_x,
            options = measured.len(),
            "model speed test complete"
        );

        Ok(SpeedTestResult {
            speed_x,
            provider,
            provider_speeds: measured,
        })
    }

    /// Measures one provider: one warm-up chunk (session load and first-chunk compilation are
    /// excluded), then the steady-state chunks of the model's benchmark clip. Returns the
    /// throughput as a multiple of real time. Cancellable via `cancel`.
    pub fn measure(
        model: &ModelEntry,
        model_dir: &Path,
        provider: Provider,
        speed: Speed,
        cancel: Arc<AtomicBool>,
    ) -> Result<f64> {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }

        let clip_seconds = benchmark_clip_seconds(model.family);
        let mix = Self::generate_test_audio(clip_seconds);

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

        tracing::debug!(
            model = model.id,
            provider = provider.as_str(),
            chunks = chunks_seen,
            speed_x,
            "model speed test option measured"
        );

        Ok(speed_x)
    }
}

/// What *Best* runs on: the fastest, but the graphics card instead of the processor as long as it stays ahead of the
/// singing and isn't less than half as fast. Measured with kara2 on an M1 Pro: 1.5 GB against 3.1 GB, and the
/// processor stays free for the app.
pub fn best_of(measured: &[(Provider, f64)]) -> Option<(Provider, f64)> {
    let fastest = measured
        .iter()
        .copied()
        .reduce(|best, cur| if cur.1 > best.1 { cur } else { best })?;
    let card = measured.iter().copied().find(|m| m.0 == Provider::WebGpu);
    let lighter =
        card.filter(|c| fastest.0 == Provider::Cpu && c.1 >= 1.0 && c.1 * 2.0 >= fastest.1);
    Some(lighter.unwrap_or(fastest))
}

/// Picks a clip length that runs one warm-up chunk plus one measured chunk for the model's
/// overlap-add plan, so each provider is tested quickly.
fn benchmark_clip_seconds(family: Family) -> usize {
    match family {
        // SCNet: 11 s window, 2.75 s stride -> 1 warmup + 1 measured chunk (14 s of audio).
        Family::Scnet => (SCNET_SEG + SCNET_STRIDE).div_ceil(SAMPLE_RATE as usize),
        // RoFormer core: ~11 s window, ~8.24 s stride -> 1 warmup + 1 measured chunk.
        Family::RoformerCore => 15,
        // Fake family: 4 s window, 2 s stride -> 10 s gives 1 warmup + 3 measured chunks (6 s).
        #[cfg(feature = "fake-model")]
        Family::Fake => SpeedTest::CLIP_SECONDS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Family, LicenseStatus, Needs, Quality};
    use crate::providers::RunOn;

    fn cancel_flag(value: bool) -> AtomicBool {
        AtomicBool::new(value)
    }

    #[test]
    fn every_option_is_measured_and_the_fastest_is_picked() {
        let providers = [Provider::Cpu, Provider::WebGpu, Provider::CoreMl];
        let speeds = |p: Provider| match p {
            Provider::Cpu => Ok(1.0),
            Provider::WebGpu => Ok(2.5),
            Provider::CoreMl => Ok(1.8),
        };
        let mut asked = Vec::new();
        let result = SpeedTest::run_all_with(&providers, &cancel_flag(false), |p| {
            asked.push(p);
            speeds(p)
        })
        .expect("all options measured");

        assert_eq!(
            asked,
            providers.to_vec(),
            "every option is tested, in order"
        );
        assert_eq!(result.provider, Provider::WebGpu);
        assert_eq!(result.speed_x, 2.5);
        assert_eq!(
            result.provider_speeds,
            vec![
                (Provider::Cpu, 1.0),
                (Provider::WebGpu, 2.5),
                (Provider::CoreMl, 1.8)
            ]
        );
    }

    #[test]
    fn the_graphics_card_goes_before_a_faster_processor_while_it_keeps_up() {
        let best = |cpu, card| {
            best_of(&[(Provider::Cpu, cpu), (Provider::WebGpu, card)])
                .unwrap()
                .0
        };
        assert_eq!(best(1.62, 1.19), Provider::WebGpu);
        assert_eq!(
            best(1.2, 0.9),
            Provider::Cpu,
            "too slow to split while singing"
        );
        assert_eq!(best(4.0, 1.5), Provider::Cpu, "less than half as fast");
        assert_eq!(best_of(&[]), None);
    }

    #[test]
    fn a_failing_option_is_skipped_and_the_fastest_of_the_rest_is_picked() {
        let providers = [Provider::WebGpu, Provider::Cpu, Provider::CoreMl];
        let result = SpeedTest::run_all_with(&providers, &cancel_flag(false), |p| match p {
            // The GPU device is lost mid-test: skipped, the test goes on.
            Provider::WebGpu => Err(Error::Onnx("WebGPU device lost".to_string())),
            Provider::Cpu => Ok(1.2),
            Provider::CoreMl => Ok(0.9),
        })
        .expect("the remaining options still give a result");

        assert_eq!(result.provider, Provider::Cpu);
        assert_eq!(result.speed_x, 1.2);
        assert_eq!(
            result.provider_speeds,
            vec![(Provider::Cpu, 1.2), (Provider::CoreMl, 0.9)],
            "the failed option is left out"
        );
    }

    #[test]
    fn unusable_speeds_are_skipped_too() {
        let providers = [Provider::Cpu, Provider::WebGpu];
        let result = SpeedTest::run_all_with(&providers, &cancel_flag(false), |p| match p {
            Provider::Cpu => Ok(f64::NAN),
            Provider::WebGpu => Ok(0.7),
            Provider::CoreMl => unreachable!(),
        })
        .unwrap();
        assert_eq!(result.provider, Provider::WebGpu);
        assert_eq!(result.provider_speeds, vec![(Provider::WebGpu, 0.7)]);
    }

    #[test]
    fn when_every_option_fails_the_test_errors() {
        let providers = [Provider::Cpu, Provider::WebGpu];
        let err = SpeedTest::run_all_with(&providers, &cancel_flag(false), |_| {
            Err(Error::Onnx("boom".to_string()))
        })
        .unwrap_err();
        assert!(matches!(err, Error::ProviderUnavailable(_)), "got {err:?}");
    }

    #[test]
    fn no_options_at_all_errors_without_measuring() {
        let err =
            SpeedTest::run_all_with(&[], &cancel_flag(false), |_| panic!("nothing to measure"))
                .unwrap_err();
        assert!(matches!(err, Error::ProviderUnavailable(_)), "got {err:?}");
    }

    #[test]
    fn cancel_stops_the_loop_and_is_not_a_skipped_option() {
        let cancel = cancel_flag(false);
        let mut asked = Vec::new();
        let err = SpeedTest::run_all_with(&[Provider::Cpu, Provider::WebGpu], &cancel, |p| {
            asked.push(p);
            cancel.store(true, Ordering::Relaxed);
            Err(Error::Cancelled)
        })
        .unwrap_err();
        assert!(matches!(err, Error::Cancelled), "got {err:?}");
        assert_eq!(
            asked,
            vec![Provider::Cpu],
            "no option after the cancel is measured"
        );
    }

    fn model_with(runs_on: Vec<Provider>, family: Family) -> ModelEntry {
        ModelEntry {
            id: "m".to_string(),
            name: "M".to_string(),
            family,
            quality: Quality::Good,
            needs: Needs::Any,
            files: Vec::new(),
            license: "MIT".to_string(),
            license_status: LicenseStatus::Clean,
            runs_on,
            sdr_vocals: None,
            notes: None,
        }
    }

    #[test]
    fn test_providers_are_the_host_options_the_model_runs_on() {
        let model = model_with(vec![Provider::Cpu, Provider::WebGpu], Family::Scnet);
        let available = [
            RunOn::Best,
            RunOn::Processor,
            RunOn::GraphicsCard,
            RunOn::AiAccelerator,
        ];
        assert_eq!(
            crate::providers::speed_test_providers(&model, &available),
            vec![Provider::Cpu, Provider::WebGpu],
            "CoreML is left out: the model does not run on it"
        );
        assert_eq!(
            crate::providers::speed_test_providers(&model, &[RunOn::Best]),
            Vec::<Provider>::new(),
            "no host option means nothing to test"
        );
    }

    #[test]
    fn scnet_benchmark_clip_is_one_warmup_and_one_measured_chunk() {
        assert_eq!(
            benchmark_clip_seconds(Family::Scnet),
            (SCNET_SEG + SCNET_STRIDE).div_ceil(SAMPLE_RATE as usize)
        );
        assert_eq!(benchmark_clip_seconds(Family::RoformerCore), 15);
    }
}
