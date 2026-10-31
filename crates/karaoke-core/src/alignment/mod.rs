use crate::pitch::PitchDetector;
use crate::ultrastar::model::{Line, Note, NoteType, Song, SongHeader};

/// Simple syllable representation with trailing space/hyphenation formatting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Syllable {
    pub text: String,
    pub is_word_end: bool,
}

/// Splits English/Latin text into phonetic syllables suitable for UltraStar karaoke format.
/// In UltraStar:
/// - Intra-word syllables end with a hyphen (e.g. "Nev-")
/// - Final syllable of a word ends with a space (e.g. "er ")
pub fn split_into_syllables(text: &str) -> Vec<Syllable> {
    let mut syllables = Vec::new();
    let words: Vec<&str> = text.split_whitespace().collect();

    for word in words {
        let clean_word = word.trim();
        if clean_word.is_empty() {
            continue;
        }

        let parts = syllabify_word(clean_word);
        let count = parts.len();
        for (i, part) in parts.into_iter().enumerate() {
            let is_last = i == count - 1;
            let formatted = if is_last {
                format!("{} ", part)
            } else {
                format!("{}-", part)
            };
            syllables.push(Syllable {
                text: formatted,
                is_word_end: is_last,
            });
        }
    }

    syllables
}

/// Rule-based syllabification for words.
fn syllabify_word(word: &str) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    if chars.len() <= 3 {
        return vec![word.to_string()];
    }

    let is_vowel = |&c: &char| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y');

    let mut vowel_groups = Vec::new();
    let mut in_vowel = false;
    let mut start = 0;

    for (i, &c) in chars.iter().enumerate() {
        if is_vowel(&c) {
            if !in_vowel {
                in_vowel = true;
                start = i;
            }
        } else if in_vowel {
            in_vowel = false;
            vowel_groups.push((start, i));
        }
    }
    if in_vowel {
        vowel_groups.push((start, chars.len()));
    }

    if vowel_groups.len() <= 1 {
        return vec![word.to_string()];
    }

    let num_vowels = vowel_groups.len();
    let effective_vowels = if num_vowels > 1
        && chars.last().map(|c| c.to_ascii_lowercase()) == Some('e')
        && !chars.iter().rev().nth(1).map_or(false, is_vowel)
    {
        num_vowels - 1
    } else {
        num_vowels
    };

    if effective_vowels <= 1 {
        return vec![word.to_string()];
    }

    let mut splits = Vec::new();
    let mut last_split = 0;

    for v_idx in 0..effective_vowels - 1 {
        let (_v1_start, v1_end) = vowel_groups[v_idx];
        let (v2_start, _v2_end) = vowel_groups[v_idx + 1];

        let num_consonants = v2_start.saturating_sub(v1_end);
        let split_pos = match num_consonants {
            0 => v1_end,
            1 => v1_end,
            _ => v1_end + (num_consonants / 2),
        };

        if split_pos > last_split && split_pos < chars.len() {
            let part: String = chars[last_split..split_pos].iter().collect();
            splits.push(part);
            last_split = split_pos;
        }
    }

    if last_split < chars.len() {
        let part: String = chars[last_split..].iter().collect();
        splits.push(part);
    }

    if splits.is_empty() {
        vec![word.to_string()]
    } else {
        splits
    }
}

