use anyhow::Context;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::StreamConfig;
use crossbeam_channel::Sender;
use encore_core::{PitchDetector, PitchResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

struct DebugRecordingSession {
    buffer: Vec<f32>,
    target_samples: usize,
    sample_rate: u32,
    /// Set by the audio callback once the buffer is handed to the writer thread.
    complete: bool,
    /// Hands the finished buffer and its sample rate to the writer thread. Sending never allocates.
    writer: Sender<(Vec<f32>, u32)>,
}

static DEBUG_SESSION: parking_lot::Mutex<Option<DebugRecordingSession>> =
    parking_lot::Mutex::new(None);

pub fn start_voice_debug_recording(duration_secs: f32, file_path: &str) -> Result<(), String> {
    let target_samples = (duration_secs.max(0.05) * 48000.0) as usize;
    // The writer thread is spawned here, off the audio callback, and waits for the finished buffer.
    let (writer, done) = crossbeam_channel::bounded::<(Vec<f32>, u32)>(1);
    let path = file_path.to_string();
    std::thread::Builder::new()
        .name("voice-debug-writer".to_string())
        .spawn(move || {
            if let Ok((buf, sr)) = done.recv() {
                if let Err(e) = write_wav_file(&path, &buf, sr) {
                    tracing::error!("Failed to write debug wav: {}", e);
                } else {
                    tracing::info!(
                        "Saved debug recording to {} ({} samples, {}Hz)",
                        path,
                        buf.len(),
                        sr
                    );
                }
            }
        })
        .map_err(|e| format!("Failed to spawn debug recording writer: {e}"))?;

    let mut lock = DEBUG_SESSION.lock();
    *lock = Some(DebugRecordingSession {
        buffer: Vec::with_capacity(target_samples),
        target_samples,
        sample_rate: 44100,
        complete: false,
        writer,
    });
    Ok(())
}

pub fn is_voice_debug_recording() -> bool {
    DEBUG_SESSION.lock().as_ref().is_some_and(|s| !s.complete)
}

pub fn write_wav_file(path: &str, samples: &[f32], sample_rate: u32) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::File::create(path)?;

    let num_samples = samples.len() as u32;
    let bits_per_sample: u16 = 16;
    let num_channels: u16 = 1;
    let byte_rate = sample_rate * num_channels as u32 * (bits_per_sample as u32 / 8);
    let block_align = num_channels * (bits_per_sample / 8);
    let data_chunk_size = num_samples * 2;
    let total_file_size = 36 + data_chunk_size;

    // RIFF Header
    file.write_all(b"RIFF")?;
    file.write_all(&total_file_size.to_le_bytes())?;
    file.write_all(b"WAVE")?;

    // fmt subchunk
    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&num_channels.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&bits_per_sample.to_le_bytes())?;

    // data subchunk
    file.write_all(b"data")?;
    file.write_all(&data_chunk_size.to_le_bytes())?;

    for &sample in samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let sample_i16 = (clamped * 32767.0) as i16;
        file.write_all(&sample_i16.to_le_bytes())?;
    }

    file.flush()?;
    Ok(())
}

/// Decode an audio file (e.g. WAV) to interleaved f32 samples using Symphonia.
pub fn read_audio_file<P: AsRef<std::path::Path>>(
    path: P,
) -> anyhow::Result<(Vec<f32>, u32, usize)> {
    use std::fs::File;
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let path_ref = path.as_ref();
    let file = File::open(path_ref)
        .with_context(|| format!("Failed to open audio file {:?}", path_ref))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path_ref.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &format_opts, &metadata_opts)
        .with_context(|| format!("Failed to probe audio format for {:?}", path_ref))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow::anyhow!("No valid audio track found in {:?}", path_ref))?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(1);

    let dec_opts = DecoderOptions::default();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &dec_opts)
        .with_context(|| "Failed to create audio decoder")?;

    let mut all_samples = Vec::new();
    let mut sample_buf = None;

    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id {
            continue;
        }

        if let Ok(decoded) = decoder.decode(&packet) {
            let cap = decoded.capacity();
            if sample_buf
                .as_ref()
                .map(|b: &SampleBuffer<f32>| b.capacity() < cap)
                .unwrap_or(true)
            {
                let spec = *decoded.spec();
                sample_buf = Some(SampleBuffer::<f32>::new(cap as u64, spec));
            }

            if let Some(buf) = sample_buf.as_mut() {
                buf.copy_interleaved_ref(decoded);
                all_samples.extend_from_slice(buf.samples());
            }
        }
    }

    Ok((all_samples, sample_rate, channels))
}

#[derive(Debug, Clone, Copy)]
pub struct FakeReplayClick {
    pub click_index: usize,
    pub output_time: std::time::Instant,
}

static FAKE_REPLAY_LISTENERS: parking_lot::RwLock<Vec<crossbeam_channel::Sender<FakeReplayClick>>> =
    parking_lot::RwLock::new(Vec::new());

pub fn broadcast_fake_replay_click(click_index: usize, output_time: std::time::Instant) {
    let msg = FakeReplayClick {
        click_index,
        output_time,
    };
    let listeners = FAKE_REPLAY_LISTENERS.read();
    for tx in listeners.iter() {
        let _ = tx.try_send(msg);
    }
}

pub type SampleTapCallback = Arc<dyn Fn(&[f32], u32, std::time::Instant) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct FakeMicSpec {
    pub id: String,
    pub name: String,
    pub path: String,
}

pub fn get_fake_mic_specs() -> Vec<FakeMicSpec> {
    #[cfg(any(debug_assertions, test))]
    {
        if let Ok(val) = std::env::var("ENCORE_FAKE_MICS") {
            return val
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .enumerate()
                .filter_map(|(idx, entry)| {
                    let id = format!("fake:{}", idx + 1);
                    let (name, path) = if let Some((n, p)) = entry.split_once('=') {
                        (n.trim().to_string(), p.trim().to_string())
                    } else {
                        ("Fake mic".to_string(), entry)
                    };
                    let is_replay = path.starts_with("replay:");
                    let p = std::path::Path::new(&path);
                    let resolved = if p.is_absolute() || p.exists() {
                        p.to_path_buf()
                    } else if let Ok(root) = std::env::var("CARGO_MANIFEST_DIR") {
                        let candidate = std::path::Path::new(&root).join(p);
                        if candidate.exists() {
                            candidate
                        } else {
                            p.to_path_buf()
                        }
                    } else {
                        p.to_path_buf()
                    };
                    if is_replay || resolved.exists() {
                        Some(FakeMicSpec { id, name, path })
                    } else {
                        None
                    }
                })
                .collect();
        }
    }
    Vec::new()
}

#[derive(Debug, Default)]
pub struct MicLiveStatus {
    rms_bits: std::sync::atomic::AtomicU32,
    voiced: AtomicBool,
}

impl MicLiveStatus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, rms: f32, voiced: bool) {
        self.rms_bits.store(rms.to_bits(), Ordering::Relaxed);
        self.voiced.store(voiced, Ordering::Relaxed);
    }

    pub fn get(&self) -> (f32, bool) {
        let rms = f32::from_bits(self.rms_bits.load(Ordering::Relaxed));
        let voiced = self.voiced.load(Ordering::Relaxed);
        (rms, voiced)
    }
}

/// Default capacity of each mic's voice send ring, in stereo frames (~170 ms at 48 kHz).
pub const VOICE_RING_CAPACITY: usize = 8192;

struct VoiceSend {
    protect: crate::voice::VoiceProtect,
    ring: Arc<crate::voice::VoiceRing>,
    /// Reused stereo interleaved buffer pushed into `ring`, so the callback never allocates.
    stereo_scratch: Vec<f32>,
}

/// The voice send on its own, for the cpal input callback: channel select -> 100 Hz
/// high-pass -> gate -> mic gain -> lock-free ring. Pitch detection runs on the stream's own
/// thread instead, so its 2048-sample analysis (up to about 2 ms) never delays the callback.
/// Never allocates.
pub struct VoiceSendStage {
    channels: usize,
    target_channel: u32,
    mic_gain: Arc<AtomicU32>,
    protect: crate::voice::VoiceProtect,
    ring: Arc<crate::voice::VoiceRing>,
    /// Set by the pitch thread while the last hop was sung: holds the gate open.
    voiced: Arc<AtomicBool>,
    stereo_scratch: Vec<f32>,
}

