---
type: C4 Component
title: IPC commands
status: stable
groma:
  id: ipc-commands
  parent: native-app
  code:
    - scanner: rust
      file: apps/desktop/src-tauri/src/commands/mod.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/commands/playback.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/commands/settings.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/commands/singing.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/ipc.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/library/mod.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/library/scan.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/commands/library.rs
    - scanner: rust
      file: apps/desktop/src-tauri/src/commands/mics.rs
  technology: Tauri commands, Specta
  group: Application
description: Typed command surface the UI calls.
---

Thin Tauri commands for the library, mics, playback, settings and singing, delegating to the services behind them. Specta generates the TypeScript bindings from these signatures. Library commands also add and remove folders, widen the asset protocol scope and trigger rescans. Debug-only commands exist in development builds and are stripped from release builds.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src-tauri/src/commands/playback.rs](../../../../../../apps/desktop/src-tauri/src/commands/playback.rs) | [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | Emits playback ticks | Tauri event |
| [apps/desktop/src-tauri/src/commands/library.rs](../../../../../../apps/desktop/src-tauri/src/commands/library.rs) | [apps/desktop/src/shell/ShellContext.tsx](../../../../../../apps/desktop/src/shell/ShellContext.tsx) | Reports scan progress | Tauri event |
| [apps/desktop/src-tauri/src/commands/settings.rs](../../../../../../apps/desktop/src-tauri/src/commands/settings.rs) | [apps/desktop/src/hooks/useSettings.ts](../../../../../../apps/desktop/src/hooks/useSettings.ts) | Announces settings changes | Tauri event |
| [apps/desktop/src-tauri/src/commands/library.rs](../../../../../../apps/desktop/src-tauri/src/commands/library.rs) | [crates/karaoke-store/src/rescan.rs](../../../../../../crates/karaoke-store/src/rescan.rs) | Runs rescans | Rust call |
| [apps/desktop/src-tauri/src/commands/library.rs](../../../../../../apps/desktop/src-tauri/src/commands/library.rs) | [crates/karaoke-store/src/scan.rs](../../../../../../crates/karaoke-store/src/scan.rs) | Collects song files | Rust call |
| [apps/desktop/src-tauri/src/commands/library.rs](../../../../../../apps/desktop/src-tauri/src/commands/library.rs) | [crates/karaoke-store/src/store.rs](../../../../../../crates/karaoke-store/src/store.rs) | Queries the library | Rust call |
| [apps/desktop/src-tauri/src/commands/library.rs](../../../../../../apps/desktop/src-tauri/src/commands/library.rs) | [crates/karaoke-core/src/ultrastar/parser.rs](../../../../../../crates/karaoke-core/src/ultrastar/parser.rs) | Loads song files | Rust call |
| [apps/desktop/src-tauri/src/commands/mics.rs](../../../../../../apps/desktop/src-tauri/src/commands/mics.rs) | [apps/desktop/src-tauri/src/mics/mod.rs](../../../../../../apps/desktop/src-tauri/src/mics/mod.rs) | Manages mics | Rust call |
| [apps/desktop/src-tauri/src/commands/playback.rs](../../../../../../apps/desktop/src-tauri/src/commands/playback.rs) | [crates/karaoke-audio/src/playback.rs](../../../../../../crates/karaoke-audio/src/playback.rs) | Controls song playback | Rust call |
| [apps/desktop/src-tauri/src/commands/playback.rs](../../../../../../apps/desktop/src-tauri/src/commands/playback.rs) | [crates/karaoke-audio/src/engine.rs](../../../../../../crates/karaoke-audio/src/engine.rs) | Controls previews and sounds | Rust call |
| [apps/desktop/src-tauri/src/commands/settings.rs](../../../../../../apps/desktop/src-tauri/src/commands/settings.rs) | [crates/karaoke-store/src/store.rs](../../../../../../crates/karaoke-store/src/store.rs) | Persists settings | Rust call |
| [apps/desktop/src-tauri/src/commands/singing.rs](../../../../../../apps/desktop/src-tauri/src/commands/singing.rs) | [apps/desktop/src-tauri/src/singing.rs](../../../../../../apps/desktop/src-tauri/src/singing.rs) | Starts the session | Rust call |
| [apps/desktop/src-tauri/src/commands/singing.rs](../../../../../../apps/desktop/src-tauri/src/commands/singing.rs) | [apps/desktop/src-tauri/src/mics/mod.rs](../../../../../../apps/desktop/src-tauri/src/mics/mod.rs) | Routes mic pitch | Rust call |
