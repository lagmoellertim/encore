---
id: TASK-12
title: Get Ready screen
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - ui
  - needs-brief
milestone: m-2
dependencies:
  - TASK-8
  - TASK-2
  - TASK-3
  - TASK-4
documentation:
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
  - backlog/docs/design/doc-6 - Design-System.md
  - backlog/docs/product/doc-1 - UX-Concept.md
type: feature
ordinal: 12000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Waits for:** TASK-8 (the Get Ready spec (TASK-8)), TASK-2 (key preview), TASK-3 (reduced header, `Overlay`) and TASK-4 (the setup it hands to Sing is the scorer's slot model) · **Size:** large.

**What we know**

- Content (roadmap): parts, mic slots with live meters, "sing to add a mic", guest name or anonymous, difficulty, key ±6 with preview, video toggle. Deletes `ReadyLobbyScreen`.
- Components expected: `MicSlot` (evolves `MicCard`; empty "+ Add a mic" variant), `Stepper` (signed ‹ −2 › with "original: C major"), `SingerPicker` (This session · All profiles · New guest · Anonymous; profiles empty until Phase 5).
- Rust support present: `mics_listen` in `level` mode, `mic_levels`, `mic_first_voice(lease, timeout, exclude)` for "sing to add a mic" (only among configured, unassigned mics). New mics are added in Mic check, not here.
- Needs from Rust that may be missing: last setup (mic → singer, difficulty, part split) and last key per song for defaults (`song_prefs` exists in the store; commands may not). The spec's "data from Rust" list decides; gaps become part of this ticket or a small Rust ticket before it.
- `aura_players` in `localStorage` must not be read by the new screen (Phase 1 review); guest names for the session live in Rust or in memory until Phase 5.

**Expected components** (the spec's list is final)

| Component | Note |
| --- | --- |
| `MicSlot` | `MicTag` + singer name + difficulty `Segmented` + `MicLevel`; empty "+ Add a mic" variant. Likely evolves `MicCard`. |
| `Stepper` | Signed numeric ‹ −2 › with a secondary label ("original: C major"); `Slider` and `Picker` don't fit. |
| `SingerPicker` | List with sections (This session · All profiles · New guest · Anonymous); profiles section empty until Phase 5. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Get Ready is built from its approved spec with parts and mic slots with live meters and sing to add a mic
- [ ] #2 Guest name or anonymous and difficulty and key with preview and the video toggle work
- [ ] #3 ReadyLobbyScreen is deleted
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
