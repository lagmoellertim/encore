use super::model::*;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParseError {
    #[error("Missing required header: {0}")]
    MissingHeader(&'static str),
    #[error("Invalid number at line {line}: {raw} ({source})")]
    InvalidNumber {
        line: usize,
        raw: String,
        source: std::num::ParseFloatError,
    },
    #[error("Invalid integer at line {line}: {raw} ({source})")]
    InvalidInt {
        line: usize,
        raw: String,
        source: std::num::ParseIntError,
    },
    #[error("Malformed line at {0}: {1}")]
    MalformedLine(usize, String),
    #[error("Empty song content")]
    EmptyContent,
}

fn parse_float_tolerant(s: &str) -> Result<f64, std::num::ParseFloatError> {
    let normalized = s.trim().replace(',', ".");
    normalized.parse::<f64>()
}

/// Decode bytes to string, trying UTF-8 first, then falling back to Windows-1252/ISO-8859-1
pub fn decode_song_bytes(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    // Fallback: Latin1 / Windows-1252 (1 byte per char)
    bytes.iter().map(|&b| b as char).collect()
}

fn parse_note_line_parts(remainder: &str) -> Option<(&str, &str, &str, &str)> {
    let s = remainder.trim_start_matches(|c| c == ' ' || c == '\t');
    let end1 = s.find(|c| c == ' ' || c == '\t')?;
    let start_str = &s[..end1];
    let rest1 = s[end1..].trim_start_matches(|c| c == ' ' || c == '\t');

    let end2 = rest1.find(|c| c == ' ' || c == '\t')?;
    let len_str = &rest1[..end2];
    let rest2 = rest1[end2..].trim_start_matches(|c| c == ' ' || c == '\t');

    let end3 = rest2.find(|c| c == ' ' || c == '\t').unwrap_or(rest2.len());
    let pitch_str = &rest2[..end3];

    // The separator between pitch and lyric is the single whitespace char right after pitch.
    // If there is another space right after that, it belongs to the lyric as a leading space.
    let lyric = if end3 < rest2.len() {
        let after_pitch = &rest2[end3..];
        if let Some(ch) = after_pitch.chars().next() {
            &after_pitch[ch.len_utf8()..]
        } else {
            ""
        }
    } else {
        ""
    };

    Some((start_str, len_str, pitch_str, lyric))
}

pub fn normalize_header_path(val: &str) -> String {
    val.trim().trim_matches('"').replace('\\', "/")
}

pub fn parse_ultrastar_txt(content: &str) -> Result<Song, ParseError> {
    // Strip UTF-8 BOM if present
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);

    let mut header = SongHeader::default();
    let mut bpm_changes = Vec::new();
    let mut raw_lines: Vec<(u8, Vec<Note>)> = Vec::new();
    let mut current_line_notes: Vec<Note> = Vec::new();
    let mut current_player: u8 = 1;
    let mut has_duet_markers = false;

    let mut min_pitch = i32::MAX;
    let mut max_pitch = i32::MIN;

    for (idx, original_line) in content.lines().enumerate() {
        let line_num = idx + 1;
        // Strip only carriage returns and newlines - DO NOT strip trailing spaces from note lines,
        // as UltraStar encodes word boundaries via trailing spaces on notes!
        let line_no_crlf = original_line.trim_end_matches(&['\r', '\n'][..]);
        let line = line_no_crlf.trim_start_matches(|c| c == ' ' || c == '\t');

        if line.is_empty() {
            continue;
        }

        if let Some(stripped) = line.strip_prefix('#') {
            if let Some((tag, val)) = stripped.split_once(':') {
                let tag = tag.trim().to_uppercase();
                let val = val.trim();

                match tag.as_str() {
                    "TITLE" => header.title = val.to_string(),
                    "ARTIST" => header.artist = val.to_string(),
                    "MP3" | "AUDIO" => header.mp3 = normalize_header_path(val),
                    "VOCALS" => header.vocals = Some(normalize_header_path(val)),
                    "COVER" => header.cover = Some(normalize_header_path(val)),
                    "BACKGROUND" => header.background = Some(normalize_header_path(val)),
                    "VIDEO" => header.video = Some(normalize_header_path(val)),
                    "GENRE" => header.genre = Some(val.to_string()),
                    "LANGUAGE" => header.language = Some(val.to_string()),
                    "EDITION" => header.edition = Some(val.to_string()),
                    "CREATOR" => header.creator = Some(val.to_string()),
                    "DUETARTISTP1" | "P1" => {
                        header.p1_name = Some(val.to_string());
                        has_duet_markers = true;
                    }
                    "DUETARTISTP2" | "P2" => {
                        header.p2_name = Some(val.to_string());
                        has_duet_markers = true;
                    }
                    "BPM" => {
                        let parts: Vec<&str> = val.split_whitespace().collect();
                        if parts.len() == 2 {
                            let beat: i64 = parts[0].parse().map_err(|e| ParseError::InvalidInt {
                                line: line_num,
                                raw: parts[0].to_string(),
                                source: e,
                            })?;
                            let bpm = parse_float_tolerant(parts[1]).map_err(|e| ParseError::InvalidNumber {
                                line: line_num,
                                raw: parts[1].to_string(),
                                source: e,
                            })?;
                            bpm_changes.push(BpmChange { beat, bpm });
                        } else if let Ok(bpm) = parse_float_tolerant(val) {
                            header.bpm = bpm;
                        }
                    }
                    "GAP" => {
                        header.gap = parse_float_tolerant(val).unwrap_or(0.0);
                    }
                    "VIDEOGAP" => {
                        header.videogap = parse_float_tolerant(val).ok();
                    }
                    "YEAR" => {
                        header.year = val.parse().ok();
                    }
                    "START" => {
                        header.start = parse_float_tolerant(val).ok();
                    }
                    "END" => {
                        header.end = parse_float_tolerant(val).ok();
                    }
                    "RELATIVE" => {
                        header.relative = val.eq_ignore_ascii_case("YES") || val == "1" || val.eq_ignore_ascii_case("TRUE");
                    }
                    _ => {}
                }
            }
            continue;
        }

        // Check for Duet player switch markers: P1, P2, P 1, P 2
        let upper_line = line.to_uppercase();
        if upper_line == "P1" || upper_line == "P 1" {
            if !current_line_notes.is_empty() {
                raw_lines.push((current_player, std::mem::take(&mut current_line_notes)));
            }
            current_player = 1;
            has_duet_markers = true;
            continue;
        } else if upper_line == "P2" || upper_line == "P 2" {
            if !current_line_notes.is_empty() {
                raw_lines.push((current_player, std::mem::take(&mut current_line_notes)));
            }
            current_player = 2;
            has_duet_markers = true;
            continue;
        }

        let first_char = match line.chars().next() {
            Some(c) => c,
            None => continue,
        };

        match first_char {
            ':' | '*' | 'F' | 'f' | 'R' | 'r' | 'G' | 'g' => {
                let note_type = NoteType::from_char(first_char).unwrap();
                let remainder = &line[first_char.len_utf8()..];

                let (start_str, len_str, pitch_str, lyric_str) = match parse_note_line_parts(remainder) {
                    Some(parts) => parts,
                    None => continue,
                };
                let lyric = lyric_str.to_string();

                let start_beat: i64 = start_str.parse().map_err(|e| ParseError::InvalidInt {
                    line: line_num,
                    raw: start_str.to_string(),
                    source: e,
                })?;
                let duration_beats: u32 = len_str.parse().map_err(|e| ParseError::InvalidInt {
                    line: line_num,
                    raw: len_str.to_string(),
                    source: e,
                })?;
                let pitch: i32 = pitch_str.parse().map_err(|e| ParseError::InvalidInt {
                    line: line_num,
                    raw: pitch_str.to_string(),
                    source: e,
                })?;

                if pitch < min_pitch {
                    min_pitch = pitch;
                }
                if pitch > max_pitch {
                    max_pitch = pitch;
                }

                current_line_notes.push(Note {
                    player: current_player,
                    note_type,
                    start_beat,
                    duration_beats,
                    pitch,
                    lyric,
                    start_ms: 0.0,
                    duration_ms: 0.0,
                    end_ms: 0.0,
                });
            }
            '-' => {
                if !current_line_notes.is_empty() {
                    raw_lines.push((current_player, std::mem::take(&mut current_line_notes)));
                }
            }
            'E' | 'e' => {
                if !current_line_notes.is_empty() {
                    raw_lines.push((current_player, std::mem::take(&mut current_line_notes)));
                }
                break;
            }
            _ => {}
        }
    }

    if !current_line_notes.is_empty() {
        raw_lines.push((current_player, current_line_notes));
    }

    header.bpm_changes = bpm_changes;

    if header.title.is_empty() {
        return Err(ParseError::MissingHeader("TITLE"));
    }
    if header.artist.is_empty() {
        return Err(ParseError::MissingHeader("ARTIST"));
    }
    if header.bpm <= 0.0 {
        header.bpm = 120.0;
    }

    let mut computed_lines = Vec::new();
    let mut total_duration_ms = 0.0;

    for (player, mut line_notes) in raw_lines {
        if line_notes.is_empty() {
            continue;
        }

        let line_start_beat = line_notes.first().map(|n| n.start_beat).unwrap_or(0);
        let line_end_beat = line_notes
            .last()
            .map(|n| n.start_beat + n.duration_beats as i64)
            .unwrap_or(0);

        for note in &mut line_notes {
            note.start_ms = calculate_beat_to_ms(
                note.start_beat,
                header.bpm,
                header.gap,
                &header.bpm_changes,
            );
            let end_ms = calculate_beat_to_ms(
                note.start_beat + note.duration_beats as i64,
                header.bpm,
                header.gap,
                &header.bpm_changes,
            );
            note.end_ms = end_ms;
            note.duration_ms = (end_ms - note.start_ms).max(0.0);

            if note.end_ms > total_duration_ms {
                total_duration_ms = note.end_ms;
            }
        }

        let start_ms = line_notes.first().map(|n| n.start_ms).unwrap_or(0.0);
        let end_ms = line_notes.last().map(|n| n.end_ms).unwrap_or(0.0);

        computed_lines.push(Line {
            player,
            notes: line_notes,
            start_beat: line_start_beat,
            end_beat: line_end_beat,
            start_ms,
            end_ms,
        });
    }

    if min_pitch == i32::MAX {
        min_pitch = 0;
        max_pitch = 0;
    }

    computed_lines.sort_by(|a, b| a.start_ms.partial_cmp(&b.start_ms).unwrap_or(std::cmp::Ordering::Equal));

    Ok(Song {
        header,
        lines: computed_lines,
        total_duration_ms,
        min_pitch,
        max_pitch,
        is_duet: has_duet_markers,
    })
}
