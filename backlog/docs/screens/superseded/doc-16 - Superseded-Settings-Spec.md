---
id: doc-16
title: Superseded Settings Spec
type: specification
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - superseded
---
# Screen 06: Settings

> [!WARNING]
> **Superseded by [UX Concept](../../product/doc-1%20-%20UX-Concept.md).** This specification reflects an earlier design iteration and will be rewritten when the screen is rebuilt.

**Status:** designed, not built (current: `SettingsView.tsx` / `ConsoleSettingsDeck.tsx`, see [legacy spec](../legacy/doc-22%20-%20Legacy-Settings-Console.md)) · **Design:** artboard 06 on https://claude.ai/artifact/4qa8RsrrMbPu8w4e8wfa2K

## Purpose

Change how the party plays. Reachable from the header and from the pause menu (returns to where it was opened).

## Layout (1080p)

- `<Stage>` + `<Screen title="Settings">`.
- **Left:** `SideNav` — Audio, Party, Microphones, Display, Gameplay, Controls, Accessibility (one icon each).
- **Middle:** `SettingRow`s, each holding one `Slider` (−/+), `Picker` (‹ value ›), `Toggle` or action `Button`.
- **Right:** side `Panel` with help for the focused row, and a sunken "MIC CHECK" panel with a live `MicLevel` for every connected mic.

## Notable settings

- **Party:** Before each song (Ask who sings / Keep last lineup / Next in line), Players, Guests, Names on screen, Teams (Off / 2 / 3 / 4).
- **Microphones:** Identify mics (sing into one to see its color), Sensitivity (all mics), Phones as mics, Noise filter, Audio delay calibration.
- **Display:** Lyrics size, Pitch guide style, Background (Music video / Artwork / Plain), Screen edge margin, Live score.
- **Controls:** Confirm button (swaps A/B for controllers with the opposite convention).
- **Accessibility:** High-contrast lyrics, Reduce motion, Mic colors (color-blind-safe sets), Menu text size, Read menus aloud.

## Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Previous / next row | D-pad ↑ / ↓ | ↑ / ↓ | Hover |
| Change value in place | D-pad ← / → | ← / → | Click − / + / ‹ › / toggle |
| Run an action row | A | Enter | Click |
| Section | LB / RB | Q / E | Click in the side nav |
| Back | B | Esc | Back button / right-click |

No edit mode: the focused row's value changes directly. Hint bar: Change · Section · Back.

## Focus

- Initial: first row of the last-used section.
- Switching sections focuses the first row; returning to Settings restores section and row.
- Pickers wrap; rows and sections don't.
