---
id: doc-15
title: Superseded Singing Spec
type: specification
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - superseded
---
# Screen 05: Singing (+ pause menu)

> [!WARNING]
> **Superseded by [UX Concept](../../product/doc-1%20-%20UX-Concept.md).** This specification reflects an earlier design iteration and will be rewritten when the screen is rebuilt.

**Status:** designed, not built (current: `GameplayView.tsx`, see [legacy spec](../legacy/doc-18%20-%20Legacy-Gameplay-Highway.md), whose DSP/canvas/telemetry notes stay valid) · **Design:** artboard 05 on https://claude.ai/artifact/4qa8RsrrMbPu8w4e8wfa2K

## Purpose

Sing. Everything on screen must be readable mid-song from the couch.

## Layout (1080p, full-bleed inside `<Stage>`)

- **Background:** music video or artwork, with `scrim` over it (Settings → Background: Music video / Artwork / Plain).
- **Top bar:** title, `ProgressBar size="s"`, pause `IconButton`.
- **Score strip:** one `ScoreCard` per **active mic** in one row (`repeat(N, 1fr)`): name, MIC n in its color, score, rank (leader gold), `RatingPop` on the card.
- **Pitch lanes:** one per **part** — Together: one lane; Duet: Part A + Part B. Every singer on a part is a bubble in that lane (mic color + number, short trail). Golden notes gold with a star. A part with no singers shows "Guide vocal sings this part". `PitchLane` is the visual reference; the production canvas highway must match it.
- **Lyrics:** `LyricLine` — current line large (66 px; 72 px with one lane) with the lime syllable wipe, next line small, part badge (A / B / A + B), 3-dot count-in before each line.

## Pause menu

`Menu scrim` titled with the song: **Resume** (primary) · Swap singers & mics · Restart song · Settings · Quit to song list. B / Esc closes it like Resume.

## Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Pause | ☰ (Menu) | Esc or P | Pause button |
| In pause menu: move / choose / close | D-pad / A / B | Arrows / Enter / Esc | Hover / click / right-click |

No other inputs during the song (debug keys D and F9 stay developer-only). Hint bar is hidden while singing and shown in the pause menu.

## Scaling

Same layout for 1–8 singers: more bubbles per lane and more score cards in the row, never more lanes than parts. Verify with 1, 2, 4 and 8 mics, in Together and Duet.

## Open questions

Exact scoring and rating thresholds; mic-disconnected-mid-song state (not designed).
