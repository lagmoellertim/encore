use encore_core::Song;
use sha2::{Digest, Sha256};

/// Normalise string for meta_key: lowercase, trimmed, whitespace collapsed to single spaces.
pub fn normalise_text(s: &str) -> String {
    s.trim()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Strip diacritics / accents from Latin characters.
pub fn strip_diacritics(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => 'A',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
            'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => 'E',
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
            'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => 'I',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' | 'Ŏ' | 'Ő' => 'O',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => 'U',
            'ý' | 'ÿ' | 'ŷ' => 'y',
            'Ý' | 'Ÿ' | 'Ŷ' => 'Y',
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
            'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => 'C',
            'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
            'Ñ' | 'Ń' | 'Ņ' | 'Ň' => 'N',
            'š' | 'ś' | 'ŝ' | 'ş' => 's',
            'Š' | 'Ś' | 'Ŝ' | 'Ş' => 'S',
            'ž' | 'ź' | 'ż' => 'z',
            'Ž' | 'Ź' | 'Ż' => 'Z',
            'ð' | 'ď' | 'đ' => 'd',
            'Ð' | 'Ď' | 'Đ' => 'D',
            'ř' | 'ŕ' | 'ŗ' => 'r',
            'Ř' | 'Ŕ' | 'Ŗ' => 'R',
            'ł' | 'ĺ' | 'ļ' | 'ľ' => 'l',
            'Ł' | 'Ĺ' | 'Ļ' | 'Ľ' => 'L',
            'ť' | 'ţ' => 't',
            'Ť' | 'Ţ' => 'T',
            'æ' => 'a',
            'Æ' => 'A',
            'œ' => 'o',
            'Œ' => 'O',
            'ß' => 's',
            other => other,
        })
        .collect()
}

/// Compute normalised sort key: ignores leading "The ", "A ", "An " and strips diacritics.
pub fn compute_sort_key(s: &str) -> String {
    let unaccented = strip_diacritics(s.trim());
    let lower = unaccented.to_lowercase();
    let stripped = if let Some(rest) = lower.strip_prefix("the ") {
        rest.trim_start()
    } else if let Some(rest) = lower.strip_prefix("a ") {
        rest.trim_start()
    } else if let Some(rest) = lower.strip_prefix("an ") {
        rest.trim_start()
    } else {
        &lower
    };
    stripped.to_string()
}

/// Compute normalised meta_key: normalised `artist + title + edition + part count`.
/// Used only as a fallback hint on rescan when both path and fingerprint changed,
/// never as the primary identity.
pub fn compute_meta_key(artist: &str, title: &str, edition: Option<&str>, parts: u32) -> String {
    format!(
        "{}|{}|{}|{}",
        normalise_text(artist),
        normalise_text(title),
        normalise_text(edition.unwrap_or("")),
        parts
    )
}

