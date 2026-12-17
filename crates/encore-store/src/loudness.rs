//! The `audio_loudness` table: what each song's audio file measured (integrated loudness and true
//! peak), so songs play at one level. Measured once per file, in the background.

use rusqlite::{params, OptionalExtension};

use crate::{Store, StoreError};

#[derive(Debug, Clone, PartialEq)]
pub struct AudioLoudnessRecord {
    pub path: String,
    /// File size in bytes when it was measured.
    pub size: i64,
    /// File modification time (Unix seconds) when it was measured.
    pub mtime: i64,
    /// `None` when the file could not be measured (unreadable, or silent).
    pub integrated_lufs: Option<f64>,
    pub true_peak_dbtp: Option<f64>,
    pub measured_at: i64,
}

impl AudioLoudnessRecord {
    /// Whether this measurement is of the file as it is now.
    pub fn matches(&self, size: i64, mtime: i64) -> bool {
        self.size == size && self.mtime == mtime
    }
}

impl Store {
    pub fn get_audio_loudness(
        &self,
        path: &str,
    ) -> Result<Option<AudioLoudnessRecord>, StoreError> {
        let path = path.to_string();
        self.with_conn(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT path, size, mtime, integrated_lufs, true_peak_dbtp, measured_at
                     FROM audio_loudness WHERE path = ?1;",
                    params![path],
                    |r| {
                        Ok(AudioLoudnessRecord {
                            path: r.get(0)?,
                            size: r.get(1)?,
                            mtime: r.get(2)?,
                            integrated_lufs: r.get(3)?,
                            true_peak_dbtp: r.get(4)?,
                            measured_at: r.get(5)?,
                        })
                    },
                )
                .optional()?)
        })
    }

    pub fn put_audio_loudness(&self, record: &AudioLoudnessRecord) -> Result<(), StoreError> {
        let r = record.clone();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO audio_loudness
                     (path, size, mtime, integrated_lufs, true_peak_dbtp, measured_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(path) DO UPDATE SET
                     size = excluded.size,
                     mtime = excluded.mtime,
                     integrated_lufs = excluded.integrated_lufs,
                     true_peak_dbtp = excluded.true_peak_dbtp,
                     measured_at = excluded.measured_at;",
                params![
                    r.path,
                    r.size,
                    r.mtime,
                    r.integrated_lufs,
                    r.true_peak_dbtp,
                    r.measured_at
                ],
            )?;
            Ok(())
        })
    }

    pub fn delete_audio_loudness(&self, path: &str) -> Result<bool, StoreError> {
        let path = path.to_string();
        self.with_conn(move |conn| {
            Ok(conn.execute("DELETE FROM audio_loudness WHERE path = ?1;", params![path])? > 0)
        })
    }

    /// Audio files of active songs that have no measurement yet, newest songs first, at most
    /// `limit`. Each file once, even when several songs share it.
    pub fn audio_paths_to_measure(&self, limit: u32) -> Result<Vec<String>, StoreError> {
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT s.audio_path
                 FROM songs s
                 WHERE s.status = 'ok'
                   AND s.duplicate_of IS NULL
                   AND s.broken_reason IS NULL
                   AND s.audio_path != ''
                   AND NOT EXISTS (SELECT 1 FROM audio_loudness l WHERE l.path = s.audio_path)
                 GROUP BY s.audio_path
                 ORDER BY MAX(s.added_at) DESC, s.audio_path ASC
                 LIMIT ?1;",
            )?;
            let rows = stmt.query_map(params![limit], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert_song(store: &Store, id: &str, audio: &str, added_at: i64) {
        let id = id.to_string();
        let audio = audio.to_string();
        store
            .with_conn(move |conn| {
                conn.execute(
                    "INSERT INTO songs (id, notes_fingerprint, meta_key, folder, txt_path, title,
                        artist, duration_ms, audio_path, txt_mtime, added_at)
                     VALUES (?1, 'fp', 'mk', '/s', '/s/notes.txt', 't', 'a', 1000.0, ?2, 0, ?3);",
                    params![id, audio, added_at],
                )?;
                Ok(())
            })
            .unwrap();
    }

    fn record(path: &str, lufs: Option<f64>) -> AudioLoudnessRecord {
        AudioLoudnessRecord {
            path: path.to_string(),
            size: 10,
            mtime: 20,
            integrated_lufs: lufs,
            true_peak_dbtp: lufs.map(|_| -1.0),
            measured_at: 30,
        }
    }

    #[test]
    fn stores_and_replaces_a_measurement() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.get_audio_loudness("/a.mp3").unwrap(), None);
        store
            .put_audio_loudness(&record("/a.mp3", Some(-9.5)))
            .unwrap();
        let got = store.get_audio_loudness("/a.mp3").unwrap().unwrap();
        assert_eq!(got.integrated_lufs, Some(-9.5));
        assert!(got.matches(10, 20));
        assert!(!got.matches(11, 20));

        store.put_audio_loudness(&record("/a.mp3", None)).unwrap();
        let got = store.get_audio_loudness("/a.mp3").unwrap().unwrap();
        assert_eq!(got.integrated_lufs, None);

        assert!(store.delete_audio_loudness("/a.mp3").unwrap());
        assert_eq!(store.get_audio_loudness("/a.mp3").unwrap(), None);
    }

    #[test]
    fn lists_unmeasured_files_newest_first_once_each() {
        let store = Store::open_in_memory().unwrap();
        insert_song(&store, "old", "/old.mp3", 1);
        insert_song(&store, "new", "/new.mp3", 5);
        insert_song(&store, "shared-a", "/shared.mp3", 3);
        insert_song(&store, "shared-b", "/shared.mp3", 2);
        insert_song(&store, "done", "/done.mp3", 9);
        store
            .put_audio_loudness(&record("/done.mp3", Some(-12.0)))
            .unwrap();

        assert_eq!(
            store.audio_paths_to_measure(10).unwrap(),
            vec!["/new.mp3", "/shared.mp3", "/old.mp3"]
        );
        assert_eq!(store.audio_paths_to_measure(1).unwrap(), vec!["/new.mp3"]);
    }
}