impl VoiceSendStage {
    /// Frames written to the ring per push; longer callbacks are pushed in pieces.
    const PIECE_FRAMES: usize = 1024;

    pub fn new(
        sample_rate: u32,
        channels: usize,
        target_channel: u32,
        mic_gain: Arc<AtomicU32>,
        ring: Arc<crate::voice::VoiceRing>,
        voiced: Arc<AtomicBool>,
    ) -> Self {
        Self {
            channels: channels.max(1),
            target_channel,
            mic_gain,
            protect: crate::voice::VoiceProtect::new(sample_rate),
            ring,
            voiced,
            stereo_scratch: Vec::with_capacity(Self::PIECE_FRAMES * 2),
        }
    }

    /// Runs one interleaved input chunk through the voice send. Never allocates.
    pub fn process(&mut self, data: &[f32]) {
        let gain = f32::from_bits(self.mic_gain.load(Ordering::Relaxed));
        let voiced = self.voiced.load(Ordering::Relaxed);
        let ch = self.channels;
        let ch_idx = (self.target_channel as usize).saturating_sub(1);
        for piece in data.chunks(Self::PIECE_FRAMES * ch) {
            self.stereo_scratch.clear();
            for frame in piece.chunks_exact(ch) {
                let raw = if ch == 1 {
                    frame[0]
                } else if self.target_channel == 0 {
                    frame.iter().sum::<f32>() / ch as f32
                } else if ch_idx < frame.len() {
                    frame[ch_idx]
                } else {
                    frame[0]
                };
                let s = crate::dsp::finite_or_zero(self.protect.process_voice(raw, voiced) * gain);
                self.stereo_scratch.push(s);
                self.stereo_scratch.push(s);
            }
            self.ring.push(&self.stereo_scratch);
        }
    }
}

/// One analysed pitch hop, as the pitch sender delivers it: the pitch when the hop counts, or `None`
/// when it doesn't (silence, no clear pitch, or no louder than the speaker bleed). Every hop is sent,
/// so the Sing session knows when the singer stops instead of keeping the last pitch it heard.
#[derive(Debug, Clone)]
pub struct PitchHop {
    pub pitch: Option<PitchResult>,
    /// Song time of the hop on clock-synchronized streams (fake mics); `None` on live devices.
    pub timestamp_ms: Option<f64>,
}

/// Input chunks handed from the cpal callback to the stream's pitch thread, and the buffers kept
/// for them. Allocated once when the stream opens, so the callback only moves buffers around.
const PITCH_POOL_BUFFERS: usize = 32;
const PITCH_POOL_SAMPLES: usize = 8192;

/// Dedicated per-chunk microphone processor encapsulating gain boost, soft limiting,
/// sample accumulation, debug voice capture, MPM pitch detection, and optional voice send.
pub struct MicProcessor {
    sample_rate: u32,
    channels: usize,
    target_channel: u32,
    /// Shared linear mic gain (f32 bits), updated live when Input level changes.
    mic_gain: Arc<AtomicU32>,
    pitch_detector: PitchDetector,
    sample_accumulator: Vec<f32>,
    /// Reused for each chunk's pre-gain raw mono signal so the callback does not allocate.
    raw_mono_scratch: Vec<f32>,
    /// Reused for each chunk's post-gain mono signal so the callback does not allocate per buffer.
    mono_scratch: Vec<f32>,
    /// Per-hop results for the current chunk, reused so the callback does not allocate.
    hop_results: Vec<Option<PitchResult>>,
    pitch_sender: Option<Sender<PitchHop>>,
    pitch_enabled: Arc<AtomicBool>,
    live_status: Arc<MicLiveStatus>,
    sample_tap: Arc<parking_lot::RwLock<Option<SampleTapCallback>>>,
    /// Near-voice check of the pitch path.
    near_voice: crate::voice::protect::NearVoice,
    /// The engine's latest published output level (RMS, one value per output block).
    output_level: Arc<AtomicU32>,
    voice_send: Option<VoiceSend>,
    /// Published "the last analysed hop was sung", for a voice send that runs in another thread.
    voiced_out: Option<Arc<AtomicBool>>,
    hop_counter: usize,
    timestamp_enabled: bool,
}

impl MicProcessor {
    pub const WINDOW_SIZE: usize = 2048; // 42.6ms at 48kHz: gives 4+ full periods for low male vocals (60-120Hz)
    pub const HOP_SIZE: usize = 512; // 10.6ms update hop: gives rapid 94Hz live pitch updates with half CPU usage

    pub fn new(
        sample_rate: u32,
        channels: usize,
        target_channel: u32,
        mic_gain: f32,
        pitch_sender: Option<Sender<PitchHop>>,
    ) -> Self {
        Self::with_options(
            sample_rate,
            channels,
            target_channel,
            mic_gain,
            pitch_sender,
            Arc::new(AtomicBool::new(true)),
            Arc::new(MicLiveStatus::new()),
        )
    }

    pub fn with_options(
        sample_rate: u32,
        channels: usize,
        target_channel: u32,
        mic_gain: f32,
        pitch_sender: Option<Sender<PitchHop>>,
        pitch_enabled: Arc<AtomicBool>,
        live_status: Arc<MicLiveStatus>,
    ) -> Self {
        Self::with_options_and_tap(
            sample_rate,
            channels,
            target_channel,
            mic_gain,
            pitch_sender,
            pitch_enabled,
            live_status,
            Arc::new(parking_lot::RwLock::new(None)),
        )
    }

    #[allow(clippy::too_many_arguments)] // Internal constructor forwarding options and sample tap.
    pub fn with_options_and_tap(
        sample_rate: u32,
        channels: usize,
        target_channel: u32,
        mic_gain: f32,
        pitch_sender: Option<Sender<PitchHop>>,
        pitch_enabled: Arc<AtomicBool>,
        live_status: Arc<MicLiveStatus>,
        sample_tap: Arc<parking_lot::RwLock<Option<SampleTapCallback>>>,
    ) -> Self {
        Self::with_voice_send(
            sample_rate,
            channels,
            target_channel,
            Arc::new(AtomicU32::new(clamp_mic_gain(Some(mic_gain)).to_bits())),
            pitch_sender,
            pitch_enabled,
            live_status,
            sample_tap,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)] // Internal constructor forwarding options, tap, and voice ring.
    pub fn with_voice_send(
        sample_rate: u32,
        channels: usize,
        target_channel: u32,
        mic_gain: Arc<AtomicU32>,
        pitch_sender: Option<Sender<PitchHop>>,
        pitch_enabled: Arc<AtomicBool>,
        live_status: Arc<MicLiveStatus>,
        sample_tap: Arc<parking_lot::RwLock<Option<SampleTapCallback>>>,
        voice_ring: Option<Arc<crate::voice::VoiceRing>>,
    ) -> Self {
        let voice_send = voice_ring.map(|ring| VoiceSend {
            protect: crate::voice::VoiceProtect::new(sample_rate),
            ring,
            stereo_scratch: Vec::with_capacity(Self::WINDOW_SIZE * 4),
        });
        Self {
            raw_mono_scratch: Vec::with_capacity(Self::WINDOW_SIZE * 2),
            mono_scratch: Vec::with_capacity(Self::WINDOW_SIZE * 2),
            // Covers chunks up to roughly 15k frames without growing.
            hop_results: Vec::with_capacity(32),
            sample_rate,
            channels: channels.max(1),
            target_channel,
            mic_gain,
            pitch_detector: PitchDetector::new(sample_rate),
            sample_accumulator: Vec::with_capacity(Self::WINDOW_SIZE * 2),
            pitch_sender,
            pitch_enabled,
            live_status,
            sample_tap,
            near_voice: crate::voice::protect::NearVoice::new(sample_rate),
            output_level: Arc::new(AtomicU32::new(0)),
            voice_send,
            voiced_out: None,
            hop_counter: 0,
            timestamp_enabled: false,
        }
    }

