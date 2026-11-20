-- Migration 0009: remember which stem files the app wrote for a song.
-- NULL means the app did not write that file (for example, a song's own #INSTRUMENTAL is kept).

ALTER TABLE songs ADD COLUMN stems_vocals_file TEXT;
ALTER TABLE songs ADD COLUMN stems_instrumental_file TEXT;
