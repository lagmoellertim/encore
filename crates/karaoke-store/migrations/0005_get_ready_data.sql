CREATE TABLE IF NOT EXISTS last_setup_slots (
    slot_index INTEGER PRIMARY KEY,
    mic_number INTEGER NOT NULL,
    part_index INTEGER NOT NULL,
    singer TEXT,
    difficulty TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS singer_names (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    last_used_at INTEGER NOT NULL
);
