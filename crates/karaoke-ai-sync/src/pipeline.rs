use anyhow::{Context, Result};
use karaoke_core::alignment::{quantize_lyrics_to_notes, TimedLine};
use karaoke_core::ultrastar::model::SongHeader;
use karaoke_core::ultrastar::serializer::serialize_to_ultrastar_txt;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::audio_dsp::{decode_audio_file, separate_vocal_and_instrumental, write_wav_file};
use crate::lrclib::{parse_lrc_lyrics, LrcLibClient};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoSyncResult {
    pub success: bool,
    pub song_folder: String,
    pub txt_file: String,
    pub title: String,
    pub artist: String,
    pub note_count: usize,
    pub line_count: usize,
    pub applied_offset_ms: f64,
    pub message: String,
}

pub struct AutoSyncPipeline {
    lrclib: LrcLibClient,
}

impl Default for AutoSyncPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoSyncPipeline {
    pub fn new() -> Self {
        Self {
            lrclib: LrcLibClient::new(),
        }
    }

    pub async fn process_song<F>(
        &self,
        song_dir: &Path,
        title: &str,
        artist: &str,
        custom_lyrics: Option<&str>,
        manual_offset_ms: Option<f64>,
        progress: F,
    ) -> Result<AutoSyncResult>
    where
        F: Fn(f32, &str) + Send + Sync + 'static,
    {
        progress(0.05, "Locating audio track in folder...");
        let audio_path = find_audio_file(song_dir)
            .context("No audio file (.mp3, .wav, .m4a, .ogg) found in folder")?;

        progress(0.15, "Decoding audio track with pure Rust DSP...");
        let decoded = decode_audio_file(&audio_path)?;
        let duration_ms = decoded.duration_ms();
        let duration_secs = (duration_ms / 1000.0).round() as u32;

        progress(0.30, "Separating vocals and instrumental tracks...");
        let (instrumental, vocals) = separate_vocal_and_instrumental(&decoded);

        let instrumental_path = song_dir.join("instrumental.wav");
        let vocals_path = song_dir.join("vocals.wav");

        let _ = write_wav_file(&instrumental_path, &instrumental, decoded.sample_rate);
        let _ = write_wav_file(&vocals_path, &vocals, decoded.sample_rate);

        progress(0.55, "Resolving reference lyrics (LRCLIB)...");
        let mut timed_lines = if let Some(lyrics_str) = custom_lyrics {
            parse_lrc_lyrics(lyrics_str, duration_ms)
        } else {
            // Attempt to query LRCLIB
            match self.lrclib.get_lyrics(title, artist, Some(duration_secs)).await {
                Ok(Some(resp)) => {
                    if let Some(synced) = resp.synced_lyrics {
                        parse_lrc_lyrics(&synced, duration_ms)
                    } else if let Some(plain) = resp.plain_lyrics {
                        parse_lrc_lyrics(&plain, duration_ms)
                    } else {
                        fallback_lines(title, artist, duration_ms)
                    }
                }
                _ => fallback_lines(title, artist, duration_ms),
            }
        };

        // 1. Auto-calibrate audio lead-in delay to match actual singer vocal attack
        let auto_offset = karaoke_core::alignment::auto_calibrate_lyrics_offset(
            &mut timed_lines,
            &vocals,
            decoded.sample_rate,
        );

        // 2. Apply any user manual offset adjustment
        if let Some(manual) = manual_offset_ms {
            if manual != 0.0 {
                for line in &mut timed_lines {
                    line.start_ms = (line.start_ms + manual).max(0.0);
                    line.end_ms = (line.end_ms + manual).max(line.start_ms + 400.0);
                }
            }
        }

        let total_offset = auto_offset + manual_offset_ms.unwrap_or(0.0);
        if total_offset.abs() > 50.0 {
            progress(
                0.70,
                &format!("Applied timing calibration: {:+.2}s to align with audio", total_offset / 1000.0),
            );
        }

        progress(0.80, "Detecting vocal segments & quantizing pitch bubbles...");
        let mut header = SongHeader {
            title: title.to_string(),
            artist: artist.to_string(),
            mp3: "instrumental.wav".to_string(),
            vocals: Some("vocals.wav".to_string()),
            bpm: 300.0,
            gap: 0.0,
            ..Default::default()
        };

        // Check for cover or video
        if let Some(cover_name) = find_cover_image(song_dir) {
            header.cover = Some(cover_name);
        }

        let song = quantize_lyrics_to_notes(header, &timed_lines, &vocals, decoded.sample_rate, 60);

        progress(0.92, "Writing UltraStar note file...");
        let serialized = serialize_to_ultrastar_txt(&song);

        let clean_name = format!("{} - {}.txt", artist, title)
            .replace('/', "_")
            .replace('\\', "_");
        let txt_path = song_dir.join(&clean_name);
        std::fs::write(&txt_path, serialized)?;

        let note_count: usize = song.lines.iter().map(|l| l.notes.len()).sum();
        let line_count = song.lines.len();

        progress(1.0, "AI Auto-Sync successfully completed!");

        Ok(AutoSyncResult {
            success: true,
            song_folder: song_dir.to_string_lossy().to_string(),
            txt_file: txt_path.to_string_lossy().to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            note_count,
            line_count,
            applied_offset_ms: total_offset,
            message: format!("Generated {} notes across {} lyric lines (calibrated {:+.2}s)", note_count, line_count, total_offset / 1000.0),
        })
    }
}

