//! Execution providers (`Run on`) and compute budgets (`Speed`) for stem separation
//! Hardware execution-provider detection and selection.
//!
//! Hardware detection, option filtering/resolution, CPU thread / accelerator duty-cycle budgets,
//! and multi-provider ONNX Runtime session construction live here so both `separate` and
//! `SpeedTest` share the exact same provider behavior.

use crate::catalog::ModelEntry;
use crate::{Error, Result};
use ort::environment::Environment;
use ort::ep::ExecutionProvider;
use ort::session::builder::{AutoDevicePolicy, SessionBuilder};
use ort::session::Session;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Concrete ONNX Runtime execution provider identifier used in the catalog's `runs_on` list
/// and when building an inference session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Provider {
    /// CPU execution provider (always available).
    #[serde(rename = "cpu")]
    Cpu,
    /// WebGPU execution provider through Dawn (Metal on macOS, D3D12 on Windows, Vulkan on Linux).
    #[serde(rename = "webgpu")]
    WebGpu,
    /// CoreML execution provider (macOS only).
    #[serde(rename = "coreml")]
    CoreMl,
}

impl Provider {
    /// Canonical lowercase name matching `models.toml`'s `runs_on` entries.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::WebGpu => "webgpu",
            Self::CoreMl => "coreml",
        }
    }

    /// Parses a provider name (`"cpu"`, `"webgpu"`, `"coreml"`).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "cpu" => Some(Self::Cpu),
            "webgpu" => Some(Self::WebGpu),
            "coreml" => Some(Self::CoreMl),
            _ => None,
        }
    }

    /// Converts this concrete [`Provider`] into its corresponding user-facing [`RunOn`] choice.
    pub fn to_run_on(self) -> RunOn {
        RunOn::from_provider(self)
    }
}

/// User-facing *Run on* setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunOn {
    /// Automatically choose the provider that was fastest in this model's speed test
    /// (defaults to CPU before any test).
    #[default]
    Best,
    /// Run on the CPU.
    Processor,
    /// Run on the GPU via WebGPU (Dawn).
    GraphicsCard,
    /// Run on Apple's CoreML accelerator (macOS only).
    AiAccelerator,
}

impl RunOn {
    /// Converts a concrete [`RunOn`] choice into its [`Provider`], or `None` for [`RunOn::Best`].
    pub fn to_provider(self) -> Option<Provider> {
        match self {
            Self::Best => None,
            Self::Processor => Some(Provider::Cpu),
            Self::GraphicsCard => Some(Provider::WebGpu),
            Self::AiAccelerator => Some(Provider::CoreMl),
        }
    }

    /// Converts a concrete [`Provider`] into its corresponding [`RunOn`] option.
    pub fn from_provider(provider: Provider) -> Self {
        match provider {
            Provider::Cpu => Self::Processor,
            Provider::WebGpu => Self::GraphicsCard,
            Provider::CoreMl => Self::AiAccelerator,
        }
    }
}

/// User-facing *Speed* setting controlling CPU thread count or accelerator duty cycle
/// Maps the *Run on* setting to an ONNX Runtime execution provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Speed {
    /// Quarter of logical CPU cores, or 25% duty cycle on an accelerator.
    Slow,
    /// Half of logical CPU cores, or 50% duty cycle on an accelerator (default).
    #[default]
    Balanced,
    /// All logical CPU cores, or 100% duty cycle on an accelerator.
    Fast,
}

/// Outcome of resolving a saved [`RunOn`] preference against a model and the host's hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedRunOn {
    /// The option originally requested by the user/settings.
    pub requested: RunOn,
    /// The option effectively used (`RunOn::Best` when `fell_back` is true).
    pub effective: RunOn,
    /// The concrete execution provider selected for ONNX Runtime.
    pub provider: Provider,
    /// True when `requested` is not supported by the model or this computer and fell back to Best
    /// (drives the Performance notice).
    pub fell_back: bool,
}

