use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::StreamConfig;
use crossbeam_channel::Sender;
use karaoke_core::{PitchDetector, PitchResult};
use serde::{Deserialize, Serialize};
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
    pub default: bool,
}

pub fn list_input_devices() -> Result<Vec<AudioDeviceInfo>, anyhow::Error> {
    let host = cpal::default_host();
    let default_device_name = host.default_input_device().and_then(|d| d.name().ok());

    let mut devices = Vec::new();
    for (idx, device) in host.input_devices()?.enumerate() {
        if let Ok(name) = device.name() {
            let is_default = default_device_name.as_ref() == Some(&name);
            devices.push(AudioDeviceInfo {
                id: format!("input_{}_{}", idx, name),
                name,
                default: is_default,
            });
        }
    }
    Ok(devices)
}

pub struct MicPitchStream {
    running: Arc<AtomicBool>,
    _thread: Option<std::thread::JoinHandle<()>>,
}

impl MicPitchStream {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

pub fn start_mic_pitch_tracking(
    device_name: Option<&str>,
    channel_route: ChannelRoute,
    pitch_sender: Sender<PitchResult>,
) -> Result<MicPitchStream, anyhow::Error> {
    let host = cpal::default_host();
    let device = match device_name {
        Some(name) => host
            .input_devices()?
            .find(|d| d.name().map(|n| n == name).unwrap_or(false))
            .ok_or_else(|| anyhow::anyhow!("Input device '{}' not found", name))?,
        None => host
            .default_input_device()
            .ok_or_else(|| anyhow::anyhow!("No default input device available"))?,
    };

    let default_config = device.default_input_config()?;
    let sample_rate = default_config.sample_rate().0;
    let channels = default_config.channels() as usize;
    let config: StreamConfig = default_config.into();

    let running = Arc::new(AtomicBool::new(true));
    let running_clone = running.clone();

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

                if channels == 1 {
                    sample_accumulator.extend_from_slice(data);
                } else {
                    for chunk in data.chunks_exact(channels) {
                        let sample = match channel_route {
                            ChannelRoute::LeftOnly => chunk[0],
                            ChannelRoute::RightOnly => {
                                if chunk.len() > 1 {
                                    chunk[1]
                                } else {
                                    chunk[0]
                                }
                            }
                            ChannelRoute::All => chunk.iter().sum::<f32>() / channels as f32,
                        };
                        sample_accumulator.push(sample);
                    }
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
        }),
        Ok(Err(err)) => Err(anyhow::anyhow!("Failed to start microphone: {}", err)),
        Err(_) => Err(anyhow::anyhow!("Audio thread initialization failed")),
    }
}
