use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleRate, StreamConfig};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackState {
    pub position_ms: f64,
    pub duration_ms: f64,
    pub is_playing: bool,
    pub finished: bool,
    pub vocal_volume: f32,
}

pub struct DecodedAudio {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>, // stereo interleaved: [L, R, L, R, ...]
    pub duration_ms: f64,
}

pub fn decode_audio_file<P: AsRef<Path>>(path: P) -> Result<DecodedAudio> {
    let path_ref = path.as_ref();
    let file_bytes = std::fs::read(path_ref)
        .with_context(|| format!("Failed to read audio file: {:?}", path_ref))?;

    // Fast-path: Instant zero-copy RIFF/WAVE parsing (5ms instead of 900ms)
    if let Some(decoded) = try_decode_wav(&file_bytes) {
        return Ok(decoded);
    }

    let cursor = std::io::Cursor::new(file_bytes);
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path_ref.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &format_opts, &metadata_opts)
        .with_context(|| format!("Failed to probe audio format: {:?}", path_ref))?;

    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow::anyhow!("No valid audio track found in {:?}", path_ref))?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let channels = track.codec_params.channels.map(|c| c.count() as u16).unwrap_or(2);

    let dec_opts = DecoderOptions::default();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &dec_opts)
        .with_context(|| "Failed to create audio decoder")?;

    let mut sample_buf = None;
    let mut all_samples = Vec::new();

    if let Some(n_frames) = track.codec_params.n_frames {
        all_samples.reserve((n_frames * 2) as usize);
    }

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(ref err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(Error::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => {
                break;
            }
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                if sample_buf.is_none() {
                    let spec = *decoded.spec();
                    let duration = decoded.capacity() as u64;
                    sample_buf = Some(SampleBuffer::<f32>::new(duration, spec));
                }

                if let Some(buf) = sample_buf.as_mut() {
                    buf.copy_interleaved_ref(decoded);
                    let samples = buf.samples();
                    if channels == 1 {
                        all_samples.reserve(samples.len() * 2);
                        for &s in samples {
                            all_samples.push(s);
                            all_samples.push(s);
                        }
                    } else if channels == 2 {
                        all_samples.extend_from_slice(samples);
                    } else if channels > 2 {
                        let ch = channels as usize;
                        for frame in samples.chunks(ch) {
                            all_samples.push(frame[0]);
                            all_samples.push(frame.get(1).copied().unwrap_or(frame[0]));
                        }
                    }
                }
            }
            Err(Error::DecodeError(err)) => {
                tracing::warn!("Decode error on packet: {:?}", err);
                continue;
            }
            Err(_) => {
                break;
            }
        }
    }

    let frames = all_samples.len() / 2;
    let duration_ms = (frames as f64 / sample_rate as f64) * 1000.0;

    Ok(DecodedAudio {
        sample_rate,
        channels: 2,
        samples: all_samples,
        duration_ms,
    })
}

