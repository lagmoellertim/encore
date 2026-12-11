-- Events: a get-together whose rounds are collected, then ended and looked back on. The rounds keep their own copy
-- of the song's title and artist and no foreign key to songs, so an event stays whole when a song leaves the library.
CREATE TABLE IF NOT EXISTS events (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    ended_at INTEGER
);

CREATE TABLE IF NOT EXISTS event_rounds (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL,
    song_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    is_duet INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    key_shift INTEGER NOT NULL,
    played_at INTEGER NOT NULL,
    FOREIGN KEY(event_id) REFERENCES events(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_event_rounds_event ON event_rounds(event_id, played_at);

-- One row per mic of a round; singers without a name are kept (singer_name NULL) but count nowhere.
CREATE TABLE IF NOT EXISTS event_scores (
    round_id TEXT NOT NULL,
    mic_number INTEGER NOT NULL,
    part INTEGER NOT NULL,
    singer_name TEXT,
    profile_id TEXT,
    difficulty TEXT NOT NULL,
    score INTEGER NOT NULL,
    notes_hit INTEGER NOT NULL,
    notes_total INTEGER NOT NULL,
    golden_hit INTEGER NOT NULL,
    golden_total INTEGER NOT NULL,
    max_combo INTEGER NOT NULL,
    accuracy REAL NOT NULL,
    rating TEXT NOT NULL,
    best_line_text TEXT,
    best_line_ratio REAL,
    PRIMARY KEY (round_id, mic_number),
    FOREIGN KEY(round_id) REFERENCES event_rounds(id) ON DELETE CASCADE
);
