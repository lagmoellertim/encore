---
type: C4 Component
title: Score calculator
status: stable
groma:
  id: score-calculator
  parent: native-app
  code:
    - scanner: rust
      file: crates/karaoke-core/src/scoring/mod.rs
  group: Singing
description: Library scoring rules and rating grades.
---

Calculates score, combo, golden-note hits, line bonuses and rating grades from hit samples. Currently only covered by its own crate: nothing outside karaoke-core calls it, and the Sing screen keeps its own score totals.
