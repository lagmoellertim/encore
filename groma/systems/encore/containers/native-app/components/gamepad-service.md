---
type: C4 Component
title: Gamepad service
status: stable
groma:
  id: gamepad-service
  parent: native-app
  code:
    - scanner: rust
      file: apps/desktop/src-tauri/src/gamepad.rs
  technology: gilrs
  group: Application
description: Polls game controllers and reports input to the UI.
---

Background poller at about 250 Hz that normalizes buttons, detects the controller family so the UI can show matching glyphs, and emits pad input and device-change events.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src-tauri/src/gamepad.rs](../../../../../../apps/desktop/src-tauri/src/gamepad.rs) | [apps/desktop/src/input/InputRouter.tsx](../../../../../../apps/desktop/src/input/InputRouter.tsx) | Emits pad input | Tauri event |
| [apps/desktop/src-tauri/src/gamepad.rs](../../../../../../apps/desktop/src-tauri/src/gamepad.rs) | [game-controllers](../../../../../externals/game-controllers.md) | Polls controller state | gilrs |
