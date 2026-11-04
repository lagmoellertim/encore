---
type: C4 Component
title: Settings
status: stable
groma:
  id: settings-screen
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx
    - scanner: typescript
      file: apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx
  group: Legacy screens
description: Audio, library and game settings (legacy look).
---

Edits settings and mics, and adds or removes song folders.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx](../../../../../../apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx) | [apps/desktop/src/shell/LegacyScreenRouter.tsx](../../../../../../apps/desktop/src/shell/LegacyScreenRouter.tsx) | Invokes supplied callbacks: onChangeLatency, onChangePitchDifficulty | react |

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx](../../../../../../apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx) | [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | Manages folders and mics | TypeScript call |
