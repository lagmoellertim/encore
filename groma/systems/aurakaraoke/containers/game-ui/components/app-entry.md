---
type: C4 Component
title: App entry
status: stable
groma:
  id: app-entry
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/main.tsx
    - scanner: typescript
      file: apps/desktop/src/main.tsx
    - scanner: react
      file: apps/desktop/src/App.tsx
    - scanner: typescript
      file: apps/desktop/src/App.tsx
      symbol: App
description: Boots React and mounts the providers.
---

Mounts the input router and focus provider around either the app shell or the design-system gallery (`?ah-gallery`, `?focus-test`), holds the top-level error boundary, and forwards console output to the native log in development.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/main.tsx](../../../../../../apps/desktop/src/main.tsx) | [apps/desktop/src/input/InputRouter.tsx](../../../../../../apps/desktop/src/input/InputRouter.tsx) | Mounts input routing | React render |
| [apps/desktop/src/main.tsx](../../../../../../apps/desktop/src/main.tsx) | [apps/desktop/src/focus/FocusContext.tsx](../../../../../../apps/desktop/src/focus/FocusContext.tsx) | Mounts focus handling | React render |
| [apps/desktop/src/App.tsx](../../../../../../apps/desktop/src/App.tsx) | [apps/desktop/src/shell/Shell.tsx](../../../../../../apps/desktop/src/shell/Shell.tsx) | Mounts the shell | React render |
