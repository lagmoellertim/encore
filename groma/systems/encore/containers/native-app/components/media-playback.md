---
type: C4 Component
title: Media playback
status: stable
groma:
  id: media-playback
  parent: native-app
  code:
    - scanner: rust
      file: crates/encore-audio/src/playback.rs
  technology: Symphonia
  group: Audio and video
description: Decodes songs and coordinates a playing session.
---

Opens backing, vocal or full-mix audio from the song folder, attaches the song to the audio engine, starts video when the song has one, and exposes the position, pause, seek and volume controls.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [crates/encore-audio/src/playback.rs](../../../../../../crates/encore-audio/src/playback.rs) | [crates/encore-audio/src/engine.rs](../../../../../../crates/encore-audio/src/engine.rs) | Attaches the song | Rust call |
| [crates/encore-audio/src/playback.rs](../../../../../../crates/encore-audio/src/playback.rs) | [crates/encore-audio/src/pitch_shift.rs](../../../../../../crates/encore-audio/src/pitch_shift.rs) | Transposes song key | Rust call |
| [crates/encore-audio/src/playback.rs](../../../../../../crates/encore-audio/src/playback.rs) | [crates/encore-audio/src/video.rs](../../../../../../crates/encore-audio/src/video.rs) | Starts the video | Rust call |
| [crates/encore-audio/src/playback.rs](../../../../../../crates/encore-audio/src/playback.rs) | [song-folders](../../../../../externals/song-folders.md) | Reads audio files | Symphonia |
