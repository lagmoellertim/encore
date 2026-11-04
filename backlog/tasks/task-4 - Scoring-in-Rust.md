---
id: TASK-4
title: Scoring in Rust
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-04T22:11:00Z'
labels:
  - scoring
milestone: m-2
dependencies:
  - TASK-1
documentation:
  - backlog/docs/engineering/doc-10 - Architecture-and-Learnings.md
  - backlog/docs/product/doc-1 - UX-Concept.md
type: feature
ordinal: 4000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Depends on:** TASK-1 (Done) · **Unblocks:** TASK-12, TASK-13, TASK-14 · **Size:** large.

**What we know**

- `karaoke-core::ScoreCalculator` (`scoring/mod.rs`) exists but the app doesn't use it, and it can't be used as it stands: `new(&Song)` totals beats across **all** parts (a duet singer could reach only about half the points), it counts samples, and it has no line data.
- The frontend scores in `GameplayView.tsx`: stats in the game loop (~l. 1106–1276), `calculateRating` (l. 953), `finishMatch` (l. 963). `LegacyScreenRouter.tsx` l. 290 makes up the result id (`result-${Date.now()}`).
- `PitchPipeline` already emits `is_hit` and holds the tolerances (`PipelineConfig::for_difficulty`, stringly typed). `Difficulty` is in `karaoke-store`, which depends on `karaoke-core`.
- Nothing in the app calls `add_score` or `upsert_song_prefs` yet, so there are no saved scores to migrate, and `play_count` / `last_played_at` are never written. `scores.song_id` has a foreign key to `songs`; `route.setup.songId` comes from `summary.id`.
- The best-score query (`store.rs` ~l. 1613) doesn't filter on `is_guest`.
- The concept says: key is per performance, not per mic; difficulty can't change during a song; quitting doesn't save; a score in another key is valid and stores its key (§10).

**Legacy bugs not to port** (found by reading the code, not reproduced in the app)

1. **Score depends on tempo.** Points are `(9000 / totalBeats) * (delta / 125)`, which assumes every beat lasts 125 ms. A perfect singer only lands on 9000 at that beat length; faster charts fall short and slower ones overflow to the cap.
2. **Key shift breaks hit detection.** `singSessionStart(rawSong, …)` (l. 418) gives Rust the untransposed chart while the view draws the transposed one, so singing the shown melody at +3 counts as a miss.
3. **Songs without golden notes top out at 9000**, so Superstar (≥ 9200) is unreachable. Same in `ScoreCalculator`.
4. **Freestyle is inconsistent:** `ScoreCalculator` and the legacy view both award points, though freestyle beats aren't in the totals. The legacy view also counts them in `hit` but not `tot`, so accuracy can exceed 100%.
5. **Restarting wipes the session:** the start effect (l. 407–424) depends on `activeDifficulty` and `normalizedSingers`, so changing difficulty mid-song, or a new `normalizedSingers` identity, restarts the session. With a Rust scorer that would lose the score.

**Brief**

