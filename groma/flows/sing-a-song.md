---
type: Groma Flow
title: Sing a song
groma:
  id: sing-a-song
---

The Sing screen starts playback and a sing session. Each pitch reading then travels from the mic through detection and the pipeline, and returns to the screen as a sing frame timed against the song clock.

## Steps

| From | To | Action |
| --- | --- | --- |
| [Singers](../actors/singers.md) | [Sing screen](../systems/aurakaraoke/containers/game-ui/components/sing-screen.md) | Start the song and follow the highway |
| [Sing screen](../systems/aurakaraoke/containers/game-ui/components/sing-screen.md) | [IPC client](../systems/aurakaraoke/containers/game-ui/components/ipc-client.md) | Start playback and the sing session |
| [IPC client](../systems/aurakaraoke/containers/game-ui/components/ipc-client.md) | [IPC commands](../systems/aurakaraoke/containers/native-app/components/ipc-commands.md) | Invoke the native commands |
| [IPC commands](../systems/aurakaraoke/containers/native-app/components/ipc-commands.md) | [Media playback](../systems/aurakaraoke/containers/native-app/components/media-playback.md) | Open the song audio |
| [Media playback](../systems/aurakaraoke/containers/native-app/components/media-playback.md) | [Audio engine](../systems/aurakaraoke/containers/native-app/components/audio-engine.md) | Attach the song for output |
| [Media playback](../systems/aurakaraoke/containers/native-app/components/media-playback.md) | [Video stream](../systems/aurakaraoke/containers/native-app/components/video-stream.md) | Start the music video, if any |
| [Video stream](../systems/aurakaraoke/containers/native-app/components/video-stream.md) | [FFmpeg](../externals/ffmpeg.md) | Decode video frames |
| [Sing screen](../systems/aurakaraoke/containers/game-ui/components/sing-screen.md) | [Video canvas](../systems/aurakaraoke/containers/game-ui/components/video-canvas.md) | Show the music video |
| [Video canvas](../systems/aurakaraoke/containers/game-ui/components/video-canvas.md) | [Video stream](../systems/aurakaraoke/containers/native-app/components/video-stream.md) | Receive video frames |
| [IPC commands](../systems/aurakaraoke/containers/native-app/components/ipc-commands.md) | [Sing session](../systems/aurakaraoke/containers/native-app/components/sing-session.md) | Create one pipeline per mic |
| [IPC commands](../systems/aurakaraoke/containers/native-app/components/ipc-commands.md) | [Mic registry](../systems/aurakaraoke/containers/native-app/components/mic-registry.md) | Route mic pitch to the session |
| [Singers](../actors/singers.md) | [Audio devices](../externals/audio-devices.md) | Sing into a mic |
| [Mic registry](../systems/aurakaraoke/containers/native-app/components/mic-registry.md) | [Mic capture](../systems/aurakaraoke/containers/native-app/components/mic-capture.md) | Keep the mic stream open |
| [Mic capture](../systems/aurakaraoke/containers/native-app/components/mic-capture.md) | [Audio devices](../externals/audio-devices.md) | Capture microphone audio |
| [Mic capture](../systems/aurakaraoke/containers/native-app/components/mic-capture.md) | [Pitch detector](../systems/aurakaraoke/containers/native-app/components/pitch-detector.md) | Detect the sung pitch |
| [Mic registry](../systems/aurakaraoke/containers/native-app/components/mic-registry.md) | [Sing session](../systems/aurakaraoke/containers/native-app/components/sing-session.md) | Deliver the pitch reading |
| [Sing session](../systems/aurakaraoke/containers/native-app/components/sing-session.md) | [Audio engine](../systems/aurakaraoke/containers/native-app/components/audio-engine.md) | Read the song position |
| [Sing session](../systems/aurakaraoke/containers/native-app/components/sing-session.md) | [Pitch pipeline](../systems/aurakaraoke/containers/native-app/components/pitch-pipeline.md) | Judge the pitch against the active note |
| [Sing session](../systems/aurakaraoke/containers/native-app/components/sing-session.md) | [IPC client](../systems/aurakaraoke/containers/game-ui/components/ipc-client.md) | Emit a sing frame |
| [IPC client](../systems/aurakaraoke/containers/game-ui/components/ipc-client.md) | [Sing screen](../systems/aurakaraoke/containers/game-ui/components/sing-screen.md) | Update the cursor and score |
