---
type: C4 Component
title: Library store
status: stable
groma:
  id: store
  parent: native-app
  code:
    - scanner: rust
      file: crates/karaoke-store/src/store.rs
    - scanner: rust
      file: crates/karaoke-store/src/lib.rs
    - scanner: rust
      file: crates/karaoke-store/src/schema.rs
    - scanner: rust
      file: crates/karaoke-store/src/settings.rs
    - scanner: rust
      file: crates/karaoke-store/src/migrations.rs
  technology: SQLite, rusqlite
  group: Song library
description: Reads and writes the SQLite database.
---

Opens `aura.db`, applies migrations, and serves songs, favorites, song preferences, library folders, mics, device latencies, scores and settings. Writes go through a transaction API, and rescans apply as one batch. Holds the record types and the validated settings model. The database is embedded and has no boundary of its own on this map.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [crates/karaoke-store/src/store.rs](../../../../../../crates/karaoke-store/src/store.rs) | [crates/karaoke-store/src/search.rs](../../../../../../crates/karaoke-store/src/search.rs) | Searches songs | Rust call |
