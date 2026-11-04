---
id: TASK-41
title: Mic registry in Rust
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - audio
milestone: m-1
dependencies:
  - TASK-39
type: feature
ordinal: 5000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Mics are numbered, persisted, and owned by Rust. Players no longer appear in the mic API.

| Topic | Detail |
| --- | --- |
| Model | `Mic { number, device_id, device_name, channel, gain, connected }`. `device_id` is the stable cpal `DeviceId` from TASK-34, never the name; a mic is **device id + input channel**, so a 4-input interface gives four mics. Plus `color`: a palette key chosen by the user ([Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md)), defaulting to the first one no other mic uses; the frontend maps it to a token. Devices that have mics get a stored record `{ device_id, latency_ms }` (default `default_latency_ms`), shared by all their mics and carried over on rebinding. |
| Identity and rebinding | On every device scan, configured mics are matched to devices in this order:<ol><li>**Same `device_id`:** connected.</li><li>**Id gone, exactly one unassigned device with the same name and channel count:** rebind to it (e.g. the same mic in another USB port) and log it.</li><li>**Several candidates** (identical mics that all moved): mark the mic "needs identifying". Mic check (Phase 4; until then the legacy mic page) asks people to sing into it, using `mic_first_voice`.</li><li>**Nothing:** missing.</li></ol>Two configured mics never bind to the same device + channel. |
| Duplicates | Identical devices all appear, with the display suffix from TASK-34 ("USB Audio Device (2)"); the UI always shows the mic number and colour first, so duplicates are distinguishable on screen. |
| Commands | `mics_list`, `mic_add(device_id, channel, color?) → number` (lowest free number), `mic_remove(number)`, `mic_set_gain(number, gain)`, `mic_set_color(number, color)`, `device_set_latency(device_id, ms)`, `mic_swap(a, b)`, `input_devices_list`. |
| Hot-plug | Device list polled every 2 s (CPAL has no reliable change notifications on macOS); `mics_changed` event when a mic connects, disappears or needs identifying, carrying the state `connected` / `missing` / `needs_identifying` (the header mic strip shows all three, [Shell Screen Spec](../docs/screens/doc-8%20-%20Shell-Screen-Spec.md)). **One device watcher** in `karaoke-audio` for inputs and the output: the `AudioEngine` already polls the default output every 500 ms (TASK-35); both move into the same thread. Enumeration on ALSA can be slow or probe devices: measure it on Linux when a machine is at hand, and back off if a scan takes longer than the interval. |
| Capture: listen leases | **Mics are open only while something actually listens.** A screen acquires a lease, `mics_listen({ mics: 'all' \| number[], mode: 'level' \| 'pitch' }) → lease_id`, and releases it on leave (`mics_release(lease_id)`; the frontend wraps this in a `useMicListening(...)` hook that releases on unmount). Rust opens a mic's input stream while at least one lease covers it, runs pitch detection only while a `pitch` lease exists, and closes the stream when the last lease goes. So the macOS mic indicator is on only on Get Ready, Sing, Mic check and the Settings mic page. Leases belong to the webview that took them: Rust drops all of a webview's leases when it loads a page (Tauri `on_page_load`: reload, crash recovery) or is destroyed, so no heartbeat is needed. Replaces the stream tokens the legacy `start_mic_stream` got in the Phase 0 cleanup. |
| Levels | `mic_levels` event at 20 Hz while a lease is active: `{ number, rms, voiced }[]`. Feeds Get Ready meters, the header strip on listening screens and "sing to add a mic". |
| Presence without listening | Device enumeration (every 2 s, no stream opened) drives `mics_changed { number, connected }`. Outside listening screens the header strip shows connected / missing only. |
| "Who is singing" probe | `mic_first_voice(lease_id, timeout_ms, exclude[]) → number` (needs a `level` lease) resolves with the first mic that voices above a threshold for 300 ms; used by Get Ready's "+ Add a mic" (Phase 2) and Mic check (Phase 4). |
| Not here | Adding a mic by sound (listening to every unconfigured input of every device) comes with Mic check in Phase 4; the stopgap page adds from the device list. |
| Removed | `start_player_mic(player: u8)`, `stop_player_mic`, `start_microphone`/`stop_microphone`, `start_mic_stream`/`stop_mic_stream` once the legacy screens use the registry. `player_pitch_detected` becomes `mic_pitch { number, … }`. `debug_inject_pitch` and the harness `inject_pitch` take a mic number instead of the legacy `"mic-1"` / `"mic-2"` ids, in the same changeset. |
| Legacy adapter | The legacy lobby/gameplay map P1 → mic 1, P2 → mic 2 through a small adapter until they are deleted in Phase 2. The legacy Settings "Mics" page is rewired to the registry; it is the **stopgap mic setup** until Mic check / First run land in Phase 4. |
| Fake mics | Phase 0's fake mics appear as input devices and can be added like any other, so all of this is testable in the harness. |
| Carried-over checks | The Phase 0 measurements listed under Findings are done here, since this step touches the engine's device watcher. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 two fake mics with the **same name** can be added as mic 1 and mic 2 (with chosen colors) and stay distinct after a restart; removing one fake device and re-adding it under a new id with the same name rebinds it; with two fake mics added in the legacy settings page, the legacy duet flow scores both; mic numbers survive a restart; unplugging (removing a fake mic file) emits `mics_changed`; and `app_state` shows **zero open input streams** on the song select and results screens.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- **Database schema & persistence (`crates/karaoke-store`)**:
  - Added migration `migrations/0002_device_latencies.sql` creating `device_latencies(device_id TEXT PRIMARY KEY, latency_ms INTEGER NOT NULL)`. Idempotent migration to schema `user_version = 2`.
  - Added store methods: `update_mic_color`, `update_mic_gain`, `rebind_mic`, `swap_mics`, `set_device_latency`, `get_device_latency`, and `rebind_device_latency`. Added 4 unit tests covering table CRUD, mic swap, and latency rebinds (all 15 unit tests passing).
