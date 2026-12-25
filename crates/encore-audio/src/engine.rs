pub use crate::dsp::{hermite_interpolate, resample_hermite, Limiter};
use crate::input::AudioDeviceInfo;
use crate::playback::{
    decode_all_interleaved, open_preview_stream, AudioClock, CoverageMap, LiveStems, PlaybackState,
    StreamingAudio, PLAYHEAD_NOT_PLAYING,
};
use crate::voice::bus::VoiceBus;
use crate::voice::VoiceRing;
use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::StreamConfig;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

const NAVIGATE_WAV: &[u8] = include_bytes!("../assets/ui-sounds/navigate.wav");
const CONFIRM_WAV: &[u8] = include_bytes!("../assets/ui-sounds/confirm.wav");
const CANCEL_WAV: &[u8] = include_bytes!("../assets/ui-sounds/cancel.wav");
const TAB_WAV: &[u8] = include_bytes!("../assets/ui-sounds/tab.wav");
const TOGGLE_WAV: &[u8] = include_bytes!("../assets/ui-sounds/toggle.wav");
const START_WAV: &[u8] = include_bytes!("../assets/ui-sounds/start.wav");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioOutputStatus {
    Lost,
    Restored,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioOutputStateEvent {
    pub state: AudioOutputStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiSoundKind {
    Navigate,
    Confirm,
    Cancel,
    Tab,
    Toggle,
    Start,
}

impl std::str::FromStr for UiSoundKind {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "navigate" => Ok(Self::Navigate),
            "confirm" => Ok(Self::Confirm),
            "cancel" => Ok(Self::Cancel),
            "tab" => Ok(Self::Tab),
            "toggle" => Ok(Self::Toggle),
            "start" => Ok(Self::Start),
            _ => Err(anyhow::anyhow!("Unknown UI sound kind: {}", s)),
        }
    }
}

/// Linear interpolation audio resampling helper for stereo f32 interleaved PCM buffers.
pub fn resample_linear(input: &[f32], in_rate: u32, out_rate: u32) -> Vec<f32> {
    if in_rate == out_rate || input.is_empty() {
        return input.to_vec();
    }
    let in_frames = input.len() / 2;
    let ratio = in_rate as f64 / out_rate as f64;
    let out_frames = ((in_frames as f64) / ratio).round() as usize;
    let mut out = Vec::with_capacity(out_frames * 2);

    for f in 0..out_frames {
        let in_pos = f as f64 * ratio;
        let idx0 = in_pos.floor() as usize;
        let frac = (in_pos - idx0 as f64) as f32;
        let idx1 = (idx0 + 1).min(in_frames.saturating_sub(1));

        let l0 = input.get(idx0 * 2).copied().unwrap_or(0.0);
        let r0 = input.get(idx0 * 2 + 1).copied().unwrap_or(l0);
        let l1 = input.get(idx1 * 2).copied().unwrap_or(l0);
        let r1 = input.get(idx1 * 2 + 1).copied().unwrap_or(r0);

        out.push(l0 * (1.0 - frac) + l1 * frac);
        out.push(r0 * (1.0 - frac) + r1 * frac);
    }

    out
}

fn apply_ui_sound_fade(samples: &mut [f32], sample_rate: u32) {
    let total_frames = samples.len() / 2;
    if total_frames == 0 {
        return;
    }
    if total_frames == 1 {
        samples[0] = 0.0;
        samples[1] = 0.0;
        return;
    }

    // 2 ms fade-in and fade-out (raised cosine)
    let n_fade = ((0.002 * sample_rate as f64).round() as usize)
        .max(1)
        .min(total_frames / 2);

    // Fade-in: frames 0 to n_fade - 1
    for i in 0..n_fade {
        let w = 0.5 * (1.0 - (std::f32::consts::PI * i as f32 / n_fade as f32).cos());
        samples[i * 2] *= w;
        samples[i * 2 + 1] *= w;
    }
    samples[0] = 0.0;
    samples[1] = 0.0;

    // Fade-out: last n_fade frames (frame total_frames - 1 - k, k from 0 to n_fade - 1)
    for k in 0..n_fade {
        let frame_idx = total_frames - 1 - k;
        let w = 0.5 * (1.0 - (std::f32::consts::PI * k as f32 / n_fade as f32).cos());
        samples[frame_idx * 2] *= w;
        samples[frame_idx * 2 + 1] *= w;
    }
    let last = total_frames - 1;
    samples[last * 2] = 0.0;
    samples[last * 2 + 1] = 0.0;
}

pub struct UiSoundBuffers {
    sample_rate: u32,
    sounds: HashMap<UiSoundKind, Arc<Vec<f32>>>,
}

impl UiSoundBuffers {
    pub fn load(out_sample_rate: u32, app_data_dir: Option<&Path>) -> Self {
        let mut sounds = HashMap::new();
        for kind in [
            UiSoundKind::Navigate,
            UiSoundKind::Confirm,
            UiSoundKind::Cancel,
            UiSoundKind::Tab,
            UiSoundKind::Toggle,
            UiSoundKind::Start,
        ] {
            let buf = Self::load_kind(kind, out_sample_rate, app_data_dir);
            sounds.insert(kind, Arc::new(buf));
        }
        Self {
            sample_rate: out_sample_rate,
            sounds,
        }
    }

    fn load_kind(kind: UiSoundKind, out_sample_rate: u32, app_data_dir: Option<&Path>) -> Vec<f32> {
        let stem = match kind {
            UiSoundKind::Navigate => "navigate",
            UiSoundKind::Confirm => "confirm",
            UiSoundKind::Cancel => "cancel",
            UiSoundKind::Tab => "tab",
            UiSoundKind::Toggle => "toggle",
            UiSoundKind::Start => "start",
        };

        let mut loaded = None;

        // 1. Check for custom override in <app_data_dir>/ui-sounds/<kind>.<ext>
        if let Some(data_dir) = app_data_dir {
            let sounds_dir = data_dir.join("ui-sounds");
            if sounds_dir.is_dir() {
                for ext in ["wav", "flac", "ogg"] {
                    let candidate = sounds_dir.join(format!("{}.{}", stem, ext));
                    if candidate.is_file() {
                        match decode_all_interleaved(&candidate) {
                            Ok((src_rate, samples)) => {
                                tracing::info!(
                                    "Loaded custom UI sound override for '{}' from {:?}",
                                    stem,
                                    candidate
                                );
                                loaded =
                                    Some(resample_hermite(&samples, src_rate, out_sample_rate));
                                break;
                            }
                            Err(e) => {
                                tracing::warn!(
                                    "Failed to load UI sound override for '{}' at {:?}: {:#}, falling back to default",
                                    stem,
                                    candidate,
                                    e
                                );
                            }
                        }
                    }
                }
            }
        }

        let mut out = loaded.unwrap_or_else(|| {
            // 2. Default embedded sound
            let embedded = match kind {
                UiSoundKind::Navigate => NAVIGATE_WAV,
                UiSoundKind::Confirm => CONFIRM_WAV,
                UiSoundKind::Cancel => CANCEL_WAV,
                UiSoundKind::Tab => TAB_WAV,
                UiSoundKind::Toggle => TOGGLE_WAV,
                UiSoundKind::Start => START_WAV,
            };

            if let Some((src_rate, samples)) = crate::playback::try_decode_wav(embedded) {
                resample_hermite(&samples, src_rate, out_sample_rate)
            } else {
                Vec::new()
            }
        });

        apply_ui_sound_fade(&mut out, out_sample_rate);
        out
    }

    pub fn get(&self, kind: UiSoundKind) -> Option<Arc<Vec<f32>>> {
        self.sounds.get(&kind).cloned()
    }
}

pub struct SfxVoice {
    pub buffer: Arc<Vec<f32>>,
    pub current_frame: usize,
    pub fade_out_remaining: Option<usize>,
    pub fade_out_total: usize,
}

impl SfxVoice {
    pub fn is_sounding(&self) -> bool {
        self.fade_out_remaining.is_none()
    }

    pub fn is_fading(&self) -> bool {
        self.fade_out_remaining.is_some()
    }
}

pub struct SfxState {
    pub voices: Vec<SfxVoice>,
    pub sample_rate: u32,
}

impl SfxState {
    pub fn new() -> Self {
        Self::new_with_rate(48_000)
    }

    pub fn new_with_rate(sample_rate: u32) -> Self {
        Self {
            voices: Vec::with_capacity(8),
            sample_rate,
        }
    }

    pub fn sounding_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.is_sounding()).count()
    }

    pub fn play(&mut self, buffer: Arc<Vec<f32>>) {
        let fade_frames = (0.005 * self.sample_rate as f64).round() as usize;
        let fade_frames = fade_frames.max(1);

        // At 4 sounding voices, give the oldest sounding one a 5 ms fade-out instead of remove(0).
        if self.sounding_voices() >= 4 {
            if let Some(oldest_sounding) = self.voices.iter_mut().find(|v| v.is_sounding()) {
                oldest_sounding.fade_out_remaining = Some(fade_frames);
                oldest_sounding.fade_out_total = fade_frames;
            }
        }

        // Keep at most 8 voices in all; past that, drop the fading voice with the least left.
        while self.voices.len() >= 8 {
            let min_fading_idx = self
                .voices
                .iter()
                .enumerate()
                .filter(|(_, v)| v.is_fading())
                .min_by_key(|(_, v)| {
                    let buf_rem = (v.buffer.len() / 2).saturating_sub(v.current_frame);
                    let fade_rem = v.fade_out_remaining.unwrap_or(usize::MAX);
                    buf_rem.min(fade_rem)
                })
                .map(|(idx, _)| idx);

            if let Some(idx) = min_fading_idx {
                self.voices.remove(idx);
            } else {
                self.voices.remove(0);
            }
        }

        self.voices.push(SfxVoice {
            buffer,
            current_frame: 0,
            fade_out_remaining: None,
            fade_out_total: 0,
        });
    }

    pub fn render_frame(&mut self) -> (f32, f32) {
        let mut l = 0.0f32;
        let mut r = 0.0f32;

        self.voices.retain_mut(|v| {
            let total_frames = v.buffer.len() / 2;
            if v.current_frame < total_frames {
                let mut gain = 1.0f32;
                let mut finished = false;
                if let Some(ref mut rem) = v.fade_out_remaining {
                    if v.fade_out_total > 0 {
                        gain = *rem as f32 / v.fade_out_total as f32;
                    } else {
                        gain = 0.0;
                    }
                    if *rem > 0 {
                        *rem -= 1;
                    } else {
                        finished = true;
                    }
                }
                let sample_l = v.buffer[v.current_frame * 2];
                let sample_r = v.buffer[v.current_frame * 2 + 1];

                l += sample_l * gain;
                r += sample_r * gain;
                v.current_frame += 1;

                v.current_frame < total_frames && !finished
            } else {
                false
            }
        });

        (l, r)
    }
}

impl Default for SfxState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn generate_calibration_click(sample_rate: u32, volume: f32) -> Vec<f32> {
    let num_frames = (sample_rate as f32 * 0.020).round() as usize; // 20 ms
    let attack_frames = (sample_rate as f32 * 0.001).max(1.0) as usize; // 1 ms attack
    let mut buf = Vec::with_capacity(num_frames * 2);
    for i in 0..num_frames {
        let t = i as f32 / sample_rate as f32;
        let attack = if i < attack_frames {
            i as f32 / attack_frames as f32
        } else {
            1.0
        };
        let decay = (-t / 0.005).exp();
        let sample = (2.0 * std::f32::consts::PI * 2000.0 * t).sin() * attack * decay * volume;
        buf.push(sample);
        buf.push(sample);
    }
    buf
}

pub struct CalibrationClickRequest {
    pub click_index: usize,
    pub volume: f32,
    pub timestamp_sender: crossbeam_channel::Sender<std::time::Instant>,
}

pub struct CalibrationClickVoice {
    pub click_index: usize,
    pub buffer: Vec<f32>,
    pub current_frame: usize,
    pub timestamp_sender: Option<crossbeam_channel::Sender<std::time::Instant>>,
}

pub struct CalibrationClickState {
    pub active_voice: Option<CalibrationClickVoice>,
    pub pending_requests: Vec<CalibrationClickRequest>,
}

impl CalibrationClickState {
    pub fn new() -> Self {
        Self {
            active_voice: None,
            pending_requests: Vec::new(),
        }
    }

    pub fn cancel(&mut self) {
        self.active_voice = None;
        self.pending_requests.clear();
    }
}

impl Default for CalibrationClickState {
    fn default() -> Self {
        Self::new()
    }
}

pub struct DecodedPreviewTrack {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}

pub struct DecodedPreviewSource {
    pub audio_path: String,
    pub vocals_path: Option<String>,
    pub backing: Arc<DecodedPreviewTrack>,
    pub vocals: Option<Arc<DecodedPreviewTrack>>,
}

impl DecodedPreviewSource {
    pub fn new_raw(
        audio_path: String,
        vocals_path: Option<String>,
        backing_samples: Vec<f32>,
        sample_rate: u32,
        vocals_samples: Option<Vec<f32>>,
    ) -> Self {
        Self {
            audio_path,
            vocals_path,
            backing: Arc::new(DecodedPreviewTrack {
                sample_rate,
                samples: backing_samples,
            }),
            vocals: vocals_samples.map(|samples| {
                Arc::new(DecodedPreviewTrack {
                    sample_rate,
                    samples,
                })
            }),
        }
    }
}

/// Short, because the fade-in is part of how long a song takes to be heard after focus lands on it.
const PREVIEW_FADE_IN_MS: f64 = 120.0;
const PREVIEW_FADE_OUT_MS: f64 = 300.0;

fn decode_preview_source(
    audio_path: String,
    vocals_path: Option<String>,
) -> Result<DecodedPreviewSource> {
    let (sample_rate_b, raw_b) = decode_all_interleaved(&audio_path)
        .with_context(|| format!("Failed to decode preview audio: {}", audio_path))?;

    let vocals_track = vocals_path.as_ref().and_then(|vp| {
        decode_all_interleaved(vp).ok().map(|(sr_v, raw_v)| {
            let aligned_samples = if sr_v != sample_rate_b {
                resample_hermite(&raw_v, sr_v, sample_rate_b)
            } else {
                raw_v
            };
            Arc::new(DecodedPreviewTrack {
                sample_rate: sample_rate_b,
                samples: aligned_samples,
            })
        })
    });

    Ok(DecodedPreviewSource {
        audio_path,
        vocals_path,
        backing: Arc::new(DecodedPreviewTrack {
            sample_rate: sample_rate_b,
            samples: raw_b,
        }),
        vocals: vocals_track,
    })
}

pub struct PreviewSlot {
    pub backing: StreamingAudio,
    pub vocals: Option<StreamingAudio>,
    pub vocal_gain: Arc<AtomicU32>,
    pub vocal_ramp: Option<crate::dsp::Ramp>,
    pub read_pos: f64,
    pub sample_rate: u32,
    pub source_start_frame: usize,
    pub key_shift: i32,
    pub fade_in_remaining: usize,
    pub fade_in_total: usize,
    pub fade_out_remaining: Option<usize>,
    pub fade_out_total: usize,
    pub cancel_worker: Arc<AtomicBool>,
    /// The song's loudness gain (see [`crate::loudness`]), so previews play at the level of the
    /// songs. 1.0 as built; the engine sets it for every preview it plays.
    pub gain: f32,
}

impl Drop for PreviewSlot {
    fn drop(&mut self) {
        self.cancel_worker.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
type PreviewSlotBuildHook = Box<dyn Fn() + Send + Sync + 'static>;
#[cfg(test)]
static PREVIEW_SLOT_BUILD_HOOK: parking_lot::Mutex<Option<PreviewSlotBuildHook>> =
    parking_lot::Mutex::new(None);

#[cfg(test)]
pub fn set_preview_slot_build_hook<F: Fn() + Send + Sync + 'static>(hook: F) {
    *PREVIEW_SLOT_BUILD_HOOK.lock() = Some(Box::new(hook));
}

#[cfg(test)]
pub fn clear_preview_slot_build_hook() {
    *PREVIEW_SLOT_BUILD_HOOK.lock() = None;
}

impl PreviewSlot {
    /// A preview of audio that is still being decoded, stopped through `cancel_worker`.
    fn streaming(
        backing: StreamingAudio,
        vocals: Option<StreamingAudio>,
        source_start_frame: usize,
        cancel_worker: Arc<AtomicBool>,
        out_sample_rate: u32,
        vocal_gain: Arc<AtomicU32>,
    ) -> Self {
        let fade_in_total = (PREVIEW_FADE_IN_MS / 1000.0 * out_sample_rate as f64).round() as usize;
        let fade_out_total =
            (PREVIEW_FADE_OUT_MS / 1000.0 * out_sample_rate as f64).round() as usize;
        Self {
            sample_rate: backing.sample_rate,
            backing,
            vocals,
            vocal_gain,
            vocal_ramp: None,
            read_pos: 0.0,
            source_start_frame,
            key_shift: 0,
            fade_in_remaining: fade_in_total,
            fade_in_total,
            fade_out_remaining: None,
            fade_out_total,
            cancel_worker,
            gain: 1.0,
        }
    }

    pub fn new(
        source: &DecodedPreviewSource,
        source_start_frame: usize,
        key_shift: i32,
        fade_in_ms: f64,
        fade_out_ms: f64,
        out_sample_rate: u32,
        vocal_gain: Arc<AtomicU32>,
    ) -> Self {
        #[cfg(test)]
        if let Some(ref hook) = *PREVIEW_SLOT_BUILD_HOOK.lock() {
            hook();
        }

        let sample_rate = source.backing.sample_rate;
        let total_frames = source.backing.samples.len() / 2;
        let start_frame = source_start_frame.min(total_frames);
        let b_raw = &source.backing.samples[start_frame * 2..];
        let v_raw = source.vocals.as_ref().map(|v| {
            let v_start = (start_frame * 2).min(v.samples.len());
            &v.samples[v_start..]
        });
        let rem_b_frames = b_raw.len() / 2;

        let fade_in_total =
            (fade_in_ms.max(0.0) / 1000.0 * out_sample_rate as f64).round() as usize;
        let fade_out_total =
            (fade_out_ms.max(0.0) / 1000.0 * out_sample_rate as f64).round() as usize;
        let cancel_worker = Arc::new(AtomicBool::new(false));

        if b_raw.is_empty() {
            let backing = StreamingAudio {
                sample_rate,
                samples: Arc::new(parking_lot::RwLock::new(Vec::new())),
                decoded_frames: Arc::new(AtomicUsize::new(0)),
                is_finished: Arc::new(AtomicBool::new(true)),
                total_frames: Arc::new(AtomicUsize::new(0)),
            };
            return Self {
                backing,
                vocals: None,
                vocal_gain,
                vocal_ramp: None,
                read_pos: 0.0,
                sample_rate,
                source_start_frame: start_frame,
                key_shift,
                fade_in_remaining: 0,
                fade_in_total,
                fade_out_remaining: None,
                fade_out_total,
                cancel_worker,
                gain: 1.0,
            };
        }

        // Key shift 0: 100% bypass of pitch shifter, bit-identical to source audio
        if key_shift == 0 {
            let backing = StreamingAudio {
                sample_rate,
                samples: Arc::new(parking_lot::RwLock::new(b_raw.to_vec())),
                decoded_frames: Arc::new(AtomicUsize::new(rem_b_frames)),
                is_finished: Arc::new(AtomicBool::new(true)),
                total_frames: Arc::new(AtomicUsize::new(rem_b_frames)),
            };

            let vocals = v_raw.map(|vs| {
                let v_frames = vs.len() / 2;
                StreamingAudio {
                    sample_rate,
                    samples: Arc::new(parking_lot::RwLock::new(vs.to_vec())),
                    decoded_frames: Arc::new(AtomicUsize::new(v_frames)),
                    is_finished: Arc::new(AtomicBool::new(true)),
                    total_frames: Arc::new(AtomicUsize::new(v_frames)),
                }
            });

            return Self {
                backing,
                vocals,
                vocal_gain,
                vocal_ramp: None,
                read_pos: 0.0,
                sample_rate,
                source_start_frame: start_frame,
                key_shift: 0,
                fade_in_remaining: fade_in_total,
                fade_in_total,
                fade_out_remaining: None,
                fade_out_total,
                cancel_worker,
                gain: 1.0,
            };
        }

        // Pitch-shifted path: prime the initial ~1.0s synchronously, background thread streams remainder
        let clamped_st = key_shift.clamp(-6, 6);
        let prime_samples = ((sample_rate as usize) * 2).min(b_raw.len());
        let init_b_slice = &b_raw[..prime_samples];
        let rem_b = b_raw[prime_samples..].to_vec();

        let cancel_clone = Arc::clone(&cancel_worker);

        if let Some(v_slice) = v_raw {
            let prime_v = if v_slice.len() >= prime_samples {
                &v_slice[..prime_samples]
            } else {
                v_slice
            };
            let rem_v = if v_slice.len() > prime_samples {
                v_slice[prime_samples..].to_vec()
            } else {
                Vec::new()
            };

            let mut sync_shifter =
                crate::pitch_shift::Synchronized4ChPitchShifter::new(sample_rate, clamped_st);
            let mut init_b_shifted = Vec::with_capacity(rem_b_frames * 2);
            let mut init_v_shifted = Some(Vec::with_capacity(v_slice.len()));

            sync_shifter.process_interleaved_4ch(
                init_b_slice,
                Some(prime_v),
                &mut init_b_shifted,
                &mut init_v_shifted,
            );

            let init_v_vec = init_v_shifted.unwrap();
            let init_frames_b = init_b_shifted.len() / 2;
            let init_frames_v = init_v_vec.len() / 2;

            let backing_samples = Arc::new(parking_lot::RwLock::new(init_b_shifted));
            let backing_decoded = Arc::new(AtomicUsize::new(init_frames_b));
            let backing_finished = Arc::new(AtomicBool::new(false));
            let backing_total = Arc::new(AtomicUsize::new(rem_b_frames));

            let vocals_samples = Arc::new(parking_lot::RwLock::new(init_v_vec));
            let vocals_decoded = Arc::new(AtomicUsize::new(init_frames_v));
            let vocals_finished = Arc::new(AtomicBool::new(false));
            let vocals_total = Arc::new(AtomicUsize::new(v_slice.len() / 2));

            let b_samples_bg = Arc::clone(&backing_samples);
            let b_decoded_bg = Arc::clone(&backing_decoded);
            let b_finished_bg = Arc::clone(&backing_finished);
            let b_total_bg = Arc::clone(&backing_total);

            let v_samples_bg = Arc::clone(&vocals_samples);
            let v_decoded_bg = Arc::clone(&vocals_decoded);
            let v_finished_bg = Arc::clone(&vocals_finished);
            let v_total_bg = Arc::clone(&vocals_total);

            std::thread::Builder::new()
                .name("preview-pitch-worker-4ch".to_string())
                .spawn(move || {
                    let chunk_size = 16 * 1024;
                    let mut b_out = Vec::with_capacity(chunk_size);
                    let mut v_out;
                    let mut b_cursor = 0;
                    let mut v_cursor = 0;

                    while b_cursor < rem_b.len() || v_cursor < rem_v.len() {
                        if cancel_clone.load(Ordering::Relaxed) {
                            return;
                        }
                        let b_end = (b_cursor + chunk_size).min(rem_b.len());
                        let b_slice = if b_cursor < rem_b.len() {
                            &rem_b[b_cursor..b_end]
                        } else {
                            &[]
                        };
                        let v_end = (v_cursor + chunk_size).min(rem_v.len());
                        let v_slice = if v_cursor < rem_v.len() {
                            &rem_v[v_cursor..v_end]
                        } else {
                            &[]
                        };

                        b_out.clear();
                        v_out = Some(Vec::with_capacity(chunk_size));
                        sync_shifter.process_interleaved_4ch(
                            b_slice,
                            Some(v_slice),
                            &mut b_out,
                            &mut v_out,
                        );

                        if !b_out.is_empty() {
                            let new_b = crate::playback::append_samples(&b_samples_bg, &b_out);
                            b_decoded_bg.store(new_b, Ordering::Release);
                        }
                        if let Some(ref vo) = v_out {
                            if !vo.is_empty() {
                                let new_v = crate::playback::append_samples(&v_samples_bg, vo);
                                v_decoded_bg.store(new_v, Ordering::Release);
                            }
                        }

                        b_cursor = b_end;
                        v_cursor = v_end;
                    }

                    if cancel_clone.load(Ordering::Relaxed) {
                        return;
                    }

                    b_out.clear();
                    v_out = Some(Vec::with_capacity(chunk_size));
                    sync_shifter.flush_interleaved_4ch(&mut b_out, &mut v_out);

                    if !b_out.is_empty() {
                        let final_b = crate::playback::append_samples(&b_samples_bg, &b_out);
                        b_decoded_bg.store(final_b, Ordering::Release);
                        b_total_bg.store(final_b, Ordering::Release);
                    }
                    if let Some(ref vo) = v_out {
                        if !vo.is_empty() {
                            let final_v = crate::playback::append_samples(&v_samples_bg, vo);
                            v_decoded_bg.store(final_v, Ordering::Release);
                            v_total_bg.store(final_v, Ordering::Release);
                        }
                    }

                    b_finished_bg.store(true, Ordering::SeqCst);
                    v_finished_bg.store(true, Ordering::SeqCst);
                })
                .expect("Failed to spawn preview 4ch pitch worker");

            let backing = StreamingAudio {
                sample_rate,
                samples: backing_samples,
                decoded_frames: backing_decoded,
                is_finished: backing_finished,
                total_frames: backing_total,
            };

            let vocals = Some(StreamingAudio {
                sample_rate,
                samples: vocals_samples,
                decoded_frames: vocals_decoded,
                is_finished: vocals_finished,
                total_frames: vocals_total,
            });

            Self {
                backing,
                vocals,
                vocal_gain: Arc::clone(&vocal_gain),
                vocal_ramp: None,
                read_pos: 0.0,
                sample_rate,
                source_start_frame: start_frame,
                key_shift: clamped_st,
                fade_in_remaining: fade_in_total,
                fade_in_total,
                fade_out_remaining: None,
                fade_out_total,
                cancel_worker,
                gain: 1.0,
            }
        } else {
            // Backing only
            let mut shifter =
                crate::pitch_shift::StreamingPitchShifter::new(sample_rate, clamped_st);
            let mut init_b_shifted = Vec::with_capacity(rem_b_frames * 2);
            shifter.process_interleaved(init_b_slice, &mut init_b_shifted);

            let init_frames_b = init_b_shifted.len() / 2;
            let backing_samples = Arc::new(parking_lot::RwLock::new(init_b_shifted));
            let backing_decoded = Arc::new(AtomicUsize::new(init_frames_b));
            let backing_finished = Arc::new(AtomicBool::new(false));
            let backing_total = Arc::new(AtomicUsize::new(rem_b_frames));

            let b_samples_bg = Arc::clone(&backing_samples);
            let b_decoded_bg = Arc::clone(&backing_decoded);
            let b_finished_bg = Arc::clone(&backing_finished);
            let b_total_bg = Arc::clone(&backing_total);

            std::thread::Builder::new()
                .name("preview-pitch-worker-2ch".to_string())
                .spawn(move || {
                    let chunk_size = 16 * 1024;
                    let mut b_out = Vec::with_capacity(chunk_size);

                    for chunk in rem_b.chunks(chunk_size) {
                        if cancel_clone.load(Ordering::Relaxed) {
                            return;
                        }
                        b_out.clear();
                        shifter.process_interleaved(chunk, &mut b_out);
                        if !b_out.is_empty() {
                            let new_total = crate::playback::append_samples(&b_samples_bg, &b_out);
                            b_decoded_bg.store(new_total, Ordering::Release);
                        }
                    }

                    if cancel_clone.load(Ordering::Relaxed) {
                        return;
                    }

                    b_out.clear();
                    shifter.flush_interleaved(&mut b_out);
                    if !b_out.is_empty() {
                        let final_total = crate::playback::append_samples(&b_samples_bg, &b_out);
                        b_decoded_bg.store(final_total, Ordering::Release);
                        b_total_bg.store(final_total, Ordering::Release);
                    }
                    b_finished_bg.store(true, Ordering::SeqCst);
                })
                .expect("Failed to spawn preview 2ch pitch worker");

            let backing = StreamingAudio {
                sample_rate,
                samples: backing_samples,
                decoded_frames: backing_decoded,
                is_finished: backing_finished,
                total_frames: backing_total,
            };

            Self {
                backing,
                vocals: None,
                vocal_gain,
                vocal_ramp: None,
                read_pos: 0.0,
                sample_rate,
                source_start_frame: start_frame,
                key_shift: clamped_st,
                fade_in_remaining: fade_in_total,
                fade_in_total,
                fade_out_remaining: None,
                fade_out_total,
                cancel_worker,
                gain: 1.0,
            }
        }
    }

