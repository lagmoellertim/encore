//! Audio decoding, resampling, and chunked overlap-add stem separation.
//!
//! Shipped families:
//! - `roformer-core` (Duality, Duality Karaoke): host STFT (`n_fft = 2048`, `hop = 441`, periodic
//!   Hann), 1 or 2 complex masks; for 2-mask karaoke models (`duality-kara2-student`) `vocals` is
//!   the lead vocal (`vocals_all - backing`) so `instrumental = mix - vocals` retains backing
//!   singers.
//! - `scnet` (SCNet): host STFT (`n_fft = 4096`, `hop = 1024`, rectangular window), whole-track
//!   mean/std normalization, extracts vocals (source 3), and computes `instrumental = mix - vocals`.
//! - `fake` (feature `fake-model` only): vocals = mix at half level, no ONNX Runtime.

use crate::catalog::{Family, ModelEntry};
use crate::providers::{self, Provider, SessionConfig, Speed};
use crate::stft::CenterStft;
use crate::{null_db, trapezoidal, triangular, Error, OverlapAdd, Result};
use ort::session::Session;
use ort::value::Tensor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Target sample rate for all separation models and output stems (44.1 kHz).
pub const SAMPLE_RATE: u32 = 44_100;

// --- RoFormer core (`roformer-core`) constants --------------------------------------------------

pub const ROFORMER_NFFT: usize = 2048;
pub const ROFORMER_HOP: usize = 441;
pub const ROFORMER_DEFAULT_FRAMES: usize = 1100;
pub const ROFORMER_DEFAULT_SEG: usize = ROFORMER_HOP * (ROFORMER_DEFAULT_FRAMES - 1);
pub const ROFORMER_DEFAULT_STRIDE: usize = ROFORMER_DEFAULT_SEG * 3 / 4;

// --- SCNet (`scnet`) constants ------------------------------------------------------------------

pub const SCNET_SEG: usize = 485_100;
pub const SCNET_NFFT: usize = 4096;
pub const SCNET_HOP: usize = 1024;
pub const SCNET_BINS: usize = 2049;
pub const SCNET_FRAMES: usize = 476;
pub const SCNET_STRIDE: usize = SCNET_SEG / 4;
pub const SCNET_FADE: usize = SCNET_SEG / 10;

// --- Fake family (`fake-model` feature only) ----------------------------------------------------

#[cfg(feature = "fake-model")]
const FAKE_SEG: usize = (SAMPLE_RATE as usize) * 4;
#[cfg(feature = "fake-model")]
const FAKE_STRIDE: usize = (SAMPLE_RATE as usize) * 2;

/// Marker retained in any artifact compiled with the `fake-model` feature so
/// `scripts/check-release.ts` fails if it ever reaches a release build.
#[cfg(feature = "fake-model")]
#[used]
pub static FAKE_MODEL_MARKER: [u8; 23] = *b"encore-stems-fake-model";

/// Options controlling a [`separate`] or [`separate_samples`] run.
#[derive(Debug, Clone)]
pub struct SeparateOptions {
    /// Directory containing the model's downloaded files (`<models_dir>/<id>/`).
    /// Ignored when running the test-only `fake` family.
    pub model_dir: PathBuf,
    /// Execution provider to run inference on (defaults to [`Provider::Cpu`]).
    pub provider: Provider,
    /// Speed / resource budget preset (defaults to [`Speed::Balanced`]).
    pub speed: Speed,
    /// Optional directory for compiled accelerator caches (e.g. CoreML on macOS).
    pub cache_dir: Option<PathBuf>,
    /// Cooperative cancellation flag checked before decoding and between chunks.
    pub cancel: Arc<AtomicBool>,
}

