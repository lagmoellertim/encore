use crate::StoreError;
use rusqlite::Connection;

pub const MIGRATIONS: &[(i32, &str)] = &[
    (1, include_str!("../migrations/0001_init.sql")),
    (2, include_str!("../migrations/0002_device_latencies.sql")),
    (3, include_str!("../migrations/0003_library_screen_fields.sql")),
    (4, include_str!("../migrations/0004_device_latencies_calibrated.sql")),
    (5, include_str!("../migrations/0005_get_ready_data.sql")),
    (6, include_str!("../migrations/0006_plugins.sql")),
    (7, include_str!("../migrations/0007_song_sources.sql")),
    (8, include_str!("../migrations/0008_stems.sql")),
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
        assert_eq!(get_user_version(&conn).unwrap(), 8);

        // Verify tables exist
        let count: i32 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('settings', 'songs', 'mics', 'scores', 'favorites', 'song_prefs', 'device_latencies', 'last_setup_slots', 'singer_names', 'plugin_state', 'plugin_options', 'song_sources', 'stem_models');",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 13);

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
        assert_eq!(get_user_version(&conn).unwrap(), 8);
    }
}
