---
type: C4 Component
title: Input router
status: stable
groma:
  id: input-router
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/input/InputRouter.tsx
    - scanner: typescript
      file: apps/desktop/src/input/InputRouter.tsx
    - scanner: typescript
      file: apps/desktop/src/input/index.ts
    - scanner: typescript
      file: apps/desktop/src/input/types.ts
    - scanner: typescript
      file: apps/desktop/src/input/context.ts
    - scanner: typescript
      file: apps/desktop/src/input/useAction.ts
    - scanner: typescript
      file: apps/desktop/src/input/useInputDevice.ts
    - scanner: react
      file: apps/desktop/src/input/useScope.tsx
    - scanner: typescript
      file: apps/desktop/src/input/useScope.tsx
    - scanner: typescript
      file: apps/desktop/src/hooks/useGameInput.ts
  group: Navigation
description: Unifies pad, keyboard and mouse into semantic actions.
---

Screens subscribe to actions such as confirm or back rather than to devices, with scopes deciding who receives them. It handles repeat behavior and tracks the active device so hints show the right glyphs.
