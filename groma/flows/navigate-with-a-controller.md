---
type: Groma Flow
title: Navigate with a controller
groma:
  id: navigate-with-a-controller
---

Controller input is polled natively and crosses to the UI as events, where it becomes the same semantic actions as keyboard and mouse.

## Steps

| From | To | Action |
| --- | --- | --- |
| [Singers](../actors/singers.md) | [Game controllers](../externals/game-controllers.md) | Press a button |
| [Gamepad service](../systems/aurakaraoke/containers/native-app/components/gamepad-service.md) | [Game controllers](../externals/game-controllers.md) | Poll controller state |
| [Gamepad service](../systems/aurakaraoke/containers/native-app/components/gamepad-service.md) | [Input router](../systems/aurakaraoke/containers/game-ui/components/input-router.md) | Emit pad input |
| [App shell](../systems/aurakaraoke/containers/game-ui/components/app-shell.md) | [Input router](../systems/aurakaraoke/containers/game-ui/components/input-router.md) | Handle the semantic action |
