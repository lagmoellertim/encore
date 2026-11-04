---
type: C4 Component
title: App shell
status: stable
groma:
  id: app-shell
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/shell/Shell.tsx
    - scanner: typescript
      file: apps/desktop/src/shell/Shell.tsx
      symbol: Shell
    - scanner: typescript
      file: apps/desktop/src/shell/index.ts
    - scanner: typescript
      file: apps/desktop/src/shell/types.ts
    - scanner: react
      file: apps/desktop/src/shell/ShellContext.tsx
    - scanner: typescript
      file: apps/desktop/src/shell/ShellContext.tsx
    - scanner: typescript
      file: apps/desktop/src/shell/stateMachine.ts
    - scanner: react
      file: apps/desktop/src/shell/LegacyScreenRouter.tsx
    - scanner: typescript
      file: apps/desktop/src/shell/LegacyScreenRouter.tsx
      symbol: LegacyScreenRouter
    - scanner: react
      file: apps/desktop/src/shell/NewStageRouter.tsx
    - scanner: typescript
      file: apps/desktop/src/shell/NewStageRouter.tsx
      symbol: NewStageRouter
    - scanner: react
      file: apps/desktop/src/shell/Toasts.tsx
    - scanner: typescript
      file: apps/desktop/src/shell/Toasts.tsx
      symbol: Toasts
    - scanner: react
      file: apps/desktop/src/shell/MicCheckOverlay.tsx
    - scanner: typescript
      file: apps/desktop/src/shell/MicCheckOverlay.tsx
      symbol: MicCheckOverlay
  technology: React
description: Owns routes, overlays and toasts.
---

A typed state machine decides which screen shows and which transitions are valid. Routes render through a legacy router or a design-system Stage, and the shell also holds the shared library, mic and level state, plus the mic check overlay.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/shell/Shell.tsx](../../../../../../apps/desktop/src/shell/Shell.tsx) | [apps/desktop/src/input/useAction.ts](../../../../../../apps/desktop/src/input/useAction.ts) | Handles global actions | TypeScript call |
| [apps/desktop/src/shell/ShellContext.tsx](../../../../../../apps/desktop/src/shell/ShellContext.tsx) | [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | Loads library and mics | TypeScript call |
| [apps/desktop/src/shell/NewStageRouter.tsx](../../../../../../apps/desktop/src/shell/NewStageRouter.tsx) | [apps/desktop/src/design-system/index.ts](../../../../../../apps/desktop/src/design-system/index.ts) | Renders the Stage | React render |
| [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | [apps/desktop/src/components/songs/SongSelectionStage.tsx](../../../../../../apps/desktop/src/components/songs/SongSelectionStage.tsx) | Routes to song selection | React render |
| [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | [apps/desktop/src/components/songs/ReadyLobbyScreen.tsx](../../../../../../apps/desktop/src/components/songs/ReadyLobbyScreen.tsx) | Routes to the lobby | React render |
| [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | [apps/desktop/src/components/GameplayView.tsx](../../../../../../apps/desktop/src/components/GameplayView.tsx) | Routes to singing | React render |
| [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | [apps/desktop/src/components/ResultsView.tsx](../../../../../../apps/desktop/src/components/ResultsView.tsx) | Routes to results | React render |
| [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | [apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx](../../../../../../apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx) | Routes to settings | React render |
| [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | [apps/desktop/src/components/shell/TopGameBar.tsx](../../../../../../apps/desktop/src/components/shell/TopGameBar.tsx) | Renders legacy chrome | React render |
