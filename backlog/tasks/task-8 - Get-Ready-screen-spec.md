---
id: TASK-8
title: Get Ready screen spec
status: To Do
assignee:
  - human
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-05T19:48:00Z'
labels:
  - spec
milestone: m-2
dependencies: []
documentation:
  - backlog/docs/process/doc-4 - Spec-Process.md
  - backlog/docs/screens/doc-7 - Screen-Spec-Template.md
  - backlog/docs/product/doc-1 - UX-Concept.md
type: docs
ordinal: 8000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Owner:** product owner · **Creates:** the implementation ticket and its subtasks, when approved. Must settle layout for 1, 2 and 3+ parts, mic slot anatomy, "sing to add a mic" rules (threshold, which mic wins, timeout), singer picker contents, difficulty and key controls (incl. how *Preview in this key* behaves with TASK-2's live retune), default restoration, missing-mic notice, Start rules.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Spec is a Backlog document under screens/ from the Screen Spec Template that lists its design-system components and the data it needs from Rust
- [ ] #2 Product owner has approved it: the document carries the approved tag and an approved status line with the date
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 Follow-up tickets exist, fully briefed, with subtasks, dependencies and references, and are on main
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
From the Library spec, doc-24: Get Ready uses the Library's screen color, owns the path to set up mics, and keeps Menu as Mic check.

Draft notes from the retired placeholder TASK-12, "Get Ready screen". The spec decides; these are only what was known before it.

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

Draft outcomes:
- Get Ready is built from its approved spec with parts and mic slots with live meters and sing to add a mic
- Guest name or anonymous and difficulty and key with preview and the video toggle work
- ReadyLobbyScreen is deleted
<!-- SECTION:NOTES:END -->
