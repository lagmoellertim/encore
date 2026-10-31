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

use crate::echo_canceller::SpeakerReferenceBuffer;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackState {
    pub position_ms: f64,
    pub duration_ms: f64,
    pub is_playing: bool,
    pub finished: bool,
    pub vocal_volume: f32,
}

#[derive(Clone)]
pub struct StreamingAudio {
    pub sample_rate: u32,
    pub samples: Arc<parking_lot::RwLock<Vec<f32>>>,
    pub decoded_frames: Arc<AtomicUsize>,
    pub is_finished: Arc<AtomicBool>,
    pub total_frames: Arc<AtomicUsize>,
}

impl StreamingAudio {
    pub fn duration_ms(&self) -> f64 {
        let total = self.total_frames.load(Ordering::Relaxed);
        let frames = if total > 0 {
            total
        } else {
            self.decoded_frames.load(Ordering::Relaxed)
        };
        (frames as f64 / self.sample_rate as f64) * 1000.0
    }
}

pub fn open_audio_stream<P: AsRef<Path>>(path: P) -> Result<StreamingAudio> {
    let path_ref = path.as_ref();
    let file_bytes = std::fs::read(path_ref)
        .with_context(|| format!("Failed to read audio file: {:?}", path_ref))?;

    // Fast-path: Instant zero-copy RIFF/WAVE parsing (runs in 5ms)
    if let Some(decoded) = try_decode_wav(&file_bytes) {
        let frames = decoded.len() / 2;
        return Ok(StreamingAudio {
            sample_rate: 44100,
            samples: Arc::new(parking_lot::RwLock::new(decoded)),
            decoded_frames: Arc::new(AtomicUsize::new(frames)),
            is_finished: Arc::new(AtomicBool::new(true)),
            total_frames: Arc::new(AtomicUsize::new(frames)),
        });
    }

    // For compressed formats (MP3, OGG, FLAC), probe and decode the first 1.5 seconds immediately,
    // then stream the rest on a background thread.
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
    let estimated_frames = track.codec_params.n_frames.unwrap_or(sample_rate as u64 * 300) as usize;

    let dec_opts = DecoderOptions::default();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &dec_opts)
        .with_context(|| "Failed to create audio decoder")?;

    let mut initial_samples = Vec::with_capacity(estimated_frames * 2);
    let mut sample_buf = None;

    // Decode initial ~1.5 seconds (takes ~5-8ms) so CPAL starts immediately
    let initial_target_samples = (sample_rate as usize) * 3;

    while initial_samples.len() < initial_target_samples {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        if let Ok(decoded) = decoder.decode(&packet) {
            if sample_buf.is_none() {
                let spec = *decoded.spec();
                let duration = decoded.capacity() as u64;
                sample_buf = Some(SampleBuffer::<f32>::new(duration, spec));
            }
            if let Some(buf) = sample_buf.as_mut() {
                buf.copy_interleaved_ref(decoded);
                let samples = buf.samples();
                if channels == 1 {
                    for &s in samples {
                        initial_samples.push(s);
                        initial_samples.push(s);
                    }
                } else if channels == 2 {
                    initial_samples.extend_from_slice(samples);
                } else {
                    let ch = channels as usize;
                    for frame in samples.chunks(ch) {
                        initial_samples.push(frame[0]);
                        initial_samples.push(frame.get(1).copied().unwrap_or(frame[0]));
                    }
                }
            }
        }
    }

    let initial_frames = initial_samples.len() / 2;
    let samples_arc = Arc::new(parking_lot::RwLock::new(initial_samples));
    let decoded_frames = Arc::new(AtomicUsize::new(initial_frames));
    let is_finished = Arc::new(AtomicBool::new(false));
    let total_frames = Arc::new(AtomicUsize::new(estimated_frames));

    let samples_bg = Arc::clone(&samples_arc);
    let decoded_frames_bg = Arc::clone(&decoded_frames);
    let is_finished_bg = Arc::clone(&is_finished);
    let total_frames_bg = Arc::clone(&total_frames);

    // Spawn background worker to decode the remainder at maximum speed
    std::thread::spawn(move || {
        let mut batch = Vec::with_capacity(32 * 1024);

        loop {
            let packet = match format.next_packet() {
                Ok(p) => p,
                Err(Error::ResetRequired) => {
                    decoder.reset();
                    continue;
                }
                Err(_) => break,
            };

            if packet.track_id() != track_id {
                continue;
            }

            if let Ok(decoded) = decoder.decode(&packet) {
                if let Some(buf) = sample_buf.as_mut() {
                    buf.copy_interleaved_ref(decoded);
                    let samples = buf.samples();
                    if channels == 1 {
                        for &s in samples {
                            batch.push(s);
                            batch.push(s);
                        }
                    } else if channels == 2 {
                        batch.extend_from_slice(samples);
                    } else {
                        let ch = channels as usize;
                        for frame in samples.chunks(ch) {
                            batch.push(frame[0]);
                            batch.push(frame.get(1).copied().unwrap_or(frame[0]));
                        }
                    }
                }

                // Append in chunks of 16K samples to minimize lock contention
                if batch.len() >= 16 * 1024 {
                    let mut lock = samples_bg.write();
                    lock.extend_from_slice(&batch);
                    let new_total = lock.len() / 2;
                    drop(lock);
                    decoded_frames_bg.store(new_total, Ordering::Release);
                    batch.clear();
                }
            }
        }

        if !batch.is_empty() {
            let mut lock = samples_bg.write();
            lock.extend_from_slice(&batch);
            let final_total = lock.len() / 2;
            drop(lock);
            decoded_frames_bg.store(final_total, Ordering::Release);
            total_frames_bg.store(final_total, Ordering::Release);
        } else {
            let final_total = decoded_frames_bg.load(Ordering::Acquire);
            total_frames_bg.store(final_total, Ordering::Release);
        }

        is_finished_bg.store(true, Ordering::SeqCst);
    });

    Ok(StreamingAudio {
        sample_rate,
        samples: samples_arc,
        decoded_frames,
        is_finished,
        total_frames,
    })
}

