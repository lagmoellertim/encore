---
id: doc-12
title: Superseded Song Select Spec
type: specification
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - superseded
---
# Screen 01: Song select (browse)

> [!WARNING]
> **Superseded by [UX Concept](../../product/doc-1%20-%20UX-Concept.md).** This specification reflects an earlier design iteration and will be rewritten when the screen is rebuilt.

**Status:** designed, not built (current implementation: `SongSelectionStage.tsx`, see [legacy spec](../legacy/doc-23%20-%20Legacy-Song-Browser.md)) · **Design:** artboard 01 on https://claude.ai/artifact/4qa8RsrrMbPu8w4e8wfa2K

## Purpose

Browse the library and pick a song. Heading: **"Choose a song"** with the song count.

## Layout (1080p)

- `<Stage>` + `<Screen title="Choose a song" count="1,284 songs">`.
- **Header status:** a search pill (opens [Search](doc-13%20-%20Superseded-Search-Spec.md)), then `PartyStatus` (avatar stack + "7 players", one level bar per connected mic).
- **Category tabs:** `TabBar` — All songs, Favorites, Recently played, Duets, 70s & 80s, 90s, 2000s+.
- **Left:** 4-column `SongTile` grid (28 px gutter) with a `LetterRail` beside it. The grid scrolls row by row as focus moves (`translate3d`).
- **Right:** detail `Panel` for the focused song: `SongArt` (or real art) with `PreviewIndicator` while the chorus plays, title (`title-xl`), artist (`body-l`), `Tag`s for year / genre / length / Duet (`mics={[1,2]}`), `StatTile`s for difficulty (`DifficultyMeter`) and your best (score + `StarRating`), the primary `Button action="confirm" size="xl"` **"Sing this"** and a favorite `IconButton icon="heart" pressed={fav}`.
- `HintBar` at the bottom.

## Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move focus in grid | D-pad / stick | Arrows | Hover |
| Sing focused song (→ Who's singing) | A | Enter | Click "Sing this", or double-click a tile |
| Back | B | Esc | Back button / right-click |
| Favorite | X | F | Heart button |
| Search | Y | / | Search pill |
| Category | LB / RB | Q / E | Click a tab |
| Jump A–Z | LT / RT | PgUp / PgDn | Letter rail |

Hint bar: Sing · Favorite · Search · Category · Back.

## Focus

- Initial: the first song of the current tab, or the last focused song when returning.
- Unfocused tiles dim; the focused tile scales 1.04 with the ring.
- Focusing a tile starts the chorus preview in the detail panel.
- Tabs and A–Z work from anywhere without moving focus out of the grid; changing tab resets focus to the first item.
- Up from the first row reaches the tabs, then the header controls. Right from the last column reaches the detail panel ("Sing this", heart).
- If the focused song leaves the list (e.g. unfavorited on Favorites), focus the next song, else the previous, else the empty state.

## States

- Empty Favorites: `EmptyState` "Nothing here yet" / "Favorite a song and it shows up in this list."
- Downloading tile: `downloading={p}`; focusable, can't be sung ("Sing this" disabled with "Still downloading").

## Scaling

Party size only changes `PartyStatus` (3 avatars + "+N"). Mic count changes the number of level bars.
