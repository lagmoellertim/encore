---
type: C4 Component
title: TopGameBar
status: stable
groma:
  id: topgamebar
  parent: desktop
  code:
    - scanner: react
      file: apps/desktop/src/components/shell/TopGameBar.tsx
    - scanner: typescript
      file: apps/desktop/src/components/shell/TopGameBar.tsx
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/shell/TopGameBar.tsx](../../../../../../apps/desktop/src/components/shell/TopGameBar.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callbacks: onOpenSearch, onOpenSettings, onSelectPrimarySort, onSelectSubFilter | react |