    /// Publishes whether the last analysed hop was sung into `flag`, for a `VoiceSendStage` that
    /// runs in the cpal callback while this processor runs on the stream's pitch thread.
    pub fn set_voiced_output(&mut self, flag: Arc<AtomicBool>) {
        self.voiced_out = Some(flag);
    }

    pub fn reset_accumulator(&mut self) {
        self.sample_accumulator.clear();
        self.hop_counter = 0;
    }

    pub fn reset_accumulator_to_sample(&mut self, sample_index: usize) {
        self.sample_accumulator.clear();
        self.hop_counter = sample_index / Self::HOP_SIZE;
    }

    pub fn set_timestamp_enabled(&mut self, enabled: bool) {
        self.timestamp_enabled = enabled;
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn target_channel(&self) -> u32 {
        self.target_channel
    }

    pub fn mic_gain(&self) -> f32 {
        f32::from_bits(self.mic_gain.load(Ordering::Relaxed))
    }

    /// Reads the engine's published output level for the near-voice check.
    pub fn set_output_level(&mut self, level: Arc<AtomicU32>) {
        self.output_level = level;
    }

    pub fn set_mic_gain(&self, gain: f32) {
        self.mic_gain
            .store(clamp_mic_gain(Some(gain)).to_bits(), Ordering::Relaxed);
    }

    /// Process an interleaved chunk of audio samples and return any voiced PitchResults.
    pub fn process_samples(&mut self, data: &[f32]) -> Vec<PitchResult> {
        self.process_block(data).iter().flatten().cloned().collect()
    }

    /// Owned copy of `process_block`'s per-hop results. Allocates; the audio callback uses `process_block`.
    pub fn process_samples_detailed(&mut self, data: &[f32]) -> Vec<Option<PitchResult>> {
        self.process_block(data).to_vec()
    }

    /// Real-time entry point. Processes an interleaved chunk and returns the result for every hop
    /// (Some if it counts for scoring, None if unvoiced or not near voice). The slice is valid until
    /// the next call. Does not allocate.
    pub fn process_block(&mut self, data: &[f32]) -> &[Option<PitchResult>] {
        self.process_block_at(data, std::time::Instant::now())
    }

    /// As `process_block`, for a chunk captured at `captured` (the calibration tap gets this time).
    /// The cpal stream hands chunks to its pitch thread, so the processing runs a little after the
    /// callback that captured them. Does not allocate.
    pub fn process_block_at(
        &mut self,
        data: &[f32],
        captured: std::time::Instant,
    ) -> &[Option<PitchResult>] {
        // Taken out of self so closures/borrows stay clean; put back before returning.
        let mut raw_mono = std::mem::take(&mut self.raw_mono_scratch);
        let mut mono_chunk = std::mem::take(&mut self.mono_scratch);
        raw_mono.clear();
        mono_chunk.clear();

        let mic_gain = f32::from_bits(self.mic_gain.load(Ordering::Relaxed));

        if self.channels == 1 {
            raw_mono.extend_from_slice(data);
        } else if self.target_channel == 0 {
            // Mixdown of all channels
            for chunk in data.chunks_exact(self.channels) {
                let sample = chunk.iter().sum::<f32>() / self.channels as f32;
                raw_mono.push(sample);
            }
        } else {
            // Extract specific 1-indexed channel
            let ch_idx = (self.target_channel as usize).saturating_sub(1);
            for chunk in data.chunks_exact(self.channels) {
                let sample = if ch_idx < chunk.len() {
                    chunk[ch_idx]
                } else {
                    chunk[0]
                };
                raw_mono.push(sample);
            }
        }

        // Software Mic Gain Boost with C^1 Continuous Soft Limiter (pitch path)
        let apply_gain_and_soft_limit = |raw: f32| -> f32 { crate::dsp::soft_clip(raw * mic_gain) };

        for &sample in &raw_mono {
            mono_chunk.push(apply_gain_and_soft_limit(sample));
        }

        // Never wait on the tap lock: if it is being replaced right now, this chunk skips the tap.
        if let Some(tap_guard) = self.sample_tap.try_read() {
            if let Some(ref tap) = *tap_guard {
                tap(&mono_chunk, self.sample_rate, captured);
            }
        }

        // Debug voice recording capture. Never waits: if the session is locked elsewhere, skip this chunk.
        if let Some(mut session_opt) = DEBUG_SESSION.try_lock() {
            if let Some(session) = session_opt.as_mut() {
                if !session.complete {
                    session.sample_rate = self.sample_rate;
                    let room = session.target_samples.saturating_sub(session.buffer.len());
                    session
                        .buffer
                        .extend_from_slice(&mono_chunk[..room.min(mono_chunk.len())]);
                    if session.buffer.len() >= session.target_samples {
                        session.complete = true;
                        let buf = std::mem::take(&mut session.buffer);
                        // Sending into a capacity-1 channel that is only used once cannot fail.
                        let _ = session.writer.try_send((buf, session.sample_rate));
                    }
                }
            }
        }

        let sum_sq: f32 = mono_chunk.iter().map(|&s| s * s).sum();
        let chunk_rms = (sum_sq / mono_chunk.len().max(1) as f32).sqrt();
        let mut chunk_voiced = false;
        let mut pitch_voiced = false;

        // Near-voice check: learn the coupling from this chunk and the
        // engine's output level, then take the threshold for this chunk's post-gain hops.
        let output_level = f32::from_bits(self.output_level.load(Ordering::Relaxed));
        self.near_voice.update(&raw_mono, output_level);
        let near_voice_threshold = self.near_voice.threshold(mic_gain);

        let do_pitch = self.pitch_enabled.load(Ordering::Relaxed);
        self.hop_results.clear();
        let mut hops_analysed = 0usize;

        if do_pitch {
            self.sample_accumulator.extend_from_slice(&mono_chunk);
            while self.sample_accumulator.len() >= Self::WINDOW_SIZE {
                let window = &self.sample_accumulator[..Self::WINDOW_SIZE];
                let window_sq: f32 = window.iter().map(|&s| s * s).sum();
                let window_rms = (window_sq / Self::WINDOW_SIZE as f32).sqrt();
                let mut result = self.pitch_detector.detect_pitch(window);
                let hop_time_ms = self.timestamp_enabled.then(|| {
                    (self.hop_counter as f64 * Self::HOP_SIZE as f64 / self.sample_rate as f64)
                        * 1000.0
                });
                if let Some(ref mut res) = result {
                    res.timestamp_ms = hop_time_ms;
                    if res.clarity >= 0.70 && res.rms >= 0.015 {
                        chunk_voiced = true;
                        pitch_voiced = true;
                    }
                }
                // Near-voice check: only a hop clearly above the room floor goes to scoring. Bleed
                // from the speakers sits at the floor, so it cannot earn points.
                let near_voice = window_rms >= near_voice_threshold;
                let scored = if near_voice { result } else { None };
                if let Some(ref sender) = self.pitch_sender {
                    let _ = sender.try_send(PitchHop {
                        pitch: scored.clone(),
                        timestamp_ms: hop_time_ms,
                    });
                }
                self.hop_results.push(scored);
                self.sample_accumulator.drain(..Self::HOP_SIZE);
                self.hop_counter += 1;
                hops_analysed += 1;
            }
        } else {
            self.sample_accumulator.clear();
            chunk_voiced = chunk_rms >= 0.02;
        }

        // Voice send path: raw mono -> 100 Hz high-pass -> gate -> mic gain -> lock-free ring.
        // Never allocates; runs only when a Get Ready or Sing lease attached a voice ring.
        if let Some(ref mut send) = self.voice_send {
            send.stereo_scratch.clear();
            for &s_raw in &raw_mono {
                let s = crate::dsp::finite_or_zero(
                    send.protect.process_voice(s_raw, pitch_voiced) * mic_gain,
                );
                send.stereo_scratch.push(s);
                send.stereo_scratch.push(s);
            }
            send.ring.push(&send.stereo_scratch);
        }

        // Tell a voice send running elsewhere (the cpal callback) whether the last hop was sung, so its
        // gate stays open through a sung note. Only updated when a hop was analysed.
        if hops_analysed > 0 {
            if let Some(ref voiced) = self.voiced_out {
                voiced.store(pitch_voiced, Ordering::Relaxed);
            }
        }

        self.live_status.set(chunk_rms, chunk_voiced);
        self.raw_mono_scratch = raw_mono;
        self.mono_scratch = mono_chunk;
        &self.hop_results
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, specta::Type)]
pub enum ChannelRoute {
    #[default]
    All,
    LeftOnly,
    RightOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub default: bool,
    pub max_channels: u16,
}

/// The most channels one input device offers. Each channel becomes a free input with its own stream,
/// and a device claiming dozens (virtual or conversion devices) would freeze the app opening them all.
pub const MAX_INPUT_CHANNELS: u16 = 16;

/// Whether an input device is one a singer can't use: a PulseAudio/PipeWire monitor (what an output
/// plays) or ALSA's `null` device (silence).
fn is_unusable_input(id: &cpal::DeviceId) -> bool {
    let raw = id.id();
    raw.ends_with(".monitor") || id.to_string() == "alsa:null"
}

pub fn list_input_devices() -> Result<Vec<AudioDeviceInfo>, anyhow::Error> {
    struct RawDevice {
        id: String,
        name: String,
        default: bool,
        max_channels: u16,
    }

    let mut raw_devices: Vec<RawDevice> = Vec::new();

    // 1. Fake mics (debug/test environments)
    let fake_mics = get_fake_mic_specs();
    for fake in fake_mics {
        raw_devices.push(RawDevice {
            id: fake.id,
            name: fake.name,
            default: false,
            max_channels: 1,
        });
    }

    // 2. CPAL real input devices
    let host = cpal::default_host();
    let default_device_id = host
        .default_input_device()
        .and_then(|d| d.id().ok())
        .map(|id| id.to_string());

    if let Ok(input_devs) = host.input_devices() {
        for device in input_devs {
            let id = match device.id() {
                Ok(id) if is_unusable_input(&id) => continue,
                Ok(id) => id.to_string(),
                Err(e) => {
                    tracing::warn!("Skipping audio input device with error reading ID: {}", e);
                    continue;
                }
            };

            // Avoid duplicate device IDs from backend enumerations
            if raw_devices.iter().any(|d| d.id == id) {
                continue;
            }

            let name = device
                .description()
                .map(|d| d.name().to_string())
                .unwrap_or_else(|_| device.to_string());

            // The device's own channel count, from its default config: what a stream opens with. The
            // supported ranges can't be trusted for this (PulseAudio offers 1-31 for every source, ALSA's
            // plug devices dozens), so they're only a fallback.
            let max_channels = device
                .default_input_config()
                .map(|c| c.channels())
                .ok()
                .or_else(|| {
                    device
                        .supported_input_configs()
                        .ok()
                        .and_then(|configs| configs.map(|c| c.channels()).max())
                })
                .unwrap_or(1);
            if max_channels > MAX_INPUT_CHANNELS {
                tracing::info!(
                    device = %id,
                    channels = max_channels,
                    "input device offers more channels than Encore lists; the first {MAX_INPUT_CHANNELS} are used"
                );
            }
            let max_channels = max_channels.clamp(1, MAX_INPUT_CHANNELS);

            let is_default = default_device_id.as_deref() == Some(&id);

            raw_devices.push(RawDevice {
                id,
                name,
                default: is_default,
                max_channels,
            });
        }
    }

    // 3. Group devices with identical names and assign stable suffixes based on sorted ID
    let mut name_to_indices: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, dev) in raw_devices.iter().enumerate() {
        name_to_indices
            .entry(dev.name.clone())
            .or_default()
            .push(idx);
    }