    pub fn start_fade_out(&mut self, out_sample_rate: u32) {
        let total = (0.3 * out_sample_rate as f64).round() as usize;
        self.fade_out_total = total;
        self.fade_out_remaining = Some(total);
    }

    pub fn quick_fade_out(&mut self, ms: f64, out_sample_rate: u32) {
        let rem_target = (ms / 1000.0 * out_sample_rate as f64).round() as usize;
        let rem_target = rem_target.max(1);

        let in_ratio = if self.fade_in_remaining > 0 && self.fade_in_total > 0 {
            1.0 - (self.fade_in_remaining as f64 / self.fade_in_total as f64)
        } else {
            1.0
        };
        self.fade_in_remaining = 0;

        let out_ratio = match self.fade_out_remaining {
            Some(rem) if self.fade_out_total > 0 => rem as f64 / self.fade_out_total as f64,
            Some(_) => 0.0,
            None => 1.0,
        };

        let current_ratio = (in_ratio * out_ratio).clamp(0.0, 1.0);
        if current_ratio <= 1e-6 {
            self.fade_out_remaining = Some(0);
            self.fade_out_total = rem_target;
        } else {
            // Scale fade so remaining / total keeps its current value with remaining = 5 ms:
            // current_ratio = rem_target / total_new => total_new = rem_target / current_ratio
            let total_new = (rem_target as f64 / current_ratio).round() as usize;
            self.fade_out_remaining = Some(rem_target);
            self.fade_out_total = total_new.max(rem_target);
        }
    }

    pub fn is_finished(&self) -> bool {
        let idx = self.read_pos.floor() as usize;
        let b_frames = self.backing.decoded_frames.load(Ordering::Relaxed);
        let b_finished = self.backing.is_finished.load(Ordering::Relaxed);
        idx >= b_frames && b_finished
    }

    pub fn render_block(&mut self, out_sample_rate: u32, out: &mut [f32]) {
        let num_frames = out.len() / 2;
        if num_frames == 0 {
            return;
        }

        let step = self.sample_rate as f64 / out_sample_rate as f64;
        let vocal_atomic = f32::from_bits(self.vocal_gain.load(Ordering::Relaxed));
        match self.vocal_ramp {
            None => {
                self.vocal_ramp = Some(crate::dsp::Ramp::new(vocal_atomic));
            }
            Some(ref mut ramp) => {
                if (ramp.target() - vocal_atomic).abs() > 1e-6 {
                    ramp.set_target(vocal_atomic, ms_to_frames(20.0, out_sample_rate));
                }
            }
        }

        let b_lock = self.backing.samples.read();
        let b_frames = self.backing.decoded_frames.load(Ordering::Relaxed);

        let v_guard = self
            .vocals
            .as_ref()
            .map(|v| (v.samples.read(), v.decoded_frames.load(Ordering::Relaxed)));

        for i in 0..num_frames {
            let pos = self.read_pos;
            let idx0 = pos.floor() as usize;
            let frac = (pos - idx0 as f64) as f32;

            let (b_l, b_r) = if idx0 < b_frames {
                let idx_prev = idx0.saturating_sub(1);
                let idx1 = (idx0 + 1).min(b_frames.saturating_sub(1));
                let idx2 = (idx0 + 2).min(b_frames.saturating_sub(1));
                let l_prev = b_lock.get(idx_prev * 2).copied().unwrap_or(0.0);
                let r_prev = b_lock.get(idx_prev * 2 + 1).copied().unwrap_or(l_prev);
                let l0 = b_lock.get(idx0 * 2).copied().unwrap_or(0.0);
                let r0 = b_lock.get(idx0 * 2 + 1).copied().unwrap_or(l0);
                let l1 = b_lock.get(idx1 * 2).copied().unwrap_or(l0);
                let r1 = b_lock.get(idx1 * 2 + 1).copied().unwrap_or(r0);
                let l2 = b_lock.get(idx2 * 2).copied().unwrap_or(l1);
                let r2 = b_lock.get(idx2 * 2 + 1).copied().unwrap_or(r1);
                (
                    hermite_interpolate(l_prev, l0, l1, l2, frac),
                    hermite_interpolate(r_prev, r0, r1, r2, frac),
                )
            } else {
                (0.0, 0.0)
            };

            let (v_l, v_r) = if let Some((ref v_lock, v_frames)) = v_guard {
                if idx0 < v_frames {
                    let idx_prev = idx0.saturating_sub(1);
                    let idx1 = (idx0 + 1).min(v_frames.saturating_sub(1));
                    let idx2 = (idx0 + 2).min(v_frames.saturating_sub(1));
                    let l_prev = v_lock.get(idx_prev * 2).copied().unwrap_or(0.0);
                    let r_prev = v_lock.get(idx_prev * 2 + 1).copied().unwrap_or(l_prev);
                    let l0 = v_lock.get(idx0 * 2).copied().unwrap_or(0.0);
                    let r0 = v_lock.get(idx0 * 2 + 1).copied().unwrap_or(l0);
                    let l1 = v_lock.get(idx1 * 2).copied().unwrap_or(l0);
                    let r1 = v_lock.get(idx1 * 2 + 1).copied().unwrap_or(r0);
                    let l2 = v_lock.get(idx2 * 2).copied().unwrap_or(l1);
                    let r2 = v_lock.get(idx2 * 2 + 1).copied().unwrap_or(r1);
                    (
                        hermite_interpolate(l_prev, l0, l1, l2, frac),
                        hermite_interpolate(r_prev, r0, r1, r2, frac),
                    )
                } else {
                    (0.0, 0.0)
                }
            } else {
                (0.0, 0.0)
            };

            self.read_pos += step;

            let mut mult = self.gain;

            // 1. Fade-in calculation
            if self.fade_in_remaining > 0 && self.fade_in_total > 0 {
                mult *= 1.0 - (self.fade_in_remaining as f32 / self.fade_in_total as f32);
                self.fade_in_remaining = self.fade_in_remaining.saturating_sub(1);
            }

            // 2. Fade-out calculation
            if let Some(ref mut rem) = self.fade_out_remaining {
                if *rem > 0 && self.fade_out_total > 0 {
                    mult *= *rem as f32 / self.fade_out_total as f32;
                    *rem = rem.saturating_sub(1);
                } else {
                    mult = 0.0;
                }
            }

            let cur_vocal = self.vocal_ramp.as_mut().unwrap().next();
            let l = (b_l + v_l * cur_vocal) * mult;
            let r = (b_r + v_r * cur_vocal) * mult;

            out[i * 2] += l;
            out[i * 2 + 1] += r;
        }
    }

    pub fn render_frame(&mut self, out_sample_rate: u32) -> (f32, f32) {
        let mut buf = [0.0f32; 2];
        self.render_block(out_sample_rate, &mut buf);
        (buf[0], buf[1])
    }
}

pub struct PreviewState {
    pub source: Option<Arc<DecodedPreviewSource>>,
    /// The file of a preview that is streaming, which has no decoded `source` until it needs one.
    pub stream_path: Option<String>,
    /// The vocal stem streaming beside `stream_path`, if the preview has one.
    pub stream_vocals_path: Option<String>,
    pub vocal_gain: Arc<AtomicU32>,
    pub current: Option<PreviewSlot>,
    pub crossfade: Vec<PreviewSlot>,
    pub pending_garbage: Vec<crate::rt_drop::Garbage>,
}

impl PreviewState {
    pub fn new() -> Self {
        Self {
            source: None,
            stream_path: None,
            stream_vocals_path: None,
            vocal_gain: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            current: None,
            crossfade: Vec::with_capacity(4),
            pending_garbage: Vec::new(),
        }
    }

    pub fn play(
        &mut self,
        source: Arc<DecodedPreviewSource>,
        start_ms: f64,
        key_shift: i32,
        vocal_volume: Option<f32>,
        out_sample_rate: u32,
    ) {
        let gain = vocal_volume.unwrap_or(1.0).clamp(0.0, 1.0);
        self.vocal_gain.store(gain.to_bits(), Ordering::SeqCst);
        let new_slot = Self::build_slot(
            &source,
            start_ms,
            key_shift,
            Arc::clone(&self.vocal_gain),
            out_sample_rate,
        );
        self.install(Some(source), None, new_slot, out_sample_rate);
    }

    /// Copies the samples a preview needs, so call it outside the lock on this state:
    /// the audio callback takes that lock for every buffer.
    fn build_slot(
        source: &DecodedPreviewSource,
        start_ms: f64,
        key_shift: i32,
        vocal_gain: Arc<AtomicU32>,
        out_sample_rate: u32,
    ) -> PreviewSlot {
        let start_frame =
            ((start_ms.max(0.0) / 1000.0) * source.backing.sample_rate as f64).round() as usize;
        PreviewSlot::new(
            source,
            start_frame,
            key_shift,
            PREVIEW_FADE_IN_MS,
            PREVIEW_FADE_OUT_MS,
            out_sample_rate,
            vocal_gain,
        )
    }

    fn push_crossfade(&mut self, mut slot: PreviewSlot, out_sample_rate: u32) {
        slot.cancel_worker.store(true, Ordering::Relaxed);
        slot.start_fade_out(out_sample_rate);

        // When a fourth would join, the oldest gets a quick 5 ms fade from its current level instead of being cut
        let rem_5ms = (0.005 * out_sample_rate as f64).round() as usize;
        let rem_5ms = rem_5ms.max(1);
        if self.crossfade.len() >= 3 {
            if let Some(oldest) = self.crossfade.first_mut() {
                if oldest.fade_out_remaining.is_none_or(|r| r > rem_5ms) {
                    oldest.quick_fade_out(5.0, out_sample_rate);
                }
            }
        }

        if self.crossfade.len() >= 4 {
            let dropped = self.crossfade.remove(0);
            if let Err(item) = crate::rt_drop::try_drop(crate::rt_drop::Garbage::Slot(dropped)) {
                self.pending_garbage.push(item);
            }
        }

        self.crossfade.push(slot);
    }

    fn install(
        &mut self,
        source: Option<Arc<DecodedPreviewSource>>,
        stream_path: Option<String>,
        new_slot: PreviewSlot,
        out_sample_rate: u32,
    ) {
        if let Some(old) = self.current.take() {
            self.push_crossfade(old, out_sample_rate);
        }
        self.source = source;
        self.stream_path = stream_path;
        self.stream_vocals_path = None;
        self.current = Some(new_slot);
    }

    pub fn set_key(&mut self, key_shift: i32, out_sample_rate: u32) -> Result<()> {
        let source = match self.source {
            Some(ref s) => Arc::clone(s),
            None => return Ok(()),
        };

        if let Some(ref current) = self.current {
            if current.key_shift == key_shift {
                return Ok(());
            }
        }

        if let Some(old) = self.current.take() {
            let current_source_frame = old.source_start_frame + old.read_pos.floor() as usize;
            let gain = old.gain;
            self.push_crossfade(old, out_sample_rate);

            let mut new_slot = PreviewSlot::new(
                &source,
                current_source_frame,
                key_shift,
                PREVIEW_FADE_OUT_MS, // Matches the fade-out, so a retune keeps its level
                PREVIEW_FADE_OUT_MS,
                out_sample_rate,
                Arc::clone(&self.vocal_gain),
            );
            new_slot.gain = gain;
            self.current = Some(new_slot);
        }

        Ok(())
    }

    pub fn set_vocal_volume(&mut self, volume: f32) {
        if self.current.is_some() || !self.crossfade.is_empty() {
            self.vocal_gain
                .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::SeqCst);
        }
    }

    pub fn stop(&mut self, out_sample_rate: u32) {
        if let Some(curr) = self.current.take() {
            self.push_crossfade(curr, out_sample_rate);
        }
        self.source = None;
        self.stream_path = None;
        self.stream_vocals_path = None;
    }

    pub fn render_block(&mut self, out_sample_rate: u32, out: &mut [f32]) {
        out.fill(0.0);

        if !self.pending_garbage.is_empty() {
            let mut remaining = Vec::new();
            for item in self.pending_garbage.drain(..) {
                if let Err(item) = crate::rt_drop::try_drop(item) {
                    remaining.push(item);
                }
            }
            self.pending_garbage = remaining;
        }

        let mut i = 0;
        while i < self.crossfade.len() {
            let slot = &mut self.crossfade[i];
            slot.render_block(out_sample_rate, out);
            if slot.fade_out_remaining == Some(0) || slot.is_finished() {
                let finished = self.crossfade.remove(i);
                if let Err(item) = crate::rt_drop::try_drop(crate::rt_drop::Garbage::Slot(finished))
                {
                    self.pending_garbage.push(item);
                }
            } else {
                i += 1;
            }
        }

        let mut cur_finished = false;
        if let Some(ref mut slot) = self.current {
            slot.render_block(out_sample_rate, out);
            if slot.is_finished() {
                cur_finished = true;
            }
        }
        if cur_finished {
            let old = self.current.take().unwrap();
            if let Err(item) = crate::rt_drop::try_drop(crate::rt_drop::Garbage::Slot(old)) {
                self.pending_garbage.push(item);
            }
        }

        if self.current.is_none() && self.crossfade.is_empty() {
            if let Some(src) = self.source.take() {
                if let Err(item) = crate::rt_drop::try_drop(crate::rt_drop::Garbage::Source(src)) {
                    self.pending_garbage.push(item);
                }
            }
            self.stream_path = None;
        }
    }

    pub fn render_frame(&mut self, out_sample_rate: u32) -> (f32, f32) {
        let mut buf = [0.0f32; 2];
        self.render_block(out_sample_rate, &mut buf);
        (buf[0], buf[1])
    }
}

impl Default for PreviewState {
    fn default() -> Self {
        Self::new()
    }
}

/// When the start of the last music buffer reaches the speakers: written at each audio callback.
#[derive(Debug, Clone, Copy, Default)]
pub struct HeardAnchor {
    /// Song position of the buffer's first frame.
    pub start_ms: f64,
    /// When the callback ran.
    pub at: Option<std::time::Instant>,
    /// Callback to speaker, as the audio backend reports it (buffer, device latency, safety offset).
    pub latency_ms: f64,
}

/// Links a session to live stems: which source it plays now (`on_mix`: the full mix).
#[derive(Clone)]
pub struct LiveLink {
    pub stems: LiveStems,
    pub on_mix: bool,
}

/// Whether a live session at `pos` (song frames) should play the full mix rather than its stems.
/// On the stems it changes to the mix when the next 100 ms is not covered. On the mix it changes
/// back once the next 5 s is covered. The two thresholds keep it from flapping.
pub fn live_should_play_mix(
    on_mix: bool,
    pos: usize,
    coverage: &CoverageMap,
    sample_rate: u32,
) -> bool {
    if on_mix {
        !coverage.range_covered(pos, pos + sample_rate as usize * 5)
    } else {
        !coverage.range_covered(pos, pos + sample_rate as usize / 10)
    }
}

/// After a seek into a part the live split has not reached, playback waits for the stems this long
/// ahead of the playhead (the same distance that moves the engine back from the mix to the stems).
pub const LIVE_WAIT_AHEAD_S: usize = 5;
/// The longest a seek waits for the split: its first chunk takes about 7 s on the development
/// machine, and the segment being split when the seek lands has to stop first. If it has not caught
/// up by then (it may be paused or too slow), the song plays on from the full mix, as it does when the split falls behind.
pub const LIVE_WAIT_TIMEOUT_S: f64 = 30.0;

/// Whether a seek to `target` on a live session must wait for the split: the stems do not cover the
/// next [`LIVE_WAIT_AHEAD_S`] seconds there.
pub fn live_seek_must_wait(session: &SongSession, target: usize) -> bool {
    session.live.as_ref().is_some_and(|link| {
        !link.stems.coverage.range_covered(
            target,
            target + session.sample_rate as usize * LIVE_WAIT_AHEAD_S,
        )
    })
}

pub struct SongSession {
    pub backing: StreamingAudio,
    pub vocals: Option<StreamingAudio>,
    pub live: Option<LiveLink>,
    pub vocal_gain: Arc<AtomicU32>,
    pub current_frame: Arc<AtomicUsize>,
    pub read_pos: Arc<parking_lot::Mutex<f64>>,
    pub pending_seek: Arc<std::sync::atomic::AtomicI64>,
    pub sample_rate: u32,
    pub is_playing: Arc<AtomicBool>,
    pub is_finished: Arc<AtomicBool>,
    pub heard: Arc<parking_lot::Mutex<HeardAnchor>>,
    /// The song's loudness gain (see [`crate::loudness`]): plays it at the music target. It belongs
    /// to the song, so the full mix and the stems get the same one, and a key change keeps it.
    pub gain: f32,
}

impl SongSession {
    pub fn new(
        backing: StreamingAudio,
        vocals: Option<StreamingAudio>,
        initial_vocal_volume: f32,
        start_ms: f64,
    ) -> Self {
        let sample_rate = backing.sample_rate;
        let initial_frame = ((start_ms / 1000.0) * sample_rate as f64).round() as usize;

        Self {
            sample_rate,
            backing,
            vocals,
            live: None,
            vocal_gain: Arc::new(AtomicU32::new(
                initial_vocal_volume.clamp(0.0, 1.0).to_bits(),
            )),
            current_frame: Arc::new(AtomicUsize::new(initial_frame)),
            read_pos: Arc::new(parking_lot::Mutex::new(initial_frame as f64)),
            pending_seek: Arc::new(std::sync::atomic::AtomicI64::new(-1)),
            is_playing: Arc::new(AtomicBool::new(false)),
            is_finished: Arc::new(AtomicBool::new(false)),
            heard: Arc::new(parking_lot::Mutex::new(HeardAnchor::default())),
            gain: crate::loudness::UNMEASURED_SONG_GAIN,
        }
    }

    /// The same session with the song's loudness gain (linear), from
    /// [`crate::loudness::Loudness::song_gain`].
    pub fn with_gain(mut self, gain: f32) -> Self {
        self.gain = if gain.is_finite() && gain > 0.0 {
            gain
        } else {
            crate::loudness::UNMEASURED_SONG_GAIN
        };
        self
    }

    /// The same session playing other audio: same playhead, play state and vocal level, so the
    /// clock the video follows doesn't change. Used for a key change.
    pub fn with_audio(&self, backing: StreamingAudio, vocals: Option<StreamingAudio>) -> Self {
        self.with_live_source(backing, vocals, None)
    }

    /// The same session playing `backing` and `vocals` as its live source (`live`), see
    /// [`Self::with_audio`].
    pub fn with_live_source(
        &self,
        backing: StreamingAudio,
        vocals: Option<StreamingAudio>,
        live: Option<LiveLink>,
    ) -> Self {
        Self {
            sample_rate: self.sample_rate,
            backing,
            vocals,
            live,
            vocal_gain: Arc::clone(&self.vocal_gain),
            current_frame: Arc::clone(&self.current_frame),
            read_pos: Arc::clone(&self.read_pos),
            pending_seek: Arc::clone(&self.pending_seek),
            is_playing: Arc::clone(&self.is_playing),
            is_finished: Arc::clone(&self.is_finished),
            heard: Arc::clone(&self.heard),
            gain: self.gain,
        }
    }

    pub fn clock(&self) -> AudioClock {
        AudioClock {
            current_frame: Arc::clone(&self.current_frame),
            sample_rate: self.sample_rate,
            is_playing: Arc::clone(&self.is_playing),
        }
    }

    pub fn play(&self) {
        self.is_playing.store(true, Ordering::SeqCst);
    }

    pub fn pause(&self) {
        self.is_playing.store(false, Ordering::SeqCst);
    }

    pub fn seek(&self, position_ms: f64) {
        let target_frame =
            ((position_ms.max(0.0) / 1000.0) * self.sample_rate as f64).round() as usize;
        let total = self.backing.total_frames.load(Ordering::Relaxed);
        let max_frame = if total > 0 { total } else { usize::MAX };
        let clamped = target_frame.min(max_frame);

        self.current_frame.store(clamped, Ordering::SeqCst);
        self.pending_seek.store(clamped as i64, Ordering::SeqCst);
        self.is_finished.store(false, Ordering::SeqCst);
    }

