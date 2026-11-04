---
id: TASK-4
title: Scoring in Rust
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - scoring
  - needs-brief
milestone: m-2
dependencies:
  - TASK-1
documentation:
  - backlog/docs/engineering/doc-10 - Architecture-and-Learnings.md
type: feature
ordinal: 4000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Waits for:** TASK-1 (consumes its per-frame hit state; both rewrite the same part of `GameplayView`) · **Unblocks:** TASK-12, TASK-13, TASK-14 · **Size:** medium. The brief is ready to go as soon as TASK-1 lands.

**What we know**

- `karaoke-core::ScoreCalculator` exists (`scoring/mod.rs`: `new(&Song)`, `record_sample(is_hit, is_golden, is_freestyle, beat_fraction)`, `get_stats()`, `RatingGrade::from_score`, `title()`) but the app doesn't use it.
- The frontend scores in `GameplayView` (stats per singer in the game loop ~l. 1060–1260, combo/miss counting l. 1212, `calculateRating` l. 905, final results l. 935). Difficulty tolerances live in `PITCH_DIFFICULTY_CONFIGS` (`apps/desktop/src/types.ts`); the Rust `Difficulty` enum is in `karaoke-store` settings.
- The store already has a `scores` table with `profile_id, is_guest, difficulty, key_shift, score, …` and insert code (`karaoke-store/src/store.rs` ~l. 1095–1150), and the library returns `BestScoreInfo`. There is no Tauri command that saves a score yet.
- The shell's results route is `results(resultId)`, so the final result needs an id the Results screen can load.
- A score sung in another key is valid; the key is stored with it (concept §10).

**Brief (draft, final once TASK-1 has landed)**

> Score in Rust: one scorer per mic slot, fed by the TASK-1 pipeline.
>
> - Per slot: song part, difficulty (easy / normal / hard, tolerances moved from `PITCH_DIFFICULTY_CONFIGS` into Rust, and that TS table deleted) and key shift (target note pitch + key shift is what counts as on pitch). Build on `ScoreCalculator`; extend it rather than writing a second one.
> - The sing session from TASK-1 takes the full setup (song, slots with mic, part, difficulty, singer reference, key) and emits typed live score events (score, line rating, combo per slot) and, at the end, a final result with an id. Commands: `result_get(id)`.
> - Persist each scored slot to `scores` with difficulty and key shift, and update the song's last key (`song_prefs`). Anonymous slots are kept in the result but not written to `scores` until named (how they get a name is TASK-10 / TASK-14).
> - Delete the frontend scoring from `GameplayView` (`noteHitsRef`, stats, `calculateRating`); the legacy view and `ResultsView` show the Rust numbers.
> - Tests: scorer unit tests per difficulty, golden notes, freestyle ignored, key shift; and the phase's **fake-mic score test**: a WAV synthesised from a small chart (sine tones at the note pitches, a few notes deliberately off) sung through a fake mic in the harness, asserting the final score within a stated range.

**Open questions:** combo and line-rating rules ("Great!", "Perfect line!") may be refined by TASK-9 the Sing spec (TASK-9); TASK-4 ports today's behaviour and TASK-9 changes become a follow-up.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No scoring logic is left in the frontend
- [ ] #2 Live and final scores come from Rust
- [ ] #3 Scores persist with key and difficulty
- [ ] #4 The fake-mic score test runs in pnpm verify
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
