---
type: C4 Component
title: QuickJumpOverlay
status: stable
groma:
  id: quickjumpoverlay
  parent: desktop
  code:
    - scanner: react
      file: apps/desktop/src/components/songs/QuickJumpOverlay.tsx
    - scanner: typescript
      file: apps/desktop/src/components/songs/QuickJumpOverlay.tsx
      symbol: QuickJumpOverlay
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/songs/QuickJumpOverlay.tsx](../../../../../../apps/desktop/src/components/songs/QuickJumpOverlay.tsx) | [apps/desktop/src/components/songs/SongSelectionStage.tsx](../../../../../../apps/desktop/src/components/songs/SongSelectionStage.tsx) | Invokes supplied callbacks: onClose, onSelectLetter | react |
