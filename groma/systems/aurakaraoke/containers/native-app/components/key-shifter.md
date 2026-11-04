---
type: C4 Component
title: Key shifter
status: stable
groma:
  id: key-shifter
  parent: native-app
  code:
    - scanner: rust
      file: crates/karaoke-audio/src/pitch_shift.rs
  technology: realfft
  group: Audio and video
description: Transposes song audio by up to 8 semitones.
---

Phase-vocoder pitch shifting that keeps backing and vocal channels locked together, so a key change does not disturb sync with the note highway.