    let mut display_names = vec![String::new(); raw_devices.len()];
    for (name, mut indices) in name_to_indices {
        if indices.len() == 1 {
            display_names[indices[0]] = name;
        } else {
            // Sort indices by persistent device ID to ensure numbering never flips across restarts
            indices.sort_by(|&a, &b| raw_devices[a].id.cmp(&raw_devices[b].id));
            for (order, &idx) in indices.iter().enumerate() {
                if order == 0 {
                    display_names[idx] = name.clone();
                } else {
                    display_names[idx] = format!("{} ({})", name, order + 1);
                }
            }
        }
    }

    let mut devices: Vec<AudioDeviceInfo> = raw_devices
        .into_iter()
        .zip(display_names)
        .map(|(raw, display_name)| AudioDeviceInfo {
            id: raw.id,
            name: raw.name,
            display_name,
            default: raw.default,
            max_channels: raw.max_channels,
        })
        .collect();

    if !devices.is_empty() && !devices.iter().any(|d| d.default) {
        devices[0].default = true;
    }

    Ok(devices)
}

pub struct MicPitchStream {
    running: Arc<AtomicBool>,
    pitch_enabled: Arc<AtomicBool>,
    live_status: Arc<MicLiveStatus>,
    sample_tap: Arc<parking_lot::RwLock<Option<SampleTapCallback>>>,
    mic_gain: Arc<AtomicU32>,
    sample_rate: u32,
    input_latency_ms: Arc<AtomicU64>,
    voice_ring: Option<Arc<crate::voice::VoiceRing>>,
    voice_target_fill: usize,
    _thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for MicPitchStream {
    fn drop(&mut self) {
        self.stop();
    }
}

impl MicPitchStream {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn set_pitch_enabled(&self, enabled: bool) {
        self.pitch_enabled.store(enabled, Ordering::SeqCst);
    }

    pub fn is_pitch_enabled(&self) -> bool {
        self.pitch_enabled.load(Ordering::SeqCst)
    }