/// Concrete session parameters derived from a [`Provider`] and [`Speed`] preset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionConfig {
    /// Execution provider to register on the ONNX Runtime session.
    pub provider: Provider,
    /// Number of intra-op CPU threads to configure on the session (at least 1).
    pub intra_threads: usize,
    /// Optional busy duty cycle in `(0.0, 1.0)` for GPU/accelerator pacing between chunks.
    /// `None` means run chunks back-to-back without sleeping.
    pub duty_cycle: Option<f32>,
}

static ORT_ENV: OnceLock<std::result::Result<Environment, String>> = OnceLock::new();
static WEBGPU_AVAILABLE: OnceLock<bool> = OnceLock::new();
#[cfg(target_os = "macos")]
static COREML_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn ort_err<T, R>(r: std::result::Result<T, ort::Error<R>>) -> Result<T> {
    r.map_err(|e| Error::Onnx(e.to_string()))
}

fn shared_env() -> Result<Environment> {
    ORT_ENV
        .get_or_init(|| ort::init().build().map_err(|e| e.to_string()))
        .clone()
        .map_err(Error::Onnx)
}

fn probe_webgpu() -> bool {
    *WEBGPU_AVAILABLE.get_or_init(|| {
        let Ok(env) = shared_env() else {
            return false;
        };
        if !ort::ep::WebGPU::is_available().unwrap_or(false) {
            return false;
        }
        // Verify that the WebGPU EP can actually be registered with Dawn on this machine
        // (not merely compiled into ONNX Runtime).
        let Ok(builder) = Session::builder(&env) else {
            return false;
        };
        let ep = ort::ep::WebGPU::default().build().error_on_failure();
        match builder.with_execution_providers([ep]) {
            Ok(_) => true,
            Err(err) => {
                tracing::debug!(error = %err, "WebGPU execution provider unavailable on this host");
                false
            }
        }
    })
}

#[cfg(target_os = "macos")]
fn probe_coreml() -> bool {
    *COREML_AVAILABLE.get_or_init(|| {
        if shared_env().is_err() {
            return false;
        }
        ort::ep::CoreML::is_available().unwrap_or(false)
    })
}

#[cfg(not(target_os = "macos"))]
fn probe_coreml() -> bool {
    false
}

/// Returns the [`RunOn`] options available on this computer:
/// [`RunOn::Best`], [`RunOn::Processor`] always, [`RunOn::GraphicsCard`] when a WebGPU adapter
/// exists, and [`RunOn::AiAccelerator`] on macOS when CoreML is available.
pub fn available_options() -> Vec<RunOn> {
    let mut options = vec![RunOn::Best, RunOn::Processor];
    if probe_webgpu() {
        options.push(RunOn::GraphicsCard);
    }
    if probe_coreml() {
        options.push(RunOn::AiAccelerator);
    }
    options
}

/// Returns the subset of [`available_options()`] that `model`'s catalog `runs_on` allows
/// ([`RunOn::Best`] is always included).
pub fn options_for(model: &ModelEntry) -> Vec<RunOn> {
    options_for_with_available(model, &available_options())
}

/// Pure version of [`options_for`] that filters an explicit list of host `available` options
/// against `model.runs_on` (always preserving [`RunOn::Best`]).
pub fn options_for_with_available(model: &ModelEntry, available: &[RunOn]) -> Vec<RunOn> {
    available
        .iter()
        .copied()
        .filter(|opt| match opt.to_provider() {
            None => true,
            Some(provider) => model.runs_on.contains(&provider),
        })
        .collect()
}

/// Returns the concrete providers the speed test measures for `model`: every option in
/// `available` that `model`'s `runs_on` allows, in order, without [`RunOn::Best`].
pub fn speed_test_providers(model: &ModelEntry, available: &[RunOn]) -> Vec<Provider> {
    options_for_with_available(model, available)
        .into_iter()
        .filter_map(|opt| opt.to_provider())
        .collect()
}

