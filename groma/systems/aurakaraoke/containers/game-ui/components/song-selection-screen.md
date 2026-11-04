---
type: C4 Component
title: Song selection
status: stable
groma:
  id: song-selection-screen
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/components/songs/SongSelectionStage.tsx
    - scanner: typescript
      file: apps/desktop/src/components/songs/SongSelectionStage.tsx
    - scanner: react
      file: apps/desktop/src/components/songs/SongCard.tsx
    - scanner: typescript
      file: apps/desktop/src/components/songs/SongCard.tsx
      symbol: SongCard
    - scanner: react
      file: apps/desktop/src/components/songs/QuickJumpOverlay.tsx
    - scanner: typescript
      file: apps/desktop/src/components/songs/QuickJumpOverlay.tsx
      symbol: QuickJumpOverlay
  group: Legacy screens
description: Browse, search and pick a song (legacy look).
---

Song grid with cards, search and quick-jump, fed by the library the shell holds. To be replaced by the Library screen.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/songs/SongSelectionStage.tsx](../../../../../../apps/desktop/src/components/songs/SongSelectionStage.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callbacks: onOpenSearch, onRequestFocusCarousel, onSelectSongForReady, onSelectSubFilter | react |
