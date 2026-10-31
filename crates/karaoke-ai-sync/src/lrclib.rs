use anyhow::Result;
use karaoke_core::alignment::TimedLine;
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LrcLibResponse {
    pub id: Option<u64>,
    pub track_name: Option<String>,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    pub duration: Option<f64>,
    pub instrumental: Option<bool>,
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
}

pub struct LrcLibClient;

impl Default for LrcLibClient {
    fn default() -> Self {
        Self::new()
    }
}

impl LrcLibClient {
    pub fn new() -> Self {
        Self
    }

    /// Query LRCLIB API for song lyrics using system curl
    pub async fn get_lyrics(
        &self,
        title: &str,
        artist: &str,
        duration_secs: Option<u32>,
    ) -> Result<Option<LrcLibResponse>> {
        let mut url = format!(
            "https://lrclib.net/api/get?track_name={}&artist_name={}",
            urlencoding::encode(title),
            urlencoding::encode(artist)
        );

        if let Some(dur) = duration_secs {
            url.push_str(&format!("&duration={}", dur));
        }

        let output = Command::new("curl")
            .args([
                "-s",
                "-H",
                "User-Agent: AuraKaraoke/0.1.0 (https://github.com/aurakaraoke; karaoke@aura.local)",
                &url,
            ])
            .output();

        if let Ok(out) = output {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Ok(parsed) = serde_json::from_str::<LrcLibResponse>(&text) {
                    return Ok(Some(parsed));
                }
            }
        }

        // Fall back to search
        self.search_lyrics(title, artist).await
    }

    /// Fuzzy search fallback on LRCLIB
    pub async fn search_lyrics(&self, title: &str, artist: &str) -> Result<Option<LrcLibResponse>> {
        let query = format!("{} {}", artist, title);
        let url = format!(
            "https://lrclib.net/api/search?q={}",
            urlencoding::encode(&query)
        );

        let output = Command::new("curl")
            .args([
                "-s",
                "-H",
                "User-Agent: AuraKaraoke/0.1.0 (https://github.com/aurakaraoke; karaoke@aura.local)",
                &url,
            ])
            .output();

        if let Ok(out) = output {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Ok(items) = serde_json::from_str::<Vec<LrcLibResponse>>(&text) {
                    if let Some(first) = items.into_iter().next() {
                        return Ok(Some(first));
                    }
                }
            }
        }
        Ok(None)
    }
}

/// Parses an LRC timestamp string "[mm:ss.xx]" into milliseconds.
pub fn parse_lrc_timestamp(tag: &str) -> Option<f64> {
    let trimmed = tag.trim().trim_start_matches('[').trim_end_matches(']');
    let (min_str, sec_str) = trimmed.split_once(':')?;
    let mins: f64 = min_str.parse().ok()?;
    let secs: f64 = sec_str.parse().ok()?;
    Some((mins * 60.0 + secs) * 1000.0)
}

/// Converts an LRC formatted lyrics text (or plain text) into structured `TimedLine`s.
pub fn parse_lrc_lyrics(content: &str, total_duration_ms: f64) -> Vec<TimedLine> {
    let mut raw_lines = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Check for LRC timestamp "[mm:ss.xx]"
        if trimmed.starts_with('[') {
            if let Some(close_bracket) = trimmed.find(']') {
                let tag = &trimmed[..=close_bracket];
                let text = trimmed[close_bracket + 1..].trim().to_string();

                if let Some(start_ms) = parse_lrc_timestamp(tag) {
                    if !text.is_empty() {
                        raw_lines.push((start_ms, text));
                    }
                }
            }
        }
    }

    if !raw_lines.is_empty() {
        raw_lines.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

        let mut timed_lines = Vec::new();
        for i in 0..raw_lines.len() {
            let start_ms = raw_lines[i].0;
            let text = raw_lines[i].1.clone();

            let end_ms = if i + 1 < raw_lines.len() {
                let next_start = raw_lines[i + 1].0;
                // Line ends shortly before next line starts, or max 6 seconds
                (start_ms + 4500.0).min(next_start - 200.0).max(start_ms + 500.0)
            } else {
                (start_ms + 4000.0).min(total_duration_ms).max(start_ms + 500.0)
            };

            timed_lines.push(TimedLine {
                start_ms,
                end_ms,
                text,
            });
        }
        return timed_lines;
    }

    // Fallback: Plain lyrics without timestamps
    // Estimate line distribution across the middle portion of the song
    let plain_lines: Vec<&str> = content
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();

    if plain_lines.is_empty() {
        return Vec::new();
    }

    let song_dur = if total_duration_ms > 10000.0 {
        total_duration_ms
    } else {
        180000.0 // 3 minutes default
    };

    let start_offset = 5000.0; // Intro padding
    let available_dur = (song_dur - start_offset - 10000.0).max(10000.0);
    let line_duration = available_dur / plain_lines.len() as f64;

    plain_lines
        .into_iter()
        .enumerate()
        .map(|(i, text)| {
            let start_ms = start_offset + (i as f64 * line_duration);
            let end_ms = start_ms + (line_duration * 0.85);
            TimedLine {
                start_ms,
                end_ms,
                text: text.to_string(),
            }
        })
        .collect()
}

// Simple URL encoder helper to avoid extra dependency
mod urlencoding {
    pub fn encode(s: &str) -> String {
        let mut encoded = String::new();
        for b in s.bytes() {
            match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    encoded.push(b as char);
                }
                b' ' => encoded.push('+'),
                _ => {
                    encoded.push_str(&format!("%{:02X}", b));
                }
            }
        }
        encoded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_lrc_timestamp() {
        assert_eq!(parse_lrc_timestamp("[01:15.30]"), Some(75300.0));
        assert_eq!(parse_lrc_timestamp("[00:02.00]"), Some(2000.0));
    }

    #[test]
    fn test_parse_lrc_lyrics() {
        let lrc = r#"
[00:02.50] We're no strangers to love
[00:06.80] You know the rules and so do I
"#;
        let lines = parse_lrc_lyrics(lrc, 60000.0);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "We're no strangers to love");
        assert_eq!(lines[0].start_ms, 2500.0);
        assert!(lines[0].end_ms <= 6800.0);
        assert_eq!(lines[1].text, "You know the rules and so do I");
        assert_eq!(lines[1].start_ms, 6800.0);
    }
}
