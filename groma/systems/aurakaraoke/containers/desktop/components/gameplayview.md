---
type: C4 Component
title: GameplayView
status: stable
groma:
  id: gameplayview
  parent: desktop
  code:
    - scanner: react
      file: apps/desktop/src/components/GameplayView.tsx
    - scanner: typescript
      file: apps/desktop/src/components/GameplayView.tsx
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/GameplayView.tsx](../../../../../../apps/desktop/src/components/GameplayView.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callbacks: onFinishMatch, onUpdatePitchDifficulty | react |