> Score in Rust: one scorer per mic slot, fed by the TASK-1 pipeline. The frontend only displays the numbers.
>
> 1. **Scorer (`karaoke-core`, pure).** Extend `ScoreCalculator`; don't write a second one. Build it per part.
>    - **Points:** 10000 per part, split 9000 regular / 1000 golden by beats. If a part has no golden notes, regular gets all 10000; if it has only golden notes, golden gets all 10000.
>    - **Credit is time on the note, not frames:** each hit frame adds the elapsed song time since the previous frame, capped per note at the note's duration and converted by `note.duration_beats / note.duration_ms`. That makes the score independent of tempo and frame rate. The per-note cap also stops a re-sung section after a backward seek from counting twice.
>    - **Clock jumps earn nothing:** skip credit when time since the previous frame is ≤ 0 (pause, backward seek) or above a named constant, about 100 ms (seek, skip intro, mic dropout). Confirm the real frame interval first and record it in the final summary.
>    - **Notes:** a note is hit at ≥ 50% of its duration credited (named constant). Combo counts whole hit notes and resets on a missed note; `notes_hit` / `notes_total` and accuracy count notes. A note is settled once the song position passes its end, including when no frames arrive.
>    - **Freestyle** gives no points, no combo change, and isn't in any total.
>    - **Rap / RapGolden** count any voiced sound as a hit: change the hit check in `pipeline.rs`, with a test. They still score points as regular / golden.
>    - **Lines:** per-line hit ratio (credited / total beats, freestyle excluded), plus the best line in the result. No rating words or thresholds: those belong to TASK-9.
>    - `RatingGrade` and the stats types derive `specta::Type`.
> 2. **Difficulty.** Move the `Difficulty` enum to `karaoke-core` (re-exported from the store, keeping the serde aliases). `PipelineConfig::for_difficulty` and `SingSlotConfig` use it instead of strings. Tolerances are already in Rust: remove `tolerance` and `allowOnsetScoop` from the TS table. The legacy picker still needs the labels until TASK-13, so rename what's left to make clear it's display-only.
> 3. **Key.** The key is one value per session. `SingSession` transposes its own copy of the song (note pitches and `min_pitch` / `max_pitch`) before passing it to the pipelines, so calibration, hit state and display all share the coordinates the view draws in. Pipeline logic doesn't change. Changing key during pause is TASK-13's; keep the session's song replaceable for that.
> 4. **Session API.**
>    - `sing_session_start` takes the full setup: `song_id`, song, `key_shift`, and slots (mic, part, typed difficulty, singer). Singer is `Anonymous` or `Named { name, profile_id: Option, is_guest }`.
>    - `sing_session_finish() -> result_id` is called once when the song ends; a second call returns the same id. It's the only path that saves.
>    - `sing_session_stop` aborts with nothing saved, as does a page load.
>    - `sing_session_restart` resets scorers and pipelines for the legacy restart.
>    - `result_get(id)` returns the result: per slot singer, mic, part, difficulty, stats, best line, plus whether any frames arrived; plus song id and key. Results are kept in memory for the app run, because anonymous slots aren't in `scores`.
> 5. **Events.** Typed `sing_score` per slot (score, combo), throttled to about 15 Hz per slot and always sent on a change of combo. Typed `sing_line_end` (slot, part, line index, hit ratio). `sing_frame` is unchanged. Check the cost at 8 mics; don't take a store or disk lock on the pitch callback path.
> 6. **Persistence, in one transaction on finish.**
>    - One `scores` row per **named** slot that received frames, with difficulty and key shift.
>    - Phase 2 names from `aura_players` are saved as `is_guest = false`, `profile_id = NULL`; TASK-69 links them to profiles.
>    - Anonymous slots stay in the result only. Naming one later is TASK-14.
>    - Best-score query skips `is_guest = 1`.
>    - `song_prefs`: set `last_key` and `last_played_at`, increment `play_count`, keep `last_setup`. Read and write inside the transaction, since `upsert_song_prefs` overwrites everything.
> 7. **Delete frontend scoring.**
>    - `GameplayView`: stats accumulation, combo/miss counting, `calculateRating`, beat totals, the non-frame hit fallback (l. 1122–1141), and the fallback note lookup (l. 1074–1099).
>    - **Keep `noteHitsRef`, `currentHittingSingersRef` and particles.** They paint capsule fill and effects, not score, and are driven by `frame.is_hit`. The short-note snap (l. 1233) stays visual-only.
>    - Live numbers come from `sing_score`; `ResultsView` loads `result_get` using the real id; `MatchResults` shrinks to match.
>    - Start the session once per performance and lock the difficulty picker during a song (remove `activeDifficulty` from the effect's dependencies). Restart calls `sing_session_restart`.
>    - Update the note in `AGENTS.md` §4 saying `GameplayView` still adds up the score.
> 8. **Tests.**
>    - Scorer units: per difficulty via pipeline fixtures, golden split, no-golden part reaches 10000, freestyle ignored, rap, per-part totals on a duet, tempo independence (the same perfect performance at two BPMs gives the same score), pause / seek / gap earn nothing, per-note cap.
>    - Key regression: a chart sung at +3 with the session key +3 scores the same as at key 0.
>    - Store: finish transaction, anonymous not written, guest excluded from best score, `song_prefs` merge.
>    - **Offline score test** (`karaoke-audio/tests`, next to `pipeline_golden.rs`): WAV → detection → pipeline → scorer against a small chart, with no clock or timing dependence. The chart mixes regular and golden notes, and some notes are deliberately off by a known amount. Assert a stated range per difficulty, and that Easy scores more than Hard on the same WAV. Commit the fixture and the script that generates it.
>    - **Fake-mic e2e** in the harness, wired into `pnpm verify`: start a song, sing through a fake mic, finish, then assert the `result_get` score range, the `scores` row, and `song_prefs`. Keep the song under about 15 s. **Today a fake mic loops from when its stream opens, unrelated to the song clock**, so add a debug-only way to rewind it when playback starts (not in release builds; `pnpm check-release` stays green). Don't use wide ranges to hide the misalignment.
>
> **Out of scope:** rating words and thresholds (TASK-9), the new Sing and Results screens (TASK-13, TASK-14), naming an anonymous slot (TASK-14), the combined duet score (settled by TASK-10; compute it in Rust when TASK-14 needs it), key change in pause (TASK-13), session leaderboard and real guests (TASK-67, TASK-68), Easy's "golden notes easier" and timing differences by difficulty from the concept table (play-test tuning; list as a follow-up).

**Decisions (product owner, 2026-11-04):** combo and notes hit % count whole notes; Phase 2 names are saved as non-guests, and the best-score query skips guests; Rust emits line hit ratios only, with words left to TASK-9; rap notes are fixed here rather than in a follow-up.

**Expect scores to differ from legacy:** bugs 1–4 and the combo change alter the numbers on purpose, and streak counts get much smaller. Capsule visuals should stay the same except that rap notes now fill on any voiced sound and hits at a shifted key now register. Record before/after screenshots in the final summary.

**Open questions:** none blocking.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No scoring logic is left in the frontend: no stats, combo or rating calculation, and no tolerance values
- [ ] #2 Live and final scores come from Rust, and the final result loads by a real id through result_get
- [ ] #3 The score is independent of tempo, a part without golden notes can reach 10000, and duet parts are scored against their own notes
- [ ] #4 Singing the shown melody in a shifted key scores the same as in the original key
- [ ] #5 Finishing a song saves named slots with key and difficulty and updates song_prefs in one transaction; anonymous slots and quit songs write nothing
- [ ] #6 Combo and notes hit % count whole notes; freestyle is ignored; rap notes accept any voiced sound
- [ ] #7 A sing session starts once per performance and only an explicit restart resets its score; the difficulty picker is locked during a song
- [ ] #8 The offline score test and the fake-mic e2e score test both run in pnpm verify, asserting stated ranges
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