    pub fn set_gain(&self, gain: f32) {
        self.mic_gain
            .store(clamp_mic_gain(Some(gain)).to_bits(), Ordering::Relaxed);
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Measured or buffer-derived input latency in ms.
    pub fn input_latency_ms(&self) -> f64 {
        f64::from_bits(self.input_latency_ms.load(Ordering::Relaxed))
    }

    /// Returns the voice send ring and its target fill (in frames) when opened with voice send on.
    pub fn voice_ring(&self) -> Option<(Arc<crate::voice::VoiceRing>, usize)> {
        self.voice_ring
            .as_ref()
            .map(|r| (Arc::clone(r), self.voice_target_fill))
    }

    pub fn get_live_level(&self) -> (f32, bool) {
        self.live_status.get()
    }

    pub fn set_sample_tap(&self, tap: Option<SampleTapCallback>) {
        *self.sample_tap.write() = tap;
    }
}

/// Lowest and highest mic gain, as a plain factor (1.0 = unchanged). The Settings "Input level"
/// slider (10 %–200 %) and `mic_set_gain` use this same range; the engine clamps to it as well.
pub const MIC_GAIN_MIN: f64 = 0.1;
pub const MIC_GAIN_MAX: f64 = 2.0;

/// Clamp a gain into the mic gain range. A missing gain means unchanged (1.0).
pub fn clamp_mic_gain(gain: Option<f32>) -> f32 {
    gain.unwrap_or(1.0)
        .clamp(MIC_GAIN_MIN as f32, MIC_GAIN_MAX as f32)
}

pub fn start_mic_pitch_tracking(
    device_id: Option<&str>,
    channel: Option<u32>,
    pitch_sender: Sender<PitchHop>,
) -> Result<MicPitchStream, anyhow::Error> {
    start_mic_pitch_tracking_full(device_id, channel, None, pitch_sender)
}

static FAKE_MIC_REWIND_REQUEST: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static ACTIVE_AUDIO_CLOCK: parking_lot::RwLock<Option<crate::playback::AudioClock>> =
    parking_lot::RwLock::new(None);

pub fn set_active_audio_clock(clock: Option<crate::playback::AudioClock>) {
    *ACTIVE_AUDIO_CLOCK.write() = clock;
}

pub fn get_active_audio_clock() -> Option<crate::playback::AudioClock> {
    ACTIVE_AUDIO_CLOCK.read().clone()
}

/// Rewind all active fake microphone streams back to audio sample 0.
/// Used in debug/testing to synchronize fake mic audio with song playback.
pub fn rewind_fake_mics() {
    FAKE_MIC_REWIND_REQUEST.store(true, Ordering::SeqCst);
}

#[cfg(any(debug_assertions, test))]
type FakeRoom = crate::sim_room::SimRoom;
#[cfg(not(any(debug_assertions, test)))]
type FakeRoom = ();

#[cfg(any(debug_assertions, test))]
fn make_fake_room(sample_rate: u32) -> Option<FakeRoom> {
    crate::sim_room::SimRoom::from_env(sample_rate)
}

#[cfg(not(any(debug_assertions, test)))]
fn make_fake_room(_sample_rate: u32) -> Option<FakeRoom> {
    None
}

/// Feeds a fake mic chunk to the processor. With a simulated room, the song the room hears is
/// mixed into the voice first. Without one this is exactly `process_block`. Does not allocate.
#[cfg(any(debug_assertions, test))]
fn feed_fake_mic(
    processor: &mut MicProcessor,
    room: &mut Option<FakeRoom>,
    chunk: &[f32],
    channels: usize,
) {
    match room {
        Some(room) if channels <= 2 => {
            let block = crate::sim_room::BLOCK;
            let mut voice = [0.0f32; crate::sim_room::BLOCK * 2];
            for piece in chunk.chunks(block * channels) {
                let n = piece.len();
                let frames = n / channels;
                voice[..n].copy_from_slice(piece);
                let mut room_out = [0.0f32; crate::sim_room::BLOCK];
                room.add_room(&mut room_out[..frames]);
                for f in 0..frames {
                    for c in 0..channels {
                        voice[f * channels + c] += room_out[f];
                    }
                }
                processor.process_block(&voice[..n]);
            }
        }
        _ => {
            processor.process_block(chunk);
        }
    }
}

#[cfg(not(any(debug_assertions, test)))]
fn feed_fake_mic(
    processor: &mut MicProcessor,
    _room: &mut Option<FakeRoom>,
    chunk: &[f32],
    _channels: usize,
) {
    processor.process_block(chunk);
}

#[allow(clippy::too_many_arguments)] // Internal fake-mic stream builder.
fn start_fake_mic_stream_internal(
    path: &str,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_enabled: Arc<AtomicBool>,
    live_status: Arc<MicLiveStatus>,
    pitch_sender: Option<Sender<PitchHop>>,
    voice_send: bool,
    output_level: Arc<AtomicU32>,
) -> Result<MicPitchStream, anyhow::Error> {
    let p = std::path::Path::new(path);
    let resolved = if p.is_absolute() || p.exists() {
        p.to_path_buf()
    } else if let Ok(root) = std::env::var("CARGO_MANIFEST_DIR") {
        let candidate = std::path::Path::new(&root).join(p);
        if candidate.exists() {
            candidate
        } else {
            p.to_path_buf()
        }
    } else {
        p.to_path_buf()
    };

    let (samples, sample_rate, channels) = read_audio_file(&resolved)
        .with_context(|| format!("Failed to load fake mic audio file from {:?}", resolved))?;

    if samples.is_empty() {
        return Err(anyhow::anyhow!(
            "Fake mic audio file {:?} contains no samples",
            resolved
        ));
    }

    let target_channel = channel.unwrap_or(0);
    let mic_gain = Arc::new(AtomicU32::new(clamp_mic_gain(gain).to_bits()));
    let sample_tap = Arc::new(parking_lot::RwLock::new(None));
    let voice_ring =
        voice_send.then(|| Arc::new(crate::voice::VoiceRing::new(VOICE_RING_CAPACITY)));

    // 10 ms chunks: frames = round(sample_rate * 0.010)
    let chunk_frames = ((sample_rate as f32) * 0.010).round().max(1.0) as usize;
    let chunk_samples_len = chunk_frames * channels;
    let voice_target_fill = chunk_frames.clamp(256, 1024);
    let input_latency_ms = Arc::new(AtomicU64::new(
        ((chunk_frames as f64 / sample_rate as f64) * 1000.0).to_bits(),
    ));

    let mut room = make_fake_room(sample_rate);

    let mut processor = MicProcessor::with_voice_send(
        sample_rate,
        channels,
        target_channel,
        Arc::clone(&mic_gain),
        pitch_sender,
        pitch_enabled.clone(),
        live_status.clone(),
        sample_tap.clone(),
        voice_ring.clone(),
    );
    processor.set_output_level(Arc::clone(&output_level));

    let running = Arc::new(AtomicBool::new(true));
    let running_clone = running.clone();

    let thread = std::thread::spawn(move || {
        let chunk_duration = std::time::Duration::from_millis(10);
        let mut next_tick = std::time::Instant::now();
        let mut cursor = 0;
        let mut was_clock_active = false;

        while running_clone.load(Ordering::Relaxed) {
            let clock_opt = get_active_audio_clock();
            let is_song_playing = clock_opt.as_ref().map(|c| c.is_playing()).unwrap_or(false);

            if FAKE_MIC_REWIND_REQUEST.swap(false, Ordering::SeqCst) {
                if is_song_playing {
                    if let Some(ref clock) = clock_opt {
                        let target_frame = clock.current_frame.load(Ordering::Relaxed);
                        cursor = if clock.sample_rate == sample_rate {
                            target_frame
                        } else {
                            ((target_frame as f64 / clock.sample_rate as f64) * sample_rate as f64)
                                .round() as usize
                        };
                        processor.reset_accumulator_to_sample(cursor);
                    }
                } else {
                    cursor = 0;
                    processor.reset_accumulator();
                    next_tick = std::time::Instant::now();
                }
            }

            if is_song_playing {
                let clock = clock_opt.unwrap();
                if !was_clock_active {
                    cursor = 0;
                    processor.reset_accumulator();
                    processor.set_timestamp_enabled(true);
                    was_clock_active = true;
                }

                let target_frame = clock.current_frame.load(Ordering::Relaxed);
                let target_sample = if clock.sample_rate == sample_rate {
                    target_frame
                } else {
                    ((target_frame as f64 / clock.sample_rate as f64) * sample_rate as f64).round()
                        as usize
                };

                if target_sample < cursor {
                    // Song seeked backwards
                    cursor = target_sample;
                    processor.reset_accumulator_to_sample(cursor);
                } else if target_sample > cursor {
                    let needed = target_sample - cursor;
                    let available = samples.len().saturating_sub(cursor);
                    let take = needed.min(available);
                    if take > 0 {
                        let chunk = &samples[cursor..cursor + take];
                        cursor += take;
                        feed_fake_mic(&mut processor, &mut room, chunk, channels);
                    }
                }

                std::thread::sleep(std::time::Duration::from_millis(5));
            } else {
                if was_clock_active {
                    processor.set_timestamp_enabled(false);
                    was_clock_active = false;
                }

                let now = std::time::Instant::now();
                if next_tick > now {
                    std::thread::sleep(next_tick - now);
                }
                next_tick += chunk_duration;

                let mut chunk = Vec::with_capacity(chunk_samples_len);
                while chunk.len() < chunk_samples_len {
                    let needed = chunk_samples_len - chunk.len();
                    let available = samples.len() - cursor;
                    let take = needed.min(available);
                    chunk.extend_from_slice(&samples[cursor..cursor + take]);
                    cursor += take;
                    if cursor >= samples.len() {
                        cursor = 0; // loop WAV
                    }
                }

                feed_fake_mic(&mut processor, &mut room, &chunk, channels);
            }
        }
    });

    Ok(MicPitchStream {
        running,
        pitch_enabled,
        live_status,
        sample_tap,
        mic_gain,
        sample_rate,
        input_latency_ms,
        voice_ring,
        voice_target_fill,
        _thread: Some(thread),
    })
}

#[allow(clippy::too_many_arguments)] // Internal replay-mic stream builder.
fn start_fake_replay_stream_internal(
    path: &str,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_enabled: Arc<AtomicBool>,
    live_status: Arc<MicLiveStatus>,
    pitch_sender: Option<Sender<PitchHop>>,
    voice_send: bool,
    output_level: Arc<AtomicU32>,
) -> Result<MicPitchStream, anyhow::Error> {
    let spec = path.strip_prefix("replay:").unwrap_or(path);
    let mut parts = spec.split(':');
    let delay_ms: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(40.0);
    let max_clicks: Option<u32> = parts.next().and_then(|s| s.parse().ok());

    let sample_rate = 48000;
    let channels = 1;
    let target_channel = channel.unwrap_or(0);
    let mic_gain = Arc::new(AtomicU32::new(clamp_mic_gain(gain).to_bits()));
    let sample_tap = Arc::new(parking_lot::RwLock::new(None));
    let voice_ring =
        voice_send.then(|| Arc::new(crate::voice::VoiceRing::new(VOICE_RING_CAPACITY)));
    let chunk_frames = (sample_rate as f64 * 0.010).round() as usize; // 10ms = 480 frames
    let voice_target_fill = chunk_frames.clamp(256, 1024);
    let input_latency_ms = Arc::new(AtomicU64::new(
        ((chunk_frames as f64 / sample_rate as f64) * 1000.0).to_bits(),
    ));

    let mut processor = MicProcessor::with_voice_send(
        sample_rate,
        channels,
        target_channel,
        Arc::clone(&mic_gain),
        pitch_sender,
        pitch_enabled.clone(),
        live_status.clone(),
        sample_tap.clone(),
        voice_ring.clone(),
    );
    processor.set_output_level(Arc::clone(&output_level));

    let running = Arc::new(AtomicBool::new(true));
    let running_clone = running.clone();

    let (replay_tx, replay_rx) = crossbeam_channel::unbounded::<FakeReplayClick>();
    {
        FAKE_REPLAY_LISTENERS.write().push(replay_tx.clone());
    }

    let thread = std::thread::spawn(move || {
        let chunk_frames = (sample_rate as f64 * 0.010).round() as usize; // 10ms = 480 frames
        let chunk_duration = std::time::Duration::from_millis(10);
        let mut next_tick = std::time::Instant::now();
        let mut scheduled_clicks: std::collections::VecDeque<std::time::Instant> =
            std::collections::VecDeque::new();

        while running_clone.load(Ordering::Relaxed) {
            while let Ok(msg) = replay_rx.try_recv() {
                if max_clicks.is_none_or(|max| (msg.click_index as u32) < max) {
                    let replay_at =
                        msg.output_time + std::time::Duration::from_secs_f64(delay_ms / 1000.0);
                    scheduled_clicks.push_back(replay_at);
                }
            }

            let now = std::time::Instant::now();
            if next_tick > now {
                std::thread::sleep(next_tick - now);
            }
            let chunk_start = std::time::Instant::now();
            next_tick = chunk_start + chunk_duration;

            let mut chunk = vec![0.0f32; chunk_frames];
            for (idx, sample) in chunk.iter_mut().enumerate() {
                let sample_time = chunk_start
                    + std::time::Duration::from_secs_f64(idx as f64 / sample_rate as f64);
                for &scheduled_at in &scheduled_clicks {
                    if sample_time >= scheduled_at {
                        let elapsed = (sample_time - scheduled_at).as_secs_f64() as f32;
                        if elapsed < 0.020 {
                            let attack = (elapsed / 0.001).min(1.0);
                            let decay = (-elapsed / 0.005).exp();
                            let s = (2.0 * std::f32::consts::PI * 2000.0 * elapsed).sin()
                                * attack
                                * decay
                                * 0.8;
                            *sample += s;
                        }
                    }
                }
            }

            scheduled_clicks.retain(|&sc| sc + std::time::Duration::from_millis(50) > chunk_start);

            processor.process_block(&chunk);
        }

        FAKE_REPLAY_LISTENERS
            .write()
            .retain(|tx| !tx.same_channel(&replay_tx));
    });

    Ok(MicPitchStream {
        running,
        pitch_enabled,
        live_status,
        sample_tap,
        mic_gain,
        sample_rate,
        input_latency_ms,
        voice_ring,
        voice_target_fill,
        _thread: Some(thread),
    })
}

#[allow(clippy::too_many_arguments)] // Internal CPAL input stream builder.
fn start_cpal_input_stream_internal(
    device: cpal::Device,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_enabled: Arc<AtomicBool>,
    live_status: Arc<MicLiveStatus>,
    pitch_sender: Option<Sender<PitchHop>>,
    voice_send: bool,
    output_level: Arc<AtomicU32>,
) -> Result<MicPitchStream, anyhow::Error> {
    let default_config = device.default_input_config().or_else(|_| {
        device
            .supported_input_configs()?
            .next()
            .map(|r| r.with_max_sample_rate())
            .ok_or_else(|| anyhow::anyhow!("Device has no supported input configs"))
    })?;
    let sample_rate = default_config.sample_rate();
    let channels = default_config.channels() as usize;
    let buffer_sizes = crate::engine::buffer_size_candidates(default_config.buffer_size());
    let config: StreamConfig = default_config.into();

    let target_channel = channel.unwrap_or(0); // 0 = all/mixdown, 1..N = 1-indexed channel

    let running = Arc::new(AtomicBool::new(true));
    let running_clone = running.clone();

    let (ready_tx, ready_rx) = crossbeam_channel::bounded::<Result<usize, String>>(1);

    let pitch_enabled_clone = pitch_enabled.clone();
    let live_status_clone = live_status.clone();
    let sample_tap = Arc::new(parking_lot::RwLock::new(None));
    let sample_tap_clone = sample_tap.clone();
    let mic_gain = Arc::new(AtomicU32::new(clamp_mic_gain(gain).to_bits()));
    let mic_gain_clone = Arc::clone(&mic_gain);
    let voice_ring =
        voice_send.then(|| Arc::new(crate::voice::VoiceRing::new(VOICE_RING_CAPACITY)));
    let voice_ring_clone = voice_ring.clone();
    let input_latency_ms = Arc::new(AtomicU64::new(0f64.to_bits()));
    let input_latency_clone = Arc::clone(&input_latency_ms);

    let output_level_clone = Arc::clone(&output_level);
    let thread = std::thread::spawn(move || {
        // Pitch detection runs on this thread, not in the callback: the callback only runs the voice
        // send and hands each chunk over through a pool of buffers allocated here, so a 2048-sample
        // pitch analysis can never make the callback late (crackles, dropouts).
        let voiced = Arc::new(AtomicBool::new(false));
        let mut pitch_processor = MicProcessor::with_voice_send(
            sample_rate,
            channels,
            target_channel,
            Arc::clone(&mic_gain_clone),
            pitch_sender.clone(),
            pitch_enabled_clone.clone(),
            live_status_clone.clone(),
            sample_tap_clone.clone(),
            None,
        );
        pitch_processor.set_output_level(Arc::clone(&output_level_clone));
        pitch_processor.set_voiced_output(Arc::clone(&voiced));

        let (free_tx, free_rx) = crossbeam_channel::bounded::<Vec<f32>>(PITCH_POOL_BUFFERS);
        let (work_tx, work_rx) =
            crossbeam_channel::bounded::<(Vec<f32>, std::time::Instant)>(PITCH_POOL_BUFFERS);
        for _ in 0..PITCH_POOL_BUFFERS {
            let _ = free_tx.try_send(Vec::with_capacity(PITCH_POOL_SAMPLES));
        }

        // A refused buffer size consumes the callback it was built with, so each attempt gets a fresh stage.
        let make_stage = || {
            voice_ring_clone.as_ref().map(|ring| {
                VoiceSendStage::new(
                    sample_rate,
                    channels,
                    target_channel,
                    Arc::clone(&mic_gain_clone),
                    Arc::clone(ring),
                    Arc::clone(&voiced),
                )
            })
        };

        let mut built = None;
        let mut last_err = None;
        for size in buffer_sizes {
            let mut stage = make_stage();
            let free_rx_cb = free_rx.clone();
            let free_tx_cb = free_tx.clone();
            let work_tx_cb = work_tx.clone();
            let stream_config = StreamConfig {
                buffer_size: size,
                ..config
            };
            let thread_running = running_clone.clone();
            let lat_atomic = Arc::clone(&input_latency_clone);
            let res = device.build_input_stream(
                stream_config,
                move |data: &[f32], info: &cpal::InputCallbackInfo| {
                    if !thread_running.load(Ordering::Relaxed) {
                        return;
                    }
                    let frames = data.len() / channels.max(1);
                    let buf_ms = (frames as f64 / sample_rate as f64) * 1000.0;
                    let ts = info.timestamp();
                    let ts_ms = ts.callback.duration_since(ts.capture).as_secs_f64() * 1000.0;
                    // Guard against bogus backend timestamps (> 200 ms) while keeping real CoreAudio/WASAPI latency.
                    let measured_ms = if ts_ms.is_finite() && ts_ms > 0.0 && ts_ms < 200.0 {
                        ts_ms.max(buf_ms)
                    } else {
                        buf_ms
                    };
                    lat_atomic.store(measured_ms.to_bits(), Ordering::Relaxed);
                    let captured = std::time::Instant::now();
                    if let Some(ref mut stage) = stage {
                        stage.process(data);
                    }
                    // Hand the chunk to the pitch thread. If it fell behind and no buffer is free,
                    // pitch skips this chunk; the voice send above is never held up.
                    // Whole frames only, so a 3-channel device's channels stay in place.
                    for piece in
                        data.chunks((PITCH_POOL_SAMPLES / channels.max(1)) * channels.max(1))
                    {
                        if let Ok(mut buf) = free_rx_cb.try_recv() {
                            buf.clear();
                            buf.extend_from_slice(piece);
                            if let Err(e) = work_tx_cb.try_send((buf, captured)) {
                                let _ = free_tx_cb.try_send(e.into_inner().0);
                            }
                        }
                    }
                },
                |err| {
                    tracing::error!("Audio input stream error: {}", err);
                },
                None,
            );
            match res {
                Ok(stream) => {
                    let block_frames = match size {
                        cpal::BufferSize::Fixed(n) => n as usize,
                        cpal::BufferSize::Default => 256,
                    };
                    let init_ms = (block_frames as f64 / sample_rate as f64) * 1000.0;
                    input_latency_clone.store(init_ms.to_bits(), Ordering::Relaxed);
                    tracing::info!("mic input stream built with buffer size {:?}", size);
                    built = Some((stream, block_frames));
                    break;
                }
                Err(e) => {
                    tracing::warn!("mic input refused buffer size {:?}: {}", size, e);
                    last_err = Some(e);
                }
            }
        }
        // The candidate list always ends with the device default, so an error was recorded when nothing built.
        let stream_result = match built {
            Some(pair) => Ok(pair),
            None => Err(last_err.expect("buffer size candidates are never empty")),
        };

        match stream_result {
            Ok((stream, block_frames)) => {
                if let Err(e) = stream.play() {
                    let _ = ready_tx.send(Err(e.to_string()));
                    return;
                }
                let _ = ready_tx.send(Ok(block_frames));

                while running_clone.load(Ordering::Relaxed) {
                    match work_rx.recv_timeout(std::time::Duration::from_millis(50)) {
                        Ok((buf, captured)) => {
                            pitch_processor.process_block_at(&buf, captured);
                            let _ = free_tx.try_send(buf);
                        }
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
                }
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e.to_string()));
            }
        }
    });

