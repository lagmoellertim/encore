-- Preview starts were read from #START (seconds, stored as if milliseconds). They are now #PREVIEW, or a lead-in
-- before the first note. Clearing them makes the next rescan parse every song again and store the new value.
UPDATE songs SET preview_start_ms = NULL;
