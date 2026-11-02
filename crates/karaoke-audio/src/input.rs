use crate::echo_canceller::{AcousticEchoCanceller, EchoCancellerConfig, SpeakerReferenceBuffer};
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
    let host = cpal::default_host();
    let default_device_name = host.default_input_device().and_then(|d| d.name().ok());

    let mut raw_devices = Vec::new();
    let mut name_counts = HashMap::new();

    for (idx, device) in host.input_devices()?.enumerate() {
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

    let mut seen_counts: HashMap<String, usize> = HashMap::new();
    let mut devices = Vec::new();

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
    let host = cpal::default_host();
    let device = match device_id {
        Some(target_id) => {
            let mut found = None;
            for (idx, d) in host.input_devices()?.enumerate() {
                if let Ok(name) = d.name() {
                    let id = format!("input_{}_{}", idx, name);
                    if id == target_id || name == target_id {
                        found = Some(d);
                        break;
                    }
                }
            }
            match found {
                Some(d) => d,
                None => host
                    .input_devices()?
                    .find(|d| d.name().map(|n| n == target_id).unwrap_or(false))
                    .ok_or_else(|| anyhow::anyhow!("Input device '{}' not found", target_id))?,
            }
        }
        None => host
            .default_input_device()
            .ok_or_else(|| anyhow::anyhow!("No default input device available"))?,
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
        const WINDOW_SIZE: usize = 2048; // 42.6ms at 48kHz: gives 4+ full periods for low male vocals (60-120Hz)
        const HOP_SIZE: usize = 512; // 10.6ms update hop: gives rapid 94Hz live pitch updates with half CPU usage

        let mut sample_accumulator = Vec::with_capacity(WINDOW_SIZE * 2);
        let pitch_detector = PitchDetector::new(sample_rate);
        let thread_running = running_clone.clone();

        let mic_gain = gain.unwrap_or(2.5).clamp(0.5, 8.0);

        let stream_result = device.build_input_stream(
            &config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                if !thread_running.load(Ordering::Relaxed) {
                    return;
                }

                let mut mono_chunk = Vec::with_capacity(data.len() / channels.max(1));

                // Software Mic Gain Boost with C^1 Continuous Soft Limiter
                // Solves quiet MacBook built-in mics and unamplified USB interfaces without digital clicks
                let apply_gain_and_soft_limit = |raw: f32| -> f32 {
                    crate::mic_monitor::soft_clip(raw * mic_gain)
                };

                if channels == 1 {
                    for &sample in data {
                        mono_chunk.push(apply_gain_and_soft_limit(sample));
                    }
                } else if target_channel == 0 {
                    // Mixdown of all channels
                    for chunk in data.chunks_exact(channels) {
                        let sample = chunk.iter().sum::<f32>() / channels as f32;
                        mono_chunk.push(apply_gain_and_soft_limit(sample));
                    }
                } else {
                    // Extract specific 1-indexed channel (e.g. 1 -> index 0, 2 -> index 1)
                    let ch_idx = (target_channel as usize).saturating_sub(1);
                    for chunk in data.chunks_exact(channels) {
                        let sample = if ch_idx < chunk.len() {
                            chunk[ch_idx]
                        } else {
                            chunk[0]
                        };
                        mono_chunk.push(apply_gain_and_soft_limit(sample));
                    }
                }

                // Process through Acoustic Echo Canceller if active
                if let Some(ref c_lock) = canceller_cb {
                    let mut cleaned = vec![0.0f32; mono_chunk.len()];
                    let mut c = c_lock.lock();
                    let _ = c.process_samples(&mono_chunk, &mut cleaned);

                    // Debug voice recording capture
                    {
                        let mut session_opt = DEBUG_SESSION.lock();
                        if let Some(session) = session_opt.as_mut() {
                            session.sample_rate = sample_rate;
                            session.buffer.extend_from_slice(&cleaned);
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

                    // Feed to live mic monitor hub for speaker mixing (clean natural voice, not AEC residual)
                    if let Some(ref chan) = monitor_channel {
                        let out_sr = monitor_hub_cb
                            .as_ref()
                            .map(|h| h.output_sample_rate())
                            .unwrap_or(sample_rate);
                        chan.push_samples(&mono_chunk, sample_rate, out_sr);
                    }

                    sample_accumulator.extend_from_slice(&cleaned);
                } else {
                    // Debug voice recording capture
                    {
                        let mut session_opt = DEBUG_SESSION.lock();
                        if let Some(session) = session_opt.as_mut() {
                            session.sample_rate = sample_rate;
                            session.buffer.extend_from_slice(&mono_chunk);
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

                    // Feed to live mic monitor hub for speaker mixing
                    if let Some(ref chan) = monitor_channel {
                        let out_sr = monitor_hub_cb
                            .as_ref()
                            .map(|h| h.output_sample_rate())
                            .unwrap_or(sample_rate);
                        chan.push_samples(&mono_chunk, sample_rate, out_sr);
                    }

                    sample_accumulator.extend_from_slice(&mono_chunk);
                }

                while sample_accumulator.len() >= WINDOW_SIZE {
                    let window = &sample_accumulator[..WINDOW_SIZE];
                    if let Some(result) = pitch_detector.detect_pitch(window) {
                        let _ = pitch_sender.try_send(result);
                    }
                    sample_accumulator.drain(..HOP_SIZE);
                }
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
