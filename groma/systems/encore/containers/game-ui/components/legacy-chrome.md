---
type: C4 Component
title: Legacy chrome
status: stable
groma:
  id: legacy-chrome
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/components/shell/TopGameBar.tsx
    - scanner: typescript
      file: apps/desktop/src/components/shell/TopGameBar.tsx
    - scanner: react
      file: apps/desktop/src/components/shell/ControllerHintBar.tsx
    - scanner: typescript
      file: apps/desktop/src/components/shell/ControllerHintBar.tsx
    - scanner: react
      file: apps/desktop/src/components/shell/AmbientBackdrop.tsx
    - scanner: typescript
      file: apps/desktop/src/components/shell/AmbientBackdrop.tsx
      symbol: AmbientBackdrop
    - scanner: react
      file: apps/desktop/src/components/ControllerHints.tsx
    - scanner: typescript
      file: apps/desktop/src/components/ControllerHints.tsx
  group: Legacy screens
description: Top bar, hint bar and backdrop of the legacy screens.
---

Shared frame around the legacy screens, retired along with them as they move to the design system.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/shell/TopGameBar.tsx](../../../../../../apps/desktop/src/components/shell/TopGameBar.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callbacks: onOpenSearch, onOpenSettings, onSelectPrimarySort, onSelectSubFilter | react |
