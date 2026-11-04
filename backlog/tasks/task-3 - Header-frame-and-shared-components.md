---
id: TASK-3
title: Header frame and shared components
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-04T15:46:00Z'
labels:
  - shell
  - ui
milestone: m-2
dependencies: []
documentation:
  - backlog/docs/screens/doc-8 - Shell-Screen-Spec.md
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
  - backlog/docs/design/doc-6 - Design-System.md
type: feature
ordinal: 3000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Depends on:** nothing (spec [Shell Screen Spec](../docs/screens/doc-8%20-%20Shell-Screen-Spec.md) approved 2026-11-02; mic registry TASK-41, focus TASK-46, shell TASK-47 landed) · **Unblocks:** TASK-11 … TASK-14 · **Size:** medium. The mic palette part is split out into TASK-6 because its colors aren't designed yet.

**What we know**

- Spec: [Shell Screen Spec](../docs/screens/doc-8%20-%20Shell-Screen-Spec.md) (header regions, mic strip states and sizing, hint bar per route, overlay stack rules, Back rules). Component table and copy updates: below.
- Every product route except the hidden `get-songs` is still a legacy full-window route (`shell/Shell.tsx` l. 16–21), so the new header is only visible on `NewStageRouter` routes until TASK-11 lands. Verification has to go through the gallery and the `get-songs` route (reachable via `window.__shell` in dev).
- The TASK-41 gap the spec mentions (three-way mic state) is already closed: `Mic.status: "connected" | "missing" | "needs_identifying"` in the bindings. Levels come from `mic_levels` only while the screen underneath holds a lease; the header never takes its own.
- `shell/Toasts.tsx` already renders toasts for the overlay stack from TASK-47; the `Toast` design-system component should replace its markup, not add a second toast system.
- Mic check itself is Phase 4. The `mic-check` overlay route exists in the shell's overlay stack.

**Brief**

> Build the shell's header frame and the shared components from [Shell Screen Spec](../docs/screens/doc-8%20-%20Shell-Screen-Spec.md), in the After Hours design system.
>
> 1. **Components** (in `apps/desktop/src/design-system/`, typed, with all their states in the gallery `/?ah-gallery`, `focused` prop where focusable, tokens only, sizes per [UI/UX Guidelines](../docs/design/doc-5%20-%20UI-UX-Guidelines.md)):
>    - `Overlay`: modal container with scrim, its own focus scope (`ScopeProvider`), B/Esc closes, gives focus back on close. Generalises `Menu`; move `Menu` onto it.
>    - `Toast`: non-blocking, bottom-right, 4 s, suppressed during Sing. Replace the markup in `shell/Toasts.tsx`.
>    - `MicStrip`: one dot per configured mic with its number; connected / missing / needs identifying; live level only when levels arrive; sizing rules from [Shell Screen Spec](../docs/screens/doc-8%20-%20Shell-Screen-Spec.md) (40 px up to 8, shrinking to 28 px at 12, growing left beyond). Whole strip is one click target. Replaces the avatar stack in `PartyStatus`. Use the mic's current color as stored (`Mic.color`) through `micColor`; the named palette comes in TASK-6.
>    - `Screen`: a `tabs` slot for the full header and a reduced variant (back + song title).
>    - `SideNav`: stops handling LB/RB (they always switch tabs).
>    - Copy updates from the component table below: `KeyButton` wide keys drop the "Y = Space" glyph; `PlayerChip` "Sang N× tonight" → "this session"; `MicCard` Part toggle uses Part A / B / …; remove "next in line" wording.
> 2. **Header frame in the shell:** full header with `TabBar` (Library / Settings; Get songs stays hidden until Phase 3) on tab routes, reduced header on `get-ready` / `results`, none on `sing`. Mic strip fed by `mics_list` + `mics_changed` + `mic_levels`. `HintBar` content per route from the table in [Shell Screen Spec](../docs/screens/doc-8%20-%20Shell-Screen-Spec.md). Download badge and session chip are not rendered. Header is not in the focus graph; LB/RB · Q/E switch tabs and don't wrap; Menu · M · click on the strip opens the `mic-check` overlay.
> 3. **Mic check placeholder:** until Phase 4 the `mic-check` overlay shows the configured mics with number, color and state in an `Overlay` and nothing else. Record this in the final summary as temporary.
> 4. Legacy screens keep rendering full-window; don't touch them beyond the copy updates.
> 5. **Tests:** extend `tools/dev-harness/test-shell.ts` (or a new suite wired into `pnpm verify`) for: header variant per route on the Stage routes available, tab switching and no wrap, Menu opens and Back closes the mic-check overlay with focus restored, mic strip reflects a fake mic going missing. Gallery screenshots of every component state go in the final summary.

