---
id: TASK-11
title: 'P2-06: Library screen'
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
labels:
  - phase-2
dependencies:
  - TASK-7
  - TASK-3
ordinal: 11000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Roadmap:** 2.5

**Waits for:** S-01 (`library.md`) and P2-04 (header frame, `Overlay` for search) · **Size:** large.

**What we know**

- Components expected (final list comes from the spec): `CoverGrid` (virtualised `SongTile` grid, row-by-row `translate3d`, `FocusRegion`), `ShelfList`, `SongDetailStrip` (metadata, flags, best score + holder, `PreviewIndicator`), `OnScreenKeyboard` (alphabetical 9-column grid with suggestions row; X deletes, LB/RB move the cursor; hidden when the last input was keyboard or mouse), `ScanProgress`.
- Data is ready in Rust (1.6): `library_query`, `library_shelves`, `library_letters`, `library_song`, `favorite_set`, `library_scan_progress`; measured < 8 ms per query at 10k songs. Preview playback: `preview_play` / `preview_stop`.
- Library becomes the first product route on `<Stage>`; the legacy `SongSelectionStage` and `QuickJumpOverlay` are deleted. "Search online" is a Phase 3 row and stays hidden.
- Spec must settle: shelves and counts, grid size at 1080p, detail strip fields, preview timing (600 ms rest, crossfade), sort cycle, search overlay layout, empty / scanning / broken-song states.
<!-- SECTION:DESCRIPTION:END -->
