---
type: C4 Component
title: Video stream
status: stable
groma:
  id: video-stream
  parent: native-app
  code:
    - scanner: rust
      file: crates/karaoke-audio/src/video.rs
  technology: FFmpeg, tokio-tungstenite
  group: Audio and video
description: Serves music video frames to the UI over WebSocket.
---

Finds FFmpeg (`AURA_FFMPEG` or installed), runs it with the OS hardware decoder where available, and streams frames from a loopback WebSocket. It follows the audio clock and applies the song's video gap.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [crates/karaoke-audio/src/video.rs](../../../../../../crates/karaoke-audio/src/video.rs) | [ffmpeg](../../../../../externals/ffmpeg.md) | Decodes video frames | child process |
| [crates/karaoke-audio/src/video.rs](../../../../../../crates/karaoke-audio/src/video.rs) | [crates/karaoke-audio/src/playback.rs](../../../../../../crates/karaoke-audio/src/playback.rs) | Follows the audio clock | Rust call |
