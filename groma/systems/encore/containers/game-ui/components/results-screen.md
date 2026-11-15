---
type: C4 Component
title: Results
status: stable
groma:
  id: results-screen
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/components/ResultsView.tsx
    - scanner: typescript
      file: apps/desktop/src/components/ResultsView.tsx
      symbol: ResultsView
  group: Legacy screens
description: Shows scores after a song (legacy look).
---

Displays each singer's score breakdown and rating when a song ends.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/ResultsView.tsx](../../../../../../apps/desktop/src/components/ResultsView.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callback: onPlayAgain | react |
