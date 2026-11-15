---
type: C4 System
title: FFmpeg
status: stable
groma:
  id: ffmpeg
  technology: Separately installed executable
---

Decodes music videos in a child process. It is not bundled: the app looks for `ENCORE_FFMPEG` or an installed copy, and gives an install hint if it is missing.
