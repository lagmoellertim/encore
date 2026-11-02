use crate::migrations::run_migrations;
use crate::schema::{
    FavoriteRecord, LibraryFolderRecord, MicRecord, ScoreRecord, SongPrefsRecord, SongRecord,
    SongStatus,
};
use crate::settings::{Settings, SettingsPatch};
use crate::StoreError;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread;

type BoxOp = Box<dyn FnOnce(&mut Connection) + Send + 'static>;

enum StoreCommand {
    Execute(BoxOp),
    Shutdown,
}

struct StoreInner {
    sender: SyncSender<StoreCommand>,
    join_handle: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Drop for StoreInner {
    fn drop(&mut self) {
        let _ = self.sender.send(StoreCommand::Shutdown);
        if let Ok(mut lock) = self.join_handle.lock() {
            if let Some(handle) = lock.take() {
                let _ = handle.join();
            }
        }
    }
}

#[derive(Clone)]
pub struct Store {
    inner: Arc<StoreInner>,
}

impl Store {
    /// Open SQLite store at a given path. Creates file and directories if necessary,
    /// configures WAL mode, foreign keys, and runs pending migrations.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, StoreError> {
        let path_buf = path.as_ref().to_path_buf();
        if let Some(parent) = path_buf.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        Self::init_with_connection_factory(move || {
            let mut conn = Connection::open(&path_buf)?;
            Self::configure_connection(&mut conn)?;
            run_migrations(&mut conn)?;
            Ok(conn)
        })
    }