impl SeparateOptions {
    /// Creates options pointing at `model_dir` on the CPU at balanced speed, uncanceled.
    pub fn new(model_dir: PathBuf) -> Self {
        Self {
            model_dir,
            provider: Provider::Cpu,
            speed: Speed::Balanced,
            cache_dir: None,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn with_provider(mut self, provider: Provider) -> Self {
        self.provider = provider;
        self
    }

    pub fn with_speed(mut self, speed: Speed) -> Self {
        self.speed = speed;
        self
    }

    pub fn with_cache_dir(mut self, cache_dir: PathBuf) -> Self {
        self.cache_dir = Some(cache_dir);
        self
    }

    pub fn with_cancel(mut self, cancel: Arc<AtomicBool>) -> Self {
        self.cancel = cancel;
        self
    }
}

/// Separated stereo stems returned by [`separate`] and [`separate_samples`].
#[derive(Debug, Clone)]
pub struct Separation {
    /// Sample rate in Hz (always [`SAMPLE_RATE`]).
    pub sample_rate: u32,
    /// Planar stereo vocals (`[left, right]`).
    pub vocals: [Vec<f32>; 2],
    /// Planar stereo instrumental (`[left, right]`), always `mix - vocals`.
    pub instrumental: [Vec<f32>; 2],
}

/// Decodes `input` with Symphonia, resamples to 44.1 kHz stereo if needed, separates it into
/// vocals and instrumental (`mix - vocals` for every family) in overlapping chunks, streams each
/// finalized chunk to `on_chunk(start_frame, vocals, instrumental)`, and returns both full stems.
///
/// Checks `options.cancel` before decoding and between every chunk, returning
/// [`Error::Cancelled`] if set.
pub fn separate<F>(
    input: &Path,
    model: &ModelEntry,
    options: &SeparateOptions,
    on_chunk: F,
) -> Result<Separation>
where
    F: FnMut(usize, [&[f32]; 2], [&[f32]; 2]),
{
    if options.cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    let mix = decode_stereo_44k(input)?;
    separate_samples(&mix, model, options, on_chunk)
}

/// Separates an already-decoded 44.1 kHz planar stereo `mix` into vocals and instrumental stems,
/// streaming finalized chunks to `on_chunk(start_frame, vocals, instrumental)`.
pub fn separate_samples<F>(
    mix: &[Vec<f32>; 2],
    model: &ModelEntry,
    options: &SeparateOptions,
    on_chunk: F,
) -> Result<Separation>
where
    F: FnMut(usize, [&[f32]; 2], [&[f32]; 2]),
{
    if mix[0].len() != mix[1].len() {
        return Err(Error::Decode(format!(
            "stereo mix channels have different lengths: left={}, right={}",
            mix[0].len(),
            mix[1].len()
        )));
    }
    if options.cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }

    match model.family {
        Family::RoformerCore | Family::Scnet => {
            let (mut session, config) = open_model_session(model, options)?;
            separate_samples_with_session(
                &mut session,
                mix,
                model,
                config.duty_cycle,
                &options.cancel,
                on_chunk,
            )
        }
        #[cfg(feature = "fake-model")]
        Family::Fake => separate_fake(mix, &options.cancel, on_chunk),
    }
}

/// Runs separation on an already-opened ONNX Runtime [`Session`] (so callers such as speed tests
/// can exclude session load time from inference timing).
pub fn separate_samples_with_session<F>(
    session: &mut Session,
    mix: &[Vec<f32>; 2],
    model: &ModelEntry,
    duty_cycle: Option<f32>,
    cancel: &AtomicBool,
    on_chunk: F,
) -> Result<Separation>
where
    F: FnMut(usize, [&[f32]; 2], [&[f32]; 2]),
{
    if mix[0].len() != mix[1].len() {
        return Err(Error::Decode(format!(
            "stereo mix channels have different lengths: left={}, right={}",
            mix[0].len(),
            mix[1].len()
        )));
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }

    match model.family {
        Family::RoformerCore => separate_roformer_core(session, mix, duty_cycle, cancel, on_chunk),
        Family::Scnet => separate_scnet(session, mix, duty_cycle, cancel, on_chunk),
        #[cfg(feature = "fake-model")]
        Family::Fake => separate_fake(mix, cancel, on_chunk),
    }
}

/// Decodes any Symphonia-supported audio file (WAV, MP3, OGG, FLAC, AAC/MP4) to planar stereo
/// `f32` samples at [`SAMPLE_RATE`] (44.1 kHz).
pub fn decode_stereo_44k(path: &Path) -> Result<[Vec<f32>; 2]> {
    let file_bytes: Arc<[u8]> = std::fs::read(path)?.into();
    let probed = probe_audio(path, || {
        MediaSourceStream::new(
            Box::new(std::io::Cursor::new(Arc::clone(&file_bytes))),
            Default::default(),
        )
    })?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| Error::Decode(format!("no audio track found in {}", path.display())))?;

