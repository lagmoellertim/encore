---
type: C4 Component
title: Spatial focus
status: stable
groma:
  id: spatial-focus
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/focus/FocusContext.tsx
    - scanner: typescript
      file: apps/desktop/src/focus/FocusContext.tsx
    - scanner: typescript
      file: apps/desktop/src/focus/index.ts
    - scanner: typescript
      file: apps/desktop/src/focus/types.ts
    - scanner: react
      file: apps/desktop/src/focus/FocusRegion.tsx
    - scanner: typescript
      file: apps/desktop/src/focus/FocusRegion.tsx
    - scanner: typescript
      file: apps/desktop/src/focus/geometry.ts
    - scanner: typescript
      file: apps/desktop/src/focus/useFocusable.ts
      symbol: useFocusable
  group: Navigation
description: 2D focus navigation for controller and keyboard.
---

Finds the next focusable element geometrically from a direction action, and scrolls regions with GPU transforms to keep the focused item visible.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/focus/FocusContext.tsx](../../../../../../apps/desktop/src/focus/FocusContext.tsx) | [apps/desktop/src/input/useAction.ts](../../../../../../apps/desktop/src/input/useAction.ts) | Moves focus on actions | TypeScript call |
