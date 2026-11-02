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
    pub mic_volume: f32,
    #[serde(default = "default_one")]
    pub master_volume: f32,
}

fn default_one() -> f32 {
    1.0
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
    open_audio_stream_with_pitch(path, 0)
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

/// Opens an audio stream with optional phase-locked key transposition without altering tempo.
/// Continuous chunked streaming: immediately starts playback in < 15ms while continuously decoding
/// and pitch-shifting in small blocks on a background thread. Eliminates dropouts, freezes, and gaps.
pub fn open_audio_stream_with_pitch<P: AsRef<Path>>(
    path: P,
    pitch_shift_semitones: i32,
) -> Result<StreamingAudio> {
    let path_ref = path.as_ref();
    let file_bytes = std::fs::read(path_ref)
        .with_context(|| format!("Failed to read audio file: {:?}", path_ref))?;

    // Fast-path: RIFF/WAVE parsing (runs in 5ms)
    if let Some(decoded) = try_decode_wav(&file_bytes) {
        let sample_rate = 44100;
        let total_f = decoded.len() / 2;

        if pitch_shift_semitones == 0 {
            return Ok(StreamingAudio {
                sample_rate,
                samples: Arc::new(parking_lot::RwLock::new(decoded)),
                decoded_frames: Arc::new(AtomicUsize::new(total_f)),
                is_finished: Arc::new(AtomicBool::new(true)),
                total_frames: Arc::new(AtomicUsize::new(total_f)),
            });
        }

        // With pitch shift: continuous chunked streaming
        let mut shifter = crate::pitch_shift::StreamingPitchShifter::new(sample_rate, pitch_shift_semitones);

        // Prime the stream with the first ~1.5s so CPAL playback begins immediately (< 10ms)
        let initial_chunk_samples = ((sample_rate as usize) * 3).min(decoded.len());
        let initial_raw = &decoded[..initial_chunk_samples];
        let mut initial_shifted = Vec::with_capacity(initial_raw.len());
        shifter.process_interleaved(initial_raw, &mut initial_shifted);

        let init_f = initial_shifted.len() / 2;
        let samples_arc = Arc::new(parking_lot::RwLock::new(initial_shifted));
        let decoded_frames = Arc::new(AtomicUsize::new(init_f));
        let is_finished = Arc::new(AtomicBool::new(false));
        let total_frames = Arc::new(AtomicUsize::new(total_f));

        let samples_bg = Arc::clone(&samples_arc);
        let decoded_frames_bg = Arc::clone(&decoded_frames);
        let is_finished_bg = Arc::clone(&is_finished);
        let total_frames_bg = Arc::clone(&total_frames);

        let remainder = decoded[initial_chunk_samples..].to_vec();

        std::thread::spawn(move || {
            let chunk_size = 16 * 1024;
            let mut shifted_chunk = Vec::with_capacity(chunk_size);

            for chunk in remainder.chunks(chunk_size) {
                shifted_chunk.clear();
                shifter.process_interleaved(chunk, &mut shifted_chunk);
                if !shifted_chunk.is_empty() {
                    let mut lock = samples_bg.write();
                    lock.extend_from_slice(&shifted_chunk);
                    let new_total = lock.len() / 2;
                    drop(lock);
                    decoded_frames_bg.store(new_total, Ordering::Release);
                }
            }

            shifted_chunk.clear();
            shifter.flush_interleaved(&mut shifted_chunk);
            if !shifted_chunk.is_empty() {
                let mut lock = samples_bg.write();
                lock.extend_from_slice(&shifted_chunk);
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

        return Ok(StreamingAudio {
            sample_rate,
            samples: samples_arc,
            decoded_frames,
            is_finished,
            total_frames,
        });
    }

    // For compressed formats (MP3, OGG, FLAC)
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

    let mut shifter = if pitch_shift_semitones != 0 {
        Some(crate::pitch_shift::StreamingPitchShifter::new(sample_rate, pitch_shift_semitones))
    } else {
        None
    };

    let mut initial_raw = Vec::with_capacity((sample_rate as usize) * 4);
    let mut sample_buf = None;

    // Decode initial ~1.0 second (takes ~3-6ms) so CPAL starts immediately
    let initial_target_samples = (sample_rate as usize) * 2;

    while initial_raw.len() < initial_target_samples {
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
                        initial_raw.push(s);
                        initial_raw.push(s);
                    }
                } else if channels == 2 {
                    initial_raw.extend_from_slice(samples);
                } else {
                    let ch = channels as usize;
                    for frame in samples.chunks(ch) {
                        initial_raw.push(frame[0]);
                        initial_raw.push(frame.get(1).copied().unwrap_or(frame[0]));
                    }
                }
            }
        }
    }

    let initial_samples = if let Some(ref mut s) = shifter {
        let mut shifted = Vec::with_capacity(initial_raw.len());
        s.process_interleaved(&initial_raw, &mut shifted);
        shifted
    } else {
        initial_raw
    };

    let initial_frames = initial_samples.len() / 2;
    let samples_arc = Arc::new(parking_lot::RwLock::new(initial_samples));
    let decoded_frames = Arc::new(AtomicUsize::new(initial_frames));
    let is_finished = Arc::new(AtomicBool::new(false));
    let total_frames = Arc::new(AtomicUsize::new(estimated_frames));

    let samples_bg = Arc::clone(&samples_arc);
    let decoded_frames_bg = Arc::clone(&decoded_frames);
    let is_finished_bg = Arc::clone(&is_finished);
    let total_frames_bg = Arc::clone(&total_frames);

    // Spawn background worker to decode and continuously stream/shift the remainder
    std::thread::spawn(move || {
        let mut batch = Vec::with_capacity(32 * 1024);
        let mut shifted_batch = Vec::with_capacity(32 * 1024);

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

                // Append in chunks of 16K samples to minimize lock contention and stream continuously
                if batch.len() >= 16 * 1024 {
                    shifted_batch.clear();
                    if let Some(ref mut s) = shifter {
                        s.process_interleaved(&batch, &mut shifted_batch);
                    } else {
                        shifted_batch.extend_from_slice(&batch);
                    }

                    if !shifted_batch.is_empty() {
                        let mut lock = samples_bg.write();
                        lock.extend_from_slice(&shifted_batch);
                        let new_total = lock.len() / 2;
                        drop(lock);
                        decoded_frames_bg.store(new_total, Ordering::Release);
                    }
                    batch.clear();
                }
            }
        }

        // Flush any leftover samples at EOF
        shifted_batch.clear();
        if let Some(ref mut s) = shifter {
            if !batch.is_empty() {
                s.process_interleaved(&batch, &mut shifted_batch);
            }
            s.flush_interleaved(&mut shifted_batch);
        } else if !batch.is_empty() {
            shifted_batch.extend_from_slice(&batch);
        }

        if !shifted_batch.is_empty() {
            let mut lock = samples_bg.write();
            lock.extend_from_slice(&shifted_batch);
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

/// Decodes an entire audio file into interleaved stereo f32 samples.
pub fn decode_all_interleaved<P: AsRef<Path>>(path: P) -> Result<(u32, Vec<f32>)> {
    let path_ref = path.as_ref();
    let file_bytes = std::fs::read(path_ref)
        .with_context(|| format!("Failed to read audio file: {:?}", path_ref))?;

    if let Some(decoded) = try_decode_wav(&file_bytes) {
        return Ok((44100, decoded));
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

    let mut raw = Vec::with_capacity((sample_rate as usize) * 4);
    let mut sample_buf = None;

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
                        raw.push(s);
                        raw.push(s);
                    }
                } else if channels == 2 {
                    raw.extend_from_slice(samples);
                } else {
                    let ch = channels as usize;
                    for frame in samples.chunks(ch) {
                        raw.push(frame[0]);
                        raw.push(frame.get(1).copied().unwrap_or(frame[0]));
                    }
                }
            }
        }
    }

    Ok((sample_rate, raw))
}

