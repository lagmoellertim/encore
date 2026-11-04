---
id: TASK-12
title: 'P2-07: Get Ready screen'
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
labels:
  - phase-2
dependencies:
  - TASK-8
  - TASK-2
  - TASK-3
  - TASK-4
ordinal: 12000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Roadmap:** 2.6

**Waits for:** S-02 (`get_ready.md`), P2-03 (key preview), P2-04 (reduced header, `Overlay`) and P2-02 (the setup it hands to Sing is the scorer's slot model) · **Size:** large.

**What we know**

- Content (roadmap): parts, mic slots with live meters, "sing to add a mic", guest name or anonymous, difficulty, key ±6 with preview, video toggle. Deletes `ReadyLobbyScreen`.
- Components expected: `MicSlot` (evolves `MicCard`; empty "+ Add a mic" variant), `Stepper` (signed ‹ −2 › with "original: C major"), `SingerPicker` (This session · All profiles · New guest · Anonymous; profiles empty until Phase 5).
- Rust support present: `mics_listen` in `level` mode, `mic_levels`, `mic_first_voice(lease, timeout, exclude)` for "sing to add a mic" (only among configured, unassigned mics). New mics are added in Mic check, not here.
- Needs from Rust that may be missing: last setup (mic → singer, difficulty, part split) and last key per song for defaults (`song_prefs` exists in the store; commands may not). The spec's "data from Rust" list decides; gaps become part of this ticket or a small Rust ticket before it.
- `aura_players` in `localStorage` must not be read by the new screen (Phase 1 review); guest names for the session live in Rust or in memory until Phase 5.
<!-- SECTION:DESCRIPTION:END -->
