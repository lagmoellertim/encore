---
id: doc-14
title: Superseded Whos Singing Spec
type: specification
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - superseded
---
# Screen 03: Who's singing (song setup)

> [!WARNING]
> **Superseded by [UX Concept](../../product/doc-1%20-%20UX-Concept.md).** This specification reflects an earlier design iteration and will be rewritten when the screen is rebuilt.

**Status:** designed, not built (current: `ReadyLobbyScreen.tsx`, see [legacy spec](../legacy/doc-20%20-%20Legacy-Ready-Lobby.md)) · **Design:** artboard 03 on https://claude.ai/artifact/4qa8RsrrMbPu8w4e8wfa2K

## Purpose

Hand out the mics for this song and pick how to sing it. Heading: **"Who's singing?"**

## Layout (1080p)

- `<Stage>` + `<Screen title="Who's singing?">`, song title/artist as the count line.
- **Mode:** `Segmented` Together / Duet (parts A and B) / Battle. **Difficulty:** `Segmented tone="accent"` Easy / Medium / Hard.
- **Mic cards:** one `MicCard` per connected mic (1–8), grid of 4 columns; `compact` above 4 mics. Part A/B toggle only in Duet.
- **Party roster:** `PlayerChip` per player (any number, 5-column wrap): mic held, or "Sang N× tonight", "Hasn't sung yet" highlighted. Ends with `add="Guest"` and `add="New player"`.
- **Actions:** secondary **Next in line**, secondary **Clear**, primary **Start · N singers** (`size="xl"`, `action="confirm"`).
- Inline `Notice`s next to the cards, e.g. "Nobody is on Part B. The guide vocal will sing it." / "Battle needs at least two singers."

## Assignment flow

1. Select a mic card → focus jumps to the roster.
2. Pick a person → they get that mic (and leave any other mic). Focus jumps to the next empty mic.
3. ‹ › on a card step through people without leaving the card.
4. **Next in line** gives the mics to the people who've sung least tonight (ascending `songsSungTonight`, current order on ties). **Clear** empties all mics.

Invariants (see guidelines §6): one mic per player; empty mics sit out; Start is disabled only with zero singers ("Choose singers first"); warnings never block Start except Battle with fewer than 2 singers.

## Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move focus | D-pad | Arrows | Hover |
| Select mic / pick person | A | Enter | Click |
| Previous / next person on a mic | ← / → on the card's ‹ › | ← / → | Click ‹ › |
| Toggle part (Duet) | A on the part pill | Enter | Click the pill |
| Start | A on Start | Enter on Start | Click Start |
| Back (→ song select) | B | Esc | Back button / right-click |

Hint bar: Choose · Start · Next in line · Back.

## Focus

- Initial: the first empty mic card (or Start when "Keep last lineup" already filled them).
- If a mic disconnects while focused, focus the nearest remaining card.

## Scaling

Check with 1, 2, 4 and 8 mics and a party bigger than the mic count. Cards never show a player color; only the mic strip, mic tag and avatar ring are colored, by mic.