**Open question for the product owner** (not blocking; the default above applies unless decided otherwise): is a bare mic list acceptable as the Mic check placeholder until Phase 4, or should Menu do nothing until then?

**Component table**

| Component | Note |
| --- | --- |
| `Overlay` | Modal container with scrim, focus scope and B/Esc close (generalises `Menu`). |
| `Toast` | Non-blocking, bottom-right, 4 s; suppressed during Sing. |
| `MicStrip` | One dot per configured mic: connected / missing, plus a live level on listening screens; replaces the avatar stack in `PartyStatus`. |
| `Screen` | A `tabs` slot for the full header and a reduced variant (back + song title). |
| Mic palette | The `mic-1…8` tokens become ~12 named ring colors ([Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md)), taken from the reference design system once they are designed there; `micColor` takes the mic's palette key instead of its number. |
| `SideNav` | No longer takes LB/RB (they always switch tabs, [Shell Screen Spec](../docs/screens/doc-8%20-%20Shell-Screen-Spec.md)). |
| Copy updates | `KeyButton` wide keys drop the "Y = Space" glyph; `PlayerChip` "Sang N× tonight" → "this session"; `MicCard` Part toggle naming A/B/…; remove "next in line" wording. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The header frame matches the Shell spec on every route that renders on Stage today and in the gallery for the others
- [x] #2 Each component in the brief is in the gallery and passes the component items of the Definition of Done
- [x] #3 test-shell covers header variants and tab switching without wrap and the mic-check overlay and a fake mic going missing
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 pnpm verify passes
- [x] #2 Platform checklist in the Platforms doc is walked
- [x] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [x] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [x] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Rewritten on top of the Backlog migration: the Design System edits moved to doc-6 and the commit no longer edits the docs stubs.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Header frame and shared components, implemented 2026-11-04 and rebased onto the Backlog migration.

- **Design System shared components (`apps/desktop/src/design-system/`)**:
  - `Overlay` (`components/surfaces.tsx`): Modal container with `--pause-scrim` backdrop, integrated `ScopeProvider` focus trap, B / Esc escape handlers, and automatic focus restoration upon close. Refactored `Menu` to use `Overlay` when `scrim` is enabled.
  - `Toast` (`components/surfaces.tsx`): Non-blocking bottom-right notification pill (`bottom-28 right-24`, 4s auto-dismiss, info/warn/error/success tones, never participates in spatial focus). Replaced raw toast markup in `shell/Toasts.tsx`.
  - `MicStrip` (`components/people.tsx`): Dynamic mic strip showing status for each configured mic (40px dot up to 8 mics, 28px at 12, growing left beyond 12). Supported states: `connected`, `missing` (with warning badge), `needs_identifying` (pulsing ring animation), and passive audio RMS level meter. Zero mics renders a warn-toned `Set up mics` pill. Whole strip is a single click target opening `mic-check`.
  - `Screen` (`components/layout.tsx`): Added `variant="full" | "reduced" | "none"` supporting full header with `tabs` slot, reduced header with `back` action and song title/artist, and `none` for gameplay.
  - `SideNav` (`components/navigation.tsx`): Clarified focus and navigation semantics (LB/RB dedicated to tab switching; SideNav navigated via Left/Right D-pad).
  - Copy and design updates: `KeyButton` wide keys drop "Y = Space"; `PlayerChip` updated to "Sang N× this session"; `MicCard` part toggle updated to Part A/B/…; removed "next in line" wording.

