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
        assert_eq!(get_user_version(&conn).unwrap(), 17);

        // Verify tables exist
        let count: i32 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('settings', 'songs', 'mics', 'scores', 'favorites', 'song_prefs', 'device_latencies', 'last_setup_slots', 'singer_names', 'plugin_state', 'plugin_options', 'song_sources', 'stem_models', 'events', 'event_rounds', 'event_scores', 'video_bars');",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 17);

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
        assert_eq!(get_user_version(&conn).unwrap(), 17);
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

        run_migrations(&mut conn).expect("run migrations 0009 to 0017");
        assert_eq!(get_user_version(&conn).unwrap(), 17);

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
        assert_eq!(get_user_version(&conn).unwrap(), 17);
    }
}
