---
type: C4 Component
title: ResultsView
status: stable
groma:
  id: resultsview
  parent: desktop
  code:
    - scanner: react
      file: apps/desktop/src/components/ResultsView.tsx
    - scanner: typescript
      file: apps/desktop/src/components/ResultsView.tsx
      symbol: ResultsView
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/ResultsView.tsx](../../../../../../apps/desktop/src/components/ResultsView.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callback: onPlayAgain | react |
