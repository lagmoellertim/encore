---
id: TASK-22
title: Debug commands; remove the embedded MCP server
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-0
dependencies:
  - TASK-21
type: chore
ordinal: 6000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| Change | Detail |
| --- | --- |
| Debug-only Tauri commands | `debug_state`, `debug_inject_pitch` (emits the same `mic_pitch_detected`/`player_pitch_detected` events the mics do), `debug_console` (from TASK-19). Registered only under `#[cfg(debug_assertions)]`. The existing `record_voice_debug_sample` and `save_pitch_debug_trace` move to the same debug-only group. |
| Delete | `apps/desktop/src-tauri/src/mcp/`, the `--mcp` flag, `AURA_MCP_PORT`, the HTTP loopback server, `scripts/aurakaraoke-mcp-daemon.mjs`. |
| Registration | `.mcp.json` and `opencode.json` run `node tools/dev-harness/main.ts`. |
| `opencode.json` | Agents and commands mention the harness instead of "Playwright MCP tools". |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 the smoke walk works through the harness, and `grep -r "mcp::" apps/desktop/src-tauri` finds nothing.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Registered debug-only Tauri commands under `#[cfg(debug_assertions)]`:
  - `debug_state`: Returns active mics, playback state, library paths, scanned song count, and discovered plugins.
  - `debug_inject_pitch`: Emits synthetic `mic_pitch_detected` and `player_pitch_detected` events with realistic `PitchResult` (MIDI, clarity, RMS, frequency, semitone, cents, note name).
  - Moved `record_voice_debug_sample` and `save_pitch_debug_trace` to the same debug-only block.
- Deleted embedded MCP server (`apps/desktop/src-tauri/src/mcp/`), `--mcp` CLI argument, `AURA_MCP_PORT` handling, and daemon (`scripts/aurakaraoke-mcp-daemon.mjs`). `grep -r "mcp::" apps/desktop/src-tauri` returns 0 results.
- Updated `.mcp.json` and `opencode.json` to point directly to `tools/dev-harness/main.ts`.
- Smoke walk (`tools/dev-harness/smokewalk.ts`) completed cleanly through the harness (song select → lobby → playback → inject pitch → pause → quit) with 0 errors.
- `./scripts/verify.sh` PASSED across all 4 stages.
<!-- SECTION:FINAL_SUMMARY:END -->