/// Timed lyric line with millisecond range (e.g., from LRCLIB [mm:ss.xx]).
#[derive(Debug, Clone, PartialEq)]
pub struct TimedLine {
    pub start_ms: f64,
    pub end_ms: f64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct VocalSegment {
    pub start_ms: f64,
    pub end_ms: f64,
    pub pitch: i32,
    pub clarity: f32,
}

/// Detect the timestamp of the first sustained vocal singing onset in audio.
pub fn detect_first_vocal_onset(
    audio_samples: &[f32],
    sample_rate: u32,
    max_search_ms: f64,
) -> Option<f64> {
    let detector = PitchDetector::new(sample_rate);
    let hop_size = 512;
    let window_size = 2048;
    let max_samples = ((max_search_ms / 1000.0) * sample_rate as f64).min(audio_samples.len() as f64) as usize;

    let mut consecutive_voiced = 0;
    let mut candidate_start_sample = 0;

    let mut i = 0;
    while i + window_size <= max_samples {
        let chunk = &audio_samples[i..i + window_size];
        let is_voiced = if let Some(p) = detector.detect_pitch(chunk) {
            p.clarity >= 0.60 && p.rms >= 0.015 && p.frequency >= 70.0 && p.frequency <= 1000.0
        } else {
            false
        };

        if is_voiced {
            if consecutive_voiced == 0 {
                candidate_start_sample = i;
            }
            consecutive_voiced += 1;
            // 8 hops of ~11.6ms ≈ 93ms of sustained singing
            if consecutive_voiced >= 8 {
                let onset_ms = (candidate_start_sample as f64 / sample_rate as f64) * 1000.0;
                return Some(onset_ms);
            }
        } else {
            consecutive_voiced = 0;
        }

        i += hop_size;
    }

    None
}

/// Detect discrete vocal segments (start_ms, end_ms, pitch) within an audio window.
pub fn detect_vocal_segments(
    audio_samples: &[f32],
    sample_rate: u32,
    start_ms: f64,
    end_ms: f64,
) -> Vec<VocalSegment> {
    let detector = PitchDetector::new(sample_rate);
    let hop_size = 512;
    let window_size = 2048;

    let start_sample = ((start_ms / 1000.0) * sample_rate as f64).max(0.0) as usize;
    let end_sample = ((end_ms / 1000.0) * sample_rate as f64).min(audio_samples.len() as f64) as usize;

    if start_sample + window_size > end_sample {
        return Vec::new();
    }

    let mut segments = Vec::new();
    let mut in_segment = false;
    let mut seg_start_sample = 0;
    let mut seg_pitches = Vec::new();
    let mut seg_clarities = Vec::new();
    let mut silence_counter = 0;

    let mut i = start_sample;
    while i + window_size <= end_sample {
        let chunk = &audio_samples[i..i + window_size];
        let pitch_res = detector.detect_pitch(chunk);

        let is_voiced = match pitch_res {
            Some(ref p) => p.clarity >= 0.52 && p.rms >= 0.012 && p.frequency >= 65.0 && p.frequency <= 1100.0,
            None => false,
        };

        if is_voiced {
            silence_counter = 0;
            if !in_segment {
                in_segment = true;
                seg_start_sample = i;
                seg_pitches.clear();
                seg_clarities.clear();
            }
            if let Some(p) = pitch_res {
                seg_pitches.push(p.semitone);
                seg_clarities.push(p.clarity);
            }
        } else if in_segment {
            silence_counter += 1;
            // Allow up to 100ms micro-silences for consonants (t, p, k)
            if silence_counter > 8 {
                in_segment = false;
                let seg_end_sample = i - (silence_counter * hop_size);
                let dur_samples = seg_end_sample.saturating_sub(seg_start_sample);
                let dur_ms = (dur_samples as f64 / sample_rate as f64) * 1000.0;

                if dur_ms >= 120.0 && !seg_pitches.is_empty() {
                    seg_pitches.sort_unstable();
                    let median_pitch = seg_pitches[seg_pitches.len() / 2];
                    let avg_clarity = seg_clarities.iter().sum::<f32>() / seg_clarities.len() as f32;

                    segments.push(VocalSegment {
                        start_ms: (seg_start_sample as f64 / sample_rate as f64) * 1000.0,
                        end_ms: (seg_end_sample as f64 / sample_rate as f64) * 1000.0,
                        pitch: median_pitch,
                        clarity: avg_clarity,
                    });
                }
            }
        }

        i += hop_size;
    }

    if in_segment && !seg_pitches.is_empty() {
        let dur_samples = end_sample.saturating_sub(seg_start_sample);
        let dur_ms = (dur_samples as f64 / sample_rate as f64) * 1000.0;
        if dur_ms >= 120.0 {
            seg_pitches.sort_unstable();
            let median_pitch = seg_pitches[seg_pitches.len() / 2];
            let avg_clarity = seg_clarities.iter().sum::<f32>() / seg_clarities.len() as f32;
            segments.push(VocalSegment {
                start_ms: (seg_start_sample as f64 / sample_rate as f64) * 1000.0,
                end_ms: (end_sample as f64 / sample_rate as f64) * 1000.0,
                pitch: median_pitch,
                clarity: avg_clarity,
            });
        }
    }

    segments
}

/// Automatically calibrate global lead-in delay between audio and lyrics.
pub fn auto_calibrate_lyrics_offset(
    timed_lines: &mut [TimedLine],
    audio_samples: &[f32],
    sample_rate: u32,
) -> f64 {
    if timed_lines.is_empty() {
        return 0.0;
    }

    let first_lrc_ms = timed_lines[0].start_ms;
    // Scan up to 45 seconds for first vocal burst
    if let Some(vocal_onset_ms) = detect_first_vocal_onset(audio_samples, sample_rate, (first_lrc_ms + 15000.0).max(30000.0)) {
        let offset = vocal_onset_ms - first_lrc_ms;
        // If discrepancy is notable (e.g. YouTube intro silence or skip)
        if offset.abs() >= 250.0 && offset.abs() <= 12000.0 {
            for line in timed_lines.iter_mut() {
                line.start_ms = (line.start_ms + offset).max(0.0);
                line.end_ms = (line.end_ms + offset).max(line.start_ms + 500.0);
            }
            return offset;
        }
    }

    0.0
}

/// Quantizes timed lyric lines and audio pitch contour into an UltraStar `Song`.
/// Uses high-resolution beat timing (BPM = 300.0, GAP = 0.0, 50ms/beat) and
/// real vocal segment detection to eliminate drift and misaligned sentences.
pub fn quantize_lyrics_to_notes(
    mut header: SongHeader,
    timed_lines: &[TimedLine],
    audio_samples: &[f32],
    sample_rate: u32,
    default_pitch: i32,
) -> Song {
    // High-resolution beat grid: 300 BPM = 50ms per beat, 0.0 GAP guarantees sample-accuracy
    let bpm = 300.0;
    let gap = 0.0;
    let ms_per_beat = 60000.0 / (bpm * 4.0); // 50.0 ms

    header.bpm = bpm;
    header.gap = gap;

    let detector = PitchDetector::new(sample_rate);
    let mut lines = Vec::new();
    let mut total_duration_ms = 0.0f64;
    let mut min_pitch = i32::MAX;
    let mut max_pitch = i32::MIN;

    for timed_line in timed_lines {
        let syllables = split_into_syllables(&timed_line.text);
        if syllables.is_empty() {
            continue;
        }

        // Search for real vocal segments in the audio window around this line
        let search_start = (timed_line.start_ms - 800.0).max(0.0);
        let search_end = timed_line.end_ms + 1200.0;
        let vocal_segments = detect_vocal_segments(audio_samples, sample_rate, search_start, search_end);

        let mut notes = Vec::new();
        let num_syllables = syllables.len();

        if vocal_segments.len() >= num_syllables {
            // Perfect match: each syllable maps to an actual sung vocal note!
            for (idx, syl) in syllables.iter().enumerate() {
                let seg = &vocal_segments[idx];
                let syl_start_ms = seg.start_ms;
                let syl_dur = (seg.end_ms - seg.start_ms).max(100.0);
                let syl_end_ms = syl_start_ms + syl_dur;
                let pitch = seg.pitch;

                let start_beat = ((syl_start_ms / ms_per_beat).round() as i64).max(0);
                let dur_beats = ((syl_dur / ms_per_beat).round() as u32).max(1);

                if pitch < min_pitch { min_pitch = pitch; }
                if pitch > max_pitch { max_pitch = pitch; }

                let note_type = if seg.clarity >= 0.85 && dur_beats >= 8 {
                    NoteType::Golden
                } else {
                    NoteType::Regular
                };

                notes.push(Note {
                    player: 1,
                    note_type,
                    start_beat,
                    duration_beats: dur_beats,
                    pitch,
                    lyric: syl.text.clone(),
                    start_ms: syl_start_ms,
                    duration_ms: syl_dur,
                    end_ms: syl_end_ms,
                });

                if syl_end_ms > total_duration_ms {
                    total_duration_ms = syl_end_ms;
                }
            }
        } else {
            // Fallback: If vowels blended together, snap line start to first vocal segment if available
            let actual_start_ms = vocal_segments.first().map(|s| s.start_ms).unwrap_or(timed_line.start_ms);
            let actual_end_ms = vocal_segments.last().map(|s| s.end_ms).unwrap_or(timed_line.end_ms).max(actual_start_ms + 600.0);
            let line_duration = actual_end_ms - actual_start_ms;
            let syl_duration = line_duration / num_syllables as f64;

            for (idx, syl) in syllables.iter().enumerate() {
                let syl_start_ms = actual_start_ms + (idx as f64 * syl_duration);
                let syl_end_ms = syl_start_ms + syl_duration;

                let start_sample = ((syl_start_ms / 1000.0) * sample_rate as f64).max(0.0) as usize;
                let end_sample = ((syl_end_ms / 1000.0) * sample_rate as f64).min(audio_samples.len() as f64) as usize;

                let detected_pitch = if start_sample + 1024 <= end_sample && end_sample <= audio_samples.len() {
                    let window = &audio_samples[start_sample..end_sample];
                    analyze_vocal_window(&detector, window).unwrap_or(default_pitch)
                } else {
                    default_pitch
                };

                let start_beat = ((syl_start_ms / ms_per_beat).round() as i64).max(0);
                let dur_beats = ((syl_duration / ms_per_beat).round() as u32).max(1);

                if detected_pitch < min_pitch { min_pitch = detected_pitch; }
                if detected_pitch > max_pitch { max_pitch = detected_pitch; }

                notes.push(Note {
                    player: 1,
                    note_type: NoteType::Regular,
                    start_beat,
                    duration_beats: dur_beats,
                    pitch: detected_pitch,
                    lyric: syl.text.clone(),
                    start_ms: syl_start_ms,
                    duration_ms: syl_duration,
                    end_ms: syl_end_ms,
                });

                if syl_end_ms > total_duration_ms {
                    total_duration_ms = syl_end_ms;
                }
            }
        }

        if !notes.is_empty() {
            let start_beat = notes.first().map(|n| n.start_beat).unwrap_or(0);
            let end_beat = notes.last().map(|n| n.start_beat + n.duration_beats as i64).unwrap_or(0);
            let start_ms = notes.first().map(|n| n.start_ms).unwrap_or(0.0);
            let end_ms = notes.last().map(|n| n.end_ms).unwrap_or(0.0);

            lines.push(Line {
                player: 1,
                notes,
                start_beat,
                end_beat,
                start_ms,
                end_ms,
            });
        }
    }

    if min_pitch == i32::MAX {
        min_pitch = default_pitch;
        max_pitch = default_pitch;
    }

    Song {
        header,
        lines,
        total_duration_ms,
        min_pitch,
        max_pitch,
        is_duet: false,
    }
}

/// Helper to estimate representative pitch in an audio slice.
fn analyze_vocal_window(detector: &PitchDetector, samples: &[f32]) -> Option<i32> {
    let window_size = 2048;
    let hop_size = 1024;
    let mut pitches = Vec::new();

    let mut i = 0;
    while i + window_size <= samples.len() {
        let chunk = &samples[i..i + window_size];
        if let Some(res) = detector.detect_pitch(chunk) {
            if res.clarity >= 0.50 && res.rms >= 0.01 {
                pitches.push(res.semitone);
            }
        }
        i += hop_size;
    }

    if pitches.is_empty() {
        return None;
    }

    pitches.sort_unstable();
    Some(pitches[pitches.len() / 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_syllabification_rules() {
        let syls = split_into_syllables("Never gonna give you up");
        let texts: Vec<String> = syls.into_iter().map(|s| s.text).collect();
        assert_eq!(texts, vec!["Ne-", "ver ", "gon-", "na ", "give ", "you ", "up "]);
    }

    #[test]
    fn test_quantization_to_song() {
        let header = SongHeader {
            title: "Test Song".to_string(),
            artist: "Test Artist".to_string(),
            mp3: "audio.mp3".to_string(),
            bpm: 300.0,
            gap: 0.0,
            ..Default::default()
        };

        let timed_lines = vec![
            TimedLine {
                start_ms: 1000.0,
                end_ms: 3000.0,
                text: "Never gonna".to_string(),
            },
            TimedLine {
                start_ms: 3500.0,
                end_ms: 5500.0,
                text: "give you up".to_string(),
            },
        ];

        let samples = vec![0.0f32; 44100 * 6];
        let song = quantize_lyrics_to_notes(header, &timed_lines, &samples, 44100, 60);

        assert_eq!(song.lines.len(), 2);
        assert_eq!(song.lines[0].notes.len(), 4);
        assert_eq!(song.lines[0].notes[0].lyric, "Ne-");
        assert_eq!(song.lines[0].notes[0].pitch, 60);
        assert!(song.lines[0].start_beat >= 0);
    }
}
