-- Migration 0008: Vocal splitting models table and per-song stem records

CREATE TABLE IF NOT EXISTS stem_models (
    id TEXT PRIMARY KEY NOT NULL,
    downloaded INTEGER NOT NULL DEFAULT 0,
    speed REAL,
    tested_on TEXT,
    bytes INTEGER NOT NULL DEFAULT 0
);

ALTER TABLE songs ADD COLUMN stems_by TEXT;
ALTER TABLE songs ADD COLUMN stems_skipped INTEGER NOT NULL DEFAULT 0;
ALTER TABLE songs ADD COLUMN stems_bytes INTEGER NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_songs_needs_stems
    ON songs(added_at DESC, id ASC)
    WHERE status = 'ok'
      AND duplicate_of IS NULL
      AND broken_reason IS NULL
      AND has_vocals_stem = 0
      AND stems_by IS NULL
      AND stems_skipped = 0;

CREATE INDEX IF NOT EXISTS idx_songs_stems_by
    ON songs(stems_by)
    WHERE stems_by IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_songs_active_vocals
    ON songs(status, duplicate_of, has_vocals_stem, stems_by);

CREATE INDEX IF NOT EXISTS idx_song_sources_added_at
    ON song_sources(added_at DESC, song_id);
