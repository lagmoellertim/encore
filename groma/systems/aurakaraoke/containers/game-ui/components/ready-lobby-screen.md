---
type: C4 Component
title: Ready lobby
status: stable
groma:
  id: ready-lobby-screen
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/components/songs/ReadyLobbyScreen.tsx
    - scanner: typescript
      file: apps/desktop/src/components/songs/ReadyLobbyScreen.tsx
      symbol: ReadyLobbyScreen
  group: Legacy screens
description: Assign mics and parts before singing (legacy look).
---

Pre-song setup for players, mic assignment, song parts and difficulty, with a mic check and audio preview.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/songs/ReadyLobbyScreen.tsx](../../../../../../apps/desktop/src/components/songs/ReadyLobbyScreen.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callbacks: onChangePitchDifficulty, onStartSong | react |

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/songs/ReadyLobbyScreen.tsx](../../../../../../apps/desktop/src/components/songs/ReadyLobbyScreen.tsx) | [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | Reads mics and levels | TypeScript call |