fn find_audio_file(dir: &Path) -> Option<PathBuf> {
    let valid_exts = ["mp3", "wav", "m4a", "flac", "ogg"];
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                    let ext_lower = ext.to_lowercase();
                    let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                    // Avoid picking already generated vocals.wav or instrumental.wav if raw audio exists
                    if valid_exts.contains(&ext_lower.as_str()) && !name.contains("vocals") && !name.contains("instrumental") {
                        return Some(p);
                    }
                }
            }
        }
        // Fallback to any valid audio
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                        if valid_exts.contains(&ext.to_lowercase().as_str()) {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }
    None
}

fn find_cover_image(dir: &Path) -> Option<String> {
    let valid_exts = ["jpg", "jpeg", "png", "webp"];
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                    if valid_exts.contains(&ext.to_lowercase().as_str()) {
                        return p.file_name().and_then(|n| n.to_str()).map(|s| s.to_string());
                    }
                }
            }
        }
    }
    None
}

fn fallback_lines(title: &str, artist: &str, duration_ms: f64) -> Vec<TimedLine> {
    vec![
        TimedLine {
            start_ms: 2000.0,
            end_ms: 6000.0,
            text: format!("{} by {}", title, artist),
        },
        TimedLine {
            start_ms: 8000.0,
            end_ms: (duration_ms - 2000.0).max(12000.0),
            text: "Sing along with the melody".to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_auto_sync_pipeline_end_to_end() {
        let temp_dir = std::env::temp_dir().join(format!("aura_test_sync_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);

        let sample_rate = 44100u32;
        let num_samples = (sample_rate * 3) as usize;
        let mut samples = Vec::with_capacity(num_samples);
        for i in 0..num_samples {
            let t = i as f32 / sample_rate as f32;
            let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.4;
            samples.push(s);
        }
        write_wav_file(temp_dir.join("audio.wav"), &samples, sample_rate).unwrap();

        let custom_lrc = "[00:00.50] Don't go breaking my heart\n[00:01.80] I couldn't if I tried";

        let pipeline = AutoSyncPipeline::new();
        let result = pipeline
            .process_song(
                &temp_dir,
                "Don't Go Breaking My Heart",
                "Elton John",
                Some(custom_lrc),
                None,
                |_p, _msg| {},
            )
            .await
            .unwrap();

        assert!(result.success);
        assert!(result.note_count > 0);
        assert_eq!(result.line_count, 2);
        assert!(temp_dir.join("vocals.wav").exists());
        assert!(temp_dir.join("instrumental.wav").exists());
        assert!(std::path::Path::new(&result.txt_file).exists());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