/// Compute the `notes_fingerprint` for a song.
///
/// A hash of the normalised musical content:
/// - Every part's notes (type, start beat, length, pitch, syllable text)
/// - BPM and GAP
/// - BPM changes (if any)
///
/// Header text (titles, covers, video, mp3 path), file name, folder, encoding,
/// and line endings are completely ignored.
pub fn compute_notes_fingerprint(song: &Song) -> String {
    let mut hasher = Sha256::new();

    // 1. Base tempo and gap
    hasher.update(format!("BPM:{:.4}\n", song.header.bpm).as_bytes());
    hasher.update(format!("GAP:{:.4}\n", song.header.gap).as_bytes());

    // 2. BPM changes, sorted by beat
    let mut bpm_changes = song.header.bpm_changes.clone();
    bpm_changes.sort_by_key(|c| c.beat);
    for change in &bpm_changes {
        hasher.update(format!("BPMC:{}:{:.4}\n", change.beat, change.bpm).as_bytes());
    }

    // 3. Parts and notes
    let part_count = song.parts.len().max(1);
    hasher.update(format!("PARTS:{}\n", part_count).as_bytes());
    hasher.update(format!("DUET:{}\n", song.is_duet).as_bytes());

    for (part_idx, part) in song.parts.iter().enumerate() {
        hasher.update(format!("PART:{}\n", part_idx + 1).as_bytes());
        let mut notes: Vec<_> = part.lines.iter().flat_map(|l| &l.notes).collect();
        notes.sort_by(|a, b| {
            a.start_beat
                .cmp(&b.start_beat)
                .then_with(|| a.pitch.cmp(&b.pitch))
        });

        for note in notes {
            // Note type, start beat, duration, pitch, and syllable text
            let lyric = note.lyric.trim_end_matches(&['\r', '\n'][..]);
            hasher.update(
                format!(
                    "N:{}:{}:{}:{}:{}\n",
                    note.note_type.to_char(),
                    note.start_beat,
                    note.duration_beats,
                    note.pitch,
                    lyric
                )
                .as_bytes(),
            );
        }
    }

    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use encore_core::{decode_song_bytes, parse_ultrastar_txt};

    const BASE_SONG: &str = r#"#TITLE:Original Title
#ARTIST:Original Artist
#MP3:song.mp3
#COVER:cover.jpg
#VIDEO:video.mp4
#BPM:120.00
#GAP:500
: 0 4 60 Hel-
: 4 4 62 lo 
: 8 8 64 World
- 16
* 18 4 67 Gol-
: 22 4 65 den
E
"#;

    #[test]
    fn test_same_chart_different_metadata_same_fingerprint() {
        let song1 = parse_ultrastar_txt(BASE_SONG).expect("parse song 1");

        // Song 2 has different title, artist, cover, video, mp3 paths, but identical notes, bpm, gap
        let song2_txt = r#"#TITLE:Completely Different Title
#ARTIST:Another Artist
#MP3:another_file.mp3
#COVER:different_cover.png
#VIDEO:movie.mkv
#GENRE:Pop
#YEAR:2025
#BPM:120.00
#GAP:500
: 0 4 60 Hel-
: 4 4 62 lo 
: 8 8 64 World
- 16
* 18 4 67 Gol-
: 22 4 65 den
E
"#;
        let song2 = parse_ultrastar_txt(song2_txt).expect("parse song 2");

        let fp1 = compute_notes_fingerprint(&song1);
        let fp2 = compute_notes_fingerprint(&song2);
        assert_eq!(
            fp1, fp2,
            "Fingerprints must match despite different metadata/paths"
        );
    }

    #[test]
    fn test_line_endings_and_encoding_resilience() {
        let lf_txt = BASE_SONG.replace("\r\n", "\n");
        let crlf_txt = BASE_SONG.replace('\n', "\r\n");

        let song_lf = parse_ultrastar_txt(&lf_txt).unwrap();
        let song_crlf = parse_ultrastar_txt(&crlf_txt).unwrap();

        let fp_lf = compute_notes_fingerprint(&song_lf);
        let fp_crlf = compute_notes_fingerprint(&song_crlf);
        assert_eq!(
            fp_lf, fp_crlf,
            "Line endings (CRLF vs LF) must not change fingerprint"
        );

        // Test ISO-8859-1 decoding vs UTF-8
        let txt_umlaut = r#"#TITLE:Test
#ARTIST:Test
#BPM:120
#GAP:0
: 0 4 60 Mädchen
E
"#;
        let utf8_bytes = txt_umlaut.as_bytes();
        let decoded_utf8 = decode_song_bytes(utf8_bytes);
        let song_utf8 = parse_ultrastar_txt(&decoded_utf8).unwrap();
        let fp_utf8 = compute_notes_fingerprint(&song_utf8);

        // Encode as ISO-8859-1
        let mut latin1_bytes = Vec::new();
        for ch in txt_umlaut.chars() {
            if ch as u32 <= 0xFF {
                latin1_bytes.push(ch as u8);
            }
        }
        let decoded_latin1 = decode_song_bytes(&latin1_bytes);
        let song_latin1 = parse_ultrastar_txt(&decoded_latin1).unwrap();
        let fp_latin1 = compute_notes_fingerprint(&song_latin1);

        assert_eq!(
            fp_utf8, fp_latin1,
            "Encoding must not affect fingerprint once decoded"
        );
    }

    #[test]
    fn test_solo_vs_duet_different_fingerprint() {
        let solo_txt = r#"#TITLE:Song
#ARTIST:Artist
#BPM:120
#GAP:0
: 0 4 60 Hello
E
"#;
        let duet_txt = r#"#TITLE:Song
#ARTIST:Artist
#BPM:120
#GAP:0
P1
: 0 4 60 Hello
P2
: 0 4 64 Harmony
E
"#;
        let solo_song = parse_ultrastar_txt(solo_txt).unwrap();
        let duet_song = parse_ultrastar_txt(duet_txt).unwrap();

        let solo_fp = compute_notes_fingerprint(&solo_song);
        let duet_fp = compute_notes_fingerprint(&duet_song);
        assert_ne!(
            solo_fp, duet_fp,
            "Solo vs Duet must yield different fingerprints"
        );
    }

    #[test]
    fn test_chart_change_different_fingerprint() {
        let base_song = parse_ultrastar_txt(BASE_SONG).unwrap();
        let base_fp = compute_notes_fingerprint(&base_song);

        // Change pitch of one note
        let modified_txt = BASE_SONG.replace(": 0 4 60 Hel-", ": 0 4 61 Hel-");
        let modified_song = parse_ultrastar_txt(&modified_txt).unwrap();
        let modified_fp = compute_notes_fingerprint(&modified_song);

        assert_ne!(
            base_fp, modified_fp,
            "Pitch modification must yield different fingerprint"
        );
    }

    #[test]
    fn test_compute_meta_key() {
        let k1 = compute_meta_key(" Queen ", "  Bohemian Rhapsody  ", Some("Deluxe"), 1);
        let k2 = compute_meta_key("queen", "bohemian rhapsody", Some("deluxe"), 1);
        assert_eq!(k1, "queen|bohemian rhapsody|deluxe|1");
        assert_eq!(k1, k2);

        let k3 = compute_meta_key("Queen", "Bohemian Rhapsody", None, 1);
        assert_eq!(k3, "queen|bohemian rhapsody||1");
    }

    #[test]
    fn test_compute_sort_key() {
        assert_eq!(compute_sort_key("The Beatles"), "beatles");
        assert_eq!(compute_sort_key("A Hard Day's Night"), "hard day's night");
        assert_eq!(compute_sort_key("An Old Story"), "old story");
        assert_eq!(compute_sort_key("Édith Piaf"), "edith piaf");
        assert_eq!(compute_sort_key("Mötley Crüe"), "motley crue");
        assert_eq!(compute_sort_key("Amélie"), "amelie");
        assert_eq!(compute_sort_key("Björk"), "bjork");
    }
}
