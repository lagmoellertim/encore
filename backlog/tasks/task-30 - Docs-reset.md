---
id: TASK-30
title: Docs reset
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - docs
milestone: m-0
dependencies:
  - TASK-29
type: docs
ordinal: 14000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| File | Change |
| --- | --- |
| `AGENTS.md` | §2 commands (harness, self-test); §4 repo map (removed crates and files, `tools/dev-harness`); §5 rewritten for the harness; §7 screen specs marked superseded by [UX Concept](../docs/product/doc-1%20-%20UX-Concept.md); §8 diagnostics as debug-only; §9 open questions replaced with a pointer to the decisions in the concept and roadmap; new rules "Rust thinks, the frontend draws", "all audio through Rust" and "macOS, Windows and Linux are equal targets" (replacing "macOS is the current development target" in §1); `pnpm` script names instead of `./scripts/*.sh`. |
| `backlog/docs/screens/` (current specs) | Banner: superseded by the concept; rewritten when the screen is rebuilt. |
| [Architecture and Learnings](../docs/engineering/doc-10%20-%20Architecture-and-Learnings.md) | Remove or mark historical the sections about echo cancellation, vocal FX, mic monitoring and AI sync. |
| `README.md`, `CLAUDE.md` | Point at the harness instead of the MCP daemon. |
| `opencode.json` | Instructions include [UX Concept](../docs/product/doc-1%20-%20UX-Concept.md) and [Roadmap](../docs/product/doc-2%20-%20Roadmap.md). |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 a search for `mcp-daemon`, `vocal_fx`, `echo_cancel`, `mic_monitor`, `ai-sync`, `lrclib` in `docs/`, `AGENTS.md`, `README.md` finds only historical notes.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Updated `AGENTS.md`:
  - §1: Stated cross-platform parity ("macOS, Windows and Linux are equal targets").
  - §2: Updated commands table with `pnpm`/`npm` script names (`pnpm verify`, `pnpm test:e2e`, etc.), dev harness self-test and smokewalk commands, and release bundle checks.
  - §3: Updated references to dev harness tools and `<app_data_dir>/debug/` artifact location.
  - §4: Updated repository map removing `karaoke-ai-sync`, `mcp/`, dead components, and `aurakaraoke-mcp-daemon.mjs`; added `tools/dev-harness/`, [UX Concept](../docs/product/doc-1%20-%20UX-Concept.md), and [Roadmap](../docs/product/doc-2%20-%20Roadmap.md).
  - §5: Rewritten completely for the standalone Dev Harness (`tools/dev-harness/`, 15 MCP tools over stdio with WebDriver automation).
  - §6: Integrated core architectural rules ("Rust thinks, the frontend draws", "All audio through the Rust engine", "macOS, Windows and Linux are equal targets") while preserving all non-negotiable audio & pitch invariants.
  - §7: Marked screen specs as superseded by [UX Concept](../docs/product/doc-1%20-%20UX-Concept.md).
  - §8: Clarified in-game diagnostics are strictly debug-only (`import.meta.env.DEV` and `#[cfg(debug_assertions)]`) and output to `<app_data_dir>/debug/`.
  - §9: Replaced open questions with pointers to settled architectural decisions in [UX Concept](../docs/product/doc-1%20-%20UX-Concept.md) and [Roadmap](../docs/product/doc-2%20-%20Roadmap.md).
- Added warning banners to all screen specs in `backlog/docs/screens/` (`song_select.md`, `search.md`, `whos_singing.md`, the Sing spec (TASK-9), `settings.md`) indicating they are superseded by [UX Concept](../docs/product/doc-1%20-%20UX-Concept.md) and will be rewritten when rebuilt.
- Updated [Architecture and Learnings](../docs/engineering/doc-10%20-%20Architecture-and-Learnings.md): replaced `echo_canceller.rs` with `dsp.rs` (limiter), marked echo cancellation, vocal FX, and mic monitoring as historical removals, and documented debug-only `<app_data_dir>/debug/` destination for F9 debug captures.
- Updated legacy screen specs (`backlog/docs/screens/legacy/`modals_and_overlays.md` and `settings_console.md`) with historical notes for removed modules (AI sync, LRCLIB, vocal FX, echo canceller).
- Updated `README.md`: added `tools/dev-harness/` to repo structure, added automated verification & Dev Harness usage, and linked [UX Concept](../docs/product/doc-1%20-%20UX-Concept.md) and [Roadmap](../docs/product/doc-2%20-%20Roadmap.md).
- Updated `CLAUDE.md`: pointed to standalone Dev Harness MCP server and added pointers to [UX Concept](../docs/product/doc-1%20-%20UX-Concept.md) and [Roadmap](../docs/product/doc-2%20-%20Roadmap.md).
- Updated `opencode.json`: added `"[UX Concept](../docs/product/doc-1%20-%20UX-Concept.md)"` and `"[Roadmap](../docs/product/doc-2%20-%20Roadmap.md)"` to `"instructions"`.
- Added convenience scripts (`verify`, `test:e2e`, `harness:selftest`, `harness:smokewalk`, `check-release`) to root `package.json`.
- Confirmed grep search for `mcp-daemon`, `vocal_fx`, `echo_cancel`, `mic_monitor`, `ai-sync`, `lrclib` returns 0 active hits outside historical notes.
<!-- SECTION:FINAL_SUMMARY:END -->
