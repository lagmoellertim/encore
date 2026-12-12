-- A player's emoji: shown in their mic's colour circle while singing (and wherever the circle shows), kept with their
-- name so they have it from song to song. NULL: no emoji, the circle shows the mic.
ALTER TABLE singer_names ADD COLUMN emoji TEXT;
