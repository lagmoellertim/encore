---
type: C4 Component
title: Audio client
status: stable
groma:
  id: audio-client
  parent: game-ui
  code:
    - scanner: typescript
      file: apps/desktop/src/audio/gameAudio.ts
      symbol: gameSound
    - scanner: typescript
      file: apps/desktop/src/hooks/useAudioPreview.ts
  group: Native access
description: Requests UI sounds and song previews.
---

Dispatches UI sound effects and song previews to the native audio engine. No sound is generated in the webview.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/audio/gameAudio.ts](../../../../../../apps/desktop/src/audio/gameAudio.ts) | [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | Requests UI sounds | TypeScript call |
| [apps/desktop/src/hooks/useAudioPreview.ts](../../../../../../apps/desktop/src/hooks/useAudioPreview.ts) | [apps/desktop/src/services/api.ts](../../../../../../apps/desktop/src/services/api.ts) | Requests song previews | TypeScript call |