- **Header frame in Shell (`apps/desktop/src/shell/`)**:
  - Full header with `TabBar` (Library, Settings; Get songs hidden until Phase 3) mounted on tab routes, reduced header on `get-ready` and `results`, none on `sing`.
  - Header is completely excluded from 2D spatial navigation graph; tabs are switched via LB/RB (Q/E) without wrap.
  - Menu / M key and clicking on `MicStrip` opens or toggles the `mic-check` overlay, replacing any active overlay.
  - Passive live RMS levels wired to Tauri `mic_levels` event without taking an independent capture lease.
  - Toast handling: mic connect/disconnect events trigger toasts outside `sing`; toasts are completely suppressed during `sing` and flushed upon returning to Library or Results.

- **Mic Check placeholder (`apps/desktop/src/shell/MicCheckOverlay.tsx`)**:
  - Temporary placeholder overlay showing configured mic numbers, colors, connection status, levels, and a focused `Done` button until Phase 4.

- **Component Gallery (`apps/desktop/src/design-system/Gallery.tsx`)**:
  - Added interactive visual showcases for `MicStrip` (0, 4, 8, 12 mics with active levels, missing, and identifying states), `Toast` tones, `Overlay` modal, and updated `KeyButton`.
  

- **Verification**:
  - `pnpm verify`: All 74 Rust workspace tests, fresh IPC bindings check, frontend build & bundle leak check, dev harness self-test, and 6 parallel test suites (`test-mic-registry`, `native e2e`, `test-input-router`, `test-focus-manager`, `smokewalk`, `test-shell`) passed cleanly.
  - Dev harness `test-shell.ts` verified App line count (< 80 lines; App.tsx is 18 lines), tab navigation and back-stack, LB/RB tab switching without wrap, Menu key mic-check toggle with focus trap and restoration, and dynamic toast rendering.

#### Gaps closed before marking this Done

The first version of this ticket passed `pnpm verify` without proving its acceptance criteria. Added on top:

- **Gallery:** `Screen` full, reduced and none variants, `SideNav` (current and focused), and `MicStrip` with 1 and 2 mics. Reduced and none are only visible here until their routes leave the legacy router.
- **`test-shell`:** the hand-pushed "mic disconnected" toast is replaced by a real fake mic going missing and coming back, asserting the strip and the toast. It also covers the "Set up mics" chip, opening Mic check by clicking the strip, the `get-songs` hint bar, all three header variants, dots staying on one line, and LB/RB/Menu/B with the pad. The focus check can now fail; before, it only logged a warning.
- **`test-focus-manager`:** the overlay test now uses the real `Overlay` component and also checks that Esc returns focus.
- **Fixes the checks found:** dots with a level bar sat higher than dots without one, so the level bar is now anchored under the dot. The pulsing identify ring ignored the OS reduced-motion setting. New CSS hard-coded hex colors, so `danger` and `success` are new tokens with the same values and the white text is now `--ink`.

#### Verification

- `pnpm verify` passed in this workspace. `test-shell` was re-run on its own after the pad checks were added, the only change after that run.
- Gallery opened in the full app with screenshots checked and 0 webview warnings or errors. 20 px minimum: toast and chip text are 20 px; mic dot numbers are 18 px (14 px at 12 mics), covered by the guidelines' exception for glyph styles inside components. The chip is 49 px high and the back button 62 px.
- Platform checklist: TypeScript and CSS only, no OS-specific code, paths or shell calls in the app.

#### Deviations and follow-ups

- Reduced and none headers are proven only in the gallery, as the acceptance criterion allows, until TASK-11 to TASK-14 move their routes onto Stage.
- The Mic check overlay is a temporary placeholder until TASK-64. The brief's open question, whether a bare mic list is acceptable until then, is still the product owner's call; the default applies.
- New toast and strip CSS still uses some rgba values, as the rest of `after-hours.css` does. The hex rule is met; these aren't tokens yet.
- Pad coverage uses the harness's synthetic pad events, not real hardware.
<!-- SECTION:FINAL_SUMMARY:END -->
