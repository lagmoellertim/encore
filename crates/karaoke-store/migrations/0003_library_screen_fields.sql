-- Migration 0003: Library screen fields and sort indexes

ALTER TABLE songs ADD COLUMN creator TEXT;
ALTER TABLE songs ADD COLUMN p1_name TEXT;
ALTER TABLE songs ADD COLUMN p2_name TEXT;
ALTER TABLE songs ADD COLUMN screen_color TEXT;
ALTER TABLE songs ADD COLUMN sort_title TEXT;
ALTER TABLE songs ADD COLUMN sort_artist TEXT;

UPDATE songs SET sort_title = LOWER(title), sort_artist = LOWER(artist) WHERE sort_title IS NULL;

CREATE INDEX IF NOT EXISTS idx_songs_sort_title ON songs(sort_title);
CREATE INDEX IF NOT EXISTS idx_songs_sort_artist ON songs(sort_artist);
