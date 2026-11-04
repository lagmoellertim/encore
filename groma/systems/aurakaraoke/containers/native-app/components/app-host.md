---
type: C4 Component
title: Application host
status: stable
groma:
  id: app-host
  parent: native-app
  code:
    - scanner: rust
      file: apps/desktop/src-tauri/src/lib.rs
      symbol: run
    - scanner: rust
      file: apps/desktop/src-tauri/src/main.rs
      symbol: main
    - scanner: rust
      file: apps/desktop/src-tauri/src/state.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/paths.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/window.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/error.rs
  technology: Tauri v2
  group: Application
description: Starts the app and wires its services together.
---

Resolves the app data directory, opens the store, creates the audio engine and mic registry, starts the gamepad service and the background library scan, and mounts IPC. Also owns shared app state, the main window and headless mode, and the typed error codes returned to the UI. A page load releases all mic leases and ends any sing session.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src-tauri/src/lib.rs](../../../../../../apps/desktop/src-tauri/src/lib.rs) | [crates/karaoke-store/src/store.rs](../../../../../../crates/karaoke-store/src/store.rs) | Opens the database | Rust call |
| [apps/desktop/src-tauri/src/lib.rs](../../../../../../apps/desktop/src-tauri/src/lib.rs) | [crates/karaoke-audio/src/engine.rs](../../../../../../crates/karaoke-audio/src/engine.rs) | Starts the audio engine | Rust call |
| [apps/desktop/src-tauri/src/lib.rs](../../../../../../apps/desktop/src-tauri/src/lib.rs) | [apps/desktop/src-tauri/src/mics/mod.rs](../../../../../../apps/desktop/src-tauri/src/mics/mod.rs) | Creates the mic registry | Rust call |
| [apps/desktop/src-tauri/src/lib.rs](../../../../../../apps/desktop/src-tauri/src/lib.rs) | [apps/desktop/src-tauri/src/gamepad.rs](../../../../../../apps/desktop/src-tauri/src/gamepad.rs) | Starts gamepad polling | Rust call |
| [apps/desktop/src-tauri/src/lib.rs](../../../../../../apps/desktop/src-tauri/src/lib.rs) | [apps/desktop/src-tauri/src/commands/library.rs](../../../../../../apps/desktop/src-tauri/src/commands/library.rs) | Starts background scan | Rust call |
| [apps/desktop/src-tauri/src/lib.rs](../../../../../../apps/desktop/src-tauri/src/lib.rs) | [apps/desktop/src-tauri/src/ipc.rs](../../../../../../apps/desktop/src-tauri/src/ipc.rs) | Mounts IPC | Rust call |