fn try_decode_wav(bytes: &[u8]) -> Option<DecodedAudio> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }

    let mut cursor = 12;
    let mut format_tag = 1u16;
    let mut channels = 2u16;
    let mut sample_rate = 44100u32;
    let mut bits_per_sample = 16u16;
    let mut data_offset = 0usize;
    let mut data_len = 0usize;

    while cursor + 8 <= bytes.len() {
        let chunk_id = &bytes[cursor..cursor + 4];
        let chunk_size = u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().ok()?) as usize;
        let chunk_data_start = cursor + 8;
        let next_chunk = chunk_data_start + chunk_size;

        if chunk_id == b"fmt " && chunk_size >= 16 {
            format_tag = u16::from_le_bytes(bytes[chunk_data_start..chunk_data_start + 2].try_into().ok()?);
            channels = u16::from_le_bytes(bytes[chunk_data_start + 2..chunk_data_start + 4].try_into().ok()?);
            sample_rate = u32::from_le_bytes(bytes[chunk_data_start + 4..chunk_data_start + 8].try_into().ok()?);
            bits_per_sample = u16::from_le_bytes(bytes[chunk_data_start + 14..chunk_data_start + 16].try_into().ok()?);
        } else if chunk_id == b"data" {
            data_offset = chunk_data_start;
            data_len = chunk_size.min(bytes.len().saturating_sub(chunk_data_start));
            break;
        }

        cursor = next_chunk;
    }

    if data_offset == 0 || data_len == 0 {
        return None;
    }

    let raw_data = &bytes[data_offset..data_offset + data_len];
    let num_samples = data_len / (bits_per_sample as usize / 8);
    let mut samples = Vec::with_capacity(if channels == 1 { num_samples * 2 } else { num_samples });

    if bits_per_sample == 16 && format_tag == 1 {
        let count = data_len / 2;
        let pcm_slice: &[i16] = unsafe {
            std::slice::from_raw_parts(raw_data.as_ptr() as *const i16, count)
        };
        if channels == 1 {
            samples.reserve_exact(count * 2);
            for &s in pcm_slice {
                let f = s as f32 / 32768.0;
                samples.push(f);
                samples.push(f);
            }
        } else if channels == 2 {
            samples = pcm_slice.iter().map(|&s| s as f32 / 32768.0).collect();
        } else {
            let ch = channels as usize;
            for frame in pcm_slice.chunks(ch) {
                samples.push(frame[0] as f32 / 32768.0);
                samples.push(frame.get(1).copied().unwrap_or(frame[0]) as f32 / 32768.0);
            }
        }
    } else if bits_per_sample == 32 && format_tag == 3 {
        let count = data_len / 4;
        let pcm_slice: &[f32] = unsafe {
            std::slice::from_raw_parts(raw_data.as_ptr() as *const f32, count)
        };
        if channels == 1 {
            for &s in pcm_slice {
                samples.push(s);
                samples.push(s);
            }
        } else if channels == 2 {
            samples.extend_from_slice(pcm_slice);
        } else {
            let ch = channels as usize;
            for frame in pcm_slice.chunks(ch) {
                samples.push(frame[0]);
                samples.push(frame.get(1).copied().unwrap_or(frame[0]));
            }
        }
    } else {
        return None;
    }

    let frames = samples.len() / 2;
    let duration_ms = (frames as f64 / sample_rate as f64) * 1000.0;

    Some(DecodedAudio {
        sample_rate,
        channels: 2,
        samples,
        duration_ms,
    })
}

#[derive(Clone)]
pub struct AudioClock {
    pub current_frame: Arc<AtomicUsize>,
    pub sample_rate: u32,
    pub is_playing: Arc<AtomicBool>,
}

impl AudioClock {
    pub fn get_position_ms(&self) -> f64 {
        let frame = self.current_frame.load(Ordering::Relaxed);
        (frame as f64 / self.sample_rate as f64) * 1000.0
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing.load(Ordering::Relaxed)
    }
}

pub struct AudioPlaybackEngine {
    _running: Arc<AtomicBool>,
    _thread: Option<std::thread::JoinHandle<()>>,
    current_frame: Arc<AtomicUsize>,
    total_frames: usize,
    sample_rate: u32,
    vocal_gain: Arc<AtomicU32>,
    is_playing: Arc<AtomicBool>,
    is_finished: Arc<AtomicBool>,
}

impl Drop for AudioPlaybackEngine {
    fn drop(&mut self) {
        self._running.store(false, Ordering::SeqCst);
        if let Some(t) = self._thread.take() {
            let _ = t.join();
        }
    }
}

