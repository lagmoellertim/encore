-- Songs on their way (doc-33 part 9): a pending or failed row in songs carries the id of its download job.
ALTER TABLE songs ADD COLUMN download_job_id TEXT;
CREATE INDEX IF NOT EXISTS idx_songs_download_job_id ON songs(download_job_id);
