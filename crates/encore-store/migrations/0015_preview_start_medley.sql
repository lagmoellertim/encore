-- The preview now starts at the song's #MEDLEYSTARTBEAT (where the most happens) when it has one. Clearing the stored
-- starts makes the next rescan parse every song again and store the new value (as 0011 did).
UPDATE songs SET preview_start_ms = NULL;
