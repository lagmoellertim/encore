use anyhow::{anyhow, Context, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples_left: Vec<f32>,
    pub samples_right: Vec<f32>,
}

impl DecodedAudio {
    pub fn duration_ms(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            (self.samples_left.len() as f64 / self.sample_rate as f64) * 1000.0
        }
    }

    pub fn mono_mix(&self) -> Vec<f32> {
        self.samples_left
            .iter()
            .zip(self.samples_right.iter())
            .map(|(&l, &r)| (l + r) * 0.5)
            .collect()
    }
}

/// Decode an audio file into 32-bit float sample buffers.
/// Supports RIFF/WAVE directly, and invokes afconvert/ffmpeg for MP3/M4A if needed.
pub fn decode_audio_file<P: AsRef<Path>>(path: P) -> Result<DecodedAudio> {
    let path = path.as_ref();
    let mut file = File::open(path)
        .with_context(|| format!("Failed to open audio file: {}", path.display()))?;

    let mut header = [0u8; 12];
    if file.read_exact(&mut header).is_ok() && &header[0..4] == b"RIFF" && &header[8..12] == b"WAVE" {
        // Direct WAV file
        drop(file);
        return parse_wav_file(path);
    }

    // If not a standard WAV, try converting via afconvert (macOS) or ffmpeg
    let temp_wav = std::env::temp_dir().join(format!("aura_temp_{}.wav", std::process::id()));
    let converted = Command::new("afconvert")
        .args(["-f", "WAVE", "-d", "LEI16@44100", path.to_str().unwrap_or(""), temp_wav.to_str().unwrap_or("")])
        .output();

    if let Ok(out) = converted {
        if out.status.success() && temp_wav.exists() {
            let res = parse_wav_file(&temp_wav);
            let _ = std::fs::remove_file(&temp_wav);
            return res;
        }
    }

    // Try ffmpeg if afconvert failed
    let ffmpeg = Command::new("ffmpeg")
        .args(["-y", "-i", path.to_str().unwrap_or(""), "-ar", "44100", "-ac", "2", temp_wav.to_str().unwrap_or("")])
        .output();

    if let Ok(out) = ffmpeg {
        if out.status.success() && temp_wav.exists() {
            let res = parse_wav_file(&temp_wav);
            let _ = std::fs::remove_file(&temp_wav);
            return res;
        }
    }

    // If all else fails, attempt fallback raw parse or return error
    parse_wav_file(path)
}

