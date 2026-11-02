-- Migration 0001: Initial schema for AuraKaraoke store

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS library_folders (
    path TEXT PRIMARY KEY,
    added_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS songs (
    id TEXT PRIMARY KEY,
    notes_fingerprint TEXT NOT NULL,
    meta_key TEXT NOT NULL,
    folder TEXT NOT NULL,
    txt_path TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    year INTEGER,
    genre TEXT,
    language TEXT,
    edition TEXT,
    duration_ms REAL NOT NULL,
    parts INTEGER NOT NULL DEFAULT 1,
    is_duet INTEGER NOT NULL DEFAULT 0,
    has_video INTEGER NOT NULL DEFAULT 0,
    has_golden INTEGER NOT NULL DEFAULT 0,
    has_vocals_stem INTEGER NOT NULL DEFAULT 0,
    preview_start_ms REAL,
    cover_path TEXT,
    audio_path TEXT NOT NULL,
    video_path TEXT,
    txt_mtime INTEGER NOT NULL,
    added_at INTEGER NOT NULL,
    broken_reason TEXT,
    status TEXT NOT NULL DEFAULT 'ok',
    missing_since INTEGER,
    duplicate_of TEXT,
    FOREIGN KEY(duplicate_of) REFERENCES songs(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_songs_notes_fingerprint ON songs(notes_fingerprint);
CREATE INDEX IF NOT EXISTS idx_songs_meta_key ON songs(meta_key);
CREATE INDEX IF NOT EXISTS idx_songs_txt_path ON songs(txt_path);
CREATE INDEX IF NOT EXISTS idx_songs_status ON songs(status);

CREATE VIRTUAL TABLE IF NOT EXISTS songs_fts USING fts5(
    song_id UNINDEXED,
    title,
    artist,
    lyrics,
    tokenize='unicode61 remove_diacritics 2'
);

CREATE VIRTUAL TABLE IF NOT EXISTS songs_trigram USING fts5(
    song_id UNINDEXED,
    title,
    artist,
    tokenize='trigram'
);

CREATE TABLE IF NOT EXISTS mics (
    number INTEGER PRIMARY KEY,
    device_id TEXT NOT NULL,
    device_name TEXT NOT NULL,
    channel INTEGER NOT NULL,
    gain REAL NOT NULL DEFAULT 1.0,
    created_at INTEGER NOT NULL,
    color TEXT
);

CREATE TABLE IF NOT EXISTS favorites (
    song_id TEXT PRIMARY KEY,
    added_at INTEGER NOT NULL,
    FOREIGN KEY(song_id) REFERENCES songs(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS song_prefs (
    song_id TEXT PRIMARY KEY,
    last_key INTEGER NOT NULL DEFAULT 0,
    last_setup TEXT,
    play_count INTEGER NOT NULL DEFAULT 0,
    last_played_at INTEGER,
    FOREIGN KEY(song_id) REFERENCES songs(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS scores (
    id TEXT PRIMARY KEY,
    song_id TEXT NOT NULL,
    played_at INTEGER NOT NULL,
    mic_number INTEGER NOT NULL,
    part INTEGER NOT NULL,
    singer_name TEXT,
    profile_id TEXT,
    is_guest INTEGER NOT NULL DEFAULT 0,
    difficulty TEXT NOT NULL,
    key_shift INTEGER NOT NULL DEFAULT 0,
    score INTEGER NOT NULL,
    notes_hit INTEGER NOT NULL,
    notes_total INTEGER NOT NULL,
    golden_hit INTEGER NOT NULL,
    golden_total INTEGER NOT NULL,
    rating TEXT NOT NULL,
    FOREIGN KEY(song_id) REFERENCES songs(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_scores_song_id ON scores(song_id);
