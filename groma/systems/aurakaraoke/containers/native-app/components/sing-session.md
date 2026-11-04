---
type: C4 Component
title: Sing session
status: stable
groma:
  id: sing-session
  parent: native-app
  code:
    - scanner: rust
      file: apps/desktop/src-tauri/src/singing.rs
  group: Singing
description: Runs one pitch pipeline per mic during a song.
---

Created when a song starts, with a pipeline per mic configured from difficulty, song part and that mic's latency. Each pitch reading is paired with the song clock, processed against the song, and emitted to the UI as a sing frame.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src-tauri/src/singing.rs](../../../../../../apps/desktop/src-tauri/src/singing.rs) | [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | Emits sing frames | Tauri event |
| [apps/desktop/src-tauri/src/singing.rs](../../../../../../apps/desktop/src-tauri/src/singing.rs) | [crates/karaoke-core/src/pitch/pipeline.rs](../../../../../../crates/karaoke-core/src/pitch/pipeline.rs) | Processes pitch frames | Rust call |
| [apps/desktop/src-tauri/src/singing.rs](../../../../../../apps/desktop/src-tauri/src/singing.rs) | [crates/karaoke-audio/src/engine.rs](../../../../../../crates/karaoke-audio/src/engine.rs) | Reads the song clock | Rust call |
