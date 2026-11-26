use std::collections::{BTreeMap, HashSet};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::schema::SongRecord;
use crate::settings::StemsMode;
use crate::{Store, StoreError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct StemModelRecord {
    pub id: String,
    pub downloaded: bool,
    pub speed: Option<f64>,
    pub tested_on: Option<String>,
    /// Speed (x real time) measured for each run on option, keyed by provider name (`cpu`,
    /// `webgpu`, `coreml`). Empty when the model was never tested per option.
    #[serde(default)]
    pub provider_speeds: BTreeMap<String, f64>,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct StemLibraryCounts {
    /// Active songs that have a guide vocal (`has_vocals_stem != 0` or `stems_by IS NOT NULL`).
    pub with_vocals: u32,
    /// Total active songs in the library (`status = 'ok' AND duplicate_of IS NULL`).
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct SplitSongRecord {
    pub id: String,
    pub folder: String,
    pub txt_path: String,
    pub title: String,
    pub artist: String,
    pub stems_by: String,
    pub stems_bytes: u64,
    /// Vocal file the app wrote; `None` for songs split before migration 0009.
    pub stems_vocals_file: Option<String>,
    /// Instrumental file the app wrote; `None` when the app did not write one (own `#INSTRUMENTAL` kept).
    pub stems_instrumental_file: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PendingStemsSummary {
    pub count: u32,
    pub total_duration_ms: f64,
}

/// Settings key (value: Unix seconds, JSON number) for when vocal splitting was set up: a model
/// was chosen while none was in use. `PickedAndNew` counts only songs `song_sources`-added from
/// then on. Absent means no filter (no model has been chosen).
pub const STEMS_NEW_SINCE_KEY: &str = "stems_new_since";

/// Current time in Unix seconds, the unit of `song_sources.added_at`.
pub fn now_unix_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// Reads `stems_new_since` on an open connection; 0 when unset.
fn stems_new_since_on(conn: &rusqlite::Connection) -> rusqlite::Result<i64> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1;",
            params![STEMS_NEW_SINCE_KEY],
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw
        .and_then(|v| serde_json::from_str::<i64>(v.trim()).ok())
        .unwrap_or(0))
}

impl Store {
    // -------------------------------------------------------------------------
    // stem_models table
    // -------------------------------------------------------------------------

    pub fn get_stem_model(&self, id: &str) -> Result<Option<StemModelRecord>, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT id, downloaded, speed, tested_on, bytes, provider_speeds FROM stem_models WHERE id = ?1;",
            )?;
            let mut rows = stmt.query(params![id])?;
            if let Some(row) = rows.next()? {
                Ok(Some(row_to_stem_model(row)?))
            } else {
                Ok(None)
            }
        })
    }

    pub fn list_stem_models(&self) -> Result<Vec<StemModelRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, downloaded, speed, tested_on, bytes, provider_speeds FROM stem_models ORDER BY id ASC;",
            )?;
            let rows = stmt.query_map([], row_to_stem_model)?;
            let mut models = Vec::new();
            for model in rows {
                models.push(model?);
            }
            Ok(models)
        })
    }

    pub fn upsert_stem_model(&self, record: &StemModelRecord) -> Result<(), StoreError> {
        let record = record.clone();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO stem_models (id, downloaded, speed, tested_on, bytes, provider_speeds)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                     downloaded = excluded.downloaded,
                     speed = excluded.speed,
                     tested_on = excluded.tested_on,
                     bytes = excluded.bytes,
                     provider_speeds = excluded.provider_speeds;",
                params![
                    record.id,
                    if record.downloaded { 1i64 } else { 0i64 },
                    record.speed,
                    record.tested_on,
                    record.bytes as i64,
                    provider_speeds_json(&record.provider_speeds),
                ],
            )?;
            Ok(())
        })
    }

    pub fn set_stem_model_downloaded(
        &self,
        id: &str,
        downloaded: bool,
        bytes: u64,
    ) -> Result<(), StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO stem_models (id, downloaded, speed, tested_on, bytes)
                 VALUES (?1, ?2, NULL, NULL, ?3)
                 ON CONFLICT(id) DO UPDATE SET
                     downloaded = excluded.downloaded,
                     bytes = excluded.bytes;",
                params![id, if downloaded { 1i64 } else { 0i64 }, bytes as i64],
            )?;
            Ok(())
        })
    }

    /// Stores the speed of every run on option tested for a model. `speed` and `tested_on` are
    /// set to the `fastest` provider, which must be a key of `provider_speeds`.
    pub fn set_stem_model_speeds(
        &self,
        id: &str,
        provider_speeds: &BTreeMap<String, f64>,
        fastest: &str,
    ) -> Result<(), StoreError> {
        let speed = provider_speeds.get(fastest).copied();
        let id = id.to_string();
        let tested_on = fastest.to_string();
        let json = provider_speeds_json(provider_speeds);
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO stem_models (id, downloaded, speed, tested_on, bytes, provider_speeds)
                 VALUES (?1, 1, ?2, ?3, 0, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                     speed = excluded.speed,
                     tested_on = excluded.tested_on,
                     provider_speeds = excluded.provider_speeds;",
                params![id, speed, tested_on, json],
            )?;
            Ok(())
        })
    }

    pub fn set_stem_model_speed(
        &self,
        id: &str,
        speed: f64,
        tested_on: &str,
    ) -> Result<(), StoreError> {
        let id = id.to_string();
        let tested_on = tested_on.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO stem_models (id, downloaded, speed, tested_on, bytes)
                 VALUES (?1, 1, ?2, ?3, 0)
                 ON CONFLICT(id) DO UPDATE SET
                     speed = excluded.speed,
                     tested_on = excluded.tested_on;",
                params![id, speed, tested_on],
            )?;
            Ok(())
        })
    }

    pub fn delete_stem_model(&self, id: &str) -> Result<bool, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute("DELETE FROM stem_models WHERE id = ?1;", params![id])?;
            Ok(count > 0)
        })
    }

    // -------------------------------------------------------------------------
    // Per-song stems state
    // -------------------------------------------------------------------------

    /// Record that the app generated stems for a song using `model_id` (`stems_bytes` on disk).
    /// `vocals_file` and `instrumental_file` are the files the app wrote (`None` when the app left
    /// the song's own `#INSTRUMENTAL` in place).
    /// Refuses to mark a song whose `#VOCALS` did not come from the app (`has_vocals_stem = 1` with `stems_by IS NULL`).
    pub fn set_song_stems(
        &self,
        song_id: &str,
        model_id: &str,
        stems_bytes: u64,
        vocals_file: &str,
        instrumental_file: Option<&str>,
    ) -> Result<bool, StoreError> {
        let song_id = song_id.to_string();
        let model_id = model_id.to_string();
        let vocals_file = vocals_file.to_string();
        let instrumental_file = instrumental_file.map(str::to_string);
        self.with_conn(move |conn| {
            let count = conn.execute(
                "UPDATE songs
                 SET stems_by = ?2,
                     stems_bytes = ?3,
                     stems_skipped = 0,
                     has_vocals_stem = 1,
                     stems_vocals_file = ?4,
                     stems_instrumental_file = ?5
                 WHERE id = ?1
                   AND (has_vocals_stem = 0 OR stems_by IS NOT NULL);",
                params![
                    song_id,
                    model_id,
                    stems_bytes as i64,
                    vocals_file,
                    instrumental_file
                ],
            )?;
            Ok(count > 0)
        })
    }

    /// Clear app-generated stem records for a song.
    /// Never touches songs whose `#VOCALS` did not come from the app (`stems_by IS NULL`).
    pub fn clear_song_stems(&self, song_id: &str) -> Result<bool, StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute(
                "UPDATE songs
                 SET stems_by = NULL,
                     stems_bytes = 0,
                     has_vocals_stem = 0,
                     stems_vocals_file = NULL,
                     stems_instrumental_file = NULL
                 WHERE id = ?1
                   AND stems_by IS NOT NULL;",
                params![song_id],
            )?;
            Ok(count > 0)
        })
    }

    /// Mark or unmark a song as skipped because its folder is not writable.
    pub fn set_song_stems_skipped(&self, song_id: &str, skipped: bool) -> Result<bool, StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute(
                "UPDATE songs SET stems_skipped = ?2 WHERE id = ?1;",
                params![song_id, if skipped { 1i32 } else { 0i32 }],
            )?;
            Ok(count > 0)
        })
    }

    pub fn clear_all_stems_skipped(&self) -> Result<usize, StoreError> {
        self.with_conn(|conn| {
            let count = conn.execute(
                "UPDATE songs SET stems_skipped = 0 WHERE stems_skipped != 0;",
                [],
            )?;
            Ok(count)
        })
    }

    // -------------------------------------------------------------------------
    // Queue & library overview queries
    // -------------------------------------------------------------------------

    /// Next songs to split for `mode`, in priority order without the Get Ready song (held by the queue):
    /// - `Off`: none
    /// - `PickedAndNew`: songs added by Get Songs (`song_sources`), newest first
    /// - `All`: songs added by Get Songs first, then the rest of the library, newest first
    ///
    /// Never returns a song with its own `#VOCALS` (`has_vocals_stem != 0`), a skipped song
    /// (`stems_skipped != 0`), one already split (`stems_by IS NOT NULL`), or missing/duplicate/broken songs.
    pub fn next_songs_to_split(
        &self,
        mode: StemsMode,
        limit: u32,
    ) -> Result<Vec<SongRecord>, StoreError> {
        if mode == StemsMode::Off || limit == 0 {
            return Ok(Vec::new());
        }

        let target = limit as usize;
        self.with_conn(move |conn| {
            let mut results: Vec<SongRecord> = Vec::with_capacity(target.min(256));
            let mut seen: HashSet<String> = HashSet::with_capacity(target.min(256));
            // `PickedAndNew` only counts Get Songs songs added since vocal splitting was set up.
            let since = match mode {
                StemsMode::PickedAndNew => stems_new_since_on(conn)?,
                _ => i64::MIN,
            };

            // 1. Songs added by Get Songs (song_sources), newest source addition first.
            // Streaming from idx_song_sources_added_at avoids scanning or sorting the songs table.
            {
                let mut stmt = conn.prepare_cached(
                    "SELECT
                        s.id, s.notes_fingerprint, s.meta_key, s.folder, s.txt_path, s.title, s.artist,
                        s.year, s.genre, s.language, s.edition, s.duration_ms, s.parts, s.is_duet,
                        s.has_video, s.has_golden, s.has_vocals_stem, s.preview_start_ms,
                        s.cover_path, s.audio_path, s.video_path, s.txt_mtime, s.added_at,
                        s.broken_reason, s.status, s.missing_since, s.duplicate_of,
                        s.creator, s.p1_name, s.p2_name, s.screen_color, s.sort_title, s.sort_artist,
                        s.stems_by, s.stems_skipped, s.stems_bytes, s.stems_vocals_file, s.stems_instrumental_file
                    FROM song_sources ss
                    INNER JOIN songs s ON s.id = ss.song_id
                    WHERE s.status = 'ok'
                      AND s.duplicate_of IS NULL
                      AND s.broken_reason IS NULL
                      AND s.has_vocals_stem = 0
                      AND s.stems_by IS NULL
                      AND s.stems_skipped = 0
                      AND ss.added_at >= ?1
                    ORDER BY ss.added_at DESC, s.id ASC;",
                )?;
                let mut rows = stmt.query(params![since])?;
                while results.len() < target {
                    let Some(row) = rows.next()? else {
                        break;
                    };
                    let song = Store::row_to_song_record(row)?;
                    if seen.insert(song.id.clone()) {
                        results.push(song);
                    }
                }
            }

            // 2. For `All`, fill remaining slots from the rest of the library using partial index idx_songs_needs_stems.
            if mode == StemsMode::All && results.len() < target {
                let remaining = (target - results.len()) as i64;
                let mut stmt = conn.prepare_cached(
                    "SELECT
                        id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                        year, genre, language, edition, duration_ms, parts, is_duet,
                        has_video, has_golden, has_vocals_stem, preview_start_ms,
                        cover_path, audio_path, video_path, txt_mtime, added_at,
                        broken_reason, status, missing_since, duplicate_of,
                        creator, p1_name, p2_name, screen_color, sort_title, sort_artist,
                        stems_by, stems_skipped, stems_bytes, stems_vocals_file, stems_instrumental_file
                    FROM songs
                    WHERE status = 'ok'
                      AND duplicate_of IS NULL
                      AND broken_reason IS NULL
                      AND has_vocals_stem = 0
                      AND stems_by IS NULL
                      AND stems_skipped = 0
                      AND NOT EXISTS (SELECT 1 FROM song_sources ss WHERE ss.song_id = songs.id)
                    ORDER BY added_at DESC, id ASC
                    LIMIT ?1;",
                )?;
                let mut rows = stmt.query(params![remaining])?;
                while let Some(row) = rows.next()? {
                    let song = Store::row_to_song_record(row)?;
                    if seen.insert(song.id.clone()) {
                        results.push(song);
                    }
                }
            }

            Ok(results)
        })
    }

    /// True when `song_id` came from Get Songs at or after the `PickedAndNew` window started
    /// (`stems_new_since`). Older Get Songs downloads are not "new".
    pub fn is_new_get_songs_song(&self, song_id: &str) -> Result<bool, StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            let since = stems_new_since_on(conn)?;
            let found: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM song_sources ss WHERE ss.song_id = ?1 AND ss.added_at >= ?2);",
                params![song_id, since],
                |r| r.get(0),
            )?;
            Ok(found)
        })
    }

    /// The `stems_new_since` timestamp (Unix seconds), if vocal splitting was set up.
    pub fn stems_new_since(&self) -> Result<Option<i64>, StoreError> {
        self.with_conn(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT value FROM settings WHERE key = ?1;",
                    params![STEMS_NEW_SINCE_KEY],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(raw.and_then(|v| serde_json::from_str::<i64>(v.trim()).ok()))
        })
    }

    /// Records `timestamp` (Unix seconds) as the start of the `PickedAndNew` window.
    pub fn set_stems_new_since(&self, timestamp: i64) -> Result<(), StoreError> {
        self.set_setting(STEMS_NEW_SINCE_KEY, &timestamp.to_string())
    }

    /// Total count and summed duration of songs eligible for automatic splitting under `mode`.
    pub fn pending_stems_summary(
        &self,
        mode: StemsMode,
    ) -> Result<PendingStemsSummary, StoreError> {
        if mode == StemsMode::Off {
            return Ok(PendingStemsSummary {
                count: 0,
                total_duration_ms: 0.0,
            });
        }

        self.with_conn(move |conn| {
            let (count, total_duration_ms): (i64, f64) = match mode {
                StemsMode::Off => (0, 0.0),
                StemsMode::PickedAndNew => conn.query_row(
                    "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0.0)
                     FROM songs
                     WHERE status = 'ok'
                       AND duplicate_of IS NULL
                       AND broken_reason IS NULL
                       AND has_vocals_stem = 0
                       AND stems_by IS NULL
                       AND stems_skipped = 0
                       AND EXISTS (SELECT 1 FROM song_sources ss
                                   WHERE ss.song_id = songs.id AND ss.added_at >= ?1);",
                    params![stems_new_since_on(conn)?],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?,
                StemsMode::All => conn.query_row(
                    "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0.0)
                     FROM songs
                     WHERE status = 'ok'
                       AND duplicate_of IS NULL
                       AND broken_reason IS NULL
                       AND has_vocals_stem = 0
                       AND stems_by IS NULL
                       AND stems_skipped = 0;",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?,
            };

            Ok(PendingStemsSummary {
                count: count.max(0) as u32,
                total_duration_ms,
            })
        })
    }

    /// Count of active library songs with a guide vocal (own `#VOCALS` or app-generated) and total active songs.
    pub fn count_songs_with_vocals(&self) -> Result<StemLibraryCounts, StoreError> {
        self.with_conn(|conn| {
            let (total, with_vocals): (i64, i64) = conn.query_row(
                "SELECT
                    COUNT(*),
                    COALESCE(SUM(CASE WHEN has_vocals_stem != 0 OR stems_by IS NOT NULL THEN 1 ELSE 0 END), 0)
                 FROM songs
                 WHERE status = 'ok' AND duplicate_of IS NULL;",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            Ok(StemLibraryCounts {
                with_vocals: with_vocals.max(0) as u32,
                total: total.max(0) as u32,
            })
        })
    }

    /// Active songs split by a specific model, with their stored stem bytes.
    pub fn songs_split_by_model(&self, model_id: &str) -> Result<Vec<SplitSongRecord>, StoreError> {
        let model_id = model_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT id, folder, txt_path, title, artist, stems_by, stems_bytes, stems_vocals_file, stems_instrumental_file
                 FROM songs
                 WHERE stems_by = ?1
                   AND status = 'ok'
                   AND duplicate_of IS NULL
                 ORDER BY added_at DESC, id ASC;",
            )?;
            let rows = stmt.query_map(params![model_id], row_to_split_song)?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// All active songs split by the app (any model), with their stored stem bytes.
    pub fn songs_split_by_app(&self) -> Result<Vec<SplitSongRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT id, folder, txt_path, title, artist, stems_by, stems_bytes, stems_vocals_file, stems_instrumental_file
                 FROM songs
                 WHERE stems_by IS NOT NULL
                   AND status = 'ok'
                   AND duplicate_of IS NULL
                 ORDER BY added_at DESC, id ASC;",
            )?;
            let rows = stmt.query_map([], row_to_split_song)?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// Active songs split by any model other than `model_id`, with their stored stem bytes.
    pub fn songs_split_by_other_models(
        &self,
        model_id: &str,
    ) -> Result<Vec<SplitSongRecord>, StoreError> {
        let model_id = model_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT id, folder, txt_path, title, artist, stems_by, stems_bytes, stems_vocals_file, stems_instrumental_file
                 FROM songs
                 WHERE stems_by IS NOT NULL
                   AND stems_by != ?1
                   AND status = 'ok'
                   AND duplicate_of IS NULL
                 ORDER BY added_at DESC, id ASC;",
            )?;
            let rows = stmt.query_map(params![model_id], row_to_split_song)?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }
}