fn try_decode_wav(bytes: &[u8]) -> Option<Vec<f32>> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }

    let mut cursor = 12;
    let mut format_tag = 1u16;
    let mut channels = 2u16;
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
    let mut samples = Vec::new();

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

    Some(samples)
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
    sample_rate: u32,
    vocal_gain: Arc<AtomicU32>,
    is_playing: Arc<AtomicBool>,
    is_finished: Arc<AtomicBool>,
    backing: StreamingAudio,
    reference_buffer: Arc<SpeakerReferenceBuffer>,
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
        backing: StreamingAudio,
        vocals: Option<StreamingAudio>,
        initial_vocal_volume: f32,
        start_ms: f64,
    ) -> Result<Self> {
        Self::new_with_reference(backing, vocals, initial_vocal_volume, start_ms, None)
    }

    pub fn new_with_reference(
        backing: StreamingAudio,
        vocals: Option<StreamingAudio>,
        initial_vocal_volume: f32,
        start_ms: f64,
        reference_buffer: Option<Arc<SpeakerReferenceBuffer>>,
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

        let initial_frame = ((start_ms / 1000.0) * sample_rate as f64).round() as usize;
        let current_frame = Arc::new(AtomicUsize::new(initial_frame));

        let vocal_gain = Arc::new(AtomicU32::new(initial_vocal_volume.clamp(0.0, 1.0).to_bits()));
        let is_playing = Arc::new(AtomicBool::new(false));
        let is_finished = Arc::new(AtomicBool::new(false));

        let current_frame_cb = Arc::clone(&current_frame);
        let vocal_gain_cb = Arc::clone(&vocal_gain);
        let is_playing_cb = Arc::clone(&is_playing);
        let is_finished_cb = Arc::clone(&is_finished);

        let backing_cb = backing.clone();
        let vocals_cb = vocals;

        let reference_buffer = reference_buffer.unwrap_or_else(|| {
            Arc::new(SpeakerReferenceBuffer::new(sample_rate, 1.5))
        });
        let reference_cb = Arc::clone(&reference_buffer);

        let running = Arc::new(AtomicBool::new(true));
        let running_thread = Arc::clone(&running);

        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<Result<(), String>>(1);

        let thread = std::thread::spawn(move || {
            let mut ref_mono_batch = Vec::with_capacity(512);

            let stream_res = device.build_output_stream(
                &config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    ref_mono_batch.clear();
                    let b_lock = backing_cb.samples.read();
                    let v_lock = vocals_cb.as_ref().map(|v| v.samples.read());
                    let is_active = is_playing_cb.load(Ordering::Relaxed);

                    for frame in data.chunks_mut(2) {
                        if !is_active {
                            frame[0] = 0.0;
                            if frame.len() > 1 {
                                frame[1] = 0.0;
                            }
                            ref_mono_batch.push(0.0);
                            continue;
                        }

                        let idx = current_frame_cb.fetch_add(1, Ordering::Relaxed);
                        let b_avail = backing_cb.decoded_frames.load(Ordering::Relaxed);

                        if idx < b_avail {
                            let b_left = b_lock.get(idx * 2).copied().unwrap_or(0.0);
                            let b_right = b_lock.get(idx * 2 + 1).copied().unwrap_or(b_left);

                            let v_left = if let Some(ref v) = v_lock {
                                v.get(idx * 2).copied().unwrap_or(0.0)
                            } else {
                                0.0
                            };
                            let v_right = if let Some(ref v) = v_lock {
                                v.get(idx * 2 + 1).copied().unwrap_or(v_left)
                            } else {
                                v_left
                            };

                            let v_gain = f32::from_bits(vocal_gain_cb.load(Ordering::Relaxed));
                            let b_gain = 1.0 - (v_gain * 0.3);

                            let out_l = (b_left * b_gain + v_left * v_gain).clamp(-1.0, 1.0);
                            let out_r = (b_right * b_gain + v_right * v_gain).clamp(-1.0, 1.0);

                            frame[0] = out_l;
                            if frame.len() > 1 {
                                frame[1] = out_r;
                            }
                            ref_mono_batch.push((out_l + out_r) * 0.5);
                        } else {
                            frame[0] = 0.0;
                            if frame.len() > 1 {
                                frame[1] = 0.0;
                            }
                            ref_mono_batch.push(0.0);
                            if backing_cb.is_finished.load(Ordering::Relaxed) {
                                is_finished_cb.store(true, Ordering::SeqCst);
                            }
                        }
                    }

                    if is_active && !ref_mono_batch.is_empty() {
                        reference_cb.push_samples(&ref_mono_batch);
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
                sample_rate,
                vocal_gain,
                is_playing,
                is_finished,
                backing,
                reference_buffer,
            }),
            Ok(Err(e)) => Err(anyhow::anyhow!("Failed to build audio output stream: {}", e)),
            Err(_) => Err(anyhow::anyhow!("Audio playback thread failed to start")),
        }
    }

    pub fn reference_buffer(&self) -> Arc<SpeakerReferenceBuffer> {
        Arc::clone(&self.reference_buffer)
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
        self.current_frame.store(target_frame.min(max_frame), Ordering::SeqCst);
        self.is_finished.store(false, Ordering::SeqCst);
    }

    pub fn set_vocal_volume(&self, volume: f32) {
        self.vocal_gain.store(volume.clamp(0.0, 1.0).to_bits(), Ordering::SeqCst);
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
        Self::start_with_reference(
            backing_path,
            vocals_path,
            video_path_or_url,
            videogap_ms,
            initial_vocal_volume,
            start_ms,
            None,
        )
        .await
    }

    pub async fn start_with_reference(
        backing_path: String,
        vocals_path: Option<String>,
        video_path_or_url: Option<String>,
        videogap_ms: Option<f64>,
        initial_vocal_volume: f32,
        start_ms: f64,
        reference_buffer: Option<Arc<SpeakerReferenceBuffer>>,
    ) -> Result<Self> {
        // Open streaming audio decoders (returns in < 10ms with initial buffer, rest streams in background)
        let bp = backing_path.clone();
        let backing_fut = tokio::task::spawn_blocking(move || open_audio_stream(&bp));

        let vp_opt = vocals_path.clone();
        let vocals_fut = tokio::task::spawn_blocking(move || {
            vp_opt.as_ref().and_then(|vp| open_audio_stream(vp).ok())
        });

        let (backing_res, vocals_res) = tokio::join!(backing_fut, vocals_fut);
        let backing = backing_res.context("Failed to open backing audio stream")??;
        let vocals = vocals_res.unwrap_or(None);

        let audio = AudioPlaybackEngine::new_with_reference(
            backing,
            vocals,
            initial_vocal_volume,
            start_ms,
            reference_buffer,
        )?;
        let clock = audio.clock();

        // All video sources (local files and live streams alike) are decoded by
        // the hardware-accelerated Rust VideoEngine and streamed over WebSocket to WebGL Canvas.
        let video = if let Some(ref v_src) = video_path_or_url {
            let gap = videogap_ms.unwrap_or(0.0);
            match crate::video::VideoEngine::start(v_src.clone(), gap, start_ms, clock).await {
                Ok(engine) => {
                    tracing::info!("VideoEngine successfully started: {}", engine.stream_url());
                    Some(engine)
                }
                Err(e) => {
                    tracing::error!("Failed to start VideoEngine for '{}': {:#}", v_src, e);
                    None
                }
            }
        } else {
            None
        };

        audio.play();

        Ok(Self { audio, video })
    }

    pub fn reference_buffer(&self) -> Arc<SpeakerReferenceBuffer> {
        self.audio.reference_buffer()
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
            let stream = open_audio_stream(path).expect("Failed to open Queen audio.mp3");
            assert!(stream.decoded_frames.load(Ordering::Relaxed) > 1000);
            assert!(stream.duration_ms() > 10000.0);
        }

        let wav_path = "../../songs/Im the one/instrumental.wav";
        if Path::new(wav_path).exists() {
            let start = std::time::Instant::now();
            let stream = open_audio_stream(wav_path).expect("Failed to open instrumental.wav");
            println!("Opened instrumental.wav stream in {:?}, duration: {}s", start.elapsed(), stream.duration_ms() / 1000.0);
        }
    }
}
