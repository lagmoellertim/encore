---
type: C4 Component
title: Library rescan
status: stable
groma:
  id: library-rescan
  parent: native-app
  code:
    - scanner: rust
      file: crates/encore-store/src/rescan.rs
    - scanner: rust
      file: crates/encore-store/src/scan.rs
    - scanner: rust
      file: crates/encore-store/src/identity.rs
  group: Song library
description: Reconciles song folders with the library.
---

Walks folders for `.txt` files, resolves their audio, video and cover files case-insensitively, and parses them. Songs keep their identity across moves and edits through path, notes fingerprint and a normalized metadata key, and missing songs and duplicates are tracked rather than dropped.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [crates/encore-store/src/rescan.rs](../../../../../../crates/encore-store/src/rescan.rs) | [crates/encore-store/src/store.rs](../../../../../../crates/encore-store/src/store.rs) | Applies rescan batches | Rust call |
| [crates/encore-store/src/scan.rs](../../../../../../crates/encore-store/src/scan.rs) | [crates/encore-core/src/ultrastar/mod.rs](../../../../../../crates/encore-core/src/ultrastar/mod.rs) | Parses song files | Rust call |
| [crates/encore-store/src/scan.rs](../../../../../../crates/encore-store/src/scan.rs) | [song-folders](../../../../../externals/song-folders.md) | Walks song files | Filesystem |
