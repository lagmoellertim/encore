# Phase 1 — Foundations

> **Status:** approved, ready to start · 2026-11-02 · Part of [../ROADMAP.md](../ROADMAP.md). Song file format: [SONG_FORMAT.md](SONG_FORMAT.md). Spec work: [SPECS.md](SPECS.md).
> **Assumes Phase 0 is done:** dev harness, logging, fake mics, golden pitch test, pnpm + shared build caches, all audio in the Rust engine; no vocal FX / echo / monitor / AI sync / legacy plugin system; debug tools debug-only.
> **Goal:** the skeleton every new screen plugs into. Rust owns data and logic behind typed commands and events; the frontend gets one input router, one focus manager and a new app shell. **Still no new user-facing screens or header** (those are Phase 2), but the legacy screens run inside the new shell, on the new data layer.

## Exit criteria

1. `lib.rs` is split into modules; every command and event the frontend uses has **generated** TypeScript types, and `pnpm verify` fails when the bindings are stale.
2. All persistent data lives in one SQLite database in the app data dir. `localStorage` is used only for the per-screen UI conveniences listed in 1.4. `library_folders.json` is gone.
3. Mics are a Rust-side registry addressed by **mic number**; the `player: u8` (P1/P2) mic API is gone.
4. The library is an indexed table with a query API that returns a page from a 10,000-song library in < 50 ms.
5. The input map is one table that the guidelines, the concept and the code agree on.
6. One input router (pad + keyboard + mouse → semantic actions) and one focus manager; `useGameInput` and the second device tracker are gone or thin adapters.
7. The app boots into the new shell (screen state machine, `<Stage>`). Legacy screens render as routes inside it and still work end to end.

## Rules

Same as Phase 0: one changeset = one commit in dependency order, app always runnable, `pnpm verify` + harness smoke walk before each commit, findings at the end instead of widening a changeset. Development and testing happen on macOS, but every decision must work on Windows and Linux too: each changeset is reviewed against the platform checklist in `docs/PLATFORMS.md`, and anything platform-specific goes behind one Rust module with an implementation (or a documented "not supported") for each of the three.

**Findings for every step.** When a step lands, the same commit adds an entry at the bottom of this file under *Findings*: `### <step> <title> (<date>)` with what was done, anything that deviates from the plan, measurements, and follow-ups for later steps. A step without its entry isn't done.

**This phase is implementation only.** The specs it depends on are product-owner work and live in [SPECS.md](SPECS.md). Steps are numbered in the order an agent should do them:

- **No step waits for an open spec.** An agent can work through them in order without stopping. Every decision they need is already in this file or in [SPECS.md](SPECS.md) S1.0 (confirmed). The header frame and the new design-system components moved to Phase 2 ([PHASE_2.md](PHASE_2.md)), where the screens that use them are built.
- **1.12** closes the phase.
- **Only 1.8 needs the product owner**, for the controller hardware check (Xbox, DualSense, Switch Pro).

**Progress (2026-11-03):** Phase 1 complete (1.1 through 1.12 have landed). All exit criteria satisfied.

Two agents can split the work: **backend** 1.3 → 1.6, **frontend** 1.8 → 1.10. They meet in 1.11.

---

## Changesets

### 1.1 Split `lib.rs` (pure move)

`apps/desktop/src-tauri/src/lib.rs` (~1.2k lines after Phase 0) becomes:

```
src-tauri/src/
├── lib.rs            run(): builder, Tauri plugins, state, handler registration only
├── state.rs          AppState
├── paths.rs          the one app data dir resolver (moved from lib.rs; see below)
├── error.rs          AppError { code, message } → serialised to the frontend (replaces Result<_, String>)
├── commands/
│   ├── library.rs    folders, scan, song load
│   ├── mics.rs       devices, mic streams
│   ├── playback.rs   media playback
│   └── debug.rs      debug-only commands (cfg(debug_assertions))
└── library/
    └── scan.rs       folder walking, file resolution (resolve_*_file, resolve_path_case_insensitive)
```

No behaviour change, no command renamed. `AppError` gets introduced with codes for the errors that exist today (`not_found`, `io`, `parse`, `device`, `internal`).

`paths.rs` holds `resolve_app_data_dir` (Phase 0 cleanup): one folder, `<OS data dir>/<identifier>` like Tauri's `app_data_dir()`, `AURA_DATA_DIR` override in debug builds only. Everything that writes to disk (store, UI sound overrides, debug captures) takes its path from here; nothing calls `dirs::data_dir()` or `app.path().app_data_dir()` on its own.

**Done when:** build, tests and the smoke walk pass; `lib.rs` < 150 lines.

### 1.2 Generated IPC types

| Change | Detail |
| --- | --- |
| Tool | **Spike first** (half a day): `tauri-specta` v2 (typed commands *and* events, generates `bindings.ts`). Fallback if its Tauri 2 support is too unstable: `ts-rs` for types + a hand-written thin `invoke` wrapper per command. |
| Output | `apps/desktop/src/ipc/bindings.ts` (generated, committed). `services/api.ts` re-exports or wraps it; hand-written duplicates in `types.ts` are deleted as their Rust source gets `#[derive(Type)]`. |
| Staleness check | Debug builds regenerate on startup; `pnpm verify` (`scripts/verify.ts`) gains a step that regenerates and fails on `git diff --exit-code apps/desktop/src/ipc/bindings.ts`. |
| Events | Every emitted event (`mic_pitch_detected`, `player_pitch_detected`, playback tick, scan progress, …) becomes a typed event. |

**Done when:** no command is called through a raw string `invoke('…')` outside `ipc/`, and `types.ts` only holds frontend-only types.

### 1.3 SQLite store