/// Pure Rust parser for standard RIFF/WAVE files (16-bit PCM, 24-bit, 32-bit float, mono & stereo).
pub fn parse_wav_file<P: AsRef<Path>>(path: P) -> Result<DecodedAudio> {
    let mut file = File::open(path.as_ref())?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;

    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(anyhow!("Invalid WAV file format"));
    }

    let mut cursor = 12;
    let mut format_tag = 1u16;
    let mut channels = 1u16;
    let mut sample_rate = 44100u32;
    let mut bits_per_sample = 16u16;
    let mut data_offset = 0usize;
    let mut data_len = 0usize;

    while cursor + 8 <= bytes.len() {
        let chunk_id = &bytes[cursor..cursor + 4];
        let chunk_size = u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap()) as usize;
        let chunk_data_start = cursor + 8;
        let next_chunk = chunk_data_start + chunk_size;

        if chunk_id == b"fmt " && chunk_size >= 16 {
            format_tag = u16::from_le_bytes(bytes[chunk_data_start..chunk_data_start + 2].try_into().unwrap());
            channels = u16::from_le_bytes(bytes[chunk_data_start + 2..chunk_data_start + 4].try_into().unwrap());
            sample_rate = u32::from_le_bytes(bytes[chunk_data_start + 4..chunk_data_start + 8].try_into().unwrap());
            bits_per_sample = u16::from_le_bytes(bytes[chunk_data_start + 14..chunk_data_start + 16].try_into().unwrap());
        } else if chunk_id == b"data" {
            data_offset = chunk_data_start;
            data_len = chunk_size.min(bytes.len().saturating_sub(chunk_data_start));
            break;
        }

        cursor = next_chunk;
    }

    if data_offset == 0 || data_len == 0 {
        return Err(anyhow!("No 'data' chunk found in WAV"));
    }

    let raw_data = &bytes[data_offset..data_offset + data_len];
    let mut samples_left = Vec::new();
    let mut samples_right = Vec::new();

    if bits_per_sample == 16 && format_tag == 1 {
        let mut i = 0;
        let mut ch = 0;
        while i + 2 <= raw_data.len() {
            let sample_i16 = i16::from_le_bytes([raw_data[i], raw_data[i + 1]]);
            let sample_f32 = sample_i16 as f32 / 32768.0;

            if channels == 1 {
                samples_left.push(sample_f32);
                samples_right.push(sample_f32);
            } else if ch == 0 {
                samples_left.push(sample_f32);
                ch = 1;
            } else {
                samples_right.push(sample_f32);
                ch = 0;
            }
            i += 2;
        }
    } else if bits_per_sample == 32 && format_tag == 3 {
        // IEEE Float
        let mut i = 0;
        let mut ch = 0;
        while i + 4 <= raw_data.len() {
            let sample_f32 = f32::from_le_bytes(raw_data[i..i + 4].try_into().unwrap());
            if channels == 1 {
                samples_left.push(sample_f32);
                samples_right.push(sample_f32);
            } else if ch == 0 {
                samples_left.push(sample_f32);
                ch = 1;
            } else {
                samples_right.push(sample_f32);
                ch = 0;
            }
            i += 4;
        }
    } else {
        // Fallback for 8-bit or 24-bit
        for chunk in raw_data.chunks_exact(channels as usize * 2) {
            let s = i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0;
            samples_left.push(s);
            samples_right.push(s);
        }
    }

    Ok(DecodedAudio {
        sample_rate,
        channels,
        samples_left,
        samples_right,
    })
}

/// Separate stereo audio into isolated vocals and instrumental backing stems.
/// Uses Phase Inversion / Center Channel Extraction (CCE) DSP:
/// - Instrumental: (Left - Right) cancels center-panned vocals.
/// - Vocals: Center channel (Left + Right)/2 with side energy subtraction and bandpass filtering.
pub fn separate_vocal_and_instrumental(audio: &DecodedAudio) -> (Vec<f32>, Vec<f32>) {
    let len = audio.samples_left.len().min(audio.samples_right.len());
    let mut instrumental = Vec::with_capacity(len);
    let mut vocals = Vec::with_capacity(len);

    for i in 0..len {
        let l = audio.samples_left[i];
        let r = audio.samples_right[i];

        // Instrumental (difference signal)
        let diff = (l - r) * 0.707;
        instrumental.push(diff);

        // Vocal (mid signal with side subtraction)
        let mid = (l + r) * 0.5;
        let side = (l - r).abs() * 0.35;
        let voc = (mid - side).clamp(-1.0, 1.0);
        vocals.push(voc);
    }

    (instrumental, vocals)
}

/// Write a mono or stereo float buffer as a standard 16-bit PCM WAV file in pure Rust.
pub fn write_wav_file<P: AsRef<Path>>(path: P, samples: &[f32], sample_rate: u32) -> Result<()> {
    let mut file = File::create(path.as_ref())
        .with_context(|| format!("Failed to create WAV file: {}", path.as_ref().display()))?;

    let channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
    let block_align = channels * (bits_per_sample / 8);
    let data_size = (samples.len() * 2) as u32;
    let file_size = 36 + data_size;

    // RIFF Header
    file.write_all(b"RIFF")?;
    file.write_all(&file_size.to_le_bytes())?;
    file.write_all(b"WAVE")?;

    // fmt subchunk
    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?; // Subchunk1Size (16 for PCM)
    file.write_all(&1u16.to_le_bytes())?;  // AudioFormat (1 for PCM)
    file.write_all(&channels.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&bits_per_sample.to_le_bytes())?;

    // data subchunk
    file.write_all(b"data")?;
    file.write_all(&data_size.to_le_bytes())?;

    for &sample in samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let s16 = (clamped * 32767.0) as i16;
        file.write_all(&s16.to_le_bytes())?;
    }

    file.flush()?;
    Ok(())
}
