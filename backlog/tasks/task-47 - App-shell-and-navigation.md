---
id: TASK-47
title: App shell and navigation
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - shell
  - ui
milestone: m-1
dependencies:
  - TASK-40
  - TASK-41
  - TASK-42
  - TASK-45
  - TASK-46
type: feature
ordinal: 11000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The routing and the shell's skeleton. The visible header frame comes in TASK-3; nothing in Phase 1 shows it anyway, since legacy routes render full-window.

| Topic | Detail |
| --- | --- |
| Routes | A typed state machine in `apps/desktop/src/shell/`: tabs `library` · `get-songs` (hidden until Phase 3; the legacy downloader is gone since TASK-32) · `settings`; `get-ready(songId)`; `sing(setup)`; `results(resultId)`. Overlays on a stack: `search`, `mic-check`, `players`, `downloads`, plus toasts. Invalid transitions are impossible by type. |
| Stage | New routes render inside `<Stage>` with an empty header slot and a `HintBar` slot fed by the active route; TASK-3 fills them. |
| Legacy routes | Until Phase 2 replaces them, each route renders its legacy screen: library → `SongSelectionStage`, get-ready → `ReadyLobbyScreen`, sing → `GameplayView`, results → `ResultsView`, settings → `ConsoleSettingsDeck`. Legacy screens render **full-window outside the Stage** (they aren't built for it) and keep their own chrome. |
| `App.tsx` | Reduced to providers + shell. Its `useState` routing flags, mic/player `localStorage` and legacy shell pieces (`ControllerHintBar`, `AmbientBackdrop` where no longer needed) move out or go. |
| Harness | Root element carries `data-screen="<route>"` and `data-overlay="<top overlay>"`; `read_screen` reports both. |
| Back | Back on a tab other than Library → Library; on Library → nothing (concept §9). Back always pops the top overlay first. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 the full legacy flow runs through the new shell, `read_screen` reports the correct route at each step, and `App.tsx` < 80 lines.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-03.

- **Typed State Machine & Routing (`apps/desktop/src/shell/`)**:
  - Implemented typed route definitions in `types.ts`: tabs (`library`, `get-songs`, `settings`), `get-ready(songId)`, `sing(setup)`, and `results(resultId)`.
  - Type-safe transitions (`ValidTransition<From>`) constraining navigation operations per screen state.
  - Implemented pure `shellReducer` in `stateMachine.ts` enforcing state transitions, overlay stack LIFO operations, and concept §9 Back navigation rules:
    - Back on a tab other than Library -> Library; on Library -> does nothing.
    - Back on `get-ready` or `results` -> returns to Library.
    - Back always pops the top overlay first.
  - Overlay stack: `search`, `mic-check`, `players`, `downloads`, plus toast notifications with auto-dismissal.
- **Stage & Legacy Routing Architecture**:
  - Created `NewStageRouter.tsx`: new routes render inside `<Stage>` with empty header slot and `HintBar` slot fed by the active route.
  - Created `LegacyScreenRouter.tsx`: renders legacy screens full-window outside `<Stage>` preserving their own chrome (`TopGameBar`, `ControllerHintBar`, `AmbientBackdrop`):
    - `library` -> `SongSelectionStage`
    - `get-ready` -> `ReadyLobbyScreen`
    - `sing` -> `GameplayView`
    - `results` -> `ResultsView`
    - `settings` -> `ConsoleSettingsDeck`
  - Integrated `ScopeProvider` scoping for `settings` and `quick-jump` overlay, resolving input routing isolation.
  - Managed mic listening lifecycle for gameplay: streams open only during active `sing` route and stop immediately upon leaving, ensuring zero open input streams on song select and results.
- **Root Shell & App.tsx Simplification**:
  - Reduced `apps/desktop/src/App.tsx` from 606 lines down to **18 lines** (< 80 lines target), containing only `<ShellProvider>` and `<Shell />`.
  - Root container in `Shell.tsx` carries `data-screen="<route>"` and `data-overlay="<top overlay>"`.
  - Exposed `window.__shell` in dev mode for WebDriver testing and automation.
- **Dev Harness & Testing**:
  - Extended dev harness `read_screen` (`tools/dev-harness/tools.ts`, `types.ts`) to report `current_overlay` alongside `current_screen`.
  - Added dedicated test suite `tools/dev-harness/test-shell.ts` (`pnpm harness:shell`) verifying initial startup state, tab routing, LIFO overlay stack push/pop, get-ready navigation, new Stage route rendering, toast notifications, and `App.tsx` line count.
- **Verification**:
  - `pnpm harness:shell`: All shell checks passed cleanly.
  - `cargo test --workspace`: 66 unit & golden tests passed (100%).
  - `pnpm check-release`: Passed (zero debug tools leak in release bundle/binary).
  - `pnpm harness:selftest` and `pnpm harness:smokewalk`: Passed cleanly with fake mic tracking.
  - `pnpm test:e2e`: Passed (native Tauri WebDriver UI test).
  - `pnpm verify`: All checks passed.
<!-- SECTION:FINAL_SUMMARY:END -->
