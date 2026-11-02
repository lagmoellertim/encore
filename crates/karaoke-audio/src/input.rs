use crate::echo_canceller::{AcousticEchoCanceller, EchoCancellerConfig, SpeakerReferenceBuffer};
use anyhow::Context;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::StreamConfig;
use crossbeam_channel::Sender;
use karaoke_core::{PitchDetector, PitchResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

struct DebugRecordingSession {
    buffer: Vec<f32>,
    target_samples: usize,
    sample_rate: u32,
    file_path: String,
}

static DEBUG_SESSION: parking_lot::Mutex<Option<DebugRecordingSession>> = parking_lot::Mutex::new(None);

pub fn start_voice_debug_recording(duration_secs: f32, file_path: &str) -> Result<(), String> {
    let mut lock = DEBUG_SESSION.lock();
    *lock = Some(DebugRecordingSession {
        buffer: Vec::with_capacity((duration_secs.max(1.0) * 48000.0) as usize),
        target_samples: (duration_secs.max(1.0) * 48000.0) as usize,
        sample_rate: 44100,
        file_path: file_path.to_string(),
    });
    Ok(())
}

pub fn is_voice_debug_recording() -> bool {
    DEBUG_SESSION.lock().is_some()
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
pub fn read_audio_file<P: AsRef<std::path::Path>>(path: P) -> anyhow::Result<(Vec<f32>, u32, usize)> {
    use std::fs::File;
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let path_ref = path.as_ref();
    let file = File::open(path_ref).with_context(|| format!("Failed to open audio file {:?}", path_ref))?;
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
            if sample_buf.as_ref().map(|b: &SampleBuffer<f32>| b.capacity() < cap).unwrap_or(true) {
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

#[derive(Debug, Clone)]
pub struct FakeMicSpec {
    pub id: String,
    pub name: String,
    pub path: String,
}

pub fn get_fake_mic_specs() -> Vec<FakeMicSpec> {
    #[cfg(any(debug_assertions, test))]
    {
        if let Ok(val) = std::env::var("AURA_FAKE_MICS") {
            return val
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .enumerate()
                .map(|(idx, path)| {
                    let id = format!("fake_mic_{}", idx + 1);
                    let name = format!("Fake mic {} ({})", idx + 1, path);
                    FakeMicSpec { id, name, path }
                })
                .collect();
        }
    }
    Vec::new()
}

/// Dedicated per-chunk microphone processor encapsulating gain boost, soft limiting,
/// echo cancellation, mic monitoring, sample accumulation and MPM pitch detection.
pub struct MicProcessor {
    sample_rate: u32,
    channels: usize,
    target_channel: u32,
    mic_gain: f32,
    pitch_detector: PitchDetector,
    sample_accumulator: Vec<f32>,
    pitch_sender: Option<Sender<PitchResult>>,
    canceller: Option<Arc<parking_lot::Mutex<AcousticEchoCanceller>>>,
    monitor_channel: Option<Arc<crate::mic_monitor::MicChannelBuffer>>,
    monitor_hub: Option<Arc<crate::mic_monitor::MicMonitorHub>>,
}

impl MicProcessor {
    pub const WINDOW_SIZE: usize = 2048; // 42.6ms at 48kHz: gives 4+ full periods for low male vocals (60-120Hz)
    pub const HOP_SIZE: usize = 512;    // 10.6ms update hop: gives rapid 94Hz live pitch updates with half CPU usage

    pub fn new(
        sample_rate: u32,
        channels: usize,
        target_channel: u32,
        mic_gain: f32,
        pitch_sender: Option<Sender<PitchResult>>,
    ) -> Self {
        Self::with_aec_and_monitor(
            sample_rate,
            channels,
            target_channel,
            mic_gain,
            pitch_sender,
            None,
            None,
            None,
        )
    }

    pub fn with_aec_and_monitor(
        sample_rate: u32,
        channels: usize,
        target_channel: u32,
        mic_gain: f32,
        pitch_sender: Option<Sender<PitchResult>>,
        canceller: Option<Arc<parking_lot::Mutex<AcousticEchoCanceller>>>,
        monitor_channel: Option<Arc<crate::mic_monitor::MicChannelBuffer>>,
        monitor_hub: Option<Arc<crate::mic_monitor::MicMonitorHub>>,
    ) -> Self {
        Self {
            sample_rate,
            channels: channels.max(1),
            target_channel,
            mic_gain: mic_gain.clamp(0.5, 8.0),
            pitch_detector: PitchDetector::new(sample_rate),
            sample_accumulator: Vec::with_capacity(Self::WINDOW_SIZE * 2),
            pitch_sender,
            canceller,
            monitor_channel,
            monitor_hub,
        }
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
        self.mic_gain
    }

    /// Process an interleaved chunk of audio samples and return any voiced PitchResults.
    pub fn process_samples(&mut self, data: &[f32]) -> Vec<PitchResult> {
        self.process_samples_detailed(data)
            .into_iter()
            .flatten()
            .collect()
    }

    /// Process an interleaved chunk of audio samples and return the result for every hop (Some if voiced, None if unvoiced).
    pub fn process_samples_detailed(&mut self, data: &[f32]) -> Vec<Option<PitchResult>> {
        let mut mono_chunk = Vec::with_capacity(data.len() / self.channels.max(1));

        // Software Mic Gain Boost with C^1 Continuous Soft Limiter
        let apply_gain_and_soft_limit = |raw: f32| -> f32 {
            crate::mic_monitor::soft_clip(raw * self.mic_gain)
        };

        if self.channels == 1 {
            for &sample in data {
                mono_chunk.push(apply_gain_and_soft_limit(sample));
            }
        } else if self.target_channel == 0 {
            // Mixdown of all channels
            for chunk in data.chunks_exact(self.channels) {
                let sample = chunk.iter().sum::<f32>() / self.channels as f32;
                mono_chunk.push(apply_gain_and_soft_limit(sample));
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
                mono_chunk.push(apply_gain_and_soft_limit(sample));
            }
        }

        // Process through Acoustic Echo Canceller if active
        let signal: Vec<f32>;
        if let Some(ref c_lock) = self.canceller {
            let mut cleaned = vec![0.0f32; mono_chunk.len()];
            let mut c = c_lock.lock();
            let _ = c.process_samples(&mono_chunk, &mut cleaned);

            // Feed to live mic monitor hub for speaker mixing (clean natural voice, not AEC residual)
            if let Some(ref chan) = self.monitor_channel {
                let out_sr = self
                    .monitor_hub
                    .as_ref()
                    .map(|h| h.output_sample_rate())
                    .unwrap_or(self.sample_rate);
                chan.push_samples(&mono_chunk, self.sample_rate, out_sr);
            }

            signal = cleaned;
        } else {
            // Feed to live mic monitor hub for speaker mixing
            if let Some(ref chan) = self.monitor_channel {
                let out_sr = self
                    .monitor_hub
                    .as_ref()
                    .map(|h| h.output_sample_rate())
                    .unwrap_or(self.sample_rate);
                chan.push_samples(&mono_chunk, self.sample_rate, out_sr);
            }

            signal = mono_chunk;
        }

        // Debug voice recording capture
        {
            let mut session_opt = DEBUG_SESSION.lock();
            if let Some(session) = session_opt.as_mut() {
                session.sample_rate = self.sample_rate;
                session.buffer.extend_from_slice(&signal);
                if session.buffer.len() >= session.target_samples {
                    let path = session.file_path.clone();
                    let buf = std::mem::take(&mut session.buffer);
                    let sr = session.sample_rate;
                    *session_opt = None;
                    std::thread::spawn(move || {
                        if let Err(e) = write_wav_file(&path, &buf, sr) {
                            tracing::error!("Failed to write debug wav: {}", e);
                        } else {
                            tracing::info!("Saved debug recording to {} ({} samples, {}Hz)", path, buf.len(), sr);
                        }
                    });
                }
            }
        }

        self.sample_accumulator.extend_from_slice(&signal);

        let mut results = Vec::new();
        while self.sample_accumulator.len() >= Self::WINDOW_SIZE {
            let window = &self.sample_accumulator[..Self::WINDOW_SIZE];
            let result = self.pitch_detector.detect_pitch(window);
            if let Some(ref res) = result {
                if let Some(ref sender) = self.pitch_sender {
                    let _ = sender.try_send(res.clone());
                }
            }
            results.push(result);
            self.sample_accumulator.drain(..Self::HOP_SIZE);
        }

        results
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ChannelRoute {
    #[default]
    All,
    LeftOnly,
    RightOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerPitchEvent {
    pub player: u8,
    pub pitch: PitchResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub default: bool,
    pub max_channels: u16,
}

pub fn list_input_devices() -> Result<Vec<AudioDeviceInfo>, anyhow::Error> {
    let mut devices = Vec::new();

    // Check for fake mic devices in debug/test environments
    let fake_mics = get_fake_mic_specs();
    for fake in &fake_mics {
        devices.push(AudioDeviceInfo {
            id: fake.id.clone(),
            name: fake.name.clone(),
            display_name: fake.name.clone(),
            default: false,
            max_channels: 1,
        });
    }

    let host = cpal::default_host();
    let default_device_name = host.default_input_device().and_then(|d| d.name().ok());

    let mut raw_devices = Vec::new();
    let mut name_counts = HashMap::new();

    if let Ok(input_devs) = host.input_devices() {
        for (idx, device) in input_devs.enumerate() {
            if let Ok(name) = device.name() {
                *name_counts.entry(name.clone()).or_insert(0) += 1;
                let max_channels = device
                    .default_input_config()
                    .map(|c| c.channels())
                    .unwrap_or_else(|_| {
                        device
                            .supported_input_configs()
                            .ok()
                            .and_then(|mut configs| configs.next().map(|c| c.channels()))
                            .unwrap_or(1)
                    });
                raw_devices.push((idx, name, max_channels));
            }
        }
    }

    let mut seen_counts: HashMap<String, usize> = HashMap::new();

    for (idx, name, max_channels) in raw_devices {
        let is_default = default_device_name.as_ref() == Some(&name);
        let total = *name_counts.get(&name).unwrap_or(&1);

        let display_name = if total > 1 {
            let count = seen_counts.entry(name.clone()).or_insert(0);
            *count += 1;
            format!("{} ({})", name, *count)
        } else {
            name.clone()
        };

        devices.push(AudioDeviceInfo {
            id: format!("input_{}_{}", idx, name),
            name,
            display_name,
            default: is_default,
            max_channels,
        });
    }

    if !devices.is_empty() && !devices.iter().any(|d| d.default) {
        devices[0].default = true;
    }

    Ok(devices)
}

pub struct MicPitchStream {
    running: Arc<AtomicBool>,
    _thread: Option<std::thread::JoinHandle<()>>,
    canceller: Option<Arc<parking_lot::Mutex<AcousticEchoCanceller>>>,
    monitor_hub: Option<Arc<crate::mic_monitor::MicMonitorHub>>,
    mic_id: Option<String>,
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
        if self.running.swap(false, Ordering::SeqCst) {
            if let (Some(ref hub), Some(ref id)) = (&self.monitor_hub, &self.mic_id) {
                hub.unregister_channel(id);
            }
        }
    }

    pub fn update_echo_config(&self, config: EchoCancellerConfig) {
        if let Some(ref c) = self.canceller {
            c.lock().update_config(config);
        }
    }
}

pub fn start_mic_pitch_tracking(
    device_id: Option<&str>,
    channel: Option<u32>,
    pitch_sender: Sender<PitchResult>,
) -> Result<MicPitchStream, anyhow::Error> {
    start_mic_pitch_tracking_with_aec(device_id, channel, None, pitch_sender, None, None)
}

pub fn start_mic_pitch_tracking_with_aec(
    device_id: Option<&str>,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_sender: Sender<PitchResult>,
    reference_buffer: Option<Arc<SpeakerReferenceBuffer>>,
    echo_config: Option<EchoCancellerConfig>,
) -> Result<MicPitchStream, anyhow::Error> {
    start_mic_pitch_tracking_full(
        device_id,
        channel,
        gain,
        pitch_sender,
        reference_buffer,
        echo_config,
        None,
        None,
    )
}

fn start_fake_mic_pitch_tracking(
    path: &str,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_sender: Sender<PitchResult>,
    reference_buffer: Option<Arc<SpeakerReferenceBuffer>>,
    echo_config: Option<EchoCancellerConfig>,
    mic_id: Option<String>,
    monitor_hub: Option<Arc<crate::mic_monitor::MicMonitorHub>>,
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
        return Err(anyhow::anyhow!("Fake mic audio file {:?} contains no samples", resolved));
    }

    let target_channel = channel.unwrap_or(0);
    let mic_gain = gain.unwrap_or(2.5).clamp(0.5, 8.0);

    let canceller_arc = reference_buffer.map(|ref_buf| {
        Arc::new(parking_lot::Mutex::new(AcousticEchoCanceller::new(
            ref_buf,
            echo_config.unwrap_or_default(),
        )))
    });
    let canceller_cb = canceller_arc.clone();

    let monitor_channel = if let (Some(ref hub), Some(ref id)) = (&monitor_hub, &mic_id) {
        Some(hub.register_channel(id))
    } else {
        None
    };

    let mut processor = MicProcessor::with_aec_and_monitor(
        sample_rate,
        channels,
        target_channel,
        mic_gain,
        Some(pitch_sender),
        canceller_cb,
        monitor_channel,
        monitor_hub.clone(),
    );

    let running = Arc::new(AtomicBool::new(true));
    let running_clone = running.clone();

    // 10 ms chunks: frames = round(sample_rate * 0.010)
    let chunk_frames = ((sample_rate as f32) * 0.010).round().max(1.0) as usize;
    let chunk_samples_len = chunk_frames * channels;

    let thread = std::thread::spawn(move || {
        let chunk_duration = std::time::Duration::from_millis(10);
        let mut next_tick = std::time::Instant::now();
        let mut cursor = 0;

        while running_clone.load(Ordering::Relaxed) {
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

            processor.process_samples(&chunk);
        }
    });

    Ok(MicPitchStream {
        running,
        _thread: Some(thread),
        canceller: canceller_arc,
        monitor_hub,
        mic_id,
    })
}

pub fn start_mic_pitch_tracking_full(
    device_id: Option<&str>,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_sender: Sender<PitchResult>,
    reference_buffer: Option<Arc<SpeakerReferenceBuffer>>,
    echo_config: Option<EchoCancellerConfig>,
    mic_id: Option<String>,
    monitor_hub: Option<Arc<crate::mic_monitor::MicMonitorHub>>,
) -> Result<MicPitchStream, anyhow::Error> {
    // Check if a fake mic should be used
    let fake_mics = get_fake_mic_specs();
    let fake_match = if !fake_mics.is_empty() {
        if let Some(target_id) = device_id {
            if !target_id.is_empty() {
                fake_mics.iter().find(|f| {
                    f.id == target_id
                        || f.name == target_id
                        || f.path == target_id
                        || target_id.starts_with(&f.id)
                }).cloned()
            } else {
                let idx = channel.map(|c| c.saturating_sub(1) as usize).unwrap_or(0);
                fake_mics.get(idx).or_else(|| fake_mics.first()).cloned()
            }
        } else {
            let idx = channel.map(|c| c.saturating_sub(1) as usize).unwrap_or(0);
            fake_mics.get(idx).or_else(|| fake_mics.first()).cloned()
        }
    } else {
        None
    };

    if let Some(fake) = fake_match {
        tracing::info!("Starting fake mic tracking for device '{}' with source '{}'", fake.id, fake.path);
        return start_fake_mic_pitch_tracking(
            &fake.path,
            channel,
            gain,
            pitch_sender,
            reference_buffer,
            echo_config,
            mic_id,
            monitor_hub,
        );
    }

    let host = cpal::default_host();
    let device = match device_id {
        Some(target_id) => {
            let mut found = None;
            if let Ok(input_devices) = host.input_devices() {
                for (idx, d) in input_devices.enumerate() {
                    if let Ok(name) = d.name() {
                        let id = format!("input_{}_{}", idx, name);
                        if id == target_id || name == target_id {
                            found = Some(d);
                            break;
                        }
                    }
                }
            }
            match found {
                Some(d) => d,
                None => {
                    let fallback_device = host
                        .input_devices()
                        .ok()
                        .and_then(|mut devs| devs.find(|d| d.name().map(|n| n == target_id).unwrap_or(false)));

                    if let Some(d) = fallback_device {
                        d
                    } else if !fake_mics.is_empty() {
                        let idx = channel.map(|c| c.saturating_sub(1) as usize).unwrap_or(0);
                        let fake = fake_mics.get(idx).or_else(|| fake_mics.first()).unwrap();
                        tracing::warn!(
                            "Input device '{}' not found, falling back to fake mic '{}'",
                            target_id,
                            fake.id
                        );
                        return start_fake_mic_pitch_tracking(
                            &fake.path,
                            channel,
                            gain,
                            pitch_sender,
                            reference_buffer,
                            echo_config,
                            mic_id,
                            monitor_hub,
                        );
                    } else {
                        return Err(anyhow::anyhow!("Input device '{}' not found", target_id));
                    }
                }
            }
        }
        None => match host.default_input_device() {
            Some(d) => d,
            None => {
                if !fake_mics.is_empty() {
                    let idx = channel.map(|c| c.saturating_sub(1) as usize).unwrap_or(0);
                    let fake = fake_mics.get(idx).or_else(|| fake_mics.first()).unwrap();
                    tracing::warn!("No default input device available, falling back to fake mic '{}'", fake.id);
                    return start_fake_mic_pitch_tracking(
                        &fake.path,
                        channel,
                        gain,
                        pitch_sender,
                        reference_buffer,
                        echo_config,
                        mic_id,
                        monitor_hub,
                    );
                }
                return Err(anyhow::anyhow!("No default input device available"));
            }
        }
    };

    let default_config = device.default_input_config()?;
    let sample_rate = default_config.sample_rate().0;
    let channels = default_config.channels() as usize;
    let config: StreamConfig = default_config.into();

    let target_channel = channel.unwrap_or(0); // 0 = all/mixdown, 1..N = 1-indexed channel

    let running = Arc::new(AtomicBool::new(true));
    let running_clone = running.clone();

    let canceller_arc = reference_buffer.map(|ref_buf| {
        Arc::new(parking_lot::Mutex::new(AcousticEchoCanceller::new(
            ref_buf,
            echo_config.unwrap_or_default(),
        )))
    });
    let canceller_cb = canceller_arc.clone();

    let monitor_channel = if let (Some(ref hub), Some(ref id)) = (&monitor_hub, &mic_id) {
        Some(hub.register_channel(id))
    } else {
        None
    };
    let monitor_hub_cb = monitor_hub.clone();

    let (ready_tx, ready_rx) = crossbeam_channel::bounded::<Result<(), String>>(1);

    let thread = std::thread::spawn(move || {
        let mic_gain = gain.unwrap_or(2.5).clamp(0.5, 8.0);
        let mut processor = MicProcessor::with_aec_and_monitor(
            sample_rate,
            channels,
            target_channel,
            mic_gain,
            Some(pitch_sender),
            canceller_cb,
            monitor_channel,
            monitor_hub_cb,
        );
        let thread_running = running_clone.clone();

        let stream_result = device.build_input_stream(
            &config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                if !thread_running.load(Ordering::Relaxed) {
                    return;
                }
                processor.process_samples(data);
            },
            |err| {
                tracing::error!("Audio input stream error: {}", err);
            },
            None,
        );

        match stream_result {
            Ok(stream) => {
                if let Err(e) = stream.play() {
                    let _ = ready_tx.send(Err(e.to_string()));
                    return;
                }
                let _ = ready_tx.send(Ok(()));

                while running_clone.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e.to_string()));
            }
        }
    });

    match ready_rx.recv() {
        Ok(Ok(())) => Ok(MicPitchStream {
            running,
            _thread: Some(thread),
            canceller: canceller_arc,
            monitor_hub,
            mic_id,
        }),
        Ok(Err(err)) => Err(anyhow::anyhow!("Failed to start microphone: {}", err)),
        Err(_) => Err(anyhow::anyhow!("Audio thread initialization failed")),
    }
}
