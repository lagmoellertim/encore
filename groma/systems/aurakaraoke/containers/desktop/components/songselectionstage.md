---
type: C4 Component
title: SongSelectionStage
status: stable
groma:
  id: songselectionstage
  parent: desktop
  code:
    - scanner: react
      file: apps/desktop/src/components/songs/SongSelectionStage.tsx
    - scanner: typescript
      file: apps/desktop/src/components/songs/SongSelectionStage.tsx
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/songs/SongSelectionStage.tsx](../../../../../../apps/desktop/src/components/songs/SongSelectionStage.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callbacks: onOpenSearch, onRequestFocusCarousel, onSelectSongForReady, onSelectSubFilter | react |
