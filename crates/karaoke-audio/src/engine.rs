use crate::dsp::soft_clip;
use crate::input::AudioDeviceInfo;
use crate::playback::{decode_all_interleaved, open_audio_stream_with_pitch, AudioClock, PlaybackState, StreamingAudio};
use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::StreamConfig;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;

const NAVIGATE_WAV: &[u8] = include_bytes!("../assets/ui-sounds/navigate.wav");
const CONFIRM_WAV: &[u8] = include_bytes!("../assets/ui-sounds/confirm.wav");
const CANCEL_WAV: &[u8] = include_bytes!("../assets/ui-sounds/cancel.wav");
const TAB_WAV: &[u8] = include_bytes!("../assets/ui-sounds/tab.wav");
const TOGGLE_WAV: &[u8] = include_bytes!("../assets/ui-sounds/toggle.wav");
const START_WAV: &[u8] = include_bytes!("../assets/ui-sounds/start.wav");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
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
        Self { sample_rate: out_sample_rate, sounds }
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

        // 1. Check for custom override in <app_data_dir>/ui-sounds/<kind>.<ext>
        if let Some(data_dir) = app_data_dir {
            let sounds_dir = data_dir.join("ui-sounds");
            if sounds_dir.is_dir() {
                for ext in ["wav", "flac", "ogg"] {
                    let candidate = sounds_dir.join(format!("{}.{}", stem, ext));
                    if candidate.is_file() {
                        match decode_all_interleaved(&candidate) {
                            Ok((src_rate, samples)) => {
                                tracing::info!("Loaded custom UI sound override for '{}' from {:?}", stem, candidate);
                                return resample_linear(&samples, src_rate, out_sample_rate);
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
            resample_linear(&samples, src_rate, out_sample_rate)
        } else {
            Vec::new()
        }
    }

    pub fn get(&self, kind: UiSoundKind) -> Option<Arc<Vec<f32>>> {
        self.sounds.get(&kind).cloned()
    }
}

pub struct SfxVoice {
    pub buffer: Arc<Vec<f32>>,
    pub current_frame: usize,
}

pub struct SfxState {
    pub voices: Vec<SfxVoice>,
}

impl SfxState {
    pub fn new() -> Self {
        Self {
            voices: Vec::with_capacity(4),
        }
    }

    pub fn play(&mut self, buffer: Arc<Vec<f32>>) {
        if self.voices.len() >= 4 {
            self.voices.remove(0); // Cap polyphony at 4
        }
        self.voices.push(SfxVoice {
            buffer,
            current_frame: 0,
        });
    }

    pub fn render_frame(&mut self) -> (f32, f32) {
        let mut l = 0.0f32;
        let mut r = 0.0f32;

        self.voices.retain_mut(|v| {
            let total_frames = v.buffer.len() / 2;
            if v.current_frame < total_frames {
                l += v.buffer[v.current_frame * 2];
                r += v.buffer[v.current_frame * 2 + 1];
                v.current_frame += 1;
                v.current_frame < total_frames
            } else {
                false
            }
        });

        (l, r)
    }
}

pub struct PreviewSlot {
    pub backing: StreamingAudio,
    pub vocals: Option<StreamingAudio>,
    pub read_pos: f64,
    pub sample_rate: u32,
    pub fade_in_remaining: usize,
    pub fade_in_total: usize,
    pub fade_out_remaining: Option<usize>,
    pub fade_out_total: usize,
}

impl PreviewSlot {
    pub fn new(
        backing: StreamingAudio,
        vocals: Option<StreamingAudio>,
        start_ms: f64,
        out_sample_rate: u32,
    ) -> Self {
        let sample_rate = backing.sample_rate;
        let read_pos = (start_ms.max(0.0) / 1000.0) * sample_rate as f64;
        let fade_in_total = out_sample_rate as usize; // 1 second fade-in

        Self {
            backing,
            vocals,
            read_pos,
            sample_rate,
            fade_in_remaining: fade_in_total,
            fade_in_total,
            fade_out_remaining: None,
            fade_out_total: (0.3 * out_sample_rate as f64).round() as usize, // 300 ms crossfade
        }
    }

    pub fn start_fade_out(&mut self, out_sample_rate: u32) {
        let total = (0.3 * out_sample_rate as f64).round() as usize;
        self.fade_out_total = total;
        self.fade_out_remaining = Some(total);
    }

    pub fn is_finished(&self) -> bool {
        let idx = self.read_pos.floor() as usize;
        let b_frames = self.backing.decoded_frames.load(Ordering::Relaxed);
        let b_finished = self.backing.is_finished.load(Ordering::Relaxed);
        idx >= b_frames && b_finished
    }

    pub fn render_frame(&mut self, out_sample_rate: u32) -> (f32, f32) {
        let step = self.sample_rate as f64 / out_sample_rate as f64;
        let pos = self.read_pos;
        let idx0 = pos.floor() as usize;
        let frac = (pos - idx0 as f64) as f32;

        let b_lock = self.backing.samples.read();
        let b_frames = self.backing.decoded_frames.load(Ordering::Relaxed);

        let (b_l, b_r) = if idx0 < b_frames {
            let idx1 = (idx0 + 1).min(b_frames.saturating_sub(1));
            let l0 = b_lock.get(idx0 * 2).copied().unwrap_or(0.0);
            let r0 = b_lock.get(idx0 * 2 + 1).copied().unwrap_or(l0);
            let l1 = b_lock.get(idx1 * 2).copied().unwrap_or(l0);
            let r1 = b_lock.get(idx1 * 2 + 1).copied().unwrap_or(r0);
            (l0 * (1.0 - frac) + l1 * frac, r0 * (1.0 - frac) + r1 * frac)
        } else {
            (0.0, 0.0)
        };
        drop(b_lock);

        let (v_l, v_r) = if let Some(ref v) = self.vocals {
            let v_lock = v.samples.read();
            let v_frames = v.decoded_frames.load(Ordering::Relaxed);
            if idx0 < v_frames {
                let idx1 = (idx0 + 1).min(v_frames.saturating_sub(1));
                let l0 = v_lock.get(idx0 * 2).copied().unwrap_or(0.0);
                let r0 = v_lock.get(idx0 * 2 + 1).copied().unwrap_or(l0);
                let l1 = v_lock.get(idx1 * 2).copied().unwrap_or(l0);
                let r1 = v_lock.get(idx1 * 2 + 1).copied().unwrap_or(r0);
                (l0 * (1.0 - frac) + l1 * frac, r0 * (1.0 - frac) + r1 * frac)
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };

        self.read_pos += step;

        let mut mult = 1.0f32;

        // 1. Fade-in calculation (1.0s)
        if self.fade_in_remaining > 0 {
            mult *= 1.0 - (self.fade_in_remaining as f32 / self.fade_in_total as f32);
            self.fade_in_remaining = self.fade_in_remaining.saturating_sub(1);
        }

        // 2. Fade-out calculation (300ms)
        if let Some(ref mut rem) = self.fade_out_remaining {
            if *rem > 0 {
                mult *= *rem as f32 / self.fade_out_total as f32;
                *rem = rem.saturating_sub(1);
            } else {
                mult = 0.0;
            }
        }

        let l = (b_l + v_l) * mult;
        let r = (b_r + v_r) * mult;

        (l, r)
    }
}

pub struct PreviewState {
    pub current: Option<PreviewSlot>,
    pub crossfade: Option<PreviewSlot>,
}

impl PreviewState {
    pub fn new() -> Self {
        Self {
            current: None,
            crossfade: None,
        }
    }

    pub fn play(
        &mut self,
        backing: StreamingAudio,
        vocals: Option<StreamingAudio>,
        start_ms: f64,
        out_sample_rate: u32,
    ) {
        if let Some(mut old) = self.current.take() {
            old.start_fade_out(out_sample_rate);
            self.crossfade = Some(old);
        }
        self.current = Some(PreviewSlot::new(backing, vocals, start_ms, out_sample_rate));
    }

    pub fn stop(&mut self, out_sample_rate: u32) {
        if let Some(mut curr) = self.current.take() {
            curr.start_fade_out(out_sample_rate);
            self.crossfade = Some(curr);
        }
    }

    pub fn render_frame(&mut self, out_sample_rate: u32) -> (f32, f32) {
        let (cf_l, cf_r) = if let Some(ref mut slot) = self.crossfade {
            let out = slot.render_frame(out_sample_rate);
            if slot.fade_out_remaining == Some(0) || slot.is_finished() {
                self.crossfade = None;
            }
            out
        } else {
            (0.0, 0.0)
        };

        let (cur_l, cur_r) = if let Some(ref mut slot) = self.current {
            let out = slot.render_frame(out_sample_rate);
            if slot.is_finished() {
                self.current = None;
            }
            out
        } else {
            (0.0, 0.0)
        };

        (cf_l + cur_l, cf_r + cur_r)
    }
}

pub struct SongSession {
    pub backing: StreamingAudio,
    pub vocals: Option<StreamingAudio>,
    pub vocal_gain: Arc<AtomicU32>,
    pub current_frame: Arc<AtomicUsize>,
    pub read_pos: Arc<parking_lot::Mutex<f64>>,
    pub sample_rate: u32,
    pub is_playing: Arc<AtomicBool>,
    pub is_finished: Arc<AtomicBool>,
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
            vocal_gain: Arc::new(AtomicU32::new(initial_vocal_volume.clamp(0.0, 1.0).to_bits())),
            current_frame: Arc::new(AtomicUsize::new(initial_frame)),
            read_pos: Arc::new(parking_lot::Mutex::new(initial_frame as f64)),
            is_playing: Arc::new(AtomicBool::new(false)),
            is_finished: Arc::new(AtomicBool::new(false)),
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
        let target_frame = ((position_ms.max(0.0) / 1000.0) * self.sample_rate as f64).round() as usize;
        let total = self.backing.total_frames.load(Ordering::Relaxed);
        let max_frame = if total > 0 { total } else { usize::MAX };
        let clamped = target_frame.min(max_frame);

        self.current_frame.store(clamped, Ordering::SeqCst);
        *self.read_pos.lock() = clamped as f64;
        self.is_finished.store(false, Ordering::SeqCst);
    }

    pub fn set_vocal_volume(&self, volume: f32) {
        self.vocal_gain.store(volume.clamp(0.0, 1.0).to_bits(), Ordering::SeqCst);
    }

    pub fn vocal_volume(&self) -> f32 {
        f32::from_bits(self.vocal_gain.load(Ordering::Relaxed))
    }

    pub fn get_position_ms(&self) -> f64 {
        let frame = self.current_frame.load(Ordering::Relaxed);
        (frame as f64 / self.sample_rate as f64) * 1000.0
    }

    pub fn duration_ms(&self) -> f64 {
        self.backing.duration_ms()
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing.load(Ordering::Relaxed)
    }

    pub fn is_finished(&self) -> bool {
        self.is_finished.load(Ordering::Relaxed)
    }

    pub fn state(&self, master_volume: f32) -> PlaybackState {
        PlaybackState {
            position_ms: self.get_position_ms(),
            duration_ms: self.duration_ms(),
            is_playing: self.is_playing(),
            finished: self.is_finished(),
            vocal_volume: self.vocal_volume(),
            master_volume,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct BusGains {
    pub music: f32,
    pub preview: f32,
    pub sfx: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct AudioEngineState {
    pub active_sources: Vec<String>,
    pub bus_gains: BusGains,
    pub master_gain: f32,
    pub output_device: Option<String>,
}

pub struct EngineInner {
    pub running: AtomicBool,
    pub output_sample_rate: AtomicU32,
    pub master_gain: AtomicU32,
    pub music_gain: AtomicU32,
    pub preview_gain: AtomicU32,
    pub sfx_gain: AtomicU32,
    pub sfx_muted: AtomicBool,
    pub current_device_id: parking_lot::Mutex<Option<String>>,
    pub current_device_name: parking_lot::Mutex<Option<String>>,
    pub need_reopen: AtomicBool,
    pub song_session: parking_lot::Mutex<Option<Arc<SongSession>>>,
    pub preview_state: parking_lot::Mutex<PreviewState>,
    pub sfx_state: parking_lot::Mutex<SfxState>,
    pub ui_sounds: parking_lot::RwLock<UiSoundBuffers>,
    pub app_data_dir: Option<PathBuf>,
    pub input_device_listener: parking_lot::Mutex<Option<Box<dyn Fn(Vec<AudioDeviceInfo>) + Send + Sync + 'static>>>,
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
        tracing::info!("UI sounds resampled for new output rate {} Hz", sample_rate);
    }

    pub fn render(&self, data: &mut [f32]) {
        let out_sample_rate = self.output_sample_rate.load(Ordering::Relaxed);
        let master_gain = f32::from_bits(self.master_gain.load(Ordering::Relaxed));
        let music_gain = f32::from_bits(self.music_gain.load(Ordering::Relaxed));
        let preview_gain = f32::from_bits(self.preview_gain.load(Ordering::Relaxed));
        let sfx_gain = f32::from_bits(self.sfx_gain.load(Ordering::Relaxed));
        let sfx_muted = self.sfx_muted.load(Ordering::Relaxed);

        let num_frames = data.len() / 2;

        // 1. Prepare song session (music bus)
        let session_opt = self.song_session.lock().clone();
        let mut session_pos = session_opt.as_ref().map(|s| *s.read_pos.lock());

        // 2. Prepare preview state
        let mut preview_guard = self.preview_state.lock();

        // 3. Prepare SFX state
        let mut sfx_guard = self.sfx_state.lock();

        for i in 0..num_frames {
            // --- A. Music Bus ---
            let (mut music_l, mut music_r) = (0.0f32, 0.0f32);
            if let (Some(ref session), Some(ref mut pos)) = (&session_opt, &mut session_pos) {
                if session.is_playing.load(Ordering::Relaxed) {
                    let step = session.sample_rate as f64 / out_sample_rate as f64;
                    let idx0 = pos.floor() as usize;
                    let frac = (*pos - idx0 as f64) as f32;

                    let b_lock = session.backing.samples.read();
                    let b_frames = session.backing.decoded_frames.load(Ordering::Relaxed);

                    if idx0 < b_frames {
                        let idx1 = (idx0 + 1).min(b_frames.saturating_sub(1));
                        let b_l = b_lock.get(idx0 * 2).copied().unwrap_or(0.0);
                        let b_r = b_lock.get(idx0 * 2 + 1).copied().unwrap_or(b_l);
                        let b_l1 = b_lock.get(idx1 * 2).copied().unwrap_or(b_l);
                        let b_r1 = b_lock.get(idx1 * 2 + 1).copied().unwrap_or(b_r);
                        let b_interp_l = b_l * (1.0 - frac) + b_l1 * frac;
                        let b_interp_r = b_r * (1.0 - frac) + b_r1 * frac;

                        let vocal_gain = f32::from_bits(session.vocal_gain.load(Ordering::Relaxed));
                        let b_gain = 1.0 - (vocal_gain * 0.3);

                        let (v_interp_l, v_interp_r) = if let Some(ref v) = session.vocals {
                            let v_lock = v.samples.read();
                            let v_frames = v.decoded_frames.load(Ordering::Relaxed);
                            if idx0 < v_frames {
                                let v_idx1 = (idx0 + 1).min(v_frames.saturating_sub(1));
                                let vl0 = v_lock.get(idx0 * 2).copied().unwrap_or(0.0);
                                let vr0 = v_lock.get(idx0 * 2 + 1).copied().unwrap_or(vl0);
                                let vl1 = v_lock.get(v_idx1 * 2).copied().unwrap_or(vl0);
                                let vr1 = v_lock.get(v_idx1 * 2 + 1).copied().unwrap_or(vr0);
                                (vl0 * (1.0 - frac) + vl1 * frac, vr0 * (1.0 - frac) + vr1 * frac)
                            } else {
                                (0.0, 0.0)
                            }
                        } else {
                            (0.0, 0.0)
                        };

                        music_l = (b_interp_l * b_gain + v_interp_l * vocal_gain) * music_gain;
                        music_r = (b_interp_r * b_gain + v_interp_r * vocal_gain) * music_gain;

                        *pos += step;
                    } else if session.backing.is_finished.load(Ordering::Relaxed) {
                        session.is_finished.store(true, Ordering::SeqCst);
                    }
                }
            }

            // --- B. Preview Bus ---
            let (prev_raw_l, prev_raw_r) = preview_guard.render_frame(out_sample_rate);
            let prev_l = prev_raw_l * preview_gain;
            let prev_r = prev_raw_r * preview_gain;

            // --- C. SFX Bus ---
            let (sfx_raw_l, sfx_raw_r) = if sfx_muted { (0.0, 0.0) } else { sfx_guard.render_frame() };
            let sfx_l = sfx_raw_l * sfx_gain;
            let sfx_r = sfx_raw_r * sfx_gain;

            // --- D. Master Bus + Limiter ---
            if master_gain == 0.0 {
                // Strictly silent when muted
                data[i * 2] = 0.0;
                data[i * 2 + 1] = 0.0;
            } else {
                let mix_l = (music_l + prev_l + sfx_l) * master_gain;
                let mix_r = (music_r + prev_r + sfx_r) * master_gain;

                data[i * 2] = soft_clip(mix_l).clamp(-1.0, 1.0);
                data[i * 2 + 1] = soft_clip(mix_r).clamp(-1.0, 1.0);
            }
        }

        // Write back updated music position
        if let (Some(ref session), Some(pos)) = (&session_opt, session_pos) {
            *session.read_pos.lock() = pos;
            session.current_frame.store(pos.round() as usize, Ordering::Relaxed);
        }
    }
}

pub struct AudioEngine {
    inner: Arc<EngineInner>,
    _worker: parking_lot::Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.inner.running.store(false, Ordering::SeqCst);
        if let Some(h) = self._worker.lock().take() {
            let _ = h.join();
        }
    }
}

impl AudioEngine {
    pub fn new_offline(output_sample_rate: u32, app_data_dir: Option<&Path>) -> Arc<Self> {
        let is_muted = std::env::var("AURA_MUTE").map(|v| v == "1" || v == "true").unwrap_or(false)
            || std::env::args().any(|a| a == "--no-audio" || a == "--mute");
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
            current_device_id: parking_lot::Mutex::new(None),
            current_device_name: parking_lot::Mutex::new(Some("Offline Renderer".to_string())),
            need_reopen: AtomicBool::new(false),
            song_session: parking_lot::Mutex::new(None),
            preview_state: parking_lot::Mutex::new(PreviewState::new()),
            sfx_state: parking_lot::Mutex::new(SfxState::new()),
            ui_sounds: parking_lot::RwLock::new(ui_sounds),
            app_data_dir: app_data_dir.map(Path::to_path_buf),
            input_device_listener: parking_lot::Mutex::new(None),
        });

        Arc::new(Self {
            inner,
            _worker: parking_lot::Mutex::new(None),
        })
    }

    pub fn new(app_data_dir: Option<&Path>) -> Result<Arc<Self>> {
        let is_muted = std::env::var("AURA_MUTE").map(|v| v == "1" || v == "true").unwrap_or(false)
            || std::env::args().any(|a| a == "--no-audio" || a == "--mute");
        let initial_master_gain: f32 = if is_muted { 0.0 } else { 1.0 };

        let host = cpal::default_host();
        let default_device = host.default_output_device();
        let (initial_device_id, initial_device_name, output_sample_rate) = if let Some(ref dev) = default_device {
            let id = dev.id().ok().map(|i| i.to_string());
            let name = dev.description().map(|d| d.name().to_string()).unwrap_or_else(|_| dev.to_string());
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
            current_device_id: parking_lot::Mutex::new(initial_device_id),
            current_device_name: parking_lot::Mutex::new(initial_device_name),
            need_reopen: AtomicBool::new(false),
            song_session: parking_lot::Mutex::new(None),
            preview_state: parking_lot::Mutex::new(PreviewState::new()),
            sfx_state: parking_lot::Mutex::new(SfxState::new()),
            ui_sounds: parking_lot::RwLock::new(ui_sounds),
            app_data_dir: app_data_dir.map(Path::to_path_buf),
            input_device_listener: parking_lot::Mutex::new(None),
        });

        let inner_worker = Arc::clone(&inner);
        let worker_thread = std::thread::spawn(move || {
            let mut current_stream: Option<cpal::Stream> = None;
            let mut last_input_scan = std::time::Instant::now();
            let mut last_input_sig = String::new();
            let mut input_scan_interval = std::time::Duration::from_millis(2000);

            while inner_worker.running.load(Ordering::Relaxed) {
                let host = cpal::default_host();
                let def_dev_opt = host.default_output_device();
                let def_dev_id = def_dev_opt.as_ref().and_then(|d| d.id().ok()).map(|i| i.to_string());

                let cur_id = inner_worker.current_device_id.lock().clone();
                let need_reopen = inner_worker.need_reopen.swap(false, Ordering::SeqCst);
                let device_changed = def_dev_id != cur_id;

                if current_stream.is_none() || need_reopen || device_changed {
                    if let Some(old) = current_stream.take() {
                        drop(old);
                    }

                    if let Some(dev) = def_dev_opt {
                        let dev_id_str = dev.id().ok().map(|i| i.to_string());
                        let dev_name = dev.description().map(|d| d.name().to_string()).unwrap_or_else(|_| dev.to_string());

                        let config_res = dev.default_output_config();
                        if let Ok(def_cfg) = config_res {
                            let sample_rate = def_cfg.sample_rate();
                            inner_worker.output_sample_rate.store(sample_rate, Ordering::Relaxed);
                            inner_worker.reload_ui_sounds_for_rate(sample_rate);

                            let config = StreamConfig {
                                channels: 2,
                                sample_rate,
                                buffer_size: cpal::BufferSize::Default,
                            };

                            let inner_cb = Arc::clone(&inner_worker);
                            let stream_res = dev.build_output_stream(
                                config,
                                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                                    inner_cb.render(data);
                                },
                                {
                                    let inner_err = Arc::clone(&inner_worker);
                                    move |err| {
                                        tracing::warn!("CPAL audio output stream error: {:?}; scheduling reopen", err);
                                        inner_err.need_reopen.store(true, Ordering::SeqCst);
                                    }
                                },
                                None,
                            );

                            match stream_res {
                                Ok(stream) => {
                                    if let Err(e) = stream.play() {
                                        tracing::warn!("Failed to play output stream on {:?}: {}", dev_name, e);
                                    } else {
                                        tracing::info!("AudioEngine output stream active on '{}' ({} Hz)", dev_name, sample_rate);
                                        current_stream = Some(stream);
                                        *inner_worker.current_device_id.lock() = dev_id_str;
                                        *inner_worker.current_device_name.lock() = Some(dev_name);
                                    }
                                }
                                Err(e) => {
                                    tracing::warn!("Failed to build output stream on {:?}: {}", dev_name, e);
                                }
                            }
                        }
                    }
                }

                // Poll input devices for hot-plug / disconnect / fake mic changes
                if last_input_scan.elapsed() >= input_scan_interval {
                    let start = std::time::Instant::now();
                    last_input_scan = start;
                    if let Ok(devs) = crate::input::list_input_devices() {
                        let scan_duration = start.elapsed();
                        if scan_duration > input_scan_interval {
                            tracing::warn!(
                                "Input device enumeration took {:?}, backing off interval to {:?}",
                                scan_duration,
                                scan_duration * 2
                            );
                            input_scan_interval = scan_duration * 2;
                        } else if input_scan_interval > std::time::Duration::from_millis(2000) {
                            input_scan_interval = std::time::Duration::from_millis(2000);
                        }

                        let sig = devs
                            .iter()
                            .map(|d| format!("{}:{}:{}", d.id, d.name, d.max_channels))
                            .collect::<Vec<_>>()
                            .join(";");

                        if sig != last_input_sig {
                            last_input_sig = sig;
                            let listener = inner_worker.input_device_listener.lock();
                            if let Some(ref cb) = *listener {
                                cb(devs);
                            }
                        }
                    }
                }

                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });

        Ok(Arc::new(Self {
            inner,
            _worker: parking_lot::Mutex::new(Some(worker_thread)),
        }))
    }

    pub fn on_input_devices_changed<F>(&self, callback: F)
    where
        F: Fn(Vec<AudioDeviceInfo>) + Send + Sync + 'static,
    {
        *self.inner.input_device_listener.lock() = Some(Box::new(callback));
    }

    pub fn attach_song(&self, session: Arc<SongSession>) {
        *self.inner.song_session.lock() = Some(session);
    }

    pub fn detach_song(&self) {
        *self.inner.song_session.lock() = None;
    }

    pub fn song_position_ms(&self) -> Option<f64> {
        self.inner.song_session.lock().as_ref().map(|s| s.get_position_ms())
    }

    pub fn preview_play(
        &self,
        audio_path: String,
        vocals_path: Option<String>,
        start_ms: Option<f64>,
    ) -> Result<()> {
        let backing = open_audio_stream_with_pitch(&audio_path, 0)
            .with_context(|| format!("Failed to open preview audio: {}", audio_path))?;
        let vocals = vocals_path.and_then(|vp| open_audio_stream_with_pitch(vp, 0).ok());

        let out_rate = self.inner.output_sample_rate.load(Ordering::Relaxed);
        self.inner
            .preview_state
            .lock()
            .play(backing, vocals, start_ms.unwrap_or(0.0), out_rate);

        Ok(())
    }

    pub fn preview_stop(&self) {
        let out_rate = self.inner.output_sample_rate.load(Ordering::Relaxed);
        self.inner.preview_state.lock().stop(out_rate);
    }

    pub fn play_ui_sound(&self, kind: UiSoundKind) {
        if self.inner.sfx_muted.load(Ordering::Relaxed) {
            return;
        }
        let buf = self.inner.ui_sounds.read().get(kind);
        if let Some(buf) = buf {
            self.inner.sfx_state.lock().play(buf);
        }
    }

    pub fn set_ui_sound_config(&self, volume: Option<f32>, muted: Option<bool>) {
        if let Some(vol) = volume {
            self.inner.sfx_gain.store(vol.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
        if let Some(m) = muted {
            self.inner.sfx_muted.store(m, Ordering::Relaxed);
        }
    }

    pub fn set_master_gain(&self, gain: f32) {
        self.inner.master_gain.store(gain.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }

    pub fn master_gain(&self) -> f32 {
        f32::from_bits(self.inner.master_gain.load(Ordering::Relaxed))
    }

    pub fn set_music_gain(&self, gain: f32) {
        self.inner.music_gain.store(gain.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn music_gain(&self) -> f32 {
        f32::from_bits(self.inner.music_gain.load(Ordering::Relaxed))
    }

    pub fn debug_state(&self) -> AudioEngineState {
        let mut active_sources = Vec::new();

        if let Some(ref s) = *self.inner.song_session.lock() {
            if s.is_playing.load(Ordering::Relaxed) {
                active_sources.push("music".to_string());
            }
        }

        let preview_guard = self.inner.preview_state.lock();
        if preview_guard.current.is_some() || preview_guard.crossfade.is_some() {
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

        AudioEngineState {
            active_sources,
            bus_gains,
            master_gain,
            output_device,
        }
    }

    /// Internal helper exposing raw render method for headless/unit tests without opening CPAL hardware.
    pub fn render_samples(&self, data: &mut [f32]) {
        self.inner.render(data);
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
            assert!(!samples.is_empty(), "UI sound {:?} samples must not be empty", kind);
        }
    }

    #[test]
    fn test_ui_sounds_follow_output_rate_change() {
        let engine = AudioEngine::new_offline(48000, None);
        let len_48k = engine.inner.ui_sounds.read().get(UiSoundKind::Confirm).unwrap().len();

        engine.inner.reload_ui_sounds_for_rate(44100);
        let len_44k = engine.inner.ui_sounds.read().get(UiSoundKind::Confirm).unwrap().len();

        // Same duration at the new rate: length scales with 44.1 / 48
        let expected = len_48k as f64 * 44100.0 / 48000.0;
        assert!((len_44k as f64 - expected).abs() <= 4.0, "48k: {}, 44.1k: {}, expected ~{}", len_48k, len_44k, expected);
    }

    #[test]
    fn test_ui_sound_override_and_fallback() {
        let temp_dir = std::env::temp_dir().join(format!("aura_test_sound_override_{}", std::process::id()));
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
        assert_eq!(confirm_buf.len(), 200, "Should load custom confirm.wav override (200 samples)");

        // Delete override file
        std::fs::remove_file(&custom_file).unwrap();

        // Reload: should fall back to default embedded sound
        let buffers_fallback = UiSoundBuffers::load(48000, Some(&temp_dir));
        let fallback_buf = buffers_fallback.get(UiSoundKind::Confirm).unwrap();
        assert_ne!(fallback_buf.len(), 200, "Should fall back to default confirm.wav");

        let _ = std::fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_sfx_polyphony_capped_at_four() {
        let mut sfx = SfxState::new();
        let sample = Arc::new(vec![0.5f32; 100]);

        for _ in 0..10 {
            sfx.play(Arc::clone(&sample));
        }

        assert_eq!(sfx.voices.len(), 4, "SFX active voices must be capped at 4");
    }

    #[test]
    fn test_muted_audio_engine_produces_zero_samples_while_advancing_clock() {
        let engine = AudioEngine::new_offline(48000, None);
        engine.set_master_gain(0.0); // Muted

        let backing_samples = Arc::new(parking_lot::RwLock::new(vec![0.8f32; 200])); // 100 stereo frames
        let backing = StreamingAudio {
            sample_rate: 48000,
            samples: backing_samples,
            decoded_frames: Arc::new(AtomicUsize::new(100)),
            is_finished: Arc::new(AtomicBool::new(false)),
            total_frames: Arc::new(AtomicUsize::new(100)),
        };

        let session = Arc::new(SongSession::new(backing, None, 0.5, 0.0));
        session.play();
        engine.attach_song(Arc::clone(&session));

        let mut output_data = vec![999.0f32; 100]; // 50 frames
        engine.render_samples(&mut output_data);

        // 1. All output samples must be strictly zero
        assert!(output_data.iter().all(|&s| s == 0.0), "Muted audio output must contain only zero samples");

        // 2. Clock position must have advanced by 50 frames
        assert_eq!(session.current_frame.load(Ordering::Relaxed), 50, "Playback clock position must advance while muted");

        // Unmute and render next 50 frames
        engine.set_master_gain(1.0);
        engine.render_samples(&mut output_data);

        // 1. Output samples must be non-zero
        assert!(output_data.iter().any(|&s| s != 0.0), "Unmuted output must produce non-zero samples");

        // 2. Clock position must advance to 100
        assert_eq!(session.current_frame.load(Ordering::Relaxed), 100, "Clock must advance to 100 frames");
    }
}
