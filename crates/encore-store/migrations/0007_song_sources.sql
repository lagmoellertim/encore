CREATE TABLE IF NOT EXISTS song_sources (
    source_id TEXT NOT NULL,
    result_id TEXT NOT NULL,
    song_id TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (source_id, result_id)
);
CREATE INDEX IF NOT EXISTS idx_song_sources_song_id ON song_sources(song_id);