    let track_id = track.id;
    let src_rate = track.codec_params.sample_rate.unwrap_or(SAMPLE_RATE);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| Error::Decode(format!("creating decoder for {}: {e}", path.display())))?;

    let mut interleaved = Vec::with_capacity((src_rate as usize) * 4);
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let channels = spec.channels.count();
                let need_new = sample_buf
                    .as_ref()
                    .map(|b| b.capacity() < decoded.capacity())
                    .unwrap_or(true);
                if need_new {
                    sample_buf = Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
                }
                if let Some(buf) = sample_buf.as_mut() {
                    buf.copy_interleaved_ref(decoded);
                    let samples = buf.samples();
                    match channels {
                        1 => {
                            for &s in samples {
                                interleaved.push(s);
                                interleaved.push(s);
                            }
                        }
                        2 => interleaved.extend_from_slice(samples),
                        ch if ch > 2 => {
                            for frame in samples.chunks_exact(ch) {
                                interleaved.push(frame[0]);
                                interleaved.push(frame[1]);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => {
                return Err(Error::Decode(format!(
                    "decoding packet in {}: {e}",
                    path.display()
                )));
            }
        }
    }

    let resampled = if src_rate != SAMPLE_RATE {
        resample_hermite_stereo(&interleaved, src_rate, SAMPLE_RATE)
    } else {
        interleaved
    };

    let frames = resampled.len() / 2;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for frame in resampled.as_chunks::<2>().0 {
        left.push(frame[0]);
        right.push(frame[1]);
    }
    Ok([left, right])
}

/// Content-first Symphonia probing, falling back to the file extension (matches
/// `encore_audio::playback::probe_audio`, so misnamed containers like AAC-in-MP4 under `.mp3`
/// still decode).
fn probe_audio<F>(path: &Path, open: F) -> Result<symphonia::core::probe::ProbeResult>
where
    F: Fn() -> MediaSourceStream,
{
    let probe = symphonia::default::get_probe();
    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();
    if let Ok(probed) = probe.format(&Hint::new(), open(), &format_opts, &metadata_opts) {
        return Ok(probed);
    }
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    probe
        .format(&hint, open(), &format_opts, &metadata_opts)
        .map_err(|e| Error::Decode(format!("probing {}: {e}", path.display())))
}

/// 4-point cubic Hermite (Catmull-Rom) resampler for interleaved stereo f32 audio.
fn resample_hermite_stereo(input: &[f32], in_rate: u32, out_rate: u32) -> Vec<f32> {
    if in_rate == out_rate || input.is_empty() {
        return input.to_vec();
    }
    let in_frames = input.len() / 2;
    let ratio = in_rate as f64 / out_rate as f64;
    let out_frames = ((in_frames as f64) / ratio).round() as usize;
    let mut out = Vec::with_capacity(out_frames * 2);

    let hermite = |y_prev: f32, y0: f32, y1: f32, y_next: f32, frac: f32| -> f32 {
        let c0 = y0;
        let c1 = 0.5 * (y1 - y_prev);
        let c2 = y_prev - 2.5 * y0 + 2.0 * y1 - 0.5 * y_next;
        let c3 = 0.5 * (y_next - y_prev) + 1.5 * (y0 - y1);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    };

    for f in 0..out_frames {
        let in_pos = f as f64 * ratio;
        let idx0 = in_pos.floor() as usize;
        let frac = (in_pos - idx0 as f64) as f32;

        let idx_prev = idx0.saturating_sub(1);
        let idx1 = (idx0 + 1).min(in_frames.saturating_sub(1));
        let idx2 = (idx0 + 2).min(in_frames.saturating_sub(1));

        for c in 0..2 {
            let y_prev = input[idx_prev * 2 + c];
            let y0 = input[idx0 * 2 + c];
            let y1 = input[idx1 * 2 + c];
            let y_next = input[idx2 * 2 + c];
            out.push(hermite(y_prev, y0, y1, y_next, frac));
        }
    }
    out
}

fn ort_err<T, R>(r: std::result::Result<T, ort::Error<R>>) -> Result<T> {
    r.map_err(|e| Error::Onnx(e.to_string()))
}

pub fn open_model_session(
    model: &ModelEntry,
    options: &SeparateOptions,
) -> Result<(Session, SessionConfig)> {
    let graph = model
        .graph()
        .ok_or_else(|| Error::Catalog(format!("model `{}` has no ONNX graph file", model.id)))?;
    let model_path = options.model_dir.join(graph);
    if !model_path.exists() {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("model graph not found at {}", model_path.display()),
        )));
    }
    let config = providers::session_config(options.provider, options.speed);
    let cache_dir = options
        .cache_dir
        .clone()
        .unwrap_or_else(|| options.model_dir.join("cache"));
    let session = providers::open_session(&model_path, &config, &cache_dir)?;
    Ok((session, config))
}

