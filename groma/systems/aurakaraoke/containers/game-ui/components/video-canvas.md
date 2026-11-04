---
type: C4 Component
title: Video canvas
status: stable
groma:
  id: video-canvas
  parent: game-ui
  code:
    - scanner: react
      file: apps/desktop/src/components/VideoCanvas.tsx
    - scanner: typescript
      file: apps/desktop/src/components/VideoCanvas.tsx
      symbol: VideoCanvas
  technology: WebSocket, WebGL
  group: Legacy screens
description: Draws music video frames behind the highway.
---

Receives frames from the native video stream over a WebSocket and draws them with WebGL, falling back to a 2D canvas.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/components/VideoCanvas.tsx](../../../../../../apps/desktop/src/components/VideoCanvas.tsx) | [crates/karaoke-audio/src/video.rs](../../../../../../crates/karaoke-audio/src/video.rs) | Receives video frames | WebSocket on loopback |
