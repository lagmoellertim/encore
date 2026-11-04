---
type: C4 Component
title: Library rescan
status: stable
groma:
  id: library-rescan
  parent: native-app
  code:
    - scanner: rust
      file: crates/karaoke-store/src/rescan.rs
    - scanner: rust
      file: crates/karaoke-store/src/scan.rs
    - scanner: rust
      file: crates/karaoke-store/src/identity.rs
  group: Song library
description: Reconciles song folders with the library.
---

Walks folders for `.txt` files, resolves their audio, video and cover files case-insensitively, and parses them. Songs keep their identity across moves and edits through path, notes fingerprint and a normalized metadata key, and missing songs and duplicates are tracked rather than dropped.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [crates/karaoke-store/src/rescan.rs](../../../../../../crates/karaoke-store/src/rescan.rs) | [crates/karaoke-store/src/store.rs](../../../../../../crates/karaoke-store/src/store.rs) | Applies rescan batches | Rust call |
| [crates/karaoke-store/src/scan.rs](../../../../../../crates/karaoke-store/src/scan.rs) | [crates/karaoke-core/src/ultrastar/mod.rs](../../../../../../crates/karaoke-core/src/ultrastar/mod.rs) | Parses song files | Rust call |
| [crates/karaoke-store/src/scan.rs](../../../../../../crates/karaoke-store/src/scan.rs) | [song-folders](../../../../../externals/song-folders.md) | Walks song files | Filesystem |