    match ready_rx.recv() {
        Ok(Ok(block_frames)) => {
            let voice_target_fill = (block_frames * 2).clamp(256, 1024);
            Ok(MicPitchStream {
                running,
                pitch_enabled,
                live_status,
                sample_tap,
                mic_gain,
                sample_rate,
                input_latency_ms,
                voice_ring,
                voice_target_fill,
                _thread: Some(thread),
            })
        }
        Ok(Err(err)) => Err(anyhow::anyhow!("Failed to start microphone: {}", err)),
        Err(_) => Err(anyhow::anyhow!("Audio thread initialization failed")),
    }
}

pub fn start_mic_stream_with_options(
    device_id: Option<&str>,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_enabled: bool,
    pitch_sender: Option<Sender<PitchHop>>,
) -> Result<MicPitchStream, anyhow::Error> {
    start_mic_stream_full(
        device_id,
        channel,
        gain,
        pitch_enabled,
        pitch_sender,
        false,
        Arc::new(AtomicU32::new(0)),
    )
}

pub fn start_mic_stream_full(
    device_id: Option<&str>,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_enabled: bool,
    pitch_sender: Option<Sender<PitchHop>>,
    voice_send: bool,
    output_level: Arc<AtomicU32>,
) -> Result<MicPitchStream, anyhow::Error> {
    let fake_mics = get_fake_mic_specs();
    let pitch_enabled_arc = Arc::new(AtomicBool::new(pitch_enabled));
    let live_status_arc = Arc::new(MicLiveStatus::new());

    if let Some(target_id) = device_id.filter(|s| !s.is_empty()) {
        if target_id.starts_with("fake:") {
            if let Some(fake) = fake_mics.iter().find(|f| f.id == target_id) {
                if fake.path.starts_with("replay:") {
                    tracing::info!(
                        "Starting fake replay mic tracking for device '{}' ({})",
                        fake.id,
                        fake.path
                    );
                    return start_fake_replay_stream_internal(
                        &fake.path,
                        channel,
                        gain,
                        pitch_enabled_arc,
                        live_status_arc,
                        pitch_sender,
                        voice_send,
                        Arc::clone(&output_level),
                    );
                }
                tracing::info!(
                    "Starting fake mic tracking for device '{}' with source '{}'",
                    fake.id,
                    fake.path
                );
                return start_fake_mic_stream_internal(
                    &fake.path,
                    channel,
                    gain,
                    pitch_enabled_arc,
                    live_status_arc,
                    pitch_sender,
                    voice_send,
                    Arc::clone(&output_level),
                );
            } else {
                return Err(anyhow::anyhow!(
                    "Fake input device '{}' not found",
                    target_id
                ));
            }
        }

        let host = cpal::default_host();
        let parsed_id: cpal::DeviceId = std::str::FromStr::from_str(target_id)
            .map_err(|e| anyhow::anyhow!("Invalid audio device id '{}': {}", target_id, e))?;

        let device = host.device_by_id(&parsed_id).ok_or_else(|| {
            anyhow::anyhow!("Audio input device with id '{}' not found", target_id)
        })?;

        return start_cpal_input_stream_internal(
            device,
            channel,
            gain,
            pitch_enabled_arc,
            live_status_arc,
            pitch_sender,
            voice_send,
            Arc::clone(&output_level),
        );
    }

    // Default to fake mic if available in test/debug environments
    if !fake_mics.is_empty() {
        let idx = channel.map(|c| c.saturating_sub(1) as usize).unwrap_or(0);
        let fake = fake_mics.get(idx).or_else(|| fake_mics.first()).unwrap();
        if fake.path.starts_with("replay:") {
            tracing::info!(
                "Using default fake replay mic '{}' ({})",
                fake.id,
                fake.path
            );
            return start_fake_replay_stream_internal(
                &fake.path,
                channel,
                gain,
                pitch_enabled_arc,
                live_status_arc,
                pitch_sender,
                voice_send,
                Arc::clone(&output_level),
            );
        }
        tracing::info!("Using default fake mic '{}' ({})", fake.id, fake.path);
        return start_fake_mic_stream_internal(
            &fake.path,
            channel,
            gain,
            pitch_enabled_arc,
            live_status_arc,
            pitch_sender,
            voice_send,
            Arc::clone(&output_level),
        );
    }

    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| anyhow::anyhow!("No default input device available"))?;

