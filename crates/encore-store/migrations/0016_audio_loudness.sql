-- Migration 0016: measured loudness of song audio files, so every song plays at one level.
-- Keyed by the file's path; size and mtime tell a changed file, which is measured again.
-- integrated_lufs and true_peak_dbtp are NULL for a file that could not be measured.

CREATE TABLE IF NOT EXISTS audio_loudness (
    path TEXT PRIMARY KEY NOT NULL,
    size INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    integrated_lufs REAL,
    true_peak_dbtp REAL,
    measured_at INTEGER NOT NULL
);