/// A model opened once and reused for many separations (a live split runs one per segment).
/// The fake family has no session and separates without one.
pub struct OpenedModel {
    session: Option<Session>,
    duty_cycle: Option<f32>,
}

impl OpenedModel {
    /// Opens the model's session (none for the fake family).
    pub fn open(model: &ModelEntry, options: &SeparateOptions) -> Result<Self> {
        #[cfg(feature = "fake-model")]
        if matches!(model.family, Family::Fake) {
            return Ok(Self {
                session: None,
                duty_cycle: None,
            });
        }
        let (session, config) = open_model_session(model, options)?;
        Ok(Self {
            session: Some(session),
            duty_cycle: config.duty_cycle,
        })
    }

    /// Separates `mix` on the opened session. `options.cancel` is checked between chunks, as
    /// in [`separate_samples`].
    pub fn separate<F>(
        &mut self,
        mix: &[Vec<f32>; 2],
        model: &ModelEntry,
        options: &SeparateOptions,
        on_chunk: F,
    ) -> Result<Separation>
    where
        F: FnMut(usize, [&[f32]; 2], [&[f32]; 2]),
    {
        match self.session.as_mut() {
            Some(session) => separate_samples_with_session(
                session,
                mix,
                model,
                self.duty_cycle,
                &options.cancel,
                on_chunk,
            ),
            None => separate_samples(mix, model, options, on_chunk),
        }
    }
}

fn chunk_count(total: usize, segment: usize, stride: usize) -> usize {
    if total == 0 {
        0
    } else if total <= segment {
        1
    } else {
        1 + (total - segment).div_ceil(stride)
    }
}

#[allow(clippy::too_many_arguments)]
fn flush_ready_range<F>(
    ola: &OverlapAdd,
    mix: &[Vec<f32>; 2],
    vocals: &mut [Vec<f32>; 2],
    instrumental: &mut [Vec<f32>; 2],
    emitted: &mut usize,
    ready_end: usize,
    scale: f32,
    on_chunk: &mut F,
) where
    F: FnMut(usize, [&[f32]; 2], [&[f32]; 2]),
{
    let start = *emitted;
    if ready_end <= start {
        return;
    }
    for c in 0..2 {
        ola.finalize_range(c, start, ready_end, scale, &mut vocals[c][start..ready_end]);
        for i in start..ready_end {
            instrumental[c][i] = mix[c][i] - vocals[c][i];
        }
    }
    on_chunk(
        start,
        [&vocals[0][start..ready_end], &vocals[1][start..ready_end]],
        [
            &instrumental[0][start..ready_end],
            &instrumental[1][start..ready_end],
        ],
    );
    *emitted = ready_end;
}

