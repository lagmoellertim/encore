---
type: C4 Component
title: Pitch detector
status: stable
groma:
  id: pitch-detector
  parent: native-app
  code:
    - scanner: rust
      file: crates/karaoke-core/src/pitch/mod.rs
  group: Singing
description: Finds the sung pitch in a block of audio.
---

McLeod Pitch Method with NSDF, peak picking and parabolic interpolation, plus MIDI and note-name helpers. Pure logic with no I/O.
