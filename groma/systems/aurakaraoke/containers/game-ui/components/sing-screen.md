---
type: C4 Component
title: Sing screen
status: stable
groma:
  id: sing-screen
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/components/GameplayView.tsx
    - scanner: typescript
      file: apps/desktop/src/components/GameplayView.tsx
    - scanner: react
      file: apps/desktop/src/components/PlaybackProgressBar.tsx
    - scanner: typescript
      file: apps/desktop/src/components/PlaybackProgressBar.tsx
      symbol: PlaybackProgressBar
  technology: HTML5 canvas
  group: Legacy screens
description: Plays a song and draws the note highway (legacy look).
---

Starts playback and the sing session, draws notes, lyrics and pitch cursors on a canvas from sing frames, and keeps the score totals shown during the song. Also has the pause menu, progress bar and development telemetry HUD.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/GameplayView.tsx](../../../../../../apps/desktop/src/components/GameplayView.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callbacks: onFinishMatch, onUpdatePitchDifficulty | react |

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/GameplayView.tsx](../../../../../../apps/desktop/src/components/GameplayView.tsx) | [apps/desktop/src/hooks/useGameInput.ts](../../../../../../apps/desktop/src/hooks/useGameInput.ts) | Handles singing controls | TypeScript call |
| [apps/desktop/src/components/GameplayView.tsx](../../../../../../apps/desktop/src/components/GameplayView.tsx) | [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | Starts playback and session | TypeScript call |
| [apps/desktop/src/components/GameplayView.tsx](../../../../../../apps/desktop/src/components/GameplayView.tsx) | [apps/desktop/src/components/VideoCanvas.tsx](../../../../../../apps/desktop/src/components/VideoCanvas.tsx) | Shows the music video | React render |
