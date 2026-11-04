---
id: TASK-39
title: SQLite store
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - store
milestone: m-1
dependencies:
  - TASK-38
type: feature
ordinal: 3000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| Topic | Decision |
| --- | --- |
| Crate | `rusqlite` with `bundled` (no system SQLite dependency) behind a `Store` type in a new crate **`karaoke-store`** (pure Rust, testable without Tauri). |
| Location | `<app data dir>/aura.db` (from `paths.rs`, TASK-37). Debug builds: `AURA_DATA_DIR` overrides it; the harness gets a `data_dir` option (default: a fresh temp dir per `app_start`, so tests never see the developer's data). |
| Migrations | Numbered SQL files embedded with `include_str!`, applied in order using `PRAGMA user_version`. Never edited after release, only appended. |
| Concurrency | One connection behind a mutex on a dedicated thread; commands send requests over a channel. WAL mode. |
| Old data | Not migrated (`localStorage`, `library_folders.json`). On first start with the new store, everything starts at defaults. |

**Schema v1** (only what Phase 1–2 use; profiles/sessions arrive with Phase 5 as new migrations):

| Table | Columns (key ones) |
| --- | --- |
| `settings` | `key` PK, `value` JSON |
| `library_folders` | `path` PK, `added_at` |
| `songs` | `id` PK (stable internal id, see *Song identity*), `notes_fingerprint`, `meta_key`, `folder`, `txt_path`, `title`, `artist`, `year`, `genre`, `language`, `edition`, `duration_ms`, `parts` (count), `is_duet`, `has_video`, `has_golden`, `has_vocals_stem`, `preview_start_ms`, `cover_path`, `audio_path`, `video_path`, `txt_mtime`, `added_at`, `broken_reason` (null when playable), `status` (`ok` / `missing` / `duplicate`), `missing_since`, `duplicate_of` |
| `songs_fts` | FTS5 over `title`, `artist`, `lyrics` (tokenizer `unicode61 remove_diacritics 2`) + a trigram FTS5 table over `title`/`artist` for substring matches |
| `mics` | `number` PK, `device_id`, `device_name`, `channel`, `gain`, `created_at` |
| `favorites` | `song_id` PK, `added_at` |
| `song_prefs` | `song_id` PK, `last_key` (−6…6), `last_setup` JSON (mic → singer, difficulty, part split), `play_count`, `last_played_at` |
| `scores` | `id` PK, `song_id`, `played_at`, `mic_number`, `part`, `singer_name` (null = anonymous), `profile_id` (null until Phase 5), `is_guest`, `difficulty`, `key_shift`, `score`, `notes_hit`, `notes_total`, `golden_hit`, `golden_total`, `rating` |

**Song identity.** Every version of a song is its own song: solo and duet versions, different editions, a different chart by another creator. Scores and favorites belong to that version. The identity still has to survive moving, renaming and small fixes to the file.

- `id`: an internal UUID, assigned when a song is first indexed and never derived from anything that can change. Scores, favorites and prefs reference it.
- `notes_fingerprint`: a hash of the normalised **musical content**: every part's notes (type, start beat, length, pitch, syllable text), BPM and GAP. Header text, file name, folder, encoding and line endings are ignored. Two versions with different charts differ here; the same file in another folder doesn't.
- `meta_key`: normalised `artist + title + edition + part count`, used only as a fallback hint, never as the identity.

How a rescan matches files to known songs, first rule that matches wins:

| Case | Match rule | Result |
| --- | --- | --- |
| Unchanged | same `txt_path` and `txt_mtime` | same id, nothing parsed |
| Edited in place | same `txt_path`, file changed | same id, fingerprint updated |
| Moved / renamed / re-downloaded | path is new, `notes_fingerprint` equals a song whose file is gone | same id, path updated |
| Moved **and** edited | path new, fingerprint new, exactly **one** vanished song with the same `meta_key` | same id (logged as "re-linked") |
| Anything else | — | new id; ambiguous cases are never merged |
| Two files with identical fingerprints at once (duplicate copies) | — | both are indexed; the one indexed later (then: the longer `txt_path`, then the lexically larger one) is flagged `duplicate_of` the other, so the choice is the same on every rescan (shown once in the library; duplicate handling UI comes later) |

Songs whose files disappear are kept as `missing` for 30 days, so their scores come back if the folder returns (e.g. an external drive); after that they're deleted along with their records.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 `karaoke-store` has unit tests for migrations, every table's read/write, the fingerprint normalisation (same chart in another folder or encoding = same fingerprint; solo vs duet version = different) and every row of the rescan matching table; the app creates the DB on first start.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Created pure Rust `crates/karaoke-store` with embedded migrations (`migrations/0001_init.sql`) executed using `PRAGMA user_version`.
- Schema v1 tables: `settings`, `library_folders`, `songs`, `songs_fts` (FTS5 unicode61 tokenizer), `songs_trigram` (FTS5 trigram tokenizer), `mics`, `favorites`, `song_prefs`, and `scores`.
- Dedicated worker thread architecture: `Store` actor owns the SQLite connection behind an MPSC channel with synchronous response oneshots; WAL mode, foreign keys enabled, and 5-second busy timeout configured via `rusqlite::Connection::busy_timeout`.
- Implemented song identity and normalisation:
  - Stable UUID `id` generated once at initial indexing.
  - `notes_fingerprint`: SHA-256 hash over normalized musical content (part notes: type, start beat, duration, pitch, syllable; BPM; GAP) ignoring file path, folder, metadata headers, encoding, and line endings.
  - `meta_key`: Lowercased and whitespace-collapsed `artist|title|edition|parts` string fallback hint.
- Rescan matching engine (`rescan.rs`) implementing all 6 specified matching rules in precedence order:
  1. Unchanged (`txt_path` + `txt_mtime` match): retains ID and record, skips reparsing.
  2. Edited in place (`txt_path` match, mtime changed): retains ID, updates fingerprint and metadata.
  3. Moved / renamed (new path, `notes_fingerprint` matches vanished song): re-links existing ID, updates path.
  4. Moved and edited (new path, new fingerprint, exactly one vanished song with matching `meta_key`): re-links existing ID.
  5. Anything else / ambiguous: inserts as new song ID without merging.
  6. Duplicate copies (multiple files with identical fingerprint): primary selected by earliest `added_at`, shortest `txt_path`, then lexical tie-break; duplicate flagged with `duplicate_of`.
- Implemented 30-day missing song retention and pruning (`prune_missing_songs`).
- Comprehensive unit tests (15 unit tests in `karaoke-store`) covering migrations, CRUD operations on all tables, FTS/trigram search queries, fingerprint normalisation across encodings/folders, all 6 rescan matching scenarios, and 30-day missing song retention/pruning.
- Integrated `Store` into `AppState` in Tauri backend (`aura.db` in `app_data_dir`) and extended dev harness with isolated `data_dir` option defaulting to a fresh temp directory per run (`target/dev-harness/data-dirs/run-*`).
- Verification passed: `cargo test --workspace` (48 tests), `pnpm harness:selftest`, `pnpm harness:smokewalk`, `pnpm verify`, and `pnpm check-release`.
<!-- SECTION:FINAL_SUMMARY:END -->
