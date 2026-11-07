---
id: doc-17
title: Legacy Screens Index
type: readme
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - legacy
---
# Legacy screen specs (pre-After Hours)

These specs describe the screens **as currently implemented** in the old "Royal Indigo" look. Use them only to understand existing behaviour while maintaining or migrating that code.

- Do **not** copy their visuals (cyan rim lights, indigo gradients, `aura-*` colors, Lucide icons) into new work.
- Their P1/P2-style multiplayer, fixed player colors and key bindings are superseded by [UI/UX Guidelines](../../design/doc-5%20-%20UI-UX-Guidelines.md).
- When a screen is migrated, delete its legacy spec in the same change.

| Legacy spec | Replaced by |
| --- | --- |
| [Legacy Song Browser](doc-23%20-%20Legacy-Song-Browser.md) | [Superseded Song Select Spec](../superseded/doc-12%20-%20Superseded-Song-Select-Spec.md), [Superseded Search Spec](../superseded/doc-13%20-%20Superseded-Search-Spec.md) |
| [Legacy Ready Lobby](doc-20%20-%20Legacy-Ready-Lobby.md) | [Superseded Whos Singing Spec](../superseded/doc-14%20-%20Superseded-Whos-Singing-Spec.md) |
| [Legacy Gameplay Highway](doc-18%20-%20Legacy-Gameplay-Highway.md) | [Sing Screen Spec](../doc-26%20-%20Sing-Screen-Spec.md) (GameplayView deleted in bd-p2.23.9) |
| [Legacy Settings Console](doc-22%20-%20Legacy-Settings-Console.md) | [Settings Screen Spec](../doc-27%20-%20Settings-Screen-Spec.md) (ConsoleSettingsDeck deleted in bd-p2.26.9) |
| [Legacy Results Screen](doc-21%20-%20Legacy-Results-Screen.md) | not designed yet |
| [Legacy Modals and Overlays](doc-19%20-%20Legacy-Modals-and-Overlays.md) | pause menu in [Sing Screen Spec](../doc-26%20-%20Sing-Screen-Spec.md); search in [Superseded Search Spec](../superseded/doc-13%20-%20Superseded-Search-Spec.md) |

The engineering notes in these files (DSP, canvas) remain valid; carry them over when migrating. (Telemetry HUD and F9 recorder were removed in bd-p2.23.9).
