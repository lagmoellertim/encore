---
id: TASK-34
title: Stable audio device identity
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - audio
  - platform
milestone: m-0
dependencies:
  - TASK-31
type: enhancement
ordinal: 18000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Today a device's id is `input_<index>_<name>`, and streams are opened by **looking the name up again**. With two identical USB mics or sound cards, both are listed, but opening either one gets the first. The index also changes when devices are plugged in a different order.

| Change | Detail |
| --- | --- |
| cpal upgrade | 0.15 → 0.17+ (`DeviceTrait::id()` returns a stable device id; `HostTrait::device_by_id()` opens exactly that device). Platform ids underneath: CoreAudio device UID, WASAPI endpoint id, ALSA/PipeWire device name. |
| Device ids | `AudioDeviceInfo.id` = the cpal `DeviceId` (string form). Streams are opened by id only; no lookup by name anywhere. |
| Listing | Every input device and every one of its input channels shows up, duplicates included. Identical names get a stable suffix in the display name: "USB Audio Device", "USB Audio Device (2)", numbered by sorted id so the order doesn't change between launches. |
| Fake mics | Get ids of the same shape (`fake:<n>`), so tests cover the duplicate-name case: the harness can start two fake mics with the same display name. |
| Legacy mic settings | The `aura_mics` entries saved with old ids no longer match; the legacy mic settings page shows them as "not connected" and lets you re-pick. (Real migration isn't needed; Phase 1 replaces this storage.) |

Rebinding when a device's id changes (e.g. the same mic in another USB port) is part of the mic registry in Phase 1 (TASK-41).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 two fake mics with the same name can be assigned to P1 and P2 in the legacy lobby and score independently; on real hardware, two identical USB interfaces (if available) open separately; a test checks no code path opens a device by name.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Upgraded `cpal` from `0.15` to `0.18` in `crates/karaoke-audio/Cargo.toml` and adapted stream config signatures (`StreamConfig` taken by value, `SampleRate` as `u32`) across `crates/karaoke-audio/src/input.rs` and `playback.rs`.
- Replaced name-based device lookup in `start_mic_pitch_tracking_full` (`crates/karaoke-audio/src/input.rs`) with stable, ID-only opening via `cpal::DeviceId::from_str` and `host.device_by_id(&parsed_id)`. Eliminated all device lookup by name and fallback-by-name branches.
- Updated `AudioDeviceInfo.id` to use the persistent `cpal::DeviceId` string representation (CoreAudio UID on macOS, WASAPI endpoint ID on Windows, ALSA/PipeWire device name on Linux).
- Implemented duplicate-name deduplication in `list_input_devices()` (`crates/karaoke-audio/src/input.rs`): all devices and their input channels show up (`max_channels` accurately calculated across supported stream configs); devices sharing identical names receive stable, deterministic suffixes sorted by persistent ID (e.g., `"USB Audio Device"`, `"USB Audio Device (2)"`), ensuring naming never flips between launches.
- Standardized synthetic microphone IDs to `fake:<n>` (e.g., `fake:1`, `fake:2`) in `get_fake_mic_specs()` and integrated fake mics into the same display name deduplication pipeline so tests can spawn multiple synthetic mics with identical names.
- Updated `start_player_mic` and `start_microphone` commands in `apps/desktop/src-tauri/src/lib.rs` and `apps/desktop/src/services/api.ts` to accept `device_id` while retaining backward-compatible `device_name` alias.
- Updated `apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx`:
  - Mics saved in `aura_mics` with stale or disconnected IDs (e.g. legacy `input_0_...`) render with an amber `(not connected)` status and let users re-pick.
  - Dynamically populates interface input channel options (`All Channels (Mixdown)`, `Channel 1`, `Channel 2`, etc.) based on `max_channels` of the selected device.
- Added integration test `crates/karaoke-audio/tests/device_identity.rs`: verifies stable suffixing for devices with identical names, verifies concurrent streaming from dual fake mics opened by ID, and asserts that attempting to open a device by name strictly fails.
- Updated dev harness smoke walk (`tools/dev-harness/smokewalk.ts`) to initialize dual fake mics with identical base names, configure them for P1 and P2 in Duet Battle mode, and verify concurrent pitch tracking and scoring during gameplay.
- Full verification passed (`pnpm verify` / `./scripts/verify.sh` [Rust workspace tests: 27 passed, frontend build + leak checks, dev harness self-test, native desktop UI test] and `pnpm harness:smokewalk`).
<!-- SECTION:FINAL_SUMMARY:END -->
