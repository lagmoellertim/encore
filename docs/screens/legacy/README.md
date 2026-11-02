# Legacy screen specs (pre-After Hours)

These specs describe the screens **as currently implemented** in the old "Royal Indigo" look. Use them only to understand existing behaviour while maintaining or migrating that code.

- Do **not** copy their visuals (cyan rim lights, indigo gradients, `aura-*` colors, Lucide icons) into new work.
- Their P1/P2-style multiplayer, fixed player colors and key bindings are superseded by [../../UI_UX_GUIDELINES.md](../../UI_UX_GUIDELINES.md).
- When a screen is migrated, delete its legacy spec in the same change.

| Legacy spec | Replaced by |
| --- | --- |
| [song_browser.md](./song_browser.md) | [../song_select.md](../song_select.md), [../search.md](../search.md) |
| [ready_lobby.md](./ready_lobby.md) | [../whos_singing.md](../whos_singing.md) |
| [gameplay_highway.md](./gameplay_highway.md) | [../singing.md](../singing.md) |
| [settings_console.md](./settings_console.md) | [../settings.md](../settings.md) |
| [results_screen.md](./results_screen.md) | not designed yet |
| [modals_and_overlays.md](./modals_and_overlays.md) | pause menu in [../singing.md](../singing.md); search in [../search.md](../search.md) |

The engineering notes in these files (DSP, canvas, telemetry HUD, F9 recorder) remain valid; carry them over when migrating.
