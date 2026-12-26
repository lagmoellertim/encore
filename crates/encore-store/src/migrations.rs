use crate::StoreError;
use rusqlite::Connection;

pub const MIGRATIONS: &[(i32, &str)] = &[
    (1, include_str!("../migrations/0001_init.sql")),
    (2, include_str!("../migrations/0002_device_latencies.sql")),
    (
        3,
        include_str!("../migrations/0003_library_screen_fields.sql"),
    ),
    (
        4,
        include_str!("../migrations/0004_device_latencies_calibrated.sql"),
    ),
    (5, include_str!("../migrations/0005_get_ready_data.sql")),
    (6, include_str!("../migrations/0006_plugins.sql")),
    (7, include_str!("../migrations/0007_song_sources.sql")),
    (8, include_str!("../migrations/0008_stems.sql")),
    (9, include_str!("../migrations/0009_stems_files.sql")),
    (
        10,
        include_str!("../migrations/0010_stem_provider_speeds.sql"),
    ),
    (
        11,
        include_str!("../migrations/0011_preview_start_recompute.sql"),
    ),
    (12, include_str!("../migrations/0012_pending_songs.sql")),
    (13, include_str!("../migrations/0013_events.sql")),
    (14, include_str!("../migrations/0014_name_emojis.sql")),
    (
        15,
        include_str!("../migrations/0015_preview_start_medley.sql"),
    ),
    (16, include_str!("../migrations/0016_audio_loudness.sql")),
    (17, include_str!("../migrations/0017_video_bars.sql")),
    (18, include_str!("../migrations/0018_sessions.sql")),
];

/// Get current database user_version.
pub fn get_user_version(conn: &Connection) -> Result<i32, StoreError> {
    let version: i32 = conn.query_row("PRAGMA user_version;", [], |row| row.get(0))?;
    Ok(version)
}

