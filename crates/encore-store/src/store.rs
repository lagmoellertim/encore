use crate::migrations::run_migrations;
use crate::rescan::RescanBatch;
use crate::schema::{
    BestScoreInfo, FavoriteRecord, LibraryFolderRecord, LibraryPositionArgs, LibraryQueryArgs,
    LibraryQueryResult, LibrarySection, LibrarySectionArgs, MicRecord, PendingSong, ScoreRecord,
    ShelfInfo, SongDetail, SongPrefsRecord, SongRecord, SongSourceRecord, SongStatus, SongSummary,
};
use crate::sessions;
use crate::settings::{Settings, SettingsPatch};
use crate::StoreError;
use encore_core::{Difficulty, GetReadySlot};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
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
    /// Held for a whole rescan (see [`Store::rescan_guard`]).
    rescan_lock: Mutex<()>,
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
            .name("encore-store-worker".to_string())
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

        init_rx.recv().map_err(|_| {
            StoreError::ThreadSpawn("Store worker failed to initialize".to_string())
        })??;

        Ok(Self {
            inner: Arc::new(StoreInner {
                sender: cmd_tx,
                join_handle: Mutex::new(Some(handle)),
                rescan_lock: Mutex::new(()),
            }),
        })
    }

    /// One rescan at a time. A rescan reads the songs, plans the changes and applies them: two at
    /// once (the startup scan and Rescan in Settings, or a delivered download) both find the same file
    /// new and both add it. A rescan that ran before is not undone by a panic, so a poisoned lock is
    /// taken anyway.
    pub(crate) fn rescan_guard(&self) -> std::sync::MutexGuard<'_, ()> {
        self.inner
            .rescan_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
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

    /// Begin a transaction on the dedicated connection.
    pub fn begin_transaction(&self) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute("BEGIN TRANSACTION;", [])?;
            Ok(())
        })
    }

    /// Commit active transaction on the dedicated connection.
    pub fn commit_transaction(&self) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute("COMMIT;", [])?;
            Ok(())
        })
    }

    /// Rollback active transaction on the dedicated connection.
    pub fn rollback_transaction(&self) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute("ROLLBACK;", [])?;
            Ok(())
        })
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
            let settings: Settings =
                serde_json::from_value(serde_json::Value::Object(map)).unwrap_or_default();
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
            let mut current: Settings =
                serde_json::from_value(serde_json::Value::Object(map)).unwrap_or_default();
            // Choosing a model when none was in use starts the "new songs" window of
            // `PickedAndNew`: only songs added from now on count as new.
            let model_chosen_now =
                current.stems_model.is_none() && matches!(patch.stems_model, Some(Some(_)));
            current.apply_patch(patch);

            let tx = conn.unchecked_transaction()?;
            {
                let mut upsert = tx.prepare(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
                )?;
                if let serde_json::Value::Object(obj) =
                    serde_json::to_value(&current).unwrap_or_default()
                {
                    for (k, v) in obj {
                        let json_str = serde_json::to_string(&v).unwrap_or_default();
                        upsert.execute(params![k, json_str])?;
                    }
                }
                if model_chosen_now {
                    upsert.execute(params![
                        crate::stems::STEMS_NEW_SINCE_KEY,
                        crate::stems::now_unix_seconds().to_string()
                    ])?;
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
                if let serde_json::Value::Object(obj) =
                    serde_json::to_value(&settings).unwrap_or_default()
                {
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
            let count = conn.execute(
                "DELETE FROM library_folders WHERE path = ?1;",
                params![path],
            )?;
            Ok(count > 0)
        })
    }

    pub fn get_library_folders(&self) -> Result<Vec<LibraryFolderRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt =
                conn.prepare("SELECT path, added_at FROM library_folders ORDER BY added_at ASC;")?;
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

    pub fn add_song_source(
        &self,
        source_id: &str,
        result_id: &str,
        song_id: &str,
        added_at: i64,
    ) -> Result<(), StoreError> {
        let source_id = source_id.to_string();
        let result_id = result_id.to_string();
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO song_sources (source_id, result_id, song_id, added_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(source_id, result_id) DO UPDATE SET song_id = ?3, added_at = ?4;",
                params![source_id, result_id, song_id, added_at],
            )?;
            Ok(())
        })
    }

    pub fn get_song_source(
        &self,
        source_id: &str,
        result_id: &str,
    ) -> Result<Option<String>, StoreError> {
        let source_id = source_id.to_string();
        let result_id = result_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT song_id FROM song_sources WHERE source_id = ?1 AND result_id = ?2;",
            )?;
            let mut rows = stmt.query(params![source_id, result_id])?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get(0)?))
            } else {
                Ok(None)
            }
        })
    }

    pub fn get_song_sources_for_song(
        &self,
        song_id: &str,
    ) -> Result<Vec<SongSourceRecord>, StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT source_id, result_id, song_id, added_at FROM song_sources WHERE song_id = ?1 ORDER BY added_at ASC;",
            )?;
            let rows = stmt.query_map(params![song_id], |row| {
                Ok(SongSourceRecord {
                    source_id: row.get(0)?,
                    result_id: row.get(1)?,
                    song_id: row.get(2)?,
                    added_at: row.get(3)?,
                })
            })?;
            let mut list = Vec::new();
            for r in rows {
                list.push(r?);
            }
            Ok(list)
        })
    }

    pub fn get_all_song_sources(&self) -> Result<Vec<SongSourceRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT source_id, result_id, song_id, added_at FROM song_sources ORDER BY added_at ASC;",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(SongSourceRecord {
                    source_id: row.get(0)?,
                    result_id: row.get(1)?,
                    song_id: row.get(2)?,
                    added_at: row.get(3)?,
                })
            })?;
            let mut list = Vec::new();
            for r in rows {
                list.push(r?);
            }
            Ok(list)
        })
    }

    pub fn remove_song_source(&self, source_id: &str, result_id: &str) -> Result<bool, StoreError> {
        let source_id = source_id.to_string();
        let result_id = result_id.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute(
                "DELETE FROM song_sources WHERE source_id = ?1 AND result_id = ?2;",
                params![source_id, result_id],
            )?;
            Ok(count > 0)
        })
    }

    pub fn count_songs_in_folder(&self, folder_path: &str) -> Result<u32, StoreError> {
        let folder_path = folder_path.trim_end_matches(['/', '\\']).to_string();
        self.with_conn(move |conn| {
            let pattern_slash = format!("{}/%", folder_path);
            let pattern_backslash = format!("{}\\%", folder_path);
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM songs WHERE status = 'ok' AND duplicate_of IS NULL AND (txt_path LIKE ?1 OR txt_path LIKE ?2 OR txt_path = ?3 OR folder = ?3);",
                params![pattern_slash, pattern_backslash, folder_path],
                |r| r.get(0),
            )?;
            Ok(count as u32)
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
                    broken_reason, status, missing_since, duplicate_of,
                    creator, p1_name, p2_name, screen_color, sort_title, sort_artist,
                    stems_by, stems_skipped, stems_bytes, stems_vocals_file, stems_instrumental_file
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                    ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                    ?15, ?16, ?17, ?18,
                    ?19, ?20, ?21, ?22, ?23,
                    ?24, ?25, ?26, ?27,
                    ?28, ?29, ?30, ?31, ?32, ?33,
                    ?34, ?35, ?36, ?37, ?38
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
                    song.creator,
                    song.p1_name,
                    song.p2_name,
                    song.screen_color,
                    song.sort_title,
                    song.sort_artist,
                    song.stems_by,
                    song.stems_skipped as i32,
                    song.stems_bytes as i64,
                    song.stems_vocals_file.clone(),
                    song.stems_instrumental_file.clone(),
                ],
            )?;
            Ok(())
        })
    }

    // -------------------------------------------------------------------------
    // Songs on their way (doc-33 part 9)
    // -------------------------------------------------------------------------

    /// Add a song a download job is getting, as a pending row (`pending:<job id>`) added now.
    pub fn insert_pending_song(&self, song: &PendingSong) -> Result<(), StoreError> {
        let song = song.clone();
        self.with_conn(move |conn| {
            let id = PendingSong::row_id(&song.job_id);
            let now = chrono::Utc::now().timestamp();
            conn.execute(
                "INSERT INTO songs (
                    id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                    year, genre, duration_ms, parts, is_duet, has_video,
                    cover_path, audio_path, txt_mtime, added_at, status,
                    sort_title, sort_artist, download_job_id
                ) VALUES (
                    ?1, '', '', '', ?1, ?2, ?3,
                    ?4, ?5, 0, ?6, ?7, ?8,
                    ?9, '', 0, ?10, 'pending',
                    ?11, ?12, ?13
                );",
                params![
                    id,
                    song.title,
                    song.artist,
                    song.year,
                    song.genre,
                    if song.is_duet { 2 } else { 1 },
                    song.is_duet as i32,
                    song.has_video as i32,
                    song.cover_path,
                    now,
                    crate::identity::compute_sort_key(&song.title),
                    crate::identity::compute_sort_key(&song.artist),
                    song.job_id,
                ],
            )?;
            Ok(())
        })
    }

    /// Mark a job's row failed, with its message in `broken_reason`. It then shows only in Downloads.
    pub fn set_pending_failed(&self, job_id: &str, message: &str) -> Result<bool, StoreError> {
        let (job_id, message) = (job_id.to_string(), message.to_string());
        self.with_conn(move |conn| {
            let n = conn.execute(
                "UPDATE songs SET status = 'failed', broken_reason = ?2
                 WHERE download_job_id = ?1 AND status IN ('pending', 'failed');",
                params![job_id, message],
            )?;
            Ok(n > 0)
        })
    }

    /// Put a failed job's row back on its way (retry).
    pub fn set_pending_waiting(&self, job_id: &str) -> Result<bool, StoreError> {
        let job_id = job_id.to_string();
        self.with_conn(move |conn| {
            let n = conn.execute(
                "UPDATE songs SET status = 'pending', broken_reason = NULL
                 WHERE download_job_id = ?1 AND status IN ('pending', 'failed');",
                params![job_id],
            )?;
            Ok(n > 0)
        })
    }

    /// Delete a job's pending or failed row.
    pub fn remove_pending(&self, job_id: &str) -> Result<bool, StoreError> {
        let job_id = job_id.to_string();
        self.with_conn(move |conn| {
            let n = conn.execute(
                "DELETE FROM songs WHERE download_job_id = ?1 AND status IN ('pending', 'failed');",
                params![job_id],
            )?;
            Ok(n > 0)
        })
    }

    /// Delete every pending and failed row (at app start: jobs don't outlive the app).
    pub fn clear_pending(&self) -> Result<usize, StoreError> {
        self.with_conn(|conn| {
            Ok(conn.execute(
                "DELETE FROM songs WHERE status IN ('pending', 'failed');",
                [],
            )?)
        })
    }

    /// Apply a batch of rescan actions atomically in a single transaction with prepared statements.
    pub fn apply_rescan_batch(&self, batch: RescanBatch) -> Result<(), StoreError> {
        self.with_conn(move |conn| {
            conn.execute("BEGIN TRANSACTION;", [])?;
            let res = (|| -> Result<(), StoreError> {
                if !batch.inserts.is_empty() {
                    let mut insert_stmt = conn.prepare_cached(
                        "INSERT INTO songs (
                            id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                            year, genre, language, edition, duration_ms, parts, is_duet,
                            has_video, has_golden, has_vocals_stem, preview_start_ms,
                            cover_path, audio_path, video_path, txt_mtime, added_at,
                            broken_reason, status, missing_since, duplicate_of,
                            creator, p1_name, p2_name, screen_color, sort_title, sort_artist,
                            stems_by, stems_skipped, stems_bytes, stems_vocals_file, stems_instrumental_file
                        ) VALUES (
                            ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                            ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                            ?15, ?16, ?17, ?18,
                            ?19, ?20, ?21, ?22, ?23,
                            ?24, ?25, ?26, ?27,
                            ?28, ?29, ?30, ?31, ?32, ?33,
                            ?34, ?35, ?36, ?37, ?38
                        );"
                    )?;
                    let mut fts_stmt = conn.prepare_cached(
                        "INSERT OR REPLACE INTO songs_fts (song_id, title, artist, lyrics) VALUES (?1, ?2, ?3, ?4);"
                    )?;

                    for (song, lyrics) in &batch.inserts {
                        insert_stmt.execute(params![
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
                            song.creator,
                            song.p1_name,
                            song.p2_name,
                            song.screen_color,
                            song.sort_title,
                            song.sort_artist,
                            song.stems_by,
                            song.stems_skipped as i32,
                            song.stems_bytes as i64,
                            song.stems_vocals_file.clone(),
                            song.stems_instrumental_file.clone(),
                        ])?;
                        fts_stmt.execute(params![song.id, song.title, song.artist, lyrics])?;
                    }
                }

                if !batch.updates.is_empty() {
                    let mut update_stmt = conn.prepare_cached(
                        "UPDATE songs SET
                            notes_fingerprint = ?2, meta_key = ?3, folder = ?4, txt_path = ?5,
                            title = ?6, artist = ?7, year = ?8, genre = ?9, language = ?10,
                            edition = ?11, duration_ms = ?12, parts = ?13, is_duet = ?14,
                            has_video = ?15, has_golden = ?16, has_vocals_stem = ?17,
                            preview_start_ms = ?18, cover_path = ?19, audio_path = ?20,
                            video_path = ?21, txt_mtime = ?22, broken_reason = ?23,
                            status = ?24, missing_since = ?25, duplicate_of = ?26,
                            creator = ?27, p1_name = ?28, p2_name = ?29, screen_color = ?30,
                            sort_title = ?31, sort_artist = ?32
                        WHERE id = ?1;"
                    )?;
                    let mut fts_stmt = conn.prepare_cached(
                        "INSERT OR REPLACE INTO songs_fts (song_id, title, artist, lyrics) VALUES (?1, ?2, ?3, ?4);"
                    )?;

                    for (song, lyrics) in &batch.updates {
                        update_stmt.execute(params![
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
                            song.creator,
                            song.p1_name,
                            song.p2_name,
                            song.screen_color,
                            song.sort_title,
                            song.sort_artist,
                        ])?;
                        fts_stmt.execute(params![song.id, song.title, song.artist, lyrics])?;
                    }
                }

                if !batch.duplicate_flags.is_empty() {
                    let mut dup_stmt = conn.prepare_cached(
                        "UPDATE songs SET status = ?2, duplicate_of = ?3 WHERE id = ?1;"
                    )?;
                    for (id, duplicate_of) in &batch.duplicate_flags {
                        let status = if duplicate_of.is_some() { "duplicate" } else { "ok" };
                        dup_stmt.execute(params![id, status, duplicate_of])?;
                    }
                }

                if !batch.missing_updates.is_empty() {
                    let mut missing_stmt = conn.prepare_cached(
                        "UPDATE songs SET status = 'missing', missing_since = ?2 WHERE id = ?1;"
                    )?;
                    for (id, missing_since) in &batch.missing_updates {
                        missing_stmt.execute(params![id, missing_since])?;
                    }
                }

                if !batch.deletes.is_empty() {
                    let mut del_stmt = conn.prepare_cached("DELETE FROM songs WHERE id = ?1;")?;
                    let mut del_fts = conn.prepare_cached("DELETE FROM songs_fts WHERE song_id = ?1;")?;
                    for id in &batch.deletes {
                        del_stmt.execute(params![id])?;
                        del_fts.execute(params![id])?;
                    }
                }

                Ok(())
            })();

            match res {
                Ok(()) => {
                    conn.execute("COMMIT;", [])?;
                    Ok(())
                }
                Err(err) => {
                    let _ = conn.execute("ROLLBACK;", []);
                    Err(err)
                }
            }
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
                    duplicate_of = ?26,
                    creator = ?27,
                    p1_name = ?28,
                    p2_name = ?29,
                    screen_color = ?30,
                    sort_title = ?31,
                    sort_artist = ?32,
                    stems_by = ?33,
                    stems_skipped = ?34,
                    stems_bytes = ?35,
                    stems_vocals_file = ?36,
                    stems_instrumental_file = ?37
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
                    song.creator,
                    song.p1_name,
                    song.p2_name,
                    song.screen_color,
                    song.sort_title,
                    song.sort_artist,
                    song.stems_by,
                    song.stems_skipped as i32,
                    song.stems_bytes as i64,
                    song.stems_vocals_file.clone(),
                    song.stems_instrumental_file.clone(),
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
                    broken_reason, status, missing_since, duplicate_of,
                    creator, p1_name, p2_name, screen_color, sort_title, sort_artist,
                    stems_by, stems_skipped, stems_bytes, stems_vocals_file, stems_instrumental_file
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
                    broken_reason, status, missing_since, duplicate_of,
                    creator, p1_name, p2_name, screen_color, sort_title, sort_artist,
                    stems_by, stems_skipped, stems_bytes, stems_vocals_file, stems_instrumental_file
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
                    broken_reason, status, missing_since, duplicate_of,
                    creator, p1_name, p2_name, screen_color, sort_title, sort_artist,
                    stems_by, stems_skipped, stems_bytes, stems_vocals_file, stems_instrumental_file
                FROM songs ORDER BY sort_title ASC, sort_artist ASC;",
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

    pub(crate) fn row_to_song_record(row: &rusqlite::Row) -> rusqlite::Result<SongRecord> {
        let is_duet_int: i32 = row.get(13)?;
        let has_video_int: i32 = row.get(14)?;
        let has_golden_int: i32 = row.get(15)?;
        let has_vocals_int: i32 = row.get(16)?;
        let status_str: String = row.get(24)?;
        let stems_skipped_int: i32 = row.get(34)?;
        let stems_bytes_int: i64 = row.get(35)?;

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
            creator: row.get(27)?,
            p1_name: row.get(28)?,
            p2_name: row.get(29)?,
            screen_color: row.get(30)?,
            sort_title: row.get(31)?,
            sort_artist: row.get(32)?,
            stems_by: row.get(33)?,
            stems_skipped: stems_skipped_int != 0,
            stems_bytes: stems_bytes_int.max(0) as u64,
            stems_vocals_file: row.get(36)?,
            stems_instrumental_file: row.get(37)?,
        })
    }

    // -------------------------------------------------------------------------
    // Full-Text Search (FTS5 + Trigram)
    // -------------------------------------------------------------------------

    pub fn index_song_fts(
        &self,
        song_id: &str,
        title: &str,
        artist: &str,
        lyrics: &str,
    ) -> Result<(), StoreError> {
        let song_id = song_id.to_string();
        let title = title.to_string();
        let artist = artist.to_string();
        let lyrics = lyrics.to_string();

        self.with_conn(move |conn| {
            // Remove any existing entry for this song
            conn.execute(
                "DELETE FROM songs_fts WHERE song_id = ?1;",
                params![song_id],
            )?;
            conn.execute(
                "DELETE FROM songs_trigram WHERE song_id = ?1;",
                params![song_id],
            )?;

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
                let mut stmt = conn
                    .prepare("SELECT DISTINCT song_id FROM songs_fts WHERE songs_fts MATCH ?1;")?;
                let rows = stmt.query_map(params![match_expr], |r| r.get::<_, String>(0))?;
                for id in rows.flatten() {
                    matched_ids.push(id);
                }
            }

            // 2. Trigram query for substring search
            if clean_query.chars().count() >= 3 {
                let mut tri_stmt = conn.prepare(
                    "SELECT DISTINCT song_id FROM songs_trigram WHERE songs_trigram MATCH ?1;",
                )?;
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

    pub fn rebind_mic(
        &self,
        number: u32,
        new_device_id: &str,
        new_device_name: &str,
    ) -> Result<bool, StoreError> {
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

    pub fn update_mic_input(
        &self,
        number: u32,
        device_id: &str,
        device_name: &str,
        channel: u32,
    ) -> Result<bool, StoreError> {
        let device_id = device_id.to_string();
        let device_name = device_name.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute(
                "UPDATE mics SET device_id = ?1, device_name = ?2, channel = ?3 WHERE number = ?4;",
                params![device_id, device_name, channel, number],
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
                tx.execute(
                    "UPDATE mics SET number = ?1 WHERE number = ?2;",
                    params![a, b],
                )?;
                tx.execute("UPDATE mics SET number = ?1 WHERE number = -1;", params![b])?;
            } else if has_a {
                tx.execute(
                    "UPDATE mics SET number = ?1 WHERE number = ?2;",
                    params![b, a],
                )?;
            } else if has_b {
                tx.execute(
                    "UPDATE mics SET number = ?1 WHERE number = ?2;",
                    params![a, b],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    // -------------------------------------------------------------------------
    // Video Bars Table
    // -------------------------------------------------------------------------

    /// The black bars measured in a video file, as (x, y) shares of its width and height, if
    /// the file is still the one measured (same size and modification time).
    pub fn get_video_bars(
        &self,
        path: &str,
        size: i64,
        mtime_ms: i64,
    ) -> Result<Option<(f64, f64)>, StoreError> {
        let path = path.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT bars_x, bars_y FROM video_bars WHERE path = ?1 AND size = ?2 AND mtime_ms = ?3;",
            )?;
            let mut rows = stmt.query(params![path, size, mtime_ms])?;
            if let Some(row) = rows.next()? {
                Ok(Some((row.get(0)?, row.get(1)?)))
            } else {
                Ok(None)
            }
        })
    }

    /// Keeps a video file's measured bars, replacing an older measurement of the same path.
    pub fn set_video_bars(
        &self,
        path: &str,
        size: i64,
        mtime_ms: i64,
        bars_x: f64,
        bars_y: f64,
    ) -> Result<(), StoreError> {
        let path = path.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO video_bars (path, size, mtime_ms, bars_x, bars_y) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(path) DO UPDATE SET
                   size = excluded.size, mtime_ms = excluded.mtime_ms,
                   bars_x = excluded.bars_x, bars_y = excluded.bars_y;",
                params![path, size, mtime_ms, bars_x, bars_y],
            )?;
            Ok(())
        })
    }

    // -------------------------------------------------------------------------
    // Device Latencies Table
    // -------------------------------------------------------------------------

    pub fn get_device_latency(&self, device_id: &str) -> Result<Option<i64>, StoreError> {
        let device_id = device_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt =
                conn.prepare("SELECT latency_ms FROM device_latencies WHERE device_id = ?1;")?;
            let mut rows = stmt.query(params![device_id])?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get(0)?))
            } else {
                Ok(None)
            }
        })
    }

    pub fn get_device_latency_and_calibrated(
        &self,
        device_id: &str,
    ) -> Result<(i64, bool), StoreError> {
        let device_id = device_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT latency_ms, calibrated FROM device_latencies WHERE device_id = ?1;",
            )?;
            let mut rows = stmt.query(params![device_id])?;
            if let Some(row) = rows.next()? {
                let ms: i64 = row.get(0)?;
                let cal: i32 = row.get(1).unwrap_or(0);
                Ok((ms, cal != 0))
            } else {
                Ok((50, false))
            }
        })
    }

    pub fn set_device_latency(
        &self,
        device_id: &str,
        latency_ms: i64,
        calibrated: Option<bool>,
    ) -> Result<(), StoreError> {
        let device_id = device_id.to_string();
        self.with_conn(move |conn| {
            let default_calibrated = calibrated.unwrap_or(false) as i32;
            let explicit_calibrated = calibrated.map(|c| c as i32);
            conn.execute(
                "INSERT INTO device_latencies (device_id, latency_ms, calibrated) VALUES (?1, ?2, ?3)
                 ON CONFLICT(device_id) DO UPDATE SET
                   latency_ms = excluded.latency_ms,
                   calibrated = COALESCE(?4, device_latencies.calibrated);",
                params![device_id, latency_ms, default_calibrated, explicit_calibrated],
            )?;
            Ok(())
        })
    }

    pub fn rebind_device_latency(
        &self,
        old_device_id: &str,
        new_device_id: &str,
    ) -> Result<(), StoreError> {
        let old = old_device_id.to_string();
        let new = new_device_id.to_string();
        self.with_conn(move |conn| {
            let row: Option<(i64, i32)> = conn
                .query_row(
                    "SELECT latency_ms, calibrated FROM device_latencies WHERE device_id = ?1;",
                    params![old],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;

            if let Some((lat, cal)) = row {
                conn.execute(
                    "INSERT INTO device_latencies (device_id, latency_ms, calibrated) VALUES (?1, ?2, ?3)
                     ON CONFLICT(device_id) DO UPDATE SET
                       latency_ms = excluded.latency_ms,
                       calibrated = excluded.calibrated;",
                    params![new, lat, cal],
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
            let count = conn.execute(
                "DELETE FROM favorites WHERE song_id = ?1;",
                params![song_id],
            )?;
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
            let mut stmt =
                conn.prepare("SELECT song_id, added_at FROM favorites ORDER BY added_at DESC;")?;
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

    pub fn save_song_key(&self, song_id: &str, key: i32) -> Result<(), StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO song_prefs (song_id, last_key, play_count)
                 VALUES (?1, ?2, 0)
                 ON CONFLICT(song_id) DO UPDATE SET last_key = ?2;",
                params![song_id, key],
            )?;
            Ok(())
        })
    }

    /// Get Ready's setup, for the next song: the running session's, or the one for singing without a session.
    pub fn save_last_setup(&self, slots: &[GetReadySlot]) -> Result<(), StoreError> {
        let slots = slots.to_vec();
        self.with_conn(move |conn| {
            let tx = conn.transaction()?;
            let table = setup_table(&tx)?;
            tx.execute(&format!("DELETE FROM {table};"), [])?;
            {
                let mut stmt = tx.prepare(&format!(
                    "INSERT INTO {table} (slot_index, mic_number, part_index, singer, difficulty)
                     VALUES (?1, ?2, ?3, ?4, ?5);",
                ))?;
                for (idx, slot) in slots.iter().enumerate() {
                    stmt.execute(params![
                        idx as i64,
                        slot.mic_number,
                        slot.part_index as i64,
                        slot.singer,
                        slot.difficulty.as_str(),
                    ])?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn get_last_setup(&self) -> Result<Option<Vec<GetReadySlot>>, StoreError> {
        self.with_conn(|conn| {
            let table = setup_table(conn)?;
            let mut stmt = conn.prepare(&format!(
                "SELECT mic_number, part_index, singer, difficulty FROM {table} ORDER BY slot_index ASC;",
            ))?;
            let rows = stmt.query_map([], |row| {
                let mic_number: u32 = row.get(0)?;
                let part_index: usize = row.get::<_, i64>(1)? as usize;
                let singer: Option<String> = row.get(2)?;
                let diff_str: String = row.get(3)?;
                let difficulty = match diff_str.to_lowercase().as_str() {
                    "easy" => Difficulty::Easy,
                    "hard" => Difficulty::Hard,
                    _ => Difficulty::Normal,
                };
                Ok(GetReadySlot {
                    mic_number,
                    part_index,
                    singer,
                    difficulty,
                })
            })?;

            let mut slots = Vec::new();
            for r in rows {
                slots.push(r?);
            }
            if slots.is_empty() {
                Ok(None)
            } else {
                Ok(Some(slots))
            }
        })
    }

    /// The names to pick from, whoever sang last first: the running session's people, or the names used without a
    /// session. The other `names_` functions keep to the same people.
    pub fn names_list(&self) -> Result<Vec<String>, StoreError> {
        self.with_conn(|conn| {
            if let Some(session) = sessions::running(conn)? {
                let mut stmt = conn.prepare(
                    "SELECT name FROM session_singers WHERE session_id = ?1 AND is_here = 1
                     ORDER BY last_used_at DESC, name;",
                )?;
                let rows = stmt.query_map(params![session], |row| row.get(0))?;
                return Ok(rows.collect::<Result<_, _>>()?);
            }
            let mut stmt =
                conn.prepare("SELECT name FROM singer_names ORDER BY last_used_at DESC;")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            let mut list = Vec::new();
            for r in rows {
                list.push(r?);
            }
            Ok(list)
        })
    }

    pub fn names_add(&self, name: &str) -> Result<(), StoreError> {
        let trimmed: String = name.trim().chars().take(24).collect();
        if trimmed.is_empty() {
            return Ok(());
        }
        self.with_conn(move |conn| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64;
            if let Some(session) = sessions::running(conn)? {
                return Ok(sessions::join(conn, &session, &trimmed, now)?);
            }
            conn.execute(
                "INSERT INTO singer_names (name, last_used_at)
                 VALUES (?1, ?2)
                 ON CONFLICT(name) DO UPDATE SET last_used_at = ?2, name = ?1;",
                params![trimmed, now],
            )?;
            Ok(())
        })
    }

    /// Every name that has an emoji, with it (names without one aren't listed).
    pub fn names_emojis(&self) -> Result<Vec<(String, String)>, StoreError> {
        self.with_conn(|conn| {
            if let Some(session) = sessions::running(conn)? {
                let mut stmt = conn.prepare(
                    "SELECT name, emoji FROM session_singers
                     WHERE session_id = ?1 AND emoji IS NOT NULL AND emoji != '';",
                )?;
                let rows =
                    stmt.query_map(params![session], |row| Ok((row.get(0)?, row.get(1)?)))?;
                return Ok(rows.collect::<Result<_, _>>()?);
            }
            let mut stmt = conn.prepare(
                "SELECT name, emoji FROM singer_names WHERE emoji IS NOT NULL AND emoji != '';",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            let mut list = Vec::new();
            for r in rows {
                list.push(r?);
            }
            Ok(list)
        })
    }

    /// Gives a name its emoji, or takes it away (None or empty). A name not on the list yet is added. An emoji is a
    /// few characters at most (a flag or a family is several code points).
    pub fn names_set_emoji(&self, name: &str, emoji: Option<&str>) -> Result<(), StoreError> {
        let name: String = name.trim().chars().take(24).collect();
        if name.is_empty() {
            return Ok(());
        }
        let emoji: Option<String> = emoji
            .map(|e| e.trim().chars().take(16).collect::<String>())
            .filter(|e| !e.is_empty());
        self.with_conn(move |conn| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64;
            if let Some(session) = sessions::running(conn)? {
                conn.execute(
                    "INSERT INTO session_singers (session_id, name, last_used_at, emoji)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(session_id, name) DO UPDATE SET emoji = ?4;",
                    params![session, name, now, emoji],
                )?;
                return Ok(());
            }
            conn.execute(
                "INSERT INTO singer_names (name, last_used_at, emoji)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(name) DO UPDATE SET emoji = ?3;",
                params![name, now, emoji],
            )?;
            Ok(())
        })
    }

    /// Takes a name off the name list, or someone out of the running session. Scores keep the name they were sung
    /// under.
    pub fn names_remove(&self, name: &str) -> Result<(), StoreError> {
        let name = name.to_string();
        self.with_conn(move |conn| {
            if let Some(session) = sessions::running(conn)? {
                conn.execute(
                    "UPDATE session_singers SET is_here = 0 WHERE session_id = ?1 AND name = ?2;",
                    params![session, name],
                )?;
                return Ok(());
            }
            conn.execute("DELETE FROM singer_names WHERE name = ?1;", params![name])?;
            Ok(())
        })
    }

    pub fn names_import(&self, names: &[String]) -> Result<(), StoreError> {
        let names = names.to_vec();
        self.with_conn(move |conn| {
            let tx = conn.transaction()?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64;
            {
                let mut check_stmt = tx.prepare("SELECT 1 FROM singer_names WHERE name = ?1;")?;
                let mut insert_stmt = tx.prepare(
                    "INSERT OR IGNORE INTO singer_names (name, last_used_at) VALUES (?1, ?2);",
                )?;

                for (idx, raw_name) in names.iter().enumerate() {
                    let trimmed: String = raw_name.trim().chars().take(24).collect();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let exists = check_stmt.exists(params![trimmed])?;
                    if !exists {
                        let ts = now.saturating_sub(idx as i64);
                        insert_stmt.execute(params![trimmed, ts])?;
                    }
                }
            }
            tx.commit()?;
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

    /// Atomically record song session completion: updates song_prefs and saves named slot scores in one transaction.
    pub fn finish_sing_session(
        &self,
        song_id: &str,
        key_shift: i32,
        scores_to_save: &[ScoreRecord],
    ) -> Result<(), StoreError> {
        let song_id = song_id.to_string();
        let scores_to_save = scores_to_save.to_vec();
        let now_sec = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;

        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;

            // 1. Update song_prefs: read existing, increment play_count, update last_key & last_played_at, preserve last_setup
            {
                let mut sel = tx.prepare(
                    "SELECT last_setup, play_count FROM song_prefs WHERE song_id = ?1;",
                )?;
                let mut rows = sel.query(params![song_id])?;
                let (last_setup, play_count): (Option<String>, u32) = if let Some(row) = rows.next()? {
                    (row.get(0)?, row.get::<_, u32>(1)? + 1)
                } else {
                    (None, 1)
                };

                let mut upsert = tx.prepare(
                    "INSERT INTO song_prefs (song_id, last_key, last_setup, play_count, last_played_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(song_id) DO UPDATE SET
                        last_key = excluded.last_key,
                        last_setup = excluded.last_setup,
                        play_count = excluded.play_count,
                        last_played_at = excluded.last_played_at;",
                )?;
                upsert.execute(params![
                    song_id,
                    key_shift,
                    last_setup,
                    play_count,
                    now_sec,
                ])?;
            }

            // 2. Insert scores for each named slot
            {
                let mut ins = tx.prepare(
                    "INSERT INTO scores (
                        id, song_id, played_at, mic_number, part, singer_name,
                        profile_id, is_guest, difficulty, key_shift, score,
                        notes_hit, notes_total, golden_hit, golden_total, rating
                    ) VALUES (
                        ?1, ?2, ?3, ?4, ?5, ?6,
                        ?7, ?8, ?9, ?10, ?11,
                        ?12, ?13, ?14, ?15, ?16
                    );",
                )?;

                for score in &scores_to_save {
                    ins.execute(params![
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
                    ])?;
                }
            }

            tx.commit()?;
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

    // -------------------------------------------------------------------------
    // Library Query & Shelf Helpers
    // -------------------------------------------------------------------------
}

fn get_sort_order_sql(sort: &str) -> &'static str {
    match sort {
        "relevance" | "most_sung" => {
            "ORDER BY COALESCE((SELECT sp.play_count FROM song_prefs sp WHERE sp.song_id = s.id), 0) DESC, s.sort_title ASC"
        }
        "title" => "ORDER BY s.sort_title ASC, s.sort_artist ASC",
        "artist" => "ORDER BY s.sort_artist ASC, s.sort_title ASC",
        "year_desc" | "year" => {
            "ORDER BY CASE WHEN s.year IS NULL THEN 1 ELSE 0 END, s.year DESC, s.sort_title ASC"
        }
        "year_asc" => {
            "ORDER BY CASE WHEN s.year IS NULL THEN 1 ELSE 0 END, s.year ASC, s.sort_title ASC"
        }
        "added" => "ORDER BY s.added_at DESC, s.sort_title ASC",
        "last_played" => {
            "ORDER BY (SELECT sp.last_played_at FROM song_prefs sp WHERE sp.song_id = s.id) DESC NULLS LAST, s.sort_title ASC"
        }
        _ => "ORDER BY s.sort_title ASC, s.sort_artist ASC",
    }
}

/// Which rows a shelf can hold. Songs on their way (pending) show wherever a finished song would,
/// except where they can't belong yet; failed rows show only in Downloads (doc-33 part 9).
fn shelf_status_sql(shelf: &str) -> &'static str {
    match shelf {
        "favorites" | "recent" => "s.status = 'ok'",
        DOWNLOADS_SHELF => "s.status IN ('pending', 'failed')",
        _ => "s.status IN ('ok', 'pending')",
    }
}

const DOWNLOADS_SHELF: &str = "downloads";

/// Where Get Ready's setup is kept: the running session has its own.
fn setup_table(conn: &Connection) -> rusqlite::Result<&'static str> {
    Ok(match sessions::running(conn)? {
        Some(_) => "session_setup_slots",
        None => "last_setup_slots",
    })
}

/// The best score sung on a song with a name: in the running session, or of all time without one.
fn best_score(conn: &Connection, song_id: &str) -> rusqlite::Result<Option<BestScoreInfo>> {
    let best = |row: &rusqlite::Row<'_>| {
        Ok(BestScoreInfo {
            score: row.get(0)?,
            singer_name: row.get(1)?,
            rating: row.get(2)?,
            played_at: row.get(3)?,
        })
    };
    match sessions::running(conn)? {
        Some(session) => conn.query_row(
            "SELECT s.score, s.singer_name, s.rating, r.played_at
             FROM session_scores s JOIN session_rounds r ON r.id = s.round_id
             WHERE r.session_id = ?1 AND r.song_id = ?2 AND s.singer_name IS NOT NULL
             ORDER BY s.score DESC LIMIT 1;",
            params![session, song_id],
            best,
        ),
        None => conn.query_row(
            "SELECT score, singer_name, rating, played_at FROM scores
             WHERE song_id = ?1 AND is_guest = 0 ORDER BY score DESC LIMIT 1;",
            params![song_id],
            best,
        ),
    }
    .optional()
}

/// Never sung, for a song `s`: while a session runs, not sung at that session yet (a song sung on another day is fair
/// game again); otherwise never scored and never played.
const NEVER_SUNG_SQL: &str = "CASE WHEN EXISTS (SELECT 1 FROM sessions WHERE ended_at IS NULL)
    THEN NOT EXISTS (SELECT 1 FROM session_rounds er WHERE er.song_id = s.id AND er.session_id =
        (SELECT id FROM sessions WHERE ended_at IS NULL ORDER BY started_at DESC LIMIT 1))
    ELSE NOT EXISTS (SELECT 1 FROM scores sc WHERE sc.song_id = s.id)
        AND NOT EXISTS (SELECT 1 FROM song_prefs sp WHERE sp.song_id = s.id AND sp.play_count > 0)
    END";

/// Downloads: pending rows first, then failed, each in the order they were added.
const DOWNLOADS_ORDER_SQL: &str =
    "ORDER BY CASE WHEN s.status = 'pending' THEN 0 ELSE 1 END, s.added_at ASC, s.id ASC";

fn shelf_order_sql(shelf: &str, sort: &str) -> &'static str {
    if shelf == DOWNLOADS_SHELF {
        DOWNLOADS_ORDER_SQL
    } else if shelf == "new" && sort == "relevance" {
        // New's default order is newest in first, so a song you get is first in New (doc-33 decision 29).
        get_sort_order_sql("added")
    } else {
        get_sort_order_sql(sort)
    }
}

fn build_library_where(
    _conn: &rusqlite::Connection,
    shelf: &str,
) -> Result<(String, Vec<rusqlite::types::Value>), StoreError> {
    let now = chrono::Utc::now().timestamp();
    let mut where_clauses = vec![
        shelf_status_sql(shelf).to_string(),
        "s.duplicate_of IS NULL".to_string(),
    ];
    let mut params: Vec<rusqlite::types::Value> = Vec::new();

    if shelf == "favorites" {
        where_clauses.push("EXISTS (SELECT 1 FROM favorites f WHERE f.song_id = s.id)".to_string());
    } else if shelf == "recent" {
        where_clauses.push(
            "s.id IN (SELECT s2.id FROM songs s2 JOIN song_prefs sp ON s2.id = sp.song_id WHERE s2.status = 'ok' AND s2.duplicate_of IS NULL AND sp.last_played_at IS NOT NULL ORDER BY sp.last_played_at DESC LIMIT 30)".to_string(),
        );
    } else if shelf == "new" {
        let fourteen_days_ago = now - (14 * 24 * 3600);
        where_clauses.push("s.added_at >= ?".to_string());
        params.push(fourteen_days_ago.into());
    } else if shelf == "duets" {
        where_clauses.push("s.is_duet = 1".to_string());
    } else if shelf == "never_sung" {
        where_clauses.push(NEVER_SUNG_SQL.to_string());
    } else if let Some(decade_str) = shelf.strip_prefix("decade:") {
        if let Ok(decade) = decade_str.parse::<u32>() {
            where_clauses.push("s.year >= ? AND s.year < ?".to_string());
            params.push(decade.into());
            params.push((decade + 10).into());
        }
    } else if let Some(genre) = shelf.strip_prefix("genre:") {
        where_clauses.push("LOWER(s.genre) = LOWER(?)".to_string());
        params.push(genre.to_string().into());
    } else if let Some(lang) = shelf.strip_prefix("language:") {
        where_clauses.push("LOWER(s.language) = LOWER(?)".to_string());
        params.push(lang.to_string().into());
    }

    let where_sql = if where_clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", where_clauses.join(" AND "))
    };

    Ok((where_sql, params))
}

impl Store {
    pub fn library_query(&self, args: &LibraryQueryArgs) -> Result<LibraryQueryResult, StoreError> {
        let args = args.clone();
        self.with_conn(move |conn| {
            if let Some(ref text) = args.text {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let hits = crate::search::search_catalog(conn, trimmed)?;
                    let total = hits.len() as u32;
                    if total == 0 {
                        return Ok(LibraryQueryResult {
                            songs: Vec::new(),
                            total: 0,
                        });
                    }

                    let offset = args.offset as usize;
                    let limit = args.limit as usize;
                    if offset >= hits.len() {
                        return Ok(LibraryQueryResult {
                            songs: Vec::new(),
                            total,
                        });
                    }

                    let end = (offset + limit).min(hits.len());
                    let page_hits = &hits[offset..end];

                    let page_ids: Vec<&str> =
                        page_hits.iter().map(|h| h.song_id.as_str()).collect();
                    let placeholders = (0..page_ids.len())
                        .map(|_| "?")
                        .collect::<Vec<_>>()
                        .join(",");
                    let sql = format!(
                        "SELECT
                            s.id, s.txt_path, s.title, s.artist, s.duration_ms, s.cover_path,
                            s.video_path, s.audio_path, s.has_vocals_stem, s.preview_start_ms,
                            s.genre, s.year, s.language, s.has_golden, s.is_duet, s.broken_reason,
                            EXISTS (SELECT 1 FROM favorites f WHERE f.song_id = s.id) as is_fav,
                            s.edition, s.has_video, s.p1_name, s.p2_name, s.screen_color,
                            s.download_job_id, s.status
                         FROM songs s
                         WHERE s.id IN ({});",
                        placeholders
                    );

                    let mut stmt = conn.prepare(&sql)?;
                    let mut song_map = HashMap::new();
                    let rows =
                        stmt.query_map(rusqlite::params_from_iter(page_ids.iter()), |r| {
                            let id: String = r.get(0)?;
                            let path: String = r.get(1)?;
                            let title: String = r.get(2)?;
                            let artist: String = r.get(3)?;
                            let duration_ms: f64 = r.get(4)?;
                            let cover_path: Option<String> = r.get(5)?;
                            let video_path: Option<String> = r.get(6)?;
                            let audio_path: String = r.get(7)?;
                            let has_vocals_int: i32 = r.get(8)?;
                            let preview_start_ms: Option<f64> = r.get(9)?;
                            let genre: Option<String> = r.get(10)?;
                            let year: Option<u32> = r.get(11)?;
                            let language: Option<String> = r.get(12)?;
                            let has_golden_int: i32 = r.get(13)?;
                            let is_duet_int: i32 = r.get(14)?;
                            let broken_reason: Option<String> = r.get(15)?;
                            let is_fav_int: i32 = r.get(16)?;
                            let edition: Option<String> = r.get(17)?;
                            let has_video_int: i32 = r.get(18)?;
                            let p1_name: Option<String> = r.get(19)?;
                            let p2_name: Option<String> = r.get(20)?;
                            let screen_color: Option<String> = r.get(21)?;
                            let download_job_id: Option<String> = r.get(22)?;
                            let pending = r.get::<_, String>(23)? == "pending";

                            Ok((
                                id,
                                path,
                                title,
                                artist,
                                duration_ms,
                                cover_path,
                                video_path,
                                audio_path,
                                has_vocals_int != 0,
                                preview_start_ms,
                                genre,
                                year,
                                language,
                                has_golden_int != 0,
                                is_duet_int != 0,
                                broken_reason,
                                is_fav_int != 0,
                                edition,
                                has_video_int != 0,
                                p1_name,
                                p2_name,
                                screen_color,
                                download_job_id,
                                pending,
                            ))
                        })?;

                    for item in rows {
                        let (
                            id,
                            path,
                            title,
                            artist,
                            duration_ms,
                            cover_path,
                            video_path,
                            audio_path,
                            has_vocals,
                            preview_start_ms,
                            genre,
                            year,
                            language,
                            has_golden,
                            is_duet,
                            broken_reason,
                            is_fav,
                            edition,
                            has_video,
                            p1_name,
                            p2_name,
                            screen_color,
                            download_job_id,
                            pending,
                        ) = item?;

                        let vocals = if has_vocals {
                            Some(audio_path.clone())
                        } else {
                            None
                        };
                        let preview_mp3 = Some(audio_path.clone());

                        let summary = SongSummary {
                            id: id.clone(),
                            path,
                            title,
                            artist,
                            bpm: 120.0,
                            duration_ms,
                            cover: cover_path,
                            video: video_path,
                            mp3: Some(audio_path),
                            vocals,
                            preview_mp3,
                            preview_start_ms,
                            genre,
                            year,
                            language,
                            edition,
                            has_video,
                            note_count: 0,
                            has_golden_notes: has_golden,
                            is_duet,
                            p1_name,
                            p2_name,
                            is_favorite: is_fav,
                            broken_reason,
                            screen_color,
                            download_job_id,
                            pending,
                            title_matches: Vec::new(),
                            artist_matches: Vec::new(),
                        };
                        song_map.insert(id, summary);
                    }

                    let mut songs = Vec::with_capacity(page_hits.len());
                    for hit in page_hits {
                        if let Some(mut song) = song_map.remove(&hit.song_id) {
                            song.title_matches = hit.title_matches.clone();
                            song.artist_matches = hit.artist_matches.clone();
                            songs.push(song);
                        }
                    }

                    return Ok(LibraryQueryResult { songs, total });
                }
            }

            let (where_sql, params) = build_library_where(conn, &args.shelf)?;

            // 1. Count query
            let count_sql = format!("SELECT COUNT(*) FROM songs s {}", where_sql);
            let mut count_stmt = conn.prepare(&count_sql)?;
            let total: u32 =
                count_stmt.query_row(rusqlite::params_from_iter(params.iter()), |r| r.get(0))?;

            if total == 0 {
                return Ok(LibraryQueryResult {
                    songs: Vec::new(),
                    total: 0,
                });
            }

            // 2. Order By
            let order_sql = shelf_order_sql(&args.shelf, &args.sort);

            // 3. Select query with pagination
            let select_sql = format!(
                "SELECT
                    s.id, s.txt_path, s.title, s.artist, s.duration_ms, s.cover_path,
                    s.video_path, s.audio_path, s.has_vocals_stem, s.preview_start_ms,
                    s.genre, s.year, s.language, s.has_golden, s.is_duet, s.broken_reason,
                    EXISTS (SELECT 1 FROM favorites f WHERE f.song_id = s.id) as is_fav,
                    s.edition, s.has_video, s.p1_name, s.p2_name, s.screen_color,
                            s.download_job_id, s.status
                 FROM songs s
                 {}
                 {}
                 LIMIT ? OFFSET ?;",
                where_sql, order_sql
            );

            let mut select_params = params.clone();
            select_params.push(args.limit.into());
            select_params.push(args.offset.into());

            let mut stmt = conn.prepare(&select_sql)?;
            let rows = stmt.query_map(rusqlite::params_from_iter(select_params.iter()), |r| {
                let id: String = r.get(0)?;
                let path: String = r.get(1)?;
                let title: String = r.get(2)?;
                let artist: String = r.get(3)?;
                let duration_ms: f64 = r.get(4)?;
                let cover_path: Option<String> = r.get(5)?;
                let video_path: Option<String> = r.get(6)?;
                let audio_path: String = r.get(7)?;
                let has_vocals_int: i32 = r.get(8)?;
                let preview_start_ms: Option<f64> = r.get(9)?;
                let genre: Option<String> = r.get(10)?;
                let year: Option<u32> = r.get(11)?;
                let language: Option<String> = r.get(12)?;
                let has_golden_int: i32 = r.get(13)?;
                let is_duet_int: i32 = r.get(14)?;
                let broken_reason: Option<String> = r.get(15)?;
                let is_fav_int: i32 = r.get(16)?;
                let edition: Option<String> = r.get(17)?;
                let has_video_int: i32 = r.get(18)?;
                let p1_name: Option<String> = r.get(19)?;
                let p2_name: Option<String> = r.get(20)?;
                let screen_color: Option<String> = r.get(21)?;
                let download_job_id: Option<String> = r.get(22)?;
                let pending = r.get::<_, String>(23)? == "pending";

                Ok((
                    id,
                    path,
                    title,
                    artist,
                    duration_ms,
                    cover_path,
                    video_path,
                    audio_path,
                    has_vocals_int != 0,
                    preview_start_ms,
                    genre,
                    year,
                    language,
                    has_golden_int != 0,
                    is_duet_int != 0,
                    broken_reason,
                    is_fav_int != 0,
                    edition,
                    has_video_int != 0,
                    p1_name,
                    p2_name,
                    screen_color,
                    download_job_id,
                    pending,
                ))
            })?;

            let mut songs = Vec::new();
            for item in rows {
                let (
                    id,
                    path,
                    title,
                    artist,
                    duration_ms,
                    cover_path,
                    video_path,
                    audio_path,
                    has_vocals,
                    preview_start_ms,
                    genre,
                    year,
                    language,
                    has_golden,
                    is_duet,
                    broken_reason,
                    is_fav,
                    edition,
                    has_video,
                    p1_name,
                    p2_name,
                    screen_color,
                    download_job_id,
                    pending,
                ) = item?;

                let vocals = if has_vocals {
                    Some(audio_path.clone())
                } else {
                    None
                };
                let preview_mp3 = Some(audio_path.clone());

                songs.push(SongSummary {
                    id,
                    path,
                    title,
                    artist,
                    bpm: 120.0,
                    duration_ms,
                    cover: cover_path,
                    video: video_path,
                    mp3: Some(audio_path),
                    vocals,
                    preview_mp3,
                    preview_start_ms,
                    genre,
                    year,
                    language,
                    edition,
                    has_video,
                    note_count: 0,
                    has_golden_notes: has_golden,
                    is_duet,
                    p1_name,
                    p2_name,
                    is_favorite: is_fav,
                    broken_reason,
                    screen_color,
                    download_job_id,
                    pending,
                    title_matches: Vec::new(),
                    artist_matches: Vec::new(),
                });
            }

            Ok(LibraryQueryResult { songs, total })
        })
    }

    pub fn library_sections(
        &self,
        args: &LibrarySectionArgs,
    ) -> Result<Vec<LibrarySection>, StoreError> {
        let args = args.clone();
        self.with_conn(move |conn| {
            if args.shelf == DOWNLOADS_SHELF {
                return Ok(Vec::new());
            }
            let (where_sql, params) = build_library_where(conn, &args.shelf)?;

            match args.sort.as_str() {
                "relevance" | "most_sung" | "last_played" => Ok(Vec::new()),
                "title" => {
                    let sql = format!(
                        "SELECT
                            CASE
                                WHEN UPPER(SUBSTR(s.sort_title, 1, 1)) BETWEEN 'A' AND 'Z'
                                THEN UPPER(SUBSTR(s.sort_title, 1, 1))
                                ELSE '#'
                            END AS sec,
                            COUNT(*) AS cnt
                         FROM songs s
                         {}
                         GROUP BY sec
                         ORDER BY CASE WHEN sec = '#' THEN 0 ELSE 1 END, sec ASC;",
                        where_sql
                    );
                    let mut stmt = conn.prepare(&sql)?;
                    let rows = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?))
                    })?;

                    let mut sections = Vec::new();
                    let mut offset = 0;
                    for row in rows {
                        let (label, count) = row?;
                        sections.push(LibrarySection { label, offset, count });
                        offset += count;
                    }
                    Ok(sections)
                }
                "artist" => {
                    let sql = format!(
                        "SELECT
                            CASE
                                WHEN UPPER(SUBSTR(s.sort_artist, 1, 1)) BETWEEN 'A' AND 'Z'
                                THEN UPPER(SUBSTR(s.sort_artist, 1, 1))
                                ELSE '#'
                            END AS sec,
                            COUNT(*) AS cnt
                         FROM songs s
                         {}
                         GROUP BY sec
                         ORDER BY CASE WHEN sec = '#' THEN 0 ELSE 1 END, sec ASC;",
                        where_sql
                    );
                    let mut stmt = conn.prepare(&sql)?;
                    let rows = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?))
                    })?;

                    let mut sections = Vec::new();
                    let mut offset = 0;
                    for row in rows {
                        let (label, count) = row?;
                        sections.push(LibrarySection { label, offset, count });
                        offset += count;
                    }
                    Ok(sections)
                }
                "year_desc" | "year" => {
                    let sql = format!(
                        "SELECT
                            CASE
                                WHEN s.year IS NOT NULL THEN (s.year / 10 * 10) || 's'
                                ELSE 'Unknown year'
                            END AS sec,
                            CASE WHEN s.year IS NOT NULL THEN (s.year / 10 * 10) ELSE -1 END AS dec_val,
                            COUNT(*) AS cnt
                         FROM songs s
                         {}
                         GROUP BY sec, dec_val
                         ORDER BY CASE WHEN dec_val = -1 THEN 0 ELSE 1 END DESC, dec_val DESC;",
                        where_sql
                    );
                    let mut stmt = conn.prepare(&sql)?;
                    let rows = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, u32>(2)?))
                    })?;

                    let mut sections = Vec::new();
                    let mut offset = 0;
                    for row in rows {
                        let (label, count) = row?;
                        sections.push(LibrarySection { label, offset, count });
                        offset += count;
                    }
                    Ok(sections)
                }
                "year_asc" => {
                    let sql = format!(
                        "SELECT
                            CASE
                                WHEN s.year IS NOT NULL THEN (s.year / 10 * 10) || 's'
                                ELSE 'Unknown year'
                            END AS sec,
                            CASE WHEN s.year IS NOT NULL THEN (s.year / 10 * 10) ELSE 999999 END AS dec_val,
                            COUNT(*) AS cnt
                         FROM songs s
                         {}
                         GROUP BY sec, dec_val
                         ORDER BY CASE WHEN dec_val = 999999 THEN 1 ELSE 0 END ASC, dec_val ASC;",
                        where_sql
                    );
                    let mut stmt = conn.prepare(&sql)?;
                    let rows = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, u32>(2)?))
                    })?;

                    let mut sections = Vec::new();
                    let mut offset = 0;
                    for row in rows {
                        let (label, count) = row?;
                        sections.push(LibrarySection { label, offset, count });
                        offset += count;
                    }
                    Ok(sections)
                }
                "added" => {
                    let now = chrono::Utc::now().timestamp();
                    let seven_days_ago = now - 7 * 86400;
                    let thirty_days_ago = now - 30 * 86400;
                    let sql = format!(
                        "SELECT
                            CASE
                                WHEN s.added_at >= {} THEN 1
                                WHEN s.added_at >= {} THEN 2
                                ELSE 3
                            END AS grp,
                            COUNT(*) AS cnt
                         FROM songs s
                         {}
                         GROUP BY grp
                         ORDER BY grp ASC;",
                        seven_days_ago, thirty_days_ago, where_sql
                    );
                    let mut stmt = conn.prepare(&sql)?;
                    let rows = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| {
                        Ok((r.get::<_, i32>(0)?, r.get::<_, u32>(1)?))
                    })?;

                    let mut sections = Vec::new();
                    let mut offset = 0;
                    for row in rows {
                        let (grp, count) = row?;
                        let label = match grp {
                            1 => "This week",
                            2 => "This month",
                            _ => "Earlier",
                        };
                        sections.push(LibrarySection {
                            label: label.to_string(),
                            offset,
                            count,
                        });
                        offset += count;
                    }
                    Ok(sections)
                }
                _ => Ok(Vec::new()),
            }
        })
    }

    pub fn library_song_position(
        &self,
        args: &LibraryPositionArgs,
    ) -> Result<Option<u32>, StoreError> {
        let args = args.clone();
        self.with_conn(move |conn| {
            let (where_sql, mut params) = build_library_where(conn, &args.shelf)?;
            let order_sql = shelf_order_sql(&args.shelf, &args.sort);

            let sql = format!(
                "SELECT pos FROM (
                    SELECT s.id, ROW_NUMBER() OVER ({}) - 1 as pos
                    FROM songs s
                    {}
                ) WHERE id = ?;",
                order_sql, where_sql
            );
            params.push(args.song_id.into());

            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query(rusqlite::params_from_iter(params.iter()))?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get(0)?))
            } else {
                Ok(None)
            }
        })
    }

    pub fn library_random_song(
        &self,
        shelf: &str,
        current_song_id: Option<&str>,
    ) -> Result<Option<String>, StoreError> {
        let shelf = shelf.to_string();
        let current_id = current_song_id.map(|s| s.to_string());
        self.with_conn(move |conn| {
            let (mut where_sql, mut params) = build_library_where(conn, &shelf)?;
            if where_sql.is_empty() {
                where_sql = "WHERE s.broken_reason IS NULL".to_string();
            } else {
                where_sql.push_str(" AND s.broken_reason IS NULL");
            }
            where_sql.push_str(" AND s.status = 'ok'");
            if let Some(ref cid) = current_id {
                where_sql.push_str(" AND s.id != ?");
                params.push(cid.clone().into());
            }

            let sql = format!(
                "SELECT s.id FROM songs s {} ORDER BY RANDOM() LIMIT 1;",
                where_sql
            );
            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query(rusqlite::params_from_iter(params.iter()))?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get(0)?))
            } else {
                Ok(None)
            }
        })
    }

    pub fn library_shelves(&self) -> Result<Vec<ShelfInfo>, StoreError> {
        self.with_conn(|conn| {
            let now = chrono::Utc::now().timestamp();
            let fourteen_days_ago = now - (14 * 24 * 3600);

            let mut shelves = Vec::new();

            // 1. All
            let all_count: u32 = conn.query_row(
                "SELECT COUNT(*) FROM songs WHERE status IN ('ok', 'pending') AND duplicate_of IS NULL;",
                [],
                |r| r.get(0),
            )?;
            shelves.push(ShelfInfo {
                id: "all".to_string(),
                label: "All songs".to_string(),
                count: all_count,
            });

            // 2. Favorites
            let fav_count: u32 = conn.query_row(
                "SELECT COUNT(*) FROM songs s JOIN favorites f ON s.id = f.song_id WHERE s.status = 'ok' AND s.duplicate_of IS NULL;",
                [],
                |r| r.get(0),
            )?;
            shelves.push(ShelfInfo {
                id: "favorites".to_string(),
                label: "Favorites".to_string(),
                count: fav_count,
            });

            // 3. Recent (last 30 played)
            let recent_count: u32 = conn.query_row(
                "SELECT COUNT(*) FROM (
                    SELECT s.id FROM songs s JOIN song_prefs sp ON s.id = sp.song_id
                    WHERE s.status = 'ok' AND s.duplicate_of IS NULL AND sp.last_played_at IS NOT NULL
                    ORDER BY sp.last_played_at DESC
                    LIMIT 30
                );",
                [],
                |r| r.get(0),
            )?;
            shelves.push(ShelfInfo {
                id: "recent".to_string(),
                label: "Recently played".to_string(),
                count: recent_count,
            });

            // 4. New (added in last 14 days)
            let new_count: u32 = conn.query_row(
                "SELECT COUNT(*) FROM songs WHERE status IN ('ok', 'pending') AND duplicate_of IS NULL AND added_at >= ?1;",
                params![fourteen_days_ago],
                |r| r.get(0),
            )?;
            shelves.push(ShelfInfo {
                id: "new".to_string(),
                label: "New".to_string(),
                count: new_count,
            });

            // 5. Duets
            let duets_count: u32 = conn.query_row(
                "SELECT COUNT(*) FROM songs WHERE status IN ('ok', 'pending') AND duplicate_of IS NULL AND is_duet = 1;",
                [],
                |r| r.get(0),
            )?;
            shelves.push(ShelfInfo {
                id: "duets".to_string(),
                label: "Duets".to_string(),
                count: duets_count,
            });

            // 6. Never sung
            let never_count: u32 = conn.query_row(
                &format!(
                    "SELECT COUNT(*) FROM songs s
                     WHERE s.status IN ('ok', 'pending') AND s.duplicate_of IS NULL AND {NEVER_SUNG_SQL};"
                ),
                [],
                |r| r.get(0),
            )?;
            shelves.push(ShelfInfo {
                id: "never_sung".to_string(),
                label: "Never sung".to_string(),
                count: never_count,
            });

            // 7. Decades
            {
                let mut stmt = conn.prepare(
                    "SELECT (year / 10) * 10 AS dec, COUNT(*)
                     FROM songs WHERE year IS NOT NULL AND status IN ('ok', 'pending') AND duplicate_of IS NULL
                     GROUP BY dec ORDER BY dec ASC;",
                )?;
                let rows = stmt.query_map([], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, u32>(1)?)))?;
                for item in rows.flatten() {
                    let (dec, count) = item;
                    shelves.push(ShelfInfo {
                        id: format!("decade:{}", dec),
                        label: format!("{}s", dec),
                        count,
                    });
                }
            }

            // 8. Genres
            {
                let mut stmt = conn.prepare(
                    "SELECT genre, COUNT(*) FROM songs
                     WHERE genre IS NOT NULL AND TRIM(genre) != '' AND status IN ('ok', 'pending') AND duplicate_of IS NULL
                     GROUP BY LOWER(genre) ORDER BY COUNT(*) DESC, genre ASC LIMIT 20;",
                )?;
                let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?;
                for item in rows.flatten() {
                    let (genre, count) = item;
                    shelves.push(ShelfInfo {
                        id: format!("genre:{}", genre),
                        label: genre,
                        count,
                    });
                }
            }

            // 9. Languages
            {
                let mut stmt = conn.prepare(
                    "SELECT language, COUNT(*) FROM songs
                     WHERE language IS NOT NULL AND TRIM(language) != '' AND status IN ('ok', 'pending') AND duplicate_of IS NULL
                     GROUP BY LOWER(language) ORDER BY COUNT(*) DESC, language ASC LIMIT 10;",
                )?;
                let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?;
                for item in rows.flatten() {
                    let (lang, count) = item;
                    shelves.push(ShelfInfo {
                        id: format!("language:{}", lang),
                        label: lang,
                        count,
                    });
                }
            }

            // 10. Downloads: last, and only while something waits, comes in or failed.
            let downloads_count: u32 = conn.query_row(
                "SELECT COUNT(*) FROM songs WHERE status IN ('pending', 'failed');",
                [],
                |r| r.get(0),
            )?;
            if downloads_count > 0 {
                shelves.push(ShelfInfo {
                    id: DOWNLOADS_SHELF.to_string(),
                    label: "Downloads".to_string(),
                    count: downloads_count,
                });
            }

            Ok(shelves)
        })
    }

    pub fn library_letters(&self, shelf: &str, sort: &str) -> Result<Vec<String>, StoreError> {
        let _shelf = shelf.to_string();
        let sort = sort.to_string();
        self.with_conn(move |conn| {
            let field = if sort == "artist" { "s.artist" } else { "s.title" };
            let query_sql = format!(
                "SELECT DISTINCT UPPER(SUBSTR({}, 1, 1)) FROM songs s WHERE s.status IN ('ok', 'pending') AND s.duplicate_of IS NULL;",
                field
            );
            let mut stmt = conn.prepare(&query_sql)?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            let mut letters = std::collections::BTreeSet::new();
            let mut has_special = false;
            for letter in rows.flatten() {
                if let Some(ch) = letter.chars().next() {
                    if ch.is_ascii_alphabetic() {
                        letters.insert(ch.to_string());
                    } else {
                        has_special = true;
                    }
                }
            }
            let mut result = Vec::new();
            if has_special {
                result.push("#".to_string());
            }
            result.extend(letters);
            Ok(result)
        })
    }

    pub fn library_song(&self, id: &str) -> Result<Option<SongDetail>, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let song_opt = {
                let mut stmt = conn.prepare(
                    "SELECT
                        id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                        year, genre, language, edition, duration_ms, parts, is_duet,
                        has_video, has_golden, has_vocals_stem, preview_start_ms,
                        cover_path, audio_path, video_path, txt_mtime, added_at,
                        broken_reason, status, missing_since, duplicate_of,
                        creator, p1_name, p2_name, screen_color, sort_title, sort_artist,
                        stems_by, stems_skipped, stems_bytes, stems_vocals_file, stems_instrumental_file
                    FROM songs WHERE id = ?1;",
                )?;
                let mut rows = stmt.query(params![id])?;
                if let Some(row) = rows.next()? {
                    Some(Self::row_to_song_record(row)?)
                } else {
                    None
                }
            };

            let song = match song_opt {
                Some(s) => s,
                None => return Ok(None),
            };

            let best_score = best_score(conn, &id)?;

            // Check if favorite
            let is_favorite: bool = {
                let mut stmt = conn.prepare("SELECT 1 FROM favorites WHERE song_id = ?1;")?;
                stmt.exists(params![id])?
            };

            // Query play count
            let play_count: u32 = conn
                .query_row(
                    "SELECT play_count FROM song_prefs WHERE song_id = ?1;",
                    params![id],
                    |r| r.get(0),
                )
                .unwrap_or(0);

            Ok(Some(SongDetail {
                song,
                best_score,
                is_favorite,
                warnings: Vec::new(),
                play_count,
            }))
        })
    }

    pub fn favorite_set(&self, song_id: &str, on: bool) -> Result<(), StoreError> {
        let song_id = song_id.to_string();
        self.with_conn(move |conn| {
            if on {
                let now = chrono::Utc::now().timestamp();
                conn.execute(
                    "INSERT INTO favorites (song_id, added_at) VALUES (?1, ?2) ON CONFLICT(song_id) DO NOTHING;",
                    params![song_id, now],
                )?;
            } else {
                conn.execute("DELETE FROM favorites WHERE song_id = ?1;", params![song_id])?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_video_bars_kept_per_file_version() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.get_video_bars("/v.mp4", 10, 20).unwrap(), None);
        store
            .set_video_bars("/v.mp4", 10, 20, 0.0117, 0.0278)
            .unwrap();
        assert_eq!(
            store.get_video_bars("/v.mp4", 10, 20).unwrap(),
            Some((0.0117, 0.0278))
        );
        // A changed file is not the one measured.
        assert_eq!(store.get_video_bars("/v.mp4", 11, 20).unwrap(), None);
        assert_eq!(store.get_video_bars("/v.mp4", 10, 21).unwrap(), None);
        store.set_video_bars("/v.mp4", 11, 21, 0.0, 0.125).unwrap();
        assert_eq!(
            store.get_video_bars("/v.mp4", 11, 21).unwrap(),
            Some((0.0, 0.125))
        );
        assert_eq!(store.get_video_bars("/v.mp4", 10, 20).unwrap(), None);
    }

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

        // 2b. Song sources
        assert_eq!(store.get_all_song_sources().unwrap().len(), 0);
        store
            .add_song_source("usdb", "1234", "song-uuid-1", 1000)
            .unwrap();
        assert_eq!(
            store.get_song_source("usdb", "1234").unwrap().as_deref(),
            Some("song-uuid-1")
        );
        assert_eq!(store.get_song_source("usdb", "9999").unwrap(), None);
        assert_eq!(
            store
                .get_song_sources_for_song("song-uuid-1")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(store.get_all_song_sources().unwrap().len(), 1);
        assert!(store.remove_song_source("usdb", "1234").unwrap());
        assert_eq!(store.get_song_source("usdb", "1234").unwrap(), None);
        assert!(!store.remove_song_source("usdb", "1234").unwrap());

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
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: Some("bohemian rhapsody".to_string()),
            sort_artist: Some("queen".to_string()),
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };

        store.insert_song(&song).unwrap();

        let fetched = store
            .get_song("song-uuid-1")
            .unwrap()
            .expect("song must exist");
        assert_eq!(fetched.title, "Bohemian Rhapsody");
        assert_eq!(fetched.artist, "Queen");
        assert_eq!(fetched.notes_fingerprint, "fp12345");
        assert_eq!(fetched.status, SongStatus::Ok);

        let fetched_by_path = store
            .get_song_by_path("/songs/queen/song.txt")
            .unwrap()
            .expect("must find by path");
        assert_eq!(fetched_by_path.id, "song-uuid-1");

        // Update song
        let mut updated_song = fetched.clone();
        updated_song.title = "Bohemian Rhapsody (2011 Remaster)".to_string();
        store.update_song(&updated_song).unwrap();
        assert_eq!(
            store.get_song("song-uuid-1").unwrap().unwrap().title,
            "Bohemian Rhapsody (2011 Remaster)"
        );

        // 4. FTS search
        store
            .index_song_fts(
                &song.id,
                "Bohemian Rhapsody",
                "Queen",
                "Is this the real life? Is this just fantasy?",
            )
            .unwrap();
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
        store
            .rebind_mic(1, "usb-mic-999", "USB Audio Device (New)")
            .unwrap();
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
        store.set_device_latency("usb-mic-456", 45, None).unwrap();
        assert_eq!(store.get_device_latency("usb-mic-456").unwrap(), Some(45));
        assert_eq!(store.get_device_latency("unknown").unwrap(), None);

        // Rebind device latency
        store
            .rebind_device_latency("usb-mic-456", "usb-mic-456-rebound")
            .unwrap();
        assert_eq!(
            store.get_device_latency("usb-mic-456-rebound").unwrap(),
            Some(45)
        );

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
        let fetched_prefs = store
            .get_song_prefs("song-uuid-1")
            .unwrap()
            .expect("prefs exist");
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
        assert!(settings.video_default);
        assert!(!settings.reduce_motion);
        assert_eq!(
            settings.confirm_button,
            crate::settings::ConfirmButton::Auto
        );
        assert!((settings.ui_sfx_volume - 0.8).abs() < 1e-4);
        assert!(settings.line_ratings);
        assert!((settings.music_volume - 1.0).abs() < 1e-4);
        assert!((settings.voice_volume - 0.5).abs() < 1e-4);
        assert!((settings.guide_vocal_volume - 0.5).abs() < 1e-4);
        assert_eq!(settings.lane_mode, crate::settings::LaneMode::Part);
        assert_eq!(settings.window_mode, crate::settings::WindowMode::Windowed);
    }

    #[test]
    fn test_lane_mode_default_and_persists_across_restart() {
        let temp = tempfile::tempdir().unwrap();
        let db_path = temp.path().join("encore_test.db");

        // 1. Initial open: defaults to part
        {
            let store = Store::open(&db_path).unwrap();
            let settings = store.get_settings().unwrap();
            assert_eq!(settings.lane_mode, crate::settings::LaneMode::Part);

            // Update to mic
            let patch = SettingsPatch {
                lane_mode: Some(crate::settings::LaneMode::Mic),
                ..Default::default()
            };
            let updated = store.update_settings(&patch).unwrap();
            assert_eq!(updated.lane_mode, crate::settings::LaneMode::Mic);
        }

        // 2. Re-open (simulate app restart): mic survives
        {
            let store = Store::open(&db_path).unwrap();
            let loaded = store.get_settings().unwrap();
            assert_eq!(loaded.lane_mode, crate::settings::LaneMode::Mic);
        }
    }

    #[test]
    fn test_settings_patch_and_update() {
        let store = Store::open_in_memory().unwrap();
        let patch = SettingsPatch {
            ui_sfx_volume: Some(0.4),
            window_mode: Some(crate::settings::WindowMode::Fullscreen),
            ..Default::default()
        };
        let updated = store.update_settings(&patch).unwrap();
        assert!((updated.ui_sfx_volume - 0.4).abs() < 1e-4);
        assert_eq!(updated.window_mode, crate::settings::WindowMode::Fullscreen);
        // Untouched fields maintain defaults
        assert!(updated.video_default);

        // Verify persisted
        let loaded = store.get_settings().unwrap();
        assert!((loaded.ui_sfx_volume - 0.4).abs() < 1e-4);
        assert_eq!(loaded.window_mode, crate::settings::WindowMode::Fullscreen);
    }

    #[test]
    fn test_old_database_removed_keys_ignored() {
        let store = Store::open_in_memory().unwrap();
        // Simulate an old database that had default_latency_ms, count_in_beats, ui_sfx_muted, and default_difficulty
        store.set_setting("default_latency_ms", "80").unwrap();
        store.set_setting("count_in_beats", "6").unwrap();
        store.set_setting("ui_sfx_muted", "true").unwrap();
        store.set_setting("default_difficulty", "\"hard\"").unwrap();

        let settings = store.get_settings().unwrap();
        assert_eq!(settings.window_mode, crate::settings::WindowMode::Windowed);

        // Updating a known setting should succeed and preserve unknown/obsolete keys in DB
        let patch = SettingsPatch {
            ui_sfx_volume: Some(0.2),
            ..Default::default()
        };
        store.update_settings(&patch).unwrap();
        assert_eq!(
            store.get_setting("default_latency_ms").unwrap(),
            Some("80".to_string())
        );
        assert_eq!(
            store.get_setting("default_difficulty").unwrap(),
            Some("\"hard\"".to_string())
        );
    }

    #[test]
    fn test_settings_range_validation() {
        let valid_patch = SettingsPatch {
            ui_sfx_volume: Some(0.5),
            music_volume: Some(0.0),
            voice_volume: Some(0.5),
            guide_vocal_volume: Some(1.0),
            window_mode: Some(crate::settings::WindowMode::Fullscreen),
            ..Default::default()
        };
        assert!(valid_patch.validate().is_ok());

        let invalid_vol_high = SettingsPatch {
            voice_volume: Some(1.5),
            ..Default::default()
        };
        assert!(invalid_vol_high.validate().is_err());

        let invalid_vol_neg = SettingsPatch {
            music_volume: Some(-0.1),
            ..Default::default()
        };
        assert!(invalid_vol_neg.validate().is_err());
    }

    #[test]
    fn test_device_latency_calibrated_flag() {
        let store = Store::open_in_memory().unwrap();
        // Plain insert without calibration
        store.set_device_latency("dev1", 45, None).unwrap();
        assert_eq!(store.get_device_latency("dev1").unwrap(), Some(45));
        assert_eq!(
            store.get_device_latency_and_calibrated("dev1").unwrap(),
            (45, false)
        );

        // Calibrated update
        store.set_device_latency("dev1", 50, Some(true)).unwrap();
        assert_eq!(
            store.get_device_latency_and_calibrated("dev1").unwrap(),
            (50, true)
        );

        // Subsequent manual change without calibrated argument keeps calibrated = true
        store.set_device_latency("dev1", 55, None).unwrap();
        assert_eq!(
            store.get_device_latency_and_calibrated("dev1").unwrap(),
            (55, true)
        );

        // Explicit uncalibrate
        store.set_device_latency("dev1", 55, Some(false)).unwrap();
        assert_eq!(
            store.get_device_latency_and_calibrated("dev1").unwrap(),
            (55, false)
        );

        // Rebinding preserves both latency and calibrated
        store.set_device_latency("dev2", 33, Some(true)).unwrap();
        store.rebind_device_latency("dev2", "dev2_new").unwrap();
        assert_eq!(
            store.get_device_latency_and_calibrated("dev2_new").unwrap(),
            (33, true)
        );
    }

    #[test]
    fn test_count_songs_in_folder() {
        let store = Store::open_in_memory().unwrap();
        let s1 = SongRecord {
            id: "s1".to_string(),
            notes_fingerprint: "fp1".to_string(),
            meta_key: "k1".to_string(),
            folder: "/songs/artist/title1".to_string(),
            txt_path: "/songs/artist/title1/notes.txt".to_string(),
            title: "Title 1".to_string(),
            artist: "Artist".to_string(),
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
            audio_path: "/songs/artist/title1/audio.mp3".to_string(),
            video_path: None,
            txt_mtime: 100,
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
        let mut s2 = s1.clone();
        s2.id = "s2".to_string();
        s2.folder = "/other_dir/artist/title2".to_string();
        s2.txt_path = "/other_dir/artist/title2/notes.txt".to_string();

        store.insert_song(&s1).unwrap();
        store.insert_song(&s2).unwrap();

        assert_eq!(store.count_songs_in_folder("/songs").unwrap(), 1);
        assert_eq!(store.count_songs_in_folder("/other_dir").unwrap(), 1);
        assert_eq!(store.count_songs_in_folder("/empty_dir").unwrap(), 0);
    }

    #[test]
    fn test_library_query_and_shelves() {
        let store = Store::open_in_memory().expect("open store");
        let now = chrono::Utc::now().timestamp();

        let s1 = SongRecord {
            id: "song-1".to_string(),
            notes_fingerprint: "fp1".to_string(),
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
            video_path: None,
            txt_mtime: 1000,
            added_at: now - 3600, // added 1 hour ago (new!)
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: Some("bohemian rhapsody".to_string()),
            sort_artist: Some("queen".to_string()),
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };

        let s2 = SongRecord {
            id: "song-2".to_string(),
            notes_fingerprint: "fp2".to_string(),
            meta_key: "elton & kiki|don't go breaking my heart||2".to_string(),
            folder: "/songs/elton".to_string(),
            txt_path: "/songs/elton/song.txt".to_string(),
            title: "Don't Go Breaking My Heart".to_string(),
            artist: "Elton & Kiki".to_string(),
            year: Some(1976),
            genre: Some("Pop".to_string()),
            language: Some("English".to_string()),
            edition: None,
            duration_ms: 240000.0,
            parts: 2,
            is_duet: true,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/songs/elton/song.mp3".to_string(),
            video_path: None,
            txt_mtime: 1000,
            added_at: now - (20 * 86400), // added 20 days ago (not new)
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: Some("don't go breaking my heart".to_string()),
            sort_artist: Some("elton & kiki".to_string()),
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };

        let s3 = SongRecord {
            id: "song-3".to_string(),
            notes_fingerprint: "fp3".to_string(),
            meta_key: "a-ha|take on me||1".to_string(),
            folder: "/songs/aha".to_string(),
            txt_path: "/songs/aha/song.txt".to_string(),
            title: "Take On Me".to_string(),
            artist: "A-ha".to_string(),
            year: Some(1984),
            genre: Some("Synthpop".to_string()),
            language: Some("English".to_string()),
            edition: None,
            duration_ms: 210000.0,
            parts: 1,
            is_duet: false,
            has_video: true,
            has_golden: true,
            has_vocals_stem: true,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/songs/aha/song.mp3".to_string(),
            video_path: None,
            txt_mtime: 1000,
            added_at: now - (30 * 86400),
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: Some("take on me".to_string()),
            sort_artist: Some("a-ha".to_string()),
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };

        store.insert_song(&s1).unwrap();
        store.insert_song(&s2).unwrap();
        store.insert_song(&s3).unwrap();

        store
            .index_song_fts(
                &s1.id,
                &s1.title,
                &s1.artist,
                "Mama just killed a man put a gun against his head",
            )
            .unwrap();
        store
            .index_song_fts(
                &s2.id,
                &s2.title,
                &s2.artist,
                "Don't go breaking my heart I couldn't if I tried",
            )
            .unwrap();
        store
            .index_song_fts(
                &s3.id,
                &s3.title,
                &s3.artist,
                "Talking away I don't know what I'm to say",
            )
            .unwrap();

        // Favorite song-1
        store.favorite_set("song-1", true).unwrap();

        // Song prefs: song-2 played 5 times
        let prefs2 = SongPrefsRecord {
            song_id: "song-2".to_string(),
            last_key: 0,
            last_setup: None,
            play_count: 5,
            last_played_at: Some(now - 60),
        };
        store.upsert_song_prefs(&prefs2).unwrap();

        // Scores: song-2 score
        let score2 = ScoreRecord {
            id: "score-1".to_string(),
            song_id: "song-2".to_string(),
            played_at: now - 60,
            mic_number: 1,
            part: 0,
            singer_name: Some("Kiki Fan".to_string()),
            profile_id: None,
            is_guest: false,
            difficulty: "medium".to_string(),
            key_shift: 0,
            score: 9500,
            notes_hit: 95,
            notes_total: 100,
            golden_hit: 5,
            golden_total: 5,
            rating: "Superstar".to_string(),
        };
        store.add_score(&score2).unwrap();

        // 1. Query shelf "all"
        let q_all = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".to_string(),
                sort: "title".to_string(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_all.total, 3);
        assert_eq!(q_all.songs.len(), 3);

        // 2. Query shelf "favorites"
        let q_fav = store
            .library_query(&LibraryQueryArgs {
                shelf: "favorites".to_string(),
                sort: "title".to_string(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_fav.total, 1);
        assert_eq!(q_fav.songs[0].id, "song-1");
        assert!(q_fav.songs[0].is_favorite);

        // 3. Query shelf "recent"
        let q_recent = store
            .library_query(&LibraryQueryArgs {
                shelf: "recent".to_string(),
                sort: "title".to_string(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_recent.total, 1);
        assert_eq!(q_recent.songs[0].id, "song-2");

        // 4. Query shelf "new"
        let q_new = store
            .library_query(&LibraryQueryArgs {
                shelf: "new".to_string(),
                sort: "title".to_string(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_new.total, 1);
        assert_eq!(q_new.songs[0].id, "song-1");

        // 5. Query shelf "duets"
        let q_duets = store
            .library_query(&LibraryQueryArgs {
                shelf: "duets".to_string(),
                sort: "title".to_string(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_duets.total, 1);
        assert_eq!(q_duets.songs[0].id, "song-2");

        // 6. Query shelf "never_sung"
        let q_never = store
            .library_query(&LibraryQueryArgs {
                shelf: "never_sung".to_string(),
                sort: "title".to_string(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_never.total, 2); // song-1 and song-3 have never been sung

        // While a session runs, Never sung is what hasn't been sung at it yet: song-2, sung before, is back on it, and a
        // song sung at the session leaves it. Ended, the shelf is about ever again.
        let never = |store: &Store| {
            let q = store
                .library_query(&LibraryQueryArgs {
                    shelf: "never_sung".to_string(),
                    sort: "title".to_string(),
                    text: None,
                    offset: 0,
                    limit: 10,
                })
                .unwrap();
            let mut ids: Vec<String> = q.songs.into_iter().map(|s| s.id).collect();
            ids.sort();
            let count = store
                .library_shelves()
                .unwrap()
                .into_iter()
                .find(|s| s.id == "never_sung")
                .unwrap()
                .count;
            assert_eq!(
                count as usize,
                ids.len(),
                "the shelf's count matches its songs"
            );
            ids
        };
        let session = store.session_start("Tonight", None).unwrap();
        assert_eq!(never(&store), vec!["song-1", "song-2", "song-3"]);
        store
            .session_add_round(&crate::SessionRoundInput {
                id: "round-1".into(),
                song_id: "song-3".into(),
                title: "Song".into(),
                artist: "Artist".into(),
                is_duet: false,
                duration_ms: 180_000,
                key_shift: 0,
                played_at: 1,
                scores: vec![],
            })
            .unwrap();
        assert_eq!(never(&store), vec!["song-1", "song-2"]);
        store.session_end(&session.id).unwrap();
        assert_eq!(never(&store), vec!["song-1", "song-3"]);

        // 7. Query shelf "decade:1980"
        let q_80s = store
            .library_query(&LibraryQueryArgs {
                shelf: "decade:1980".to_string(),
                sort: "title".to_string(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_80s.total, 1);
        assert_eq!(q_80s.songs[0].id, "song-3");

        // 8. Query shelf "genre:Rock"
        let q_rock = store
            .library_query(&LibraryQueryArgs {
                shelf: "genre:Rock".to_string(),
                sort: "title".to_string(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_rock.total, 1);
        assert_eq!(q_rock.songs[0].id, "song-1");

        // 9. Query sort "most_sung"
        let q_most_sung = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".to_string(),
                sort: "most_sung".to_string(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_most_sung.songs[0].id, "song-2"); // song-2 has play_count 5

        // 10. Text search: title word prefix
        let q_search_title = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".to_string(),
                sort: "title".to_string(),
                text: Some("Bohem".to_string()),
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_search_title.total, 1);
        assert_eq!(q_search_title.songs[0].id, "song-1");
        assert_eq!(q_search_title.songs[0].title_matches, vec![(0, 5)]);

        // 11. Text search: artist substring / word part
        let q_search_artist = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".to_string(),
                sort: "title".to_string(),
                text: Some("Kiki".to_string()),
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_search_artist.total, 1);
        assert_eq!(q_search_artist.songs[0].id, "song-2");
        assert!(!q_search_artist.songs[0].artist_matches.is_empty());

        // 12. Text search: lyrics are NOT matched in v1 search
        let q_search_lyrics = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".to_string(),
                sort: "title".to_string(),
                text: Some("Talking".to_string()),
                offset: 0,
                limit: 10,
            })
            .unwrap();
        assert_eq!(q_search_lyrics.total, 0);
        assert!(q_search_lyrics.songs.is_empty());

        // 13. Test library_shelves()
        let shelves = store.library_shelves().unwrap();
        assert!(shelves.iter().any(|s| s.id == "all" && s.count == 3));
        assert!(shelves.iter().any(|s| s.id == "favorites" && s.count == 1));
        assert!(shelves.iter().any(|s| s.id == "duets" && s.count == 1));
        assert!(shelves
            .iter()
            .any(|s| s.id == "decade:1970" && s.count == 2));
        assert!(shelves
            .iter()
            .any(|s| s.id == "decade:1980" && s.count == 1));
        assert!(shelves.iter().any(|s| s.id == "genre:Rock" && s.count == 1));

        // 14. Test library_letters()
        let letters = store.library_letters("all", "title").unwrap();
        assert!(letters.contains(&"B".to_string()));
        assert!(letters.contains(&"D".to_string()));
        assert!(letters.contains(&"T".to_string()));

        // 15. Test library_song()
        let detail = store
            .library_song("song-2")
            .unwrap()
            .expect("song-2 detail");
        assert_eq!(detail.song.title, "Don't Go Breaking My Heart");
        assert_eq!(detail.play_count, 5);
        assert!(detail.best_score.is_some());
        let best = detail.best_score.unwrap();
        assert_eq!(best.score, 9500);
        assert_eq!(best.singer_name, Some("Kiki Fan".to_string()));
        assert_eq!(best.rating, "Superstar");

        // 16. Test favorite_set()
        store.favorite_set("song-1", false).unwrap();
        assert!(!store.is_favorite("song-1").unwrap());

        // 17. Test library_sections()
        let sec_rel = store
            .library_sections(&LibrarySectionArgs {
                shelf: "all".to_string(),
                sort: "relevance".to_string(),
                text: None,
            })
            .unwrap();
        assert!(sec_rel.is_empty(), "Relevance must have no sections");

        let sec_title = store
            .library_sections(&LibrarySectionArgs {
                shelf: "all".to_string(),
                sort: "title".to_string(),
                text: None,
            })
            .unwrap();
        assert_eq!(sec_title.len(), 3);
        assert_eq!(sec_title[0].label, "B");
        assert_eq!(sec_title[0].offset, 0);
        assert_eq!(sec_title[1].label, "D");
        assert_eq!(sec_title[1].offset, 1);
        assert_eq!(sec_title[2].label, "T");
        assert_eq!(sec_title[2].offset, 2);

        // 18. Test library_song_position()
        let pos = store
            .library_song_position(&LibraryPositionArgs {
                song_id: "song-2".to_string(),
                shelf: "all".to_string(),
                sort: "title".to_string(),
            })
            .unwrap();
        assert_eq!(pos, Some(1));

        // 19. Test library_random_song()
        let rand_id = store.library_random_song("all", Some("song-1")).unwrap();
        assert!(rand_id.is_some());
        assert_ne!(rand_id.unwrap(), "song-1");
    }

    #[test]
    fn test_finish_sing_session_and_guest_filtering() {
        let store = Store::open_in_memory().expect("open store");
        let song_uuid = "song-uuid-test";

        let song_rec = SongRecord {
            id: song_uuid.to_string(),
            notes_fingerprint: "fp999".to_string(),
            meta_key: "artist|song||1".to_string(),
            folder: "/songs/test".to_string(),
            txt_path: "/songs/test/song.txt".to_string(),
            title: "Song".to_string(),
            artist: "Artist".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 10000.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: true,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: "/songs/test/song.mp3".to_string(),
            video_path: None,
            txt_mtime: 100,
            added_at: 100,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: Some("song".to_string()),
            sort_artist: Some("artist".to_string()),
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };
        store.insert_song(&song_rec).unwrap();

        // Preset song_prefs with initial play_count and last_setup
        store
            .upsert_song_prefs(&SongPrefsRecord {
                song_id: song_uuid.to_string(),
                last_key: 0,
                last_setup: Some("{\"mode\":\"solo\"}".to_string()),
                play_count: 2,
                last_played_at: Some(100),
            })
            .unwrap();

        // 1. Finish session with 1 guest score and 1 regular named score
        let score_guest = ScoreRecord {
            id: "score-guest-1".to_string(),
            song_id: song_uuid.to_string(),
            played_at: 200,
            mic_number: 1,
            part: 0,
            singer_name: Some("Guest Singer".to_string()),
            profile_id: None,
            is_guest: true,
            difficulty: "easy".to_string(),
            key_shift: 3,
            score: 9900,
            notes_hit: 99,
            notes_total: 100,
            golden_hit: 10,
            golden_total: 10,
            rating: "Superstar".to_string(),
        };

        let score_named = ScoreRecord {
            id: "score-named-1".to_string(),
            song_id: song_uuid.to_string(),
            played_at: 200,
            mic_number: 2,
            part: 0,
            singer_name: Some("Named Singer".to_string()),
            profile_id: None,
            is_guest: false,
            difficulty: "normal".to_string(),
            key_shift: 3,
            score: 8500,
            notes_hit: 85,
            notes_total: 100,
            golden_hit: 5,
            golden_total: 10,
            rating: "Lead Singer".to_string(),
        };

        store
            .finish_sing_session(song_uuid, 3, &[score_guest, score_named])
            .unwrap();

        // Check song_prefs was merged: play_count incremented from 2 to 3, last_setup preserved, last_key updated to 3
        let prefs = store
            .get_song_prefs(song_uuid)
            .unwrap()
            .expect("Prefs should exist");
        assert_eq!(prefs.play_count, 3);
        assert_eq!(prefs.last_key, 3);
        assert_eq!(prefs.last_setup, Some("{\"mode\":\"solo\"}".to_string()));
        assert!(prefs.last_played_at.unwrap() >= 200);

        // Check scores were saved
        let scores = store.get_scores_for_song(song_uuid).unwrap();
        assert_eq!(scores.len(), 2);

        // Check best-score query in library_song: guest score (9900) MUST BE SKIPPED, named score (8500) chosen!
        let detail = store.library_song(song_uuid).unwrap().expect("Song detail");
        assert!(detail.best_score.is_some());
        let best = detail.best_score.unwrap();
        assert_eq!(best.score, 8500, "Best score query must skip guest scores");
        assert_eq!(best.singer_name, Some("Named Singer".to_string()));
    }

    fn create_test_song(
        id: &str,
        title: &str,
        artist: &str,
        year: Option<u32>,
        added_at: i64,
        broken: bool,
    ) -> SongRecord {
        SongRecord {
            id: id.to_string(),
            notes_fingerprint: format!("fp_{}", id),
            meta_key: format!("{}|{}||1", artist, title),
            folder: "/songs".to_string(),
            txt_path: format!("/songs/{}.txt", id),
            title: title.to_string(),
            artist: artist.to_string(),
            year,
            genre: Some("Pop".to_string()),
            language: Some("English".to_string()),
            edition: Some("Standard".to_string()),
            duration_ms: 180000.0,
            parts: 1,
            is_duet: false,
            has_video: true,
            has_golden: true,
            has_vocals_stem: false,
            preview_start_ms: Some(30000.0),
            cover_path: Some("/songs/cover.png".to_string()),
            audio_path: format!("/songs/{}.mp3", id),
            video_path: None,
            txt_mtime: 1000,
            added_at,
            broken_reason: if broken {
                Some("Missing audio".to_string())
            } else {
                None
            },
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: Some("Chart Creator".to_string()),
            p1_name: Some("Lead".to_string()),
            p2_name: None,
            screen_color: Some("#123456".to_string()),
            sort_title: Some(crate::identity::compute_sort_key(title)),
            sort_artist: Some(crate::identity::compute_sort_key(artist)),
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        }
    }

    #[test]
    fn test_library_sort_stops_and_accented() {
        let store = Store::open_in_memory().unwrap();
        // Songs designed to test ignoring leading The, A, and sorting accented letters:
        let songs = vec![
            create_test_song("s_abb", "Abba", "Abba", Some(1975), 100, false),
            create_test_song("s_bea", "Beach Boys", "Beach Boys", Some(1966), 200, false),
            create_test_song(
                "s_the_bea",
                "The Beatles",
                "The Beatles",
                Some(1969),
                300,
                false,
            ),
            create_test_song(
                "s_a_har",
                "A Hard Day's Night",
                "The Beatles",
                Some(1964),
                400,
                false,
            ),
            create_test_song("s_edi", "Édith Piaf", "Édith Piaf", Some(1950), 500, false),
            create_test_song("s_unk", "Unknown Track", "Unknown Artist", None, 600, false),
            create_test_song("s_zeb", "Zebra", "Zebra", Some(2020), 700, false),
        ];
        for s in &songs {
            store.insert_song(s).unwrap();
        }

        // Set play count and last_played_at
        store
            .upsert_song_prefs(&SongPrefsRecord {
                song_id: "s_abb".into(),
                last_key: 0,
                last_setup: None,
                play_count: 10,
                last_played_at: Some(1000),
            })
            .unwrap();
        store
            .upsert_song_prefs(&SongPrefsRecord {
                song_id: "s_bea".into(),
                last_key: 0,
                last_setup: None,
                play_count: 5,
                last_played_at: Some(2000),
            })
            .unwrap();
        store
            .upsert_song_prefs(&SongPrefsRecord {
                song_id: "s_the_bea".into(),
                last_key: 0,
                last_setup: None,
                play_count: 8,
                last_played_at: Some(3000),
            })
            .unwrap();
        store
            .upsert_song_prefs(&SongPrefsRecord {
                song_id: "s_a_har".into(),
                last_key: 0,
                last_setup: None,
                play_count: 2,
                last_played_at: None,
            })
            .unwrap();
        store
            .upsert_song_prefs(&SongPrefsRecord {
                song_id: "s_zeb".into(),
                last_key: 0,
                last_setup: None,
                play_count: 1,
                last_played_at: Some(500),
            })
            .unwrap();

        // 1. Sort "title": ignores leading The, A; sorts É as E
        let q_title = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".into(),
                sort: "title".into(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        let ids: Vec<_> = q_title.songs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "s_abb",
                "s_bea",
                "s_the_bea",
                "s_edi",
                "s_a_har",
                "s_unk",
                "s_zeb"
            ]
        );

        // 2. Sort "artist": ignores leading The, sorts É as E
        let q_artist = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".into(),
                sort: "artist".into(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        let ids: Vec<_> = q_artist.songs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "s_abb",
                "s_bea",
                "s_the_bea",
                "s_a_har",
                "s_edi",
                "s_unk",
                "s_zeb"
            ]
        );

        // 3. Sort "relevance": play count DESC, then sort_title ASC
        let q_rel = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".into(),
                sort: "relevance".into(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        let ids: Vec<_> = q_rel.songs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "s_abb",
                "s_the_bea",
                "s_bea",
                "s_a_har",
                "s_zeb",
                "s_edi",
                "s_unk"
            ]
        );

        // 4. Sort "year_desc": Newest first, NULL year last
        let q_yd = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".into(),
                sort: "year_desc".into(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        let ids: Vec<_> = q_yd.songs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "s_zeb",
                "s_abb",
                "s_the_bea",
                "s_bea",
                "s_a_har",
                "s_edi",
                "s_unk"
            ]
        );

        // 5. Sort "year_asc": Oldest first, NULL year last
        let q_ya = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".into(),
                sort: "year_asc".into(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        let ids: Vec<_> = q_ya.songs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "s_edi",
                "s_a_har",
                "s_bea",
                "s_the_bea",
                "s_abb",
                "s_zeb",
                "s_unk"
            ]
        );

        // 6. Sort "added": added_at DESC
        let q_added = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".into(),
                sort: "added".into(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        let ids: Vec<_> = q_added.songs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "s_zeb",
                "s_unk",
                "s_edi",
                "s_a_har",
                "s_the_bea",
                "s_bea",
                "s_abb"
            ]
        );

        // 7. Sort "last_played": last_played_at DESC, NULLs last
        let q_lp = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".into(),
                sort: "last_played".into(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        let ids: Vec<_> = q_lp.songs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(&ids[..4], &["s_the_bea", "s_bea", "s_abb", "s_zeb"]);
    }

    #[test]
    fn test_library_sections_all_sorts_including_unknown_year_last() {
        let store = Store::open_in_memory().unwrap();
        let now = chrono::Utc::now().timestamp();
        let songs = vec![
            create_test_song("s_abb", "Abba", "Abba", Some(1975), now - 2 * 86400, false), // this week
            create_test_song(
                "s_bea",
                "Beach Boys",
                "Beach Boys",
                Some(1966),
                now - 15 * 86400,
                false,
            ), // this month
            create_test_song(
                "s_the_bea",
                "The Beatles",
                "The Beatles",
                Some(1969),
                now - 45 * 86400,
                false,
            ), // earlier
            create_test_song(
                "s_a_har",
                "A Hard Day's Night",
                "The Beatles",
                Some(1964),
                now - 50 * 86400,
                false,
            ),
            create_test_song(
                "s_edi",
                "Édith Piaf",
                "Édith Piaf",
                Some(1950),
                now - 60 * 86400,
                false,
            ),
            create_test_song(
                "s_unk",
                "Unknown Track",
                "Unknown Artist",
                None,
                now - 70 * 86400,
                false,
            ),
            create_test_song(
                "s_zeb",
                "Zebra",
                "Zebra",
                Some(2020),
                now - 80 * 86400,
                false,
            ),
        ];
        for s in &songs {
            store.insert_song(s).unwrap();
        }

        // 1. Relevance: empty
        let s_rel = store
            .library_sections(&LibrarySectionArgs {
                shelf: "all".into(),
                sort: "relevance".into(),
                text: None,
            })
            .unwrap();
        assert!(s_rel.is_empty());

        // 2. Last played: empty
        let s_lp = store
            .library_sections(&LibrarySectionArgs {
                shelf: "all".into(),
                sort: "last_played".into(),
                text: None,
            })
            .unwrap();
        assert!(s_lp.is_empty());

        // 3. Title: sections A, B, E, H, U, Z
        let s_title = store
            .library_sections(&LibrarySectionArgs {
                shelf: "all".into(),
                sort: "title".into(),
                text: None,
            })
            .unwrap();
        let labels: Vec<_> = s_title.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, vec!["A", "B", "E", "H", "U", "Z"]);
        assert_eq!(s_title[0].offset, 0);
        assert_eq!(s_title[1].label, "B");
        assert_eq!(s_title[1].count, 2); // Beach Boys + The Beatles

        // 4. Artist: sections A, B, E, U, Z
        let s_artist = store
            .library_sections(&LibrarySectionArgs {
                shelf: "all".into(),
                sort: "artist".into(),
                text: None,
            })
            .unwrap();
        let labels: Vec<_> = s_artist.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, vec!["A", "B", "E", "U", "Z"]);

        // 5. Year desc: 2020s, 1970s, 1960s, 1950s, and Unknown year LAST
        let s_yd = store
            .library_sections(&LibrarySectionArgs {
                shelf: "all".into(),
                sort: "year_desc".into(),
                text: None,
            })
            .unwrap();
        let labels: Vec<_> = s_yd.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            vec!["2020s", "1970s", "1960s", "1950s", "Unknown year"]
        );
        assert_eq!(labels.last().unwrap(), &"Unknown year");

        // 6. Year asc: 1950s, 1960s, 1970s, 2020s, and Unknown year LAST
        let s_ya = store
            .library_sections(&LibrarySectionArgs {
                shelf: "all".into(),
                sort: "year_asc".into(),
                text: None,
            })
            .unwrap();
        let labels: Vec<_> = s_ya.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            vec!["1950s", "1960s", "1970s", "2020s", "Unknown year"]
        );
        assert_eq!(labels.last().unwrap(), &"Unknown year");

        // 7. Added: This week, This month, Earlier
        let s_added = store
            .library_sections(&LibrarySectionArgs {
                shelf: "all".into(),
                sort: "added".into(),
                text: None,
            })
            .unwrap();
        let labels: Vec<_> = s_added.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, vec!["This week", "This month", "Earlier"]);
    }

    #[test]
    fn test_library_position_and_random() {
        let store = Store::open_in_memory().unwrap();
        let s1 = create_test_song("s1", "Alpha", "Artist 1", Some(2000), 100, false);
        let s2 = create_test_song("s2", "Beta", "Artist 2", Some(2001), 200, false);
        let s_broken = create_test_song("s_broken", "Gamma", "Artist 3", Some(2002), 300, true);

        store.insert_song(&s1).unwrap();
        store.insert_song(&s2).unwrap();
        store.insert_song(&s_broken).unwrap();

        // 1. Position in shelf and sort
        let pos1 = store
            .library_song_position(&LibraryPositionArgs {
                song_id: "s1".into(),
                shelf: "all".into(),
                sort: "title".into(),
            })
            .unwrap();
        assert_eq!(pos1, Some(0));

        let pos2 = store
            .library_song_position(&LibraryPositionArgs {
                song_id: "s2".into(),
                shelf: "all".into(),
                sort: "title".into(),
            })
            .unwrap();
        assert_eq!(pos2, Some(1));

        let pos_nonexistent = store
            .library_song_position(&LibraryPositionArgs {
                song_id: "s999".into(),
                shelf: "all".into(),
                sort: "title".into(),
            })
            .unwrap();
        assert_eq!(pos_nonexistent, None);

        // 2. Random song: excludes broken songs and focused song
        for _ in 0..10 {
            let rand = store.library_random_song("all", Some("s1")).unwrap();
            assert_eq!(
                rand,
                Some("s2".to_string()),
                "Must pick s2, excluding focused s1 and broken s_broken"
            );
        }

        // When s2 is focused, must pick s1
        let rand_s2 = store.library_random_song("all", Some("s2")).unwrap();
        assert_eq!(rand_s2, Some("s1".to_string()));

        // If only 1 playable song exists and it's focused, random returns None
        let store2 = Store::open_in_memory().unwrap();
        store2.insert_song(&s1).unwrap();
        store2.insert_song(&s_broken).unwrap();
        let rand_none = store2.library_random_song("all", Some("s1")).unwrap();
        assert_eq!(rand_none, None);
    }

    #[test]
    fn test_recent_shelf_returns_last_30_played() {
        let store = Store::open_in_memory().unwrap();
        // Insert 35 songs
        for i in 1..=35 {
            let s = create_test_song(
                &format!("song_{:02}", i),
                &format!("Song {:02}", i),
                "Artist",
                Some(2000),
                100,
                false,
            );
            store.insert_song(&s).unwrap();
            // Set last_played_at: higher i played more recently
            store
                .upsert_song_prefs(&SongPrefsRecord {
                    song_id: format!("song_{:02}", i),
                    last_key: 0,
                    last_setup: None,
                    play_count: 1,
                    last_played_at: Some(i as i64 * 1000),
                })
                .unwrap();
        }

        // Verify shelves report 30 in recent
        let shelves = store.library_shelves().unwrap();
        let recent_shelf = shelves
            .iter()
            .find(|s| s.id == "recent")
            .expect("recent shelf");
        assert_eq!(recent_shelf.count, 30);
        assert_eq!(recent_shelf.label, "Recently played");

        // Verify library_query returns the last 30 played
        let q_recent = store
            .library_query(&LibraryQueryArgs {
                shelf: "recent".into(),
                sort: "last_played".into(),
                text: None,
                offset: 0,
                limit: 50,
            })
            .unwrap();
        assert_eq!(q_recent.total, 30);
        assert_eq!(q_recent.songs.len(), 30);
        // First song should be song_35, last song_06
        assert_eq!(q_recent.songs[0].id, "song_35");
        assert_eq!(q_recent.songs[29].id, "song_06");
    }

    #[test]
    fn test_rescan_cover_change_and_song_fields() {
        let store = Store::open_in_memory().unwrap();
        let song = create_test_song("s_field_test", "Title", "Artist", Some(2022), 100, false);
        store.insert_song(&song).unwrap();

        // Check SongDetail has creator, screen_color, and play_count
        let detail = store
            .library_song("s_field_test")
            .unwrap()
            .expect("Song detail");
        assert_eq!(detail.song.creator, Some("Chart Creator".to_string()));
        assert_eq!(detail.song.screen_color, Some("#123456".to_string()));
        assert_eq!(detail.play_count, 0);

        // Check SongSummary has edition, has_video, p1_name, p2_name, screen_color
        let query = store
            .library_query(&LibraryQueryArgs {
                shelf: "all".into(),
                sort: "title".into(),
                text: None,
                offset: 0,
                limit: 10,
            })
            .unwrap();
        let summary = query
            .songs
            .iter()
            .find(|s| s.id == "s_field_test")
            .expect("Summary");
        assert_eq!(summary.edition, Some("Standard".to_string()));
        assert!(summary.has_video);
        assert_eq!(summary.p1_name, Some("Lead".to_string()));
        assert_eq!(summary.p2_name, None);
        assert_eq!(summary.screen_color, Some("#123456".to_string()));
    }

    #[test]
    fn test_best_score_is_the_sessions_own_and_counts_a_name_given_later() {
        let store = Store::open_in_memory().unwrap();
        let song = create_test_song("song", "Title", "Artist", None, 100, false);
        store.insert_song(&song).unwrap();
        let best = |store: &Store| {
            let song = store.library_song("song").unwrap().unwrap();
            song.best_score
                .map(|b| (b.score, b.singer_name.unwrap_or_default()))
        };
        // A round as a sing session saves it
        let sing = |round: &str, name: Option<&str>, points: u32| {
            let score = ScoreRecord {
                id: crate::score_id(round, 1),
                song_id: "song".into(),
                played_at: 1,
                mic_number: 1,
                part: 0,
                singer_name: name.map(str::to_string),
                profile_id: None,
                is_guest: name.is_none(),
                difficulty: "normal".into(),
                key_shift: 0,
                score: points,
                notes_hit: 1,
                notes_total: 2,
                golden_hit: 0,
                golden_total: 0,
                rating: "Hopeful".into(),
            };
            store.finish_sing_session("song", 0, &[score]).unwrap();
            store
                .session_add_round(&crate::SessionRoundInput {
                    id: round.into(),
                    song_id: "song".into(),
                    title: "Title".into(),
                    artist: "Artist".into(),
                    is_duet: false,
                    duration_ms: 1000,
                    key_shift: 0,
                    played_at: 1,
                    scores: vec![crate::SessionScore {
                        mic_number: 1,
                        part: 0,
                        singer_name: name.map(str::to_string),
                        profile_id: None,
                        difficulty: "normal".into(),
                        score: points,
                        notes_hit: 1,
                        notes_total: 2,
                        golden_hit: 0,
                        golden_total: 0,
                        max_combo: 1,
                        accuracy: 0.5,
                        rating: "Hopeful".into(),
                        best_line_text: None,
                        best_line_ratio: None,
                    }],
                })
                .unwrap();
        };
        sing("r1", Some("Anna"), 9000);
        assert_eq!(best(&store), Some((9000, "Anna".into())));
        // A guest's score counts once it has a name, also without a session
        sing("r2", None, 9500);
        assert_eq!(best(&store), Some((9000, "Anna".into())));
        assert!(!store.round_name_singer("r2", 1, "Ben").unwrap());
        assert_eq!(best(&store), Some((9500, "Ben".into())));

        let party = store.session_start("Party", None).unwrap();
        assert_eq!(best(&store), None, "nobody has sung it here yet");
        sing("r3", Some("Kevin"), 4000);
        sing("r4", None, 6000);
        assert_eq!(best(&store), Some((4000, "Kevin".into())));
        assert!(store.round_name_singer("r4", 1, "Jana").unwrap());
        assert_eq!(best(&store), Some((6000, "Jana".into())));

        store.session_end(&party.id).unwrap();
        assert_eq!(best(&store), Some((9500, "Ben".into())));
    }

    #[test]
    fn test_names_remove_takes_a_name_off_the_list() {
        let store = Store::open_in_memory().unwrap();
        store
            .names_import(&["Ana".to_string(), "Ben".to_string()])
            .unwrap();
        store.names_remove("Ana").unwrap();
        assert_eq!(store.names_list().unwrap(), vec!["Ben".to_string()]);
        // A name that isn't on the list: nothing to do.
        store.names_remove("Nobody").unwrap();
        assert_eq!(store.names_list().unwrap(), vec!["Ben".to_string()]);
        // Sung again, it is back.
        store.names_add("Ana").unwrap();
        assert_eq!(store.names_list().unwrap().len(), 2);
    }

    #[test]
    fn test_names_keep_their_emoji() {
        let store = Store::open_in_memory().unwrap();
        store.names_add("Ana").unwrap();
        store.names_add("Ben").unwrap();
        assert!(store.names_emojis().unwrap().is_empty());

        // Set, changed, and kept when the name is sung again
        store.names_set_emoji("Ana", Some("🐸")).unwrap();
        store.names_set_emoji("ana", Some("🦊")).unwrap();
        store.names_add("Ana").unwrap();
        assert_eq!(
            store.names_emojis().unwrap(),
            vec![("Ana".to_string(), "🦊".to_string())]
        );

        // A name not on the list yet is added with it; an empty emoji takes it away
        store.names_set_emoji("Cleo", Some("🌵")).unwrap();
        assert!(store.names_list().unwrap().contains(&"Cleo".to_string()));
        store.names_set_emoji("Ana", Some("  ")).unwrap();
        store.names_set_emoji("Cleo", None).unwrap();
        assert!(store.names_emojis().unwrap().is_empty());
    }

    #[test]
    fn test_ac6_names_import_and_add() {
        let store = Store::open_in_memory().unwrap();

        // names_import(["Ana","Ben","Ana"]) then names_list() returns two names
        store
            .names_import(&["Ana".to_string(), "Ben".to_string(), "Ana".to_string()])
            .unwrap();
        let list = store.names_list().unwrap();
        assert_eq!(list, vec!["Ana".to_string(), "Ben".to_string()]);

        // names_add("Ben") puts Ben first
        std::thread::sleep(std::time::Duration::from_millis(10));
        store.names_add("Ben").unwrap();
        let list_after = store.names_list().unwrap();
        assert_eq!(list_after, vec!["Ben".to_string(), "Ana".to_string()]);

        // A second call adds nothing new and doesn't change list order
        store
            .names_import(&["Ana".to_string(), "Ben".to_string(), "Ana".to_string()])
            .unwrap();
        let list_second = store.names_list().unwrap();
        assert_eq!(list_second, vec!["Ben".to_string(), "Ana".to_string()]);
    }

    #[test]
    fn test_last_setup_and_song_key() {
        let store = Store::open_in_memory().unwrap();

        // Initially no setup
        assert_eq!(store.get_last_setup().unwrap(), None);

        let slots = vec![
            GetReadySlot {
                mic_number: 1,
                part_index: 0,
                singer: Some("Mara".to_string()),
                difficulty: Difficulty::Easy,
            },
            GetReadySlot {
                mic_number: 2,
                part_index: 1,
                singer: None,
                difficulty: Difficulty::Hard,
            },
        ];

        store.save_last_setup(&slots).unwrap();
        let loaded = store.get_last_setup().unwrap().expect("slots saved");
        assert_eq!(loaded, slots);

        // Song key save (insert song first for foreign key constraint)
        let song = create_test_song(
            "s_key_test",
            "Key Title",
            "Key Artist",
            Some(2022),
            100,
            false,
        );
        store.insert_song(&song).unwrap();

        store.save_song_key("s_key_test", -2).unwrap();
        let prefs = store
            .get_song_prefs("s_key_test")
            .unwrap()
            .expect("prefs exist");
        assert_eq!(prefs.last_key, -2);
    }
}
