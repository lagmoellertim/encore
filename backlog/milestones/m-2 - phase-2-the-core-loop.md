---
id: m-2
title: "Phase 2: The core loop"
---

## Description

**Goal:** choose a song and sing it entirely on new screens; the legacy loop is gone afterwards.

**Done when:** concept walkthroughs A, C and E work with pad, keyboard and mouse alone, with 1, 2 and 4 mics, and a fake-mic e2e test sings a song and checks the score.

We plan this phase iteratively: a ticket labelled `needs-brief` says what we know now, and gets its final brief once what it waits for has landed. A screen ticket depends on its spec ticket, so it can't become ready before the product owner has approved the spec.

### Components come with their screen

Each screen ticket (TASK-11 Library, TASK-12 Get Ready, TASK-13 Sing, TASK-14 Results) starts by adding the design-system components its approved spec lists: typed, in the gallery with their states, `focused` prop, tokens only, sizes per the guidelines. A screen ticket waits only for its own spec, never for the others. The component lists in the tickets are the expectation from the concept and the current kit; the specs' lists are final.

### Working in parallel

TASK-1, TASK-2 and TASK-3 touch different files (TASK-1: `karaoke-core`, `src-tauri/src/mics/`, `GameplayView.tsx`; TASK-2: `karaoke-audio/src/engine.rs`, `commands/playback.rs`; TASK-3: `design-system/`, `shell/`). The only shared file is the generated `ipc/bindings.ts`: whoever lands second regenerates it (`pnpm bindings`) after rebasing. TASK-4 waits for TASK-1 because both rewrite the same part of `GameplayView.tsx`.