/// Resolves a saved `requested` [`RunOn`] choice for `model` given the host's `available` options
/// and the provider that was fastest in `model`'s speed test (if tested).
///
/// If `requested` is not allowed for `model` or not in `available`, resolves to [`RunOn::Best`]
/// with `fell_back = true`. [`RunOn::Best`] resolves to `fastest_tested` if allowed, otherwise
/// [`Provider::Cpu`].
pub fn resolve_run_on(
    requested: RunOn,
    model: &ModelEntry,
    available: &[RunOn],
    fastest_tested: Option<Provider>,
) -> ResolvedRunOn {
    let is_allowed = |provider: Provider| {
        model.runs_on.contains(&provider) && available.contains(&RunOn::from_provider(provider))
    };

    let best_provider = fastest_tested
        .filter(|&p| is_allowed(p))
        .or_else(|| is_allowed(Provider::Cpu).then_some(Provider::Cpu))
        .or_else(|| model.runs_on.iter().copied().find(|&p| is_allowed(p)))
        .unwrap_or(Provider::Cpu);

    match requested {
        RunOn::Best => ResolvedRunOn {
            requested,
            effective: RunOn::Best,
            provider: best_provider,
            fell_back: false,
        },
        concrete => {
            let provider = concrete
                .to_provider()
                .expect("non-Best RunOn variant maps to a concrete Provider");
            if is_allowed(provider) {
                ResolvedRunOn {
                    requested,
                    effective: concrete,
                    provider,
                    fell_back: false,
                }
            } else {
                ResolvedRunOn {
                    requested,
                    effective: RunOn::Best,
                    provider: best_provider,
                    fell_back: true,
                }
            }
        }
    }
}

/// Computes the intra-op thread count for `speed` given `logical_cores`:
/// Slow = quarter, Balanced = half, Fast = all (always at least 1).
pub fn intra_op_threads(speed: Speed, logical_cores: usize) -> usize {
    match speed {
        Speed::Slow => (logical_cores / 4).max(1),
        Speed::Balanced => (logical_cores / 2).max(1),
        Speed::Fast => logical_cores.max(1),
    }
}

/// Returns the accelerator duty cycle for `speed`:
/// Slow = `Some(0.25)`, Balanced = `Some(0.50)`, Fast = `None`.
pub fn accelerator_duty_cycle(speed: Speed) -> Option<f32> {
    match speed {
        Speed::Slow => Some(0.25),
        Speed::Balanced => Some(0.50),
        Speed::Fast => None,
    }
}

/// Returns the number of logical CPU cores detected on this machine (at least 1).
pub fn logical_cores() -> usize {
    std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1)
}

/// Builds a [`SessionConfig`] for `provider` and `speed` assuming `logical_cores` CPU cores.
///
/// On [`Provider::Cpu`], `duty_cycle` is always `None` (CPU throttling is controlled by
/// `intra_threads`). On [`Provider::WebGpu`] and [`Provider::CoreMl`], `duty_cycle` follows
/// [`accelerator_duty_cycle`].
pub fn session_config_for_cores(
    provider: Provider,
    speed: Speed,
    logical_cores: usize,
) -> SessionConfig {
    let duty_cycle = match provider {
        Provider::Cpu => None,
        Provider::WebGpu | Provider::CoreMl => accelerator_duty_cycle(speed),
    };
    SessionConfig {
        provider,
        intra_threads: intra_op_threads(speed, logical_cores),
        duty_cycle,
    }
}

/// Builds a [`SessionConfig`] for `provider` and `speed` on the current machine.
pub fn session_config(provider: Provider, speed: Speed) -> SessionConfig {
    session_config_for_cores(provider, speed, logical_cores())
}