impl AudioPlaybackEngine {
    pub fn new(
        backing: DecodedAudio,
        vocals: Option<DecodedAudio>,
        initial_vocal_volume: f32,
        start_ms: f64,
    ) -> Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| anyhow::anyhow!("No default audio output device available"))?;

        let sample_rate = backing.sample_rate;
        let config = StreamConfig {
            channels: 2,
            sample_rate: SampleRate(sample_rate),
            buffer_size: cpal::BufferSize::Default,
        };

        let backing_samples = Arc::new(backing.samples);
        let vocals_samples = Arc::new(vocals.map(|v| v.samples).unwrap_or_default());

        let total_frames = backing_samples.len() / 2;
        let initial_frame = ((start_ms / 1000.0) * sample_rate as f64).round() as usize;
        let current_frame = Arc::new(AtomicUsize::new(initial_frame.min(total_frames)));

        let vocal_gain = Arc::new(AtomicU32::new(initial_vocal_volume.clamp(0.0, 1.0).to_bits()));
        // Initially paused until both audio and video engines are ready
        let is_playing = Arc::new(AtomicBool::new(false));
        let is_finished = Arc::new(AtomicBool::new(false));

        let current_frame_cb = Arc::clone(&current_frame);
        let vocal_gain_cb = Arc::clone(&vocal_gain);
        let is_playing_cb = Arc::clone(&is_playing);
        let is_finished_cb = Arc::clone(&is_finished);

        let backing_cb = Arc::clone(&backing_samples);
        let vocals_cb = Arc::clone(&vocals_samples);

        let running = Arc::new(AtomicBool::new(true));
        let running_thread = Arc::clone(&running);

        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<Result<(), String>>(1);

        let thread = std::thread::spawn(move || {
            let stream_res = device.build_output_stream(
                &config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    for frame in data.chunks_mut(2) {
                        if !is_playing_cb.load(Ordering::Relaxed) {
                            frame[0] = 0.0;
                            if frame.len() > 1 {
                                frame[1] = 0.0;
                            }
                            continue;
                        }

                        let idx = current_frame_cb.fetch_add(1, Ordering::Relaxed);
                        if idx < total_frames {
                            let b_left = backing_cb.get(idx * 2).copied().unwrap_or(0.0);
                            let b_right = backing_cb.get(idx * 2 + 1).copied().unwrap_or(b_left);

                            let v_left = vocals_cb.get(idx * 2).copied().unwrap_or(0.0);
                            let v_right = vocals_cb.get(idx * 2 + 1).copied().unwrap_or(v_left);

                            let v_gain = f32::from_bits(vocal_gain_cb.load(Ordering::Relaxed));
                            let b_gain = 1.0 - (v_gain * 0.3);

                            let out_l = (b_left * b_gain + v_left * v_gain).clamp(-1.0, 1.0);
                            let out_r = (b_right * b_gain + v_right * v_gain).clamp(-1.0, 1.0);

                            frame[0] = out_l;
                            if frame.len() > 1 {
                                frame[1] = out_r;
                            }
                        } else {
                            frame[0] = 0.0;
                            if frame.len() > 1 {
                                frame[1] = 0.0;
                            }
                            is_finished_cb.store(true, Ordering::SeqCst);
                        }
                    }
                },
                |err| {
                    tracing::error!("CPAL audio playback stream error: {:?}", err);
                },
                None,
            );

            match stream_res {
                Ok(stream) => {
                    if let Err(e) = stream.play() {
                        let _ = ready_tx.send(Err(e.to_string()));
                        return;
                    }
                    let _ = ready_tx.send(Ok(()));
                    while running_thread.load(Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e.to_string()));
                }
            }
        });

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                _running: running,
                _thread: Some(thread),
                current_frame,
                total_frames,
                sample_rate,
                vocal_gain,
                is_playing,
                is_finished,
            }),
            Ok(Err(e)) => Err(anyhow::anyhow!("Failed to build audio output stream: {}", e)),
            Err(_) => Err(anyhow::anyhow!("Audio playback thread failed to start")),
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
        self.current_frame.store(target_frame.min(self.total_frames), Ordering::SeqCst);
        if target_frame < self.total_frames {
            self.is_finished.store(false, Ordering::SeqCst);
        }
    }

    pub fn set_vocal_volume(&self, volume: f32) {
        self.vocal_gain.store(volume.clamp(0.0, 1.0).to_bits(), Ordering::SeqCst);
    }

    pub fn get_position_ms(&self) -> f64 {
        let frame = self.current_frame.load(Ordering::Relaxed);
        (frame as f64 / self.sample_rate as f64) * 1000.0
    }

    pub fn duration_ms(&self) -> f64 {
        (self.total_frames as f64 / self.sample_rate as f64) * 1000.0
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing.load(Ordering::Relaxed)
    }

    pub fn is_finished(&self) -> bool {
        self.is_finished.load(Ordering::Relaxed)
    }

    pub fn state(&self) -> PlaybackState {
        PlaybackState {
            position_ms: self.get_position_ms(),
            duration_ms: self.duration_ms(),
            is_playing: self.is_playing(),
            finished: self.is_finished(),
            vocal_volume: f32::from_bits(self.vocal_gain.load(Ordering::Relaxed)),
        }
    }
}

