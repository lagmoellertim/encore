---
id: TASK-49
title: Phase 1 review and cleanup
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
labels: []
milestone: m-1
dependencies:
  - TASK-48
type: chore
ordinal: 13000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Review of the whole phase against its exit criteria before Phase 2.
<!-- SECTION:DESCRIPTION:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-03.

Review of the phase against its exit criteria before Phase 2. All seven hold; `pnpm verify` and every harness suite pass. Fixed in this changeset:

- **Dead `PlayerPitchEvent { player: u8 }` removed** (`karaoke-audio/src/input.rs`, `types.ts`, `api.ts`). It was no longer emitted or in the bindings; exit criterion 3 now holds in the code, not just the API.
- **Typed event emits.** Every backend event now goes out through `tauri_specta::Event::emit` instead of `app.emit("<name>", …)` (`gamepad.rs`, `mics/mod.rs`, `commands/{settings,playback,debug}.rs`), so an event name can't drift from the generated bindings.
- **Steam pads show Xbox labels**, as [Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md) and [UI/UX Guidelines](../docs/design/doc-5%20-%20UI-UX-Guidelines.md) §4 say (TASK-43's finding said `generic`; that was wrong). `PadFamily` now has one definition, the generated one in `ipc/bindings.ts`; `design-system/lib.ts` and `input/types.ts` re-export it.
- **wdio `before() failed … reading 'bind'` fixed** (carried over from Phase 0). Cause: `@wdio/tauri-service` 1.5.1 requires `webdriverio ^9` and calls `browser.executeAsync`, which WebdriverIO 10 removed. The e2e runner (`@wdio/cli`, `local-runner`, `mocha-framework`, `spec-reporter`, root `webdriverio`) is pinned to 9.x until the service supports 10; the dev harness keeps its own `webdriverio@10`.
- **`pnpm verify` runs the harness suites** (input router, focus manager, shell, mic registry, smoke walk) after the self-test. Before, they only ran by hand.

Not fixed, recorded here:

- **`aura_players` is still in `localStorage`** (`shell/ShellContext.tsx`). TASK-40 listed it for removal and exit criterion 2 allows only TASK-40's per-screen keys; TASK-48 moved it onto the `AGENTS.md` allow-list as temporary until Phase 5 profiles instead. Accepted as a deviation: only legacy screens read it (via `LegacyScreenRouter`). New Phase 2 screens must not; delete the key with the last legacy screen that uses it.
- **The carried-over Phase 0 measurements (TASK-41) were not measured as written.** Drift was taken from the existing 4-channel unit test, not 60 s of song position against wall time; switching the macOS output device mid-song was described, not tested; UI sound latency was measured up to the point the sound reaches the mixer bus (< 1 ms), not key press to audible sound. Still open; do them by hand when touching the engine next (needs a real output device switch and an audio loopback).

#### Carried over from Phase 0

Not measured in Phase 0 (see the review in the Phase 0 milestone Findings); do them in TASK-41, which touches the engine's device watcher anyway:

- Song position vs wall time over 60 s, against the pre-0.18 behaviour.
- Switching the macOS output device during a song keeps it playing.
- Key press → UI sound latency, target < 30 ms (Phase 0 risk table).
- `wdio` logs `tauri-service before() failed … reading 'bind'` on every e2e run although the spec passes; look at it when TASK-47 changes the e2e flow.
<!-- SECTION:FINAL_SUMMARY:END -->
