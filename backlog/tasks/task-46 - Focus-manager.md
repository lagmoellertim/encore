---
id: TASK-46
title: Focus manager
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - input
  - ui
milestone: m-1
dependencies:
  - TASK-45
type: feature
ordinal: 10000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| Topic | Detail |
| --- | --- |
| Approach | **Spike first**: evaluate `@noriginmedia/norigin-spatial-navigation` (TV-oriented, focus memory, React hooks) against the focus contract (guidelines §5). Use it if it meets the contract without fighting the scope stack; otherwise write a small engine (regions + nearest-in-direction by rect geometry). |
| API | `useFocusable({ id, onConfirm, onFocus })` returns `{ ref, focused }`; `FocusRegion` groups items (grid, list, row) with `wrap` (pickers only) and `memory` options. Components keep receiving `focused` as a prop. |
| Contract | Exactly one focused element per screen; overlays take focus and return it; focus memory per route key; focus never lost (nearest neighbour → screen's primary action); hover moves logical focus but never draws the ring or scrolls. |
| Scrolling | Regions expose the focused item's rect; grids scroll with `translate3d`, never `scrollIntoView`. |
| Harness | `read_screen` reports the focused element via `data-focus-id`. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 a gallery test page with a grid, a list, a picker and an overlay passes every rule of the focus contract, checked through the harness.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- **Spike evaluation**: Evaluated `@noriginmedia/norigin-spatial-navigation` against the focus contract ([UI/UX Guidelines](../docs/design/doc-5%20-%20UI-UX-Guidelines.md) §5). Norigin attaches its own global window keyboard listeners (bypassing `InputRouter` repeat delays, text editing guards, and gamepad mapping), relies on `scrollIntoView` rather than GPU `translate3d`, and has peer dependency conflicts with React 19.
- **Outcome & Architecture**: Implemented a purpose-built, TV-oriented spatial navigation engine in `apps/desktop/src/focus/` tightly integrated with `InputRouter` and `useScope`:
  - `apps/desktop/src/focus/geometry.ts`: 2D spatial navigation math using directional Euclidean center distance with angular cone bounds (90° cone, 135° secondary threshold), directional penalty multipliers, boundary wrapping for circular pickers, nearest-neighbor fallback calculation, and primary/autoFocus candidate resolution.
  - `apps/desktop/src/focus/FocusContext.tsx`: `FocusProvider` managing active focus registry, directional move actions via `InputRouter.useAction('move')`, Enter/Confirm handling via `useAction('confirm')`, route/scope memory stack, automatic focus handover on scope transitions (modals/overlays), and DOM synchronization (`data-focused`, `data-focus-id`).
  - `apps/desktop/src/focus/useFocusable.ts`: `useFocusable({ id, onConfirm, onFocus, ... })` returning `{ ref, focused, focusSelf, focusProps }`. Automatically handles mouse hover (`mouseenter`/`mouseover`) to transfer logical focus without scrolling or showing the lime focus ring.
  - `apps/desktop/src/focus/FocusRegion.tsx`: Hardware-accelerated GPU scrolling container (`translate3d(0, -y, 0)`), rowHeight snapping, and boundary tracking. Never calls `scrollIntoView`.
- **Focus Contract compliance verified**:
  - Rule 1 (Exactly one focused element): Enforced through a single source of truth in `FocusProvider` and synchronous DOM cleanup.
  - Rule 2 (Spatial navigation & GPU scrolling): Straight-line spatial navigation in 4 directions; wrapping strictly constrained to `wrap={true}` pickers; grids scroll row-by-row via `translate3d`.
  - Rule 3 (In-place value adjustments): Sliders and steppers handle `onArrowLeft`/`onArrowRight` without releasing focus or scrolling.
  - Rule 4 (Focus memory): Scope transitions (overlays/modals) take focus upon mounting and restore focus to the previous item upon closing.
  - Rule 5 (Focus never lost on removal): Deleting the focused element falls back to nearest neighbor, then to the primary/first item in the scope.
  - Rule 6 (Mouse hover): Hovering sets logical focus without scrolling and suppresses the lime focus outline (`[data-input-device="mouse"] .ah-focused`).
  - Rule 7 (Dimmed unfocused tiles): `SongTile` and gallery grid elements dim when unfocused.
- **Dev harness integration & Automated test suite**:
  - Extended dev harness `read_screen` to report `focus_id` from `data-focus-id`.
  - Added full test suite in `tools/dev-harness/test-focus-manager.ts` (`pnpm harness:focus`) validating all 7 contract rules against the interactive gallery test page (`FocusGalleryTest.tsx`).
- **Verification**:
  - `pnpm harness:focus`: All 7 rules passed cleanly.
  - `cargo test --workspace` (including golden pitch test): 100% passed.
  - `pnpm check-release`: Passed with 0 bundle or binary leaks.
  - `pnpm harness:selftest` and `pnpm harness:smokewalk`: Passed cleanly.
  - `pnpm verify`: All verification checks passed.
<!-- SECTION:FINAL_SUMMARY:END -->
