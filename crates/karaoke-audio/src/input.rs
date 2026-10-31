use crate::echo_canceller::{AcousticEchoCanceller, EchoCancellerConfig, SpeakerReferenceBuffer};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::StreamConfig;
use crossbeam_channel::Sender;
use karaoke_core::{PitchDetector, PitchResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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
}

impl MicPitchStream {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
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
    start_mic_pitch_tracking_with_aec(device_id, channel, pitch_sender, None, None)
}

pub fn start_mic_pitch_tracking_with_aec(
    device_id: Option<&str>,
    channel: Option<u32>,
    pitch_sender: Sender<PitchResult>,
    reference_buffer: Option<Arc<SpeakerReferenceBuffer>>,
    echo_config: Option<EchoCancellerConfig>,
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

    let (ready_tx, ready_rx) = crossbeam_channel::bounded::<Result<(), String>>(1);

    let thread = std::thread::spawn(move || {
        const WINDOW_SIZE: usize = 2048;
        const HOP_SIZE: usize = 512;

        let mut sample_accumulator = Vec::with_capacity(WINDOW_SIZE * 2);
        let pitch_detector = PitchDetector::new(sample_rate);
        let thread_running = running_clone.clone();

        let stream_result = device.build_input_stream(
            &config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                if !thread_running.load(Ordering::Relaxed) {
                    return;
                }

                let mut mono_chunk = Vec::with_capacity(data.len() / channels.max(1));

                if channels == 1 {
                    mono_chunk.extend_from_slice(data);
                } else if target_channel == 0 {
                    // Mixdown of all channels
                    for chunk in data.chunks_exact(channels) {
                        let sample = chunk.iter().sum::<f32>() / channels as f32;
                        mono_chunk.push(sample);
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
                        mono_chunk.push(sample);
                    }
                }

                // Process through Acoustic Echo Canceller if active
                let mut is_bleed = false;
                if let Some(ref c_lock) = canceller_cb {
                    let mut cleaned = vec![0.0f32; mono_chunk.len()];
                    let mut c = c_lock.lock();
                    let (_, bleed) = c.process_samples(&mono_chunk, &mut cleaned);
                    sample_accumulator.extend_from_slice(&cleaned);
                    is_bleed = bleed;
                } else {
                    sample_accumulator.extend_from_slice(&mono_chunk);
                }

                while sample_accumulator.len() >= WINDOW_SIZE {
                    let window = &sample_accumulator[..WINDOW_SIZE];
                    if !is_bleed {
                        if let Some(result) = pitch_detector.detect_pitch(window) {
                            let is_echo = if let Some(ref c_lock) = canceller_cb {
                                c_lock.lock().is_pitch_echo(result.semitone, result.clarity)
                            } else {
                                false
                            };
                            if !is_echo {
                                let _ = pitch_sender.try_send(result);
                            }
                        }
                    }
                    sample_accumulator.drain(..HOP_SIZE);
                }
            },
            |err| {
                eprintln!("Audio input stream error: {}", err);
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
        }),
        Ok(Err(err)) => Err(anyhow::anyhow!("Failed to start microphone: {}", err)),
        Err(_) => Err(anyhow::anyhow!("Audio thread initialization failed")),
    }
}
