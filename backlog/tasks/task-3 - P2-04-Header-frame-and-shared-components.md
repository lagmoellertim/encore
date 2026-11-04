---
id: TASK-3
title: 'P2-04: Header frame and shared components'
status: In Progress
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
labels:
  - phase-2
dependencies: []
ordinal: 3000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Roadmap:** 2.4

**Depends on:** nothing (spec `shell.md` approved 2026-11-02; mic registry 1.5, focus 1.10, shell 1.11 landed) · **Unblocks:** P2-06 … P2-09 · **Size:** medium. The mic palette part is split out into P2-05 because its colors aren't designed yet.

**What we know**

- Spec: `docs/screens/shell.md` (header regions, mic strip states and sizing, hint bar per route, overlay stack rules, Back rules). Component table and copy updates: [PHASE_2.md](../../docs/roadmap/PHASE_2.md) §2.4.
- Every product route except the hidden `get-songs` is still a legacy full-window route (`shell/Shell.tsx` l. 16–21), so the new header is only visible on `NewStageRouter` routes until P2-06 lands. Verification has to go through the gallery and the `get-songs` route (reachable via `window.__shell` in dev).
- The 1.5 gap the spec mentions (three-way mic state) is already closed: `Mic.status: "connected" | "missing" | "needs_identifying"` in the bindings. Levels come from `mic_levels` only while the screen underneath holds a lease; the header never takes its own.
- `shell/Toasts.tsx` already renders toasts for the overlay stack from 1.11; the `Toast` design-system component should replace its markup, not add a second toast system.
- Mic check itself is Phase 4. The `mic-check` overlay route exists in the shell's overlay stack.

**Brief**

> Build the shell's header frame and the shared components from `shell.md`, in the After Hours design system.
>
> 1. **Components** (in `apps/desktop/src/design-system/`, typed, with all their states in the gallery `/?ah-gallery`, `focused` prop where focusable, tokens only, sizes per `UI_UX_GUIDELINES.md`):
>    - `Overlay`: modal container with scrim, its own focus scope (`ScopeProvider`), B/Esc closes, gives focus back on close. Generalises `Menu`; move `Menu` onto it.
>    - `Toast`: non-blocking, bottom-right, 4 s, suppressed during Sing. Replace the markup in `shell/Toasts.tsx`.
>    - `MicStrip`: one dot per configured mic with its number; connected / missing / needs identifying; live level only when levels arrive; sizing rules from `shell.md` (40 px up to 8, shrinking to 28 px at 12, growing left beyond). Whole strip is one click target. Replaces the avatar stack in `PartyStatus`. Use the mic's current color as stored (`Mic.color`) through `micColor`; the named palette comes in P2-05.
>    - `Screen`: a `tabs` slot for the full header and a reduced variant (back + song title).
>    - `SideNav`: stops handling LB/RB (they always switch tabs).
>    - Copy updates from PHASE_2.md §2.4: `KeyButton` wide keys drop the "Y = Space" glyph; `PlayerChip` "Sang N× tonight" → "this session"; `MicCard` Part toggle uses Part A / B / …; remove "next in line" wording.
> 2. **Header frame in the shell:** full header with `TabBar` (Library / Settings; Get songs stays hidden until Phase 3) on tab routes, reduced header on `get-ready` / `results`, none on `sing`. Mic strip fed by `mics_list` + `mics_changed` + `mic_levels`. `HintBar` content per route from the table in `shell.md`. Download badge and session chip are not rendered. Header is not in the focus graph; LB/RB · Q/E switch tabs and don't wrap; Menu · M · click on the strip opens the `mic-check` overlay.
> 3. **Mic check placeholder:** until Phase 4 the `mic-check` overlay shows the configured mics with number, color and state in an `Overlay` and nothing else. Record this in Findings as temporary.
> 4. Legacy screens keep rendering full-window; don't touch them beyond the copy updates.
> 5. **Tests:** extend `tools/dev-harness/test-shell.ts` (or a new suite wired into `pnpm verify`) for: header variant per route on the Stage routes available, tab switching and no wrap, Menu opens and Back closes the mic-check overlay with focus restored, mic strip reflects a fake mic going missing. Gallery screenshots of every component state go in the Findings entry.
>
> **Done when:** the header frame matches `shell.md` on every route that renders on `<Stage>` today (and in the gallery for the others), each component above is in the gallery and passes the component items of the Definition of Done, and `pnpm verify` passes.

**Open question for the product owner** (not blocking; the default above applies unless decided otherwise): is a bare mic list acceptable as the Mic check placeholder until Phase 4, or should Menu do nothing until then?
<!-- SECTION:DESCRIPTION:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented in commit 984ddbf7 (workspace p2-04), not on main yet. Mark Done when it lands.
<!-- SECTION:NOTES:END -->
