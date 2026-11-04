---
id: TASK-11
title: Library screen
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - ui
  - library
  - needs-brief
milestone: m-2
dependencies:
  - TASK-7
  - TASK-3
documentation:
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
  - backlog/docs/design/doc-6 - Design-System.md
  - backlog/docs/product/doc-1 - UX-Concept.md
type: feature
ordinal: 11000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Waits for:** TASK-7 (the Library spec (TASK-7)) and TASK-3 (header frame, `Overlay` for search) · **Size:** large.

**What we know**

- Components expected (final list comes from the spec): `CoverGrid` (virtualised `SongTile` grid, row-by-row `translate3d`, `FocusRegion`), `ShelfList`, `SongDetailStrip` (metadata, flags, best score + holder, `PreviewIndicator`), `OnScreenKeyboard` (alphabetical 9-column grid with suggestions row; X deletes, LB/RB move the cursor; hidden when the last input was keyboard or mouse), `ScanProgress`.
- Data is ready in Rust (TASK-42): `library_query`, `library_shelves`, `library_letters`, `library_song`, `favorite_set`, `library_scan_progress`; measured < 8 ms per query at 10k songs. Preview playback: `preview_play` / `preview_stop`.
- Library becomes the first product route on `<Stage>`; the legacy `SongSelectionStage` and `QuickJumpOverlay` are deleted. "Search online" is a Phase 3 row and stays hidden.
- Spec must settle: shelves and counts, grid size at 1080p, detail strip fields, preview timing (600 ms rest, crossfade), sort cycle, search overlay layout, empty / scanning / broken-song states.

**Expected components** (the spec's list is final)

| Component | Note |
| --- | --- |
| `CoverGrid` | Virtualised grid of `SongTile`, row-by-row `translate3d` scrolling, integrates with `FocusRegion`. |
| `ShelfList` | Vertical shelf list with counts (may be a `SideNav` variant). |
| `SongDetailStrip` | Metadata, flags, best score + holder, `PreviewIndicator`. |
| `OnScreenKeyboard` | Alphabetical grid (9 columns, from `KeyButton`), not QWERTY: fewer moves with a D-pad and no typing skill needed. Rows: letters, digits, then Space / Delete / accents & symbols page / Done. Pad shortcuts: X = Delete, LB/RB move the text cursor; Y and Menu keep their global meaning ([Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md)). Sits beside the live results, so Right (or Done) moves from the keyboard into them; Back closes search. A suggestions row above it (top matching titles/artists). Hidden whenever the last input is the keyboard or mouse. |
| `ScanProgress` | Thin line under the header with text. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Library is built from its approved spec and is the first product route on Stage
- [ ] #2 The legacy SongSelectionStage and QuickJumpOverlay are deleted
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