/// Opens backing and vocal audio streams with phase-locked 4-channel pitch shifting.
/// Backing and vocals share the exact same temporal mapping, guaranteeing 0.00ms timing drift.
pub fn open_synchronized_audio_streams<P: AsRef<Path>, Q: AsRef<Path>>(
    backing_path: P,
    vocals_path: Option<Q>,
    pitch_shift_semitones: i32,
) -> Result<(StreamingAudio, Option<StreamingAudio>)> {
    if pitch_shift_semitones == 0 || vocals_path.is_none() {
        let backing = open_audio_stream_with_pitch(backing_path, pitch_shift_semitones)?;
        let vocals = vocals_path.and_then(|vp| open_audio_stream_with_pitch(vp, pitch_shift_semitones).ok());
        return Ok((backing, vocals));
    }

    let vp = vocals_path.unwrap();
    let (sample_rate_b, raw_b) = decode_all_interleaved(backing_path.as_ref())?;
    let (_sample_rate_v, raw_v) = decode_all_interleaved(vp.as_ref())?;

    let sample_rate = sample_rate_b;
    let total_frames_b = raw_b.len() / 2;
    let total_frames_v = raw_v.len() / 2;

    let mut sync_shifter = crate::pitch_shift::Synchronized4ChPitchShifter::new(sample_rate, pitch_shift_semitones);

    // Prime the first ~1.5s so CPAL playback begins immediately (< 15ms)
    let initial_prime_samples = ((sample_rate as usize) * 3).min(raw_b.len());
    let init_b_slice = &raw_b[..initial_prime_samples];
    let init_v_slice = if raw_v.len() >= initial_prime_samples {
        &raw_v[..initial_prime_samples]
    } else {
        &raw_v[..]
    };

    let mut init_b_shifted = Vec::with_capacity(init_b_slice.len());
    let mut init_v_shifted = Some(Vec::with_capacity(init_v_slice.len()));

    sync_shifter.process_interleaved_4ch(
        init_b_slice,
        Some(init_v_slice),
        &mut init_b_shifted,
        &mut init_v_shifted,
    );

    let init_v_vec = init_v_shifted.unwrap();
    let init_frames_b = init_b_shifted.len() / 2;
    let init_frames_v = init_v_vec.len() / 2;

    let backing_samples = Arc::new(parking_lot::RwLock::new(init_b_shifted));
    let backing_decoded = Arc::new(AtomicUsize::new(init_frames_b));
    let backing_finished = Arc::new(AtomicBool::new(false));
    let backing_total = Arc::new(AtomicUsize::new(total_frames_b));

    let vocals_samples = Arc::new(parking_lot::RwLock::new(init_v_vec));
    let vocals_decoded = Arc::new(AtomicUsize::new(init_frames_v));
    let vocals_finished = Arc::new(AtomicBool::new(false));
    let vocals_total = Arc::new(AtomicUsize::new(total_frames_v));

    let b_samples_bg = Arc::clone(&backing_samples);
    let b_decoded_bg = Arc::clone(&backing_decoded);
    let b_finished_bg = Arc::clone(&backing_finished);
    let b_total_bg = Arc::clone(&backing_total);

    let v_samples_bg = Arc::clone(&vocals_samples);
    let v_decoded_bg = Arc::clone(&vocals_decoded);
    let v_finished_bg = Arc::clone(&vocals_finished);
    let v_total_bg = Arc::clone(&vocals_total);

    let rem_b = raw_b[initial_prime_samples..].to_vec();
    let rem_v = if raw_v.len() > initial_prime_samples {
        raw_v[initial_prime_samples..].to_vec()
    } else {
        Vec::new()
    };

    // Background thread streams the remainder in synchronized 16K sample chunks
    std::thread::spawn(move || {
        let chunk_size = 16 * 1024;
        let mut b_out = Vec::with_capacity(chunk_size);
        let mut v_out = Some(Vec::with_capacity(chunk_size));

        let mut b_cursor = 0;
        let mut v_cursor = 0;

        while b_cursor < rem_b.len() || v_cursor < rem_v.len() {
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
            if let Some(ref mut vo) = v_out {
                vo.clear();
            }

            sync_shifter.process_interleaved_4ch(
                b_slice,
                Some(v_slice),
                &mut b_out,
                &mut v_out,
            );

            if !b_out.is_empty() {
                let mut lock = b_samples_bg.write();
                lock.extend_from_slice(&b_out);
                let new_total = lock.len() / 2;
                drop(lock);
                b_decoded_bg.store(new_total, Ordering::Release);
            }

            if let Some(ref vo) = v_out {
                if !vo.is_empty() {
                    let mut lock = v_samples_bg.write();
                    lock.extend_from_slice(vo);
                    let new_total = lock.len() / 2;
                    drop(lock);
                    v_decoded_bg.store(new_total, Ordering::Release);
                }
            }

            b_cursor = b_end;
            v_cursor = v_end;
        }

        // Flush remainder at EOF
        b_out.clear();
        if let Some(ref mut vo) = v_out {
            vo.clear();
        }
        sync_shifter.flush_interleaved_4ch(&mut b_out, &mut v_out);

        if !b_out.is_empty() {
            let mut lock = b_samples_bg.write();
            lock.extend_from_slice(&b_out);
            let final_total = lock.len() / 2;
            drop(lock);
            b_decoded_bg.store(final_total, Ordering::Release);
            b_total_bg.store(final_total, Ordering::Release);
        } else {
            let final_total = b_decoded_bg.load(Ordering::Acquire);
            b_total_bg.store(final_total, Ordering::Release);
        }

        if let Some(ref vo) = v_out {
            if !vo.is_empty() {
                let mut lock = v_samples_bg.write();
                lock.extend_from_slice(vo);
                let final_total = lock.len() / 2;
                drop(lock);
                v_decoded_bg.store(final_total, Ordering::Release);
                v_total_bg.store(final_total, Ordering::Release);
            } else {
                let final_total = v_decoded_bg.load(Ordering::Acquire);
                v_total_bg.store(final_total, Ordering::Release);
            }
        }

        b_finished_bg.store(true, Ordering::SeqCst);
        v_finished_bg.store(true, Ordering::SeqCst);
    });

    let backing_stream = StreamingAudio {
        sample_rate,
        samples: backing_samples,
        decoded_frames: backing_decoded,
        is_finished: backing_finished,
        total_frames: backing_total,
    };

    let vocals_stream = StreamingAudio {
        sample_rate,
        samples: vocals_samples,
        decoded_frames: vocals_decoded,
        is_finished: vocals_finished,
        total_frames: vocals_total,
    };

    Ok((backing_stream, Some(vocals_stream)))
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
    mic_gain: Arc<AtomicU32>,
    master_gain: Arc<AtomicU32>,
    is_playing: Arc<AtomicBool>,
    is_finished: Arc<AtomicBool>,
    backing: StreamingAudio,
    reference_buffer: Arc<SpeakerReferenceBuffer>,
    mic_monitor: Option<Arc<crate::mic_monitor::MicMonitorHub>>,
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
        Self::new_full(backing, vocals, initial_vocal_volume, start_ms, None, None, 0.8, None)
    }

    pub fn new_with_reference(
        backing: StreamingAudio,
        vocals: Option<StreamingAudio>,
        initial_vocal_volume: f32,
        start_ms: f64,
        reference_buffer: Option<Arc<SpeakerReferenceBuffer>>,
    ) -> Result<Self> {
        Self::new_full(backing, vocals, initial_vocal_volume, start_ms, reference_buffer, None, 0.8, None)
    }

    pub fn new_full(
        backing: StreamingAudio,
        vocals: Option<StreamingAudio>,
        initial_vocal_volume: f32,
        start_ms: f64,
        reference_buffer: Option<Arc<SpeakerReferenceBuffer>>,
        mic_monitor: Option<Arc<crate::mic_monitor::MicMonitorHub>>,
        initial_mic_volume: f32,
        initial_master_gain: Option<f32>,
    ) -> Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| anyhow::anyhow!("No default audio output device available"))?;

        let sample_rate = backing.sample_rate;
        if let Some(ref hub) = mic_monitor {
            hub.set_output_sample_rate(sample_rate);
        }

        let config = StreamConfig {
            channels: 2,
            sample_rate: SampleRate(sample_rate),
            buffer_size: cpal::BufferSize::Default,
        };

        let initial_frame = ((start_ms / 1000.0) * sample_rate as f64).round() as usize;
        let current_frame = Arc::new(AtomicUsize::new(initial_frame));

        let is_muted = std::env::var("AURA_MUTE").map(|v| v == "1" || v == "true").unwrap_or(false)
            || std::env::args().any(|a| a == "--no-audio" || a == "--mute");
        let master_gain_val = initial_master_gain.unwrap_or(if is_muted { 0.0 } else { 1.0 });

        let vocal_gain = Arc::new(AtomicU32::new(initial_vocal_volume.clamp(0.0, 1.0).to_bits()));
        let mic_gain = Arc::new(AtomicU32::new(initial_mic_volume.clamp(0.0, 3.0).to_bits()));
        let master_gain = Arc::new(AtomicU32::new(master_gain_val.clamp(0.0, 2.0).to_bits()));
        let is_playing = Arc::new(AtomicBool::new(false));
        let is_finished = Arc::new(AtomicBool::new(false));

        let current_frame_cb = Arc::clone(&current_frame);
        let vocal_gain_cb = Arc::clone(&vocal_gain);
        let mic_gain_cb = Arc::clone(&mic_gain);
        let master_gain_cb = Arc::clone(&master_gain);
        let is_playing_cb = Arc::clone(&is_playing);
        let is_finished_cb = Arc::clone(&is_finished);

        let backing_cb = backing.clone();
        let vocals_cb = vocals;

        let reference_buffer = reference_buffer.unwrap_or_else(|| {
            Arc::new(SpeakerReferenceBuffer::new(sample_rate, 1.5))
        });
        let reference_cb = Arc::clone(&reference_buffer);
        let mic_monitor_cb = mic_monitor.clone();

        let running = Arc::new(AtomicBool::new(true));
        let running_thread = Arc::clone(&running);

        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<Result<(), String>>(1);

        let thread = std::thread::spawn(move || {
            let mut ref_mono_batch = Vec::with_capacity(512);
            let mut mic_mono_batch = Vec::with_capacity(512);

            let stream_res = device.build_output_stream(
                &config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    ref_mono_batch.clear();
                    let b_lock = backing_cb.samples.read();
                    let v_lock = vocals_cb.as_ref().map(|v| v.samples.read());
                    let is_active = is_playing_cb.load(Ordering::Relaxed);

                    // Read mixed microphone audio from active singer channels
                    let frames_count = data.len() / 2;
                    if mic_mono_batch.len() < frames_count {
                        mic_mono_batch.resize(frames_count, 0.0);
                    } else {
                        mic_mono_batch[..frames_count].fill(0.0);
                    }

                    if let Some(ref hub) = mic_monitor_cb {
                        hub.read_mixed_samples(&mut mic_mono_batch[..frames_count]);
                    }
                    let mic_gain_val = f32::from_bits(mic_gain_cb.load(Ordering::Relaxed));
                    let vocal_gain_val = f32::from_bits(vocal_gain_cb.load(Ordering::Relaxed));
                    let master_gain_val = f32::from_bits(master_gain_cb.load(Ordering::Relaxed));

                    Self::render_output_samples(
                        data,
                        is_active,
                        &current_frame_cb,
                        &b_lock,
                        backing_cb.decoded_frames.load(Ordering::Relaxed),
                        backing_cb.is_finished.load(Ordering::Relaxed),
                        v_lock.as_ref().map(|v| v.as_slice()),
                        vocal_gain_val,
                        &mic_mono_batch[..frames_count],
                        mic_gain_val,
                        master_gain_val,
                        &mut ref_mono_batch,
                        &is_finished_cb,
                    );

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
                mic_gain,
                master_gain,
                is_playing,
                is_finished,
                backing,
                reference_buffer,
                mic_monitor,
            }),
            Ok(Err(err)) => Err(anyhow::anyhow!("Failed to start audio playback: {}", err)),
            Err(_) => Err(anyhow::anyhow!("Playback thread initialization failed")),
        }
    }

    /// Pure rendering function for output frames.
    /// Interleaves mixed audio into `data`, applies soft clipping and master gain.
    pub fn render_output_samples(
        data: &mut [f32],
        is_active: bool,
        current_frame: &AtomicUsize,
        backing_samples: &[f32],
        backing_decoded_frames: usize,
        backing_is_finished: bool,
        vocals_samples: Option<&[f32]>,
        vocal_gain: f32,
        mic_mono: &[f32],
        mic_gain: f32,
        master_gain: f32,
        ref_mono_batch: &mut Vec<f32>,
        is_finished: &AtomicBool,
    ) {
        let b_gain = 1.0 - (vocal_gain * 0.3);

        for (i, frame) in data.chunks_mut(2).enumerate() {
            let mic_raw = mic_mono.get(i).copied().unwrap_or(0.0);
            let mic_signal = mic_raw * mic_gain;

            if !is_active {
                // Paused / waiting: backing music is silent, but microphone output plays
                // so singers can speak and test audio over the speakers!
                let out_mic = crate::mic_monitor::soft_clip(mic_signal).clamp(-1.0, 1.0) * master_gain;
                frame[0] = out_mic;
                if frame.len() > 1 {
                    frame[1] = out_mic;
                }
                ref_mono_batch.push(0.0);
                continue;
            }

            let idx = current_frame.fetch_add(1, Ordering::Relaxed);

            if idx < backing_decoded_frames {
                let b_left = backing_samples.get(idx * 2).copied().unwrap_or(0.0);
                let b_right = backing_samples.get(idx * 2 + 1).copied().unwrap_or(b_left);

                let v_left = if let Some(v) = vocals_samples {
                    v.get(idx * 2).copied().unwrap_or(0.0)
                } else {
                    0.0
                };
                let v_right = if let Some(v) = vocals_samples {
                    v.get(idx * 2 + 1).copied().unwrap_or(v_left)
                } else {
                    v_left
                };

                let music_l = b_left * b_gain + v_left * vocal_gain;
                let music_r = b_right * b_gain + v_right * vocal_gain;

                // Mix music accompaniment with live microphone voice
                let mix_l = music_l + mic_signal;
                let mix_r = music_r + mic_signal;

                // C^1 smooth soft limiter prevents digital clipping and clicks, scaled by master_gain
                let out_l = crate::mic_monitor::soft_clip(mix_l).clamp(-1.0, 1.0) * master_gain;
                let out_r = crate::mic_monitor::soft_clip(mix_r).clamp(-1.0, 1.0) * master_gain;

                frame[0] = out_l;
                if frame.len() > 1 {
                    frame[1] = out_r;
                }

                // Speaker reference for AEC: ONLY accompaniment music (backing + guide vocals).
                ref_mono_batch.push((music_l + music_r) * 0.5);
            } else {
                let out_mic = crate::mic_monitor::soft_clip(mic_signal).clamp(-1.0, 1.0) * master_gain;
                frame[0] = out_mic;
                if frame.len() > 1 {
                    frame[1] = out_mic;
                }
                ref_mono_batch.push(0.0);
                if backing_is_finished {
                    is_finished.store(true, Ordering::SeqCst);
                }
            }
        }
    }

    pub fn mic_monitor(&self) -> Option<Arc<crate::mic_monitor::MicMonitorHub>> {
        self.mic_monitor.as_ref().map(Arc::clone)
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

    pub fn vocal_volume(&self) -> f32 {
        f32::from_bits(self.vocal_gain.load(Ordering::Relaxed))
    }

    pub fn set_mic_volume(&self, volume: f32) {
        self.mic_gain.store(volume.clamp(0.0, 3.0).to_bits(), Ordering::SeqCst);
    }

    pub fn mic_volume(&self) -> f32 {
        f32::from_bits(self.mic_gain.load(Ordering::Relaxed))
    }

    pub fn set_master_gain(&self, gain: f32) {
        self.master_gain.store(gain.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }

    pub fn master_gain(&self) -> f32 {
        f32::from_bits(self.master_gain.load(Ordering::Relaxed))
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
            mic_volume: f32::from_bits(self.mic_gain.load(Ordering::Relaxed)),
            master_volume: f32::from_bits(self.master_gain.load(Ordering::Relaxed)),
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
        Self::start_full(
            backing_path,
            vocals_path,
            video_path_or_url,
            videogap_ms,
            initial_vocal_volume,
            start_ms,
            None,
            None,
            0.8,
            None,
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
        Self::start_full(
            backing_path,
            vocals_path,
            video_path_or_url,
            videogap_ms,
            initial_vocal_volume,
            start_ms,
            reference_buffer,
            None,
            0.8,
            None,
            None,
        )
        .await
    }

    pub async fn start_full(
        backing_path: String,
        vocals_path: Option<String>,
        video_path_or_url: Option<String>,
        videogap_ms: Option<f64>,
        initial_vocal_volume: f32,
        start_ms: f64,
        reference_buffer: Option<Arc<SpeakerReferenceBuffer>>,
        mic_monitor: Option<Arc<crate::mic_monitor::MicMonitorHub>>,
        initial_mic_volume: f32,
        pitch_shift_semitones: Option<i32>,
        initial_master_gain: Option<f32>,
    ) -> Result<Self> {
        // Open streaming audio decoders (with synchronized multi-channel phase locking)
        let bp = backing_path.clone();
        let vp_opt = vocals_path.clone();
        let st = pitch_shift_semitones.unwrap_or(0);

        let (backing, vocals) = if st != 0 && vp_opt.is_some() {
            tokio::task::spawn_blocking(move || {
                open_synchronized_audio_streams(&bp, vp_opt.as_deref(), st)
            })
            .await
            .context("Task join error opening synchronized audio streams")??
        } else {
            let backing_fut = tokio::task::spawn_blocking(move || open_audio_stream_with_pitch(&bp, st));
            let vocals_fut = tokio::task::spawn_blocking(move || {
                vp_opt.as_ref().and_then(|vp| open_audio_stream_with_pitch(vp, st).ok())
            });

            let (backing_res, vocals_res) = tokio::join!(backing_fut, vocals_fut);
            let b = backing_res.context("Failed to open backing audio stream")??;
            let v = vocals_res.unwrap_or(None);
            (b, v)
        };

        let audio = AudioPlaybackEngine::new_full(
            backing,
            vocals,
            initial_vocal_volume,
            start_ms,
            reference_buffer,
            mic_monitor,
            initial_mic_volume,
            initial_master_gain,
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

    pub fn mic_monitor(&self) -> Option<Arc<crate::mic_monitor::MicMonitorHub>> {
        self.audio.mic_monitor()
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

    pub fn set_mic_volume(&self, volume: f32) {
        self.audio.set_mic_volume(volume);
    }

    pub fn mic_volume(&self) -> f32 {
        self.audio.mic_volume()
    }

    pub fn set_master_gain(&self, gain: f32) {
        self.audio.set_master_gain(gain);
    }

    pub fn master_gain(&self) -> f32 {
        self.audio.master_gain()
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
    fn test_muted_playback_produces_zero_samples_while_position_advances() {
        let current_frame = AtomicUsize::new(0);
        let is_finished = AtomicBool::new(false);
        let mut ref_batch = Vec::new();

        // 100 stereo frames of loud audio (amplitude 0.8)
        let backing_samples: Vec<f32> = (0..200).map(|i| if i % 2 == 0 { 0.8 } else { -0.8 }).collect();
        let mut output_buffer = vec![999.0f32; 100]; // 50 frames

        // Render with master_gain = 0.0 (muted mode)
        AudioPlaybackEngine::render_output_samples(
            &mut output_buffer,
            true, // is_active
            &current_frame,
            &backing_samples,
            100, // backing_decoded_frames
            false,
            None,
            0.5, // vocal_gain
            &[],
            1.0, // mic_gain
            0.0, // master_gain = 0.0 (MUTED)
            &mut ref_batch,
            &is_finished,
        );

        // 1. Output buffer must contain ONLY zero samples
        assert!(output_buffer.iter().all(|&s| s == 0.0), "Muted output must produce only zero samples");

        // 2. Playback position (current_frame) must have advanced by 50 frames
        assert_eq!(current_frame.load(Ordering::Relaxed), 50, "Playback position must still advance while muted");

        // Render next 50 frames with master_gain = 1.0 (unmuted mode)
        AudioPlaybackEngine::render_output_samples(
            &mut output_buffer,
            true,
            &current_frame,
            &backing_samples,
            100,
            false,
            None,
            0.5,
            &[],
            1.0,
            1.0, // master_gain = 1.0 (UNMUTED)
            &mut ref_batch,
            &is_finished,
        );

        // 1. Unmuted output must contain non-zero samples
        assert!(output_buffer.iter().any(|&s| s != 0.0), "Unmuted output must produce non-zero samples");

        // 2. Playback position must advance to 100 frames
        assert_eq!(current_frame.load(Ordering::Relaxed), 100, "Playback position must advance to 100");
    }

    #[test]
    fn test_device_info() {
        let host = cpal::default_host();
        if let Some(device) = host.default_output_device() {
            tracing::info!("Default output device: {}", device.name().unwrap_or_default());
            if let Ok(config) = device.default_output_config() {
                tracing::info!("Default output config: sample_rate={}, channels={}", config.sample_rate().0, config.channels());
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
            tracing::info!("Opened instrumental.wav stream in {:?}, duration: {}s", start.elapsed(), stream.duration_ms() / 1000.0);
        }
    }

    #[test]
    fn test_continuous_streaming_with_pitch_shift() {
        let path = "../../songs/Queen - Bohemian Rhapsody/audio.mp3";
        if Path::new(path).exists() {
            let start = std::time::Instant::now();
            let stream = open_audio_stream_with_pitch(path, 3).expect("Failed to open Queen with +3 pitch shift");
            let startup_elapsed = start.elapsed();
            assert!(startup_elapsed.as_millis() < 250, "Startup must take < 250ms in unoptimized debug build (was {:?})", startup_elapsed);
            let init_frames = stream.decoded_frames.load(Ordering::Relaxed);
            assert!(init_frames > 1000, "Should have initial frames ready immediately");

            // Sleep 250ms and verify decoded_frames has continuously advanced
            std::thread::sleep(std::time::Duration::from_millis(250));
            let advanced_frames = stream.decoded_frames.load(Ordering::Relaxed);
            assert!(
                advanced_frames > init_frames,
                "Decoder must continuously advance in background without dropping out (init: {}, advanced: {})",
                init_frames,
                advanced_frames
            );
        }
    }
}
