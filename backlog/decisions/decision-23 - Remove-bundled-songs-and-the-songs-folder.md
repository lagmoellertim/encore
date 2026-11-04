---
id: decision-23
title: Remove bundled songs and the songs folder
date: '2026-11-02'
status: accepted
---
## Context

Songs must never be versioned.

## Decision

- Deprecated the `songs/` repository folder and purged all audio files from git history. Songs must never be versioned.
- Removed `create_bundled_demo_songs` from the Rust backend and mock song constants from `api.ts`.
- Configured default library resolution to the user directory (`dirs::audio_dir()/AuraKaraoke` or `<user_home>/AuraKaraoke/songs`).
- Added `tools/dev-harness/test-library.ts` to generate minimal, non-copyrighted synthetic UltraStar test tracks dynamically for dev harness and E2E tests under `target/test-songs` (via `AURA_LIBRARY_DIR`).

## Consequences

None recorded.
