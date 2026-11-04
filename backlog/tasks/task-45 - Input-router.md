---
id: TASK-45
title: Input router
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - input
milestone: m-1
dependencies:
  - TASK-44
type: feature
ordinal: 9000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
One place turns raw input into semantic actions.

| Topic | Detail |
| --- | --- |
| Module | `apps/desktop/src/input/`: `InputRouter` (provider), `useAction(action, handler, opts)`, `useInputDevice()` (moved from the design system's `InputDevice.tsx`, same API). |
| Sources | `pad_input` / `pad_devices` events from Rust (TASK-44), one `keydown`/`keyup` listener, mouse movement for device detection. Replaces both `useGameInput`'s gamepad poller and `InputDeviceProvider`'s tracker; the frontend no longer touches the Gamepad API. |
| Actions | `move(dir)`, `confirm`, `back`, `secondary`, `search`, `prev`, `next`, `jumpPrev`, `jumpNext`, `scroll(amount)`, `options`, `menu`, `pause`, as in the map ([Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md)). Buttons are read by standard-mapping position; the confirm/back face follows the `confirm_button` setting and the controller family. |
| Device + family | `useInputDevice()` returns `{ device: 'pad' \| 'key' \| 'mouse', padFamily }`; glyph components use both. |
| Repeat | Held directions repeat after 320 ms, then every 110 ms (today's values); stick dead zone 0.5. |
| Scoping | Handlers register on a **scope stack**: screen scope, overlay scopes pushed on top. Only the top scope receives actions (overlays capture input). |
| Guards | Text field focused → **every key that types or edits text goes to the field**: printable characters (incl. Space, `/`, and the shortcut letters Q/E/F/S/M/P), Backspace/Delete (Backspace is *not* Back there), Left/Right, Home/End. Only Esc, Enter, Up/Down and Tab still route. Never `preventDefault` with Cmd/Ctrl/Alt held, except Cmd/Ctrl+F for search. |
| Sounds | The router triggers UI sounds (`ui_sound`, Rust engine since TASK-35) on move / confirm / back / tab; volume and mute come from Rust settings (TASK-40), not from the frontend. |
| Harness | `press_pad` (via `debug_pad`, TASK-44) and `press` (keys) both go through the router. |
| Text input | Rules for every text field (search, guest names, plugin options later): **physical keyboard** always types straight into the focused field. **Pad:** focusing a field opens the in-app on-screen keyboard (TASK-11); the field shows live results after every character, so 2–4 letters are usually enough. **Platform keyboards** (Steam's floating keyboard on SteamOS) are a later addition and replace the in-app one only where available (see Later in [Roadmap](../docs/product/doc-2%20-%20Roadmap.md)). Search is diacritics-insensitive, so the keyboard needs accents only for names. |
| Legacy | `useGameInput` becomes a thin adapter over the router with its old handler names, so legacy screens keep working; deleted when the last legacy screen goes. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 legacy screens work with pad (via `press_pad`), keyboard and mouse; there is one gamepad poll loop in the app.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Built unified input router architecture in `apps/desktop/src/input/`:
  - `InputRouter` provider (`InputRouter.tsx`) managing input sources (`pad_input` / `pad_devices` from Rust, `keydown` / `keyup`, and mouse pointer events), repeat timer, UI sound triggers, and device tracking.
  - `useAction` and `useActions` hooks (`useAction.ts`) for registering semantic action handlers (`move`, `confirm`, `back`, `secondary`, `search`, `prev`, `next`, `jumpPrev`, `jumpNext`, `scroll`, `options`, `menu`, `pause`).
  - Scope stack (`useScope.tsx`, `useScope`, `<ScopeProvider>`) ensuring only the top scope receives actions (overlays capture input and prevent background execution). Scopes added to `QuickJumpOverlay` (`quick-jump`) and `ConsoleSettingsDeck` (`settings`).
  - `useInputDevice` and `useDevice` (`useInputDevice.ts`) moved from design system to input router, returning `{ device, padFamily, gamepadConnected }`.
- Controller handling & confirm button:
  - Standard button position mapping (`confirm`, `back`, `secondary`, `search`, shoulders, triggers, system buttons).
  - Confirm / back swapping based on `confirm_button` setting (`auto` / `bottom` / `right`) and active controller family (Nintendo defaults to right face A confirm, bottom face B back; others default to bottom face confirm).
- Repeat timing:
  - Held directions repeat after 320 ms initial delay, then every 110 ms.
- Text field guards:
  - When an `<input>`, `<textarea>`, or contentEditable element is focused: printable characters, Backspace, Delete, Left, Right, Home, and End pass directly to the field without interception.
  - Esc blurs and triggers `back`, Enter triggers `confirm`, Up/Down trigger navigation, and Tab navigates focus.
  - Modifier guard: never `preventDefault()` when Cmd/Ctrl/Alt is held, except Cmd/Ctrl+F for search.
- UI sounds:
  - Router triggers `uiSound` via the Rust engine (`navigate`, `confirm`, `cancel`, `tab`), with browser audio fallback for non-Tauri dev mode.
- Completely removed frontend Gamepad API usage:
  - Deleted direct `navigator.getGamepads()` polling and `window.addEventListener('gamepadconnected')` from `useGameInput.ts`.
  - Replaced `useGameInput.ts` with a thin (~60 lines) adapter over `useActions` / `useInputDevice`, preserving full backward compatibility for all legacy screens.
  - Removed "Known gap" note from [UI/UX Guidelines](../docs/design/doc-5%20-%20UI-UX-Guidelines.md) §4.
- Verification:
  - Targeted test suite (`tools/dev-harness/test-input-router.ts`) verifying keyboard and gamepad navigation, text field typing guard, and scope stack isolation.
  - Dev harness smokewalk and selftest pass cleanly.
  - `pnpm verify` and `pnpm check-release` passed with 0 errors.
<!-- SECTION:FINAL_SUMMARY:END -->