    /// Open an in-memory SQLite store, primarily for testing.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init_with_connection_factory(|| {
            let mut conn = Connection::open_in_memory()?;
            Self::configure_connection(&mut conn)?;
            run_migrations(&mut conn)?;
            Ok(conn)
        })
    }

    fn configure_connection(conn: &mut Connection) -> Result<(), StoreError> {
        // WAL mode: concurrent readers + single writer
        let _mode: String = conn.query_row("PRAGMA journal_mode = WAL;", [], |r| r.get(0))?;
        conn.execute("PRAGMA synchronous = NORMAL;", [])?;
        conn.execute("PRAGMA foreign_keys = ON;", [])?;
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;
        Ok(())
    }

    fn init_with_connection_factory<F>(factory: F) -> Result<Self, StoreError>
    where
        F: FnOnce() -> Result<Connection, StoreError> + Send + 'static,
    {
        let (init_tx, init_rx) = sync_channel::<Result<(), StoreError>>(1);
        let (cmd_tx, cmd_rx) = sync_channel::<StoreCommand>(256);

        let handle = thread::Builder::new()
            .name("karaoke-store-worker".to_string())
            .spawn(move || {
                let conn_res = factory();
                let conn = match conn_res {
                    Ok(c) => {
                        let _ = init_tx.send(Ok(()));
                        c
                    }
                    Err(e) => {
                        let _ = init_tx.send(Err(e));
                        return;
                    }
                };

                let conn_mutex = Mutex::new(conn);

                while let Ok(cmd) = cmd_rx.recv() {
                    match cmd {
                        StoreCommand::Execute(op) => {
                            if let Ok(mut guard) = conn_mutex.lock() {
                                op(&mut guard);
                            }
                        }
                        StoreCommand::Shutdown => break,
                    }
                }
            })
            .map_err(|e| StoreError::ThreadSpawn(e.to_string()))?;

        init_rx
            .recv()
            .map_err(|_| StoreError::ThreadSpawn("Store worker failed to initialize".to_string()))??;

        Ok(Self {
            inner: Arc::new(StoreInner {
                sender: cmd_tx,
                join_handle: Mutex::new(Some(handle)),
            }),
        })
    }

    /// Run a closure on the dedicated SQLite connection thread.
    pub fn with_conn<F, R>(&self, f: F) -> Result<R, StoreError>
    where
        F: FnOnce(&mut Connection) -> Result<R, StoreError> + Send + 'static,
        R: Send + 'static,
    {
        let (tx, rx) = sync_channel(1);
        let op: BoxOp = Box::new(move |conn| {
            let res = f(conn);
            let _ = tx.send(res);
        });

        self.inner
            .sender
            .send(StoreCommand::Execute(op))
            .map_err(|_| StoreError::ChannelClosed)?;

        rx.recv().map_err(|_| StoreError::ChannelClosed)?
    }

    // -------------------------------------------------------------------------
    // Settings Table
    // -------------------------------------------------------------------------

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        let key = key.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1;")?;
            let mut rows = stmt.query(params![key])?;
            if let Some(row) = rows.next()? {
                let val: String = row.get(0)?;
                Ok(Some(val))
            } else {
                Ok(None)
            }
        })
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        let key = key.to_string();
        let value = value.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
                params![key, value],
            )?;
            Ok(())
        })
    }

    pub fn delete_setting(&self, key: &str) -> Result<bool, StoreError> {
        let key = key.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute("DELETE FROM settings WHERE key = ?1;", params![key])?;
            Ok(count > 0)
        })
    }

    pub fn get_settings(&self) -> Result<Settings, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT key, value FROM settings;")?;
            let mut rows = stmt.query([])?;
            let mut map = serde_json::Map::new();
            while let Some(row) = rows.next()? {
                let key: String = row.get(0)?;
                let raw_val: String = row.get(1)?;
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw_val) {
                    map.insert(key, parsed);
                }
            }
            let settings: Settings = serde_json::from_value(serde_json::Value::Object(map))
                .unwrap_or_default();
            Ok(settings)
        })
    }

    pub fn update_settings(&self, patch: &SettingsPatch) -> Result<Settings, StoreError> {
        let patch = patch.clone();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare("SELECT key, value FROM settings;")?;
            let mut rows = stmt.query([])?;
            let mut map = serde_json::Map::new();
            while let Some(row) = rows.next()? {
                let key: String = row.get(0)?;
                let raw_val: String = row.get(1)?;
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw_val) {
                    map.insert(key, parsed);
                }
            }
            let mut current: Settings = serde_json::from_value(serde_json::Value::Object(map))
                .unwrap_or_default();
            current.apply_patch(patch);

            let tx = conn.unchecked_transaction()?;
            {
                let mut upsert = tx.prepare(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
                )?;
                if let serde_json::Value::Object(obj) = serde_json::to_value(&current).unwrap_or_default() {
                    for (k, v) in obj {
                        let json_str = serde_json::to_string(&v).unwrap_or_default();
                        upsert.execute(params![k, json_str])?;
                    }
                }
            }
            tx.commit()?;
            Ok(current)
        })
    }

    pub fn set_settings(&self, settings: &Settings) -> Result<(), StoreError> {
        let settings = settings.clone();
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            {
                let mut upsert = tx.prepare(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
                )?;
                if let serde_json::Value::Object(obj) = serde_json::to_value(&settings).unwrap_or_default() {
                    for (k, v) in obj {
                        let json_str = serde_json::to_string(&v).unwrap_or_default();
                        upsert.execute(params![k, json_str])?;
                    }
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    // -------------------------------------------------------------------------
    // Library Folders Table
    // -------------------------------------------------------------------------

    pub fn add_library_folder(&self, path: &str, added_at: i64) -> Result<(), StoreError> {
        let path = path.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO library_folders (path, added_at) VALUES (?1, ?2)
                 ON CONFLICT(path) DO NOTHING;",
                params![path, added_at],
            )?;
            Ok(())
        })
    }

    pub fn remove_library_folder(&self, path: &str) -> Result<bool, StoreError> {
        let path = path.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute("DELETE FROM library_folders WHERE path = ?1;", params![path])?;
            Ok(count > 0)
        })
    }

    pub fn get_library_folders(&self) -> Result<Vec<LibraryFolderRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT path, added_at FROM library_folders ORDER BY added_at ASC;")?;
            let rows = stmt.query_map([], |row| {
                Ok(LibraryFolderRecord {
                    path: row.get(0)?,
                    added_at: row.get(1)?,
                })
            })?;
            let mut folders = Vec::new();
            for folder in rows {
                folders.push(folder?);
            }
            Ok(folders)
        })
    }

    // -------------------------------------------------------------------------
    // Songs Table
    // -------------------------------------------------------------------------

    pub fn insert_song(&self, song: &SongRecord) -> Result<(), StoreError> {
        let song = song.clone();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO songs (
                    id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                    year, genre, language, edition, duration_ms, parts, is_duet,
                    has_video, has_golden, has_vocals_stem, preview_start_ms,
                    cover_path, audio_path, video_path, txt_mtime, added_at,
                    broken_reason, status, missing_since, duplicate_of
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                    ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                    ?15, ?16, ?17, ?18,
                    ?19, ?20, ?21, ?22, ?23,
                    ?24, ?25, ?26, ?27
                );",
                params![
                    song.id,
                    song.notes_fingerprint,
                    song.meta_key,
                    song.folder,
                    song.txt_path,
                    song.title,
                    song.artist,
                    song.year,
                    song.genre,
                    song.language,
                    song.edition,
                    song.duration_ms,
                    song.parts,
                    song.is_duet as i32,
                    song.has_video as i32,
                    song.has_golden as i32,
                    song.has_vocals_stem as i32,
                    song.preview_start_ms,
                    song.cover_path,
                    song.audio_path,
                    song.video_path,
                    song.txt_mtime,
                    song.added_at,
                    song.broken_reason,
                    song.status.as_str(),
                    song.missing_since,
                    song.duplicate_of,
                ],
            )?;
            Ok(())
        })
    }

    pub fn update_song(&self, song: &SongRecord) -> Result<(), StoreError> {
        let song = song.clone();
        self.with_conn(move |conn| {
            conn.execute(
                "UPDATE songs SET
                    notes_fingerprint = ?2,
                    meta_key = ?3,
                    folder = ?4,
                    txt_path = ?5,
                    title = ?6,
                    artist = ?7,
                    year = ?8,
                    genre = ?9,
                    language = ?10,
                    edition = ?11,
                    duration_ms = ?12,
                    parts = ?13,
                    is_duet = ?14,
                    has_video = ?15,
                    has_golden = ?16,
                    has_vocals_stem = ?17,
                    preview_start_ms = ?18,
                    cover_path = ?19,
                    audio_path = ?20,
                    video_path = ?21,
                    txt_mtime = ?22,
                    broken_reason = ?23,
                    status = ?24,
                    missing_since = ?25,
                    duplicate_of = ?26
                WHERE id = ?1;",
                params![
                    song.id,
                    song.notes_fingerprint,
                    song.meta_key,
                    song.folder,
                    song.txt_path,
                    song.title,
                    song.artist,
                    song.year,
                    song.genre,
                    song.language,
                    song.edition,
                    song.duration_ms,
                    song.parts,
                    song.is_duet as i32,
                    song.has_video as i32,
                    song.has_golden as i32,
                    song.has_vocals_stem as i32,
                    song.preview_start_ms,
                    song.cover_path,
                    song.audio_path,
                    song.video_path,
                    song.txt_mtime,
                    song.broken_reason,
                    song.status.as_str(),
                    song.missing_since,
                    song.duplicate_of,
                ],
            )?;
            Ok(())
        })
    }

    pub fn get_song(&self, id: &str) -> Result<Option<SongRecord>, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT
                    id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                    year, genre, language, edition, duration_ms, parts, is_duet,
                    has_video, has_golden, has_vocals_stem, preview_start_ms,
                    cover_path, audio_path, video_path, txt_mtime, added_at,
                    broken_reason, status, missing_since, duplicate_of
                FROM songs WHERE id = ?1;",
            )?;
            let mut rows = stmt.query(params![id])?;
            if let Some(row) = rows.next()? {
                Ok(Some(Self::row_to_song_record(row)?))
            } else {
                Ok(None)
            }
        })
    }

    pub fn get_song_by_path(&self, txt_path: &str) -> Result<Option<SongRecord>, StoreError> {
        let txt_path = txt_path.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT
                    id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                    year, genre, language, edition, duration_ms, parts, is_duet,
                    has_video, has_golden, has_vocals_stem, preview_start_ms,
                    cover_path, audio_path, video_path, txt_mtime, added_at,
                    broken_reason, status, missing_since, duplicate_of
                FROM songs WHERE txt_path = ?1;",
            )?;
            let mut rows = stmt.query(params![txt_path])?;
            if let Some(row) = rows.next()? {
                Ok(Some(Self::row_to_song_record(row)?))
            } else {
                Ok(None)
            }
        })
    }

    pub fn get_all_songs(&self) -> Result<Vec<SongRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT
                    id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                    year, genre, language, edition, duration_ms, parts, is_duet,
                    has_video, has_golden, has_vocals_stem, preview_start_ms,
                    cover_path, audio_path, video_path, txt_mtime, added_at,
                    broken_reason, status, missing_since, duplicate_of
                FROM songs ORDER BY title ASC, artist ASC;",
            )?;
            let rows = stmt.query_map([], Self::row_to_song_record)?;
            let mut songs = Vec::new();
            for song in rows {
                songs.push(song?);
            }
            Ok(songs)
        })
    }

    pub fn delete_song(&self, id: &str) -> Result<bool, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute("DELETE FROM songs WHERE id = ?1;", params![id])?;
            let _ = conn.execute("DELETE FROM songs_fts WHERE song_id = ?1;", params![id]);
            let _ = conn.execute("DELETE FROM songs_trigram WHERE song_id = ?1;", params![id]);
            Ok(count > 0)
        })
    }

    pub fn prune_missing_songs(&self, older_than_timestamp: i64) -> Result<usize, StoreError> {
        self.with_conn(move |conn| {
            let count = conn.execute(
                "DELETE FROM songs WHERE status = 'missing' AND missing_since IS NOT NULL AND missing_since < ?1;",
                params![older_than_timestamp],
            )?;
            Ok(count)
        })
    }

    fn row_to_song_record(row: &rusqlite::Row) -> rusqlite::Result<SongRecord> {
        let is_duet_int: i32 = row.get(13)?;
        let has_video_int: i32 = row.get(14)?;
        let has_golden_int: i32 = row.get(15)?;
        let has_vocals_int: i32 = row.get(16)?;
        let status_str: String = row.get(24)?;

        Ok(SongRecord {
            id: row.get(0)?,
            notes_fingerprint: row.get(1)?,
            meta_key: row.get(2)?,
            folder: row.get(3)?,
            txt_path: row.get(4)?,
            title: row.get(5)?,
            artist: row.get(6)?,
            year: row.get(7)?,
            genre: row.get(8)?,
            language: row.get(9)?,
            edition: row.get(10)?,
            duration_ms: row.get(11)?,
            parts: row.get(12)?,
            is_duet: is_duet_int != 0,
            has_video: has_video_int != 0,
            has_golden: has_golden_int != 0,
            has_vocals_stem: has_vocals_int != 0,
            preview_start_ms: row.get(17)?,
            cover_path: row.get(18)?,
            audio_path: row.get(19)?,
            video_path: row.get(20)?,
            txt_mtime: row.get(21)?,
            added_at: row.get(22)?,
            broken_reason: row.get(23)?,
            status: SongStatus::from_str(&status_str).unwrap_or(SongStatus::Ok),
            missing_since: row.get(25)?,
            duplicate_of: row.get(26)?,
        })
    }

    // -------------------------------------------------------------------------
    // Full-Text Search (FTS5 + Trigram)
    // -------------------------------------------------------------------------

    pub fn index_song_fts(&self, song_id: &str, title: &str, artist: &str, lyrics: &str) -> Result<(), StoreError> {
        let song_id = song_id.to_string();
        let title = title.to_string();
        let artist = artist.to_string();
        let lyrics = lyrics.to_string();

        self.with_conn(move |conn| {
            // Remove any existing entry for this song
            conn.execute("DELETE FROM songs_fts WHERE song_id = ?1;", params![song_id])?;
            conn.execute("DELETE FROM songs_trigram WHERE song_id = ?1;", params![song_id])?;

            // Insert into FTS5
            conn.execute(
                "INSERT INTO songs_fts (song_id, title, artist, lyrics) VALUES (?1, ?2, ?3, ?4);",
                params![song_id, title, artist, lyrics],
            )?;

            // Insert into trigram table for substring match
            conn.execute(
                "INSERT INTO songs_trigram (song_id, title, artist) VALUES (?1, ?2, ?3);",
                params![song_id, title, artist],
            )?;

            Ok(())
        })
    }

    pub fn search_songs_fts(&self, query: &str) -> Result<Vec<String>, StoreError> {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        self.with_conn(move |conn| {
            // Escape special FTS characters
            let clean_query = trimmed.replace('"', "\"\"");
            let match_expr = format!("\"{}\"*", clean_query);

            let mut matched_ids = Vec::new();

            // 1. Primary FTS5 query
            {
                let mut stmt = conn.prepare("SELECT DISTINCT song_id FROM songs_fts WHERE songs_fts MATCH ?1;")?;
                let rows = stmt.query_map(params![match_expr], |r| r.get::<_, String>(0))?;
                for id in rows.flatten() {
                    matched_ids.push(id);
                }
            }

            // 2. Trigram query for substring search
            if clean_query.chars().count() >= 3 {
                let mut tri_stmt = conn.prepare("SELECT DISTINCT song_id FROM songs_trigram WHERE songs_trigram MATCH ?1;")?;
                let rows = tri_stmt.query_map(params![clean_query], |r| r.get::<_, String>(0))?;
                for id in rows.flatten() {
                    if !matched_ids.contains(&id) {
                        matched_ids.push(id);
                    }
                }
            }

            Ok(matched_ids)
        })
    }

    // -------------------------------------------------------------------------
    // Mics Table
    // -------------------------------------------------------------------------

    pub fn upsert_mic(&self, mic: &MicRecord) -> Result<(), StoreError> {
        let mic = mic.clone();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO mics (number, device_id, device_name, channel, gain, created_at, color)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(number) DO UPDATE SET
                    device_id = excluded.device_id,
                    device_name = excluded.device_name,
                    channel = excluded.channel,
                    gain = excluded.gain,
                    color = excluded.color;",
                params![
                    mic.number,
                    mic.device_id,
                    mic.device_name,
                    mic.channel,
                    mic.gain,
                    mic.created_at,
                    mic.color,
                ],
            )?;
            Ok(())
        })
    }

    pub fn get_mic(&self, number: u32) -> Result<Option<MicRecord>, StoreError> {
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT number, device_id, device_name, channel, gain, created_at, color FROM mics WHERE number = ?1;",
            )?;
            let mut rows = stmt.query(params![number])?;
            if let Some(row) = rows.next()? {
                Ok(Some(MicRecord {
                    number: row.get(0)?,
                    device_id: row.get(1)?,
                    device_name: row.get(2)?,
                    channel: row.get(3)?,
                    gain: row.get(4)?,
                    created_at: row.get(5)?,
                    color: row.get(6)?,
                }))
            } else {
                Ok(None)
            }
        })
    }

    pub fn list_mics(&self) -> Result<Vec<MicRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT number, device_id, device_name, channel, gain, created_at, color FROM mics ORDER BY number ASC;",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(MicRecord {
                    number: row.get(0)?,
                    device_id: row.get(1)?,
                    device_name: row.get(2)?,
                    channel: row.get(3)?,
                    gain: row.get(4)?,
                    created_at: row.get(5)?,
                    color: row.get(6)?,
                })
            })?;
            let mut mics = Vec::new();
            for mic in rows {
                mics.push(mic?);
            }
            Ok(mics)
        })
    }

    pub fn delete_mic(&self, number: u32) -> Result<bool, StoreError> {
        self.with_conn(move |conn| {
            let count = conn.execute("DELETE FROM mics WHERE number = ?1;", params![number])?;
            Ok(count > 0)
        })
    }

    pub fn update_mic_color(&self, number: u32, color: &str) -> Result<bool, StoreError> {
        let color = color.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute(
                "UPDATE mics SET color = ?1 WHERE number = ?2;",
                params![color, number],
            )?;
            Ok(count > 0)
        })
    }

    pub fn update_mic_gain(&self, number: u32, gain: f64) -> Result<bool, StoreError> {
        self.with_conn(move |conn| {
            let count = conn.execute(
                "UPDATE mics SET gain = ?1 WHERE number = ?2;",
                params![gain, number],
            )?;
            Ok(count > 0)
        })
    }

    pub fn rebind_mic(&self, number: u32, new_device_id: &str, new_device_name: &str) -> Result<bool, StoreError> {
        let new_device_id = new_device_id.to_string();
        let new_device_name = new_device_name.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute(
                "UPDATE mics SET device_id = ?1, device_name = ?2 WHERE number = ?3;",
                params![new_device_id, new_device_name, number],
            )?;
            Ok(count > 0)
        })
    }

    pub fn swap_mics(&self, a: u32, b: u32) -> Result<(), StoreError> {
        if a == b {
            return Ok(());
        }
        self.with_conn(move |conn| {
            let tx = conn.transaction()?;
            let has_a: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM mics WHERE number = ?1);",
                params![a],
                |r| r.get(0),
            )?;
            let has_b: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM mics WHERE number = ?1);",
                params![b],
                |r| r.get(0),
            )?;

            if has_a && has_b {
                tx.execute("UPDATE mics SET number = -1 WHERE number = ?1;", params![a])?;
                tx.execute("UPDATE mics SET number = ?1 WHERE number = ?2;", params![a, b])?;
                tx.execute("UPDATE mics SET number = ?1 WHERE number = -1;", params![b])?;
            } else if has_a {
                tx.execute("UPDATE mics SET number = ?1 WHERE number = ?2;", params![b, a])?;
            } else if has_b {
                tx.execute("UPDATE mics SET number = ?1 WHERE number = ?2;", params![a, b])?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    // -------------------------------------------------------------------------
    // Device Latencies Table
    // -------------------------------------------------------------------------

    pub fn get_device_latency(&self, device_id: &str) -> Result<Option<i64>, StoreError> {
        let device_id = device_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare("SELECT latency_ms FROM device_latencies WHERE device_id = ?1;")?;
            let mut rows = stmt.query(params![device_id])?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get(0)?))
            } else {
                Ok(None)
            }
        })
    }

    pub fn set_device_latency(&self, device_id: &str, latency_ms: i64) -> Result<(), StoreError> {
        let device_id = device_id.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO device_latencies (device_id, latency_ms) VALUES (?1, ?2)
                 ON CONFLICT(device_id) DO UPDATE SET latency_ms = excluded.latency_ms;",
                params![device_id, latency_ms],
            )?;
            Ok(())
        })
    }

    pub fn rebind_device_latency(&self, old_device_id: &str, new_device_id: &str) -> Result<(), StoreError> {
        let old = old_device_id.to_string();
        let new = new_device_id.to_string();
        self.with_conn(move |conn| {
            let latency: Option<i64> = conn
                .query_row(
                    "SELECT latency_ms FROM device_latencies WHERE device_id = ?1;",
                    params![old],
                    |r| r.get(0),
                )
                .optional()?;

            if let Some(lat) = latency {
                conn.execute(
                    "INSERT INTO device_latencies (device_id, latency_ms) VALUES (?1, ?2)
                     ON CONFLICT(device_id) DO UPDATE SET latency_ms = excluded.latency_ms;",
                    params![new, lat],
                )?;
            }
            Ok(())
        })
    }

    // -------------------------------------------------------------------------
    // Favorites Table
    // -------------------------------------------------------------------------

    pub fn add_favorite(&self, song_id: &str, added_at: i64) -> Result<(), StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO favorites (song_id, added_at) VALUES (?1, ?2)
                 ON CONFLICT(song_id) DO NOTHING;",
                params![song_id, added_at],
            )?;
            Ok(())
        })
    }

    pub fn remove_favorite(&self, song_id: &str) -> Result<bool, StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute("DELETE FROM favorites WHERE song_id = ?1;", params![song_id])?;
            Ok(count > 0)
        })
    }

    pub fn is_favorite(&self, song_id: &str) -> Result<bool, StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare("SELECT 1 FROM favorites WHERE song_id = ?1;")?;
            let exists = stmt.exists(params![song_id])?;
            Ok(exists)
        })
    }

    pub fn list_favorites(&self) -> Result<Vec<FavoriteRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT song_id, added_at FROM favorites ORDER BY added_at DESC;")?;
            let rows = stmt.query_map([], |row| {
                Ok(FavoriteRecord {
                    song_id: row.get(0)?,
                    added_at: row.get(1)?,
                })
            })?;
            let mut favs = Vec::new();
            for f in rows {
                favs.push(f?);
            }
            Ok(favs)
        })
    }

    // -------------------------------------------------------------------------
    // Song Prefs Table
    // -------------------------------------------------------------------------

    pub fn get_song_prefs(&self, song_id: &str) -> Result<Option<SongPrefsRecord>, StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT song_id, last_key, last_setup, play_count, last_played_at FROM song_prefs WHERE song_id = ?1;",
            )?;
            let mut rows = stmt.query(params![song_id])?;
            if let Some(row) = rows.next()? {
                Ok(Some(SongPrefsRecord {
                    song_id: row.get(0)?,
                    last_key: row.get(1)?,
                    last_setup: row.get(2)?,
                    play_count: row.get(3)?,
                    last_played_at: row.get(4)?,
                }))
            } else {
                Ok(None)
            }
        })
    }

    pub fn upsert_song_prefs(&self, prefs: &SongPrefsRecord) -> Result<(), StoreError> {
        let prefs = prefs.clone();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO song_prefs (song_id, last_key, last_setup, play_count, last_played_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(song_id) DO UPDATE SET
                    last_key = excluded.last_key,
                    last_setup = excluded.last_setup,
                    play_count = excluded.play_count,
                    last_played_at = excluded.last_played_at;",
                params![
                    prefs.song_id,
                    prefs.last_key,
                    prefs.last_setup,
                    prefs.play_count,
                    prefs.last_played_at,
                ],
            )?;
            Ok(())
        })
    }

    // -------------------------------------------------------------------------
    // Scores Table
    // -------------------------------------------------------------------------

    pub fn add_score(&self, score: &ScoreRecord) -> Result<(), StoreError> {
        let score = score.clone();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO scores (
                    id, song_id, played_at, mic_number, part, singer_name,
                    profile_id, is_guest, difficulty, key_shift, score,
                    notes_hit, notes_total, golden_hit, golden_total, rating
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6,
                    ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15, ?16
                );",
                params![
                    score.id,
                    score.song_id,
                    score.played_at,
                    score.mic_number,
                    score.part,
                    score.singer_name,
                    score.profile_id,
                    score.is_guest as i32,
                    score.difficulty,
                    score.key_shift,
                    score.score,
                    score.notes_hit,
                    score.notes_total,
                    score.golden_hit,
                    score.golden_total,
                    score.rating,
                ],
            )?;
            Ok(())
        })
    }

    pub fn get_scores_for_song(&self, song_id: &str) -> Result<Vec<ScoreRecord>, StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT
                    id, song_id, played_at, mic_number, part, singer_name,
                    profile_id, is_guest, difficulty, key_shift, score,
                    notes_hit, notes_total, golden_hit, golden_total, rating
                FROM scores WHERE song_id = ?1 ORDER BY score DESC, played_at DESC;",
            )?;
            let rows = stmt.query_map(params![song_id], Self::row_to_score_record)?;
            let mut list = Vec::new();
            for s in rows {
                list.push(s?);
            }
            Ok(list)
        })
    }

    pub fn get_all_scores(&self) -> Result<Vec<ScoreRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT
                    id, song_id, played_at, mic_number, part, singer_name,
                    profile_id, is_guest, difficulty, key_shift, score,
                    notes_hit, notes_total, golden_hit, golden_total, rating
                FROM scores ORDER BY played_at DESC;",
            )?;
            let rows = stmt.query_map([], Self::row_to_score_record)?;
            let mut list = Vec::new();
            for s in rows {
                list.push(s?);
            }
            Ok(list)
        })
    }

    pub fn delete_score(&self, id: &str) -> Result<bool, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute("DELETE FROM scores WHERE id = ?1;", params![id])?;
            Ok(count > 0)
        })
    }

    fn row_to_score_record(row: &rusqlite::Row) -> rusqlite::Result<ScoreRecord> {
        let is_guest_int: i32 = row.get(7)?;
        Ok(ScoreRecord {
            id: row.get(0)?,
            song_id: row.get(1)?,
            played_at: row.get(2)?,
            mic_number: row.get(3)?,
            part: row.get(4)?,
            singer_name: row.get(5)?,
            profile_id: row.get(6)?,
            is_guest: is_guest_int != 0,
            difficulty: row.get(8)?,
            key_shift: row.get(9)?,
            score: row.get(10)?,
            notes_hit: row.get(11)?,
            notes_total: row.get(12)?,
            golden_hit: row.get(13)?,
            golden_total: row.get(14)?,
            rating: row.get(15)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_store_table_crud() {
        let store = Store::open_in_memory().expect("open store");

        // 1. Settings
        assert_eq!(store.get_setting("vol").unwrap(), None);
        store.set_setting("vol", "0.8").unwrap();
        assert_eq!(store.get_setting("vol").unwrap().as_deref(), Some("0.8"));
        store.set_setting("vol", "0.9").unwrap();
        assert_eq!(store.get_setting("vol").unwrap().as_deref(), Some("0.9"));
        assert!(store.delete_setting("vol").unwrap());
        assert_eq!(store.get_setting("vol").unwrap(), None);

        // 2. Library folders
        assert_eq!(store.get_library_folders().unwrap().len(), 0);
        store.add_library_folder("/songs/folder1", 1000).unwrap();
        store.add_library_folder("/songs/folder2", 2000).unwrap();
        let folders = store.get_library_folders().unwrap();
        assert_eq!(folders.len(), 2);
        assert_eq!(folders[0].path, "/songs/folder1");
        assert!(store.remove_library_folder("/songs/folder1").unwrap());
        assert_eq!(store.get_library_folders().unwrap().len(), 1);

        // 3. Songs table
        let song = SongRecord {
            id: "song-uuid-1".to_string(),
            notes_fingerprint: "fp12345".to_string(),
            meta_key: "queen|bohemian rhapsody||1".to_string(),
            folder: "/songs/queen".to_string(),
            txt_path: "/songs/queen/song.txt".to_string(),
            title: "Bohemian Rhapsody".to_string(),
            artist: "Queen".to_string(),
            year: Some(1975),
            genre: Some("Rock".to_string()),
            language: Some("English".to_string()),
            edition: None,
            duration_ms: 354000.0,
            parts: 1,
            is_duet: false,
            has_video: true,
            has_golden: true,
            has_vocals_stem: false,
            preview_start_ms: Some(60000.0),
            cover_path: Some("/songs/queen/cover.jpg".to_string()),
            audio_path: "/songs/queen/song.mp3".to_string(),
            video_path: Some("/songs/queen/video.mp4".to_string()),
            txt_mtime: 1700000000,
            added_at: 1700000000,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
        };

        store.insert_song(&song).unwrap();

        let fetched = store.get_song("song-uuid-1").unwrap().expect("song must exist");
        assert_eq!(fetched.title, "Bohemian Rhapsody");
        assert_eq!(fetched.artist, "Queen");
        assert_eq!(fetched.notes_fingerprint, "fp12345");
        assert_eq!(fetched.status, SongStatus::Ok);

        let fetched_by_path = store.get_song_by_path("/songs/queen/song.txt").unwrap().expect("must find by path");
        assert_eq!(fetched_by_path.id, "song-uuid-1");

        // Update song
        let mut updated_song = fetched.clone();
        updated_song.title = "Bohemian Rhapsody (2011 Remaster)".to_string();
        store.update_song(&updated_song).unwrap();
        assert_eq!(store.get_song("song-uuid-1").unwrap().unwrap().title, "Bohemian Rhapsody (2011 Remaster)");

        // 4. FTS search
        store.index_song_fts(&song.id, "Bohemian Rhapsody", "Queen", "Is this the real life? Is this just fantasy?").unwrap();
        let search_rhapsody = store.search_songs_fts("Rhapsody").unwrap();
        assert_eq!(search_rhapsody, vec!["song-uuid-1"]);
        let search_lyrics = store.search_songs_fts("fantasy").unwrap();
        assert_eq!(search_lyrics, vec!["song-uuid-1"]);

        // 5. Mics table & operations
        let mic1 = MicRecord {
            number: 1,
            device_id: "usb-mic-123".to_string(),
            device_name: "USB Audio Device".to_string(),
            channel: 0,
            gain: 1.5,
            created_at: 1700000000,
            color: Some("blue".to_string()),
        };
        let mic2 = MicRecord {
            number: 2,
            device_id: "usb-mic-456".to_string(),
            device_name: "USB Audio Device".to_string(),
            channel: 1,
            gain: 2.0,
            created_at: 1700000001,
            color: Some("red".to_string()),
        };
        store.upsert_mic(&mic1).unwrap();
        store.upsert_mic(&mic2).unwrap();
        let fetched_mic = store.get_mic(1).unwrap().expect("mic 1 exists");
        assert_eq!(fetched_mic.device_id, "usb-mic-123");
        assert_eq!(fetched_mic.gain, 1.5);
        assert_eq!(fetched_mic.color.as_deref(), Some("blue"));

        // Update mic color and gain
        store.update_mic_color(1, "yellow").unwrap();
        store.update_mic_gain(1, 2.8).unwrap();
        let updated_mic = store.get_mic(1).unwrap().unwrap();
        assert_eq!(updated_mic.color.as_deref(), Some("yellow"));
        assert_eq!(updated_mic.gain, 2.8);

        // Rebind mic 1 to new device
        store.rebind_mic(1, "usb-mic-999", "USB Audio Device (New)").unwrap();
        let rebound = store.get_mic(1).unwrap().unwrap();
        assert_eq!(rebound.device_id, "usb-mic-999");
        assert_eq!(rebound.device_name, "USB Audio Device (New)");

        // Swap mics 1 and 2
        store.swap_mics(1, 2).unwrap();
        let m1 = store.get_mic(1).unwrap().unwrap();
        let m2 = store.get_mic(2).unwrap().unwrap();
        assert_eq!(m1.device_id, "usb-mic-456");
        assert_eq!(m2.device_id, "usb-mic-999");

        // Device latency
        store.set_device_latency("usb-mic-456", 45).unwrap();
        assert_eq!(store.get_device_latency("usb-mic-456").unwrap(), Some(45));
        assert_eq!(store.get_device_latency("unknown").unwrap(), None);

        // Rebind device latency
        store.rebind_device_latency("usb-mic-456", "usb-mic-456-rebound").unwrap();
        assert_eq!(store.get_device_latency("usb-mic-456-rebound").unwrap(), Some(45));

        // 6. Favorites
        assert!(!store.is_favorite("song-uuid-1").unwrap());
        store.add_favorite("song-uuid-1", 1700000000).unwrap();
        assert!(store.is_favorite("song-uuid-1").unwrap());
        let favs = store.list_favorites().unwrap();
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].song_id, "song-uuid-1");
        assert!(store.remove_favorite("song-uuid-1").unwrap());
        assert!(!store.is_favorite("song-uuid-1").unwrap());

        // 7. Song prefs
        let prefs = SongPrefsRecord {
            song_id: "song-uuid-1".to_string(),
            last_key: 2,
            last_setup: Some("{\"mic1\":\"Tim\"}".to_string()),
            play_count: 5,
            last_played_at: Some(1700000500),
        };
        store.upsert_song_prefs(&prefs).unwrap();
        let fetched_prefs = store.get_song_prefs("song-uuid-1").unwrap().expect("prefs exist");
        assert_eq!(fetched_prefs.last_key, 2);
        assert_eq!(fetched_prefs.play_count, 5);

        // 8. Scores
        let score = ScoreRecord {
            id: "score-uuid-1".to_string(),
            song_id: "song-uuid-1".to_string(),
            played_at: 1700000500,
            mic_number: 1,
            part: 1,
            singer_name: Some("Tim".to_string()),
            profile_id: None,
            is_guest: false,
            difficulty: "normal".to_string(),
            key_shift: 2,
            score: 9500,
            notes_hit: 95,
            notes_total: 100,
            golden_hit: 5,
            golden_total: 5,
            rating: "superstar".to_string(),
        };
        store.add_score(&score).unwrap();
        let scores = store.get_scores_for_song("song-uuid-1").unwrap();
        assert_eq!(scores.len(), 1);
        assert_eq!(scores[0].score, 9500);

        // 9. Cascade deletion check (deleting song cascades to favorites, prefs, scores)
        store.add_favorite("song-uuid-1", 1700000000).unwrap();
        assert!(store.delete_song("song-uuid-1").unwrap());
        assert_eq!(store.get_song("song-uuid-1").unwrap(), None);
        assert_eq!(store.get_scores_for_song("song-uuid-1").unwrap().len(), 0);
        assert_eq!(store.get_song_prefs("song-uuid-1").unwrap(), None);
        assert!(!store.is_favorite("song-uuid-1").unwrap());
    }

    #[test]
    fn test_prune_missing_songs() {
        let store = Store::open_in_memory().unwrap();

        let s1 = SongRecord {
            id: "s1".to_string(),
            notes_fingerprint: "fp1".to_string(),
            meta_key: "a|t||1".to_string(),
            folder: "/f".to_string(),
            txt_path: "/f/s1.txt".to_string(),
            title: "T1".to_string(),
            artist: "A1".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 1000.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/f/a.mp3".to_string(),
            video_path: None,
            txt_mtime: 100,
            added_at: 100,
            broken_reason: None,
            status: SongStatus::Missing,
            missing_since: Some(1000),
            duplicate_of: None,
        };

        store.insert_song(&s1).unwrap();

        // Pruning older than 1000 should delete nothing
        let pruned = store.prune_missing_songs(1000).unwrap();
        assert_eq!(pruned, 0);
        assert!(store.get_song("s1").unwrap().is_some());

        // Pruning older than 1001 should delete s1
        let pruned = store.prune_missing_songs(1001).unwrap();
        assert_eq!(pruned, 1);
        assert!(store.get_song("s1").unwrap().is_none());
    }

    #[test]
    fn test_default_settings() {
        let store = Store::open_in_memory().unwrap();
        let settings = store.get_settings().unwrap();
        assert_eq!(settings.default_latency_ms, 45);
        assert_eq!(settings.default_difficulty, crate::settings::Difficulty::Normal);
        assert!(settings.video_default);
        assert!(!settings.reduce_motion);
        assert_eq!(settings.confirm_button, crate::settings::ConfirmButton::Auto);
        assert!((settings.ui_sfx_volume - 0.8).abs() < 1e-4);
        assert!(!settings.ui_sfx_muted);
        assert!(settings.line_ratings);
        assert_eq!(settings.count_in_beats, 4);
        assert!((settings.music_volume - 1.0).abs() < 1e-4);
        assert!((settings.guide_vocal_volume - 0.5).abs() < 1e-4);
    }

    #[test]
    fn test_settings_patch_and_update() {
        let store = Store::open_in_memory().unwrap();
        let patch = SettingsPatch {
            default_latency_ms: Some(65),
            default_difficulty: Some(crate::settings::Difficulty::Hard),
            ui_sfx_volume: Some(0.4),
            ui_sfx_muted: Some(true),
            ..Default::default()
        };
        let updated = store.update_settings(&patch).unwrap();
        assert_eq!(updated.default_latency_ms, 65);
        assert_eq!(updated.default_difficulty, crate::settings::Difficulty::Hard);
        assert!((updated.ui_sfx_volume - 0.4).abs() < 1e-4);
        assert!(updated.ui_sfx_muted);
        // Untouched fields maintain defaults
        assert!(updated.video_default);

        // Verify persisted
        let loaded = store.get_settings().unwrap();
        assert_eq!(loaded.default_latency_ms, 65);
        assert_eq!(loaded.default_difficulty, crate::settings::Difficulty::Hard);
        assert!((loaded.ui_sfx_volume - 0.4).abs() < 1e-4);
        assert!(loaded.ui_sfx_muted);
    }

    #[test]
    fn test_settings_missing_keys_default() {
        let store = Store::open_in_memory().unwrap();
        store.set_setting("default_latency_ms", "80").unwrap();
        // Only default_latency_ms is in DB; all other fields missing
        let settings = store.get_settings().unwrap();
        assert_eq!(settings.default_latency_ms, 80);
        assert_eq!(settings.default_difficulty, crate::settings::Difficulty::Normal);
        assert!(settings.video_default);
    }

    #[test]
    fn test_settings_unknown_keys_ignored() {
        let store = Store::open_in_memory().unwrap();
        store.set_setting("experimental_new_feature", "\"enabled\"").unwrap();
        let settings = store.get_settings().unwrap();
        assert_eq!(settings.default_latency_ms, 45);

        // Updating a known setting should not wipe out the unknown key
        let patch = SettingsPatch {
            default_latency_ms: Some(55),
            ..Default::default()
        };
        store.update_settings(&patch).unwrap();
        let raw = store.get_setting("experimental_new_feature").unwrap();
        assert_eq!(raw, Some("\"enabled\"".to_string()));
    }

    #[test]
    fn test_settings_range_validation() {
        let valid_patch = SettingsPatch {
            default_latency_ms: Some(100),
            ui_sfx_volume: Some(0.5),
            music_volume: Some(0.0),
            guide_vocal_volume: Some(1.0),
            count_in_beats: Some(8),
            ..Default::default()
        };
        assert!(valid_patch.validate().is_ok());

        let invalid_latency = SettingsPatch {
            default_latency_ms: Some(-600),
            ..Default::default()
        };
        assert!(invalid_latency.validate().is_err());

        let invalid_vol_high = SettingsPatch {
            ui_sfx_volume: Some(1.5),
            ..Default::default()
        };
        assert!(invalid_vol_high.validate().is_err());

        let invalid_vol_neg = SettingsPatch {
            music_volume: Some(-0.1),
            ..Default::default()
        };
        assert!(invalid_vol_neg.validate().is_err());

        let invalid_beats = SettingsPatch {
            count_in_beats: Some(20),
            ..Default::default()
        };
        assert!(invalid_beats.validate().is_err());
    }
}
