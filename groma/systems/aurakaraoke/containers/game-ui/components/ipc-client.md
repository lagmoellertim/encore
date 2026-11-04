---
type: C4 Component
title: IPC client
status: stable
groma:
  id: ipc-client
  parent: game-ui
  code:
    - scanner: typescript
      file: apps/desktop/src/services/api.ts
    - scanner: typescript
      file: apps/desktop/src/ipc/bindings.ts
    - scanner: typescript
      file: apps/desktop/src/ipc/debug_bindings.ts
    - scanner: typescript
      file: apps/desktop/src/ipc/index.ts
      symbol: unwrap
    - scanner: typescript
      file: apps/desktop/src/types.ts
  technology: Tauri IPC, Specta
  group: Native access
description: Typed access to native commands and events.
---

Generated Specta bindings (not edited by hand), the `services/api.ts` wrappers screens call, and shared app types. It also converts local file paths to asset URLs for covers and media.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | [apps/desktop/src/components/GameplayView.tsx](../../../../../../apps/desktop/src/components/GameplayView.tsx) | Delivers sing frames | listener callback |
| [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | [apps/desktop/src-tauri/src/ipc.rs](../../../../../../apps/desktop/src-tauri/src/ipc.rs) | Invokes native commands | Tauri IPC |
| [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | [song-folders](../../../../../externals/song-folders.md) | Loads covers and media | Tauri asset protocol |
