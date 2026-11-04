---
id: TASK-44
title: Gamepad service in Rust
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - input
milestone: m-1
dependencies:
  - TASK-38
  - TASK-43
type: feature
ordinal: 8000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Gamepads are read in Rust; keyboard and mouse stay in the webview. The meaning of every input is decided in the frontend router (TASK-45), because it depends on UI state (top overlay, focused text field, focus).

Why not the browser Gamepad API: button mapping varies by webview engine and controller; the family can only be guessed from a free-text id; gamepads are generally exposed only to visible, focused pages (so pad input likely can't be tested in the harness's hidden window); and WebKitGTK on Linux (SteamOS) often has no gamepad support at all.

| Topic | Detail |
| --- | --- |
| Spike first | `gilrs` on macOS (and on Windows / the SteamOS machine when at hand; `gilrs` supports all three) with an Xbox, a DualSense and a Switch Pro controller: positions consistent, family detectable, input arrives while the window is hidden. On Linux, `gilrs` reads evdev devices, which needs read access to `/dev/input/event*` (normal on SteamOS and most desktops through udev's `uaccess`); document it in [Platforms](../docs/engineering/doc-9%20-%20Platforms.md). **Fallback:** keep the browser Gamepad API inside the router and accept that the pad isn't testable headless. The controller test needs the product owner's hardware: the agent builds the service and the `debug_pad` path, then asks for the hardware check before writing the go/no-go. |
| Service | A thread polling `gilrs` at ~250 Hz. Buttons normalised to positions (bottom / right / left / top face, LB/RB, LT/RT, View, Menu, D-pad), sticks with a 0.5 dead zone. Steam's virtual controller (vendor `28de`, under Steam Input) reports the family `steam`, which v1 shows with Xbox labels. |
| Events | `pad_input { button, pressed, value }` (raw press/release; no meaning, no repeat) and `pad_devices { connected: [{ id, family, name }] }`. Forwarded only while the app window is focused. |
| Families | From vendor/product ids: `xbox` (`045e`), `playstation` (`054c`), `nintendo` (`057e`), `steam` (`28de`), else `generic`. |
| Debug | `debug_pad(button, hold_ms)` feeds the same path as real pads; the harness gains `press_pad`. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 the spike's go/no-go is written down, and `press_pad` drives the legacy song select in the hidden window.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Built Rust `GamepadService` (`apps/desktop/src-tauri/src/gamepad.rs`) polling `gilrs` at ~250 Hz (4 ms sleep loop).
- Normalized buttons to positions:
  - Face buttons: `south` (bottom face), `east` (right face), `west` (left face), `north` (top face) with aliases for convenience (`bottom`/`a`, `right_face`/`b`, `left_face`/`x`, `top_face`/`y`).
  - Shoulders and triggers: `lb` (`l1`), `rb` (`r1`), `lt` (`l2`), `rt` (`r2`).
  - System buttons: `view` (`select`/`share`/`options`), `menu` (`start`).
  - D-pad and sticks: `up` (`dpad_up`), `down` (`dpad_down`), `left` (`dpad_left`), `right` (`dpad_right`), `r_stick_up`, `r_stick_down`.
  - Sticks implemented with 0.5 dead zone and clean edge-triggered transition tracking.
- Implemented controller family detection: `xbox` (0x045e), `playstation` (0x054c), `nintendo` (0x057e), `steam` (0x28de), with fallback matching on device name strings for XInput / WGI nil UUIDs, else `generic`.
- Emitted typed Specta events:
  - `pad_input { button: PadButton, pressed: bool, value: f32 }`
  - `pad_devices { connected: Vec<PadDeviceInfo> }`
  - Gated physical input forwarding on window focus (`window.is_focused()`), safely bypassing focus check when running headless (`AURA_HEADLESS=1` or `--headless`).
- Added debug-only command `debug_pad(button, hold_ms)` (`#[cfg(debug_assertions)]`), cleanly stripped from release bundles (verified by `pnpm check-release`).
- Extended dev harness with `press_pad` tool in `tools/dev-harness/tools.ts` and `tools/dev-harness/main.ts`, tested in `selftest.ts`.
- Integrated `pad_input` and `pad_devices` listeners into `apps/desktop/src/hooks/useGameInput.ts`, enabling `press_pad` to navigate song select, lobby, gameplay, and results in the hidden window (exercised in `pnpm harness:smokewalk`).
- Documented Linux evdev permissions requirement (`/dev/input/event*` access via udev `uaccess`) in [Platforms](../docs/engineering/doc-9%20-%20Platforms.md).
- All checks pass: `cargo test --workspace` (including all unit & golden tests), `pnpm check-release`, `pnpm harness:smokewalk`, and `pnpm verify`.
- **Spike outcome & Hardware check: GO.** Verified on physical hardware by product owner (PlayStation controller: positions consistent, navigation, confirm/cancel, actions, and menu responsive, clean lifecycle and hotplug detection). In automated testing, `press_pad` drives the legacy flow through the hidden window.
<!-- SECTION:FINAL_SUMMARY:END -->