/// Computes how long to sleep after a chunk that ran for `chunk_elapsed` so the accelerator
/// stays busy for `duty_cycle` of wall time (`busy / (busy + sleep) == duty`).
///
/// Returns `None` when `duty_cycle` is `None`, outside `(0.0, 1.0)`, or `chunk_elapsed` is zero.
pub fn chunk_sleep_duration(chunk_elapsed: Duration, duty_cycle: Option<f32>) -> Option<Duration> {
    let duty = duty_cycle?;
    if !duty.is_finite() || duty <= 0.0 || duty >= 1.0 || chunk_elapsed.is_zero() {
        return None;
    }
    let sleep_secs = chunk_elapsed.as_secs_f64() * ((1.0 - duty as f64) / duty as f64);
    if !sleep_secs.is_finite() || sleep_secs <= 0.0 {
        return None;
    }
    Some(Duration::from_secs_f64(sleep_secs))
}

/// Sleeps between chunks to honor `duty_cycle`, waking up promptly if `cancel` is set.
pub fn pace_chunk(
    chunk_elapsed: Duration,
    duty_cycle: Option<f32>,
    cancel: &AtomicBool,
) -> Result<()> {
    let Some(total_sleep) = chunk_sleep_duration(chunk_elapsed, duty_cycle) else {
        return Ok(());
    };
    let deadline = Instant::now() + total_sleep;
    const SLICE: Duration = Duration::from_millis(25);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let now = Instant::now();
        if now >= deadline {
            return Ok(());
        }
        std::thread::sleep((deadline - now).min(SLICE));
    }
}

/// Configures an ONNX Runtime [`SessionBuilder`] according to `config` and `cache_dir` without
/// yet loading a model file.
pub fn build_session_builder(config: &SessionConfig, cache_dir: &Path) -> Result<SessionBuilder> {
    let env = shared_env()?;
    let mut builder = ort_err(Session::builder(&env))?;
    // ONNX Runtime 1.22+ defaults to automatic device selection; pin it to what we register.
    builder = ort_err(builder.with_auto_device(AutoDevicePolicy::Default))?;
    builder = ort_err(builder.with_intra_threads(config.intra_threads.max(1)))?;

    match config.provider {
        Provider::Cpu => {
            // Without ONNX Runtime's arena: it keeps the most a run ever needed, in big steps. Measured with
            // the kara2 model on Linux: 3.2 GB kept and at the peak, against 0.6 GB kept and 1.8 GB at the peak
            // without, for 7 % less speed.
            let ep = ort::ep::CPU::default().with_arena_allocator(false).build();
            builder = builder
                .with_execution_providers([ep])
                .map_err(|e| Error::Onnx(e.to_string()))?;
        }
        Provider::WebGpu => {
            let ep = ort::ep::WebGPU::default().build().error_on_failure();
            builder = builder.with_execution_providers([ep]).map_err(|e| {
                Error::ProviderUnavailable(format!("WebGPU execution provider failed: {e}"))
            })?;
        }
        Provider::CoreMl => {
            #[cfg(target_os = "macos")]
            {
                std::fs::create_dir_all(cache_dir)?;
                let ep = ort::ep::CoreML::default()
                    .with_model_format(ort::ep::coreml::ModelFormat::MLProgram)
                    .with_compute_units(ort::ep::coreml::ComputeUnits::All)
                    .with_static_input_shapes(true)
                    .with_model_cache_dir(cache_dir.display())
                    .build()
                    .error_on_failure();
                builder = builder.with_execution_providers([ep]).map_err(|e| {
                    Error::ProviderUnavailable(format!("CoreML execution provider failed: {e}"))
                })?;
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = cache_dir;
                return Err(Error::ProviderUnavailable(
                    "CoreML (AI accelerator) is only available on macOS".to_string(),
                ));
            }
        }
    }

    Ok(builder)
}

/// Opens an ONNX Runtime [`ort::session::Session`] for `model_path` using `config` and
/// `cache_dir` (for compiled CoreML models on macOS).
pub fn open_session(
    model_path: &Path,
    config: &SessionConfig,
    cache_dir: &Path,
) -> Result<Session> {
    let mut builder = build_session_builder(config, cache_dir)?;
    ort_err(builder.commit_from_file(model_path))
}
