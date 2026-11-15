---
type: C4 Component
title: Audio engine
status: stable
groma:
  id: audio-engine
  parent: native-app
  code:
    - scanner: rust
      file: crates/encore-audio/src/engine.rs
    - scanner: rust
      file: crates/encore-audio/src/dsp.rs
      symbol: soft_clip
    - scanner: rust
      file: crates/encore-audio/src/lib.rs
  technology: cpal
  group: Audio and video
description: Mixes song, previews and UI sounds to the output device.
---

Owns the output stream and the mix: the attached song, song previews with live key changes, and UI sound effects, with master, music and sound-effect gains and a soft limiter. Its stream position is the master clock for singing. It also watches for input device changes.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [crates/encore-audio/src/engine.rs](../../../../../../crates/encore-audio/src/engine.rs) | [audio-devices](../../../../../externals/audio-devices.md) | Plays mixed audio | cpal |
| [crates/encore-audio/src/engine.rs](../../../../../../crates/encore-audio/src/engine.rs) | [crates/encore-audio/src/playback.rs](../../../../../../crates/encore-audio/src/playback.rs) | Pulls decoded audio | Rust call |
| [crates/encore-audio/src/engine.rs](../../../../../../crates/encore-audio/src/engine.rs) | [crates/encore-audio/src/pitch_shift.rs](../../../../../../crates/encore-audio/src/pitch_shift.rs) | Retunes previews | Rust call |
