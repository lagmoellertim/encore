---
id: m-1
title: "Phase 1: Foundations"
---

## Description

**Assumes Phase 0 is done:** dev harness, logging, fake mics, golden pitch test, pnpm + shared build caches, all audio in the Rust engine; no vocal FX / echo / monitor / AI sync / legacy plugin system; debug tools debug-only.

**Goal:** the skeleton every new screen plugs into. Rust owns data and logic behind typed commands and events; the frontend gets one input router, one focus manager and a new app shell. **Still no new user-facing screens or header** (those are Phase 2), but the legacy screens run inside the new shell, on the new data layer.

**Status:** done 2026-11-03.

### Exit criteria

1. `lib.rs` is split into modules; every command and event the frontend uses has **generated** TypeScript types, and `pnpm verify` fails when the bindings are stale.
2. All persistent data lives in one SQLite database in the app data dir. `localStorage` is used only for the per-screen UI conveniences listed in TASK-40. `library_folders.json` is gone.
3. Mics are a Rust-side registry addressed by **mic number**; the `player: u8` (P1/P2) mic API is gone.
4. The library is an indexed table with a query API that returns a page from a 10,000-song library in < 50 ms.
5. The input map is one table that the guidelines, the concept and the code agree on.
6. One input router (pad + keyboard + mouse → semantic actions) and one focus manager; `useGameInput` and the second device tracker are gone or thin adapters.
7. The app boots into the new shell (screen state machine, `<Stage>`). Legacy screens render as routes inside it and still work end to end.

### Rules

Same as Phase 0: one changeset = one commit in dependency order, app always runnable, `pnpm verify` + harness smoke walk before each commit, findings at the end instead of widening a changeset. Development and testing happen on macOS, but every decision must work on Windows and Linux too: each changeset is reviewed against the platform checklist in [Platforms](../docs/engineering/doc-9%20-%20Platforms.md), and anything platform-specific goes behind one Rust module with an implementation (or a documented "not supported") for each of the three.

**Findings for every step.** When a step lands, the same commit adds an entry at the bottom of this file under *Findings*: `### <step> <title> (<date>)` with what was done, anything that deviates from the plan, measurements, and follow-ups for later steps. A step without its entry isn't done.

**This phase is implementation only.** The specs it depends on are product-owner work and live in [Spec Process](../docs/process/doc-4%20-%20Spec-Process.md). Steps are numbered in the order an agent should do them:

- **No step waits for an open spec.** An agent can work through them in order without stopping. Every decision they need is already in this file or in [Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md) (confirmed). The header frame and the new design-system components moved to Phase 2 (the Phase 2 milestone), where the screens that use them are built.
- **TASK-48** closes the phase.
- **Only TASK-44 needs the product owner**, for the controller hardware check (Xbox, DualSense, Switch Pro).

**Progress (2026-11-03):** Phase 1 complete (TASK-37 through TASK-48 have landed). All exit criteria satisfied.

Two agents can split the work: **backend** TASK-39 → TASK-42, **frontend** TASK-44 → TASK-46. They meet in TASK-47.

### Order and dependencies

- One agent: the remaining steps in number order (TASK-39 → TASK-42, TASK-44 → TASK-48), no stops for specs.
- TASK-37 → TASK-38 first: everything after uses generated types and `AppError`. *(landed)*
- TASK-43 is docs and `glyphs` only. *(landed, with the [Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md) follow-up in its finding)*
- TASK-40, TASK-41, TASK-42 depend on the store (TASK-39) but not on each other.
- TASK-44 needs TASK-38 (typed `pad_input` / `pad_devices` events); its go/no-go waits for the owner's controller check, but TASK-45 can start on the `debug_pad` path meanwhile.
- TASK-45 needs TASK-44; TASK-46 needs TASK-45.
- TASK-47 needs settings (TASK-40), the mic registry (TASK-41), the library API (TASK-42), the router (TASK-45) and the focus manager (TASK-46).
- TASK-48 (docs) comes last.

### Risks

| Risk | Mitigation |
| --- | --- |
| `tauri-specta` instability on Tauri 2 | Half-day spike in TASK-38; `ts-rs` fallback decided up front. |
| Opening/closing streams on screen changes adds latency or clicks (some USB interfaces take ~100–300 ms to open) | Leases overlap across transitions (the next screen acquires before the old one releases), so Get Ready → Sing keeps streams open. Measure open time per device in TASK-41. |
| Rewiring legacy screens to new APIs is throwaway work | Keep it to adapters (P1/P2 → mic numbers, settings hook, `library_query` with a big page); no legacy UI changes. |
| A small chart fix *and* a move at the same time looks like a new song | Metadata fallback re-links it when unambiguous; otherwise it's a new song (records stay with the old, `missing` entry for 30 days). Logged so it can be fixed by hand later. |
| Spatial navigation library doesn't fit the scope stack | Spike in TASK-46 with a written go/no-go before building on it. |
| `gilrs` misreads a controller or loses it on reconnect | Spike in TASK-44 with three controller families; SDL's community mapping database covers most third-party pads. |
| Big-library scan blocks startup | Background scan with progress events; the UI shows the last indexed state immediately. |
| Specs find gaps in landed Phase 1 steps | They add changesets instead of reopening landed steps ([Spec Process](../docs/process/doc-4%20-%20Spec-Process.md)). |
