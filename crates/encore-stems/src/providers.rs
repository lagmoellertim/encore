//! Execution providers (`Run on`) and compute budgets (`Speed`) for stem separation
//! (doc-37 decision 10, "Performance").
//!
//! Public types and function signatures are laid here; the runtime detection, resolution,
//! thread/duty-cycle scheduling, and multi-provider session builder are filled in by `bd-p3.15.5`.

use crate::catalog::ModelEntry;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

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
}

/// User-facing *Run on* setting (doc-37 decision 10).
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
}

/// User-facing *Speed* setting controlling CPU thread count or accelerator duty cycle
/// (doc-37 decision 10).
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
    /// (drives the Performance notice in doc-37).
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

/// Returns the [`RunOn`] options available on this computer:
/// [`RunOn::Best`], [`RunOn::Processor`] always, [`RunOn::GraphicsCard`] when a WebGPU adapter
/// exists, and [`RunOn::AiAccelerator`] on macOS when CoreML is available.
pub fn available_options() -> Vec<RunOn> {
    unimplemented!("implemented by bd-p3.15.5")
}

/// Returns the subset of [`available_options()`] that `model`'s catalog `runs_on` allows
/// ([`RunOn::Best`] is always included).
pub fn options_for(_model: &ModelEntry) -> Vec<RunOn> {
    unimplemented!("implemented by bd-p3.15.5")
}

/// Resolves a saved `requested` [`RunOn`] choice for `model` given the host's `available` options
/// and the provider that was fastest in `model`'s speed test (if tested).
///
/// If `requested` is not allowed for `model` or not in `available`, resolves to [`RunOn::Best`]
/// with `fell_back = true`. [`RunOn::Best`] resolves to `fastest_tested` if allowed, otherwise
/// [`Provider::Cpu`].
pub fn resolve_run_on(
    _requested: RunOn,
    _model: &ModelEntry,
    _available: &[RunOn],
    _fastest_tested: Option<Provider>,
) -> ResolvedRunOn {
    unimplemented!("implemented by bd-p3.15.5")
}

/// Computes the intra-op thread count for `speed` given `logical_cores`:
/// Slow = quarter, Balanced = half, Fast = all (always at least 1).
pub fn intra_op_threads(_speed: Speed, _logical_cores: usize) -> usize {
    unimplemented!("implemented by bd-p3.15.5")
}

/// Returns the accelerator duty cycle for `speed`:
/// Slow = `Some(0.25)`, Balanced = `Some(0.50)`, Fast = `None`.
pub fn accelerator_duty_cycle(_speed: Speed) -> Option<f32> {
    unimplemented!("implemented by bd-p3.15.5")
}

/// Builds a [`SessionConfig`] for `provider` and `speed` on the current machine.
pub fn session_config(_provider: Provider, _speed: Speed) -> SessionConfig {
    unimplemented!("implemented by bd-p3.15.5")
}

/// Opens an ONNX Runtime [`ort::session::Session`] for `model_path` using `config` and
/// `cache_dir` (for compiled CoreML models on macOS).
pub fn open_session(
    _model_path: &Path,
    _config: &SessionConfig,
    _cache_dir: &Path,
) -> Result<ort::session::Session> {
    unimplemented!("implemented by bd-p3.15.5")
}
