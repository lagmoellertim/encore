---
type: C4 Component
title: Mic registry
status: stable
groma:
  id: mic-registry
  parent: native-app
  code:
    - scanner: rust
      file: apps/desktop/src-tauri/src/mics/mod.rs
  group: Singing
description: Tracks numbered mics and who is listening to them.
---

Maps each numbered mic to a device and input channel, re-binding re-plugged devices by device ID, then name and channel count. Leases keep mic streams open only while something listens, and it publishes levels, pitch and mic changes to the UI. Mic setup and device latency persist through the store.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src-tauri/src/mics/mod.rs](../../../../../../apps/desktop/src-tauri/src/mics/mod.rs) | [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | Emits mic updates | Tauri event |
| [apps/desktop/src-tauri/src/mics/mod.rs](../../../../../../apps/desktop/src-tauri/src/mics/mod.rs) | [apps/desktop/src-tauri/src/singing.rs](../../../../../../apps/desktop/src-tauri/src/singing.rs) | Delivers pitch readings | registered callback |
| [apps/desktop/src-tauri/src/mics/mod.rs](../../../../../../apps/desktop/src-tauri/src/mics/mod.rs) | [crates/karaoke-audio/src/input.rs](../../../../../../crates/karaoke-audio/src/input.rs) | Opens mic streams | Rust call |
| [apps/desktop/src-tauri/src/mics/mod.rs](../../../../../../apps/desktop/src-tauri/src/mics/mod.rs) | [crates/karaoke-store/src/store.rs](../../../../../../crates/karaoke-store/src/store.rs) | Persists mic setup | Rust call |
