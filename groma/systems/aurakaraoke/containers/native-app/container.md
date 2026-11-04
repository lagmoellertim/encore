---
type: C4 Container
title: Native app
status: stable
groma:
  id: native-app
  parent: aurakaraoke
  technology: Rust, Tauri v2
description: Rust process that owns audio, video, pitch, gamepads and data.
---

The Tauri desktop process, built from the app crate and the karaoke-core, karaoke-audio and karaoke-store libraries. Work enters through typed IPC commands from the Game UI; results and live data go back as Tauri events, plus a local WebSocket for video frames. It also owns the SQLite database, `aura.db`, in the app data directory.
