---
type: C4 Component
title: PlaybackProgressBar
status: stable
groma:
  id: playbackprogressbar
  parent: desktop
  code:
    - scanner: react
      file: apps/desktop/src/components/PlaybackProgressBar.tsx
    - scanner: typescript
      file: apps/desktop/src/components/PlaybackProgressBar.tsx
      symbol: PlaybackProgressBar
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/PlaybackProgressBar.tsx](../../../../../../apps/desktop/src/components/PlaybackProgressBar.tsx) | [apps/desktop/src/components/GameplayView.tsx](../../../../../../apps/desktop/src/components/GameplayView.tsx) | Invokes supplied callbacks: getCurrentMs, onSeek | react |
