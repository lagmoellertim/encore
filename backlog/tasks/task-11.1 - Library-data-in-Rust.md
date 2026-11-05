---
id: TASK-11.1
title: Library data in Rust
status: To Do
assignee:
  - agent
created_date: '2026-11-05T19:35:00Z'
labels:
  - library
  - store
milestone: m-2
dependencies: []
documentation:
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
parent_task_id: TASK-11
ordinal: 28000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Everything the Library needs from Rust, listed in doc-24 under 'Rust changes this spec needs' and 'Screen color'. A discarded attempt on branch archive/library-attempt has this work in crates/ and apps/desktop/src-tauri/. Its screen colors and sorting looked right in practice, so start from its Rust files, check each against the spec, and fix what differs. Nothing outside Rust and the generated bindings changes here, so old screens keep working.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 cargo test covers each sort stop, including ignoring a leading The or A and sorting accented letters with their base letter
- [ ] #2 cargo test covers sections for each sort, including decades with Unknown year last
- [ ] #3 cargo test covers a song's position in a shelf and sort, and random excluding broken songs and the focused song
- [ ] #4 The recent shelf returns the last 30 played
- [ ] #5 A test covers screen color: a colored cover gives its own hue, a black-and-white one a neutral charcoal, and a song without a cover none
- [ ] #6 Rescanning computes a color when a cover changes, and SongSummary and SongDetail carry the new fields
- [ ] #7 Bindings are regenerated, and pnpm verify passes
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
