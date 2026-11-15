---
type: Groma Flow
title: Add a song folder
groma:
  id: add-a-song-folder
---

Adding a folder triggers a rescan: song files are found and parsed, matched against existing songs, and written to the library as one batch while the UI shows progress.

## Steps

| From | To | Action |
| --- | --- | --- |
| [Singers](../actors/singers.md) | [Settings](../systems/encore/containers/game-ui/components/settings-screen.md) | Choose a folder |
| [Settings](../systems/encore/containers/game-ui/components/settings-screen.md) | [IPC client](../systems/encore/containers/game-ui/components/ipc-client.md) | Add the library folder |
| [IPC client](../systems/encore/containers/game-ui/components/ipc-client.md) | [IPC commands](../systems/encore/containers/native-app/components/ipc-commands.md) | Invoke the folder command |
| [IPC commands](../systems/encore/containers/native-app/components/ipc-commands.md) | [Library rescan](../systems/encore/containers/native-app/components/library-rescan.md) | Scan and reconcile songs |
| [Library rescan](../systems/encore/containers/native-app/components/library-rescan.md) | [Song folders](../externals/song-folders.md) | Walk song files |
| [Library rescan](../systems/encore/containers/native-app/components/library-rescan.md) | [UltraStar format](../systems/encore/containers/native-app/components/ultrastar-format.md) | Parse each song file |
| [Library rescan](../systems/encore/containers/native-app/components/library-rescan.md) | [Library store](../systems/encore/containers/native-app/components/store.md) | Apply the rescan batch |
| [IPC commands](../systems/encore/containers/native-app/components/ipc-commands.md) | [App shell](../systems/encore/containers/game-ui/components/app-shell.md) | Report scan progress |
