---
type: C4 Actor
title: Singers
status: stable
groma:
  id: singers
---

The group on the couch, sharing microphones and controllers. They want to find a song quickly, sing it with friends, and see how they did from across the room.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [singers](singers.md) | [apps/desktop/src/input/InputRouter.tsx](../../apps/desktop/src/input/InputRouter.tsx) | Navigates by keyboard or mouse | Keyboard, mouse |
| [singers](singers.md) | [game-controllers](../externals/game-controllers.md) | Presses buttons | Controller |
| [singers](singers.md) | [audio-devices](../externals/audio-devices.md) | Sings into mics | Microphone |
| [singers](singers.md) | [apps/desktop/src/components/GameplayView.tsx](../../apps/desktop/src/components/GameplayView.tsx) | Follows the note highway | TV display |
| [singers](singers.md) | [apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx](../../apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx) | Adds song folders | Controller, keyboard or mouse |