/// Runs musetric's host-STFT Mel-Band RoFormer core (`roformer-core`, Duality and Duality
/// Karaoke).
///
/// The window length (`du_frames`, typically 1100 frames ≈ 11 s) is read from the ONNX graph's
/// input shape `[1, 2050, du_frames, 2]`. When the graph outputs two masks (Duality Karaoke),
/// the second mask separates backing vocals from the vocals, so `vocals` is the lead vocal
/// (`vocals_all - backing`) and `instrumental = mix - vocals` preserves backing singers.
fn separate_roformer_core<F>(
    sess: &mut Session,
    mix: &[Vec<f32>; 2],
    duty_cycle: Option<f32>,
    cancel: &AtomicBool,
    mut on_chunk: F,
) -> Result<Separation>
where
    F: FnMut(usize, [&[f32]; 2], [&[f32]; 2]),
{
    let du_frames = match sess.inputs()[0].dtype() {
        ort::value::ValueType::Tensor { shape, .. } => shape[2] as usize,
        other => {
            return Err(Error::Onnx(format!(
                "unexpected roformer-core input type: {other:?}"
            )))
        }
    };
    let du_seg = ROFORMER_HOP * (du_frames - 1);
    let stride = du_seg * 3 / 4;
    let n = mix[0].len();
    let chunks = chunk_count(n, du_seg, stride);

    let stft = CenterStft::new(ROFORMER_NFFT, ROFORMER_HOP);
    let frames = stft.frames(du_seg);
    debug_assert_eq!(frames, du_frames);
    let bins = ROFORMER_NFFT / 2 + 1;
    let weights = triangular(du_seg);

    let input_name = sess.inputs()[0].name().to_string();
    let output_name = sess.outputs()[0].name().to_string();

    let mut ola = OverlapAdd::new(2, n);
    let mut vocals = [vec![0f32; n], vec![0f32; n]];
    let mut instrumental = [vec![0f32; n], vec![0f32; n]];
    let mut emitted = 0usize;

    for k in 0..chunks {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let offset = k * stride;
        let count = (n - offset).min(du_seg);
        let mut specs = Vec::with_capacity(2);
        let mut tensor = vec![0f32; 2 * bins * frames * 2];

        for (c, mix_ch) in mix.iter().enumerate() {
            let mut x = vec![0f32; du_seg];
            x[..count].copy_from_slice(&mix_ch[offset..offset + count]);
            let (re, im) = stft.forward(&x);
            for f in 0..bins {
                let row = f * 2 + c;
                for t in 0..frames {
                    let i = (row * frames + t) * 2;
                    tensor[i] = re[f * frames + t];
                    tensor[i + 1] = im[f * frames + t];
                }
            }
            specs.push((re, im));
        }

        let input_tensor = ort_err(Tensor::from_array((
            [1i64, (2 * bins) as i64, frames as i64, 2],
            tensor,
        )))?;
        let run_t0 = Instant::now();
        let outputs = ort_err(sess.run(ort::inputs![input_name.as_str() => input_tensor]))?;
        let run_elapsed = run_t0.elapsed();
        let (shape, masks) = ort_err(outputs[output_name.as_str()].try_extract_tensor::<f32>())?;
        let has_backing = shape[0] as usize > 1;
        let mask_len = 2 * bins * frames * 2;

        let mut block = vec![0f32; 2 * du_seg];
        for c in 0..2 {
            let (re, im) = &specs[c];
            let mut out_re = vec![0f32; bins * frames];
            let mut out_im = vec![0f32; bins * frames];
            for f in 0..bins {
                let row = f * 2 + c;
                for t in 0..frames {
                    let j = f * frames + t;
                    let m = (row * frames + t) * 2;
                    let (a, b) = (re[j], im[j]);
                    let (mr, mi) = (masks[m], masks[m + 1]);
                    let vr = a * mr - b * mi;
                    let vi = a * mi + b * mr;
                    if has_backing {
                        // Second mask predicts backing vocals within vocals; lead = vocals - backing.
                        let (kr, ki) = (masks[mask_len + m], masks[mask_len + m + 1]);
                        let br = vr * kr - vi * ki;
                        let bi = vr * ki + vi * kr;
                        out_re[j] = vr - br;
                        out_im[j] = vi - bi;
                    } else {
                        out_re[j] = vr;
                        out_im[j] = vi;
                    }
                }
            }
            let time = stft.inverse(&out_re, &out_im, frames, du_seg);
            block[c * du_seg..(c + 1) * du_seg].copy_from_slice(&time);
        }

        ola.add(offset, &block, du_seg, 0, count, &weights);
        let ready_end = if k + 1 < chunks {
            ((k + 1) * stride).min(n)
        } else {
            n
        };
        flush_ready_range(
            &ola,
            mix,
            &mut vocals,
            &mut instrumental,
            &mut emitted,
            ready_end,
            1.0,
            &mut on_chunk,
        );
        if k + 1 < chunks {
            providers::pace_chunk(run_elapsed, duty_cycle, cancel)?;
        }
    }

    Ok(Separation {
        sample_rate: SAMPLE_RATE,
        vocals,
        instrumental,
    })
}

