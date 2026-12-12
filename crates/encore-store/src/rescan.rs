use crate::identity::{compute_meta_key, compute_notes_fingerprint, compute_sort_key};
use crate::schema::{SongRecord, SongStatus};
use crate::{Store, StoreError};
use encore_core::Song;
use std::collections::HashMap;
use std::path::Path;
use uuid::Uuid;

pub const THIRTY_DAYS_SECONDS: i64 = 30 * 24 * 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedFileInfo {
    pub path: String,
    pub folder: String,
    pub mtime: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSongData {
    pub notes_fingerprint: String,
    pub meta_key: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub language: Option<String>,
    pub edition: Option<String>,
    pub duration_ms: f64,
    pub parts: u32,
    pub is_duet: bool,
    pub has_video: bool,
    pub has_golden: bool,
    pub has_vocals_stem: bool,
    pub preview_start_ms: Option<f64>,
    pub cover_path: Option<String>,
    pub audio_path: String,
    pub video_path: Option<String>,
    pub broken_reason: Option<String>,
    pub lyrics: String,
    pub creator: Option<String>,
    pub p1_name: Option<String>,
    pub p2_name: Option<String>,
    pub screen_color: Option<String>,
    pub sort_title: String,
    pub sort_artist: String,
}

/// How long before the first note a fallback preview starts, so it opens on the singing, not only the intro.
const PREVIEW_LEAD_IN_MS: f64 = 3000.0;

/// Where the preview starts (the Library, Get Ready, and the music under Results): where the most happens, the song's
/// #MEDLEYSTARTBEAT (its chorus); else its #PREVIEW (seconds); else a short lead-in before the first note.
fn preview_start_ms(song: &Song) -> Option<f64> {
    if let Some(beat) = song.header.medley_start_beat {
        let ms = song.beat_to_ms(beat);
        if ms.is_finite() && ms >= 0.0 {
            return Some(ms);
        }
    }
    if let Some(sec) = song.header.preview {
        return Some((sec * 1000.0).max(0.0));
    }
    song.lines()
        .flat_map(|l| l.notes.iter())
        .map(|n| n.start_ms)
        .fold(None, |min: Option<f64>, t| {
            Some(min.map_or(t, |m| m.min(t)))
        })
        .map(|t| (t - PREVIEW_LEAD_IN_MS).max(0.0))
}

impl ParsedSongData {
    pub fn from_core_song(
        song: &Song,
        audio_path: String,
        cover_path: Option<String>,
        video_path: Option<String>,
    ) -> Self {
        let notes_fingerprint = compute_notes_fingerprint(song);
        let parts = song.parts.len().max(1) as u32;
        let meta_key = compute_meta_key(
            &song.header.artist,
            &song.header.title,
            song.header.edition.as_deref(),
            parts,
        );

        let lyrics = song
            .lines()
            .map(|l| l.full_text())
            .collect::<Vec<_>>()
            .join(" ");

        let has_golden = song
            .lines()
            .any(|l| l.notes.iter().any(|n| n.note_type.is_golden()));

        let screen_color = cover_path
            .as_deref()
            .and_then(|cp| crate::color::extract_screen_color_from_file(Path::new(cp)));

        let sort_title = compute_sort_key(&song.header.title);
        let sort_artist = compute_sort_key(&song.header.artist);
        let p1_name = song
            .header
            .p1_name
            .clone()
            .or_else(|| song.parts.first().map(|p| p.name.clone()));
        let p2_name = song
            .header
            .p2_name
            .clone()
            .or_else(|| song.parts.get(1).map(|p| p.name.clone()));

        Self {
            notes_fingerprint,
            meta_key,
            title: song.header.title.clone(),
            artist: song.header.artist.clone(),
            year: song.header.year,
            genre: song.header.genre.clone(),
            language: song.header.language.clone(),
            edition: song.header.edition.clone(),
            duration_ms: song.total_duration_ms,
            parts,
            is_duet: song.is_duet,
            has_video: video_path.is_some() || song.header.video.is_some(),
            has_golden,
            has_vocals_stem: song.header.vocals.is_some(),
            preview_start_ms: preview_start_ms(song),
            cover_path,
            audio_path,
            video_path,
            broken_reason: None,
            lyrics,
            creator: song.header.creator.clone(),
            p1_name,
            p2_name,
            screen_color,
            sort_title,
            sort_artist,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RescanAction {
    Unchanged {
        id: String,
    },
    EditedInPlace {
        id: String,
    },
    Moved {
        id: String,
        old_path: String,
        new_path: String,
    },
    Relinked {
        id: String,
        old_path: String,
        new_path: String,
    },
    New {
        id: String,
        path: String,
    },
    MarkedMissing {
        id: String,
    },
    PrunedMissing {
        id: String,
    },
    DuplicateFlagged {
        id: String,
        duplicate_of: String,
    },
}

#[derive(Debug, Default, Clone)]
pub struct RescanResult {
    pub unchanged: usize,
    pub edited_in_place: usize,
    pub moved: usize,
    pub relinked: usize,
    pub new_songs: usize,
    pub missing: usize,
    pub pruned: usize,
    pub duplicates: usize,
    pub actions: Vec<RescanAction>,
}

#[derive(Debug, Default, Clone)]
pub struct RescanBatch {
    pub inserts: Vec<(SongRecord, String)>,
    pub updates: Vec<(SongRecord, String)>,
    pub duplicate_flags: Vec<(String, Option<String>)>,
    pub missing_updates: Vec<(String, i64)>,
    pub deletes: Vec<String>,
}

impl RescanBatch {
    pub fn is_empty(&self) -> bool {
        self.inserts.is_empty()
            && self.updates.is_empty()
            && self.duplicate_flags.is_empty()
            && self.missing_updates.is_empty()
            && self.deletes.is_empty()
    }
}

/// Helper function to determine if `a` is canonically preferred over `b`.
/// Returns true if `a` should be the canonical song and `b` the duplicate.
///
/// Priority:
/// 1. Earlier `added_at`
/// 2. Shorter `txt_path` length
/// 3. Lexically smaller `txt_path`
pub fn is_canonical_over(a: &SongRecord, b: &SongRecord) -> bool {
    if a.added_at != b.added_at {
        return a.added_at < b.added_at;
    }
    if a.txt_path.len() != b.txt_path.len() {
        return a.txt_path.len() < b.txt_path.len();
    }
    a.txt_path < b.txt_path
}

/// Execute rescan algorithm matching filesystem scanned files against the store.
pub fn execute_rescan<F>(
    store: &Store,
    scanned_files: &[ScannedFileInfo],
    now_timestamp: i64,
    mut parse_fn: F,
) -> Result<RescanResult, StoreError>
where
    F: FnMut(&str) -> Result<ParsedSongData, String>,
{
    let _one_at_a_time = store.rescan_guard();
    let mut result = RescanResult::default();

    // 1. Load all existing songs from store
    // Pending and failed rows are songs on their way, not files on disk: a rescan leaves them alone.
    let existing_songs: Vec<SongRecord> = store
        .get_all_songs()?
        .into_iter()
        .filter(|s| !matches!(s.status, SongStatus::Pending | SongStatus::Failed))
        .collect();
    let mut existing_by_path: HashMap<String, SongRecord> = existing_songs
        .iter()
        .map(|s| (s.txt_path.clone(), s.clone()))
        .collect();

    let mut scanned_paths_set: HashMap<&str, &ScannedFileInfo> = HashMap::new();
    for sf in scanned_files {
        scanned_paths_set.insert(&sf.path, sf);
    }

    // 2. Identify vanished songs (songs in DB whose file is missing from scanned files)
    let mut vanished_songs: HashMap<String, SongRecord> = existing_songs
        .into_iter()
        .filter(|s| !scanned_paths_set.contains_key(s.txt_path.as_str()))
        .map(|s| (s.id.clone(), s))
        .collect();

    // Track songs to update or insert
    let mut active_records: Vec<SongRecord> = Vec::new();
    let mut unhandled_scanned: Vec<&ScannedFileInfo> = Vec::new();
    let mut batch = RescanBatch::default();

    // 3. Process files matching existing paths
    for sf in scanned_files {
        if let Some(existing) = existing_by_path.remove(&sf.path) {
            // A song with no stored preview start is parsed again, so one scanned before the lead-in fallback gets one.
            if existing.txt_mtime == sf.mtime
                && existing.status != SongStatus::Missing
                && existing.preview_start_ms.is_some()
            {
                // Rule 1: Unchanged
                result.unchanged += 1;
                result.actions.push(RescanAction::Unchanged {
                    id: existing.id.clone(),
                });
                active_records.push(existing);
            } else {
                // Rule 2: Edited in place
                match parse_fn(&sf.path) {
                    Ok(parsed) => {
                        let mut updated = existing;
                        updated.notes_fingerprint = parsed.notes_fingerprint;
                        updated.meta_key = parsed.meta_key;
                        updated.title = parsed.title;
                        updated.artist = parsed.artist;
                        updated.year = parsed.year;
                        updated.genre = parsed.genre;
                        updated.language = parsed.language;
                        updated.edition = parsed.edition;
                        updated.duration_ms = parsed.duration_ms;
                        updated.parts = parsed.parts;
                        updated.is_duet = parsed.is_duet;
                        updated.has_video = parsed.has_video;
                        updated.has_golden = parsed.has_golden;
                        updated.has_vocals_stem = parsed.has_vocals_stem;
                        updated.preview_start_ms = parsed.preview_start_ms;
                        updated.cover_path = parsed.cover_path;
                        updated.audio_path = parsed.audio_path;
                        updated.video_path = parsed.video_path;
                        updated.txt_mtime = sf.mtime;
                        updated.broken_reason = parsed.broken_reason;
                        updated.status = SongStatus::Ok;
                        updated.missing_since = None;
                        updated.creator = parsed.creator;
                        updated.p1_name = parsed.p1_name;
                        updated.p2_name = parsed.p2_name;
                        updated.screen_color = parsed.screen_color;
                        updated.sort_title = Some(parsed.sort_title);
                        updated.sort_artist = Some(parsed.sort_artist);

                        batch.updates.push((updated.clone(), parsed.lyrics));

                        result.edited_in_place += 1;
                        result.actions.push(RescanAction::EditedInPlace {
                            id: updated.id.clone(),
                        });
                        active_records.push(updated);
                    }
                    Err(err) => {
                        tracing::warn!("Failed to parse edited file {}: {}", sf.path, err);
                    }
                }
            }
        } else {
            unhandled_scanned.push(sf);
        }
    }

    // 4. Process new files
    for sf in unhandled_scanned {
        let parsed = match parse_fn(&sf.path) {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("Failed to parse new file {}: {}", sf.path, e);
                continue;
            }
        };

        // Rule 3: Moved / renamed / re-downloaded (notes_fingerprint match with a vanished song)
        let moved_candidate_id = vanished_songs
            .values()
            .find(|v| v.notes_fingerprint == parsed.notes_fingerprint)
            .map(|v| v.id.clone());

        if let Some(id) = moved_candidate_id {
            let mut matched = vanished_songs.remove(&id).unwrap();
            let old_path = matched.txt_path.clone();

            matched.txt_path = sf.path.clone();
            matched.folder = sf.folder.clone();
            matched.txt_mtime = sf.mtime;
            matched.status = SongStatus::Ok;
            matched.missing_since = None;
            matched.meta_key = parsed.meta_key;
            matched.title = parsed.title;
            matched.artist = parsed.artist;
            matched.year = parsed.year;
            matched.genre = parsed.genre;
            matched.language = parsed.language;
            matched.edition = parsed.edition;
            matched.duration_ms = parsed.duration_ms;
            matched.parts = parsed.parts;
            matched.is_duet = parsed.is_duet;
            matched.has_video = parsed.has_video;
            matched.has_golden = parsed.has_golden;
            matched.has_vocals_stem = parsed.has_vocals_stem;
            matched.preview_start_ms = parsed.preview_start_ms;
            matched.cover_path = parsed.cover_path;
            matched.audio_path = parsed.audio_path;
            matched.video_path = parsed.video_path;
            matched.broken_reason = parsed.broken_reason;
            matched.creator = parsed.creator;
            matched.p1_name = parsed.p1_name;
            matched.p2_name = parsed.p2_name;
            matched.screen_color = parsed.screen_color;
            matched.sort_title = Some(parsed.sort_title);
            matched.sort_artist = Some(parsed.sort_artist);

            batch.updates.push((matched.clone(), parsed.lyrics));

            result.moved += 1;
            result.actions.push(RescanAction::Moved {
                id: matched.id.clone(),
                old_path,
                new_path: sf.path.clone(),
            });
            active_records.push(matched);
            continue;
        }

        // Rule 4: Moved and edited (path new, fingerprint new, exactly ONE vanished song with same meta_key)
        let matching_meta_ids: Vec<String> = vanished_songs
            .values()
            .filter(|v| v.meta_key == parsed.meta_key)
            .map(|v| v.id.clone())
            .collect();

        if matching_meta_ids.len() == 1 {
            let id = matching_meta_ids[0].clone();
            let mut matched = vanished_songs.remove(&id).unwrap();
            let old_path = matched.txt_path.clone();

            tracing::info!(
                "re-linked: vanished song {} matched to {} via meta_key {}",
                matched.id,
                sf.path,
                parsed.meta_key
            );

            matched.txt_path = sf.path.clone();
            matched.folder = sf.folder.clone();
            matched.notes_fingerprint = parsed.notes_fingerprint;
            matched.meta_key = parsed.meta_key;
            matched.txt_mtime = sf.mtime;
            matched.status = SongStatus::Ok;
            matched.missing_since = None;
            matched.title = parsed.title;
            matched.artist = parsed.artist;
            matched.year = parsed.year;
            matched.genre = parsed.genre;
            matched.language = parsed.language;
            matched.edition = parsed.edition;
            matched.duration_ms = parsed.duration_ms;
            matched.parts = parsed.parts;
            matched.is_duet = parsed.is_duet;
            matched.has_video = parsed.has_video;
            matched.has_golden = parsed.has_golden;
            matched.has_vocals_stem = parsed.has_vocals_stem;
            matched.preview_start_ms = parsed.preview_start_ms;
            matched.cover_path = parsed.cover_path;
            matched.audio_path = parsed.audio_path;
            matched.video_path = parsed.video_path;
            matched.broken_reason = parsed.broken_reason;
            matched.creator = parsed.creator;
            matched.p1_name = parsed.p1_name;
            matched.p2_name = parsed.p2_name;
            matched.screen_color = parsed.screen_color;
            matched.sort_title = Some(parsed.sort_title);
            matched.sort_artist = Some(parsed.sort_artist);

            batch.updates.push((matched.clone(), parsed.lyrics));

            result.relinked += 1;
            result.actions.push(RescanAction::Relinked {
                id: matched.id.clone(),
                old_path,
                new_path: sf.path.clone(),
            });
            active_records.push(matched);
            continue;
        }

        // Rule 5: Anything else -> New id (ambiguous cases are never merged)
        let new_id = Uuid::new_v4().to_string();
        let new_song = SongRecord {
            id: new_id.clone(),
            notes_fingerprint: parsed.notes_fingerprint,
            meta_key: parsed.meta_key,
            folder: sf.folder.clone(),
            txt_path: sf.path.clone(),
            title: parsed.title,
            artist: parsed.artist,
            year: parsed.year,
            genre: parsed.genre,
            language: parsed.language,
            edition: parsed.edition,
            duration_ms: parsed.duration_ms,
            parts: parsed.parts,
            is_duet: parsed.is_duet,
            has_video: parsed.has_video,
            has_golden: parsed.has_golden,
            has_vocals_stem: parsed.has_vocals_stem,
            preview_start_ms: parsed.preview_start_ms,
            cover_path: parsed.cover_path,
            audio_path: parsed.audio_path,
            video_path: parsed.video_path,
            txt_mtime: sf.mtime,
            added_at: now_timestamp,
            broken_reason: parsed.broken_reason,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: parsed.creator,
            p1_name: parsed.p1_name,
            p2_name: parsed.p2_name,
            screen_color: parsed.screen_color,
            sort_title: Some(parsed.sort_title),
            sort_artist: Some(parsed.sort_artist),
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };

        batch.inserts.push((new_song.clone(), parsed.lyrics));

        result.new_songs += 1;
        result.actions.push(RescanAction::New {
            id: new_id,
            path: sf.path.clone(),
        });
        active_records.push(new_song);
    }

    // 5. Rule 6: Duplicate copies resolution
    // Group active records by notes_fingerprint
    let mut groups: HashMap<String, Vec<SongRecord>> = HashMap::new();
    for rec in active_records {
        groups
            .entry(rec.notes_fingerprint.clone())
            .or_default()
            .push(rec);
    }

    for (_fp, mut group) in groups {
        if group.len() > 1 {
            // Sort so canonical comes first
            group.sort_by(|a, b| {
                if is_canonical_over(a, b) {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                }
            });

            let canonical = &group[0];
            if canonical.status == SongStatus::Duplicate || canonical.duplicate_of.is_some() {
                batch.duplicate_flags.push((canonical.id.clone(), None));
            }

            for dup in &group[1..] {
                if dup.status != SongStatus::Duplicate
                    || dup.duplicate_of.as_deref() != Some(&canonical.id)
                {
                    batch
                        .duplicate_flags
                        .push((dup.id.clone(), Some(canonical.id.clone())));

                    result.duplicates += 1;
                    result.actions.push(RescanAction::DuplicateFlagged {
                        id: dup.id.clone(),
                        duplicate_of: canonical.id.clone(),
                    });
                }
            }
        }
    }

    // 6. Vanished songs: mark missing or prune after 30 days
    for (_id, vanished) in vanished_songs {
        if vanished.status == SongStatus::Missing {
            let missing_since = vanished.missing_since.unwrap_or(now_timestamp);
            if now_timestamp - missing_since >= THIRTY_DAYS_SECONDS {
                // Prune
                batch.deletes.push(vanished.id.clone());
                result.pruned += 1;
                result.actions.push(RescanAction::PrunedMissing {
                    id: vanished.id.clone(),
                });
            }
        } else {
            // Mark missing
            batch
                .missing_updates
                .push((vanished.id.clone(), now_timestamp));
            result.missing += 1;
            result.actions.push(RescanAction::MarkedMissing {
                id: vanished.id.clone(),
            });
        }
    }

    if !batch.is_empty() {
        store.apply_rescan_batch(batch)?;
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(tags: &str) -> Song {
        let txt = format!(
            "#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#BPM:120\n#GAP:500\n{tags}: 0 4 60 la\n: 40 4 62 la\nE\n"
        );
        encore_core::ultrastar::parser::parse_from_str(&txt)
            .expect("parse")
            .0
    }

    #[test]
    fn test_preview_starts_where_the_most_happens() {
        // BPM 120 is 125 ms a beat (UltraStar counts quarter beats), after a 500 ms gap.
        // The medley start (the chorus) wins over #PREVIEW.
        assert_eq!(
            preview_start_ms(&song(
                "#PREVIEW:2\n#MEDLEYSTARTBEAT:24\n#MEDLEYENDBEAT:44\n"
            )),
            Some(3500.0)
        );
        // Without one, #PREVIEW (seconds).
        assert_eq!(preview_start_ms(&song("#PREVIEW:2\n")), Some(2000.0));
        // Neither: a lead-in before the first note, not before the song.
        assert_eq!(preview_start_ms(&song("")), Some(0.0));
    }

    fn dummy_parsed(title: &str, artist: &str, fp: &str) -> ParsedSongData {
        let meta_key = compute_meta_key(artist, title, None, 1);
        ParsedSongData {
            notes_fingerprint: fp.to_string(),
            meta_key,
            title: title.to_string(),
            artist: artist.to_string(),
            year: Some(2020),
            genre: Some("Pop".to_string()),
            language: Some("English".to_string()),
            edition: None,
            duration_ms: 180000.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/music/song.mp3".to_string(),
            video_path: None,
            broken_reason: None,
            lyrics: "la la la".to_string(),
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: compute_sort_key(title),
            sort_artist: compute_sort_key(artist),
        }
    }

    #[test]
    fn test_rescan_table_row_1_unchanged() {
        let store = Store::open_in_memory().unwrap();
        let s = SongRecord {
            id: "song-1".to_string(),
            notes_fingerprint: "fp1".to_string(),
            meta_key: "a|t||1".to_string(),
            folder: "/f".to_string(),
            txt_path: "/f/s1.txt".to_string(),
            title: "T".to_string(),
            artist: "A".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 100.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: Some(0.0),
            cover_path: None,
            audio_path: "/f/a.mp3".to_string(),
            video_path: None,
            txt_mtime: 500,
            added_at: 100,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: None,
            sort_artist: None,
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };
        store.insert_song(&s).unwrap();

        let scanned = vec![ScannedFileInfo {
            path: "/f/s1.txt".to_string(),
            folder: "/f".to_string(),
            mtime: 500,
        }];

        let mut parse_called = false;
        let res = execute_rescan(&store, &scanned, 1000, |_| {
            parse_called = true;
            panic!("Should not parse unchanged file!");
        })
        .unwrap();

        assert!(!parse_called);
        assert_eq!(res.unchanged, 1);
        let fetched = store.get_song("song-1").unwrap().unwrap();
        assert_eq!(fetched.id, "song-1");
    }

    #[test]
    fn test_rescan_table_row_2_edited_in_place() {
        let store = Store::open_in_memory().unwrap();
        let s = SongRecord {
            id: "song-1".to_string(),
            notes_fingerprint: "fp1".to_string(),
            meta_key: "a|t||1".to_string(),
            folder: "/f".to_string(),
            txt_path: "/f/s1.txt".to_string(),
            title: "Old Title".to_string(),
            artist: "A".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 100.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/f/a.mp3".to_string(),
            video_path: None,
            txt_mtime: 500,
            added_at: 100,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: None,
            sort_artist: None,
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };
        store.insert_song(&s).unwrap();

        let scanned = vec![ScannedFileInfo {
            path: "/f/s1.txt".to_string(),
            folder: "/f".to_string(),
            mtime: 600, // mtime changed!
        }];

        let res = execute_rescan(&store, &scanned, 1000, |_| {
            Ok(dummy_parsed("New Title", "A", "fp_new"))
        })
        .unwrap();

        assert_eq!(res.edited_in_place, 1);
        let fetched = store.get_song("song-1").unwrap().unwrap();
        assert_eq!(fetched.id, "song-1");
        assert_eq!(fetched.title, "New Title");
        assert_eq!(fetched.notes_fingerprint, "fp_new");
        assert_eq!(fetched.txt_mtime, 600);
    }

    #[test]
    fn test_rescan_table_row_3_moved_renamed_redownloaded() {
        let store = Store::open_in_memory().unwrap();
        let s = SongRecord {
            id: "song-1".to_string(),
            notes_fingerprint: "fp_identical".to_string(),
            meta_key: "a|t||1".to_string(),
            folder: "/old_folder".to_string(),
            txt_path: "/old_folder/old.txt".to_string(),
            title: "T".to_string(),
            artist: "A".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 100.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/old_folder/a.mp3".to_string(),
            video_path: None,
            txt_mtime: 500,
            added_at: 100,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: None,
            sort_artist: None,
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };
        store.insert_song(&s).unwrap();

        // File is scanned at a new path, and old path is gone!
        let scanned = vec![ScannedFileInfo {
            path: "/new_folder/new.txt".to_string(),
            folder: "/new_folder".to_string(),
            mtime: 700,
        }];

        let res = execute_rescan(&store, &scanned, 1000, |_| {
            Ok(dummy_parsed("T", "A", "fp_identical"))
        })
        .unwrap();

        assert_eq!(res.moved, 1);
        let fetched = store.get_song("song-1").unwrap().unwrap();
        assert_eq!(fetched.id, "song-1");
        assert_eq!(fetched.txt_path, "/new_folder/new.txt");
        assert_eq!(fetched.folder, "/new_folder");
        assert_eq!(fetched.status, SongStatus::Ok);
    }

    #[test]
    fn test_rescan_table_row_4_moved_and_edited_relinked() {
        let store = Store::open_in_memory().unwrap();
        let s = SongRecord {
            id: "song-1".to_string(),
            notes_fingerprint: "fp_old".to_string(),
            meta_key: "queen|bohemian rhapsody||1".to_string(),
            folder: "/old".to_string(),
            txt_path: "/old/song.txt".to_string(),
            title: "Bohemian Rhapsody".to_string(),
            artist: "Queen".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 100.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/old/a.mp3".to_string(),
            video_path: None,
            txt_mtime: 500,
            added_at: 100,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: None,
            sort_artist: None,
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };
        store.insert_song(&s).unwrap();

        // New path, new fingerprint, but same meta_key!
        let scanned = vec![ScannedFileInfo {
            path: "/new/bohemian.txt".to_string(),
            folder: "/new".to_string(),
            mtime: 800,
        }];

        let res = execute_rescan(&store, &scanned, 1000, |_| {
            Ok(dummy_parsed(
                "Bohemian Rhapsody",
                "Queen",
                "fp_new_different",
            ))
        })
        .unwrap();

        assert_eq!(res.relinked, 1);
        let fetched = store.get_song("song-1").unwrap().unwrap();
        assert_eq!(fetched.id, "song-1");
        assert_eq!(fetched.txt_path, "/new/bohemian.txt");
        assert_eq!(fetched.notes_fingerprint, "fp_new_different");
        assert_eq!(fetched.status, SongStatus::Ok);
    }

    #[test]
    fn test_rescan_table_row_4_ambiguous_never_merged() {
        let store = Store::open_in_memory().unwrap();
        // Two vanished songs with the same meta_key
        let s1 = SongRecord {
            id: "song-1".to_string(),
            notes_fingerprint: "fp_old1".to_string(),
            meta_key: "queen|bohemian rhapsody||1".to_string(),
            folder: "/f1".to_string(),
            txt_path: "/f1/song.txt".to_string(),
            title: "Bohemian Rhapsody".to_string(),
            artist: "Queen".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 100.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/f1/a.mp3".to_string(),
            video_path: None,
            txt_mtime: 500,
            added_at: 100,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: None,
            sort_artist: None,
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };
        let s2 = SongRecord {
            id: "song-2".to_string(),
            notes_fingerprint: "fp_old2".to_string(),
            meta_key: "queen|bohemian rhapsody||1".to_string(),
            folder: "/f2".to_string(),
            txt_path: "/f2/song.txt".to_string(),
            title: "Bohemian Rhapsody".to_string(),
            artist: "Queen".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 100.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/f2/a.mp3".to_string(),
            video_path: None,
            txt_mtime: 500,
            added_at: 101,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: None,
            sort_artist: None,
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };
        store.insert_song(&s1).unwrap();
        store.insert_song(&s2).unwrap();

        // New scanned file with same meta_key, new fingerprint.
        // Ambiguous! Must NOT merge into song-1 or song-2.
        let scanned = vec![ScannedFileInfo {
            path: "/f3/song.txt".to_string(),
            folder: "/f3".to_string(),
            mtime: 800,
        }];

        let res = execute_rescan(&store, &scanned, 1000, |_| {
            Ok(dummy_parsed("Bohemian Rhapsody", "Queen", "fp_brand_new"))
        })
        .unwrap();

        assert_eq!(res.relinked, 0);
        assert_eq!(res.new_songs, 1);
        assert_eq!(res.missing, 2); // s1 and s2 became missing
    }

    #[test]
    fn test_rescan_table_row_6_duplicate_copies() {
        let store = Store::open_in_memory().unwrap();

        // Two files scanned with the EXACT same fingerprint
        let scanned = vec![
            ScannedFileInfo {
                path: "/songs/short/song.txt".to_string(),
                folder: "/songs/short".to_string(),
                mtime: 100,
            },
            ScannedFileInfo {
                path: "/songs/much_longer_path/another_copy/song.txt".to_string(),
                folder: "/songs/much_longer_path/another_copy".to_string(),
                mtime: 100,
            },
        ];

        let res = execute_rescan(&store, &scanned, 1000, |_| {
            Ok(dummy_parsed("Duplicate Song", "Band", "fp_identical_both"))
        })
        .unwrap();

        assert_eq!(res.new_songs, 2);
        assert_eq!(res.duplicates, 1);

        let all = store.get_all_songs().unwrap();
        assert_eq!(all.len(), 2);

        let canonical = all.iter().find(|s| s.status == SongStatus::Ok).unwrap();
        let dup = all
            .iter()
            .find(|s| s.status == SongStatus::Duplicate)
            .unwrap();

        assert_eq!(canonical.txt_path, "/songs/short/song.txt");
        assert_eq!(
            dup.txt_path,
            "/songs/much_longer_path/another_copy/song.txt"
        );
        assert_eq!(dup.duplicate_of.as_deref(), Some(canonical.id.as_str()));
    }

    #[test]
    fn test_missing_songs_retention_and_30_day_prune() {
        let store = Store::open_in_memory().unwrap();

        let s = SongRecord {
            id: "song-missing".to_string(),
            notes_fingerprint: "fp1".to_string(),
            meta_key: "a|t||1".to_string(),
            folder: "/f".to_string(),
            txt_path: "/f/s.txt".to_string(),
            title: "T".to_string(),
            artist: "A".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 100.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/f/a.mp3".to_string(),
            video_path: None,
            txt_mtime: 500,
            added_at: 100,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: None,
            sort_artist: None,
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };
        store.insert_song(&s).unwrap();

        // 1. First rescan with empty scanned files: marks missing
        let t1 = 1_000_000;
        let res1 = execute_rescan(&store, &[], t1, |_| panic!("No files to parse")).unwrap();
        assert_eq!(res1.missing, 1);
        assert_eq!(res1.pruned, 0);

        let fetched = store.get_song("song-missing").unwrap().unwrap();
        assert_eq!(fetched.status, SongStatus::Missing);
        assert_eq!(fetched.missing_since, Some(t1));

        // 2. Rescan 10 days later: still missing, not pruned
        let t2 = t1 + 10 * 24 * 3600;
        let res2 = execute_rescan(&store, &[], t2, |_| panic!("No files to parse")).unwrap();
        assert_eq!(res2.missing, 0);
        assert_eq!(res2.pruned, 0);
        assert!(store.get_song("song-missing").unwrap().is_some());

        // 3. Rescan 31 days later: pruned!
        let t3 = t1 + 31 * 24 * 3600;
        let res3 = execute_rescan(&store, &[], t3, |_| panic!("No files to parse")).unwrap();
        assert_eq!(res3.pruned, 1);
        assert!(store.get_song("song-missing").unwrap().is_none());
    }

    #[test]
    fn test_rescan_cover_change_updates_screen_color() {
        let store = Store::open_in_memory().unwrap();
        let path = "/music/song.txt".to_string();

        let mut p1 = dummy_parsed("Song", "Artist", "fp1");
        p1.cover_path = Some("/music/cover1.png".to_string());
        p1.screen_color = Some("#ff0000".to_string());

        let sf1 = ScannedFileInfo {
            path: path.clone(),
            folder: "/music".to_string(),
            mtime: 1000,
        };

        execute_rescan(&store, &[sf1], 2000, |_| Ok(p1.clone())).unwrap();
        let song = store.get_all_songs().unwrap().into_iter().next().unwrap();
        assert_eq!(song.screen_color, Some("#ff0000".to_string()));
        assert_eq!(song.cover_path, Some("/music/cover1.png".to_string()));

        // Now cover changes and mtime updates
        let mut p2 = dummy_parsed("Song", "Artist", "fp1");
        p2.cover_path = Some("/music/cover2.png".to_string());
        p2.screen_color = Some("#0000ff".to_string());

        let sf2 = ScannedFileInfo {
            path: path.clone(),
            folder: "/music".to_string(),
            mtime: 1001,
        };

        execute_rescan(&store, &[sf2], 2000, |_| Ok(p2.clone())).unwrap();
        let song_updated = store.get_all_songs().unwrap().into_iter().next().unwrap();
        assert_eq!(song_updated.screen_color, Some("#0000ff".to_string()));
        assert_eq!(
            song_updated.cover_path,
            Some("/music/cover2.png".to_string())
        );
    }

    /// Two rescans at once (the startup scan and Rescan in Settings) used to both find the same file
    /// new and both add it: every new song was in the library twice.
    #[test]
    fn test_rescans_at_once_add_each_new_song_once() {
        let store = Store::open_in_memory().unwrap();
        let scanned: Vec<ScannedFileInfo> = (0..20)
            .map(|i| ScannedFileInfo {
                path: format!("/f/{i}/s.txt"),
                folder: format!("/f/{i}"),
                mtime: 500,
            })
            .collect();
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    barrier.wait();
                    execute_rescan(&store, &scanned, 1000, |path| {
                        // Parsing takes time, so the two scans overlap.
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        let mut p = dummy_parsed(path, "A", path);
                        p.audio_path = format!("{path}.mp3");
                        Ok(p)
                    })
                    .unwrap();
                });
            }
        });
        assert_eq!(store.get_all_songs().unwrap().len(), scanned.len());
    }
}
