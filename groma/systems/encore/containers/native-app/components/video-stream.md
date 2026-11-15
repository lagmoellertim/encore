---
type: C4 Component
title: Video stream
status: stable
groma:
  id: video-stream
  parent: native-app
  code:
    - scanner: rust
      file: crates/encore-audio/src/video.rs
  technology: FFmpeg, tokio-tungstenite
  group: Audio and video
description: Serves music video frames to the UI over WebSocket.
---

Finds FFmpeg (`ENCORE_FFMPEG` or installed), runs it with the OS hardware decoder where available, and streams frames from a loopback WebSocket. It follows the audio clock and applies the song's video gap.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [crates/encore-audio/src/video.rs](../../../../../../crates/encore-audio/src/video.rs) | [ffmpeg](../../../../../externals/ffmpeg.md) | Decodes video frames | child process |
| [crates/encore-audio/src/video.rs](../../../../../../crates/encore-audio/src/video.rs) | [crates/encore-audio/src/playback.rs](../../../../../../crates/encore-audio/src/playback.rs) | Follows the audio clock | Rust call |
