---
id: TASK-14
title: 'P2-09: Results screen'
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
labels:
  - phase-2
dependencies:
  - TASK-10
  - TASK-4
  - TASK-3
ordinal: 14000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Roadmap:** 2.8

**Waits for:** S-04 (`results.md`), P2-02 (final result + persistence), P2-04 · **Size:** medium.

**What we know:** one `ResultCard` per mic slot (rank, singer, difficulty badge, score, rating word, stats, personal-best highlight); duets grouped by part with a combined duet score; actions *Back to library* (focus on the song just sung) and *Sing again* (Get Ready with the same setup); anonymous singers get "Add a name to keep this score"; "Save as profile" is Phase 5. Loads the result by id from P2-02. Deletes `ResultsView`.
<!-- SECTION:DESCRIPTION:END -->