/// Runs SCNet (`scnet`): 11 s chunks stepped by a quarter chunk with a 10% linear fade at each
/// end, rectangular-window STFT (`n_fft = 4096`, `hop = 1024`), whole-track mean/std
/// normalization. Extracts source 3 (vocals) and derives `instrumental = mix - vocals`.
fn separate_scnet<F>(
    sess: &mut Session,
    mix: &[Vec<f32>; 2],
    duty_cycle: Option<f32>,
    cancel: &AtomicBool,
    mut on_chunk: F,
) -> Result<Separation>
where
    F: FnMut(usize, [&[f32]; 2], [&[f32]; 2]),
{
    let n = mix[0].len();
    if n == 0 {
        return Ok(Separation {
            sample_rate: SAMPLE_RATE,
            vocals: [Vec::new(), Vec::new()],
            instrumental: [Vec::new(), Vec::new()],
        });
    }

    let total: f64 = mix.iter().flat_map(|c| c.iter()).map(|v| *v as f64).sum();
    let count_all = (2 * n) as f64;
    let mean_f64 = total / count_all;
    let mean = mean_f64 as f32;
    let var = mix
        .iter()
        .flat_map(|c| c.iter())
        .map(|v| ((*v as f64) - mean_f64).powi(2))
        .sum::<f64>()
        / count_all;
    let std = var.sqrt() as f32 + 1e-8;

    let chunks = chunk_count(n, SCNET_SEG, SCNET_STRIDE);
    let weights = trapezoidal(SCNET_SEG, SCNET_FADE);
    let stft = CenterStft::new_rect(SCNET_NFFT, SCNET_HOP);
    let t_frames = stft.frames(SCNET_SEG); // 474, zero-padded to 476
    let scale = 1.0 / (SCNET_NFFT as f32).sqrt();

    let input_name = sess.inputs()[0].name().to_string();
    let output_name = sess.outputs()[0].name().to_string();

    let mut ola = OverlapAdd::new(2, n);
    let mut vocals = [vec![0f32; n], vec![0f32; n]];
    let mut instrumental = [vec![0f32; n], vec![0f32; n]];
    let mut emitted = 0usize;

    for k in 0..chunks {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let offset = k * SCNET_STRIDE;
        let count_here = (n - offset).min(SCNET_SEG);
        let mut tensor = vec![0f32; 4 * SCNET_BINS * SCNET_FRAMES];

        for (c, mix_ch) in mix.iter().enumerate() {
            let mut x = vec![0f32; SCNET_SEG];
            for j in 0..count_here {
                x[j] = (mix_ch[offset + j] - mean) / std;
            }
            let (re, im) = stft.forward(&x);
            for (plane, src) in [(2 * c, &re), (2 * c + 1, &im)] {
                for f in 0..SCNET_BINS {
                    for fr in 0..t_frames {
                        tensor[plane * SCNET_BINS * SCNET_FRAMES + f * SCNET_FRAMES + fr] =
                            src[f * t_frames + fr] * scale;
                    }
                }
            }
        }

        let input_tensor = ort_err(Tensor::from_array((
            [1i64, 4, SCNET_BINS as i64, SCNET_FRAMES as i64],
            tensor,
        )))?;
        let run_t0 = Instant::now();
        let outputs = ort_err(sess.run(ort::inputs![input_name.as_str() => input_tensor]))?;
        let run_elapsed = run_t0.elapsed();
        let (_, out) = ort_err(outputs[output_name.as_str()].try_extract_tensor::<f32>())?;

        // Source order: 0 = drums, 1 = bass, 2 = other, 3 = vocals.
        let plane_len = SCNET_BINS * SCNET_FRAMES;
        let vocals_source = 3usize;
        let mut block = vec![0f32; 2 * SCNET_SEG];

        for c in 0..2 {
            let re_idx = vocals_source * 4 + c * 2;
            let re = &out[re_idx * plane_len..(re_idx + 1) * plane_len];
            let im = &out[(re_idx + 1) * plane_len..(re_idx + 2) * plane_len];
            let mut rr = vec![0f32; SCNET_BINS * t_frames];
            let mut ii = vec![0f32; SCNET_BINS * t_frames];
            for f in 0..SCNET_BINS {
                for fr in 0..t_frames {
                    rr[f * t_frames + fr] = re[f * SCNET_FRAMES + fr] / scale;
                    ii[f * t_frames + fr] = im[f * SCNET_FRAMES + fr] / scale;
                }
            }
            let y = stft.inverse(&rr, &ii, t_frames, SCNET_SEG);
            block[c * SCNET_SEG..(c + 1) * SCNET_SEG].copy_from_slice(&y);
        }

        ola.add(offset, &block, SCNET_SEG, 0, count_here, &weights);
        let ready_end = if k + 1 < chunks {
            ((k + 1) * SCNET_STRIDE).min(n)
        } else {
            n
        };
        flush_ready_range(
            &ola,
            mix,
            &mut vocals,
            &mut instrumental,
            &mut emitted,
            ready_end,
            std,
            &mut on_chunk,
        );
        if k + 1 < chunks {
            providers::pace_chunk(run_elapsed, duty_cycle, cancel)?;
        }
    }

    Ok(Separation {
        sample_rate: SAMPLE_RATE,
        vocals,
        instrumental,
    })
}