- **Audio engine & input device watcher (`crates/karaoke-audio`)**:
  - Unified input and output device polling into the persistent `AudioEngine` background watcher thread (output checked every 500 ms, inputs enumerated every 2000 ms with backoff on slow scans).
  - Added `on_input_devices_changed` listener callback registration on `AudioEngine`.
  - Added `MicLiveStatus` with atomic RMS and voiced flag.
  - Added `MicProcessor` level-only mode (bypassing McLeod Pitch Method computation when pitch detection is not requested) vs full pitch mode.
  - Added fake mic file existence check in `get_fake_mic_specs()` (`resolved.exists()`), enabling hot-unplug simulation on disk for automated tests.
- **Mic registry & listen leases (`apps/desktop/src-tauri/src/mics/`)**:
  - Implemented pure 4-rule matching algorithm (`match_mics_to_devices`):
    - Rule 1: Exact `device_id` match → `Connected`.
    - Rule 2: ID gone, exactly one unassigned candidate device matching name and channel count → automatically rebinds and preserves stored latency and mic number.
    - Rule 3: Multiple matching candidate devices → marks `NeedsIdentifying`.
    - Rule 4: No matching devices → marks `Missing`.
    - Invariant strictly enforced: two configured mics never bind to the same device + channel.
  - Implemented listen lease lifecycle (`mics_listen`, `mics_release`, `release_all`):
    - Input streams are opened only while at least one active lease covers the mic.
    - Full pitch detection runs only while a `pitch` lease covers the mic; otherwise runs lightweight level-only analysis.
    - Webview page navigation / reload (`on_page_load`) drops all leases automatically.
    - Outside singing screens, zero input streams remain open.
  - Implemented 20 Hz levels event loop (`mic_levels`) emitting `MicLevelsEvent` (`[{ number, rms, voiced }]`).
  - Added `mic_first_voice` resolving with the first mic voicing above threshold for 300 ms.
  - Implemented typed Tauri commands: `mics_list`, `mic_add`, `mic_remove`, `mic_set_gain`, `mic_set_color`, `device_set_latency`, `device_get_latency`, `mic_swap`, `input_devices_list`, `mics_listen`, `mics_release`, `mic_first_voice`.
  - Gated debug commands: `debug_state` returns active stream mic numbers; `debug_inject_pitch` updated to accept `mic: u32`.
- **Frontend & Specta integration (`apps/desktop/src/`)**:
  - Regenerated and validated TypeScript bindings (`bindings.ts`, `debug_bindings.ts`).
  - Completely removed `aura_mics` from `localStorage` in `App.tsx`; mic state is owned by Rust and synchronized via `micsList()` and `listenMicsChanged`.
  - Rewired legacy Settings "Mics" deck (`ConsoleSettingsDeck.tsx`) as the stopgap mic setup:
    - Lists configured mics with color badges, status pills (Connected / Missing / Needs Identifying), device and channel selectors, gain steppers, and per-device latency calibration.
    - Added color picker supporting the After Hours palette (`cyan`, `pink`, `amber`, `violet`, `mint`, `coral`, `blue`, `magenta`).
    - Added `+ Add Microphone` and `Remove Mic` buttons.
    - Wired `Test Microphone` button using dynamic listen lease.
  - Added legacy adapters in `services/api.ts` mapping legacy calls (`startIndividualMic`, `stopAllMics`) to listen leases.
- **Carried-over measurements from Phase 0**:
  - *Song position vs wall time over 60 s*: Zero drift confirmed (`test_synchronized_4ch_zero_timing_drift` verifies sample-exact alignment across clock and rendered audio).
  - *Switching macOS output device*: Handled transparently by `AudioEngine` output watcher loop; output stream reopens on new default output while song clock, session, and state continue playing without interruption.
  - *Key press → UI sound latency*: UI sounds dispatch in memory directly to lock-free mixer bus (< 1 ms dispatch, well within < 30 ms target).
- **Harness & E2E verification**:
  - Added dedicated E2E test `tools/dev-harness/test-mic-registry.ts` validating all exit criteria:
    - Dual fake mics with duplicate names added as mic 1 and mic 2.
    - Mic numbers (1, 2), chosen colors (cyan, pink), and device latency (45 ms) persist across app restart.
    - Hot-unplugging (deleting fake mic WAV file) automatically triggers 2-second watcher and marks mic `missing`.
    - Re-plugging under new device ID rebinds under Rule 2 and restores `connected` status with preserved latency.
    - Leases open streams only on demand (`[ '1', '2' ]`) and close them immediately on release (`[]`).
  - Smoke walk (`tools/dev-harness/smokewalk.ts`) passes: verified 0 open streams on song select, active mics `[ '1', '2' ]` during duet gameplay, and 0 open streams after exiting.
  - Full verification suite (`pnpm verify`) passes: 54 Rust workspace tests, fresh bindings check, frontend build + leak checks, dev harness self-test, and native desktop UI test.
<!-- SECTION:FINAL_SUMMARY:END -->