/// Run pending migrations in numerical order using PRAGMA user_version.
pub fn run_migrations(conn: &mut Connection) -> Result<(), StoreError> {
    let current_version = get_user_version(conn)?;

    for &(version, sql) in MIGRATIONS {
        if version > current_version {
            tracing::info!("Applying SQLite migration {}...", version);
            // In SQLite, DDL statements can run inside a transaction
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.commit()?;

            // Set user_version after committing DDL
            conn.execute(&format!("PRAGMA user_version = {};", version), [])?;
            tracing::info!("SQLite migration {} applied successfully", version);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_migrations_apply_and_idempotent() {
        let mut conn = Connection::open_in_memory().expect("open in-memory db");

        assert_eq!(get_user_version(&conn).unwrap(), 0);

        // Run migrations
        run_migrations(&mut conn).expect("run migrations");
        assert_eq!(get_user_version(&conn).unwrap(), 18);

        // Verify tables exist
        let count: i32 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('settings', 'songs', 'mics', 'scores', 'favorites', 'song_prefs', 'device_latencies', 'last_setup_slots', 'singer_names', 'plugin_state', 'plugin_options', 'song_sources', 'stem_models', 'sessions', 'session_rounds', 'session_scores', 'session_singers', 'session_setup_slots', 'video_bars');",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 19);

        // Verify FTS5 virtual tables exist
        let fts_count: i32 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('songs_fts', 'songs_trigram');",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(fts_count, 2);

        // Running again is idempotent
        run_migrations(&mut conn).expect("run migrations again");
        assert_eq!(get_user_version(&conn).unwrap(), 18);
    }

    #[test]
    fn test_migration_0009_upgrades_existing_0008_database() {
        let mut conn = Connection::open_in_memory().expect("open in-memory db");
        for &(version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v <= 8) {
            let tx = conn.transaction().unwrap();
            tx.execute_batch(sql).unwrap();
            tx.commit().unwrap();
            conn.execute(&format!("PRAGMA user_version = {version};"), [])
                .unwrap();
        }
        assert_eq!(get_user_version(&conn).unwrap(), 8);

        // A song split by an older build: stems_by is set, the new file columns do not exist yet.
        conn.execute(
            "INSERT INTO songs (id, notes_fingerprint, meta_key, folder, txt_path, title, artist,
                duration_ms, audio_path, txt_mtime, added_at, stems_by, stems_bytes)
             VALUES ('legacy', 'fp', 'mk', '/songs/legacy', '/songs/legacy/notes.txt', 't', 'a',
                1000.0, '/songs/legacy/song.mp3', 0, 0, 'scnet', 42);",
            [],
        )
        .unwrap();

        run_migrations(&mut conn).expect("run migrations 0009 to 0018");
        assert_eq!(get_user_version(&conn).unwrap(), 18);

        // Migration 0010 adds the per-provider speed column; existing rows keep NULL.
        let columns: Vec<String> = conn
            .prepare("PRAGMA table_info(stem_models);")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .map(|c| c.unwrap())
            .collect();
        assert!(
            columns.iter().any(|c| c == "provider_speeds"),
            "columns: {columns:?}"
        );

        let (by, bytes, vocals, inst): (Option<String>, i64, Option<String>, Option<String>) = conn
            .query_row(
                "SELECT stems_by, stems_bytes, stems_vocals_file, stems_instrumental_file
                 FROM songs WHERE id = 'legacy';",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(by.as_deref(), Some("scnet"));
        assert_eq!(bytes, 42);
        assert_eq!(vocals, None);
        assert_eq!(inst, None);

        // Running again is idempotent.
        run_migrations(&mut conn).expect("run migrations again");
        assert_eq!(get_user_version(&conn).unwrap(), 18);
    }

    #[test]
    fn test_migration_0018_keeps_events_as_sessions() {
        let mut conn = Connection::open_in_memory().expect("open in-memory db");
        for &(version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v <= 17) {
            conn.execute_batch(sql).unwrap();
            conn.execute(&format!("PRAGMA user_version = {version};"), [])
                .unwrap();
        }
        conn.execute_batch(
            "INSERT INTO singer_names (name, last_used_at, emoji) VALUES ('Mila', 5, '🐼'), ('Tim', 6, NULL);
             INSERT INTO last_setup_slots VALUES (0, 1, 0, 'Tim', 'hard');
             INSERT INTO events VALUES ('event-1', 'Birthday', 1, 2), ('event-2', 'Now', 3, NULL);
             INSERT INTO event_rounds VALUES ('r1', 'event-1', 's', 'Song', 'Artist', 0, 1000, 0, 7);
             INSERT INTO event_scores (round_id, mic_number, part, singer_name, difficulty, score, notes_hit,
                 notes_total, golden_hit, golden_total, max_combo, accuracy, rating)
             VALUES ('r1', 1, 0, 'mila', 'normal', 5000, 1, 2, 0, 0, 1, 0.5, 'Hopeful'),
                    ('r1', 2, 0, NULL, 'normal', 4000, 1, 2, 0, 0, 1, 0.5, 'Hopeful');",
        )
        .unwrap();

        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        run_migrations(&mut conn).expect("run migration 0018");

        let text = |sql: &str| -> String { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(
            text("SELECT group_concat(id || name) FROM sessions"),
            "event-1Birthday,event-2Now"
        );
        assert_eq!(
            text("SELECT session_id || title FROM session_rounds"),
            "event-1Song"
        );
        assert_eq!(
            text("SELECT group_concat(round_id || mic_number || ifnull(singer_name, '-') || score) FROM session_scores"),
            "r11mila5000,r12-4000"
        );
        // Whoever sang is in the session, with their emoji; a score without a name is nobody
        assert_eq!(
            text("SELECT group_concat(session_id || name || emoji) FROM session_singers"),
            "event-1mila🐼"
        );
        // The names used without a session stay, and so does their setup; the running one starts without names
        assert_eq!(
            text("SELECT group_concat(name) FROM (SELECT name FROM singer_names ORDER BY name)"),
            "Mila,Tim"
        );
        assert_eq!(text("SELECT singer FROM last_setup_slots"), "Tim");
        assert_eq!(
            text("SELECT difficulty || ifnull(singer, '-') FROM session_setup_slots"),
            "hard-"
        );

        // Deleting a session takes everything of it along
        conn.execute_batch("PRAGMA foreign_keys = ON; DELETE FROM sessions WHERE id = 'event-1';")
            .unwrap();
        let left: i32 = conn
            .query_row(
                "SELECT (SELECT count(*) FROM session_rounds) + (SELECT count(*) FROM session_scores)
                      + (SELECT count(*) FROM session_singers)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
    }
}