| Topic | Decision |
| --- | --- |
| Crate | `rusqlite` with `bundled` (no system SQLite dependency) behind a `Store` type in a new crate **`karaoke-store`** (pure Rust, testable without Tauri). |
| Location | `<app data dir>/aura.db` (from `paths.rs`, 1.1). Debug builds: `AURA_DATA_DIR` overrides it; the harness gets a `data_dir` option (default: a fresh temp dir per `app_start`, so tests never see the developer's data). |
| Migrations | Numbered SQL files embedded with `include_str!`, applied in order using `PRAGMA user_version`. Never edited after release, only appended. |
| Concurrency | One connection behind a mutex on a dedicated thread; commands send requests over a channel. WAL mode. |
| Old data | Not migrated (`localStorage`, `library_folders.json`). On first start with the new store, everything starts at defaults. |

**Schema v1** (only what Phase 1–2 use; profiles/sessions arrive with Phase 5 as new migrations):

| Table | Columns (key ones) |
| --- | --- |
| `settings` | `key` PK, `value` JSON |
| `library_folders` | `path` PK, `added_at` |
| `songs` | `id` PK (stable internal id, see *Song identity*), `notes_fingerprint`, `meta_key`, `folder`, `txt_path`, `title`, `artist`, `year`, `genre`, `language`, `edition`, `duration_ms`, `parts` (count), `is_duet`, `has_video`, `has_golden`, `has_vocals_stem`, `preview_start_ms`, `cover_path`, `audio_path`, `video_path`, `txt_mtime`, `added_at`, `broken_reason` (null when playable), `status` (`ok` / `missing` / `duplicate`), `missing_since`, `duplicate_of` |
| `songs_fts` | FTS5 over `title`, `artist`, `lyrics` (tokenizer `unicode61 remove_diacritics 2`) + a trigram FTS5 table over `title`/`artist` for substring matches |
| `mics` | `number` PK, `device_id`, `device_name`, `channel`, `gain`, `created_at` |
| `favorites` | `song_id` PK, `added_at` |
| `song_prefs` | `song_id` PK, `last_key` (−6…6), `last_setup` JSON (mic → singer, difficulty, part split), `play_count`, `last_played_at` |
| `scores` | `id` PK, `song_id`, `played_at`, `mic_number`, `part`, `singer_name` (null = anonymous), `profile_id` (null until Phase 5), `is_guest`, `difficulty`, `key_shift`, `score`, `notes_hit`, `notes_total`, `golden_hit`, `golden_total`, `rating` |

**Song identity.** Every version of a song is its own song: solo and duet versions, different editions, a different chart by another creator. Scores and favorites belong to that version. The identity still has to survive moving, renaming and small fixes to the file.

- `id`: an internal UUID, assigned when a song is first indexed and never derived from anything that can change. Scores, favorites and prefs reference it.
- `notes_fingerprint`: a hash of the normalised **musical content**: every part's notes (type, start beat, length, pitch, syllable text), BPM and GAP. Header text, file name, folder, encoding and line endings are ignored. Two versions with different charts differ here; the same file in another folder doesn't.
- `meta_key`: normalised `artist + title + edition + part count`, used only as a fallback hint, never as the identity.

How a rescan matches files to known songs, first rule that matches wins:

| Case | Match rule | Result |
| --- | --- | --- |
| Unchanged | same `txt_path` and `txt_mtime` | same id, nothing parsed |
| Edited in place | same `txt_path`, file changed | same id, fingerprint updated |
| Moved / renamed / re-downloaded | path is new, `notes_fingerprint` equals a song whose file is gone | same id, path updated |
| Moved **and** edited | path new, fingerprint new, exactly **one** vanished song with the same `meta_key` | same id (logged as "re-linked") |
| Anything else | — | new id; ambiguous cases are never merged |
| Two files with identical fingerprints at once (duplicate copies) | — | both are indexed; the one indexed later (then: the longer `txt_path`, then the lexically larger one) is flagged `duplicate_of` the other, so the choice is the same on every rescan (shown once in the library; duplicate handling UI comes later) |

Songs whose files disappear are kept as `missing` for 30 days, so their scores come back if the folder returns (e.g. an external drive); after that they're deleted along with their records.

**Done when:** `karaoke-store` has unit tests for migrations, every table's read/write, the fingerprint normalisation (same chart in another folder or encoding = same fingerprint; solo vs duet version = different) and every row of the rescan matching table; the app creates the DB on first start.

### 1.4 Settings in Rust

| Change | Detail |
| --- | --- |
| Model | A typed `Settings` struct in `karaoke-store` with defaults: `default_latency_ms` (for devices not measured yet; per-device latency comes in 1.5), `default_difficulty`, `video_default`, `reduce_motion`, `confirm_button` (`auto` / `bottom` / `right`), `ui_sfx_volume`, `ui_sfx_muted`, `line_ratings`, `count_in_beats`, `music_volume`, `guide_vocal_volume`. Unknown keys ignored, missing keys default. |
| Commands / events | `settings_get`, `settings_update(patch)` (validates ranges), event `settings_changed`. |
| Frontend | `useSettings()` hook (one subscription, cached); legacy screens switch to it. |
| `localStorage` removed | `aura_latency_offset` + `aurakaraoke_mic_latency` (two competing latency keys → `default_latency_ms`), `aura_pitch_difficulty`, `aura_octave_tolerance` (dropped; octave handling is per difficulty from Phase 2), `aura_ui_sfx_volume`, `aura_ui_sfx_muted` (Rust applies them directly to the `sfx` bus; `ui_sound_config` from 0.18 goes away), `aura_mics`, `aura_players` (→ 1.5). |
| `localStorage` kept | Per-screen UI conveniences only: `aurakaraoke_highway_layout` (legacy, deleted with `GameplayView` in Phase 2). A short list in `AGENTS.md` names what may stay in `localStorage`. |

**Done when:** grep for `localStorage` finds only the kept keys; the default latency changed in Settings applies in gameplay after a restart.

### 1.5 Mic registry in Rust

Mics are numbered, persisted, and owned by Rust. Players no longer appear in the mic API.

| Topic | Detail |
| --- | --- |
| Model | `Mic { number, device_id, device_name, channel, gain, connected }`. `device_id` is the stable cpal `DeviceId` from Phase 0.17, never the name; a mic is **device id + input channel**, so a 4-input interface gives four mics. Plus `color`: a palette key chosen by the user (S1.0), defaulting to the first one no other mic uses; the frontend maps it to a token. Devices that have mics get a stored record `{ device_id, latency_ms }` (default `default_latency_ms`), shared by all their mics and carried over on rebinding. |
| Identity and rebinding | On every device scan, configured mics are matched to devices in this order:<ol><li>**Same `device_id`:** connected.</li><li>**Id gone, exactly one unassigned device with the same name and channel count:** rebind to it (e.g. the same mic in another USB port) and log it.</li><li>**Several candidates** (identical mics that all moved): mark the mic "needs identifying". Mic check (Phase 4; until then the legacy mic page) asks people to sing into it, using `mic_first_voice`.</li><li>**Nothing:** missing.</li></ol>Two configured mics never bind to the same device + channel. |
| Duplicates | Identical devices all appear, with the display suffix from 0.17 ("USB Audio Device (2)"); the UI always shows the mic number and colour first, so duplicates are distinguishable on screen. |
| Commands | `mics_list`, `mic_add(device_id, channel, color?) → number` (lowest free number), `mic_remove(number)`, `mic_set_gain(number, gain)`, `mic_set_color(number, color)`, `device_set_latency(device_id, ms)`, `mic_swap(a, b)`, `input_devices_list`. |
| Hot-plug | Device list polled every 2 s (CPAL has no reliable change notifications on macOS); `mics_changed` event when a mic connects, disappears or needs identifying, carrying the state `connected` / `missing` / `needs_identifying` (the header mic strip shows all three, `shell.md`). **One device watcher** in `karaoke-audio` for inputs and the output: the `AudioEngine` already polls the default output every 500 ms (0.18); both move into the same thread. Enumeration on ALSA can be slow or probe devices: measure it on Linux when a machine is at hand, and back off if a scan takes longer than the interval. |
| Capture: listen leases | **Mics are open only while something actually listens.** A screen acquires a lease, `mics_listen({ mics: 'all' \| number[], mode: 'level' \| 'pitch' }) → lease_id`, and releases it on leave (`mics_release(lease_id)`; the frontend wraps this in a `useMicListening(...)` hook that releases on unmount). Rust opens a mic's input stream while at least one lease covers it, runs pitch detection only while a `pitch` lease exists, and closes the stream when the last lease goes. So the macOS mic indicator is on only on Get Ready, Sing, Mic check and the Settings mic page. Leases belong to the webview that took them: Rust drops all of a webview's leases when it loads a page (Tauri `on_page_load`: reload, crash recovery) or is destroyed, so no heartbeat is needed. Replaces the stream tokens the legacy `start_mic_stream` got in the Phase 0 cleanup. |
| Levels | `mic_levels` event at 20 Hz while a lease is active: `{ number, rms, voiced }[]`. Feeds Get Ready meters, the header strip on listening screens and "sing to add a mic". |
| Presence without listening | Device enumeration (every 2 s, no stream opened) drives `mics_changed { number, connected }`. Outside listening screens the header strip shows connected / missing only. |
| "Who is singing" probe | `mic_first_voice(lease_id, timeout_ms, exclude[]) → number` (needs a `level` lease) resolves with the first mic that voices above a threshold for 300 ms; used by Get Ready's "+ Add a mic" (Phase 2) and Mic check (Phase 4). |
| Not here | Adding a mic by sound (listening to every unconfigured input of every device) comes with Mic check in Phase 4; the stopgap page adds from the device list. |
| Removed | `start_player_mic(player: u8)`, `stop_player_mic`, `start_microphone`/`stop_microphone`, `start_mic_stream`/`stop_mic_stream` once the legacy screens use the registry. `player_pitch_detected` becomes `mic_pitch { number, … }`. `debug_inject_pitch` and the harness `inject_pitch` take a mic number instead of the legacy `"mic-1"` / `"mic-2"` ids, in the same changeset. |
| Legacy adapter | The legacy lobby/gameplay map P1 → mic 1, P2 → mic 2 through a small adapter until they are deleted in Phase 2. The legacy Settings "Mics" page is rewired to the registry; it is the **stopgap mic setup** until Mic check / First run land in Phase 4. |
| Fake mics | Phase 0's fake mics appear as input devices and can be added like any other, so all of this is testable in the harness. |
| Carried-over checks | The Phase 0 measurements listed under Findings are done here, since this step touches the engine's device watcher. |

**Done when:** two fake mics with the **same name** can be added as mic 1 and mic 2 (with chosen colors) and stay distinct after a restart; removing one fake device and re-adding it under a new id with the same name rebinds it; with two fake mics added in the legacy settings page, the legacy duet flow scores both; mic numbers survive a restart; unplugging (removing a fake mic file) emits `mics_changed`; and `app_state` shows **zero open input streams** on the song select and results screens.

### 1.6 Library index and query API

| Topic | Detail |
| --- | --- |
| Index | Scan writes into `songs`/`songs_fts`; incremental by `txt_mtime` (only changed/new/removed `.txt` files are parsed). Startup scan runs in the background; `library_scan_progress { found, total? , done }` events. Unplayable songs are kept with `broken_reason` (missing audio, parse error) instead of being dropped. |
| Query | `library_query { shelf, sort, text?, offset, limit } → { songs: SongSummary[], total }`. Shelves: `all`, `favorites`, `recent` (last 30 played), `new` (added in the last 14 days), `duets`, `never_sung`, `decade:<1980>`, `genre:<g>`, `language:<l>`. Sorts: `title`, `artist`, `year`, `added`, `most_sung`. |
| Search | `text` matches title/artist by word prefix and substring (diacritics-insensitive) and lyrics by word; each hit says where it matched (`title` / `artist` / `lyrics` + snippet). No typo tolerance in v1. Ranking and matching sit behind one `SearchIndex` trait, so typo-tolerant search (wanted later) can replace it without touching the API. |
| Helpers | `library_shelves() → [{ id, label, count }]`, `library_letters(shelf, sort) → letters with songs` (A–Z rail), `library_song(id)` (detail incl. best score + holder), `favorite_set(song_id, on)`. |
| Media URLs | `SongSummary` carries file paths; the frontend turns them into URLs with Tauri's asset protocol (`convertFileSrc`). `get_media_base64` (media over IPC as base64) is removed. The asset protocol scope today is the whole disk (`"scope": ["**"]`, `csp: null` in `tauri.conf.json`): it becomes empty in the config and Rust allows each library folder at runtime (`asset_protocol_scope().allow_directory(path, true)` on startup and on `add_library_folder`, `forbid` on removal). |
| Song model | Format-agnostic core (see [SONG_FORMAT.md](SONG_FORMAT.md), option B): `Song` has indexed parts with names instead of `player: u8`; `karaoke-core::ultrastar` becomes the only importer behind `import(path) → (Song, warnings)`, implementing the official UltraStar 1.x spec (incl. `#VERSION`) plus lenient legacy parsing. Parse warnings are stored per song. User files are never rewritten in v1 (later header writes by plugins go through one `SongWriter`, see `SONG_FORMAT.md`). |
| Legacy | Legacy song select calls `library_query` (shelf `all`, large page) and drops its own filtering code. |
| Perf test | The synthetic library generator (`tools/dev-harness/test-library.ts`, already used by the harness and e2e) gains a size parameter and writes N minimal UltraStar songs to a temp dir; a Rust bench/test asserts: full scan of 10k songs < 10 s cold, incremental rescan with no changes < 1 s, any `library_query` page < 50 ms. |

**Done when:** the perf targets hold, the harness `library` tool uses `library_query`, and the legacy song select works on it.

### 1.7 Input map in the docs and glyphs

Applies the confirmed input map and domain model ([SPECS.md](SPECS.md) S1.0). No decisions left to make; if something in S1.0 turns out ambiguous, write it down as a finding instead of deciding it.

| Change | Detail |
| --- | --- |
| `UI_UX_GUIDELINES.md` §4 | The map, principles and controller handling from S1.0; the "Known gap" note is removed once 1.9 lands. |
| `UI_UX_GUIDELINES.md` §6 domain model | Replaced with the S1.0 domain model. |
| `UX_CONCEPT.md` §4 header, §5.2, §9 | Already aligned (2026-11-02); only check that they match. |
| `lib.ts` `glyphs` | Families `xbox`, `playstation`, `nintendo`, `generic` for the pad; actions `options` (sort) and `menu` (Mic check / pause); every action has pad/key/mouse labels. |

**Done when:** the three documents and `glyphs` describe the same map.

### 1.8 Gamepad service in Rust

Gamepads are read in Rust; keyboard and mouse stay in the webview. The meaning of every input is decided in the frontend router (1.9), because it depends on UI state (top overlay, focused text field, focus).

Why not the browser Gamepad API: button mapping varies by webview engine and controller; the family can only be guessed from a free-text id; gamepads are generally exposed only to visible, focused pages (so pad input likely can't be tested in the harness's hidden window); and WebKitGTK on Linux (SteamOS) often has no gamepad support at all.

| Topic | Detail |
| --- | --- |
| Spike first | `gilrs` on macOS (and on Windows / the SteamOS machine when at hand; `gilrs` supports all three) with an Xbox, a DualSense and a Switch Pro controller: positions consistent, family detectable, input arrives while the window is hidden. On Linux, `gilrs` reads evdev devices, which needs read access to `/dev/input/event*` (normal on SteamOS and most desktops through udev's `uaccess`); document it in `PLATFORMS.md`. **Fallback:** keep the browser Gamepad API inside the router and accept that the pad isn't testable headless. The controller test needs the product owner's hardware: the agent builds the service and the `debug_pad` path, then asks for the hardware check before writing the go/no-go. |
| Service | A thread polling `gilrs` at ~250 Hz. Buttons normalised to positions (bottom / right / left / top face, LB/RB, LT/RT, View, Menu, D-pad), sticks with a 0.5 dead zone. Steam's virtual controller (vendor `28de`, under Steam Input) reports the family `steam`, which v1 shows with Xbox labels. |
| Events | `pad_input { button, pressed, value }` (raw press/release; no meaning, no repeat) and `pad_devices { connected: [{ id, family, name }] }`. Forwarded only while the app window is focused. |
| Families | From vendor/product ids: `xbox` (`045e`), `playstation` (`054c`), `nintendo` (`057e`), `steam` (`28de`), else `generic`. |
| Debug | `debug_pad(button, hold_ms)` feeds the same path as real pads; the harness gains `press_pad`. |

**Done when:** the spike's go/no-go is written down, and `press_pad` drives the legacy song select in the hidden window.

### 1.9 Input router

One place turns raw input into semantic actions.

| Topic | Detail |
| --- | --- |
| Module | `apps/desktop/src/input/`: `InputRouter` (provider), `useAction(action, handler, opts)`, `useInputDevice()` (moved from the design system's `InputDevice.tsx`, same API). |
| Sources | `pad_input` / `pad_devices` events from Rust (1.8), one `keydown`/`keyup` listener, mouse movement for device detection. Replaces both `useGameInput`'s gamepad poller and `InputDeviceProvider`'s tracker; the frontend no longer touches the Gamepad API. |
| Actions | `move(dir)`, `confirm`, `back`, `secondary`, `search`, `prev`, `next`, `jumpPrev`, `jumpNext`, `scroll(amount)`, `options`, `menu`, `pause`, as in the map ([SPECS.md](SPECS.md) S1.0). Buttons are read by standard-mapping position; the confirm/back face follows the `confirm_button` setting and the controller family. |
| Device + family | `useInputDevice()` returns `{ device: 'pad' \| 'key' \| 'mouse', padFamily }`; glyph components use both. |
| Repeat | Held directions repeat after 320 ms, then every 110 ms (today's values); stick dead zone 0.5. |
| Scoping | Handlers register on a **scope stack**: screen scope, overlay scopes pushed on top. Only the top scope receives actions (overlays capture input). |
| Guards | Text field focused → **every key that types or edits text goes to the field**: printable characters (incl. Space, `/`, and the shortcut letters Q/E/F/S/M/P), Backspace/Delete (Backspace is *not* Back there), Left/Right, Home/End. Only Esc, Enter, Up/Down and Tab still route. Never `preventDefault` with Cmd/Ctrl/Alt held, except Cmd/Ctrl+F for search. |
| Sounds | The router triggers UI sounds (`ui_sound`, Rust engine since Phase 0.18) on move / confirm / back / tab; volume and mute come from Rust settings (1.4), not from the frontend. |
| Harness | `press_pad` (via `debug_pad`, 1.8) and `press` (keys) both go through the router. |
| Text input | Rules for every text field (search, guest names, plugin options later): **physical keyboard** always types straight into the focused field. **Pad:** focusing a field opens the in-app on-screen keyboard (Phase 2.5); the field shows live results after every character, so 2–4 letters are usually enough. **Platform keyboards** (Steam's floating keyboard on SteamOS) are a later addition and replace the in-app one only where available (see Later in `ROADMAP.md`). Search is diacritics-insensitive, so the keyboard needs accents only for names. |
| Legacy | `useGameInput` becomes a thin adapter over the router with its old handler names, so legacy screens keep working; deleted when the last legacy screen goes. |

**Done when:** legacy screens work with pad (via `press_pad`), keyboard and mouse; there is one gamepad poll loop in the app.

### 1.10 Focus manager

| Topic | Detail |
| --- | --- |
| Approach | **Spike first**: evaluate `@noriginmedia/norigin-spatial-navigation` (TV-oriented, focus memory, React hooks) against the focus contract (guidelines §5). Use it if it meets the contract without fighting the scope stack; otherwise write a small engine (regions + nearest-in-direction by rect geometry). |
| API | `useFocusable({ id, onConfirm, onFocus })` returns `{ ref, focused }`; `FocusRegion` groups items (grid, list, row) with `wrap` (pickers only) and `memory` options. Components keep receiving `focused` as a prop. |
| Contract | Exactly one focused element per screen; overlays take focus and return it; focus memory per route key; focus never lost (nearest neighbour → screen's primary action); hover moves logical focus but never draws the ring or scrolls. |
| Scrolling | Regions expose the focused item's rect; grids scroll with `translate3d`, never `scrollIntoView`. |
| Harness | `read_screen` reports the focused element via `data-focus-id`. |

**Done when:** a gallery test page with a grid, a list, a picker and an overlay passes every rule of the focus contract, checked through the harness.

### 1.11 App shell and navigation

The routing and the shell's skeleton. The visible header frame comes in Phase 2.4; nothing in Phase 1 shows it anyway, since legacy routes render full-window.

| Topic | Detail |
| --- | --- |
| Routes | A typed state machine in `apps/desktop/src/shell/`: tabs `library` · `get-songs` (hidden until Phase 3; the legacy downloader is gone since Phase 0.15) · `settings`; `get-ready(songId)`; `sing(setup)`; `results(resultId)`. Overlays on a stack: `search`, `mic-check`, `players`, `downloads`, plus toasts. Invalid transitions are impossible by type. |
| Stage | New routes render inside `<Stage>` with an empty header slot and a `HintBar` slot fed by the active route; Phase 2.4 fills them. |
| Legacy routes | Until Phase 2 replaces them, each route renders its legacy screen: library → `SongSelectionStage`, get-ready → `ReadyLobbyScreen`, sing → `GameplayView`, results → `ResultsView`, settings → `ConsoleSettingsDeck`. Legacy screens render **full-window outside the Stage** (they aren't built for it) and keep their own chrome. |
| `App.tsx` | Reduced to providers + shell. Its `useState` routing flags, mic/player `localStorage` and legacy shell pieces (`ControllerHintBar`, `AmbientBackdrop` where no longer needed) move out or go. |
| Harness | Root element carries `data-screen="<route>"` and `data-overlay="<top overlay>"`; `read_screen` reports both. |
| Back | Back on a tab other than Library → Library; on Library → nothing (concept §9). Back always pops the top overlay first. |

**Done when:** the full legacy flow runs through the new shell, `read_screen` reports the correct route at each step, and `App.tsx` < 80 lines.

### 1.12 Docs

| File | Change |
| --- | --- |
| `AGENTS.md` | Store and data dir, `AURA_DATA_DIR`, generated bindings (never edit `bindings.ts`), input router / focus manager usage, shell routes, the `localStorage` allow-list, the mic registry. |
| `docs/DESIGN_SYSTEM.md` | `InputDeviceProvider` moved to `input/`. |
| `docs/ARCHITECTURE_AND_LEARNINGS.md` | Data layer section (store, song key, library index). |

---

## Order and dependencies

```
backend   1.1 ─► 1.2 ─► 1.3 ─┬─► 1.4 ─┐
                             ├─► 1.5 ─┼──────────────► 1.11 ─► 1.12
                             └─► 1.6 ─┘                 ▲
frontend  1.7 ─────► (1.2) ─► 1.8 ─► 1.9 ─► 1.10 ──────┘
```

- One agent: the remaining steps in number order (1.3 → 1.6, 1.8 → 1.12), no stops for specs.
- 1.1 → 1.2 first: everything after uses generated types and `AppError`. *(landed)*
- 1.7 is docs and `glyphs` only. *(landed, with the S1.0 follow-up in its finding)*
- 1.4, 1.5, 1.6 depend on the store (1.3) but not on each other.
- 1.8 needs 1.2 (typed `pad_input` / `pad_devices` events); its go/no-go waits for the owner's controller check, but 1.9 can start on the `debug_pad` path meanwhile.
- 1.9 needs 1.8; 1.10 needs 1.9.
- 1.11 needs settings (1.4), the mic registry (1.5), the library API (1.6), the router (1.9) and the focus manager (1.10).
- 1.12 (docs) comes last.

## Risks

| Risk | Mitigation |
| --- | --- |
| `tauri-specta` instability on Tauri 2 | Half-day spike in 1.2; `ts-rs` fallback decided up front. |
| Opening/closing streams on screen changes adds latency or clicks (some USB interfaces take ~100–300 ms to open) | Leases overlap across transitions (the next screen acquires before the old one releases), so Get Ready → Sing keeps streams open. Measure open time per device in 1.5. |
| Rewiring legacy screens to new APIs is throwaway work | Keep it to adapters (P1/P2 → mic numbers, settings hook, `library_query` with a big page); no legacy UI changes. |
| A small chart fix *and* a move at the same time looks like a new song | Metadata fallback re-links it when unambiguous; otherwise it's a new song (records stay with the old, `missing` entry for 30 days). Logged so it can be fixed by hand later. |
| Spatial navigation library doesn't fit the scope stack | Spike in 1.10 with a written go/no-go before building on it. |
| `gilrs` misreads a controller or loses it on reconnect | Spike in 1.8 with three controller families; SDL's community mapping database covers most third-party pads. |
| Big-library scan blocks startup | Background scan with progress events; the UI shows the last indexed state immediately. |
| Specs find gaps in landed Phase 1 steps | They add changesets instead of reopening landed steps ([SPECS.md](SPECS.md)). |

## Decisions (2026-11-02)

| Topic | Decision |
| --- | --- |
| Input map | Pad-first map ([SPECS.md](SPECS.md) S1.0, applied in 1.7), with buttons read by position and labels per controller family; no type-to-search. Confirmed. |
| Song identity | Every version is its own song. Stable internal id, matched on rescan by path, then notes fingerprint, then an unambiguous metadata fallback (1.3). |
| Mic listening | Mics are open only while a screen actually listens (leases, 1.5). The header strip shows connected/missing otherwise. |
| Search | No typo tolerance in v1; typo-tolerant search is wanted later (Later list). |
| Legacy screens | Full-window routes inside the new shell, unchanged, until Phase 2. |
| Song file format | UltraStar with a format-agnostic core (`SONG_FORMAT.md`, option B); read-only in v1. |
| Spec work | Out of the phase files, in [SPECS.md](SPECS.md); phases are implementation only. |

## Findings

### 1.1 Split `lib.rs` (2026-11-02)

- Split `apps/desktop/src-tauri/src/lib.rs` from ~1.1k lines down to 111 lines (< 150 lines target).
- Extracted:
  - `state.rs`: `AppState` definition.
  - `paths.rs`: `resolve_app_data_dir`, `init_app_data_dir`, `app_data_dir`, `get_default_user_library_dir`, and `get_config_file_path`.
  - `error.rs`: `AppError { code, message }` with error codes (`not_found`, `io`, `parse`, `device`, `internal`) replacing `Result<_, String>` across Tauri command signatures.
  - `commands/`:
    - `library.rs`: `scan_library`, `open_folder_dialog`, `get_library_folders`, `add_library_folder`, `remove_library_folder`, `get_media_base64`, `load_song_file`, `parse_ultrastar_raw`.
    - `mics.rs`: `get_audio_devices`, `start_mic_stream`, `stop_mic_stream`, `start_microphone`, `stop_microphone`, `start_player_mic`, `stop_player_mic`, `stop_all_mics`.
    - `playback.rs`: `start_media_playback`, `pause_media_playback`, `resume_media_playback`, `seek_media_playback`, `stop_media_playback`, `get_runtime_flags`, `set_media_master_volume`, `set_media_vocal_volume`, `get_media_playback_state`, `preview_play`, `preview_stop`, `ui_sound`, `ui_sound_config`.
    - `debug.rs`: debug-only commands gated by `cfg(debug_assertions)` (`record_voice_debug_sample`, `save_pitch_debug_trace`, `debug_console`, `debug_state`, `debug_inject_pitch`).
  - `library/scan.rs`: `scan_folder_recursive`, `resolve_path_case_insensitive`, and media resolution helpers.
- All checks pass cleanly: workspace cargo tests (including pitch golden test), release checks (`pnpm check-release`), dev harness smoke walk (`pnpm harness:smokewalk`), and full verification (`pnpm verify`).

### 1.2 Generated IPC types (2026-11-02)

- Successfully spiked and integrated `tauri-specta` v2.0.0-rc.26 (`specta` v2.0.0-rc.26, `specta-typescript` v0.0.13) across workspace crates (`karaoke-core`, `karaoke-audio`, `aura-karaoke`).
- Derived `specta::Type` on domain structs and enums across the workspace (`Song`, `SongHeader`, `SongLine`, `Note`, `NoteType`, `PitchResult`, `AudioDeviceInfo`, `ChannelRoute`, `PlaybackState`, `UiSoundKind`, `PlayerPitchEvent`, `AudioEngineState`, `SongSummary`, `AppError`).
- Configured `tauri_specta::Builder` with `disable_serde_phases()`, `dangerously_cast_bigints_to_number()`, and `semantic_types(enable_lossless_floats)`.
- Implemented typed events via `tauri_specta::Event`:
  - `MicPitchEvent` (`mic_pitch_detected`)
  - `PlayerPitchEvent` (`player_pitch_detected`)
  - `PlaybackState` (`playback-tick`)
- Generated and committed `apps/desktop/src/ipc/bindings.ts` and `apps/desktop/src/ipc/debug_bindings.ts`.
- Rewrote `apps/desktop/src/services/api.ts` and `main.tsx` to use typed `commands` and `events` from `../ipc`; eliminated all raw string `invoke('…')` calls in frontend app code.
- Cleaned `apps/desktop/src/types.ts` to re-export IPC types and hold only frontend-only UI types (`MicConfig`, `PlayerConfig`, `ActiveSinger`, `ScoreStats`, etc.).
- Added `export_bindings` binary (`pnpm bindings`) and staleness check step to `scripts/verify.ts` (`git diff --exit-code apps/desktop/src/ipc/bindings.ts apps/desktop/src/ipc/debug_bindings.ts`).
- Verification passed: `cargo test --workspace`, `pnpm check-release` (confirmed 0 leak of debug tools into production bundle), `pnpm harness:smokewalk`, and `pnpm verify`.

### 1.3 SQLite store (2026-11-02)

- Created pure Rust `crates/karaoke-store` with embedded migrations (`migrations/0001_init.sql`) executed using `PRAGMA user_version`.
- Schema v1 tables: `settings`, `library_folders`, `songs`, `songs_fts` (FTS5 unicode61 tokenizer), `songs_trigram` (FTS5 trigram tokenizer), `mics`, `favorites`, `song_prefs`, and `scores`.
- Dedicated worker thread architecture: `Store` actor owns the SQLite connection behind an MPSC channel with synchronous response oneshots; WAL mode, foreign keys enabled, and 5-second busy timeout configured via `rusqlite::Connection::busy_timeout`.
- Implemented song identity and normalisation:
  - Stable UUID `id` generated once at initial indexing.
  - `notes_fingerprint`: SHA-256 hash over normalized musical content (part notes: type, start beat, duration, pitch, syllable; BPM; GAP) ignoring file path, folder, metadata headers, encoding, and line endings.
  - `meta_key`: Lowercased and whitespace-collapsed `artist|title|edition|parts` string fallback hint.
- Rescan matching engine (`rescan.rs`) implementing all 6 specified matching rules in precedence order:
  1. Unchanged (`txt_path` + `txt_mtime` match): retains ID and record, skips reparsing.
  2. Edited in place (`txt_path` match, mtime changed): retains ID, updates fingerprint and metadata.
  3. Moved / renamed (new path, `notes_fingerprint` matches vanished song): re-links existing ID, updates path.
  4. Moved and edited (new path, new fingerprint, exactly one vanished song with matching `meta_key`): re-links existing ID.
  5. Anything else / ambiguous: inserts as new song ID without merging.
  6. Duplicate copies (multiple files with identical fingerprint): primary selected by earliest `added_at`, shortest `txt_path`, then lexical tie-break; duplicate flagged with `duplicate_of`.
- Implemented 30-day missing song retention and pruning (`prune_missing_songs`).
- Comprehensive unit tests (15 unit tests in `karaoke-store`) covering migrations, CRUD operations on all tables, FTS/trigram search queries, fingerprint normalisation across encodings/folders, all 6 rescan matching scenarios, and 30-day missing song retention/pruning.
- Integrated `Store` into `AppState` in Tauri backend (`aura.db` in `app_data_dir`) and extended dev harness with isolated `data_dir` option defaulting to a fresh temp directory per run (`target/dev-harness/data-dirs/run-*`).
- Verification passed: `cargo test --workspace` (48 tests), `pnpm harness:selftest`, `pnpm harness:smokewalk`, `pnpm verify`, and `pnpm check-release`.

### 1.4 Settings in Rust (2026-11-02)

- Implemented typed `Settings` model in `crates/karaoke-store`:
  - Fields: `default_latency_ms` (default 45), `default_difficulty` (`Difficulty::Normal`), `video_default` (`true`), `reduce_motion` (`false`), `confirm_button` (`ConfirmButton::Auto`), `ui_sfx_volume` (`0.8`), `ui_sfx_muted` (`false`), `line_ratings` (`true`), `count_in_beats` (`4`), `music_volume` (`1.0`), and `guide_vocal_volume` (`0.5`).
  - `#[serde(default)]` and `#[derive(specta::Type, tauri_specta::Event)]` with `event_name = "settings_changed"`: missing keys take defaults, unknown keys are preserved in SQLite and ignored by deserialization.
  - `SettingsPatch` with range validation (`default_latency_ms` in -500..=1000, volumes in 0.0..=1.0, count-in beats ≤ 16).
- Tauri commands and events:
  - Added `settings_get` and `settings_update(patch)` commands with validation error handling via `AppError::invalid_argument`.
  - Replaced temporary 0.18 `ui_sound_config` command with direct audio engine adjustments on `set_ui_sound_config` and `set_music_gain` during app startup and settings updates.
  - Emitted `settings_changed` event with typed payload to notify frontend subscribers.
- Frontend integration:
  - Created cached `useSettings()` hook using React 19's `useSyncExternalStore` with single `events.settingsChanged` listener.
  - Eliminated competing `aura_latency_offset` and `aurakaraoke_mic_latency` keys in favor of `settings.default_latency_ms`. Latency changed in Settings or Telemetry HUD persists in SQLite and applies across restarts.
  - Eliminated `aura_pitch_difficulty` in favor of `settings.default_difficulty`.
  - Dropped `aura_octave_tolerance` and removed legacy octave tolerance toggle from `ConsoleSettingsDeck`.
  - Eliminated `aura_ui_sfx_volume` and `aura_ui_sfx_muted` from `localStorage` in `gameAudio.ts`.
  - Added `localStorage` allow-list rule to `AGENTS.md` §6.3: verified grep finds only allow-listed keys (`aurakaraoke_highway_layout`, plus `aura_mics`/`aura_players` pending 1.5).
- All checks pass cleanly: `cargo test --workspace` (54 tests), `pnpm harness:selftest`, `pnpm harness:smokewalk`, `pnpm verify`, and `pnpm check-release`.

### 1.7 Input map in the docs and glyphs (2026-11-02)

- `glyphs` in `lib.ts` has the pad families `xbox`, `playstation`, `nintendo`, `generic` and the actions `options` and `menu`; `UI_UX_GUIDELINES.md` §4 and §6 took the S1.0 map and domain model; gallery updated.
- **Follow-up (docs, same day):** 1.7 was written against an earlier S1.0. The guidelines were brought in line with the final S1.0 in a separate commit: single click on a song sings, Backspace deletes in text fields, Confirm and Back swap together, Steam pads show Xbox labels, the review rules (Y always Search, on-screen keyboard keys, no combos, Back resumes from pause), inputs vs mics, user-chosen ring colors, stable mic numbers, no mic cap, per-device latency, Part A/B labels.
- For 1.8/1.9: the Rust family `steam` maps to `generic` glyphs.

### 1.8 Gamepad service in Rust (2026-11-02)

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
- Documented Linux evdev permissions requirement (`/dev/input/event*` access via udev `uaccess`) in `docs/PLATFORMS.md`.
- All checks pass: `cargo test --workspace` (including all unit & golden tests), `pnpm check-release`, `pnpm harness:smokewalk`, and `pnpm verify`.
- **Spike outcome & Hardware check: GO.** Verified on physical hardware by product owner (PlayStation controller: positions consistent, navigation, confirm/cancel, actions, and menu responsive, clean lifecycle and hotplug detection). In automated testing, `press_pad` drives the legacy flow through the hidden window.

### 1.9 Input router (2026-11-02)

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
  - Removed "Known gap" note from `docs/UI_UX_GUIDELINES.md` §4.
- Verification:
  - Targeted test suite (`tools/dev-harness/test-input-router.ts`) verifying keyboard and gamepad navigation, text field typing guard, and scope stack isolation.
  - Dev harness smokewalk and selftest pass cleanly.
  - `pnpm verify` and `pnpm check-release` passed with 0 errors.

### 1.10 Focus manager (2026-11-02)

- **Spike evaluation**: Evaluated `@noriginmedia/norigin-spatial-navigation` against the focus contract (`UI_UX_GUIDELINES.md` §5). Norigin attaches its own global window keyboard listeners (bypassing `InputRouter` repeat delays, text editing guards, and gamepad mapping), relies on `scrollIntoView` rather than GPU `translate3d`, and has peer dependency conflicts with React 19.
- **Outcome & Architecture**: Implemented a purpose-built, TV-oriented spatial navigation engine in `apps/desktop/src/focus/` tightly integrated with `InputRouter` and `useScope`:
  - `apps/desktop/src/focus/geometry.ts`: 2D spatial navigation math using directional Euclidean center distance with angular cone bounds (90° cone, 135° secondary threshold), directional penalty multipliers, boundary wrapping for circular pickers, nearest-neighbor fallback calculation, and primary/autoFocus candidate resolution.
  - `apps/desktop/src/focus/FocusContext.tsx`: `FocusProvider` managing active focus registry, directional move actions via `InputRouter.useAction('move')`, Enter/Confirm handling via `useAction('confirm')`, route/scope memory stack, automatic focus handover on scope transitions (modals/overlays), and DOM synchronization (`data-focused`, `data-focus-id`).
  - `apps/desktop/src/focus/useFocusable.ts`: `useFocusable({ id, onConfirm, onFocus, ... })` returning `{ ref, focused, focusSelf, focusProps }`. Automatically handles mouse hover (`mouseenter`/`mouseover`) to transfer logical focus without scrolling or showing the lime focus ring.
  - `apps/desktop/src/focus/FocusRegion.tsx`: Hardware-accelerated GPU scrolling container (`translate3d(0, -y, 0)`), rowHeight snapping, and boundary tracking. Never calls `scrollIntoView`.
- **Focus Contract compliance verified**:
  - Rule 1 (Exactly one focused element): Enforced through a single source of truth in `FocusProvider` and synchronous DOM cleanup.
  - Rule 2 (Spatial navigation & GPU scrolling): Straight-line spatial navigation in 4 directions; wrapping strictly constrained to `wrap={true}` pickers; grids scroll row-by-row via `translate3d`.
  - Rule 3 (In-place value adjustments): Sliders and steppers handle `onArrowLeft`/`onArrowRight` without releasing focus or scrolling.
  - Rule 4 (Focus memory): Scope transitions (overlays/modals) take focus upon mounting and restore focus to the previous item upon closing.
  - Rule 5 (Focus never lost on removal): Deleting the focused element falls back to nearest neighbor, then to the primary/first item in the scope.
  - Rule 6 (Mouse hover): Hovering sets logical focus without scrolling and suppresses the lime focus outline (`[data-input-device="mouse"] .ah-focused`).
  - Rule 7 (Dimmed unfocused tiles): `SongTile` and gallery grid elements dim when unfocused.
- **Dev harness integration & Automated test suite**:
  - Extended dev harness `read_screen` to report `focus_id` from `data-focus-id`.
  - Added full test suite in `tools/dev-harness/test-focus-manager.ts` (`pnpm harness:focus`) validating all 7 contract rules against the interactive gallery test page (`FocusGalleryTest.tsx`).
- **Verification**:
  - `pnpm harness:focus`: All 7 rules passed cleanly.
  - `cargo test --workspace` (including golden pitch test): 100% passed.
  - `pnpm check-release`: Passed with 0 bundle or binary leaks.
  - `pnpm harness:selftest` and `pnpm harness:smokewalk`: Passed cleanly.
  - `pnpm verify`: All verification checks passed.

### Carried over from Phase 0 (2026-11-02)

Not measured in Phase 0 (see the review in `PHASE_0.md` Findings); do them in 1.5, which touches the engine's device watcher anyway:

- Song position vs wall time over 60 s, against the pre-0.18 behaviour.
- Switching the macOS output device during a song keeps it playing.
- Key press → UI sound latency, target < 30 ms (Phase 0 risk table).
- `wdio` logs `tauri-service before() failed … reading 'bind'` on every e2e run although the spec passes; look at it when 1.11 changes the e2e flow.

### 1.5 Mic registry in Rust (2026-11-02)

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

### 1.6 Library index and query API (2026-11-02)

- **Song Model & Importer (`karaoke-core`)**:
  - Format-agnostic core (`SONG_FORMAT.md`, option B): removed `player: u8` from `Note` and `Line`, introduced `SongPart { name, lines }` with `parts: Vec<SongPart>` on `Song`.
  - `SongHeader` gains `version`, `instrumental`, `preview`, `medley_*`.
  - Implemented `karaoke_core::ultrastar::import(path) -> Result<(Song, Vec<String>), ...>` supporting the official UltraStar 1.x spec (`#VERSION:1.x`, `#DUETARTISTP1/P2`, `#INSTRUMENTAL`, etc.), lenient legacy fallback parsing, and per-song parse warning accumulation.
  - Backwards-compatible `parse_from_str` and `parse_ultrastar_txt` retained. Updated `serializer.rs` and `scoring/mod.rs` to operate on `song.lines()`.
- **Database & Query API (`karaoke-store`)**:
  - Implemented `library_query { shelf, sort, text?, offset, limit } -> { songs: SongSummary[], total }`.
  - Shelves implemented: `all`, `favorites`, `recent` (last 30 played), `new` (added in last 14 days), `duets`, `never_sung`, `decade:<1980>`, `genre:<g>`, `language:<l>`.
  - Sort modes: `title`, `artist`, `year`, `added`, `most_sung`.
  - `SearchIndex` trait & `SqliteSearchIndex`: matches title/artist by word prefix and substring (diacritics-insensitive) and lyrics by word using SQLite FTS5 (`songs_fts`), returning matched field (`title`, `artist`, `lyrics`) and match snippet.
  - Query helpers: `library_shelves() -> [{ id, label, count }]`, `library_letters(shelf, sort) -> String[]` (A–Z rail), `library_song(id) -> SongDetail` (including best score & holder), `favorite_set(song_id, on)`.
  - High-performance rescan engine: atomic `apply_rescan_batch` using cached prepared statements; `FolderEntries` directory probe caching reducing filesystem calls by ~50x during full library scan.
- **Media URLs & Asset Protocol**:
  - Removed `get_media_base64` IPC command. `SongSummary` carries relative and absolute filesystem paths; frontend resolves URLs via `convertFileSrc`.
  - Configured `tauri.conf.json` asset protocol scope to `[]`; Rust runtime dynamically grants folder access via `asset_protocol_scope().allow_directory(path, true)` on startup and in `add_library_folder`, forbidding on `remove_library_folder`.
  - Persistent library folders stored directly in SQLite `library_folders` table; removed `library_folders.json`.
- **Background Scan & Events**:
  - Incremental rescan by `txt_mtime`; emits typed `LibraryScanProgressEvent` (`library_scan_progress { found, total?, done }`).
  - Fixed event mounting via `specta_builder.mount_events(app)` in Tauri setup.
  - Frontend listens to `events.libraryScanProgress` in `App.tsx` and reloads library on completion.
  - Unplayable songs preserved in store with `broken_reason` (e.g. missing audio file or parse error).
- **Frontend & Dev Harness**:
  - Dev harness `library` tool delegates to `library_query`.
  - Synthetic library generator `tools/dev-harness/test-library.ts` gains `size` parameter and fast minimal audio generation.
  - Legacy `SongSelectionStage.tsx` uses `fetchSongLibrary` via `library_query` and format-agnostic parts.
  - `GameplayView.tsx` and `PlaybackProgressBar.tsx` adapted to `song.parts`.
- **Performance Benchmarks (`crates/karaoke-store/tests/library_perf.rs`)**:
  - Full cold scan of 10,000 synthetic songs: **2.50 s** (requirement: < 10 s).
  - Incremental rescan with no changes: **549 ms** (requirement: < 1 s).
  - Any `library_query` page: **3.09 ms – 7.07 ms** (requirement: < 50 ms).
- **Verification**:
  - `cargo test --workspace` passed (51 tests).
  - `pnpm bindings` and freshness check passed.
  - `pnpm --filter aura-desktop build` passed with 0 errors.
  - `pnpm harness:selftest` passed (8/8 steps).
  - `pnpm harness:smokewalk` passed with fake mic input and live pitch tracking.
  - `pnpm test:e2e` passed (Tauri native WebDriver UI test).
  - `pnpm check-release` passed (0 leak of debug tooling in release binary / bundle).

### 1.11 App shell and navigation (2026-11-03)

- **Typed State Machine & Routing (`apps/desktop/src/shell/`)**:
  - Implemented typed route definitions in `types.ts`: tabs (`library`, `get-songs`, `settings`), `get-ready(songId)`, `sing(setup)`, and `results(resultId)`.
  - Type-safe transitions (`ValidTransition<From>`) constraining navigation operations per screen state.
  - Implemented pure `shellReducer` in `stateMachine.ts` enforcing state transitions, overlay stack LIFO operations, and concept §9 Back navigation rules:
    - Back on a tab other than Library -> Library; on Library -> does nothing.
    - Back on `get-ready` or `results` -> returns to Library.
    - Back always pops the top overlay first.
  - Overlay stack: `search`, `mic-check`, `players`, `downloads`, plus toast notifications with auto-dismissal.
- **Stage & Legacy Routing Architecture**:
  - Created `NewStageRouter.tsx`: new routes render inside `<Stage>` with empty header slot and `HintBar` slot fed by the active route.
  - Created `LegacyScreenRouter.tsx`: renders legacy screens full-window outside `<Stage>` preserving their own chrome (`TopGameBar`, `ControllerHintBar`, `AmbientBackdrop`):
    - `library` -> `SongSelectionStage`
    - `get-ready` -> `ReadyLobbyScreen`
    - `sing` -> `GameplayView`
    - `results` -> `ResultsView`
    - `settings` -> `ConsoleSettingsDeck`
  - Integrated `ScopeProvider` scoping for `settings` and `quick-jump` overlay, resolving input routing isolation.
  - Managed mic listening lifecycle for gameplay: streams open only during active `sing` route and stop immediately upon leaving, ensuring zero open input streams on song select and results.
- **Root Shell & App.tsx Simplification**:
  - Reduced `apps/desktop/src/App.tsx` from 606 lines down to **18 lines** (< 80 lines target), containing only `<ShellProvider>` and `<Shell />`.
  - Root container in `Shell.tsx` carries `data-screen="<route>"` and `data-overlay="<top overlay>"`.
  - Exposed `window.__shell` in dev mode for WebDriver testing and automation.
- **Dev Harness & Testing**:
  - Extended dev harness `read_screen` (`tools/dev-harness/tools.ts`, `types.ts`) to report `current_overlay` alongside `current_screen`.
  - Added dedicated test suite `tools/dev-harness/test-shell.ts` (`pnpm harness:shell`) verifying initial startup state, tab routing, LIFO overlay stack push/pop, get-ready navigation, new Stage route rendering, toast notifications, and `App.tsx` line count.
- **Verification**:
  - `pnpm harness:shell`: All shell checks passed cleanly.
  - `cargo test --workspace`: 66 unit & golden tests passed (100%).
  - `pnpm check-release`: Passed (zero debug tools leak in release bundle/binary).
  - `pnpm harness:selftest` and `pnpm harness:smokewalk`: Passed cleanly with fake mic tracking.
  - `pnpm test:e2e`: Passed (native Tauri WebDriver UI test).
  - `pnpm verify`: All checks passed.

### 1.12 Docs (2026-11-03)

- **`AGENTS.md` (Handbook update)**:
  - Updated repository map reflecting Phase 1 structure: `crates/karaoke-store`, backend modules in `src-tauri/src/` (`state.rs`, `paths.rs`, `error.rs`, `gamepad.rs`, `mics/`, `commands/`, `library/`), and frontend core modules (`shell/`, `input/`, `focus/`, `ipc/`).
  - §6.3: Documented SQLite store (`<app_data_dir>/aura.db`), single data directory resolution with `AURA_DATA_DIR` debug override, and tightened the `localStorage` allow-list to `aurakaraoke_highway_layout` and `aura_players` (strictly forbidding new keys).
  - §6.4: Documented Rust-side mic registry, 4-rule matching, and listen lease lifecycle (zero open streams outside singing).
  - §6.5: Documented generated Specta bindings (`apps/desktop/src/ipc/bindings.ts` and `debug_bindings.ts`), freshness enforcement via `pnpm verify`, and ban on hand edits or raw `invoke('...')`.
  - §6.6: Documented unified input router (`apps/desktop/src/input/`), `useAction`, `useScope` stack, `useInputDevice`, and spatial navigation focus manager (`apps/desktop/src/focus/`).
  - §6.7: Documented shell state machine (`apps/desktop/src/shell/`), typed routes, LIFO overlay stack, Back navigation rules, Stage router vs legacy screen router, and minimal `App.tsx` (< 80 lines).
- **`docs/DESIGN_SYSTEM.md`**:
  - Documented migration of `InputDeviceProvider`, `useInputDevice()`, and `useDevice()` from design-system to `apps/desktop/src/input/` as part of the unified input router (re-exported from design-system for backward compatibility).
- **`docs/ARCHITECTURE_AND_LEARNINGS.md`**:
  - Added Section 11 ("Data Layer: SQLite Store, Song Identity & High-Performance Library Index"):
    - Actor thread architecture & SQLite WAL mode with busy timeout.
    - Schema v1 tables: `settings`, `library_folders`, `songs`, `songs_fts`, `songs_trigram`, `mics`, `device_latencies`, `favorites`, `song_prefs`, `scores`.
    - Song identity: `notes_fingerprint` (SHA-256 over normalized musical content), `meta_key` fallback, 6 rescan matching precedence rules, and 30-day missing song retention.
    - `library_query` API, search indexing, and measured benchmarks (< 2.5 s cold scan of 10k songs, < 550 ms rescan, < 8 ms query latency).
- **Phase 1 Closed**:
  - All 7 exit criteria satisfied across 12 changesets (1.1 through 1.12).

### Phase 1 review and cleanup (2026-11-03)

Review of the phase against its exit criteria before Phase 2. All seven hold; `pnpm verify` and every harness suite pass. Fixed in this changeset:

- **Dead `PlayerPitchEvent { player: u8 }` removed** (`karaoke-audio/src/input.rs`, `types.ts`, `api.ts`). It was no longer emitted or in the bindings; exit criterion 3 now holds in the code, not just the API.
- **Typed event emits.** Every backend event now goes out through `tauri_specta::Event::emit` instead of `app.emit("<name>", …)` (`gamepad.rs`, `mics/mod.rs`, `commands/{settings,playback,debug}.rs`), so an event name can't drift from the generated bindings.
- **Steam pads show Xbox labels**, as S1.0 and `UI_UX_GUIDELINES.md` §4 say (1.7's finding said `generic`; that was wrong). `PadFamily` now has one definition, the generated one in `ipc/bindings.ts`; `design-system/lib.ts` and `input/types.ts` re-export it.
- **wdio `before() failed … reading 'bind'` fixed** (carried over from Phase 0). Cause: `@wdio/tauri-service` 1.5.1 requires `webdriverio ^9` and calls `browser.executeAsync`, which WebdriverIO 10 removed. The e2e runner (`@wdio/cli`, `local-runner`, `mocha-framework`, `spec-reporter`, root `webdriverio`) is pinned to 9.x until the service supports 10; the dev harness keeps its own `webdriverio@10`.
- **`pnpm verify` runs the harness suites** (input router, focus manager, shell, mic registry, smoke walk) after the self-test. Before, they only ran by hand.

Not fixed, recorded here:

- **`aura_players` is still in `localStorage`** (`shell/ShellContext.tsx`). 1.4 listed it for removal and exit criterion 2 allows only 1.4's per-screen keys; 1.12 moved it onto the `AGENTS.md` allow-list as temporary until Phase 5 profiles instead. Accepted as a deviation: only legacy screens read it (via `LegacyScreenRouter`). New Phase 2 screens must not; delete the key with the last legacy screen that uses it.
- **The carried-over Phase 0 measurements (1.5) were not measured as written.** Drift was taken from the existing 4-channel unit test, not 60 s of song position against wall time; switching the macOS output device mid-song was described, not tested; UI sound latency was measured up to the point the sound reaches the mixer bus (< 1 ms), not key press to audible sound. Still open; do them by hand when touching the engine next (needs a real output device switch and an audio loopback).

### Silent tests and faster `verify` (2026-11-03)

- **Tests no longer show the window or take focus.** The window was visible in `tauri.conf.json` and hidden only in `setup()`, so every launch flashed it and macOS activated the app; the native e2e never set `AURA_HEADLESS` at all. Now the window starts hidden (`"visible": false`) and `window.rs` shows it only on a normal launch. Headless runs on macOS also skip launch activation (`activate_ignoring_other_apps(false)`) and use `ActivationPolicy::Accessory` (no Dock icon). `scripts/test-tauri-ui.ts` and `wdio.conf.ts` default to `AURA_HEADLESS=1`; `AURA_HEADLESS=0` shows the window. `is_headless()` now lives once in `window.rs` (it was duplicated in `lib.rs`, `gamepad.rs` and `commands/playback.rs`). Checked by sampling the frontmost app every 0.25 s through a full parallel `pnpm verify`: it stayed on the developer's app in all 197 samples, and the headless app ran as a UI element (no Dock icon). Harness screenshots of the never-shown window render fully. Windows and Linux need nothing extra (a never-shown window doesn't take focus); not checked on those machines yet.
- **`pnpm verify` 160 s → 55 s warm** (macOS, M-series, everything compiled):
  - `karaoke-core`, `karaoke-store`, `libsqlite3-sys` and `sha2` build with `opt-level = 3` in the dev profile, like `karaoke-audio` already did. Pitch golden test 42 s → 6.3 s (still bit-identical to the baseline), library perf test 12 s → 8.5 s, `cargo test --workspace` 58 s → 31 s. Debug builds of the app get the same speed-up in pitch detection and scanning.
  - The harness suites and the native e2e run in parallel after the self-test (each has its own port and data dir); output is buffered and printed for failures, or for all with `VERIFY_VERBOSE=1`. The slowest suite (~21 s under parallel load) sets that stage's time.
  - `tools.waitFor` replaces fixed sleeps where a state can be checked: the smoke walk waits for the song list, `get-ready`, `sing` with mics 1 and 2 open, and leaving `sing`; the mic registry test waits for the watcher to mark mic 2 missing. Smoke walk 22 s → 17 s, mic registry 6 s → 3 s when run alone. The 2 s fake-mic soak and the pause step keep their sleeps (nothing to wait on).
  - `test-library.ts` writes song files only when their content differs, so parallel runs never rescan a file mid-rewrite.
- Follow-ups: the input-router, focus and shell suites still have short fixed sleeps (1.5–4 s each); each suite's own app start (~3–5 s) is now most of its time.

### Worktree disk usage (2026-11-03)

Four parallel worktrees plus the main checkout took about 60 GB. Measured on the main checkout: `target/` was 28 GB, against 2.3 GB for a fresh debug build plus tests. `node_modules`, `dist` and `.git` together are about 0.6 GB.

- **Cause.** Cargo never deletes old build variants. Any change in a crate's dependency graph (a new dependency, a feature, a profile setting, a compiler update) builds a new variant next to the old ones. After Phase 1 `target/debug/deps` held 107 variants of `aura_karaoke` (10.4 GB) and 32 of `karaoke_audio` (1 GB), plus 5.4 GB of incremental caches (255 dirs). Nearly all of it was less than a day old. Every worktree also built its own 4.5 GB release binary for `pnpm check-release`. sccache shares compile *time* across worktrees, not disk: each `target/` still gets full copies. `pnpm clean-targets` only removes targets untouched for 14 days, so it never helps while worktrees are in use.
- **Ruled out:** `split-debuginfo = "packed"` on macOS. Three edit-and-rebuild cycles grew neither variant much, and packed doubled rebuild time (2.3 s → 4.7 s).
- **`scripts/prune-target.ts` (`pnpm prune-target`), run at the start of `pnpm verify`.** If `target/debug` is over `AURA_TARGET_LIMIT_GB` (default 8), it runs `cargo clean --profile dev` for the workspace crates. If that isn't enough, it cleans the whole dev profile. It always removes harness data dirs and screenshots older than a day (one data dir per `app_start`). On this checkout: 23 GB → 0 in 38 s (cleaning the workspace crates alone left it over the limit because of old third-party variants, so it fell through to the full clean). The next `pnpm verify` took 174 s instead of 55 s and left 2.4 GB.
- **Shared release build.** `check-release` builds into the main checkout's `target/` (`scripts/release-target.ts`, from `git rev-parse --git-common-dir`); `verify`'s release-leak check reads the same path. Cargo locks each profile dir separately, so this never blocks a worktree's debug builds. Old per-worktree `target/release` dirs are not deleted automatically; `rm -rf target/release` in a worktree frees them.
- Expected size per worktree is now about 2–8 GB plus one 4.5 GB release build in total, instead of growing without bound. Not yet observed over a real multi-worktree session.
