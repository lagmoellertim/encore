-- Migration 0017: black bars baked into video files, measured from their keyframes the first
-- time a song plays (encore-audio video_bars). A file that changes size or time is measured again.

CREATE TABLE IF NOT EXISTS video_bars (
    path TEXT PRIMARY KEY,
    size INTEGER NOT NULL,
    mtime_ms INTEGER NOT NULL,
    bars_x REAL NOT NULL,
    bars_y REAL NOT NULL
);