fn row_to_stem_model(row: &rusqlite::Row) -> rusqlite::Result<StemModelRecord> {
    let downloaded_int: i64 = row.get(1)?;
    let bytes_int: i64 = row.get(4)?;
    let provider_speeds_text: Option<String> = row.get(5)?;
    Ok(StemModelRecord {
        id: row.get(0)?,
        downloaded: downloaded_int != 0,
        speed: row.get(2)?,
        tested_on: row.get(3)?,
        provider_speeds: provider_speeds_text
            .as_deref()
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default(),
        bytes: bytes_int.max(0) as u64,
    })
}

fn provider_speeds_json(speeds: &BTreeMap<String, f64>) -> Option<String> {
    if speeds.is_empty() {
        None
    } else {
        serde_json::to_string(speeds).ok()
    }
}

fn row_to_split_song(row: &rusqlite::Row) -> rusqlite::Result<SplitSongRecord> {
    let bytes_int: i64 = row.get(6)?;
    Ok(SplitSongRecord {
        id: row.get(0)?,
        folder: row.get(1)?,
        txt_path: row.get(2)?,
        title: row.get(3)?,
        artist: row.get(4)?,
        stems_by: row.get(5)?,
        stems_bytes: bytes_int.max(0) as u64,
        stems_vocals_file: row.get(7)?,
        stems_instrumental_file: row.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use rusqlite::Connection;

    use super::*;
    use crate::identity::compute_meta_key;
    use crate::migrations::{get_user_version, MIGRATIONS};
    use crate::rescan::{execute_rescan, ParsedSongData, ScannedFileInfo};
    use crate::schema::SongStatus;
    use crate::settings::{SettingsPatch, StemsRunOn, StemsSpeed};

    fn make_song(id: &str, added_at: i64) -> SongRecord {
        SongRecord {
            id: id.to_string(),
            notes_fingerprint: format!("fp_{id}"),
            meta_key: format!("artist|title_{id}||1"),
            folder: format!("/songs/{id}"),
            txt_path: format!("/songs/{id}/notes.txt"),
            title: format!("Title {id}"),
            artist: "Artist".to_string(),
            year: Some(2020),
            genre: Some("Pop".to_string()),
            language: Some("English".to_string()),
            edition: None,
            duration_ms: 180_000.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: format!("/songs/{id}/song.mp3"),
            video_path: None,
            txt_mtime: 500,
            added_at,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: Some(format!("title {id}")),
            sort_artist: Some("artist".to_string()),
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        }
    }

    #[test]
    fn test_ac1_pre_migration_store_keeps_songs_and_defaults_six_settings() {
        let temp = tempfile::tempdir().unwrap();
        let db_path = temp.path().join("pre_v8.db");

        // Build a v7 database (everything before migration 0008_stems.sql)
        {
            let mut conn = Connection::open(&db_path).unwrap();
            for &(version, sql) in MIGRATIONS {
                if version <= 7 {
                    let tx = conn.transaction().unwrap();
                    tx.execute_batch(sql).unwrap();
                    tx.commit().unwrap();
                    conn.execute(&format!("PRAGMA user_version = {};", version), [])
                        .unwrap();
                }
            }
            assert_eq!(get_user_version(&conn).unwrap(), 7);

            // Seed two existing songs (one with its own #VOCALS, one without) and an existing setting
            conn.execute(
                "INSERT INTO settings (key, value) VALUES ('music_volume', '0.75');",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO songs (
                    id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                    duration_ms, parts, is_duet, has_video, has_golden, has_vocals_stem,
                    audio_path, txt_mtime, added_at, status
                ) VALUES
                    ('s-own', 'fp1', 'a|own||1', '/songs/own', '/songs/own/song.txt', 'Own', 'A', 180000.0, 1, 0, 0, 0, 1, '/songs/own/a.mp3', 100, 10, 'ok'),
                    ('s-plain', 'fp2', 'a|plain||1', '/songs/plain', '/songs/plain/song.txt', 'Plain', 'A', 200000.0, 1, 0, 0, 0, 0, '/songs/plain/a.mp3', 100, 20, 'ok');",
                [],
            )
            .unwrap();
        }

        // Open with Store::open -> runs migration 8
        let store = Store::open(&db_path).unwrap();

        // Both songs are preserved, with stems_by = None and stems_skipped = false
        let own = store.get_song("s-own").unwrap().expect("s-own preserved");
        assert!(own.has_vocals_stem);
        assert_eq!(own.stems_by, None);
        assert!(!own.stems_skipped);
        assert_eq!(own.stems_bytes, 0);

        let plain = store
            .get_song("s-plain")
            .unwrap()
            .expect("s-plain preserved");
        assert!(!plain.has_vocals_stem);
        assert_eq!(plain.stems_by, None);
        assert!(!plain.stems_skipped);

        // Existing setting preserved and all six stems settings are at their defaults
        let settings = store.get_settings().unwrap();
        assert!((settings.music_volume - 0.75).abs() < 1e-4);
        assert_eq!(settings.stems_model, None);
        assert_eq!(settings.stems_mode, StemsMode::PickedAndNew);
        assert!(!settings.stems_live);
        assert!(settings.stems_pause_on_battery);
        assert_eq!(settings.stems_run_on, StemsRunOn::Best);
        assert_eq!(settings.stems_speed, StemsSpeed::Balanced);
    }

    #[test]
    fn test_ac2_saving_stems_mode_all_persists_across_reopen() {
        let temp = tempfile::tempdir().unwrap();
        let db_path = temp.path().join("stems_settings.db");

        {
            let store = Store::open(&db_path).unwrap();
            let updated = store
                .update_settings(&SettingsPatch {
                    stems_model: Some(Some("scnet".to_string())),
                    stems_mode: Some(StemsMode::All),
                    stems_live: Some(true),
                    stems_pause_on_battery: Some(false),
                    stems_run_on: Some(StemsRunOn::GraphicsCard),
                    stems_speed: Some(StemsSpeed::Fast),
                    ..Default::default()
                })
                .unwrap();
            assert_eq!(updated.stems_model.as_deref(), Some("scnet"));
            assert_eq!(updated.stems_mode, StemsMode::All);
            assert!(updated.stems_live);
            assert!(!updated.stems_pause_on_battery);
            assert_eq!(updated.stems_run_on, StemsRunOn::GraphicsCard);
            assert_eq!(updated.stems_speed, StemsSpeed::Fast);
        }

        // Reopen store and verify all persisted values
        {
            let store = Store::open(&db_path).unwrap();
            let loaded = store.get_settings().unwrap();
            assert_eq!(loaded.stems_model.as_deref(), Some("scnet"));
            assert_eq!(loaded.stems_mode, StemsMode::All);
            assert!(loaded.stems_live);
            assert!(!loaded.stems_pause_on_battery);
            assert_eq!(loaded.stems_run_on, StemsRunOn::GraphicsCard);
            assert_eq!(loaded.stems_speed, StemsSpeed::Fast);

            // Clearing stems_model via Some(None) persists as None
            let cleared = store
                .update_settings(&SettingsPatch {
                    stems_model: Some(None),
                    ..Default::default()
                })
                .unwrap();
            assert_eq!(cleared.stems_model, None);
        }

        {
            let store = Store::open(&db_path).unwrap();
            let loaded = store.get_settings().unwrap();
            assert_eq!(loaded.stems_model, None);
            assert_eq!(loaded.stems_mode, StemsMode::All);
        }
    }

    #[test]
    fn test_ac3_ten_thousand_songs_next_50_under_50ms_and_excludes_invalid() {
        let store = Store::open_in_memory().unwrap();

        // Bulk-insert 10,000 songs in a single transaction
        store
            .with_conn(|conn| {
                let tx = conn.transaction()?;
                {
                    let mut stmt = tx.prepare(
                        "INSERT INTO songs (
                            id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                            duration_ms, parts, is_duet, has_video, has_golden, has_vocals_stem,
                            audio_path, txt_mtime, added_at, broken_reason, status,
                            stems_by, stems_skipped, stems_bytes
                        ) VALUES (
                            ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                            180000.0, 1, 0, 0, 0, ?8,
                            ?9, 100, ?10, NULL, 'ok',
                            ?11, ?12, ?13
                        );",
                    )?;
                    let mut src_stmt = tx.prepare(
                        "INSERT INTO song_sources (source_id, result_id, song_id, added_at)
                         VALUES ('usdb', ?1, ?2, ?3);",
                    )?;

                    for i in 0..10_000usize {
                        let id = format!("song-{i:05}");
                        let fp = format!("fp-{i:05}");
                        let mk = format!("a|t-{i:05}||1");
                        let folder = format!("/lib/{id}");
                        let txt = format!("/lib/{id}/notes.txt");
                        let title = format!("Song {i:05}");
                        let audio = format!("/lib/{id}/song.mp3");

                        // Partition into:
                        // - 0..2500: own #VOCALS (has_vocals_stem = 1, stems_by = NULL)
                        // - 2500..5000: already split by app (has_vocals_stem = 1, stems_by = 'scnet')
                        // - 5000..7500: skipped (stems_skipped = 1)
                        // - 7500..10000: eligible (2,500 songs), with 10 of them from Get Songs
                        let (has_vocals, stems_by, skipped, bytes): (i32, Option<&str>, i32, i64) =
                            if i < 2500 {
                                (1, None, 0, 0)
                            } else if i < 5000 {
                                (1, Some("scnet"), 0, 4_000_000)
                            } else if i < 7500 {
                                (0, None, 1, 0)
                            } else {
                                (0, None, 0, 0)
                            };

                        stmt.execute(params![
                            id, fp, mk, folder, txt, title, "Artist", has_vocals, audio, i as i64,
                            stems_by, skipped, bytes
                        ])?;

                        // Mark 10 eligible songs and 5 ineligible songs as added by Get Songs
                        if (7500..7510).contains(&i) || (0..5).contains(&i) {
                            src_stmt.execute(params![
                                format!("res-{i}"),
                                id,
                                100_000 + i as i64
                            ])?;
                        }
                    }
                }
                tx.commit()?;
                Ok(())
            })
            .unwrap();

        // Off mode returns nothing
        assert!(store
            .next_songs_to_split(StemsMode::Off, 50)
            .unwrap()
            .is_empty());

        // PickedAndNew returns only the 10 eligible Get Songs additions, newest first
        let picked = store
            .next_songs_to_split(StemsMode::PickedAndNew, 50)
            .unwrap();
        assert_eq!(picked.len(), 10);
        assert_eq!(picked[0].id, "song-07509");
        assert_eq!(picked[9].id, "song-07500");

        // All mode: next 50 in under 50 ms
        let start = Instant::now();
        let next_50 = store.next_songs_to_split(StemsMode::All, 50).unwrap();
        let elapsed = start.elapsed();

        assert_eq!(next_50.len(), 50);
        assert!(
            elapsed.as_millis() < 50,
            "next_songs_to_split(All, 50) took {:?}, expected < 50 ms",
            elapsed
        );

        // First 10 must be Get Songs additions (newest first), then the rest of the library (newest first)
        assert_eq!(next_50[0].id, "song-07509");
        assert_eq!(next_50[9].id, "song-07500");
        assert_eq!(next_50[10].id, "song-09999");
        assert_eq!(next_50[49].id, "song-09960");

        // Verify none of the returned songs has own #VOCALS, is skipped, or is already split
        for s in &next_50 {
            assert!(!s.has_vocals_stem, "returned song with #VOCALS: {}", s.id);
            assert!(!s.stems_skipped, "returned skipped song: {}", s.id);
            assert!(
                s.stems_by.is_none(),
                "returned already-split song: {}",
                s.id
            );
        }

        // Verify counts across all 10,000 songs
        let counts = store.count_songs_with_vocals().unwrap();
        assert_eq!(counts.total, 10_000);
        assert_eq!(counts.with_vocals, 5_000);

        let pending_all = store.pending_stems_summary(StemsMode::All).unwrap();
        assert_eq!(pending_all.count, 2_500);
        let pending_picked = store
            .pending_stems_summary(StemsMode::PickedAndNew)
            .unwrap();
        assert_eq!(pending_picked.count, 10);
    }

    #[test]
    fn test_stem_file_names_round_trip_through_store() {
        let store = Store::open_in_memory().unwrap();
        store.insert_song(&make_song("both", 100)).unwrap();
        store.insert_song(&make_song("own-inst", 200)).unwrap();

        assert!(store
            .set_song_stems(
                "both",
                "scnet",
                1_000,
                "vocals.ogg",
                Some("instrumental.ogg")
            )
            .unwrap());
        assert!(store
            .set_song_stems("own-inst", "scnet", 500, "vocals.ogg", None)
            .unwrap());

        let both = store.get_song("both").unwrap().unwrap();
        assert_eq!(both.stems_vocals_file.as_deref(), Some("vocals.ogg"));
        assert_eq!(
            both.stems_instrumental_file.as_deref(),
            Some("instrumental.ogg")
        );
        let own_inst = store.get_song("own-inst").unwrap().unwrap();
        assert_eq!(own_inst.stems_vocals_file.as_deref(), Some("vocals.ogg"));
        assert_eq!(own_inst.stems_instrumental_file, None);

        let split = store.songs_split_by_model("scnet").unwrap();
        let split_own = split.iter().find(|s| s.id == "own-inst").unwrap();
        assert_eq!(split_own.stems_instrumental_file, None);
        assert_eq!(split_own.stems_vocals_file.as_deref(), Some("vocals.ogg"));

        assert!(store.clear_song_stems("both").unwrap());
        let cleared = store.get_song("both").unwrap().unwrap();
        assert_eq!(cleared.stems_vocals_file, None);
        assert_eq!(cleared.stems_instrumental_file, None);
    }

    #[test]
    fn test_ac4_rescan_keeps_stems_by_and_own_vocals_never_gets_stems_by() {
        let store = Store::open_in_memory().unwrap();

        let split_song = make_song("split-1", 100);
        store.insert_song(&split_song).unwrap();
        assert!(store
            .set_song_stems(
                "split-1",
                "duality-karaoke",
                8_500_000,
                "vocals.ogg",
                Some("instrumental.ogg")
            )
            .unwrap());

        let mut skipped_song = make_song("skipped-1", 200);
        skipped_song.folder = "/ro/skipped-1".to_string();
        skipped_song.txt_path = "/ro/skipped-1/notes.txt".to_string();
        store.insert_song(&skipped_song).unwrap();
        assert!(store.set_song_stems_skipped("skipped-1", true).unwrap());

        // Rescan:
        // 1. split-1 edited in place (mtime changed, #VOCALS present)
        // 2. skipped-1 moved to a new path (same fingerprint)
        // 3. own-vocals is a brand new song that already ships with its own #VOCALS
        let scanned = vec![
            ScannedFileInfo {
                path: "/songs/split-1/notes.txt".to_string(),
                folder: "/songs/split-1".to_string(),
                mtime: 999,
            },
            ScannedFileInfo {
                path: "/ro/skipped-1-moved/notes.txt".to_string(),
                folder: "/ro/skipped-1-moved".to_string(),
                mtime: 600,
            },
            ScannedFileInfo {
                path: "/songs/own/notes.txt".to_string(),
                folder: "/songs/own".to_string(),
                mtime: 700,
            },
        ];

        execute_rescan(&store, &scanned, 2000, |path| {
            let (title, fp, has_vocals) = if path.contains("split-1") {
                ("Updated Split Song", "fp_split-1", true)
            } else if path.contains("skipped-1") {
                ("Title skipped-1", "fp_skipped-1", false)
            } else {
                ("Song With Own Vocals", "fp_own", true)
            };
            Ok(ParsedSongData {
                notes_fingerprint: fp.to_string(),
                meta_key: compute_meta_key("Artist", title, None, 1),
                title: title.to_string(),
                artist: "Artist".to_string(),
                year: Some(2024),
                genre: None,
                language: None,
                edition: None,
                duration_ms: 190_000.0,
                parts: 1,
                is_duet: false,
                has_video: false,
                has_golden: false,
                has_vocals_stem: has_vocals,
                preview_start_ms: None,
                cover_path: None,
                audio_path: format!("{path}.mp3"),
                video_path: None,
                broken_reason: None,
                lyrics: "hello world".to_string(),
                creator: None,
                p1_name: None,
                p2_name: None,
                screen_color: None,
                sort_title: title.to_lowercase(),
                sort_artist: "artist".to_string(),
            })
        })
        .unwrap();

        // Rescanned split song keeps stems_by and stems_bytes
        let fetched_split = store.get_song("split-1").unwrap().unwrap();
        assert_eq!(fetched_split.title, "Updated Split Song");
        assert!(fetched_split.has_vocals_stem);
        assert_eq!(fetched_split.stems_by.as_deref(), Some("duality-karaoke"));
        assert_eq!(fetched_split.stems_bytes, 8_500_000);

        // Moved skipped song keeps stems_skipped
        let fetched_skipped = store.get_song("skipped-1").unwrap().unwrap();
        assert!(fetched_skipped.stems_skipped);

        // Song whose #VOCALS the app didn't write never gets stems_by
        let fetched_own = store
            .get_song_by_path("/songs/own/notes.txt")
            .unwrap()
            .unwrap();
        assert!(fetched_own.has_vocals_stem);
        assert_eq!(fetched_own.stems_by, None);
        assert!(!store
            .set_song_stems(
                &fetched_own.id,
                "scnet",
                1_000_000,
                "vocals.ogg",
                Some("instrumental.ogg")
            )
            .unwrap());
        let fetched_own_after = store.get_song(&fetched_own.id).unwrap().unwrap();
        assert_eq!(fetched_own_after.stems_by, None);
    }

    #[test]
    fn test_stem_models_crud_and_songs_split_by_model() {
        let store = Store::open_in_memory().unwrap();

        assert!(store.list_stem_models().unwrap().is_empty());

        let scnet = StemModelRecord {
            id: "scnet".to_string(),
            downloaded: true,
            speed: Some(2.4),
            tested_on: Some("processor".to_string()),
            provider_speeds: BTreeMap::from([("cpu".to_string(), 2.4)]),
            bytes: 13_400_000,
        };
        store.upsert_stem_model(&scnet).unwrap();
        assert_eq!(store.get_stem_model("scnet").unwrap(), Some(scnet.clone()));

        store
            .set_stem_model_downloaded("duality-karaoke", true, 242_000_000)
            .unwrap();
        store
            .set_stem_model_speed("duality-karaoke", 1.15, "graphics_card")
            .unwrap();
        let dk = store.get_stem_model("duality-karaoke").unwrap().unwrap();
        assert!(dk.downloaded);
        assert_eq!(dk.bytes, 242_000_000);
        assert_eq!(dk.speed, Some(1.15));
        assert_eq!(dk.tested_on.as_deref(), Some("graphics_card"));

        assert_eq!(store.list_stem_models().unwrap().len(), 2);
        assert!(store.delete_stem_model("scnet").unwrap());
        assert_eq!(store.get_stem_model("scnet").unwrap(), None);

        // Songs split by model and clear_song_stems safety
        let s1 = make_song("s1", 10);
        let s2 = make_song("s2", 20);
        let mut s3 = make_song("s3", 30);
        s3.has_vocals_stem = true; // came with its own #VOCALS
        store.insert_song(&s1).unwrap();
        store.insert_song(&s2).unwrap();
        store.insert_song(&s3).unwrap();

        assert!(store
            .set_song_stems(
                "s1",
                "scnet",
                5_100_000,
                "vocals.ogg",
                Some("instrumental.ogg")
            )
            .unwrap());
        assert!(store
            .set_song_stems(
                "s2",
                "duality-karaoke",
                6_200_000,
                "vocals.ogg",
                Some("instrumental.ogg")
            )
            .unwrap());

        let by_scnet = store.songs_split_by_model("scnet").unwrap();
        assert_eq!(by_scnet.len(), 1);
        assert_eq!(by_scnet[0].id, "s1");
        assert_eq!(by_scnet[0].stems_bytes, 5_100_000);

        let by_other = store
            .songs_split_by_other_models("duality-karaoke")
            .unwrap();
        assert_eq!(by_other.len(), 1);
        assert_eq!(by_other[0].id, "s1");

        let by_app = store.songs_split_by_app().unwrap();
        assert_eq!(by_app.len(), 2);
        let total_bytes: u64 = by_app.iter().map(|s| s.stems_bytes).sum();
        assert_eq!(total_bytes, 11_300_000);

        // clear_song_stems never clears a song with its own #VOCALS
        assert!(!store.clear_song_stems("s3").unwrap());
        assert!(store.get_song("s3").unwrap().unwrap().has_vocals_stem);

        // clear_song_stems clears an app-split song
        assert!(store.clear_song_stems("s1").unwrap());
        let s1_after = store.get_song("s1").unwrap().unwrap();
        assert_eq!(s1_after.stems_by, None);
        assert_eq!(s1_after.stems_bytes, 0);
        assert!(!s1_after.has_vocals_stem);
    }

    /// `PickedAndNew` counts only Get Songs songs added after vocal splitting
    /// was set up (`stems_new_since`); `All` keeps every Get Songs song.
    #[test]
    fn test_picked_and_new_skips_get_songs_downloads_from_before_vocal_splitting() {
        let store = Store::open_in_memory().unwrap();
        for id in ["old-download", "new-download", "library-song"] {
            store.insert_song(&make_song(id, 10)).unwrap();
        }
        // Downloaded long before vocal splitting existed.
        store
            .add_song_source("usdb", "old", "old-download", 1_000)
            .unwrap();
        // Model chosen at t = 5_000 (stamped by the settings update, no model in use before).
        store
            .update_settings(&SettingsPatch {
                stems_model: Some(Some("scnet".to_string())),
                ..Default::default()
            })
            .unwrap();
        let since = store.stems_new_since().unwrap().expect("window started");
        assert!(since > 1_000);
        // Downloaded after the model was chosen.
        store
            .add_song_source("usdb", "new", "new-download", since + 60)
            .unwrap();

        let picked = store
            .next_songs_to_split(StemsMode::PickedAndNew, 50)
            .unwrap();
        let ids: Vec<&str> = picked.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["new-download"],
            "old Get Songs download must not be picked"
        );
        assert!(store.is_new_get_songs_song("new-download").unwrap());
        assert!(!store.is_new_get_songs_song("old-download").unwrap());

        let pending = store
            .pending_stems_summary(StemsMode::PickedAndNew)
            .unwrap();
        assert_eq!(pending.count, 1);

        let all = store.next_songs_to_split(StemsMode::All, 50).unwrap();
        let mut all_ids: Vec<String> = all.iter().map(|s| s.id.clone()).collect();
        all_ids.sort();
        assert_eq!(
            all_ids,
            vec!["library-song", "new-download", "old-download"],
            "All songs keeps every Get Songs song and the rest of the library"
        );
        assert_eq!(
            store.pending_stems_summary(StemsMode::All).unwrap().count,
            3
        );
    }

    #[test]
    fn test_stems_new_since_is_set_once_when_the_first_model_is_chosen() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.stems_new_since().unwrap(), None);
        store
            .update_settings(&SettingsPatch {
                stems_model: Some(Some("scnet".to_string())),
                ..Default::default()
            })
            .unwrap();
        let first = store.stems_new_since().unwrap().expect("stamped");
        // Switching between models does not restart the window.
        store
            .update_settings(&SettingsPatch {
                stems_model: Some(Some("duality".to_string())),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(store.stems_new_since().unwrap(), Some(first));
        // Settings written as a whole keep the key too.
        let settings = store.get_settings().unwrap();
        store.set_settings(&settings).unwrap();
        assert_eq!(store.stems_new_since().unwrap(), Some(first));
    }

    #[test]
    fn test_provider_speeds_round_trip_and_fastest_is_the_headline_speed() {
        let store = Store::open_in_memory().unwrap();
        let speeds = BTreeMap::from([("cpu".to_string(), 1.0), ("webgpu".to_string(), 2.5)]);
        store
            .set_stem_model_speeds("scnet", &speeds, "webgpu")
            .unwrap();

        let rec = store.get_stem_model("scnet").unwrap().unwrap();
        assert_eq!(rec.provider_speeds, speeds);
        assert_eq!(rec.speed, Some(2.5));
        assert_eq!(rec.tested_on.as_deref(), Some("webgpu"));
        assert_eq!(store.list_stem_models().unwrap()[0].provider_speeds, speeds);

        // A later upsert keeps the map; an empty map is stored as NULL and reads back empty.
        let mut updated = rec.clone();
        updated.provider_speeds.insert("coreml".to_string(), 3.0);
        store.upsert_stem_model(&updated).unwrap();
        assert_eq!(
            store
                .get_stem_model("scnet")
                .unwrap()
                .unwrap()
                .provider_speeds
                .len(),
            3
        );
        store.set_stem_model_downloaded("plain", true, 1).unwrap();
        assert!(store
            .get_stem_model("plain")
            .unwrap()
            .unwrap()
            .provider_speeds
            .is_empty());
    }
}