    pub fn set_vocal_volume(&self, volume: f32) {
        self.vocal_gain
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::SeqCst);
    }

    pub fn vocal_volume(&self) -> f32 {
        f32::from_bits(self.vocal_gain.load(Ordering::Relaxed))
    }

    /// The position of the audio handed to the output so far. Scoring and video pacing use this.
    pub fn get_position_ms(&self) -> f64 {
        let frame = self.current_frame.load(Ordering::Relaxed);
        (frame as f64 / self.sample_rate as f64) * 1000.0
    }

    /// The position coming out of the speakers now: what the screen should show. It trails
    /// [`Self::get_position_ms`] by the output latency (about 20 ms on built-in speakers, much
    /// more on Bluetooth or some TVs). Notes and lyrics drawn from the written position ran ahead
    /// of what people hear.
    pub fn heard_position_ms(&self) -> f64 {
        let written = self.get_position_ms();
        if !self.is_playing() {
            return written;
        }
        let anchor = *self.heard.lock();
        // A seek waiting for the live split holds the playhead: report that spot exactly. Counting
        // the time since the last audio block (as below) would move it by a few ms between blocks,
        // and the notes would wiggle.
        if self
            .live
            .as_ref()
            .is_some_and(|l| l.stems.waiting.load(Ordering::Acquire))
        {
            return (written - anchor.latency_ms).max(0.0);
        }
        let Some(at) = anchor.at else { return written };
        let heard = anchor.start_ms + at.elapsed().as_secs_f64() * 1000.0 - anchor.latency_ms;
        // An anchor from before a seek is far off: fall back to the written position less latency.
        if heard > written || written - heard > anchor.latency_ms + 500.0 {
            return (written - anchor.latency_ms).max(0.0);
        }
        heard.max(0.0)
    }

    pub fn duration_ms(&self) -> f64 {
        self.backing.duration_ms()
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing.load(Ordering::Relaxed)
    }

    /// The backing stream gets no more frames. A live session's streams are full length from the
    /// start (the split fills them in place and `decoded_frames` is the whole song), so for it the
    /// end of the audio is the end of the song. Waiting for the split to finish (it may still be
    /// filling parts the playhead skipped) held the end of the song for minutes, and the results
    /// screen with it.
    pub fn backing_done(&self) -> bool {
        self.live.is_some() || self.backing.is_finished.load(Ordering::Relaxed)
    }

    pub fn is_finished(&self) -> bool {
        if self.is_finished.load(Ordering::Relaxed) {
            return true;
        }
        let idx = self.current_frame.load(Ordering::Relaxed);
        let b_frames = self.backing.decoded_frames.load(Ordering::Relaxed);
        let b_finished = self.backing_done();
        if idx >= b_frames && b_finished {
            self.is_finished.store(true, Ordering::SeqCst);
            return true;
        }
        false
    }

    pub fn state(&self, master_volume: f32) -> PlaybackState {
        PlaybackState {
            position_ms: self.heard_position_ms(),
            duration_ms: self.duration_ms(),
            is_playing: self.is_playing(),
            finished: self.is_finished(),
            vocal_volume: self.vocal_volume(),
            master_volume,
            output_latency_ms: self.heard.lock().latency_ms,
            waiting_for_split: self
                .live
                .as_ref()
                .is_some_and(|l| l.stems.waiting.load(Ordering::Acquire)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusGains {
    pub music: f32,
    pub preview: f32,
    pub sfx: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceBusState {
    /// Voice slots summed into the bus, including ones still fading out.
    pub live_slots: usize,
    /// The voice gain the bus is set to, before any latency or pause mute.
    pub gain: f32,
    /// Post-gain linear RMS level of the voice bus (0.0 when silent).
    pub level_rms: f32,
    /// Post-gain level of the voice bus in dBFS (clamped to −120.0 when silent).
    pub level_dbfs: f32,
    /// Why the bus is silent although its gain is set, if it is.
    pub muted_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioEngineState {
    pub active_sources: Vec<String>,
    pub bus_gains: BusGains,
    pub master_gain: f32,
    pub output_device: Option<String>,
    pub voice_bus: VoiceBusState,
}

/// The buffer sizes a stream asks for, in order: `preferred` (`host::preferred_buffer_frames`), then the device
/// default. A size outside the device's stated range is skipped.
pub(crate) fn buffer_size_candidates(
    range: &cpal::SupportedBufferSize,
    preferred: &[u32],
) -> Vec<cpal::BufferSize> {
    let mut sizes = Vec::with_capacity(preferred.len() + 1);
    for &frames in preferred {
        let allowed = match range {
            cpal::SupportedBufferSize::Range { min, max } => (*min..=*max).contains(&frames),
            cpal::SupportedBufferSize::Unknown => true,
        };
        if allowed {
            sizes.push(cpal::BufferSize::Fixed(frames));
        }
    }
    sizes.push(cpal::BufferSize::Default);
    sizes
}

/// Builds the output stream at the first buffer size the device accepts, logging each size it asks for.
fn build_output_stream(
    dev: &cpal::Device,
    inner: &Arc<EngineInner>,
    sample_rate: u32,
    range: &cpal::SupportedBufferSize,
) -> Result<cpal::Stream, cpal::Error> {
    let mut last_err = None;
    for size in buffer_size_candidates(range, crate::host::preferred_buffer_frames(dev)) {
        let config = StreamConfig {
            channels: 2,
            sample_rate,
            buffer_size: size,
        };
        let inner_cb = Arc::clone(inner);
        let inner_err = Arc::clone(inner);
        let res = dev.build_output_stream(
            config,
            move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let ts = info.timestamp();
                inner_cb.render_at(data, Some(ts.playback.duration_since(ts.callback)));
            },
            move |err| {
                if !crate::host::is_fatal_stream_error(&err) {
                    return;
                }
                tracing::warn!(
                    "CPAL audio output stream error: {:?}; scheduling reopen",
                    err
                );
                inner_err.need_reopen.store(true, Ordering::SeqCst);
                inner_err.worker_wake.notify_all();
            },
            None,
        );
        match res {
            Ok(stream) => {
                tracing::info!("output stream built with buffer size {:?}", size);
                return Ok(stream);
            }
            Err(e) => {
                tracing::warn!("output refused buffer size {:?}: {}", size, e);
                last_err = Some(e);
            }
        }
    }
    // The candidate list always ends with the device default, so an error was recorded above.
    Err(last_err.expect("buffer size candidates are never empty"))
}

#[inline]
fn ms_to_frames(ms: f64, sample_rate: u32) -> usize {
    ((ms / 1000.0) * sample_rate as f64).round().max(1.0) as usize
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SeekState {
    Idle,
    FadingOut { target_frame: usize },
    FadingIn,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StarveState {
    Idle,
    FadingOut,
    Held { held_pos: f64, held_frames: usize },
    FadingIn,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutgoingPosition {
    Independent(f64),
    FollowsPlayhead,
}

/// Most sources fading out at once; `push_music_transition` keeps the list this short.
pub const MAX_OUTGOING: usize = 4;

pub struct OutgoingSource {
    pub session: Option<Arc<SongSession>>,
    pub ramp: crate::dsp::Ramp,
    pub is_equal_power: bool,
    /// The source is the same audio as the one fading in (a live split moving between the full mix
    /// and the stems): it fades out as `1 - sin`, the complement of the incoming `sin`, so the two
    /// add up to one level all the way. (Equal power would bump by 3 dB.) Needs `is_equal_power`.
    pub complement: bool,
    pub initial_gain: f32,
    pub position: OutgoingPosition,
    pub vocal_gain: f32,
}

#[inline]
fn outgoing_weight(t: f32, complement: bool) -> f32 {
    let x = t * std::f32::consts::FRAC_PI_2;
    if complement {
        1.0 - x.sin()
    } else {
        x.cos()
    }
}

impl OutgoingSource {
    pub fn current_gain(&self) -> f32 {
        if self.is_equal_power {
            let t = self.ramp.value();
            self.initial_gain * outgoing_weight(t, self.complement)
        } else {
            self.ramp.value()
        }
    }

    pub fn next_gain(&mut self) -> f32 {
        if self.is_equal_power {
            let t = self.ramp.next();
            self.initial_gain * outgoing_weight(t, self.complement)
        } else {
            self.ramp.next()
        }
    }

    pub fn is_finished(&self) -> bool {
        self.ramp.is_settled()
            && ((self.is_equal_power && self.ramp.value() >= 1.0)
                || (!self.is_equal_power && self.ramp.value() <= 0.0))
    }

    /// Multiplies the whole remaining fade by `g`, keeping its shape and length.
    pub fn scale(&mut self, g: f32) {
        self.initial_gain *= g;
        if !self.is_equal_power {
            // The ramp is the gain itself: scale where it is and where it goes.
            let remaining = self.ramp.frames_remaining;
            let target = self.ramp.target * g;
            self.ramp.current *= g;
            self.ramp.set_target(target, remaining);
        }
    }

    pub fn quick_fade_out(&mut self, ms: f64, out_sample_rate: u32) {
        let cur = self.current_gain();
        let frames = (ms / 1000.0 * out_sample_rate as f64).round() as usize;
        let frames = frames.max(1);
        self.is_equal_power = false;
        self.initial_gain = cur;
        if cur <= 1e-6 {
            self.ramp = crate::dsp::Ramp::new(0.0);
        } else {
            self.ramp = crate::dsp::Ramp::new(cur);
            self.ramp.set_target(0.0, frames);
        }
    }
}

pub struct MusicMixerState {
    pub current_session: Option<Arc<SongSession>>,
    pub pos: f64,
    pub transport_ramp: crate::dsp::Ramp,
    pub is_fading_out_to_pause: bool,
    pub seek_state: SeekState,
    pub seek_ramp: crate::dsp::Ramp,
    pub starve_state: StarveState,
    pub starve_ramp: crate::dsp::Ramp,
    pub vocal_ramp: Option<crate::dsp::Ramp>,
    pub incoming_key_ramp: Option<crate::dsp::Ramp>,
    pub transitions: Vec<OutgoingSource>,
    /// Set by a seek; the live source is then chosen at once, without a crossfade.
    pub live_seeked: bool,
    /// A seek landed where the live split has not reached: playback is held there, silent, until
    /// the stems cover the next [`LIVE_WAIT_AHEAD_S`] seconds (or [`LIVE_WAIT_TIMEOUT_S`] pass).
    pub live_wait: bool,
    /// The last hold was a wait for the split, not a decoder stall (keeps the stall warning honest).
    pub just_waited: bool,
}

impl MusicMixerState {
    pub fn new() -> Self {
        Self {
            current_session: None,
            pos: 0.0,
            transport_ramp: crate::dsp::Ramp::new(0.0),
            is_fading_out_to_pause: false,
            seek_state: SeekState::Idle,
            seek_ramp: crate::dsp::Ramp::new(1.0),
            starve_state: StarveState::Idle,
            starve_ramp: crate::dsp::Ramp::new(1.0),
            vocal_ramp: None,
            incoming_key_ramp: None,
            transitions: Vec::with_capacity(MAX_OUTGOING),
            live_seeked: false,
            live_wait: false,
            just_waited: false,
        }
    }

    pub fn current_gain(&self) -> f32 {
        let t = self.transport_ramp.value();
        let seek = match self.seek_state {
            SeekState::Idle => 1.0,
            _ => self.seek_ramp.value(),
        };
        let starve = match self.starve_state {
            StarveState::Idle => 1.0,
            _ => self.starve_ramp.value(),
        };
        t * seek * starve
    }

    /// Called when a seek lands at `target_frame`. If the live split has not reached there, playback
    /// holds silently at that spot until it does (see [`Self::live_wait`]).
    pub fn start_live_wait(&mut self, target_frame: usize) {
        let must_wait = self
            .current_session
            .as_ref()
            .is_some_and(|s| live_seek_must_wait(s, target_frame));
        self.live_wait = must_wait;
        if let Some(link) = self.current_session.as_ref().and_then(|s| s.live.as_ref()) {
            link.stems.waiting.store(must_wait, Ordering::Release);
        }
        if must_wait {
            self.starve_state = StarveState::Held {
                held_pos: target_frame as f64,
                held_frames: 0,
            };
            self.starve_ramp = crate::dsp::Ramp::new(0.0);
            let sr = self
                .current_session
                .as_ref()
                .map_or(1.0, |s| s.sample_rate as f64);
            tracing::info!(
                "Live stems: seek to {:.1} ms is not split yet; waiting for the split",
                target_frame as f64 / sr * 1000.0
            );
        }
    }

    pub fn is_silent(&self) -> bool {
        (self.transport_ramp.value() == 0.0 && !self.is_fading_out_to_pause)
            || (self.starve_ramp.value() == 0.0
                && matches!(self.starve_state, StarveState::Held { .. }))
    }
}

impl Default for MusicMixerState {
    fn default() -> Self {
        Self::new()
    }
}

pub struct MixerState {
    pub music: MusicMixerState,
    pub voice: VoiceBus,
    pub preview_buf: Vec<f32>,
    pub pending_garbage: Vec<crate::rt_drop::Garbage>,
    pub master_ramp: Option<crate::dsp::Ramp>,
    pub music_ramp: Option<crate::dsp::Ramp>,
    pub preview_ramp: Option<crate::dsp::Ramp>,
    pub sfx_ramp: Option<crate::dsp::Ramp>,
    pub limiter: crate::dsp::Limiter,
}

impl MixerState {
    pub fn new() -> Self {
        Self {
            music: MusicMixerState::new(),
            voice: VoiceBus::new(48_000),
            preview_buf: Vec::with_capacity(4096),
            pending_garbage: Vec::new(),
            master_ramp: None,
            music_ramp: None,
            preview_ramp: None,
            sfx_ramp: None,
            limiter: crate::dsp::Limiter::new(48_000),
        }
    }

    pub fn push_music_transition(&mut self, source: OutgoingSource, out_sample_rate: u32) {
        let (music, pending_garbage) = (&mut self.music, &mut self.pending_garbage);

        // Drop any already-finished transitions first
        music.transitions.retain_mut(|trans| {
            if trans.is_finished() {
                if let Some(sess) = trans.session.take() {
                    if let Err(item) =
                        crate::rt_drop::try_drop(crate::rt_drop::Garbage::Session(sess))
                    {
                        pending_garbage.push(item);
                    }
                }
                false
            } else {
                true
            }
        });

        // When a fourth would join, the oldest gets a quick 5 ms fade from its current level instead of being cut
        let rem_5ms = (0.005 * out_sample_rate as f64).round() as usize;
        let rem_5ms = rem_5ms.max(1);
        if music.transitions.len() >= 3 {
            if let Some(oldest) = music.transitions.first_mut() {
                if oldest.ramp.frames_remaining > rem_5ms {
                    oldest.quick_fade_out(5.0, out_sample_rate);
                }
            }
        }

        if music.transitions.len() >= MAX_OUTGOING {
            let mut dropped = music.transitions.remove(0);
            if let Some(sess) = dropped.session.take() {
                if let Err(item) = crate::rt_drop::try_drop(crate::rt_drop::Garbage::Session(sess))
                {
                    pending_garbage.push(item);
                }
            }
        }

        music.transitions.push(source);
    }

    pub fn clean_finished_transitions(&mut self) {
        let (music, pending_garbage) = (&mut self.music, &mut self.pending_garbage);
        music.transitions.retain_mut(|trans| {
            if trans.is_finished() {
                if let Some(sess) = trans.session.take() {
                    if let Err(item) =
                        crate::rt_drop::try_drop(crate::rt_drop::Garbage::Session(sess))
                    {
                        pending_garbage.push(item);
                    }
                }
                false
            } else {
                true
            }
        });
    }
}

impl Default for MixerState {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn sample_stream_locked(
    b_lock: &[f32],
    b_frames: usize,
    v_guard: Option<(&[f32], usize)>,
    vocal_gain: f32,
    pos: f64,
) -> (f32, f32) {
    let idx0 = pos.floor() as usize;
    let frac = (pos - idx0 as f64) as f32;

    if idx0 < b_frames {
        let idx_prev = idx0.saturating_sub(1);
        let idx1 = (idx0 + 1).min(b_frames.saturating_sub(1));
        let idx2 = (idx0 + 2).min(b_frames.saturating_sub(1));

        let b_l_prev = b_lock.get(idx_prev * 2).copied().unwrap_or(0.0);
        let b_r_prev = b_lock.get(idx_prev * 2 + 1).copied().unwrap_or(b_l_prev);
        let b_l = b_lock.get(idx0 * 2).copied().unwrap_or(0.0);
        let b_r = b_lock.get(idx0 * 2 + 1).copied().unwrap_or(b_l);
        let b_l1 = b_lock.get(idx1 * 2).copied().unwrap_or(b_l);
        let b_r1 = b_lock.get(idx1 * 2 + 1).copied().unwrap_or(b_r);
        let b_l2 = b_lock.get(idx2 * 2).copied().unwrap_or(b_l1);
        let b_r2 = b_lock.get(idx2 * 2 + 1).copied().unwrap_or(b_r1);

        let b_interp_l = hermite_interpolate(b_l_prev, b_l, b_l1, b_l2, frac);
        let b_interp_r = hermite_interpolate(b_r_prev, b_r, b_r1, b_r2, frac);

        // The instrumental is not ducked under the guide vocal: instrumental + vocals at full level
        // is the song's own mix, so the song keeps its loudness when it moves between the stems and
        // the full mix (measured: a 30% duck made the stems 2 to 2.5 dB quieter than the mix).
        let b_gain = 1.0f32;

        let (v_interp_l, v_interp_r) = if let Some((v_lock, v_frames)) = v_guard {
            if idx0 < v_frames {
                let v_idx_prev = idx0.saturating_sub(1);
                let v_idx1 = (idx0 + 1).min(v_frames.saturating_sub(1));
                let v_idx2 = (idx0 + 2).min(v_frames.saturating_sub(1));

                let vl_prev = v_lock.get(v_idx_prev * 2).copied().unwrap_or(0.0);
                let vr_prev = v_lock.get(v_idx_prev * 2 + 1).copied().unwrap_or(vl_prev);
                let vl0 = v_lock.get(idx0 * 2).copied().unwrap_or(0.0);
                let vr0 = v_lock.get(idx0 * 2 + 1).copied().unwrap_or(vl0);
                let vl1 = v_lock.get(v_idx1 * 2).copied().unwrap_or(vl0);
                let vr1 = v_lock.get(v_idx1 * 2 + 1).copied().unwrap_or(vr0);
                let vl2 = v_lock.get(v_idx2 * 2).copied().unwrap_or(vl1);
                let vr2 = v_lock.get(v_idx2 * 2 + 1).copied().unwrap_or(vr1);

                (
                    hermite_interpolate(vl_prev, vl0, vl1, vl2, frac),
                    hermite_interpolate(vr_prev, vr0, vr1, vr2, frac),
                )
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };

        (
            b_interp_l * b_gain + v_interp_l * vocal_gain,
            b_interp_r * b_gain + v_interp_r * vocal_gain,
        )
    } else {
        (0.0, 0.0)
    }
}

pub fn read_session_frame(session: &SongSession, pos: f64) -> (f32, f32) {
    let b_lock = session.backing.samples.read();
    let b_frames = session.backing.decoded_frames.load(Ordering::Relaxed);
    let v_guard = session
        .vocals
        .as_ref()
        .map(|v| (v.samples.read(), v.decoded_frames.load(Ordering::Relaxed)));
    let vocal_gain = f32::from_bits(session.vocal_gain.load(Ordering::Relaxed));
    let v_info = v_guard.as_ref().map(|(l, f)| (&**l as &[f32], *f));
    sample_stream_locked(&b_lock, b_frames, v_info, vocal_gain, pos)
}

#[cfg(debug_assertions)]
pub struct OutputRingBuffer {
    buffer: Vec<f32>,
    write_pos: usize,
    count: usize,
    sample_rate: u32,
}

#[cfg(debug_assertions)]
impl OutputRingBuffer {
    pub fn new(max_frames: usize, sample_rate: u32) -> Self {
        Self {
            buffer: vec![0.0; max_frames * 2],
            write_pos: 0,
            count: 0,
            sample_rate,
        }
    }

    pub fn push(&mut self, data: &[f32], sample_rate: u32) {
        self.sample_rate = sample_rate;
        let cap = self.buffer.len();
        if cap == 0 || data.is_empty() {
            return;
        }
        let len = data.len();
        if len >= cap {
            let tail = &data[len - cap..];
            self.buffer.copy_from_slice(tail);
            self.write_pos = 0;
            self.count = cap;
            return;
        }

        let first_chunk = (cap - self.write_pos).min(len);
        self.buffer[self.write_pos..self.write_pos + first_chunk]
            .copy_from_slice(&data[..first_chunk]);
        let remaining = len - first_chunk;
        if remaining > 0 {
            self.buffer[..remaining].copy_from_slice(&data[first_chunk..]);
            self.write_pos = remaining;
        } else {
            self.write_pos = (self.write_pos + first_chunk) % cap;
        }
        self.count = (self.count + len).min(cap);
    }

    pub fn to_samples(&self, max_duration_secs: f32) -> (Vec<f32>, u32) {
        let max_samples =
            ((max_duration_secs * self.sample_rate as f32).round() as usize * 2).max(2);
        let count = self.count;
        let samples_to_take = count.min(max_samples).min(self.buffer.len());
        let samples_to_take = samples_to_take - (samples_to_take % 2);
        let cap = self.buffer.len();
        let mut out = Vec::with_capacity(samples_to_take);
        let start_pos = (self.write_pos + cap - samples_to_take) % cap;
        for i in 0..samples_to_take {
            out.push(self.buffer[(start_pos + i) % cap]);
        }
        (out, self.sample_rate)
    }
}

pub fn write_wav_stereo(path: &Path, samples: &[f32], sr: u32) -> Result<()> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let data_len = (samples.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    w.extend_from_slice(&2u16.to_le_bytes()); // 2 channels (stereo)
    w.extend_from_slice(&sr.to_le_bytes());
    w.extend_from_slice(&(sr * 4).to_le_bytes()); // byte rate
    w.extend_from_slice(&4u16.to_le_bytes()); // block align
    w.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        w.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, w)?;
    Ok(())
}

type InputDeviceListener = Box<dyn Fn(Vec<AudioDeviceInfo>) + Send + Sync + 'static>;
type OutputStateListener = Box<dyn Fn(AudioOutputStatus) + Send + Sync + 'static>;

pub struct EngineInner {
    pub running: AtomicBool,
    pub output_sample_rate: AtomicU32,
    pub master_gain: AtomicU32,
    pub music_gain: AtomicU32,
    pub preview_gain: AtomicU32,
    pub sfx_gain: AtomicU32,
    pub sfx_muted: AtomicBool,
    /// Set once when the app quits: the master bus fades to silence and stays there, whatever
    /// else is still playing (song, preview, UI sounds, mic monitoring).
    pub silenced: AtomicBool,
    pub current_device_id: parking_lot::Mutex<Option<String>>,
    pub current_device_name: parking_lot::Mutex<Option<String>>,
    pub need_reopen: AtomicBool,
    pub song_session: parking_lot::Mutex<Option<Arc<SongSession>>>,
    /// The audio callback takes mixer_state first, so other code must not hold another engine lock while taking it.
    pub mixer_state: parking_lot::Mutex<MixerState>,
    #[cfg(debug_assertions)]
    pub output_ring: parking_lot::Mutex<OutputRingBuffer>,
    pub preview_state: parking_lot::Mutex<PreviewState>,
    /// Bumped by every preview play and stop, so a play that was still decoding
    /// can tell it has been overtaken.
    preview_generation: AtomicU64,
    /// How long until audio rendered now is heard (the backend's latency plus the limiter's lookahead), in ms
    /// as f64 bits. Kept by every output callback, so the preview's heard position can be told.
    output_latency_ms: AtomicU64,
    /// Voice bus gain the control side asked for, as f32 bits. Defaults to unity.
    pub voice_gain: AtomicU32,
    /// True while the output latency is above `VOICE_LATENCY_LIMIT_MS`, as the last callback saw it.
    voice_muted: AtomicBool,
    /// True while Sing is paused, muting the voice bus until resume.
    voice_paused: AtomicBool,
    pub sfx_state: parking_lot::Mutex<SfxState>,
    pub calibration_click_state: parking_lot::Mutex<CalibrationClickState>,
    pub ui_sounds: parking_lot::RwLock<UiSoundBuffers>,
    pub app_data_dir: Option<PathBuf>,
    pub input_device_listener: parking_lot::Mutex<Option<InputDeviceListener>>,
    pub output_loss_simulated: AtomicBool,
    pub output_lost: AtomicBool,
    pub output_needs_fade_in: AtomicBool,
    pub output_state_listener: parking_lot::Mutex<Option<OutputStateListener>>,
    pub worker_wake: parking_lot::Condvar,
    pub worker_wake_mutex: parking_lot::Mutex<()>,
    /// RMS of the latest output block after the limiter, read by the mics' near-voice check.
    pub output_level: Arc<AtomicU32>,
}

impl EngineInner {
    /// UI sounds are pre-resampled to the output rate; a device with another rate
    /// (e.g. a TV on HDMI) needs them rebuilt, or they play at the wrong pitch and speed.
    pub fn reload_ui_sounds_for_rate(&self, sample_rate: u32) {
        if self.ui_sounds.read().sample_rate == sample_rate {
            return;
        }
        let reloaded = UiSoundBuffers::load(sample_rate, self.app_data_dir.as_deref());
        *self.ui_sounds.write() = reloaded;
        self.sfx_state.lock().sample_rate = sample_rate;
        tracing::info!("UI sounds resampled for new output rate {} Hz", sample_rate);
    }

    pub fn render(&self, data: &mut [f32]) {
        self.render_at(data, None);
    }

    /// Tells the listener when output is lost or comes back; nothing when it stays as it was.
    fn report_output_state(&self, opened: bool) {
        if !opened {
            if !self.output_lost.swap(true, Ordering::SeqCst) {
                tracing::warn!("AudioEngine output stream lost: no output device could be opened");
                if let Some(ref cb) = *self.output_state_listener.lock() {
                    cb(AudioOutputStatus::Lost);
                }
            }
        } else if self.output_lost.swap(false, Ordering::SeqCst) {
            tracing::info!("AudioEngine output stream restored");
            if let Some(ref cb) = *self.output_state_listener.lock() {
                cb(AudioOutputStatus::Restored);
            }
        }
    }

    /// Polls input devices for hot-plug, disconnect and fake mic changes.
    fn scan_input_devices(
        &self,
        last_scan: &mut std::time::Instant,
        last_sig: &mut String,
        interval: &mut std::time::Duration,
    ) {
        // What nobody hears of would count as told
        if last_scan.elapsed() < *interval || self.input_device_listener.lock().is_none() {
            return;
        }
        let start = std::time::Instant::now();
        *last_scan = start;
        let Ok(devs) = crate::input::list_input_devices() else {
            return;
        };
        let scan_duration = start.elapsed();
        if scan_duration > *interval {
            tracing::warn!(
                "Input device enumeration took {:?}, backing off interval to {:?}",
                scan_duration,
                scan_duration * 2
            );
            *interval = scan_duration * 2;
        } else if *interval > std::time::Duration::from_millis(2000) {
            *interval = std::time::Duration::from_millis(2000);
        }

        let sig = devs
            .iter()
            .map(|d| format!("{}:{}:{}", d.id, d.name, d.max_channels))
            .collect::<Vec<_>>()
            .join(";");
        if sig != *last_sig {
            *last_sig = sig;
            if let Some(ref cb) = *self.input_device_listener.lock() {
                cb(devs);
            }
        }
    }

    /// Renders one output buffer. `latency` is how long until its first frame is heard, when the
    /// audio backend reports it.
    pub fn render_at(&self, data: &mut [f32], latency: Option<std::time::Duration>) {
        let callback_at = std::time::Instant::now();
        let out_sample_rate = self.output_sample_rate.load(Ordering::Relaxed);
        let master_gain_target = if self.silenced.load(Ordering::Relaxed) {
            0.0
        } else {
            f32::from_bits(self.master_gain.load(Ordering::Relaxed))
        };
        let music_gain_target = f32::from_bits(self.music_gain.load(Ordering::Relaxed));
        let preview_gain_target = f32::from_bits(self.preview_gain.load(Ordering::Relaxed));
        let sfx_gain_target = f32::from_bits(self.sfx_gain.load(Ordering::Relaxed));

        let num_frames = data.len() / 2;

        let mut mixer = self.mixer_state.lock();

        if mixer.limiter.sample_rate() != out_sample_rate {
            mixer.limiter.reset(out_sample_rate);
        }
        let lookahead_frames = mixer.limiter.lookahead_frames();
        let lookahead_ms = mixer.limiter.lookahead_ms();
        let total_latency_ms = latency.map_or(0.0, |l| l.as_secs_f64() * 1000.0) + lookahead_ms;
        self.output_latency_ms
            .store(total_latency_ms.to_bits(), Ordering::Relaxed);
        self.voice_muted.store(
            total_latency_ms > crate::voice::bus::VOICE_LATENCY_LIMIT_MS,
            Ordering::Relaxed,
        );

        let output_just_opened = self.output_needs_fade_in.swap(false, Ordering::SeqCst);
        if output_just_opened {
            mixer.limiter.reset(out_sample_rate);
            let mut r = crate::dsp::Ramp::new(0.0);
            r.set_target(master_gain_target, ms_to_frames(20.0, out_sample_rate));
            mixer.master_ramp = Some(r);
        } else {
            match mixer.master_ramp {
                None => {
                    mixer.master_ramp = Some(crate::dsp::Ramp::new(master_gain_target));
                }
                Some(ref mut ramp) => {
                    if (ramp.target() - master_gain_target).abs() > 1e-6 {
                        ramp.set_target(master_gain_target, ms_to_frames(20.0, out_sample_rate));
                    }
                }
            }
        }

        match mixer.music_ramp {
            None => {
                mixer.music_ramp = Some(crate::dsp::Ramp::new(music_gain_target));
            }
            Some(ref mut ramp) => {
                if (ramp.target() - music_gain_target).abs() > 1e-6 {
                    ramp.set_target(music_gain_target, ms_to_frames(20.0, out_sample_rate));
                }
            }
        }

        match mixer.preview_ramp {
            None => {
                mixer.preview_ramp = Some(crate::dsp::Ramp::new(preview_gain_target));
            }
            Some(ref mut ramp) => {
                if (ramp.target() - preview_gain_target).abs() > 1e-6 {
                    ramp.set_target(preview_gain_target, ms_to_frames(20.0, out_sample_rate));
                }
            }
        }

        match mixer.sfx_ramp {
            None => {
                mixer.sfx_ramp = Some(crate::dsp::Ramp::new(sfx_gain_target));
            }
            Some(ref mut ramp) => {
                if (ramp.target() - sfx_gain_target).abs() > 1e-6 {
                    ramp.set_target(sfx_gain_target, ms_to_frames(20.0, out_sample_rate));
                }
            }
        }

        // Retry any pending garbage from previous callbacks
        if !mixer.pending_garbage.is_empty() {
            let mut remaining = Vec::new();
            for item in mixer.pending_garbage.drain(..) {
                if let Err(item) = crate::rt_drop::try_drop(item) {
                    remaining.push(item);
                }
            }
            mixer.pending_garbage = remaining;
        }

        // 1. Sync attached session with mixer.music.current_session
        let attached = self.song_session.lock().clone();
        let is_same = match (&mixer.music.current_session, &attached) {
            (Some(curr), Some(att)) => Arc::ptr_eq(curr, att),
            (None, None) => true,
            _ => false,
        };
        if !is_same {
            match attached {
                None => {
                    // Session was detached
                    mixer.music.vocal_ramp = None;
                    if let StarveState::Held {
                        held_pos,
                        held_frames,
                    } = mixer.music.starve_state
                    {
                        if held_frames > 0 {
                            if let Some(ref outgoing) = mixer.music.current_session {
                                let held_ms =
                                    (held_frames as f64 / out_sample_rate as f64) * 1000.0;
                                let pos_ms = held_pos / outgoing.sample_rate as f64 * 1000.0;
                                tracing::warn!(
                                    "Audio playback stall at {:.1} ms: decoder underrun held for {:.1} ms",
                                    pos_ms,
                                    held_ms
                                );
                            }
                        }
                    }
                    mixer.music.starve_state = StarveState::Idle;
                    mixer.music.starve_ramp = crate::dsp::Ramp::new(1.0);

                    // Any transitions following playhead switch to independent since playhead will stop.
                    // They keep the playhead gain they had, which no longer applies to them.
                    let cur_pos = mixer.music.pos;
                    let playhead_gain = mixer.music.current_gain();
                    for trans in &mut mixer.music.transitions {
                        if let OutgoingPosition::FollowsPlayhead = trans.position {
                            trans.position = OutgoingPosition::Independent(cur_pos);
                            trans.scale(playhead_gain);
                        }
                    }

                    let in_factor = if let Some(ref r) = mixer.music.incoming_key_ramp {
                        (r.value() * std::f32::consts::FRAC_PI_2).sin()
                    } else {
                        1.0
                    };
                    let actual_gain = mixer.music.current_gain() * in_factor;

                    if actual_gain <= 1e-6 {
                        let old_sess = mixer.music.current_session.take();
                        if let Some(s) = old_sess {
                            if let Err(item) =
                                crate::rt_drop::try_drop(crate::rt_drop::Garbage::Session(s))
                            {
                                mixer.pending_garbage.push(item);
                            }
                        }
                    } else {
                        let outgoing = mixer.music.current_session.as_ref().unwrap();
                        let vocal_gain =
                            f32::from_bits(outgoing.vocal_gain.load(Ordering::Relaxed));
                        let mut outgoing_ramp = crate::dsp::Ramp::new(actual_gain);
                        outgoing_ramp.set_target(0.0, ms_to_frames(15.0, out_sample_rate));
                        let source = OutgoingSource {
                            session: Some(Arc::clone(outgoing)),
                            ramp: outgoing_ramp,
                            is_equal_power: false,
                            complement: false,
                            initial_gain: actual_gain,
                            position: OutgoingPosition::Independent(cur_pos),
                            vocal_gain,
                        };
                        mixer.push_music_transition(source, out_sample_rate);
                        let old_sess = mixer.music.current_session.take();
                        if let Some(s) = old_sess {
                            if let Err(item) =
                                crate::rt_drop::try_drop(crate::rt_drop::Garbage::Session(s))
                            {
                                mixer.pending_garbage.push(item);
                            }
                        }
                    }
                    mixer.music.incoming_key_ramp = None;
                    mixer.music.transport_ramp.set_target(0.0, 0);
                    mixer.music.is_fading_out_to_pause = false;
                }
                Some(incoming) => {
                    if mixer.music.current_session.is_none() {
                        // Newly attached session
                        mixer.music.vocal_ramp = None;
                        mixer.music.current_session = Some(Arc::clone(&incoming));
                        mixer.music.pos = *incoming.read_pos.lock();
                        mixer.music.seek_state = SeekState::Idle;
                        mixer.music.seek_ramp = crate::dsp::Ramp::new(1.0);
                        mixer.music.starve_state = StarveState::Idle;
                        mixer.music.starve_ramp = crate::dsp::Ramp::new(1.0);
                        mixer.music.incoming_key_ramp = None;
                        mixer.music.is_fading_out_to_pause = false;
                        if incoming.is_playing.load(Ordering::Relaxed) {
                            mixer.music.transport_ramp = crate::dsp::Ramp::new(0.0);
                            mixer
                                .music
                                .transport_ramp
                                .set_target(1.0, ms_to_frames(15.0, out_sample_rate));
                        } else {
                            mixer.music.transport_ramp = crate::dsp::Ramp::new(0.0);
                        }
                    } else {
                        // Session switched: check if key change or song switch
                        let is_key_change =
                            mixer.music.current_session.as_ref().is_some_and(|curr| {
                                Arc::ptr_eq(&curr.read_pos, &incoming.read_pos)
                            });
                        if is_key_change {
                            let is_paused = mixer
                                .music
                                .current_session
                                .as_ref()
                                .is_none_or(|curr| !curr.is_playing.load(Ordering::Relaxed))
                                || mixer.music.is_silent();

                            if is_paused {
                                // When paused, swap without a crossfade; the resume fade-in covers it.
                                let old_sess =
                                    mixer.music.current_session.replace(Arc::clone(&incoming));
                                if let Some(s) = old_sess {
                                    if let Err(item) = crate::rt_drop::try_drop(
                                        crate::rt_drop::Garbage::Session(s),
                                    ) {
                                        mixer.pending_garbage.push(item);
                                    }
                                }
                                mixer.music.incoming_key_ramp = None;
                            } else {
                                // Key change while playing: 100 ms equal-power crossfade at same playhead
                                let in_factor = if let Some(ref r) = mixer.music.incoming_key_ramp {
                                    (r.value() * std::f32::consts::FRAC_PI_2).sin()
                                } else {
                                    1.0
                                };
                                // Only the key's own crossfade level: as it follows the playhead,
                                // the playhead's gain is applied to it per frame.
                                let actual_gain = in_factor;

                                let (ramp, is_equal_power) = if (in_factor - 1.0).abs() < 1e-4 {
                                    let mut r = crate::dsp::Ramp::new(0.0);
                                    r.set_target(1.0, ms_to_frames(100.0, out_sample_rate));
                                    (r, true)
                                } else {
                                    let mut r = crate::dsp::Ramp::new(actual_gain);
                                    r.set_target(0.0, ms_to_frames(100.0, out_sample_rate));
                                    (r, false)
                                };

                                let outgoing = mixer.music.current_session.as_ref().unwrap();
                                let vocal_gain =
                                    f32::from_bits(outgoing.vocal_gain.load(Ordering::Relaxed));
                                let source = OutgoingSource {
                                    session: Some(Arc::clone(outgoing)),
                                    ramp,
                                    is_equal_power,
                                    complement: false,
                                    initial_gain: actual_gain,
                                    position: OutgoingPosition::FollowsPlayhead,
                                    vocal_gain,
                                };
                                mixer.push_music_transition(source, out_sample_rate);

                                let old_sess =
                                    mixer.music.current_session.replace(Arc::clone(&incoming));
                                if let Some(s) = old_sess {
                                    if let Err(item) = crate::rt_drop::try_drop(
                                        crate::rt_drop::Garbage::Session(s),
                                    ) {
                                        mixer.pending_garbage.push(item);
                                    }
                                }

                                let mut crossfade_ramp = crate::dsp::Ramp::new(0.0);
                                crossfade_ramp
                                    .set_target(1.0, ms_to_frames(100.0, out_sample_rate));
                                mixer.music.incoming_key_ramp = Some(crossfade_ramp);
                            }
                        } else {
                            // Song switch: outgoing fades out over 15 ms, incoming fades in over 15 ms
                            mixer.music.vocal_ramp = None;
                            if let StarveState::Held {
                                held_pos,
                                held_frames,
                            } = mixer.music.starve_state
                            {
                                if held_frames > 0 {
                                    if let Some(ref outgoing) = mixer.music.current_session {
                                        let held_ms =
                                            (held_frames as f64 / out_sample_rate as f64) * 1000.0;
                                        let pos_ms =
                                            held_pos / outgoing.sample_rate as f64 * 1000.0;
                                        tracing::warn!(
                                            "Audio playback stall at {:.1} ms: decoder underrun held for {:.1} ms",
                                            pos_ms,
                                            held_ms
                                        );
                                    }
                                }
                            }
                            mixer.music.starve_state = StarveState::Idle;
                            mixer.music.starve_ramp = crate::dsp::Ramp::new(1.0);

                            // Any transitions following old playhead switch to independent, keeping the
                            // playhead gain they had.
                            let old_pos = mixer.music.pos;
                            let playhead_gain = mixer.music.current_gain();
                            for trans in &mut mixer.music.transitions {
                                if let OutgoingPosition::FollowsPlayhead = trans.position {
                                    trans.position = OutgoingPosition::Independent(old_pos);
                                    trans.scale(playhead_gain);
                                }
                            }

                            let in_factor = if let Some(ref r) = mixer.music.incoming_key_ramp {
                                (r.value() * std::f32::consts::FRAC_PI_2).sin()
                            } else {
                                1.0
                            };
                            let actual_gain = mixer.music.current_gain() * in_factor;

                            let outgoing = mixer.music.current_session.as_ref().unwrap();
                            let vocal_gain =
                                f32::from_bits(outgoing.vocal_gain.load(Ordering::Relaxed));
                            let mut outgoing_ramp = crate::dsp::Ramp::new(actual_gain);
                            outgoing_ramp.set_target(0.0, ms_to_frames(15.0, out_sample_rate));
                            let source = OutgoingSource {
                                session: Some(Arc::clone(outgoing)),
                                ramp: outgoing_ramp,
                                is_equal_power: false,
                                complement: false,
                                initial_gain: actual_gain,
                                position: OutgoingPosition::Independent(old_pos),
                                vocal_gain,
                            };
                            mixer.push_music_transition(source, out_sample_rate);

                            let old_sess =
                                mixer.music.current_session.replace(Arc::clone(&incoming));
                            if let Some(s) = old_sess {
                                if let Err(item) =
                                    crate::rt_drop::try_drop(crate::rt_drop::Garbage::Session(s))
                                {
                                    mixer.pending_garbage.push(item);
                                }
                            }

                            mixer.music.pos = *incoming.read_pos.lock();
                            mixer.music.is_fading_out_to_pause = false;
                            mixer.music.seek_state = SeekState::Idle;
                            mixer.music.seek_ramp = crate::dsp::Ramp::new(1.0);
                            mixer.music.incoming_key_ramp = None;
                            mixer.music.transport_ramp = crate::dsp::Ramp::new(0.0);
                            if incoming.is_playing.load(Ordering::Relaxed) {
                                mixer
                                    .music
                                    .transport_ramp
                                    .set_target(1.0, ms_to_frames(15.0, out_sample_rate));
                            }
                        }
                    }
                }
            }
        }

        if let Some(ref s) = mixer.music.current_session {
            let vocal_target = f32::from_bits(s.vocal_gain.load(Ordering::Relaxed));
            match mixer.music.vocal_ramp {
                None => {
                    mixer.music.vocal_ramp = Some(crate::dsp::Ramp::new(vocal_target));
                }
                Some(ref mut ramp) => {
                    if (ramp.target() - vocal_target).abs() > 1e-6 {
                        ramp.set_target(vocal_target, ms_to_frames(20.0, out_sample_rate));
                    }
                }
            }
        }

        // 2. Play / Pause state handling
        if let Some(ref session) = mixer.music.current_session {
            let is_playing = session.is_playing.load(Ordering::Relaxed);
            if is_playing {
                if mixer.music.is_fading_out_to_pause {
                    mixer.music.is_fading_out_to_pause = false;
                    mixer
                        .music
                        .transport_ramp
                        .set_target(1.0, ms_to_frames(15.0, out_sample_rate));
                } else if mixer.music.transport_ramp.value() < 1.0
                    && mixer.music.transport_ramp.target() < 1.0
                {
                    mixer
                        .music
                        .transport_ramp
                        .set_target(1.0, ms_to_frames(15.0, out_sample_rate));
                }
            } else if !mixer.music.is_fading_out_to_pause
                && mixer.music.transport_ramp.value() > 0.0
            {
                // Pause requested: fade out over 15 ms, still advancing playhead
                mixer.music.is_fading_out_to_pause = true;
                mixer
                    .music
                    .transport_ramp
                    .set_target(0.0, ms_to_frames(15.0, out_sample_rate));
            }
        }

        // 3. Pending seek handling
        let pending = mixer
            .music
            .current_session
            .as_ref()
            .map(|s| s.pending_seek.load(Ordering::Acquire))
            .unwrap_or(-1);
        if pending >= 0 {
            let target_frame = pending as usize;
            if mixer.music.is_silent() {
                if let StarveState::Held {
                    held_pos,
                    held_frames,
                } = mixer.music.starve_state
                {
                    if held_frames > 0 {
                        let song_sr = mixer
                            .music
                            .current_session
                            .as_ref()
                            .map(|s| s.sample_rate)
                            .unwrap_or(out_sample_rate);
                        let held_ms = (held_frames as f64 / out_sample_rate as f64) * 1000.0;
                        let pos_ms = held_pos / song_sr as f64 * 1000.0;
                        tracing::warn!(
                            "Audio playback stall at {:.1} ms: decoder underrun held for {:.1} ms",
                            pos_ms,
                            held_ms
                        );
                    }
                }
                mixer.music.starve_state = StarveState::Idle;
                mixer.music.starve_ramp = crate::dsp::Ramp::new(1.0);
                mixer.music.pos = target_frame as f64;
                mixer.music.live_seeked = true;
                if let Some(ref s) = mixer.music.current_session {
                    s.pending_seek.store(-1, Ordering::Release);
                }
                mixer.music.seek_state = SeekState::Idle;
                mixer.music.seek_ramp = crate::dsp::Ramp::new(1.0);
                mixer.music.start_live_wait(target_frame);
            } else {
                match mixer.music.seek_state {
                    SeekState::Idle => {
                        mixer.music.seek_state = SeekState::FadingOut { target_frame };
                        mixer.music.seek_ramp = crate::dsp::Ramp::new(1.0);
                        mixer
                            .music
                            .seek_ramp
                            .set_target(0.0, ms_to_frames(10.0, out_sample_rate));
                    }
                    SeekState::FadingOut {
                        target_frame: ref mut tf,
                    } => {
                        *tf = target_frame;
                    }
                    SeekState::FadingIn => {
                        mixer.music.seek_state = SeekState::FadingOut { target_frame };
                        mixer.music.seek_ramp = crate::dsp::Ramp::new(1.0);
                        mixer
                            .music
                            .seek_ramp
                            .set_target(0.0, ms_to_frames(10.0, out_sample_rate));
                    }
                }
            }
        }

        let buffer_start_pos = mixer
            .music
            .current_session
            .as_ref()
            .map(|_| mixer.music.pos);

        // 4. Prepare preview state
        {
            let mut preview_guard = self.preview_state.lock();
            if mixer.preview_buf.len() < num_frames * 2 {
                mixer.preview_buf.resize(num_frames * 2, 0.0);
            }
            preview_guard.render_block(out_sample_rate, &mut mixer.preview_buf[..num_frames * 2]);
        }

        // 4b. Sum the voice slots into the voice bus (muted while paused or output latency is too high)
        {
            let voice_target = if self.voice_muted.load(Ordering::Relaxed)
                || self.voice_paused.load(Ordering::Relaxed)
            {
                0.0
            } else {
                f32::from_bits(self.voice_gain.load(Ordering::Relaxed))
            };
            mixer
                .voice
                .render_block(out_sample_rate, num_frames, voice_target);
        }

        // 5. Prepare SFX state
        let mut sfx_guard = self.sfx_state.lock();

        // 6. Prepare calibration click state
        let mut calib_guard = self.calibration_click_state.lock();
        if calib_guard.active_voice.is_none() && !calib_guard.pending_requests.is_empty() {
            let req = calib_guard.pending_requests.remove(0);
            let buffer = generate_calibration_click(out_sample_rate, req.volume);
            calib_guard.active_voice = Some(CalibrationClickVoice {
                click_index: req.click_index,
                buffer,
                current_frame: 0,
                timestamp_sender: Some(req.timestamp_sender),
            });
        }

        // Live stems follow the playhead. Where the stems are not covered the full mix plays, and
        // back on the stems once the next 5 s is covered (see `live_should_play_mix`).
        // A seek into an unsplit part is waiting: it ends when the stems cover the next few seconds
        // there, or after the timeout (then the full mix plays on, below).
        if mixer.music.live_wait {
            let waited_frames = match mixer.music.starve_state {
                StarveState::Held { held_frames, .. } => held_frames,
                _ => 0,
            };
            let end = mixer.music.current_session.as_ref().and_then(|s| {
                let link = s.live.as_ref()?;
                let pos = mixer.music.pos.max(0.0) as usize;
                let covered = link
                    .stems
                    .coverage
                    .range_covered(pos, pos + s.sample_rate as usize * LIVE_WAIT_AHEAD_S);
                let timed_out =
                    waited_frames as f64 >= LIVE_WAIT_TIMEOUT_S * out_sample_rate as f64;
                if covered {
                    Some((pos, waited_frames, false))
                } else if timed_out {
                    Some((pos, waited_frames, true))
                } else {
                    None
                }
            });
            // No live link any more (the session was replaced): nothing to wait for.
            let orphaned = mixer
                .music
                .current_session
                .as_ref()
                .is_none_or(|s| s.live.is_none());
            if orphaned {
                mixer.music.live_wait = false;
            } else if let Some((pos, waited, timed_out)) = end {
                mixer.music.live_wait = false;
                mixer.music.just_waited = true;
                if let Some(link) = mixer
                    .music
                    .current_session
                    .as_ref()
                    .and_then(|s| s.live.as_ref())
                {
                    link.stems.waiting.store(false, Ordering::Release);
                }
                let pos_ms = pos as f64
                    / mixer
                        .music
                        .current_session
                        .as_ref()
                        .map_or(1.0, |s| s.sample_rate as f64)
                    * 1000.0;
                let waited_ms = waited as f64 / out_sample_rate as f64 * 1000.0;
                if timed_out {
                    tracing::warn!("Live stems: the split did not reach {pos_ms:.1} ms in {waited_ms:.0} ms; playing the full mix");
                } else {
                    tracing::info!("Live stems: the split reached {pos_ms:.1} ms after {waited_ms:.0} ms; playback goes on");
                }
            }
        }

        let live_switch = mixer.music.current_session.as_ref().and_then(|s| {
            let link = s.live.as_ref()?;
            if !s.is_playing.load(Ordering::Relaxed) {
                link.stems
                    .playhead_frame
                    .store(PLAYHEAD_NOT_PLAYING, Ordering::Release);
                return None;
            }
            let pos = mixer.music.pos.max(0.0) as usize;
            link.stems.playhead_frame.store(pos, Ordering::Release);
            let want_mix =
                live_should_play_mix(link.on_mix, pos, &link.stems.coverage, s.sample_rate);
            (want_mix != link.on_mix && !mixer.music.live_wait)
                .then(|| (Arc::clone(s), want_mix, pos))
        });

        if let Some((s, want_mix, pos)) = live_switch {
            if let Some(stems) = s.live.as_ref().map(|l| l.stems.clone()) {
                let (backing, vocals) = if want_mix {
                    (stems.fallback_mix.clone(), None)
                } else {
                    (stems.instrumental.clone(), Some(stems.vocals.clone()))
                };
                stems.playing_mix.store(want_mix, Ordering::Release);
                let next = Arc::new(s.with_live_source(
                    backing,
                    vocals,
                    Some(LiveLink {
                        stems,
                        on_mix: want_mix,
                    }),
                ));
                let pos_ms = (pos as f64 / s.sample_rate as f64) * 1000.0;
                tracing::info!(
                    "Live stems: now playing the {} at {:.1} ms",
                    if want_mix {
                        "full mix (stems not split there yet)"
                    } else {
                        "stems"
                    },
                    pos_ms
                );
                let seeked = std::mem::take(&mut mixer.music.live_seeked);
                if seeked {
                    // A seek has already faded the playhead; switch now, with a short fade-in only.
                    mixer.music.current_session = Some(Arc::clone(&next));
                    *self.song_session.lock() = Some(Arc::clone(&next));
                    let mut ramp = crate::dsp::Ramp::new(0.0);
                    ramp.set_target(1.0, ms_to_frames(15.0, out_sample_rate));
                    mixer.music.incoming_key_ramp = Some(ramp);
                } else {
                    // 50 ms equal-power crossfade at the playhead.
                    let fade_frames = ms_to_frames(50.0, out_sample_rate);
                    // The fade's progress runs 0 to 1, as for a key change (the weight is derived from it).
                    let mut outgoing_ramp = crate::dsp::Ramp::new(0.0);
                    outgoing_ramp.set_target(1.0, fade_frames);
                    let v_gain = f32::from_bits(s.vocal_gain.load(Ordering::Relaxed));
                    let outgoing = OutgoingSource {
                        session: Some(Arc::clone(&s)),
                        ramp: outgoing_ramp,
                        is_equal_power: true,
                        complement: true,
                        initial_gain: 1.0,
                        position: OutgoingPosition::FollowsPlayhead,
                        vocal_gain: v_gain,
                    };
                    mixer.push_music_transition(outgoing, out_sample_rate);
                    mixer.music.current_session = Some(Arc::clone(&next));
                    *self.song_session.lock() = Some(Arc::clone(&next));
                    let mut ramp = crate::dsp::Ramp::new(0.0);
                    ramp.set_target(1.0, fade_frames);
                    mixer.music.incoming_key_ramp = Some(ramp);
                }
            }
        }

        // Take stream locks ONCE per buffer for active music session
        let is_session_active = mixer.music.current_session.as_ref().is_some_and(|s| {
            s.is_playing.load(Ordering::Relaxed)
                || mixer.music.is_fading_out_to_pause
                || mixer.music.transport_ramp.value() > 0.0
        });

        let cur_session_arc = if is_session_active {
            mixer.music.current_session.clone()
        } else {
            None
        };

        let cur_locks = cur_session_arc.as_ref().map(|s| {
            let b_lock = s.backing.samples.read();
            let b_frames = s.backing.decoded_frames.load(Ordering::Relaxed);
            let v_guard = s
                .vocals
                .as_ref()
                .map(|v| (v.samples.read(), v.decoded_frames.load(Ordering::Relaxed)));
            let step = s.sample_rate as f64 / out_sample_rate as f64;
            (b_lock, b_frames, v_guard, step)
        });

        // Take stream locks ONCE per buffer for outgoing transitions. Fixed arrays, indexed like
        // `transitions`: a Vec here allocated on every buffer of a crossfade.
        debug_assert!(mixer.music.transitions.len() <= MAX_OUTGOING);
        let outgoing_sessions: [Option<Arc<SongSession>>; MAX_OUTGOING] =
            std::array::from_fn(|i| {
                mixer
                    .music
                    .transitions
                    .get(i)
                    .and_then(|t| t.session.clone())
            });

        let outgoing_locks: [Option<_>; MAX_OUTGOING] = std::array::from_fn(|i| {
            outgoing_sessions[i].as_ref().map(|s| {
                let b_lock = s.backing.samples.read();
                let b_frames = s.backing.decoded_frames.load(Ordering::Relaxed);
                let v_guard = s
                    .vocals
                    .as_ref()
                    .map(|v| (v.samples.read(), v.decoded_frames.load(Ordering::Relaxed)));
                let step = s.sample_rate as f64 / out_sample_rate as f64;
                (b_lock, b_frames, v_guard, step)
            })
        });

        // Each song plays at its own loudness gain, an outgoing one at its own too, so a crossfade
        // between two songs moves from one level to the other.
        let cur_song_gain = cur_session_arc
            .as_ref()
            .map_or(crate::loudness::UNMEASURED_SONG_GAIN, |s| s.gain);
        let outgoing_gains: [f32; MAX_OUTGOING] = std::array::from_fn(|i| {
            outgoing_sessions[i]
                .as_ref()
                .map_or(crate::loudness::UNMEASURED_SONG_GAIN, |s| s.gain)
        });

        // Debug only: the simulated room hears the mix before master gain, so muted runs still have a song.
        #[cfg(debug_assertions)]
        let mut room_tap = [0.0f32; 512];
        #[cfg(debug_assertions)]
        let mut room_tap_len = 0usize;

        for i in 0..num_frames {
            // --- A. Music Bus ---
            let t_gain = mixer.music.transport_ramp.next();
            if mixer.music.is_fading_out_to_pause
                && mixer.music.transport_ramp.is_settled()
                && t_gain == 0.0
            {
                mixer.music.is_fading_out_to_pause = false;
            }

            let seek_gain = match mixer.music.seek_state {
                SeekState::Idle => 1.0,
                SeekState::FadingOut { target_frame } => {
                    let g = mixer.music.seek_ramp.next();
                    if mixer.music.seek_ramp.is_settled() && g == 0.0 {
                        if let StarveState::Held {
                            held_pos,
                            held_frames,
                        } = mixer.music.starve_state
                        {
                            if held_frames > 0 {
                                let song_sr = cur_session_arc
                                    .as_ref()
                                    .map(|s| s.sample_rate)
                                    .unwrap_or(out_sample_rate);
                                let held_ms =
                                    (held_frames as f64 / out_sample_rate as f64) * 1000.0;
                                let pos_ms = held_pos / song_sr as f64 * 1000.0;
                                tracing::warn!(
                                    "Audio playback stall at {:.1} ms: decoder underrun held for {:.1} ms",
                                    pos_ms,
                                    held_ms
                                );
                            }
                        }
                        mixer.music.starve_state = StarveState::Idle;
                        mixer.music.starve_ramp = crate::dsp::Ramp::new(1.0);

                        mixer.music.pos = target_frame as f64;
                        mixer.music.live_seeked = true;
                        if let Some(ref s) = mixer.music.current_session {
                            s.pending_seek.store(-1, Ordering::Release);
                        }
                        mixer
                            .music
                            .seek_ramp
                            .set_target(1.0, ms_to_frames(10.0, out_sample_rate));
                        mixer.music.seek_state = SeekState::FadingIn;
                        mixer.music.start_live_wait(target_frame);
                    }
                    g
                }
                SeekState::FadingIn => {
                    let g = mixer.music.seek_ramp.next();
                    if mixer.music.seek_ramp.is_settled() && g == 1.0 {
                        mixer.music.seek_state = SeekState::Idle;
                    }
                    g
                }
            };

            let starve_gain = if let Some(ref s) = cur_session_arc {
                let song_sr = s.sample_rate;
                let fade_frames_song = ms_to_frames(10.0, song_sr);
                let starve_threshold = (fade_frames_song + 64) as f64;
                let resume_threshold = ms_to_frames(100.0, song_sr) as f64;

                let b_finished = s.backing_done();
                let b_decoded = s.backing.decoded_frames.load(Ordering::Relaxed) as f64;

                let (v_finished, v_decoded) = match s.vocals {
                    Some(ref v) => (
                        s.live.is_some() || v.is_finished.load(Ordering::Relaxed),
                        v.decoded_frames.load(Ordering::Relaxed) as f64,
                    ),
                    None => (true, f64::MAX),
                };

                let is_starved = (!b_finished && (mixer.music.pos + starve_threshold >= b_decoded))
                    || (!v_finished && (mixer.music.pos + starve_threshold >= v_decoded));

                let can_resume = (b_finished || b_decoded >= mixer.music.pos + resume_threshold)
                    && (v_finished || v_decoded >= mixer.music.pos + resume_threshold)
                    && !mixer.music.live_wait;

                match mixer.music.starve_state {
                    StarveState::Idle => {
                        if is_starved
                            && (s.is_playing.load(Ordering::Relaxed)
                                || mixer.music.transport_ramp.value() > 0.0)
                        {
                            mixer
                                .music
                                .starve_ramp
                                .set_target(0.0, ms_to_frames(10.0, out_sample_rate));
                            mixer.music.starve_state = StarveState::FadingOut;
                        }
                        mixer.music.starve_ramp.next()
                    }
                    StarveState::FadingOut => {
                        if can_resume {
                            mixer
                                .music
                                .starve_ramp
                                .set_target(1.0, ms_to_frames(10.0, out_sample_rate));
                            mixer.music.starve_state = StarveState::FadingIn;
                            mixer.music.starve_ramp.next()
                        } else {
                            let g = mixer.music.starve_ramp.next();
                            if mixer.music.starve_ramp.is_settled() && g == 0.0 {
                                mixer.music.starve_state = StarveState::Held {
                                    held_pos: mixer.music.pos,
                                    held_frames: 0,
                                };
                            }
                            g
                        }
                    }
                    StarveState::Held {
                        held_pos,
                        ref mut held_frames,
                    } => {
                        if can_resume {
                            let held_ms = (*held_frames as f64 / out_sample_rate as f64) * 1000.0;
                            let pos_ms = held_pos / song_sr as f64 * 1000.0;
                            if !std::mem::take(&mut mixer.music.just_waited) {
                                tracing::warn!(
                                    "Audio playback stall at {:.1} ms: decoder underrun held for {:.1} ms",
                                    pos_ms,
                                    held_ms
                                );
                            }
                            mixer
                                .music
                                .starve_ramp
                                .set_target(1.0, ms_to_frames(10.0, out_sample_rate));
                            mixer.music.starve_state = StarveState::FadingIn;
                            mixer.music.starve_ramp.next()
                        } else {
                            *held_frames += 1;
                            mixer.music.pos = held_pos;
                            0.0
                        }
                    }
                    StarveState::FadingIn => {
                        if is_starved {
                            mixer
                                .music
                                .starve_ramp
                                .set_target(0.0, ms_to_frames(10.0, out_sample_rate));
                            mixer.music.starve_state = StarveState::FadingOut;
                        } else if mixer.music.starve_ramp.is_settled()
                            && mixer.music.starve_ramp.value() == 1.0
                        {
                            mixer.music.starve_state = StarveState::Idle;
                        }
                        mixer.music.starve_ramp.next()
                    }
                }
            } else {
                1.0
            };

            let cur_music_gain = mixer.music_ramp.as_mut().unwrap().next();
            let cur_vocal_gain = mixer
                .music
                .vocal_ramp
                .as_mut()
                .map(|r| r.next())
                .unwrap_or(1.0);

            let is_held = matches!(mixer.music.starve_state, StarveState::Held { .. });
            let cur_pos = mixer.music.pos;
            let (cur_l, cur_r) = if let Some((ref b_lock, b_frames, ref v_guard, step)) = cur_locks
            {
                let v_info = v_guard.as_ref().map(|(vl, vf)| (&**vl as &[f32], *vf));
                let idx0 = cur_pos.floor() as usize;
                let frame = if is_held {
                    (0.0, 0.0)
                } else {
                    sample_stream_locked(b_lock, b_frames, v_info, cur_vocal_gain, cur_pos)
                };
                if !is_held {
                    if idx0 < b_frames {
                        mixer.music.pos += step;
                    } else if cur_session_arc.as_ref().is_some_and(|s| s.backing_done()) {
                        mixer.music.pos = mixer.music.pos.min(b_frames as f64);
                        if let Some(ref s) = cur_session_arc {
                            s.is_finished.store(true, Ordering::SeqCst);
                        }
                    }
                }
                frame
            } else {
                (0.0, 0.0)
            };

            let key_in_gain = if let Some(ref mut ramp) = mixer.music.incoming_key_ramp {
                let t = ramp.next();
                let g = (t * std::f32::consts::FRAC_PI_2).sin();
                if ramp.is_settled() && ramp.value() >= 1.0 {
                    mixer.music.incoming_key_ramp = None;
                }
                g
            } else {
                1.0
            };

            let cur_bus_l =
                cur_l * (t_gain * seek_gain * starve_gain * key_in_gain * cur_song_gain);
            let cur_bus_r =
                cur_r * (t_gain * seek_gain * starve_gain * key_in_gain * cur_song_gain);

            let mut trans_l = 0.0f32;
            let mut trans_r = 0.0f32;
            // A key change's outgoing key plays at the same playhead, so it shares the playhead's
            // pause, seek and stall fades: without them a seek during the crossfade jumped it.
            let playhead_gain = t_gain * seek_gain * starve_gain;
            for (idx, trans) in mixer.music.transitions.iter_mut().enumerate() {
                if let Some(Some(lock)) = outgoing_locks.get(idx) {
                    let (ref b_lock, b_frames, ref v_guard, step) = *lock;
                    let v_info = v_guard.as_ref().map(|(vl, vf)| (&**vl as &[f32], *vf));
                    let v_gain = if matches!(trans.position, OutgoingPosition::FollowsPlayhead) {
                        cur_vocal_gain
                    } else {
                        trans.vocal_gain
                    };
                    let out_pos = match trans.position {
                        OutgoingPosition::FollowsPlayhead => cur_pos,
                        OutgoingPosition::Independent(pos) => pos,
                    };
                    let (raw_l, raw_r) =
                        sample_stream_locked(b_lock, b_frames, v_info, v_gain, out_pos);
                    if let OutgoingPosition::Independent(ref mut pos) = trans.position {
                        *pos += step;
                    }
                    let mut out_gain = trans.next_gain();
                    if matches!(trans.position, OutgoingPosition::FollowsPlayhead) {
                        out_gain *= playhead_gain;
                    }
                    out_gain *= outgoing_gains[idx];
                    trans_l += raw_l * out_gain;
                    trans_r += raw_r * out_gain;
                }
            }

            let music_l = (cur_bus_l + trans_l) * cur_music_gain;
            let music_r = (cur_bus_r + trans_r) * cur_music_gain;

            // --- B. Preview Bus ---
            let cur_preview_gain = mixer.preview_ramp.as_mut().unwrap().next();
            // Previews are music too: the music volume turns them down along with songs. Each
            // preview slot has applied its song's loudness gain already.
            let prev_l = mixer.preview_buf[i * 2] * cur_preview_gain * cur_music_gain;
            let prev_r = mixer.preview_buf[i * 2 + 1] * cur_preview_gain * cur_music_gain;

            // --- C. SFX Bus ---
            let cur_sfx_gain = mixer.sfx_ramp.as_mut().unwrap().next();
            let (sfx_raw_l, sfx_raw_r) = if cur_sfx_gain <= 0.0 {
                (0.0, 0.0)
            } else {
                sfx_guard.render_frame()
            };
            let sfx_l = sfx_raw_l * cur_sfx_gain;
            let sfx_r = sfx_raw_r * cur_sfx_gain;

            // --- C.2 Calibration Click Bus ---
            let (cal_l, cal_r) = if let Some(ref mut voice) = calib_guard.active_voice {
                let total_frames = voice.buffer.len() / 2;
                if voice.current_frame == 0 {
                    let out_ts = callback_at
                        + latency.unwrap_or_default()
                        + std::time::Duration::from_secs_f64(
                            (i as f64 + lookahead_frames as f64) / out_sample_rate as f64,
                        );
                    if let Some(sender) = voice.timestamp_sender.take() {
                        let _ = sender.send(out_ts);
                    }
                    crate::input::broadcast_fake_replay_click(voice.click_index, out_ts);
                }
                if voice.current_frame < total_frames {
                    let l = voice.buffer[voice.current_frame * 2];
                    let r = voice.buffer[voice.current_frame * 2 + 1];
                    voice.current_frame += 1;
                    (l, r)
                } else {
                    (0.0, 0.0)
                }
            } else {
                (0.0, 0.0)
            };

            // --- D. Master Bus + Limiter ---
            // --- D. Voice Bus (already at its gain, see render_block) ---
            let voice_l = mixer.voice.mix[i * 2];
            let voice_r = mixer.voice.mix[i * 2 + 1];

            let cur_master_gain = mixer.master_ramp.as_mut().unwrap().next();
            let mix_l = (music_l + prev_l + sfx_l + cal_l + voice_l) * cur_master_gain;
            let mix_r = (music_r + prev_r + sfx_r + cal_r + voice_r) * cur_master_gain;

            #[cfg(debug_assertions)]
            {
                let pre_l = (music_l + prev_l + sfx_l + cal_l + voice_l).clamp(-1.0, 1.0);
                let pre_r = (music_r + prev_r + sfx_r + cal_r + voice_r).clamp(-1.0, 1.0);
                room_tap[room_tap_len] = pre_l;
                room_tap[room_tap_len + 1] = pre_r;
                room_tap_len += 2;
                if room_tap_len == room_tap.len() {
                    crate::sim_room::push_song_output(&room_tap, 2, out_sample_rate);
                    room_tap_len = 0;
                }
            }

            // Non-finite samples become silence before the limiter.
            let (out_l, out_r) = mixer.limiter.process_frame(
                crate::dsp::finite_or_zero(mix_l),
                crate::dsp::finite_or_zero(mix_r),
            );
            data[i * 2] = out_l;
            data[i * 2 + 1] = out_r;
        }

        #[cfg(debug_assertions)]
        if room_tap_len > 0 {
            crate::sim_room::push_song_output(&room_tap[..room_tap_len], 2, out_sample_rate);
        }

        crate::voice::protect::publish_output_level(&self.output_level, &data[..num_frames * 2]);

        // Release this buffer's own references first: otherwise, after `clean_finished_transitions`
        // hands a session to rt_drop, the last reference (and the song's audio) could be freed here.
        drop(outgoing_locks);
        drop(outgoing_sessions);
        mixer.clean_finished_transitions();

        if let Some(ref voice) = calib_guard.active_voice {
            if voice.current_frame >= voice.buffer.len() / 2 {
                calib_guard.active_voice = None;
            }
        }

        // Write back updated music position
        if let Some(ref session) = cur_session_arc {
            let b_frames = session.backing.decoded_frames.load(Ordering::Relaxed);
            let b_finished = session.backing_done();
            if b_finished && mixer.music.pos >= b_frames as f64 {
                mixer.music.pos = b_frames as f64;
                session.is_finished.store(true, Ordering::SeqCst);
            }
            *session.read_pos.lock() = mixer.music.pos;
            let pending = session.pending_seek.load(Ordering::Acquire);
            if pending < 0 && mixer.music.seek_state == SeekState::Idle {
                session
                    .current_frame
                    .store(mixer.music.pos.round() as usize, Ordering::Relaxed);
            }
            if let Some(start) = buffer_start_pos {
                *session.heard.lock() = HeardAnchor {
                    start_ms: start / session.sample_rate as f64 * 1000.0,
                    at: Some(callback_at),
                    latency_ms: latency.map_or(0.0, |l| l.as_secs_f64() * 1000.0) + lookahead_ms,
                };
            }
        }

        // Master output tap for debug checks
        #[cfg(debug_assertions)]
        self.output_ring.lock().push(data, out_sample_rate);
    }
}

/// True when the app runs muted: `ENCORE_MUTE=1`, `--mute` or `--no-audio`.
pub fn muted_by_environment() -> bool {
    std::env::var("ENCORE_MUTE")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
        || std::env::args().any(|a| a == "--no-audio" || a == "--mute")
}

const NULL_OUTPUT_NAME: &str = "Muted (no output device)";
const NULL_OUTPUT_RATE: u32 = 48_000;

/// Stands in for the output device while muted: renders in 10 ms blocks on a timer and drops the
/// result, so the playback clock, UI sounds and previews behave as with a device.
struct NullOutput {
    running: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl NullOutput {
    fn start(inner: Arc<EngineInner>) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let keep_going = Arc::clone(&running);
        inner
            .output_sample_rate
            .store(NULL_OUTPUT_RATE, Ordering::Relaxed);
        inner.reload_ui_sounds_for_rate(NULL_OUTPUT_RATE);
        let thread = std::thread::Builder::new()
            .name("null-audio-output".to_string())
            .spawn(move || {
                let block_frames = NULL_OUTPUT_RATE as usize / 100;
                let block = std::time::Duration::from_millis(10);
                let mut buf = vec![0.0f32; block_frames * 2];
                let mut next = std::time::Instant::now();
                while keep_going.load(Ordering::Relaxed) {
                    inner.render_at(&mut buf, Some(std::time::Duration::ZERO));
                    next += block;
                    let now = std::time::Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else if now - next > block * 10 {
                        // Fell far behind (machine asleep, debugger): don't race to catch up.
                        next = now;
                    }
                }
            })
            .expect("Failed to spawn null audio output thread");
        Self { running, thread }
    }

    fn stop(self) {
        self.running.store(false, Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

pub struct AudioEngine {
    inner: Arc<EngineInner>,
    _worker: parking_lot::Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.inner.running.store(false, Ordering::SeqCst);
        self.inner.worker_wake.notify_all();
        if let Some(h) = self._worker.lock().take() {
            let _ = h.join();
        }
    }
}

impl AudioEngine {
    pub fn new_offline(output_sample_rate: u32, app_data_dir: Option<&Path>) -> Arc<Self> {
        crate::rt_drop::init();
        let is_muted = muted_by_environment();
        let initial_master_gain: f32 = if is_muted { 0.0 } else { 1.0 };
        let ui_sounds = UiSoundBuffers::load(output_sample_rate, app_data_dir);

        let inner = Arc::new(EngineInner {
            running: AtomicBool::new(true),
            output_sample_rate: AtomicU32::new(output_sample_rate),
            master_gain: AtomicU32::new(initial_master_gain.to_bits()),
            music_gain: AtomicU32::new(1.0f32.to_bits()),
            preview_gain: AtomicU32::new(0.35f32.to_bits()),
            sfx_gain: AtomicU32::new(0.4f32.to_bits()),
            sfx_muted: AtomicBool::new(false),
            silenced: AtomicBool::new(false),
            current_device_id: parking_lot::Mutex::new(None),
            current_device_name: parking_lot::Mutex::new(Some("Offline Renderer".to_string())),
            need_reopen: AtomicBool::new(false),
            song_session: parking_lot::Mutex::new(None),
            mixer_state: parking_lot::Mutex::new(MixerState::new()),
            #[cfg(debug_assertions)]
            output_ring: parking_lot::Mutex::new(OutputRingBuffer::new(
                (output_sample_rate as usize * 10).max(48000 * 10),
                output_sample_rate,
            )),
            preview_state: parking_lot::Mutex::new(PreviewState::new()),
            preview_generation: AtomicU64::new(0),
            output_latency_ms: AtomicU64::new(0f64.to_bits()),
            voice_gain: AtomicU32::new(1.0f32.to_bits()),
            voice_muted: AtomicBool::new(false),
            voice_paused: AtomicBool::new(false),
            sfx_state: parking_lot::Mutex::new(SfxState::new_with_rate(output_sample_rate)),
            calibration_click_state: parking_lot::Mutex::new(CalibrationClickState::new()),
            ui_sounds: parking_lot::RwLock::new(ui_sounds),
            app_data_dir: app_data_dir.map(Path::to_path_buf),
            input_device_listener: parking_lot::Mutex::new(None),
            output_loss_simulated: AtomicBool::new(false),
            output_lost: AtomicBool::new(false),
            output_needs_fade_in: AtomicBool::new(false),
            output_state_listener: parking_lot::Mutex::new(None),
            worker_wake: parking_lot::Condvar::new(),
            worker_wake_mutex: parking_lot::Mutex::new(()),
            output_level: Arc::new(AtomicU32::new(0)),
        });

        Arc::new(Self {
            inner,
            _worker: parking_lot::Mutex::new(None),
        })
    }

    pub fn new(app_data_dir: Option<&Path>) -> Result<Arc<Self>> {
        crate::rt_drop::init();
        let is_muted = muted_by_environment();
        let initial_master_gain: f32 = if is_muted { 0.0 } else { 1.0 };

        // Muted (tests, the harness, --mute): open no output device at all. Opening and closing one
        // is audible on its own on many devices (Bluetooth, HDMI, USB DACs), even when it is fed
        // silence. A timer thread renders instead, so the playback clock still runs.
        let default_device = if is_muted {
            None
        } else {
            crate::host::AudioHost::open().default_output_device()
        };
        let (initial_device_id, initial_device_name, output_sample_rate) = if is_muted {
            (None, Some(NULL_OUTPUT_NAME.to_string()), NULL_OUTPUT_RATE)
        } else if let Some(ref dev) = default_device {
            let id = dev.id().ok().map(|i| i.to_string());
            let name = dev
                .description()
                .map(|d| d.name().to_string())
                .unwrap_or_else(|_| dev.to_string());
            let rate = dev
                .default_output_config()
                .map(|c| c.sample_rate())
                .unwrap_or(48000);
            (id, Some(name), rate)
        } else {
            (None, None, 48000)
        };

        let ui_sounds = UiSoundBuffers::load(output_sample_rate, app_data_dir);

        let inner = Arc::new(EngineInner {
            running: AtomicBool::new(true),
            output_sample_rate: AtomicU32::new(output_sample_rate),
            master_gain: AtomicU32::new(initial_master_gain.to_bits()),
            music_gain: AtomicU32::new(1.0f32.to_bits()),
            preview_gain: AtomicU32::new(0.35f32.to_bits()),
            sfx_gain: AtomicU32::new(0.4f32.to_bits()),
            sfx_muted: AtomicBool::new(false),
            silenced: AtomicBool::new(false),
            current_device_id: parking_lot::Mutex::new(initial_device_id),
            current_device_name: parking_lot::Mutex::new(initial_device_name),
            need_reopen: AtomicBool::new(false),
            song_session: parking_lot::Mutex::new(None),
            mixer_state: parking_lot::Mutex::new(MixerState::new()),
            #[cfg(debug_assertions)]
            output_ring: parking_lot::Mutex::new(OutputRingBuffer::new(
                (output_sample_rate as usize * 10).max(48000 * 10),
                output_sample_rate,
            )),
            preview_state: parking_lot::Mutex::new(PreviewState::new()),
            preview_generation: AtomicU64::new(0),
            output_latency_ms: AtomicU64::new(0f64.to_bits()),
            voice_gain: AtomicU32::new(1.0f32.to_bits()),
            voice_muted: AtomicBool::new(false),
            voice_paused: AtomicBool::new(false),
            sfx_state: parking_lot::Mutex::new(SfxState::new_with_rate(output_sample_rate)),
            calibration_click_state: parking_lot::Mutex::new(CalibrationClickState::new()),
            ui_sounds: parking_lot::RwLock::new(ui_sounds),
            app_data_dir: app_data_dir.map(Path::to_path_buf),
            input_device_listener: parking_lot::Mutex::new(None),
            output_loss_simulated: AtomicBool::new(false),
            output_lost: AtomicBool::new(false),
            output_needs_fade_in: AtomicBool::new(false),
            output_state_listener: parking_lot::Mutex::new(None),
            worker_wake: parking_lot::Condvar::new(),
            worker_wake_mutex: parking_lot::Mutex::new(()),
            output_level: Arc::new(AtomicU32::new(0)),
        });

        let inner_worker = Arc::clone(&inner);
        let worker_thread = std::thread::spawn(move || {
            let mut current_stream: Option<cpal::Stream> = None;
            let mut null_output: Option<NullOutput> = None;
            let mut last_input_scan = std::time::Instant::now();
            let mut last_input_sig = String::new();
            let mut input_scan_interval = std::time::Duration::from_millis(2000);

            while inner_worker.running.load(Ordering::Relaxed) {
                let simulated_loss = inner_worker.output_loss_simulated.load(Ordering::SeqCst);

                if is_muted {
                    let need_reopen = inner_worker.need_reopen.swap(false, Ordering::SeqCst);
                    let want = !simulated_loss;
                    if need_reopen || want != null_output.is_some() {
                        if let Some(old) = null_output.take() {
                            old.stop();
                        }
                        if want {
                            null_output = Some(NullOutput::start(Arc::clone(&inner_worker)));
                        }
                        inner_worker.report_output_state(want);
                    }
                    inner_worker.scan_input_devices(
                        &mut last_input_scan,
                        &mut last_input_sig,
                        &mut input_scan_interval,
                    );
                    let mut guard = inner_worker.worker_wake_mutex.lock();
                    inner_worker
                        .worker_wake
                        .wait_for(&mut guard, std::time::Duration::from_millis(500));
                    continue;
                }

                let host = crate::host::AudioHost::open();
                let def_dev_opt = if simulated_loss {
                    None
                } else {
                    host.default_output_device()
                };
                let def_dev_id = def_dev_opt
                    .as_ref()
                    .and_then(|d| d.id().ok())
                    .map(|i| i.to_string());

                let cur_id = inner_worker.current_device_id.lock().clone();
                let need_reopen = inner_worker.need_reopen.swap(false, Ordering::SeqCst);
                let device_changed = def_dev_id != cur_id;
                let rate = def_dev_opt.as_ref().and_then(crate::host::unreported_rate);
                let rate_changed = rate
                    .is_some_and(|r| r != inner_worker.output_sample_rate.load(Ordering::Relaxed));

                if current_stream.is_none() || need_reopen || device_changed || rate_changed {
                    if let Some(old) = current_stream.take() {
                        drop(old);
                    }

                    let mut opened = false;
                    if let Some(dev) = def_dev_opt {
                        let dev_id_str = dev.id().ok().map(|i| i.to_string());
                        let dev_name = dev
                            .description()
                            .map(|d| d.name().to_string())
                            .unwrap_or_else(|_| dev.to_string());

                        let config_res = dev.default_output_config();
                        if let Ok(def_cfg) = config_res {
                            let sample_rate = def_cfg.sample_rate();
                            inner_worker
                                .output_sample_rate
                                .store(sample_rate, Ordering::Relaxed);
                            inner_worker.reload_ui_sounds_for_rate(sample_rate);

                            inner_worker
                                .output_needs_fade_in
                                .store(true, Ordering::SeqCst);
                            let stream_res = build_output_stream(
                                &dev,
                                &inner_worker,
                                sample_rate,
                                def_cfg.buffer_size(),
                            );

                            match stream_res {
                                Ok(stream) => {
                                    if let Err(e) = stream.play() {
                                        tracing::warn!(
                                            "Failed to play output stream on {:?}: {}",
                                            dev_name,
                                            e
                                        );
                                    } else {
                                        tracing::info!(
                                            "AudioEngine output stream active on '{}' ({} Hz)",
                                            dev_name,
                                            sample_rate
                                        );
                                        current_stream = Some(stream);
                                        *inner_worker.current_device_id.lock() = dev_id_str;
                                        *inner_worker.current_device_name.lock() = Some(dev_name);
                                        opened = true;
                                    }
                                }
                                Err(e) => {
                                    tracing::warn!(
                                        "Failed to build output stream on {:?}: {}",
                                        dev_name,
                                        e
                                    );
                                }
                            }
                        }
                    }

                    if !opened {
                        *inner_worker.current_device_id.lock() = None;
                        *inner_worker.current_device_name.lock() = None;
                    }
                    inner_worker.report_output_state(opened);
                }

                inner_worker.scan_input_devices(
                    &mut last_input_scan,
                    &mut last_input_sig,
                    &mut input_scan_interval,
                );

                {
                    let mut guard = inner_worker.worker_wake_mutex.lock();
                    inner_worker
                        .worker_wake
                        .wait_for(&mut guard, std::time::Duration::from_millis(500));
                }
            }
            if let Some(n) = null_output.take() {
                n.stop();
            }
        });

        Ok(Arc::new(Self {
            inner,
            _worker: parking_lot::Mutex::new(Some(worker_thread)),
        }))
    }

    pub fn on_output_state_changed<F>(&self, callback: F)
    where
        F: Fn(AudioOutputStatus) + Send + Sync + 'static,
    {
        *self.inner.output_state_listener.lock() = Some(Box::new(callback));
    }

    pub fn simulate_output_loss(&self, simulated: bool) {
        self.inner
            .output_loss_simulated
            .store(simulated, Ordering::SeqCst);
        self.inner.need_reopen.store(true, Ordering::SeqCst);
        self.inner.worker_wake.notify_all();

        if self._worker.lock().is_none() {
            if simulated {
                if !self.inner.output_lost.swap(true, Ordering::SeqCst) {
                    let listener = self.inner.output_state_listener.lock();
                    if let Some(ref cb) = *listener {
                        cb(AudioOutputStatus::Lost);
                    }
                }
            } else if self.inner.output_lost.swap(false, Ordering::SeqCst) {
                let listener = self.inner.output_state_listener.lock();
                if let Some(ref cb) = *listener {
                    cb(AudioOutputStatus::Restored);
                }
            }
        }
    }

    pub fn is_output_lost(&self) -> bool {
        self.inner.output_lost.load(Ordering::SeqCst)
    }

    pub fn on_input_devices_changed<F>(&self, callback: F)
    where
        F: Fn(Vec<AudioDeviceInfo>) + Send + Sync + 'static,
    {
        *self.inner.input_device_listener.lock() = Some(Box::new(callback));
    }

    pub fn attach_song(&self, session: Arc<SongSession>) {
        crate::input::set_active_audio_clock(Some(session.clock()));
        *self.inner.song_session.lock() = Some(session);
    }

    pub fn detach_song(&self) {
        crate::input::set_active_audio_clock(None);
        *self.inner.song_session.lock() = None;
    }

    /// Puts a mic's ring into a free voice slot (the mic's samples are written at `mic_sample_rate`).
    /// Builds the slot (`DriftResampler`) outside `mixer_state`'s lock and drops any replaced ring
    /// after releasing the lock so the audio callback is never stalled. Returns the slot index, or
    /// `None` when all eight are in use.
    pub fn attach_voice(
        &self,
        ring: Arc<VoiceRing>,
        mic_sample_rate: u32,
        target_fill: usize,
    ) -> Option<usize> {
        let out_rate = self.inner.output_sample_rate.load(Ordering::Relaxed);
        let prepared = VoiceBus::prepare_slot(ring, mic_sample_rate, target_fill, out_rate);
        let res = self
            .inner
            .mixer_state
            .lock()
            .voice
            .attach_prepared(prepared);
        match res {
            Ok((slot, old_ring)) => {
                drop(old_ring);
                Some(slot)
            }
            Err(unused) => {
                drop(unused);
                None
            }
        }
    }

    /// Fades a voice slot out over 20 ms and frees it.
    pub fn detach_voice(&self, slot: usize) {
        let out_rate = self.inner.output_sample_rate.load(Ordering::Relaxed);
        self.inner.mixer_state.lock().voice.detach(slot, out_rate);
    }

    /// Sets the voice bus gain (the voice volume, already tapered to a gain).
    pub fn set_voice_gain(&self, gain: f32) {
        self.inner
            .voice_gain
            .store(gain.max(0.0).to_bits(), Ordering::Relaxed);
    }

    pub fn voice_gain(&self) -> f32 {
        f32::from_bits(self.inner.voice_gain.load(Ordering::Relaxed))
    }

    /// Mutes or unmutes the voice bus (fades over 20 ms). The app mutes it whenever no song or Preview
    /// is playing, including while Sing is paused.
    pub fn set_voice_paused(&self, paused: bool) {
        self.inner.voice_paused.store(paused, Ordering::Relaxed);
    }

    pub fn is_voice_paused(&self) -> bool {
        self.inner.voice_paused.load(Ordering::Relaxed)
    }

    /// The published output level (RMS per block), for the mics' near-voice check.
    pub fn output_level(&self) -> Arc<AtomicU32> {
        Arc::clone(&self.inner.output_level)
    }

    /// Reported output latency (backend latency + limiter lookahead) in ms.
    pub fn output_latency_ms(&self) -> f64 {
        f64::from_bits(self.inner.output_latency_ms.load(Ordering::Relaxed))
    }

    /// Name of the active output device, if any.
    pub fn output_device_name(&self) -> Option<String> {
        self.inner.current_device_name.lock().clone()
    }

    pub fn song_position_ms(&self) -> Option<f64> {
        self.inner
            .song_session
            .lock()
            .as_ref()
            .map(|s| s.get_position_ms())
    }

    /// Starts within milliseconds for a preview in the original key with no vocals, which streams
    /// from the start position. Anything else decodes the whole song first, so don't call this on
    /// the main thread. Does nothing if a later play or stop overtook it.
    pub fn preview_play(
        &self,
        audio_path: String,
        vocals_path: Option<String>,
        start_ms: Option<f64>,
        key_shift: Option<i32>,
        vocal_volume: Option<f32>,
    ) -> Result<()> {
        self.preview_play_with_gain(
            audio_path,
            vocals_path,
            start_ms,
            key_shift,
            vocal_volume,
            crate::loudness::UNMEASURED_SONG_GAIN,
        )
    }

    /// [`Self::preview_play`] for a song with a known loudness gain
    /// ([`crate::loudness::Loudness::song_gain`]), so the preview plays at the songs' level.
    pub fn preview_play_with_gain(
        &self,
        audio_path: String,
        vocals_path: Option<String>,
        start_ms: Option<f64>,
        key_shift: Option<i32>,
        vocal_volume: Option<f32>,
        gain: f32,
    ) -> Result<()> {
        self.play_reserved_preview_with_gain(
            self.reserve_preview(),
            audio_path,
            vocals_path,
            start_ms,
            key_shift,
            vocal_volume,
            gain,
        )
    }

    /// Reserve before fetching a remote sample so a newer play or stop supersedes it.
    pub fn reserve_preview(&self) -> u64 {
        self.inner.preview_generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn play_reserved_preview(
        &self,
        generation: u64,
        audio_path: String,
        vocals_path: Option<String>,
        start_ms: Option<f64>,
        key_shift: Option<i32>,
        vocal_volume: Option<f32>,
    ) -> Result<()> {
        self.play_reserved_preview_with_gain(
            generation,
            audio_path,
            vocals_path,
            start_ms,
            key_shift,
            vocal_volume,
            crate::loudness::UNMEASURED_SONG_GAIN,
        )
    }

    /// [`Self::play_reserved_preview`] for audio with a known loudness gain
    /// ([`crate::loudness::Loudness::song_gain`]).
    #[allow(clippy::too_many_arguments)]
    pub fn play_reserved_preview_with_gain(
        &self,
        generation: u64,
        audio_path: String,
        vocals_path: Option<String>,
        start_ms: Option<f64>,
        key_shift: Option<i32>,
        vocal_volume: Option<f32>,
        gain: f32,
    ) -> Result<()> {
        let song_gain = if gain.is_finite() && gain > 0.0 {
            gain
        } else {
            crate::loudness::UNMEASURED_SONG_GAIN
        };
        if self.inner.preview_generation.load(Ordering::SeqCst) != generation {
            return Ok(());
        }
        let key = key_shift.unwrap_or(0);
        if !(-6..=6).contains(&key) {
            anyhow::bail!("key_shift must be between -6 and +6 semitones, got {}", key);
        }
        let start_ms = start_ms.unwrap_or(0.0);

        let existing_source = {
            let guard = self.inner.preview_state.lock();
            guard.source.as_ref().and_then(|s| {
                if s.audio_path == audio_path && s.vocals_path == vocals_path {
                    Some(Arc::clone(s))
                } else {
                    None
                }
            })
        };

        // Stream from the start when nothing needs the whole song (a key shift does), so the preview is heard
        // at once. A vocal stem streams beside the backing when it starts on the same frame at the same rate;
        // otherwise both are decoded whole, which takes seconds for a long song.
        if existing_source.is_none() && key == 0 {
            let cancel = Arc::new(AtomicBool::new(false));
            let streams = open_preview_stream(&audio_path, start_ms, Arc::clone(&cancel)).and_then(
                |(backing, start_frame)| {
                    let vocals = match vocals_path.as_ref() {
                        None => None,
                        Some(vp) => {
                            let (v, v_start) =
                                open_preview_stream(vp, start_ms, Arc::clone(&cancel))?;
                            if v.sample_rate != backing.sample_rate || v_start != start_frame {
                                anyhow::bail!("the vocal stem doesn't line up with the backing");
                            }
                            Some(v)
                        }
                    };
                    Ok((backing, vocals, start_frame))
                },
            );
            match streams {
                Ok((backing, vocals, start_frame)) => {
                    let out_rate = self.inner.output_sample_rate.load(Ordering::Relaxed);
                    let gain = vocal_volume.unwrap_or(1.0).clamp(0.0, 1.0);
                    let vocal_gain = Arc::new(AtomicU32::new(gain.to_bits()));
                    let mut slot = PreviewSlot::streaming(
                        backing,
                        vocals,
                        start_frame,
                        cancel,
                        out_rate,
                        Arc::clone(&vocal_gain),
                    );
                    slot.gain = song_gain;
                    let mut state = self.inner.preview_state.lock();
                    if self.inner.preview_generation.load(Ordering::SeqCst) == generation {
                        state.vocal_gain = vocal_gain;
                        state.install(None, Some(audio_path), slot, out_rate);
                        state.stream_vocals_path = vocals_path;
                    }
                    return Ok(());
                }
                Err(e) => {
                    // Stops the decoder of a stream that did open.
                    cancel.store(true, Ordering::Relaxed);
                    tracing::debug!("Preview can't stream, decoding it whole: {:#}", e)
                }
            }
        }

        let source = match existing_source {
            Some(s) => s,
            None => Arc::new(decode_preview_source(audio_path, vocals_path)?),
        };
        self.install_preview(source, generation, start_ms, key, vocal_volume, song_gain);
        Ok(())
    }

    fn install_preview(
        &self,
        source: Arc<DecodedPreviewSource>,
        generation: u64,
        start_ms: f64,
        key_shift: i32,
        vocal_volume: Option<f32>,
        song_gain: f32,
    ) {
        let out_rate = self.inner.output_sample_rate.load(Ordering::Relaxed);
        let gain = vocal_volume.unwrap_or(1.0).clamp(0.0, 1.0);
        let vocal_gain = Arc::new(AtomicU32::new(gain.to_bits()));
        let mut slot = PreviewState::build_slot(
            &source,
            start_ms,
            key_shift,
            Arc::clone(&vocal_gain),
            out_rate,
        );
        slot.gain = song_gain;

        let mut state = self.inner.preview_state.lock();
        if self.inner.preview_generation.load(Ordering::SeqCst) == generation {
            state.vocal_gain = vocal_gain;
            state.install(Some(source), None, slot, out_rate);
        }
    }

    pub fn preview_set_vocal_volume(&self, volume: f32) {
        self.inner.preview_state.lock().set_vocal_volume(volume);
    }

    pub fn preview_set_key(&self, key_shift: i32) -> Result<()> {
        if !(-6..=6).contains(&key_shift) {
            anyhow::bail!(
                "key_shift must be between -6 and +6 semitones, got {}",
                key_shift
            );
        }

        // A streaming preview has only decoded from its start, and retuning needs the whole song.
        let stream_path = {
            let state = self.inner.preview_state.lock();
            let same_key = state
                .current
                .as_ref()
                .is_some_and(|c| c.key_shift == key_shift);
            state
                .stream_path
                .clone()
                .filter(|_| !same_key)
                .map(|p| (p, state.stream_vocals_path.clone()))
        };
        if let Some((path, vocals)) = stream_path {
            let source = Arc::new(decode_preview_source(path.clone(), vocals)?);
            let mut state = self.inner.preview_state.lock();
            if state.stream_path.as_ref() == Some(&path) {
                state.source = Some(source);
                state.stream_path = None;
            }
        }

        let out_rate = self.inner.output_sample_rate.load(Ordering::Relaxed);

        // Read source, key, position and generation under the lock
        let (source, current_source_frame, captured_pos, vocal_gain, captured_gen, song_gain) = {
            let state = self.inner.preview_state.lock();
            let source = match state.source {
                Some(ref s) => Arc::clone(s),
                None => return Ok(()),
            };
            let current = match state.current {
                Some(ref c) => c,
                None => return Ok(()),
            };
            if current.key_shift == key_shift {
                return Ok(());
            }
            let captured_pos = current.read_pos;
            let current_source_frame = current.source_start_frame + captured_pos.floor() as usize;
            let vocal_gain = Arc::clone(&state.vocal_gain);
            let gen = self.inner.preview_generation.load(Ordering::SeqCst);
            (
                source,
                current_source_frame,
                captured_pos,
                vocal_gain,
                gen,
                current.gain,
            )
        };

        // Build the new slot OUTSIDE the lock
        let mut new_slot = PreviewSlot::new(
            &source,
            current_source_frame,
            key_shift,
            PREVIEW_FADE_OUT_MS,
            PREVIEW_FADE_OUT_MS,
            out_rate,
            vocal_gain,
        );
        new_slot.gain = song_gain;

        // Install under the lock only if no newer play, stop or key change came in
        let mut state = self.inner.preview_state.lock();
        if self.inner.preview_generation.load(Ordering::SeqCst) == captured_gen {
            if let Some(ref current) = state.current {
                let elapsed_frames = (current.read_pos - captured_pos).max(0.0);
                new_slot.read_pos += elapsed_frames;
            }
            self.inner.preview_generation.fetch_add(1, Ordering::SeqCst);
            state.install(Some(source), None, new_slot, out_rate);
        }

        Ok(())
    }

    pub fn preview_stop(&self) {
        self.inner.preview_generation.fetch_add(1, Ordering::SeqCst);
        let out_rate = self.inner.output_sample_rate.load(Ordering::Relaxed);
        self.inner.preview_state.lock().stop(out_rate);
    }

    /// Where the playing preview is in its song, as heard now (the written position less the output latency),
    /// in ms. None when no preview plays. The Library's preview lane follows it.
    pub fn preview_position_ms(&self) -> Option<f64> {
        let state = self.inner.preview_state.lock();
        let slot = state.current.as_ref()?;
        if slot.sample_rate == 0 {
            return None;
        }
        let written =
            (slot.source_start_frame as f64 + slot.read_pos) / slot.sample_rate as f64 * 1000.0;
        let latency = f64::from_bits(self.inner.output_latency_ms.load(Ordering::Relaxed));
        let start = slot.source_start_frame as f64 / slot.sample_rate as f64 * 1000.0;
        Some((written - latency).max(start))
    }

    pub fn play_ui_sound(&self, kind: UiSoundKind) {
        if f32::from_bits(self.inner.sfx_gain.load(Ordering::Relaxed)) <= 0.0 {
            return;
        }
        let buf = self.inner.ui_sounds.read().get(kind);
        if let Some(buf) = buf {
            self.inner.sfx_state.lock().play(buf);
        }
    }

    pub fn play_calibration_click(&self, click_index: usize, volume: f32) -> std::time::Instant {
        let (tx, rx) = crossbeam_channel::bounded(1);
        let req = CalibrationClickRequest {
            click_index,
            volume,
            timestamp_sender: tx,
        };
        {
            let mut calib = self.inner.calibration_click_state.lock();
            calib.pending_requests.push(req);
        }

        // Wait up to 100ms for audio engine callback to output the frame
        match rx.recv_timeout(std::time::Duration::from_millis(100)) {
            Ok(ts) => ts,
            Err(_) => {
                let now = std::time::Instant::now();
                crate::input::broadcast_fake_replay_click(click_index, now);
                now
            }
        }
    }

    pub fn cancel_calibration_clicks(&self) {
        self.inner.calibration_click_state.lock().cancel();
    }

    pub fn set_ui_sound_config(&self, volume: Option<f32>) {
        if let Some(vol) = volume {
            self.inner
                .sfx_gain
                .store(vol.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }

    pub fn set_master_gain(&self, gain: f32) {
        self.inner
            .master_gain
            .store(gain.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }

    /// Fades all output to silence for good (20 ms master ramp). Lock-free, so it can run on the
    /// event loop the moment the app quits, before the slower cleanup.
    pub fn silence(&self) {
        self.inner.silenced.store(true, Ordering::Relaxed);
    }

    pub fn master_gain(&self) -> f32 {
        f32::from_bits(self.inner.master_gain.load(Ordering::Relaxed))
    }

    pub fn set_music_gain(&self, gain: f32) {
        self.inner
            .music_gain
            .store(gain.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    /// The preview bus (songs heard while choosing: Library, Get Ready), under the music gain.
    pub fn set_preview_gain(&self, gain: f32) {
        self.inner
            .preview_gain
            .store(gain.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn music_gain(&self) -> f32 {
        f32::from_bits(self.inner.music_gain.load(Ordering::Relaxed))
    }

    pub fn debug_state(&self) -> AudioEngineState {
        // Take mixer_state first and on its own: the audio callback locks it before any other engine lock,
        // so holding preview/sfx while waiting for it would deadlock against the callback.
        let (live_slots, level_rms, level_dbfs) = {
            let mixer = self.inner.mixer_state.lock();
            (
                mixer.voice.live_slots(),
                mixer.voice.level_rms(),
                mixer.voice.level_dbfs(),
            )
        };
        let mut active_sources = Vec::new();

        if let Some(ref s) = *self.inner.song_session.lock() {
            if s.is_playing.load(Ordering::Relaxed) {
                active_sources.push("music".to_string());
            }
        }

        let preview_guard = self.inner.preview_state.lock();
        if preview_guard.current.is_some() || !preview_guard.crossfade.is_empty() {
            active_sources.push("preview".to_string());
        }

        let sfx_guard = self.inner.sfx_state.lock();
        if !sfx_guard.voices.is_empty() {
            active_sources.push("sfx".to_string());
        }

        let bus_gains = BusGains {
            music: f32::from_bits(self.inner.music_gain.load(Ordering::Relaxed)),
            preview: f32::from_bits(self.inner.preview_gain.load(Ordering::Relaxed)),
            sfx: f32::from_bits(self.inner.sfx_gain.load(Ordering::Relaxed)),
        };

        let master_gain = f32::from_bits(self.inner.master_gain.load(Ordering::Relaxed));
        let output_device = self.inner.current_device_name.lock().clone();

        let voice_muted = self.inner.voice_muted.load(Ordering::Relaxed);
        let voice_paused = self.inner.voice_paused.load(Ordering::Relaxed);
        let latency_ms = f64::from_bits(self.inner.output_latency_ms.load(Ordering::Relaxed));
        let muted_reason = if voice_muted {
            Some(format!(
                "output latency {:.0} ms is above {:.0} ms",
                latency_ms,
                crate::voice::bus::VOICE_LATENCY_LIMIT_MS
            ))
        } else if voice_paused {
            Some("paused".to_string())
        } else {
            None
        };
        let voice_bus = VoiceBusState {
            live_slots,
            gain: f32::from_bits(self.inner.voice_gain.load(Ordering::Relaxed)),
            level_rms,
            level_dbfs,
            muted_reason,
        };

        AudioEngineState {
            active_sources,
            bus_gains,
            master_gain,
            output_device,
            voice_bus,
        }
    }

    /// Internal helper exposing raw render method for headless/unit tests without opening CPAL hardware.
    pub fn render_samples(&self, data: &mut [f32]) {
        self.inner.render(data);
    }

    #[cfg(debug_assertions)]
    pub fn write_output_debug_wav(&self, duration_secs: f32, path: &str) -> Result<()> {
        let (samples, sr) = self.inner.output_ring.lock().to_samples(duration_secs);
        write_wav_stereo(Path::new(path), &samples, sr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_sounds_loaded_and_playable() {
        let buffers = UiSoundBuffers::load(48000, None);
        for kind in [
            UiSoundKind::Navigate,
            UiSoundKind::Confirm,
            UiSoundKind::Cancel,
            UiSoundKind::Tab,
            UiSoundKind::Toggle,
            UiSoundKind::Start,
        ] {
            let buf = buffers.get(kind);
            assert!(buf.is_some(), "UI sound {:?} must be loaded", kind);
            let samples = buf.unwrap();
            assert!(
                !samples.is_empty(),
                "UI sound {:?} samples must not be empty",
                kind
            );
        }
    }

    #[test]
    fn input_devices_are_listed_once_someone_listens() {
        let engine = AudioEngine::new_offline(48000, None);
        let start = std::time::Instant::now();
        let mut last_scan = start;
        let mut scan = || {
            let mut interval = std::time::Duration::ZERO;
            engine
                .inner
                .scan_input_devices(&mut last_scan, &mut String::new(), &mut interval);
            last_scan > start
        };
        assert!(!scan(), "the first list would be lost");
        engine.on_input_devices_changed(|_| {});
        assert!(scan());
    }

    #[test]
    fn test_ui_sounds_follow_output_rate_change() {
        let engine = AudioEngine::new_offline(48000, None);
        let len_48k = engine
            .inner
            .ui_sounds
            .read()
            .get(UiSoundKind::Confirm)
            .unwrap()
            .len();

        engine.inner.reload_ui_sounds_for_rate(44100);
        let len_44k = engine
            .inner
            .ui_sounds
            .read()
            .get(UiSoundKind::Confirm)
            .unwrap()
            .len();

        // Same duration at the new rate: length scales with 44.1 / 48
        let expected = len_48k as f64 * 44100.0 / 48000.0;
        assert!(
            (len_44k as f64 - expected).abs() <= 4.0,
            "48k: {}, 44.1k: {}, expected ~{}",
            len_48k,
            len_44k,
            expected
        );
    }

    #[test]
    fn test_ui_sound_override_and_fallback() {
        let temp_dir =
            std::env::temp_dir().join(format!("encore_test_sound_override_{}", std::process::id()));
        let sfx_dir = temp_dir.join("ui-sounds");
        std::fs::create_dir_all(&sfx_dir).unwrap();

        // Write custom confirm.wav with distinct length
        let custom_samples = vec![0.5f32; 200];
        // 100 frames = 400 bytes PCM + 44 header
        let mut custom_wav = Vec::new();
        custom_wav.extend_from_slice(b"RIFF");
        custom_wav.extend_from_slice(&(44 + 400 - 8u32).to_le_bytes());
        custom_wav.extend_from_slice(b"WAVEfmt ");
        custom_wav.extend_from_slice(&16u32.to_le_bytes());
        custom_wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        custom_wav.extend_from_slice(&2u16.to_le_bytes()); // 2 channels
        custom_wav.extend_from_slice(&48000u32.to_le_bytes()); // sample rate
        custom_wav.extend_from_slice(&(48000 * 4u32).to_le_bytes()); // byte rate
        custom_wav.extend_from_slice(&4u16.to_le_bytes()); // block align
        custom_wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
        custom_wav.extend_from_slice(b"data");
        custom_wav.extend_from_slice(&400u32.to_le_bytes());
        for &s in &custom_samples {
            let val = (s * 32767.0) as i16;
            custom_wav.extend_from_slice(&val.to_le_bytes());
        }

        let custom_file = sfx_dir.join("confirm.wav");
        std::fs::write(&custom_file, &custom_wav).unwrap();

        // Load with override present
        let buffers = UiSoundBuffers::load(48000, Some(&temp_dir));
        let confirm_buf = buffers.get(UiSoundKind::Confirm).unwrap();
        assert_eq!(
            confirm_buf.len(),
            200,
            "Should load custom confirm.wav override (200 samples)"
        );

        // Delete override file
        std::fs::remove_file(&custom_file).unwrap();

        // Reload: should fall back to default embedded sound
        let buffers_fallback = UiSoundBuffers::load(48000, Some(&temp_dir));
        let fallback_buf = buffers_fallback.get(UiSoundKind::Confirm).unwrap();
        assert_ne!(
            fallback_buf.len(),
            200,
            "Should fall back to default confirm.wav"
        );

        let _ = std::fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_every_ui_sound_buffer_first_and_last_sample_is_zero() {
        let temp_dir =
            std::env::temp_dir().join(format!("encore_test_sound_fade_{}", std::process::id()));
        let sfx_dir = temp_dir.join("ui-sounds");
        std::fs::create_dir_all(&sfx_dir).unwrap();

        // Write custom confirm.wav override with non-zero samples
        let custom_samples = vec![0.8f32; 300]; // 150 stereo frames
        let mut custom_wav = Vec::new();
        custom_wav.extend_from_slice(b"RIFF");
        let data_bytes = (custom_samples.len() * 2) as u32;
        custom_wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        custom_wav.extend_from_slice(b"WAVEfmt ");
        custom_wav.extend_from_slice(&16u32.to_le_bytes());
        custom_wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        custom_wav.extend_from_slice(&2u16.to_le_bytes()); // Stereo
        custom_wav.extend_from_slice(&48000u32.to_le_bytes());
        custom_wav.extend_from_slice(&(48000 * 4u32).to_le_bytes());
        custom_wav.extend_from_slice(&4u16.to_le_bytes());
        custom_wav.extend_from_slice(&16u16.to_le_bytes());
        custom_wav.extend_from_slice(b"data");
        custom_wav.extend_from_slice(&data_bytes.to_le_bytes());
        for &s in &custom_samples {
            let val = (s * 32767.0) as i16;
            custom_wav.extend_from_slice(&val.to_le_bytes());
        }
        std::fs::write(sfx_dir.join("confirm.wav"), &custom_wav).unwrap();

        let buffers_with_override = UiSoundBuffers::load(48000, Some(&temp_dir));
        let buffers_embedded = UiSoundBuffers::load(48000, None);

        let all_kinds = [
            UiSoundKind::Navigate,
            UiSoundKind::Confirm,
            UiSoundKind::Cancel,
            UiSoundKind::Tab,
            UiSoundKind::Toggle,
            UiSoundKind::Start,
        ];

        // Check embedded sounds: every kind must have first and last sample equal to 0.0
        for kind in all_kinds {
            let buf = buffers_embedded.get(kind).expect("embedded sound loaded");
            assert!(!buf.is_empty(), "buffer for {:?} should not be empty", kind);
            assert_eq!(buf[0], 0.0, "embedded {:?} first sample must be 0", kind);
            assert_eq!(buf[1], 0.0, "embedded {:?} second sample must be 0", kind);
            assert_eq!(
                buf[buf.len() - 2],
                0.0,
                "embedded {:?} second-to-last sample must be 0",
                kind
            );
            assert_eq!(
                buf[buf.len() - 1],
                0.0,
                "embedded {:?} last sample must be 0",
                kind
            );
        }

        // Check override sound: custom confirm override must have first and last sample equal to 0.0
        let override_buf = buffers_with_override
            .get(UiSoundKind::Confirm)
            .expect("override sound loaded");
        assert_eq!(override_buf.len(), 300);
        assert_eq!(
            override_buf[0], 0.0,
            "override confirm first sample must be 0"
        );
        assert_eq!(
            override_buf[1], 0.0,
            "override confirm second sample must be 0"
        );
        assert_eq!(
            override_buf[override_buf.len() - 2],
            0.0,
            "override confirm second-to-last sample must be 0"
        );
        assert_eq!(
            override_buf[override_buf.len() - 1],
            0.0,
            "override confirm last sample must be 0"
        );

        let _ = std::fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_embedded_ui_sounds_have_no_clicks_after_loading() {
        let buffers = UiSoundBuffers::load(48000, None);
        for kind in [
            UiSoundKind::Navigate,
            UiSoundKind::Confirm,
            UiSoundKind::Cancel,
            UiSoundKind::Tab,
            UiSoundKind::Toggle,
            UiSoundKind::Start,
        ] {
            let buf = buffers.get(kind).expect("embedded sound loaded");
            assert!(!buf.is_empty(), "buffer for {:?} should not be empty", kind);

            for ch in 0..2 {
                let channel_samples: Vec<f32> = buf.iter().skip(ch).step_by(2).copied().collect();
                for n in 2..channel_samples.len() {
                    let d = (channel_samples[n] - 2.0 * channel_samples[n - 1]
                        + channel_samples[n - 2])
                        .abs();
                    assert!(
                        d <= 0.05,
                        "UI sound {:?} channel {} has second difference {d:.4} at frame {} (limit 0.05)",
                        kind,
                        ch,
                        n
                    );
                }
            }
        }
    }

    #[test]
    fn test_sfx_polyphony_capped_at_four() {
        let mut sfx = SfxState::new();
        let sample = Arc::new(vec![0.5f32; 100]);

        for _ in 0..10 {
            sfx.play(Arc::clone(&sample));
        }

        assert_eq!(
            sfx.sounding_voices(),
            4,
            "SFX sounding voices must be capped at 4"
        );
        assert_eq!(sfx.voices.len(), 8, "SFX total voices must be capped at 8");
    }

    #[test]
    fn test_muted_audio_engine_produces_zero_samples_while_advancing_clock() {
        let engine = AudioEngine::new_offline(48000, None);
        engine.set_master_gain(0.0); // Muted

        let backing_samples = Arc::new(parking_lot::RwLock::new(vec![0.8f32; 400])); // 200 stereo frames
        let backing = StreamingAudio {
            sample_rate: 48000,
            samples: backing_samples,
            decoded_frames: Arc::new(AtomicUsize::new(200)),
            is_finished: Arc::new(AtomicBool::new(false)),
            total_frames: Arc::new(AtomicUsize::new(200)),
        };

        let session = Arc::new(SongSession::new(backing, None, 0.5, 0.0));
        session.play();
        engine.attach_song(Arc::clone(&session));

        let mut output_data = vec![999.0f32; 200]; // 100 frames
        engine.render_samples(&mut output_data);

        // 1. All output samples must be strictly zero
        assert!(
            output_data.iter().all(|&s| s == 0.0),
            "Muted audio output must contain only zero samples"
        );

        // 2. Clock position must have advanced by 100 frames
        assert_eq!(
            session.current_frame.load(Ordering::Relaxed),
            100,
            "Playback clock position must advance while muted"
        );

        // Unmute and render next 100 frames (exceeds 72-frame limiter lookahead)
        engine.set_master_gain(1.0);
        engine.render_samples(&mut output_data);

        // 1. Output samples must be non-zero
        assert!(
            output_data.iter().any(|&s| s != 0.0),
            "Unmuted output must produce non-zero samples"
        );

        // 2. Clock position must advance to 200
        assert_eq!(
            session.current_frame.load(Ordering::Relaxed),
            200,
            "Clock must advance to 200 frames"
        );
    }

    #[test]
    fn test_song_session_finishes_at_end_of_audio() {
        let engine = AudioEngine::new_offline(48000, None);
        engine.set_master_gain(1.0);

        let backing_samples = Arc::new(parking_lot::RwLock::new(vec![0.5f32; 200])); // 100 stereo frames
        let backing = StreamingAudio {
            sample_rate: 48000,
            samples: backing_samples,
            decoded_frames: Arc::new(AtomicUsize::new(100)),
            is_finished: Arc::new(AtomicBool::new(true)),
            total_frames: Arc::new(AtomicUsize::new(100)),
        };

        let session = Arc::new(SongSession::new(backing, None, 0.5, 0.0));
        session.play();
        engine.attach_song(Arc::clone(&session));

        assert!(
            !session.is_finished(),
            "Session must not be finished at start"
        );

        // Render first 50 frames
        let mut output_data = vec![0.0f32; 100]; // 50 frames
        engine.render_samples(&mut output_data);
        assert_eq!(session.current_frame.load(Ordering::Relaxed), 50);
        assert!(
            !session.is_finished(),
            "Session must not be finished at halfway mark"
        );

        // Render remaining 50 frames
        engine.render_samples(&mut output_data);
        assert_eq!(session.current_frame.load(Ordering::Relaxed), 100);
        assert!(
            session.is_finished(),
            "Session must be marked finished when reaching end of audio"
        );
        assert!(
            session.state(1.0).finished,
            "PlaybackState.finished must be true"
        );

        // Further renders produce silence and keep position clamped
        engine.render_samples(&mut output_data);
        assert_eq!(session.current_frame.load(Ordering::Relaxed), 100);
        assert!(session.is_finished());

        // Seeking backwards clears is_finished
        session.seek(0.0);
        assert!(
            !session.is_finished(),
            "Seeking backwards must reset finished flag"
        );
        assert!(!session.state(1.0).finished);
    }

    #[test]
    fn test_preview_shift_zero_is_bit_identical() {
        let sample_rate: u32 = 44100;
        let num_frames = (sample_rate * 2) as usize; // 2 seconds
        let mut sine_samples = Vec::with_capacity(num_frames * 2);
        for i in 0..num_frames {
            let t = i as f32 / sample_rate as f32;
            let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.7;
            sine_samples.push(s);
            sine_samples.push(s);
        }

        let source = Arc::new(DecodedPreviewSource::new_raw(
            "synthetic_sine.wav".to_string(),
            None,
            sine_samples.clone(),
            sample_rate,
            None,
        ));

        let mut state = PreviewState::new();
        state.play(source, 0.0, 0, None, sample_rate);

        // 1.0 second fade-in = 44100 frames
        for _ in 0..sample_rate {
            let _ = state.render_frame(sample_rate);
        }

        // Next 1024 frames: after fade-in, output must be bit-identical to source audio
        let sr_usize = sample_rate as usize;
        for i in sr_usize..(sr_usize + 1024) {
            let (l, r) = state.render_frame(sample_rate);
            assert_eq!(
                l,
                sine_samples[i * 2],
                "Left channel sample {} must be bit-identical",
                i
            );
            assert_eq!(
                r,
                sine_samples[i * 2 + 1],
                "Right channel sample {} must be bit-identical",
                i
            );
        }
    }

    #[test]
    fn test_preview_shift_plus_3_and_minus_5_frequency() {
        let sample_rate: u32 = 44100;
        let num_frames = (sample_rate * 2) as usize; // 2 seconds of 440Hz sine (MIDI 69.0)
        let mut sine_samples = Vec::with_capacity(num_frames * 2);
        for i in 0..num_frames {
            let t = i as f32 / sample_rate as f32;
            let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.7;
            sine_samples.push(s);
            sine_samples.push(s);
        }

        let detector = encore_core::pitch::PitchDetector::new(sample_rate);

        // --- Test +3 semitones (Expected MIDI 72.0 ± 0.10, ~523.25 Hz) ---
        let source_plus3 = Arc::new(DecodedPreviewSource::new_raw(
            "synthetic_sine_plus3.wav".to_string(),
            None,
            sine_samples.clone(),
            sample_rate,
            None,
        ));
        let mut state_plus3 = PreviewState::new();
        state_plus3.play(source_plus3, 0.0, 3, None, sample_rate);

        // Allow background streaming worker to complete shifting
        while !state_plus3
            .current
            .as_ref()
            .unwrap()
            .backing
            .is_finished
            .load(Ordering::Relaxed)
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        // Render 1.2s (so 1.0s fade-in is complete)
        let mut rendered_plus3 = Vec::with_capacity(1024);
        for i in 0..((sample_rate as f64 * 1.3) as usize) {
            let (l, _) = state_plus3.render_frame(sample_rate);
            if i >= (sample_rate as f64 * 1.1) as usize && rendered_plus3.len() < 1024 {
                rendered_plus3.push(l);
            }
        }

        let pitch_plus3 = detector
            .detect_pitch(&rendered_plus3)
            .expect("MPM detector must detect pitch on +3 shifted sine");
        assert!(
            (pitch_plus3.midi_note - 72.0).abs() <= 0.10,
            "Expected MIDI 72.0 ± 0.10 (within 10 cents) for +3 shift, got {}",
            pitch_plus3.midi_note
        );

        // --- Test -5 semitones (Expected MIDI 64.0 ± 0.10, ~329.63 Hz) ---
        let source_minus5 = Arc::new(DecodedPreviewSource::new_raw(
            "synthetic_sine_minus5.wav".to_string(),
            None,
            sine_samples.clone(),
            sample_rate,
            None,
        ));
        let mut state_minus5 = PreviewState::new();
        state_minus5.play(source_minus5, 0.0, -5, None, sample_rate);

        while !state_minus5
            .current
            .as_ref()
            .unwrap()
            .backing
            .is_finished
            .load(Ordering::Relaxed)
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        let mut rendered_minus5 = Vec::with_capacity(1024);
        for i in 0..((sample_rate as f64 * 1.3) as usize) {
            let (l, _) = state_minus5.render_frame(sample_rate);
            if i >= (sample_rate as f64 * 1.1) as usize && rendered_minus5.len() < 1024 {
                rendered_minus5.push(l);
            }
        }

        let pitch_minus5 = detector
            .detect_pitch(&rendered_minus5)
            .expect("MPM detector must detect pitch on -5 shifted sine");
        assert!(
            (pitch_minus5.midi_note - 64.0).abs() <= 0.10,
            "Expected MIDI 64.0 ± 0.10 (within 10 cents) for -5 shift, got {}",
            pitch_minus5.midi_note
        );
    }

    #[test]
    fn test_preview_set_key_retunes_mid_stream_without_restart() {
        let sample_rate: u32 = 44100;
        let num_frames = (sample_rate * 3) as usize; // 3 seconds
        let mut sine_samples = Vec::with_capacity(num_frames * 2);
        for i in 0..num_frames {
            let t = i as f32 / sample_rate as f32;
            let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.7;
            sine_samples.push(s);
            sine_samples.push(s);
        }

        let source = Arc::new(DecodedPreviewSource::new_raw(
            "retune_test.wav".to_string(),
            None,
            sine_samples,
            sample_rate,
            None,
        ));

        let mut state = PreviewState::new();
        state.play(source, 0.0, 0, None, sample_rate);

        // Render 1.2s at key 0 (so fade-in finishes)
        for _ in 0..((sample_rate as f64 * 1.2) as usize) {
            let (l, r) = state.render_frame(sample_rate);
            assert!(l.is_finite() && r.is_finite());
        }

        // Retune mid-stream to key +3
        state
            .set_key(3, sample_rate)
            .expect("set_key to +3 should succeed");

        // Crossfade period (300ms = ~13230 frames): all samples must be smooth and finite (no clicks/NaNs)
        let crossfade_frames = (0.3 * sample_rate as f64) as usize;
        for _ in 0..crossfade_frames {
            let (l, r) = state.render_frame(sample_rate);
            assert!(
                l.is_finite() && r.is_finite(),
                "Crossfade samples must be finite"
            );
        }

        // Post-crossfade: collect 1024 frames and verify frequency is at +3 semitones (72.0 MIDI)
        let mut post_retune_samples = Vec::with_capacity(1024);
        for _ in 0..1024 {
            let (l, _) = state.render_frame(sample_rate);
            post_retune_samples.push(l);
        }

        let detector = encore_core::pitch::PitchDetector::new(sample_rate);
        let pitch = detector
            .detect_pitch(&post_retune_samples)
            .expect("Must detect pitch after mid-stream retuning");
        assert!(
            (pitch.midi_note - 72.0).abs() <= 0.10,
            "Expected MIDI 72.0 ± 0.10 for retuned audio, got {}",
            pitch.midi_note
        );
    }

    #[test]
    fn test_preview_synchronized_4ch_backing_and_vocals() {
        let sample_rate: u32 = 44100;
        let num_frames = (sample_rate * 2) as usize;
        let mut backing_samples = Vec::with_capacity(num_frames * 2);
        let mut vocals_samples = Vec::with_capacity(num_frames * 2);

        for i in 0..num_frames {
            let t = i as f32 / sample_rate as f32;
            let b = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5;
            let v = (2.0 * std::f32::consts::PI * 880.0 * t).sin() * 0.5;
            backing_samples.push(b);
            backing_samples.push(b);
            vocals_samples.push(v);
            vocals_samples.push(v);
        }

        let source = Arc::new(DecodedPreviewSource::new_raw(
            "backing.wav".to_string(),
            Some("vocals.wav".to_string()),
            backing_samples,
            sample_rate,
            Some(vocals_samples),
        ));

        let mut state = PreviewState::new();
        state.play(source, 0.0, 2, None, sample_rate);

        // Render frames and assert non-zero, finite output from combined 4ch stream
        let mut has_audio = false;
        for _ in 0..(sample_rate as usize) {
            let (l, r) = state.render_frame(sample_rate);
            assert!(l.is_finite() && r.is_finite());
            if l.abs() > 0.05 {
                has_audio = true;
            }
        }
        assert!(
            has_audio,
            "Synchronized 4-channel preview must produce audio"
        );
    }

    #[test]
    fn test_preview_callback_render_time() {
        let sample_rate: u32 = 44100;
        let num_frames = (sample_rate * 2) as usize;
        let mut sine_samples = Vec::with_capacity(num_frames * 2);
        for i in 0..num_frames {
            let t = i as f32 / sample_rate as f32;
            let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.7;
            sine_samples.push(s);
            sine_samples.push(s);
        }

        let source = Arc::new(DecodedPreviewSource::new_raw(
            "bench.wav".to_string(),
            None,
            sine_samples,
            sample_rate,
            None,
        ));

        let mut state = PreviewState::new();
        state.play(source, 0.0, 3, None, sample_rate);

        // Prime and render 10,000 frames to measure callback execution time
        let start = std::time::Instant::now();
        let iters = 10_000;
        for _ in 0..iters {
            let _ = state.render_frame(sample_rate);
        }
        let elapsed = start.elapsed();
        let ns_per_frame = elapsed.as_nanos() as f64 / iters as f64;
        println!(
            "Preview render_frame average execution time: {:.2} ns/frame ({:.4} µs/frame)",
            ns_per_frame,
            ns_per_frame / 1000.0
        );

        // Must easily keep real-time: at 44.1kHz, frame budget is ~22.67 µs (22,670 ns).
        // Since the shifter runs off the hot path, render_frame takes << 1 µs (< 1000 ns).
        assert!(
            ns_per_frame < 5000.0,
            "render_frame must run off the hot path and execute in < 5µs, took {:.2}ns",
            ns_per_frame
        );
    }

    #[test]
    fn test_preview_key_shift_range_validation() {
        let engine = AudioEngine::new_offline(44100, None);

        // Valid ranges: -6 ..= +6
        assert!(engine.preview_set_key(0).is_ok());
        assert!(engine.preview_set_key(6).is_ok());
        assert!(engine.preview_set_key(-6).is_ok());

        // Invalid ranges
        assert!(engine.preview_set_key(7).is_err());
        assert!(engine.preview_set_key(-7).is_err());
        assert!(engine.preview_set_key(100).is_err());
    }

    fn fixture_path() -> String {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/synthesized_test.wav"
        )
        .to_string()
    }

    #[test]
    fn test_preview_stream_matches_the_full_decode_from_its_start() {
        let (rate, full) = decode_all_interleaved(fixture_path()).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let (stream, start_frame) = open_preview_stream(fixture_path(), 1000.0, cancel).unwrap();

        assert_eq!(stream.sample_rate, rate);
        assert_eq!(start_frame, rate as usize, "Starts exactly at 1 s");

        while !stream.is_finished.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        let streamed = stream.samples.read();
        let expected = &full[start_frame * 2..];
        assert_eq!(
            streamed.len(),
            expected.len(),
            "Streams to the end of the file"
        );
        for (a, b) in streamed.iter().zip(expected) {
            assert!(
                (a - b).abs() < 1e-3,
                "Streamed {} but the full decode has {}",
                a,
                b
            );
        }
    }

    #[test]
    fn test_preview_with_a_vocal_stem_streams() {
        let engine = AudioEngine::new_offline(44100, None);
        engine
            .preview_play(
                fixture_path(),
                Some(fixture_path()),
                Some(1000.0),
                None,
                None,
            )
            .unwrap();
        {
            let state = engine.inner.preview_state.lock();
            assert!(
                state.source.is_none(),
                "Streaming doesn't decode the whole song"
            );
            assert!(
                state.current.as_ref().unwrap().vocals.is_some(),
                "The vocal stem streams beside the backing"
            );
            assert_eq!(state.stream_vocals_path, Some(fixture_path()));
        }
        // Retuning decodes the whole song, the vocal stem included.
        engine.preview_set_key(2).unwrap();
        let state = engine.inner.preview_state.lock();
        assert!(state.source.as_ref().unwrap().vocals.is_some());
    }

    #[test]
    fn test_preview_position_is_what_is_heard() {
        let engine = AudioEngine::new_offline(44100, None);
        assert_eq!(
            engine.preview_position_ms(),
            None,
            "No preview, no position"
        );
        engine
            .preview_play(fixture_path(), None, Some(1000.0), None, None)
            .unwrap();
        assert_eq!(
            engine.preview_position_ms(),
            Some(1000.0),
            "Starts at its start, not before"
        );

        // 100 ms rendered with 50 ms of output latency: heard at 1050 ms, less the limiter's lookahead.
        let mut buf = vec![0.0f32; 4410 * 2];
        engine
            .inner
            .render_at(&mut buf, Some(std::time::Duration::from_millis(50)));
        let lookahead = engine.inner.mixer_state.lock().limiter.lookahead_ms();
        let heard = engine.preview_position_ms().unwrap();
        assert!(
            (heard - (1050.0 - lookahead)).abs() < 1.0,
            "Heard at {} ms",
            heard
        );

        engine.preview_stop();
        assert_eq!(engine.preview_position_ms(), None);
    }

    #[test]
    fn test_preview_follows_the_music_volume() {
        let engine = AudioEngine::new_offline(44100, None);
        engine
            .preview_play(fixture_path(), None, Some(1000.0), None, None)
            .unwrap();
        let rms = |engine: &AudioEngine| {
            // 200 ms, of which the last 100 ms are measured (past any ramp).
            let mut buf = vec![0.0f32; 8820 * 2];
            engine.inner.render_at(&mut buf, None);
            let tail = &buf[8820..];
            (tail.iter().map(|v| v * v).sum::<f32>() / tail.len() as f32).sqrt()
        };
        let full = rms(&engine);
        assert!(
            full > 1e-3,
            "preview is audible at full music volume: {full}"
        );

        engine.set_music_gain(0.25);
        let quarter = rms(&engine);
        assert!(
            (quarter / full - 0.25).abs() < 0.08,
            "music gain 0.25 scales the preview: {}",
            quarter / full
        );

        engine.set_music_gain(0.0);
        assert!(rms(&engine) < 1e-6, "music volume 0 silences the preview");
    }

    #[test]
    fn test_preview_plays_a_stream_and_retunes_from_the_whole_song() {
        let engine = AudioEngine::new_offline(44100, None);
        engine
            .preview_play(fixture_path(), None, Some(1000.0), None, None)
            .unwrap();
        {
            let state = engine.inner.preview_state.lock();
            assert!(state.current.is_some());
            assert!(
                state.source.is_none(),
                "Streaming doesn't decode the whole song"
            );
            assert_eq!(state.stream_path, Some(fixture_path()));
        }

        // The key it already has needs no decode.
        engine.preview_set_key(0).unwrap();
        assert!(engine.inner.preview_state.lock().source.is_none());

        let frame_before = engine
            .inner
            .preview_state
            .lock()
            .current
            .as_ref()
            .unwrap()
            .source_start_frame;
        engine.preview_set_key(2).unwrap();
        let state = engine.inner.preview_state.lock();
        assert!(state.source.is_some());
        assert!(state.stream_path.is_none());
        let current = state.current.as_ref().unwrap();
        assert_eq!(current.key_shift, 2);
        assert!(
            current.source_start_frame >= frame_before,
            "Retuning keeps the position"
        );
    }

    #[test]
    fn test_preview_falls_back_to_the_full_decode_past_the_end() {
        let engine = AudioEngine::new_offline(44100, None);
        // Seeking past the end has nothing to stream, and must not fail or leave a stream behind.
        engine
            .preview_play(fixture_path(), None, Some(1e9), None, None)
            .unwrap();
        assert!(engine.inner.preview_state.lock().stream_path.is_none());
    }

    #[test]
    fn test_preview_of_a_missing_file_is_an_error() {
        let engine = AudioEngine::new_offline(44100, None);
        assert!(engine
            .preview_play("/no/such/file.mp3".to_string(), None, None, None, None)
            .is_err());
    }

    #[test]
    fn test_preview_stopped_before_download_finishes() {
        let engine = AudioEngine::new_offline(44100, None);
        let generation = engine.reserve_preview();
        engine.preview_stop();
        engine
            .play_reserved_preview(generation, fixture_path(), None, None, None, None)
            .unwrap();
        let state = engine.inner.preview_state.lock();
        assert!(state.current.is_none());
        assert!(state.stream_path.is_none());
    }

    #[test]
    fn test_overtaken_preview_play_does_not_start() {
        let engine = AudioEngine::new_offline(44100, None);
        let source = Arc::new(DecodedPreviewSource::new_raw(
            "a".to_string(),
            None,
            vec![0.5; 44100],
            44100,
            None,
        ));

        let generation = engine
            .inner
            .preview_generation
            .fetch_add(1, Ordering::SeqCst)
            + 1;
        engine.preview_stop();
        engine.install_preview(
            source,
            generation,
            0.0,
            0,
            None,
            crate::loudness::UNMEASURED_SONG_GAIN,
        );

        assert!(engine.inner.preview_state.lock().current.is_none());
    }

    #[test]
    fn test_preview_vocal_volume_levels() {
        let sample_rate: u32 = 44100;
        let num_frames = (sample_rate * 2) as usize;
        let backing_samples = vec![0.4f32; num_frames * 2];
        let vocals_samples = vec![0.3f32; num_frames * 2];

        // 1. Vocal level 0.0 has no vocal signal in its output
        let source_zero = Arc::new(DecodedPreviewSource::new_raw(
            "b.wav".to_string(),
            Some("v.wav".to_string()),
            backing_samples.clone(),
            sample_rate,
            Some(vocals_samples.clone()),
        ));
        let mut state_zero = PreviewState::new();
        state_zero.play(source_zero, 0.0, 0, Some(0.0), sample_rate);
        for _ in 0..sample_rate {
            let _ = state_zero.render_frame(sample_rate);
        }
        for _ in 0..100 {
            let (l, r) = state_zero.render_frame(sample_rate);
            assert!(
                (l - 0.4).abs() < 1e-4,
                "Expected backing only (0.4), got {}",
                l
            );
            assert!(
                (r - 0.4).abs() < 1e-4,
                "Expected backing only (0.4), got {}",
                r
            );
        }

        // 2. Vocal level 1.0 has full vocal signal (0.4 + 0.3 = 0.7)
        let source_full = Arc::new(DecodedPreviewSource::new_raw(
            "b.wav".to_string(),
            Some("v.wav".to_string()),
            backing_samples.clone(),
            sample_rate,
            Some(vocals_samples.clone()),
        ));
        let mut state_full = PreviewState::new();
        state_full.play(source_full, 0.0, 0, Some(1.0), sample_rate);
        for _ in 0..sample_rate {
            let _ = state_full.render_frame(sample_rate);
        }
        for _ in 0..100 {
            let (l, r) = state_full.render_frame(sample_rate);
            assert!((l - 0.7).abs() < 1e-4, "Expected full mix (0.7), got {}", l);
            assert!((r - 0.7).abs() < 1e-4, "Expected full mix (0.7), got {}", r);
        }

        // 3. Default (None) has vocals as today (same as 1.0)
        let source_default = Arc::new(DecodedPreviewSource::new_raw(
            "b.wav".to_string(),
            Some("v.wav".to_string()),
            backing_samples,
            sample_rate,
            Some(vocals_samples),
        ));
        let mut state_default = PreviewState::new();
        state_default.play(source_default, 0.0, 0, None, sample_rate);
        for _ in 0..sample_rate {
            let _ = state_default.render_frame(sample_rate);
        }
        for _ in 0..100 {
            let (l, r) = state_default.render_frame(sample_rate);
            assert!(
                (l - 0.7).abs() < 1e-4,
                "Expected default full mix (0.7), got {}",
                l
            );
            assert!(
                (r - 0.7).abs() < 1e-4,
                "Expected default full mix (0.7), got {}",
                r
            );
        }
    }

    #[test]
    fn test_preview_set_vocal_volume_live_change_without_restart() {
        let sample_rate: u32 = 44100;
        let num_frames = (sample_rate * 3) as usize;
        let backing_samples = vec![0.4f32; num_frames * 2];
        let vocals_samples = vec![0.3f32; num_frames * 2];

        let source = Arc::new(DecodedPreviewSource::new_raw(
            "b.wav".to_string(),
            Some("v.wav".to_string()),
            backing_samples,
            sample_rate,
            Some(vocals_samples),
        ));
        let mut state = PreviewState::new();
        state.play(source, 0.0, 0, Some(1.0), sample_rate);

        // Render past fade-in
        for _ in 0..sample_rate {
            let _ = state.render_frame(sample_rate);
        }
        let (l_before, _) = state.render_frame(sample_rate);
        assert!((l_before - 0.7).abs() < 1e-4);

        let pos_before = state.current.as_ref().unwrap().read_pos;

        // Change vocal volume live to 0.5: smooths over 20 ms without restart
        state.set_vocal_volume(0.5);

        for _ in 0..ms_to_frames(25.0, sample_rate) {
            let _ = state.render_frame(sample_rate);
        }

        let (l_after, _) = state.render_frame(sample_rate);
        let pos_after = state.current.as_ref().unwrap().read_pos;

        // 0.4 backing + 0.3 * 0.5 vocals = 0.55
        assert!(
            (l_after - 0.55).abs() < 1e-4,
            "Expected 0.55 mix, got {}",
            l_after
        );
        assert!(
            pos_after > pos_before,
            "Read position must advance and not restart (pos_before={}, pos_after={})",
            pos_before,
            pos_after
        );
    }

    #[test]
    fn test_silence_mutes_everything_still_playing() {
        let engine = AudioEngine::new_offline(48000, None);
        let backing = StreamingAudio {
            sample_rate: 48000,
            samples: Arc::new(parking_lot::RwLock::new(vec![1.0f32; 48000 * 2])),
            decoded_frames: Arc::new(AtomicUsize::new(48000)),
            is_finished: Arc::new(AtomicBool::new(false)),
            total_frames: Arc::new(AtomicUsize::new(48000)),
        };
        let session = Arc::new(SongSession::new(backing, None, 0.0, 0.0));
        session.play();
        engine.attach_song(Arc::clone(&session));

        let mut prime = vec![0.0f32; 4800 * 2]; // 100 ms
        engine.render_samples(&mut prime);
        assert!(prime[prime.len() - 2] > 0.5, "Song plays before silence");

        // The song is never paused: silence alone must stop what is heard.
        engine.silence();
        let mut fade = vec![0.0f32; 2400 * 2]; // 50 ms, past the 20 ms ramp and the lookahead
        engine.render_samples(&mut fade);
        let mut after = vec![1.0f32; 4800 * 2];
        engine.render_samples(&mut after);
        let peak = after.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(
            peak < 1e-4,
            "Output must be silent after silence(), peak {peak}"
        );
        assert!(
            fade[0].abs() > 0.1,
            "Silence fades out instead of cutting at once, first sample {}",
            fade[0]
        );
    }

    #[test]
    fn test_output_open_fades_in_master() {
        let engine = AudioEngine::new_offline(48000, None);
        let backing_samples = Arc::new(parking_lot::RwLock::new(vec![1.0f32; 48000 * 2]));
        let backing = StreamingAudio {
            sample_rate: 48000,
            samples: backing_samples,
            decoded_frames: Arc::new(AtomicUsize::new(48000)),
            is_finished: Arc::new(AtomicBool::new(false)),
            total_frames: Arc::new(AtomicUsize::new(48000)),
        };
        let session = Arc::new(SongSession::new(backing, None, 0.0, 0.0));
        session.play();
        engine.attach_song(Arc::clone(&session));

        // Render past the song's initial transport fade-in (15 ms)
        let mut prime = vec![0.0f32; 4800 * 2]; // 100 ms
        engine.render_samples(&mut prime);

        let mut buf = vec![0.0f32; 100]; // 50 frames
        engine.render_samples(&mut buf);
        assert!(
            buf[0] > 0.5,
            "Song is at full volume once transport fade-in completes"
        );

        // Simulate output device reopen setting output_needs_fade_in
        engine
            .inner
            .output_needs_fade_in
            .store(true, Ordering::SeqCst);
        let mut buf2 = vec![0.0f32; 256 * 2]; // 256 frames (exceeds 72-frame lookahead)
        engine.render_samples(&mut buf2);
        assert!(
            buf2[0] < 0.002,
            "First sample after output stream build must start near 0.0, got {}",
            buf2[0]
        );
        let last = buf2.len() - 2;
        assert!(buf2[last] > buf2[0], "Samples must ramp up over time");
    }

    #[test]
    fn test_preview_set_key_preserves_vocal_volume() {
        let sample_rate: u32 = 44100;
        let num_frames = (sample_rate * 3) as usize;
        let backing_samples = vec![0.4f32; num_frames * 2];
        let vocals_samples = vec![0.3f32; num_frames * 2];

        let source = Arc::new(DecodedPreviewSource::new_raw(
            "b.wav".to_string(),
            Some("v.wav".to_string()),
            backing_samples,
            sample_rate,
            Some(vocals_samples),
        ));
        let mut state = PreviewState::new();
        state.play(source, 0.0, 0, Some(0.3), sample_rate);

        // Retune to +2 while vocal level is 0.3
        state
            .set_key(2, sample_rate)
            .expect("set_key should succeed");
        let current = state.current.as_ref().unwrap();
        assert_eq!(current.key_shift, 2);
        let current_gain = f32::from_bits(current.vocal_gain.load(Ordering::Relaxed));
        assert!(
            (current_gain - 0.3).abs() < 1e-6,
            "Expected vocal gain 0.3 after retune, got {}",
            current_gain
        );
        assert!(
            current.vocals.is_some(),
            "Retuned slot must retain vocal track"
        );
    }

    #[test]
    fn test_preview_set_vocal_volume_noop_when_not_playing() {
        let engine = AudioEngine::new_offline(44100, None);
        // Calling when nothing plays does nothing and does not panic
        engine.preview_set_vocal_volume(0.5);

        // Starting a preview with None afterwards still plays at default 1.0
        let source = Arc::new(DecodedPreviewSource::new_raw(
            "b.wav".to_string(),
            Some("v.wav".to_string()),
            vec![0.4f32; 44100 * 2],
            44100,
            Some(vec![0.3f32; 44100 * 2]),
        ));
        let mut state = PreviewState::new();
        state.play(source, 0.0, 0, None, 44100);
        let gain = f32::from_bits(state.vocal_gain.load(Ordering::Relaxed));
        assert_eq!(gain, 1.0);
    }

    #[test]
    fn test_simulate_output_loss_offline() {
        let engine = AudioEngine::new_offline(44100, None);
        let events = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let events_clone = Arc::clone(&events);

        engine.on_output_state_changed(move |state| {
            events_clone.lock().push(state);
        });

        assert!(!engine.is_output_lost());
        engine.simulate_output_loss(true);
        assert!(engine.is_output_lost());
        assert_eq!(*events.lock(), vec![AudioOutputStatus::Lost]);

        // Simulating loss again doesn't duplicate event
        engine.simulate_output_loss(true);
        assert_eq!(*events.lock(), vec![AudioOutputStatus::Lost]);

        // Ending simulation restores
        engine.simulate_output_loss(false);
        assert!(!engine.is_output_lost());
        assert_eq!(
            *events.lock(),
            vec![AudioOutputStatus::Lost, AudioOutputStatus::Restored]
        );
    }

    /// Tests that open real audio devices run only with `ENCORE_AUDIO_DEVICE_TESTS=1`.
    fn device_tests_enabled() -> bool {
        std::env::var("ENCORE_AUDIO_DEVICE_TESTS").is_ok_and(|v| v == "1")
    }

    #[test]
    fn test_simulate_output_loss_with_engine() {
        // Opens the real output device, which is audible on many machines: opt-in only.
        if !device_tests_enabled() {
            return;
        }
        if crate::host::AudioHost::open()
            .default_output_device()
            .is_none()
        {
            return;
        }

        let engine = match AudioEngine::new(None) {
            Ok(e) => e,
            Err(_) => return,
        };

        let events = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let events_clone = Arc::clone(&events);
        engine.on_output_state_changed(move |state| {
            events_clone.lock().push(state);
        });

        // Wait until initial output stream is active
        let start = std::time::Instant::now();
        while engine.inner.current_device_id.lock().is_none()
            && start.elapsed() < std::time::Duration::from_millis(1000)
        {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if engine.inner.current_device_id.lock().is_none() {
            return;
        }

        engine.simulate_output_loss(true);
        let start = std::time::Instant::now();
        while events.lock().is_empty() && start.elapsed() < std::time::Duration::from_millis(1000) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        assert_eq!(
            events.lock().first().copied(),
            Some(AudioOutputStatus::Lost)
        );

        // Restore output loss
        engine.simulate_output_loss(false);
        let start = std::time::Instant::now();
        while events.lock().len() < 2 && start.elapsed() < std::time::Duration::from_millis(600) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        // If a default output device exists on this host, it will restore
        if events.lock().len() >= 2 {
            assert_eq!(events.lock()[1], AudioOutputStatus::Restored);
        }
    }

    #[test]
    fn test_device_change_reopen_emits_nothing_and_song_continues() {
        // Opens the real output device, which is audible on many machines: opt-in only.
        if !device_tests_enabled() {
            return;
        }
        if crate::host::AudioHost::open()
            .default_output_device()
            .is_none()
        {
            return;
        }

        let engine = match AudioEngine::new(None) {
            Ok(e) => e,
            Err(_) => return,
        };

        let events = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let events_clone = Arc::clone(&events);
        engine.on_output_state_changed(move |state| {
            events_clone.lock().push(state);
        });

        // Wait until initial output stream is active
        let start = std::time::Instant::now();
        while engine.inner.current_device_id.lock().is_none()
            && start.elapsed() < std::time::Duration::from_millis(1000)
        {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if engine.inner.current_device_id.lock().is_none() {
            return;
        }

        // Silence: the test only checks that the song survives a reopen.
        let backing_samples = Arc::new(parking_lot::RwLock::new(vec![0.0f32; 48000 * 2]));
        let backing = StreamingAudio {
            sample_rate: 48000,
            samples: backing_samples,
            decoded_frames: Arc::new(AtomicUsize::new(48000)),
            is_finished: Arc::new(AtomicBool::new(false)),
            total_frames: Arc::new(AtomicUsize::new(48000)),
        };

        let session = Arc::new(SongSession::new(backing, None, 0.5, 0.0));
        session.play();
        engine.attach_song(Arc::clone(&session));

        // Trigger reopen as happens on output device switch
        engine.inner.need_reopen.store(true, Ordering::SeqCst);
        engine.inner.worker_wake.notify_all();

        std::thread::sleep(std::time::Duration::from_millis(100));

        // Reopening an active device emits no loss/restored events
        assert!(
            events.lock().is_empty(),
            "Changing/reopening output device must emit no output state events"
        );
        // And song continues playing with session attached
        assert!(session.is_playing.load(Ordering::Relaxed));
        assert!(engine.inner.song_session.lock().is_some());
    }

    #[test]
    fn test_rt_drop_worker_running_before_first_render() {
        let _guard = RT_DROP_TEST_MUTEX.lock();
        let engine = AudioEngine::new_offline(48000, None);
        assert!(
            crate::rt_drop::is_initialized(),
            "rt_drop worker must be running immediately upon engine creation, before any render"
        );
        let mut buf = [0.0f32; 256 * 2];
        engine.render_samples(&mut buf);
    }

    #[test]
    fn test_preview_set_key_does_not_hold_lock_while_building() {
        let _guard = RT_DROP_TEST_MUTEX.lock();
        let engine = AudioEngine::new_offline(48000, None);
        let sample_rate = 48000;
        let num_frames = sample_rate * 2;
        let mut sine_samples = Vec::with_capacity(num_frames * 2);
        for i in 0..num_frames {
            let t = i as f32 / sample_rate as f32;
            let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.7;
            sine_samples.push(s);
            sine_samples.push(s);
        }

        let source = Arc::new(DecodedPreviewSource::new_raw(
            "key_building_test.wav".to_string(),
            None,
            sine_samples,
            sample_rate as u32,
            None,
        ));

        let generation = engine.inner.preview_generation.load(Ordering::SeqCst);
        engine.install_preview(
            source,
            generation,
            0.0,
            0,
            None,
            crate::loudness::UNMEASURED_SONG_GAIN,
        );

        let engine_clone = Arc::clone(&engine);
        let hook_called = Arc::new(AtomicBool::new(false));
        let hook_called_clone = Arc::clone(&hook_called);
        let lock_acquired = Arc::new(AtomicBool::new(false));
        let lock_acquired_clone = Arc::clone(&lock_acquired);

        set_preview_slot_build_hook(move || {
            hook_called_clone.store(true, Ordering::SeqCst);
            if engine_clone.inner.preview_state.try_lock().is_some() {
                lock_acquired_clone.store(true, Ordering::SeqCst);
            }
        });

        engine.preview_set_key(2).expect("preview_set_key failed");
        clear_preview_slot_build_hook();

        assert!(
            hook_called.load(Ordering::SeqCst),
            "PreviewSlot build hook should have been called during preview_set_key"
        );
        assert!(
            lock_acquired.load(Ordering::SeqCst),
            "preview_state must be unlocked while PreviewSlot::new runs"
        );

        let mut buf = [0.0f32; 256 * 2];
        engine.render_samples(&mut buf);
        assert!(
            buf.iter().any(|&s| s.abs() > 0.0),
            "engine should render samples after preview key change"
        );
    }

    /// `debug_state` and the audio callback both take `preview_state`, `sfx_state` and `mixer_state`.
    /// Running them against each other must not deadlock (ABBA lock order between them).
    #[test]
    fn test_debug_state_and_render_do_not_deadlock() {
        let engine = AudioEngine::new_offline(44100, None);
        let render_engine = Arc::clone(&engine);
        let debug_engine = Arc::clone(&engine);
        let (done_tx, done_rx) = std::sync::mpsc::channel::<&'static str>();

        let render_done = done_tx.clone();
        let render = std::thread::spawn(move || {
            let mut buf = vec![0.0f32; 512 * 2];
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while std::time::Instant::now() < deadline {
                render_engine.inner.render_at(&mut buf, None);
            }
            let _ = render_done.send("render_at");
        });

        let debug = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while std::time::Instant::now() < deadline {
                let _ = debug_engine.debug_state();
            }
            let _ = done_tx.send("debug_state");
        });

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        for _ in 0..2 {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            done_rx.recv_timeout(remaining).expect(
                "render_at and debug_state did not both return within 10 s (lock-order deadlock)",
            );
        }
        render.join().expect("render thread panicked");
        debug.join().expect("debug thread panicked");
    }

    static RT_DROP_TEST_MUTEX: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

    #[test]
    fn test_finished_preview_slot_dropped_on_rt_drop_thread() {
        let _guard = RT_DROP_TEST_MUTEX.lock();
        let test_thread_id = std::thread::current().id();
        let dropped_slot_thread = Arc::new(parking_lot::Mutex::new(None));
        let dropped_clone = Arc::clone(&dropped_slot_thread);

        crate::rt_drop::set_drop_hook(move |tid, garbage| {
            if matches!(garbage, crate::rt_drop::Garbage::Slot(_)) {
                *dropped_clone.lock() = Some(tid);
            }
        });

        let sample_rate: u32 = 44100;
        let num_frames = 200; // ~4.5 ms of audio
        let mut samples = Vec::with_capacity(num_frames * 2);
        for _ in 0..num_frames {
            samples.push(0.5);
            samples.push(0.5);
        }

        let source = Arc::new(DecodedPreviewSource::new_raw(
            "short_slot.wav".to_string(),
            None,
            samples,
            sample_rate,
            None,
        ));

        let mut state = PreviewState::new();
        state.play(source, 0.0, 0, None, sample_rate);

        // Render past the end so the slot finishes
        for _ in 0..300 {
            let _ = state.render_frame(sample_rate);
        }

        let start = std::time::Instant::now();
        while dropped_slot_thread.lock().is_none()
            && start.elapsed() < std::time::Duration::from_millis(1000)
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        crate::rt_drop::clear_drop_hook();

        let drop_tid = dropped_slot_thread
            .lock()
            .expect("finished preview slot should have been received by rt_drop thread");
        assert_ne!(
            drop_tid, test_thread_id,
            "finished preview slot must be dropped on rt_drop thread, not the rendering thread"
        );
    }

    #[test]
    fn test_five_key_changes_20ms_apart_drop_on_rt_drop_thread() {
        let _guard = RT_DROP_TEST_MUTEX.lock();
        let test_thread_id = std::thread::current().id();
        let dropped_sessions = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let dropped_clone = Arc::clone(&dropped_sessions);

        crate::rt_drop::set_drop_hook(move |tid, garbage| {
            if matches!(garbage, crate::rt_drop::Garbage::Session(_)) {
                dropped_clone.lock().push(tid);
            }
        });

        let engine = AudioEngine::new_offline(48_000, None);
        let raw = crate::playback::RawSongAudio {
            sample_rate: 48_000,
            backing: Arc::new(vec![0.5f32; 48_000 * 2 * 6]),
            vocals: None,
        };
        let (b, v) = crate::playback::open_audio_streams_from_raw(&raw, 0, 0.0);
        let session = Arc::new(SongSession::new(b, v, 0.0, 0.0));
        session.play();
        engine.attach_song(Arc::clone(&session));

        let mut buf = vec![0.0f32; 256 * 2];
        let mut render_ms = |ms: f32| {
            let frames = (ms / 1000.0 * 48_000.0) as usize;
            let mut done = 0;
            while done < frames {
                let n = 256.min(frames - done);
                engine.render_samples(&mut buf[..n * 2]);
                done += n;
            }
        };

        render_ms(100.0);

        for key in 1..=5 {
            let (b, v) =
                crate::playback::open_audio_streams_from_raw(&raw, key, session.get_position_ms());
            engine.attach_song(Arc::new(session.with_audio(b, v)));
            render_ms(20.0);
        }
        render_ms(300.0);

        let start = std::time::Instant::now();
        while dropped_sessions.lock().is_empty()
            && start.elapsed() < std::time::Duration::from_millis(1000)
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        crate::rt_drop::clear_drop_hook();

        let tids = dropped_sessions.lock().clone();
        assert!(
            !tids.is_empty(),
            "sessions should have been dropped via rt_drop"
        );
        for tid in tids {
            assert_ne!(
                tid, test_thread_id,
                "SongSession must be dropped on rt_drop thread, not the rendering thread"
            );
        }
    }
}

#[cfg(test)]
mod voice_latency_tests {
    use super::*;
    use crate::voice::VoiceRing;

    const SR: u32 = 48_000;

    /// Above 60 ms of output latency the voice bus is silent and the state says why.
    #[test]
    fn voice_bus_mutes_above_60_ms_output_latency_and_says_why() {
        let engine = AudioEngine::new_offline(SR, None);
        let ring = Arc::new(VoiceRing::new(65_536));
        // The mic feeds the ring as the output reads it, 256 frames per block.
        let mut next = 0usize;
        let mut feed = |ring: &VoiceRing| {
            let block: Vec<f32> = (next..next + 256)
                .flat_map(|i| {
                    let v = (i as f32 * 1000.0 * std::f32::consts::TAU / SR as f32).sin() * 0.5;
                    [v, v]
                })
                .collect();
            next += 256;
            ring.push(&block);
        };
        for _ in 0..4 {
            feed(&ring);
        }
        engine
            .attach_voice(Arc::clone(&ring), SR, 1024)
            .expect("a free slot");

        let mut buf = vec![0.0f32; 512];
        for _ in 0..40 {
            feed(&ring);
            engine
                .inner
                .render_at(&mut buf, Some(std::time::Duration::from_millis(10)));
        }
        let heard = buf.iter().fold(0f32, |m, s| m.max(s.abs()));
        assert!(heard > 0.3, "voice heard at 10 ms of latency: peak {heard}");
        assert!(engine.debug_state().voice_bus.muted_reason.is_none());

        for _ in 0..40 {
            feed(&ring);
            engine
                .inner
                .render_at(&mut buf, Some(std::time::Duration::from_millis(80)));
        }
        let state = engine.debug_state();
        let reason = state.voice_bus.muted_reason.expect("muted reason at 80 ms");
        // 80 ms of backend latency plus the limiter's lookahead.
        assert!(
            reason.starts_with("output latency 8") && reason.ends_with("is above 60 ms"),
            "reason: {reason}"
        );
        assert!(
            buf.iter().all(|&s| s == 0.0),
            "voice bus silent at 80 ms of latency"
        );
    }
}

#[cfg(test)]
mod live_wait_position_tests {
    use super::*;
    use crate::playback::LiveStems;

    const SR: u32 = 44_100;

    /// While a seek waits for the live split, the reported position is one exact value. Counting the
    /// time since the last audio block moved it by a few ms between blocks, and the notes wiggled.
    #[test]
    fn a_waiting_seek_reports_one_exact_position_at_any_output_latency() {
        let engine = AudioEngine::new_offline(SR, None);
        let total = SR as usize * 8;
        let mix = [vec![0.1f32; total], vec![0.1f32; total]];
        let live = LiveStems::from_planar_mix(&mix, SR);
        let session = live.create_session(1.0, 0.0);
        session.play();
        engine.attach_song(Arc::clone(&session));
        let latency = Some(std::time::Duration::from_millis(40));
        let mut buf = vec![0.0f32; 512];
        for _ in 0..4 {
            engine.inner.render_at(&mut buf, latency);
        }
        session.seek(3000.0);
        for _ in 0..8 {
            engine.inner.render_at(&mut buf, latency);
        }
        assert!(
            session.state(1.0).waiting_for_split,
            "the seek waits: nothing is split there"
        );
        let first = session.state(1.0).position_ms;
        for _ in 0..10 {
            engine.inner.render_at(&mut buf, latency);
            std::thread::sleep(std::time::Duration::from_millis(3));
            assert_eq!(
                session.state(1.0).position_ms,
                first,
                "the position holds exactly while waiting"
            );
        }
    }
}