/// Test-only fake separation family: vocals = mix at half level (`0.5 * mix`), instrumental =
/// `mix - vocals`, run through the same chunked overlap-add and streaming `on_chunk` path with
/// no ONNX Runtime.
#[cfg(feature = "fake-model")]
fn separate_fake<F>(mix: &[Vec<f32>; 2], cancel: &AtomicBool, mut on_chunk: F) -> Result<Separation>
where
    F: FnMut(usize, [&[f32]; 2], [&[f32]; 2]),
{
    tracing::debug!(
        marker = std::str::from_utf8(&FAKE_MODEL_MARKER).unwrap_or(""),
        frames = mix[0].len(),
        "running fake stem separation"
    );

    let n = mix[0].len();
    let chunks = chunk_count(n, FAKE_SEG, FAKE_STRIDE);
    let weights = triangular(FAKE_SEG);
    let mut ola = OverlapAdd::new(2, n);
    let mut vocals = [vec![0f32; n], vec![0f32; n]];
    let mut instrumental = [vec![0f32; n], vec![0f32; n]];
    let mut emitted = 0usize;

    for k in 0..chunks {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let offset = k * FAKE_STRIDE;
        let count = (n - offset).min(FAKE_SEG);
        let mut block = vec![0f32; 2 * FAKE_SEG];
        for c in 0..2 {
            for j in 0..count {
                block[c * FAKE_SEG + j] = mix[c][offset + j] * 0.5;
            }
        }
        ola.add(offset, &block, FAKE_SEG, 0, count, &weights);
        let ready_end = if k + 1 < chunks {
            ((k + 1) * FAKE_STRIDE).min(n)
        } else {
            n
        };
        flush_ready_range(
            &ola,
            mix,
            &mut vocals,
            &mut instrumental,
            &mut emitted,
            ready_end,
            1.0,
            &mut on_chunk,
        );
    }

    Ok(Separation {
        sample_rate: SAMPLE_RATE,
        vocals,
        instrumental,
    })
}

/// Identity chunking self-test: slices `mix` with `(segment, stride)` and cross-fades it back
/// through [`OverlapAdd`] with `weights`, returning the worst-channel null residual in dB.
pub fn chunk_identity_db(
    mix: &[Vec<f32>; 2],
    segment: usize,
    stride: usize,
    weights: &[f32],
) -> f64 {
    let n = mix[0].len();
    let chunks = chunk_count(n, segment, stride);
    let mut worst = f64::MIN;
    for channel in mix {
        let mut ola = OverlapAdd::new(1, n);
        for k in 0..chunks {
            let offset = k * stride;
            let count = (n - offset).min(segment);
            let mut block = vec![0f32; segment];
            block[..count].copy_from_slice(&channel[offset..offset + count]);
            ola.add(offset, &block, segment, 0, count, weights);
        }
        let out = ola.finish();
        worst = worst.max(null_db(channel, &out[0]));
    }
    worst
}