pub struct MediaPlaybackManager {
    audio: AudioPlaybackEngine,
    video: Option<crate::video::VideoEngine>,
}

impl MediaPlaybackManager {
    pub async fn start(
        backing_path: String,
        vocals_path: Option<String>,
        video_path_or_url: Option<String>,
        videogap_ms: Option<f64>,
        initial_vocal_volume: f32,
        start_ms: f64,
    ) -> Result<Self> {
        let bp = backing_path.clone();
        let backing_fut = tokio::task::spawn_blocking(move || decode_audio_file(&bp));

        let vp_opt = vocals_path.clone();
        let vocals_fut = tokio::task::spawn_blocking(move || {
            vp_opt.as_ref().and_then(|vp| decode_audio_file(vp).ok())
        });

        let (backing_res, vocals_res) = tokio::join!(backing_fut, vocals_fut);
        let backing = backing_res.context("Backing audio task failed")??;
        let vocals = vocals_res.unwrap_or(None);

        let audio = AudioPlaybackEngine::new(backing, vocals, initial_vocal_volume, start_ms)?;
        let clock = audio.clock();

        let video = if let Some(v_src) = video_path_or_url {
            let gap = videogap_ms.unwrap_or(0.0);
            crate::video::VideoEngine::start(v_src, gap, start_ms, clock).await.ok()
        } else {
            None
        };

        // Start playback in unison once both audio stream and video loopback are prepared
        audio.play();

        Ok(Self { audio, video })
    }

    pub fn video_stream_url(&self) -> Option<String> {
        self.video.as_ref().map(|v| v.stream_url())
    }

    pub fn play(&self) {
        self.audio.play();
    }

    pub fn pause(&self) {
        self.audio.pause();
    }

    pub async fn seek(&self, position_ms: f64) -> Result<()> {
        self.audio.seek(position_ms);
        if let Some(v) = &self.video {
            v.seek(position_ms).await?;
        }
        Ok(())
    }

    pub fn set_vocal_volume(&self, volume: f32) {
        self.audio.set_vocal_volume(volume);
    }

    pub fn state(&self) -> PlaybackState {
        self.audio.state()
    }

    pub async fn stop(&mut self) {
        self.audio.pause();
        if let Some(v) = self.video.take() {
            v.stop().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_info() {
        let host = cpal::default_host();
        if let Some(device) = host.default_output_device() {
            println!("Default output device: {}", device.name().unwrap_or_default());
            if let Ok(config) = device.default_output_config() {
                println!("Default output config: sample_rate={}, channels={}", config.sample_rate().0, config.channels());
            }
        }
    }

    #[test]
    fn test_decode_bohemian_rhapsody() {
        let path = "../../songs/Queen - Bohemian Rhapsody/audio.mp3";
        if Path::new(path).exists() {
            let decoded = decode_audio_file(path).expect("Failed to decode Queen audio.mp3");
            assert!(decoded.samples.len() > 1000);
            assert_eq!(decoded.channels, 2);
            assert!(decoded.duration_ms > 10000.0);
        }

        let wav_path = "../../songs/Im the one/instrumental.wav";
        if Path::new(wav_path).exists() {
            let start = std::time::Instant::now();
            let decoded = decode_audio_file(wav_path).expect("Failed to decode instrumental.wav");
            println!("Decoded instrumental.wav in {:?}, duration: {}s", start.elapsed(), decoded.duration_ms / 1000.0);
        }
    }
}


