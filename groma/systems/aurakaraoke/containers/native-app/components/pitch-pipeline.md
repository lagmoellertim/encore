---
type: C4 Component
title: Pitch pipeline
status: stable
groma:
  id: pitch-pipeline
  parent: native-app
  code:
    - scanner: rust
      file: crates/karaoke-core/src/pitch/pipeline.rs
  group: Singing
description: Judges raw pitch against the note being sung.
---

Compensates for mic latency, gates voicing, applies difficulty tolerance and octave tolerance, finds the active note for the song part, and reports hit status and glitches for each frame. Pure logic with no I/O.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [crates/karaoke-core/src/pitch/pipeline.rs](../../../../../../crates/karaoke-core/src/pitch/pipeline.rs) | [crates/karaoke-core/src/ultrastar/model.rs](../../../../../../crates/karaoke-core/src/ultrastar/model.rs) | Reads song notes | Rust call |
