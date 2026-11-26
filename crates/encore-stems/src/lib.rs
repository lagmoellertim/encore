//! Stem separation library for Encore: model catalog, chunked overlap-add separation
//! (`roformer-core`, `scnet`, and test-only `fake`), Ogg Vorbis encoding, and the public
//! model store and execution-provider APIs.

pub mod catalog;
pub mod encode;
pub mod models;
pub mod providers;
pub mod separate;
pub mod stft;

pub use catalog::{
    Catalog, Family, FileEntry, LicenseStatus, ModelEntry, Needs, Quality, EMBEDDED_CATALOG_TOML,
};
pub use encode::{encode_ogg, OGG_QUALITY};
pub use models::{DownloadProgress, ModelStore, SpeedTest, SpeedTestResult};
pub use providers::{
    available_options, options_for, Provider, ResolvedRunOn, RunOn, SessionConfig, Speed,
};
pub use separate::{separate, separate_samples, SeparateOptions, Separation, SAMPLE_RATE};

/// Result type returned by `encore-stems` operations.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors produced by stem catalog loading, downloads, separation, and encoding.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("catalog error: {0}")]
    Catalog(String),

    #[error("unknown model `{0}`")]
    UnknownModel(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("audio decode error: {0}")]
    Decode(String),

    #[error("ogg encode error: {0}")]
    Encode(String),

    #[error("ONNX Runtime error: {0}")]
    Onnx(String),

    #[error("download error: {0}")]
    Download(String),

    #[error("another model download is already in progress")]
    DownloadInProgress,

    #[error("SHA-256 mismatch for {file}: expected {expected}, got {actual}")]
    HashMismatch {
        file: String,
        expected: String,
        actual: String,
    },

    #[error("size mismatch for {file}: expected {expected} bytes, got {actual} bytes")]
    SizeMismatch {
        file: String,
        expected: u64,
        actual: u64,
    },

    #[error("operation cancelled")]
    Cancelled,

    #[error("execution provider unavailable: {0}")]
    ProviderUnavailable(String),
}

/// Overlap-add accumulator with per-sample weight normalization.
///
/// Chunks are added into planar accumulators; finalizing any range whose contributing chunks
/// have all been added divides each sample by its accumulated weight, producing exact
/// reconstruction wherever weights cover the signal.
pub struct OverlapAdd {
    acc: Vec<Vec<f32>>,
    weight: Vec<f32>,
}

impl OverlapAdd {
    /// Creates an accumulator with `planes` channels of `total` samples each.
    pub fn new(planes: usize, total: usize) -> Self {
        Self {
            acc: vec![vec![0.0; total]; planes],
            weight: vec![0.0; total],
        }
    }

    /// Adds `count` samples per plane, taken from `block` (planar, `segment` samples per plane)
    /// starting at `local`, into the accumulator at `offset` with `weights[..count]`.
    pub fn add(
        &mut self,
        offset: usize,
        block: &[f32],
        segment: usize,
        local: usize,
        count: usize,
        weights: &[f32],
    ) {
        let planes = self.acc.len();
        for p in 0..planes {
            let src = &block[p * segment + local..p * segment + local + count];
            let dst = &mut self.acc[p][offset..offset + count];
            for i in 0..count {
                dst[i] += src[i] * weights[i];
            }
        }
        for (dst_w, &w) in self.weight[offset..offset + count]
            .iter_mut()
            .zip(&weights[..count])
        {
            *dst_w += w;
        }
    }

    /// Normalizes finalized samples in `start..end` for `plane`, multiplying by `scale`, and
    /// writes them into `dst` (which must have length `end - start`).
    pub fn finalize_range(
        &self,
        plane: usize,
        start: usize,
        end: usize,
        scale: f32,
        dst: &mut [f32],
    ) {
        let src = &self.acc[plane][start..end];
        let w = &self.weight[start..end];
        for i in 0..dst.len() {
            dst[i] = if w[i] > 0.0 {
                (src[i] / w[i]) * scale
            } else {
                0.0
            };
        }
    }

    /// Normalizes all planes across the entire buffer and returns them.
    pub fn finish(mut self) -> Vec<Vec<f32>> {
        for plane in &mut self.acc {
            for (v, w) in plane.iter_mut().zip(&self.weight) {
                *v = if *w > 0.0 { *v / *w } else { 0.0 };
            }
        }
        self.acc
    }
}

/// Triangular cross-fade window of length `segment`, peak-normalized, strictly positive everywhere.
pub fn triangular(segment: usize) -> Vec<f32> {
    let half = segment / 2;
    (0..segment)
        .map(|i| {
            if i < half {
                (i + 1) as f32
            } else {
                (segment - i) as f32
            }
        })
        .map(|v| v / half.max(1) as f32)
        .collect()
}

/// Trapezoidal cross-fade window of length `segment` with linear ramps of `fade` samples at
/// both ends (used by SCNet), strictly positive everywhere.
pub fn trapezoidal(segment: usize, fade: usize) -> Vec<f32> {
    let fade = fade.max(1);
    (0..segment)
        .map(|i| ((i + 1).min(segment - i).min(fade) as f32) / fade as f32)
        .collect()
}

/// Null-test residual energy of `sum` against `reference`, in dB below the reference's energy
/// (more negative is better; returns `NaN` if any sample is non-finite).
pub fn null_db(reference: &[f32], sum: &[f32]) -> f64 {
    let (mut e_ref, mut e_res) = (0f64, 0f64);
    for (r, s) in reference.iter().zip(sum) {
        let d = (*r - *s) as f64;
        e_ref += (*r as f64) * (*r as f64);
        e_res += d * d;
    }
    if !e_res.is_finite() {
        return f64::NAN;
    }
    10.0 * (e_res.max(1e-30) / e_ref.max(1e-30)).log10()
}
