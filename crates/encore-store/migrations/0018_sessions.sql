-- Events become sessions: an optional get-together that keeps its own people, with their emojis.
-- New tables and a copy, as each ALTER TABLE … RENAME checks the whole schema again. The old tables go children first,
-- so that no cascade takes rows along.
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    ended_at INTEGER
);

CREATE TABLE session_rounds (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    song_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    is_duet INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    key_shift INTEGER NOT NULL,
    played_at INTEGER NOT NULL,
    FOREIGN KEY(session_id) REFERENCES sessions(id) ON DELETE CASCADE
);

CREATE INDEX idx_session_rounds_session ON session_rounds(session_id, played_at);

-- One row per mic of a round; singers without a name are kept (singer_name NULL) but count nowhere.
CREATE TABLE session_scores (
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
    FOREIGN KEY(round_id) REFERENCES session_rounds(id) ON DELETE CASCADE
);

INSERT INTO sessions (id, name, started_at, ended_at)
SELECT id, name, started_at, ended_at FROM events ORDER BY rowid;

INSERT INTO session_rounds (id, session_id, song_id, title, artist, is_duet, duration_ms, key_shift, played_at)
SELECT id, event_id, song_id, title, artist, is_duet, duration_ms, key_shift, played_at FROM event_rounds ORDER BY rowid;

INSERT INTO session_scores (round_id, mic_number, part, singer_name, profile_id, difficulty, score, notes_hit,
    notes_total, golden_hit, golden_total, max_combo, accuracy, rating, best_line_text, best_line_ratio)
SELECT round_id, mic_number, part, singer_name, profile_id, difficulty, score, notes_hit,
    notes_total, golden_hit, golden_total, max_combo, accuracy, rating, best_line_text, best_line_ratio
FROM event_scores ORDER BY rowid;

DROP TABLE event_scores;
DROP TABLE event_rounds;
DROP TABLE events;

-- Who is in a session. Someone taken out of it (is_here 0) keeps the emoji for the rounds they sang.
CREATE TABLE IF NOT EXISTS session_singers (
    session_id TEXT NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE,
    emoji TEXT,
    last_used_at INTEGER NOT NULL,
    is_here INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (session_id, name),
    FOREIGN KEY(session_id) REFERENCES sessions(id) ON DELETE CASCADE
);

INSERT OR IGNORE INTO session_singers (session_id, name, emoji, last_used_at)
SELECT r.session_id, s.singer_name, max(n.emoji), max(r.played_at) * 1000
FROM session_scores s
JOIN session_rounds r ON r.id = s.round_id
LEFT JOIN singer_names n ON n.name = s.singer_name
WHERE s.singer_name IS NOT NULL AND trim(s.singer_name) != ''
GROUP BY r.session_id, s.singer_name COLLATE NOCASE;

-- Get Ready's last setup in the running session. last_setup_slots stays as it was before the session, for after it.
CREATE TABLE IF NOT EXISTS session_setup_slots (
    slot_index INTEGER PRIMARY KEY,
    mic_number INTEGER NOT NULL,
    part_index INTEGER NOT NULL,
    singer TEXT,
    difficulty TEXT NOT NULL
);

INSERT INTO session_setup_slots (slot_index, mic_number, part_index, singer, difficulty)
SELECT slot_index, mic_number, part_index, NULL, difficulty FROM last_setup_slots
WHERE EXISTS (SELECT 1 FROM sessions WHERE ended_at IS NULL);
