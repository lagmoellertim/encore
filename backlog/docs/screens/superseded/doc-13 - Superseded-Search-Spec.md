---
id: doc-13
title: Superseded Search Spec
type: specification
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - superseded
---
# Screen 02: Search

> [!WARNING]
> **Superseded by [UX Concept](../../product/doc-1%20-%20UX-Concept.md).** This specification reflects an earlier design iteration and will be rewritten when the screen is rebuilt.

**Status:** designed, not built (current: `QuickJumpOverlay.tsx`, see [legacy spec](../legacy/doc-19%20-%20Legacy-Modals-and-Overlays.md)) · **Design:** artboard 02 on https://claude.ai/artifact/4qa8RsrrMbPu8w4e8wfa2K

## Purpose

Find a song by title or artist, from the couch, with any input.

## Layout (1080p)

- `<Stage>` + `<Screen title="Search">`.
- **Left:** `SearchField` (104 px, match count on the right). Below it, an alphabetical on-screen keyboard of `KeyButton`s in a 9-column grid, plus wide **Space** (glyph Y), **Delete** (glyph X) and **Clear**.
- **Right:** live results as `SongRow`s with `query` highlighting. With an empty query: recent searches.

## Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Type | Move + A on keys | Type directly into the field | Click keys or type |
| Space | Y | Space | Click Space |
| Delete | X | Backspace | Click Delete |
| Move focus | D-pad | Arrows (Up/Down between field and results) | Hover |
| Open a result (→ Who's singing) | A on a result | Enter on a result | Click a row |
| Back | B | Esc | Back button / right-click |

Hint bar adapts: on a pad, Type · Space · Delete · Back; on a keyboard, Results · Open · Back.

## Focus

- Keyboard user: the text field is focused on entry. Letter keys never trigger shortcuts while it has focus.
- Pad user: focus starts on the first key; Right from the keyboard moves into the results.
- Focus wraps nowhere (the keyboard grid does not loop).
- Returning from a song restores the query and the focused result.

## States

- No matches: `EmptyState` "No songs match "<query>"" / "Try an artist name or fewer letters."
