---
type: C4 Component
title: Settings client
status: stable
groma:
  id: settings-client
  parent: game-ui
  code:
    - scanner: typescript
      file: apps/desktop/src/hooks/useSettings.ts
  group: Native access
description: Keeps UI settings in sync with the native store.
---

Loads settings, applies updates and listens for settings changes, so every screen sees the same values.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/hooks/useSettings.ts](../../../../../../apps/desktop/src/hooks/useSettings.ts) | [apps/desktop/src-tauri/src/commands/settings.rs](../../../../../../apps/desktop/src-tauri/src/commands/settings.rs) | Reads and updates settings | Tauri IPC |