    start_cpal_input_stream_internal(
        device,
        channel,
        gain,
        pitch_enabled_arc,
        live_status_arc,
        pitch_sender,
        voice_send,
        Arc::clone(&output_level),
    )
}

pub fn start_mic_pitch_tracking_full(
    device_id: Option<&str>,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_sender: Sender<PitchHop>,
) -> Result<MicPitchStream, anyhow::Error> {
    start_mic_stream_with_options(device_id, channel, gain, true, Some(pitch_sender))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live_rms_for_gain(gain: f32) -> f32 {
        let live_status = Arc::new(MicLiveStatus::new());
        let mut processor = MicProcessor::with_options_and_tap(
            48_000,
            1,
            0,
            gain,
            None,
            Arc::new(AtomicBool::new(false)),
            live_status.clone(),
            Arc::new(parking_lot::RwLock::new(None)),
        );
        // A 440 Hz sine at amplitude 0.5 has an RMS of about 0.354 before gain
        let sine: Vec<f32> = (0..4_800)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin())
            .collect();
        processor.process_samples(&sine);
        live_status.get().0
    }

    #[test]
    fn test_low_mic_gain_reaches_the_signal() {
        // Gains under 0.5 used to be raised to 0.5, so 10 %–40 % on the slider did nothing
        let at_10 = live_rms_for_gain(0.1);
        let at_30 = live_rms_for_gain(0.3);
        assert!((at_10 - 0.0354).abs() < 0.003, "gain 0.1 gave RMS {at_10}");
        assert!((at_30 - 0.106).abs() < 0.005, "gain 0.3 gave RMS {at_30}");
    }

    #[test]
    fn test_mic_gain_clamped_to_settings_range() {
        assert_eq!(clamp_mic_gain(Some(0.01)), MIC_GAIN_MIN as f32);
        assert_eq!(clamp_mic_gain(Some(8.0)), MIC_GAIN_MAX as f32);
        assert_eq!(clamp_mic_gain(None), 1.0);
        assert_eq!(clamp_mic_gain(Some(0.1)), 0.1);
    }

    #[test]
    fn test_voice_debug_recording_produces_wav() {
        let temp_dir = std::env::temp_dir();
        let test_wav = temp_dir.join("test_debug_recording.wav");
        let test_wav_str = test_wav.to_string_lossy().to_string();

        let _ = std::fs::remove_file(&test_wav);

        // Request 0.1s of recording (at 48kHz = 4800 samples)
        start_voice_debug_recording(0.1, &test_wav_str).expect("Failed to start recording");
        assert!(is_voice_debug_recording());

        let mut processor = MicProcessor::new(48000, 1, 0, 1.0, None);
        let samples = vec![0.25f32; 5000];
        let _ = processor.process_samples(&samples);

        // Allow background thread to finish writing: the file exists before its data is in it.
        let mut written = false;
        for _ in 0..200 {
            if std::fs::metadata(&test_wav).is_ok_and(|m| m.len() > 44) {
                written = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        assert!(written, "WAV file must be written to disk");
        let metadata = std::fs::metadata(&test_wav).expect("Metadata");
        assert!(metadata.len() > 44, "WAV header + data must be written");

        let _ = std::fs::remove_file(&test_wav);
    }
}

#[cfg(all(test, any(debug_assertions, test)))]
mod sim_room_mic_tests {
    use super::*;
    use crate::sim_room::{push_song_output, use_test_ring, RoomConfig, SimRoom};

    /// Runs `voice` through the fake mic processing path and returns the processed samples.
    fn capture(room: &mut Option<FakeRoom>, voice: &[f32]) -> Vec<f32> {
        let store = Arc::new(parking_lot::Mutex::new(Vec::<f32>::new()));
        let sink = store.clone();
        let tap: SampleTapCallback =
            Arc::new(move |s: &[f32], _, _| sink.lock().extend_from_slice(s));
        let tap_slot = Arc::new(parking_lot::RwLock::new(Some(tap)));
        let mut processor = MicProcessor::with_options_and_tap(
            48_000,
            1,
            0,
            1.0,
            None,
            Arc::new(AtomicBool::new(false)),
            Arc::new(MicLiveStatus::new()),
            tap_slot,
        );
        for chunk in voice.chunks(480) {
            feed_fake_mic(&mut processor, room, chunk, 1);
        }
        let out = store.lock().clone();
        out
    }

    fn bits(v: &[f32]) -> Vec<u32> {
        v.iter().map(|x| x.to_bits()).collect()
    }

    #[test]
    fn coupling_minus_100_is_bit_identical_to_no_room() {
        use_test_ring();
        let mut audible: Option<FakeRoom> = Some(
            SimRoom::new(
                &RoomConfig {
                    coupling_db: -6.0,
                    delay_ms: 40.0,
                    tail_ms: 150.0,
                    drift_ppm: 0.0,
                    ir_path: None,
                },
                48_000,
            )
            .expect("room"),
        );
        let voice: Vec<f32> = (0..24_000)
            .map(|i| 0.3 * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / 48_000.0).sin())
            .collect();
        let mut no_room: Option<FakeRoom> = None;
        let mut silent: Option<FakeRoom> =
            RoomConfig::from_settings(Some("-100"), Some("40"), None, None, None)
                .map(|c| SimRoom::new(&c, 48_000).expect("room"));
        assert!(silent.is_none(), "-100 dB must not build a room");

        // Song is playing, so only the room could change the output.
        let song: Vec<f32> = (0..48_000)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48_000.0).sin())
            .collect();
        let stereo: Vec<f32> = song.iter().flat_map(|&s| [s, s]).collect();
        push_song_output(&stereo, 2, 48_000);

        let a = capture(&mut no_room, &voice);
        let b = capture(&mut silent, &voice);
        assert_eq!(bits(&a), bits(&b), "output differs from today's fake mic");

        // The same input with an audible room must differ, so the comparison above means something.
        let c = capture(&mut audible, &voice);
        assert_ne!(bits(&a), bits(&c));
    }

    #[test]
    fn fake_mic_hears_song_through_room_in_real_time_order() {
        use_test_ring();
        // Engine pushes 10 ms of song, then the fake mic processes 10 ms of (silent) voice, repeatedly.
        // The song is a 1 kHz tone at 0.5 amplitude. Voice is silent, so anything out is the room.
        let sr_out = 48_000u32;
        let mut room: Option<FakeRoom> = Some(
            SimRoom::new(
                &RoomConfig {
                    coupling_db: -6.0,
                    delay_ms: 40.0,
                    tail_ms: 150.0,
                    drift_ppm: 0.0,
                    ir_path: None,
                },
                44_100,
            )
            .expect("room"),
        );
        let mut voice_out = Vec::new();
        let mut t = 0usize;
        let store = Arc::new(parking_lot::Mutex::new(Vec::<f32>::new()));
        let sink = store.clone();
        let tap: SampleTapCallback =
            Arc::new(move |s: &[f32], _, _| sink.lock().extend_from_slice(s));
        let mut processor = MicProcessor::with_options_and_tap(
            44_100,
            1,
            0,
            1.0,
            None,
            Arc::new(AtomicBool::new(false)),
            Arc::new(MicLiveStatus::new()),
            Arc::new(parking_lot::RwLock::new(Some(tap))),
        );
        for _ in 0..100 {
            let mut block = Vec::with_capacity(960);
            for _ in 0..480 {
                let s =
                    0.5 * (2.0 * std::f32::consts::PI * 1000.0 * t as f32 / sr_out as f32).sin();
                block.push(s);
                block.push(s);
                t += 1;
            }
            push_song_output(&block, 2, sr_out);
            let silent_voice = vec![0.0f32; 441];
            feed_fake_mic(&mut processor, &mut room, &silent_voice, 1);
        }
        voice_out.extend(store.lock().iter().copied());

        let onset = voice_out
            .iter()
            .position(|v| v.abs() > 1e-4)
            .expect("room must be heard");
        let onset_ms = onset as f32 * 1000.0 / 44_100.0;
        // The song starts at the room's start, so the first audible sample is one delay later.
        assert!(
            (onset_ms - 40.0).abs() <= 1.0,
            "room heard after {onset_ms} ms, expected 40 ms"
        );
        let late = &voice_out[(0.1 * 44_100.0) as usize..];
        let rms = (late.iter().map(|v| v * v).sum::<f32>() / late.len() as f32).sqrt();
        assert!(rms > 0.01, "room output too quiet after onset: rms {rms}");
        eprintln!("sim room live: onset {onset_ms:.2} ms, rms after 100 ms {rms:.4}");
    }
}
