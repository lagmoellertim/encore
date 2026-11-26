---
id: doc-27
title: Settings Screen Spec
type: specification
created_date: '2026-11-07T18:00:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - spec
  - approved
---
# Screen: Settings

> A first new Settings screen with the settings the app has today. It replaces the legacy `ConsoleSettingsDeck` in Phase 2. Derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md) §5.7, decided by the product owner on 2026-11-07 in bd-p2.24, through prototype review. Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md). Where this spec differs from another document, see "Changes to other documents".

## Encore (2026-11-15)

Settings is built in Encore. Its reference is the workbench frame **Encore Settings**. Where the text below describes the After Hours look (the lime focus ring, the screen-colour ground, dimmed tiles, After Hours components and sizes), this section wins; behaviour not mentioned here is unchanged.

- The same sections, rows, pages and behaviour, drawn with Encore's components: the section list as rounded pills (the current one filled), rows as warm rounded panels, controls in the − value + shape of the Get Ready card (sliders with an ivory fill, pickers with dots, the colour picker with a swatch), toggles as pills that turn ivory when on, the help panel on the right.
- The input chooser and Calibrate latency are dark cards on a blurred warm veil, with Encore buttons (ivory for the action, warm grey for the alternative).
- Settings opens from the main menu ([Main Menu spec](doc-38%20-%20Main-Menu-Screen-Spec.md), since 2026-11-21; before that from the Library); Back returns there.

**Status:** approved 2026-11-07 · planned (bd-p2.26) · **Reference:** the workbench at [`/?workbench=settings`](/?workbench=settings) (the After Hours HTML prototype was deleted on 2026-11-15).

**Changed by [Hear the Singers](doc-34%20-%20Hear-the-Singers-Spec.md) (doc-34, approved 2026-11-16):** Audio gets a **Singers** row between Music volume and UI sounds (`voice_volume`, 0 is off), and a mic's Input level also sets how loud it is through the speakers. The reference is Approved in the workbench; bd-p2.36.11 wires it.

## Purpose

Change what is set once, not per song: mics, volumes, how singing looks and plays, the window, and song folders. Heading copy: "Settings".

**Scope.** Only settings the app already stores or can do today. Sections and rows that need new features are added by the ticket that brings the feature:

| Later | Comes with |
| --- | --- |
| Mics: *Identify* | Mic check (bd-p4.2) |
| Audio: output device ("Follow system default" or a chosen device), UI sound pack | A later ticket. Today the engine always plays on the system default and follows it when it changes |
| Plugins: installed plugins, their pages and options | [Plugins Settings](doc-32%20-%20Plugins-Settings-Spec.md), a section between Library and About |
| Song sources (download settings) | Phase 3, Get Songs |
| Players (profiles, Event mode, End session) | Phase 5 |
| Library: duplicate detection, hidden songs, reset scores | Their own tickets |
| Display: lyrics size, color-blind note shapes, safe-area adjust | Their own tickets |
| Controls section: Confirm button, button map with the controller's labels, rebinding | A later ticket. Until then Confirm button stays Automatic |
| About: licences, diagnostics export | Phase 6 |
| Quit | Not planned: the window's close button quits, and Back never does |

The layout leaves room for all of them: sections are a list, and rows are a list per section.

## Window sizes

Follows the [Library spec](doc-24%20-%20Library-Screen-Spec.md): no black bars, and `Stage` scales the same way. Sizes below are at the 1920×1080 reference size. Extra width goes to the rows column, up to 960 px; extra height shows more rows. The screen color covers the whole window.

## Layout

- `<Stage>` with a **Back + title header** (Back button and "Settings" left, nothing on the right: no mic strip, decision bd-snq) and the hint bar. Settings opens from the Library's gear, so it is not a tab: no `TabBar`, and LB/RB (Q/E) do nothing here.
- Screen color: `--screen-default`, no per-section color.
- Content area: from 32 px under the header to 24 px above the hint bar (about 176 to 958 px), the full 1728 px width, in three columns:

```
safe 96 ┌──────────────────────────────────────────────────────────────────────┐
        │ ◀  Settings                                                          │ header 88
        ├──────────────┬───────────────────────────────────┬───────────────────┤ 32
        │ ▣ Mics       │ ① Mic 1 · USB Audio (2) · In 1 ▮▮▯ │ Music volume      │
        │ ▢ Audio      │ ② Mic 2 · USB Audio (2) · In 2 ▮▯▯ │                   │
        │ ▢ Gameplay   │ + Add a mic                        │ How loud the song │
        │ ▢ Display    │                                    │ plays. The guide  │
        │ ▢ Library    │                                    │ vocal has its own │
        │              │                                    │ volume.           │
        │              │                                    │                   │
        │  360         │ 48 │ 880                       │ 48 │ 392               │
        ├──────────────┴───────────────────────────────────┴───────────────────┤
        │ ◀▶ Change   Ⓑ Back                                                   │ hint bar
        └──────────────────────────────────────────────────────────────────────┘
```

| Region | Size (1080p) | Component | Notes |
| --- | --- | --- | --- |
| Sections | 360 px wide, top aligned with the content area | `SideNav` | One item per section, each with an icon: Mics `mic`, Audio `speaker`, Gameplay `star`, Display `display`, Library `folder` (new), About `info`. The current section is the ink block with a lime icon. |
| Rows | 880 px wide (up to 960 with extra width), 48 px right of the sections, top aligned with them | `SettingRow` list, 100 px rows, 12 px gaps | Scrolls vertically when the rows don't fit. Focused row scrolls into view with 24 px to spare; there's no scrollbar. Group headings (`SectionLabel`) only where a section has groups (Library: "Song folders"). |
| Help | 392 px wide, 48 px right of the rows, top aligned with them | `Panel` | The focused row's label (`label-l`) and one or two sentences of what it does (`body`, `--ink-soft`). On Mics rows and the mic page it also says the mic's device and channel. With focus in the sections, it describes the section. |

**Row controls.** Every row has one control on the right, in the design system's sizes:

| Control | Used for |
| --- | --- |
| `Slider` (0–100 %, steps of 10, value shown) | Volumes, mic input level |
| `Picker` (‹ value › with dots, wraps) | Lanes, Window mode, a mic's interface and input |
| `Toggle` | On/off settings |
| `Stepper` | Mic latency in ms |
| `MicColorGrid` (new, replaces `MicColorPicker`; product owner 2026-11-15) | Mic color |
| Text on the right (`--ink-soft`) and a `forward` icon | Rows that open something: a mic, "Add a mic" |
| Action row: a leading icon in a 56 px circle and the label, no control on the right | Calibrate latency, Add folder, Rescan library, Remove mic (label in `--danger`). A row never repeats its label in a button |

There is no primary (lime) action on this screen: every change applies at once and there's nothing to confirm. Lime appears only as the focus ring, focused slider fills and on-toggles.

### Sections and rows

**Mics.** One row per configured mic, in mic-number order, then **Add a mic** and **Calibrate latency** (action rows).

- Mic row: `MicTag` (number in its color, crossed when missing, ringed when it needs identifying), label "Mic 1", and on the right the device name and input ("USB Audio Device (2) · Input 1") above a `MicLevel` bar. A missing mic says "Not connected" instead of the level. A: opens the **mic page**.
- **Add a mic**: A opens the **input chooser** as "Add a mic".

**Mic page** (replaces the rows column; sections and help stay; the `SideNav` keeps Mics current). Title row: `MicTag` + "Mic 2" (`title-m`) and the device and input under it, with the live `MicLevel` at full row width. Rows:

| Row | Control | Range | Setting |
| --- | --- | --- | --- |
| Input | Opening row: "Scarlett 18i20 · Input 3" on the right | Opens the input chooser as "Change input", on this mic's interface and input | `mic_set_input` |
| Color | `MicColorGrid` | 12 mic colors in a small grid; colors other mics use are darkened and can't be picked | `mic_set_color` |
| Input level | `Slider` | 10 %–200 %, steps of 10, 100 % = unchanged | `mic_set_gain` (gain 0.1–2.0). Also sets how loud this mic is through the speakers (doc-34) |
| Latency | `Stepper`, with "Calibrated" or "Not calibrated" in `--ink-muted` left of it. When the calibrated latency is above 40 ms (`ECHO_LIKELY_MS`), it reads "Calibrated · Echo likely" in the brighter `--enc-text-2` instead (product owner, 2026-11-20): the singer would hear themselves late through the speakers. The mic is still heard and still scores; it is only a hint | 0–300 ms, steps of 5 | `device_set_latency`. Set by Calibrate latency; the stepper is for fine-tuning. Help: "Set by Calibrate latency. Change it only if your singing still shows up early or late. Shared by every mic on USB Audio Device (2)." With "Echo likely", the help starts with: "At 65 ms you'll hear yourself late through the speakers, like an echo. A wired mic or a faster output is quicker; turning Singers down helps too." |
| Remove mic | Action row | — | Confirm dialog, then `mic_remove` |

While the page is open its mic's level is live; the mic page and the Mics list are the only places in Settings that listen (shell rule: mics open only on listening screens).

**Input chooser** (`Overlay`, 1120 px wide). One dialog for both "Add a mic" and a mic's "Change input". It stays short with an interface of 32 inputs, because inputs are small cells, not rows.

```
┌──────────────────────────────────────────────────────────────┐
│ Add a mic                                                    │
│ Choose the interface and input your mic is plugged into.     │
│                                                              │
│ Interface        ‹  X-USB Mixer  ›            30 of 32 free  │
│                                                              │
│ ┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐┌──┐│
│ │ 1││ 2││●3││ 4││ 5││ 6││ 7││ 8││ 9││10││11││12││13││14││15││16││ inputs, 16 per row
│ └──┘└──┘└──┘└──┘└──┘└──┘└──┘└──┘└──┘└──┘└──┘└──┘└──┘└──┘└──┘└──┘│
│ ┌──┐ …                                                  ┌──┐ │
│ │17│                                                    │32│ │
│ └──┘                                                    └──┘ │
│ Input 5  ▮▮▮▮▮▮▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯ │ selected input's level
│                                                              │
│ [ 🎤 Find by singing ]                          [  Add mic  ] │
└──────────────────────────────────────────────────────────────┘
```

- **Interface:** `Picker` of the interfaces with a free input (for Change input, also the mic's own), with "30 of 32 free" on the right. Identical devices are numbered: "USB Audio Device (2)". Changing it selects that interface's first free input.
- **Inputs:** `InputGrid`, one 56 × 64 px cell per input of the interface, 16 per row, so 32 inputs are two rows. Each cell shows its number and a thin live level bar. An input another mic uses shows that mic's color as a dot, is dimmed, and can't be selected. The selected input is the ink cell. Under the grid, the selected input's name and a full-width `MicLevel`, so you can check the right mic before adding it.
- **Find by singing:** `Button` (secondary, with the `mic` icon). It listens on every free input of every interface (`mic_first_voice`). While listening it reads "Listening… sing into the mic", and pressing it again stops. When someone sings into an input, the dialog switches to that interface, selects that input, stops listening, says "Found X-USB Mixer · Input 17" under the grid, and moves focus to Add mic. Nothing is added by sound alone.
- **Add mic** (Change input: **Use this input**): the dialog's one primary (lime) `Button`. Adds the selected input as the next mic with the first free color (`mic_add`), or moves the mic (`mic_set_input`), closes the dialog and focuses that mic's row.
- Every free input listens while the dialog is open, and only then.
- Focus starts on the grid, at the first free input (Change input: the mic's own input). Focus order: Interface, grid, the two buttons.
- B closes it without changes.

With no free inputs anywhere: "No free inputs. Plug in a mic, then try again." and a Close button.

**Calibrate latency** (`Overlay`, 1120 px wide). Measures every interface's delay in one go, so singing lines up with what people hear. Every connected mic takes part; mics on the same interface share one result, because latency is per device.

1. **Prepare.** Title "Calibrate latency". Line: "Hold every mic close to a speaker. The app plays 8 clicks, which takes about 10 seconds." One row per interface in use: its name, its mics' `MicTag`s, and a live `MicLevel` of its loudest mic, so people can see the mics hear the room. Primary `Button` **Start**, focused. B closes.
2. **Measuring.** The app plays 8 clicks, 0.6 s apart, at the music volume (at least 50 %). A beat indicator shows the 8 clicks: its dot fills and pulses the moment each click plays (event `latency_calibration_click_played`); each interface row fills a dot for every click its mics heard, 600 ms later (`latency_calibration_click`). B cancels and nothing changes.
3. **Results.** One row per interface:
   - Heard 6 or more clicks, spread up to 15 ms: "42 ms" and "Looks good", with a `success` check. Above 40 ms (`ECHO_LIKELY_MS`), a second, quieter line in `--enc-text-3` under it says "Echo likely through the speakers" (product owner, 2026-11-20): the measurement is fine, but singers on that interface will hear themselves late. Same rule as the mic page's Latency row.
   - Heard fewer than 6, or spread more: "Didn't hear the clicks clearly. Move the mic closer to the speaker." in `--warn`, and the old value stays.
   Buttons: **Save** (primary, focused when anything was measured; saves every good result with `device_set_latency` and marks it calibrated) and **Try again**. B closes without saving.

What it measures: the time from when the app sends a click to the speakers until a mic hears it. That's the delay Sing has to undo: the sound people sing along to leaves the speakers late, and their voice reaches the app late again. Rust plays the clicks, finds each one's onset on every input, and takes each interface's median over the clicks its loudest mic heard.

Calibration also runs from First run (bd-p4.4), which reuses this overlay. A mic page's latency shows "Not calibrated" until its interface has been calibrated once.

**Audio.**

| Row | Control | Setting |
| --- | --- | --- |
| Music volume | `Slider` | `music_volume` |
| Singers | `Slider`, 0 shows "Off" | `voice_volume` (doc-34) |
| UI sounds | `Slider`, 0 shows "Off" | `ui_sfx_volume` |

Moving the UI sounds slider plays the focus sound at the new volume.

**Gameplay.**

| Row | Control | Setting |
| --- | --- | --- |
| Lanes | `Picker` Per part · Per mic | `lane_mode` |
| Line rating messages | `Toggle` | `line_ratings` |

**Display.**

| Row | Control | Setting |
| --- | --- | --- |
| Music videos | `Toggle` | `video_default` |
| Window mode | `Picker` Windowed · Fullscreen | New setting `window_mode`, default Windowed. Applied at once and at every start |
| Reduce motion | `Toggle` | `reduce_motion`. Takes effect at once, on this screen too |

Fullscreen is borderless and covers the whole display, on every platform; there is no exclusive fullscreen, because the app draws in a webview. On macOS it is the system's own fullscreen space. Choosing Windowed returns to the size and place the window had before. Resolution, refresh rate and V-sync aren't settings: `Stage` scales to the window, and the webview syncs to the display.

**Library.** Group "Song folders" (`SectionLabel`), then one 100 px row per folder:

```
┌──────────────────────────────────────────────────────────────┐
│ ┌──┐ ~/Music/Karaoke                                         │
│ │📁│ 312 songs                                             ✕ │  (✕ on focus and hover)
│ └──┘                                                         │
└──────────────────────────────────────────────────────────────┘
```

- **Folder row:** a `folder` icon in a 56 px tile (`--line-faint`, `radius-md`, icon `--ink-soft`) where other rows have their control; then two lines: the full path in `label` with its parent part in `--ink-muted` and the folder's own name in `--ink` (`~` for the home folder; a long parent is shortened in the middle: "/Volumes/Party Drive/…/UltraStar Songs"), and under it the songs found there in `caption`, `--ink-muted`: "312 songs", with "· Default" for the app's default folder. While a rescan runs, each folder's count updates from `library_scan_progress`. Focused or hovered, a `close` icon button shows at the right end. X (F) or that button removes the folder after the confirm dialog.
- Then two action rows: **Add folder** (`plus`; opens the system folder dialog; a folder already in the list isn't added twice, and a toast says "That folder is already in your library."; the new folder is added last and focus stays on Add folder) and **Rescan library** (`rotate`; `scan_library`; while scanning it says "Scanning… 1,240 songs" on the right, and A does nothing).

**About.** Rows: **Version** (text only, not focusable: "Encore 0.4.0"). Licences and diagnostics export join it later. With nothing focusable, entering the section leaves focus in the sections, and Right does nothing.

## Components

| Region | Component(s) |
| --- | --- |
| Header, hint bar | Shell: `Screen` (Back + title), `HintBar` |
| Sections | `SideNav` |
| Rows | `SettingRow`, `Slider`, `Picker`, `Segmented`, `Toggle`, `Stepper`, `Icon` |
| Song folders | `SettingRow` with a leading icon tile and a second line, `IconButton` |
| Mic rows, mic page | `MicTag`, `MicLevel`, `MicColorGrid` |
| Help | `Panel` |
| Input chooser | `Overlay`, `Picker`, `InputGrid`, `MicLevel`, `Button` |
| Calibrate latency | `Overlay`, `MicTag`, `MicLevel`, `Button`, `Icon` |
| Confirm dialog | `Overlay`, `Button` |
| States | `Notice`, `Toast` |

New components needed:

- `MicColorGrid` (product owner 2026-11-15, chosen over ‹ › arrows and an inline swatch row in the workbench's *Mic color* prototype, idea *Swatch grid*): in the row, a 48 px pill chip with the color's 30 px dot and name. A opens a small panel under the row, aligned to its right edge: the 12 colors as 56 px dots in a 6 × 2 grid, 18 px apart, in the design system's order, with the name of the color under the cursor beneath them. The cursor starts on the mic's color and moves with the arrows in both directions, skipping colors other mics use and stopping at the grid's edges (no wrap). The color applies as the cursor moves (`mic_set_color`). A closes the panel and keeps it, B puts the old color back and closes it. Colors other mics use are darkened, carry no number, and can't be picked. The current color has an ivory ring, the cursor's dot also grows 12%. Mouse: a click on the chip opens the panel, a click on a dot picks it and closes it, a click outside closes it.
- `SettingRow` gains an optional `detail` (text on the right, `--ink-soft`) and an `opens` flag that adds the `forward` icon, for rows that open something.
- `Icon`: add `folder`. The other icons exist.
- `SettingRow` gains an optional `lead` (an icon tile or `MicTag` before the label) and `sub` (a second line under the label), used by mic and folder rows.
- `InputGrid`: numbered input cells with a thin live level each, 16 per row; states free, selected, used (dot in the mic's color, dimmed), lit (being sung into). Left/Right move between free cells, Up/Down by a row, leaving the grid at its top and bottom.
- `ConfirmDialog` if it doesn't exist yet: an `Overlay` with one sentence, a danger button and Cancel, focus on Cancel.

## Data from Rust

| Data | Source | Status |
| --- | --- | --- |
| Settings and their changes | `settings_get`, `settings_update`, event `settings_changed` | Exist |
| Mics with device, input, color, gain, status, latency | `mics_list`, event `mics_changed` | Exist |
| Change a mic | `mic_set_color`, `mic_set_gain`, `device_set_latency`, `mic_remove`, `mic_add` | Exist |
| Interfaces and their inputs | `input_devices_list` (`max_channels`) | Exists |
| Levels of every free input while the chooser is open | `mics_listen` takes mics; it needs to take free inputs too | Change |
| Live levels | `mics_listen` with mode `level`, `mic_levels`, `mics_release` | Exist |
| Free inputs, and which one is sung into | `input_devices_list`, `mic_first_voice` | Exist |
| Song folders | `get_library_folders`, `add_library_folder`, `remove_library_folder`, `open_folder_dialog` | Exist |
| Rescan and its progress | `scan_library`, event `library_scan_progress` | Exist |
| Songs per folder | — | New: `get_library_folders` returns each folder with its song count and whether it's the default |
| App version | Tauri app API (`getVersion`) | Exists |

**Rust changes this spec needs**

| Change | Why |
| --- | --- |
| Latency calibration: `latency_calibrate_start` plays 8 clicks on the output and listens on every connected mic; events `latency_calibration_click_played` (click index, the moment it plays), `latency_calibration_click` (click index, devices that heard it) and `latency_calibration_result` (per device: median ms, clicks heard, spread); `latency_calibrate_cancel` | Calibrate latency. Measured in Rust from the output timestamps of the clicks, not in the frontend |
| A per-device `calibrated` flag, set when a calibration result is saved, and returned with `mics_list` | "Calibrated" / "Not calibrated" on the mic page |
| `add_library_folder` refuses a folder that's already in the list | Add folder |
| `mic_set_input(number, device_id, channel)`: moves a mic to another input, keeping its number, color and gain; refuses an input another mic uses | Change input. Today only remove-and-add can do it, which loses the number and color |
| `mics_listen` with a target of free inputs (device + channel) in `level` mode, and `mic_first_voice` over the same set | Live cells in the input chooser, and Find by singing across all interfaces |
| New setting `window_mode` (`windowed`, `fullscreen`); Rust applies it to the main window on change and at start, before the window is shown | Window mode |
| Remove the settings `default_latency_ms`, `count_in_beats` and `ui_sfx_muted`. `guide_vocal_volume` and `confirm_button` stay, without a row here | Singing uses each device's latency; the count-in length was cut from the concept; UI sounds at 0 are off. Old stored values are ignored on load |
| `mic_set_gain` accepts 0.1–2.0 | The Input level range. Today the legacy screen clamps to 0.1–10 |
| A new mic's color is the first color no other mic uses, when none is given | Add a mic picks it |
| `mic_set_color` refuses a color another mic uses | Mic colors stay unique |

## Input mapping

The global map is [Input Map and Domain Model](../product/doc-3%20-%20Input-Map-and-Domain-Model.md); the shell owns Back. Mic check is out for now (decision bd-snq), so Menu does nothing here.

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Previous / next row | D-pad Up / Down | Up / Down | Hover |
| Change a value | A, then D-pad Left / Right, then A (B cancels) | Enter, Left / Right, Enter (Esc cancels) | Click − / + or ‹ ›, click a segment or toggle |
| Flip a toggle, start adjusting a value, run a button, open a row | A | Enter | Click |
| From the rows to the sections | B or D-pad Left on any row, while nothing is being adjusted | Esc or Left the same way | Click a section |
| From the sections to the rows | D-pad Right or A | Right or Enter | Click a row |
| Previous / next section | LT / RT | PgUp / PgDn | Click a section |
| Remove the focused song folder | X | F | The row's remove button |
| Back to the Library | B in the sections | Esc in the sections | Back button, right-click |

Rules:

- **Edit mode** ([UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md) §5 rule 3, product owner 2026-11-15). A on a focused slider, stepper, picker, segmented or color starts adjusting it. Left/Right change it and save at once, A finishes, B saves the old value back. A slider or stepper at its end stays there.
- **Left to the sections.** Left goes to the sections from every row, value rows included, since the arrows only change a value while it is being adjusted. B goes there too.
- **Back, one level at a time:** in the input chooser or a confirm dialog → closes it; on the mic page → the Mics list, focus on that mic; on a row → the sections, focus on the current section; in the sections → Library, keeping section and row for the session. This refines the shell rule "Back on Settings → Library", and costs one extra press from a row.
- **Moving in the sections switches the section** as focus moves, and the rows column shows it at once. Focus stays in the sections until Right or A.

**Hint bar**, in order:

| Focus | Hints |
| --- | --- |
| Sections | Ⓐ Open · LT/RT Section · Ⓑ Library |
| Slider, stepper, picker, segmented, color | Ⓐ Adjust · LT/RT Section · Ⓑ Back (while adjusting: ◀▶ Adjust · Ⓐ Done · Ⓑ Cancel) |
| Toggle | Ⓐ Turn on / Turn off · LT/RT Section · Ⓑ Back |
| Mic row, Add a mic | Ⓐ Open · LT/RT Section · Ⓑ Back |
| Action row | Ⓐ (its label: Calibrate latency, Add folder, Rescan library, Remove mic) · LT/RT Section · Ⓑ Back |
| Song folder | Ⓧ Remove · LT/RT Section · Ⓑ Back |
| Mic page | as above, with Ⓑ Mics |

On rows, Ⓑ Back means "to the sections".
| Calibrate latency | Prepare: Ⓐ Start · Ⓑ Close. Measuring: Ⓑ Cancel. Results: Ⓐ (focused button) · Ⓑ Close |
| Input chooser, on Interface | Ⓐ Adjust · Ⓑ Close (while adjusting: ◀▶ Interface · Ⓐ Done · Ⓑ Cancel) |
| Input chooser, on the grid | ◀▶ Input · Ⓐ Add mic (Use this input) · Ⓑ Cancel |
| Input chooser, on a button | Ⓐ (its verb: Find by singing, Stop listening, Add mic) · Ⓑ Cancel |
| Confirm dialog | Ⓐ (focused option) · Ⓑ Cancel |

## Focus

- **Initial focus on entry:** the first row of Mics, the first time. After that, the section and row last focused in this session.
- **Regions:** sections ↔ rows, as in Input mapping. The help panel isn't focusable. The header isn't in the focus graph (shell rule).
- **Focus memory:** each section remembers its focused row for the session. Leaving the mic page returns to that mic's row.
- **When the focused item disappears:** a removed mic or folder moves focus to the next row, or the previous when it was last, or Add a mic / Add folder. A mic page whose mic is removed elsewhere returns to the Mics list.
- **Loops:** only pickers wrap. Rows, sections and the color grid don't.
- **Mouse:** hover moves the logical focus without a ring and never scrolls the rows (screen rule).

## Scaling with players and mics

- **Mics:** 0 to 12 mics (one per color). Each mic is one row; about 7 rows fit at 1080p, so 7 or more mics scroll, with Add a mic and Calibrate latency always last. Calibration shows one row per interface, not per mic, so 8 mics on two interfaces are two rows. Settings has no players, so party size doesn't matter.
- **Many inputs:** the input chooser shows one interface at a time, 16 inputs per row: 1 to 32 inputs fit without scrolling. An interface with more than 32 adds rows and the grid scrolls by row, keeping the selected cell in view.
- **Many song folders:** the rows scroll, with Add folder and Rescan library always last. About 6 folders fit at 1080p with them.

## States

| State | What shows |
| --- | --- |
| No mics | Mics shows a `Notice` "No mics yet. Add one to sing with it." above Add a mic, which has focus. |
| Mic missing | Its row: crossed `MicTag`, "Not connected" in `--ink-muted`. The mic page shows the same, with its settings still changeable. |
| Mic needs identifying | Its row: ringed `MicTag` and "Needs identifying". Help: "Open it and choose its input." |
| No free inputs | Input chooser: "No free inputs. Plug in a mic, then try again." |
| Calibration with no connected mics | The Calibrate latency row is dimmed; A shows a toast "Add a mic first." |
| No song folders | `Notice` "No song folders yet. Add the folder your songs are in." above Add folder, which has focus. |
| Scanning | Rescan library row: "Scanning… 1,240 songs", and A does nothing; folder counts update as songs are found. Scanning runs in the background; leaving Settings doesn't stop it. |
| Saving fails | The value returns to the stored one and a toast says "Couldn't save that setting." |
| Folder can't be added | Toast: "Couldn't add that folder." |

**Confirm dialogs** (focus on Cancel):

- Remove mic: "Remove Mic 2? Its color and settings are lost; the input can be added again." · Remove mic · Cancel
- Remove song folder: "Remove ~/Music/Karaoke? Its 312 songs leave the library. The files stay on disk." · Remove folder · Cancel

## Copy

- Sections: "Mics", "Audio", "Gameplay", "Display", "Library", "About".
- Rows: "Mic 1" … "Add a mic", "Calibrate latency", "Input", "Color", "Input level", "Latency", "Remove mic"; "Music volume", "Singers", "UI sounds"; "Lanes", "Line rating messages"; "Music videos", "Window mode", "Reduce motion"; "Song folders", "312 songs", "Default", "Add folder", "Rescan library"; "Version".
- Values: "Easy", "Normal", "Hard"; "Per part", "Per mic"; "Windowed", "Fullscreen"; "Input 1"; "Off"; "45 ms"; "Not connected", "Needs identifying"; color names as in the design system ("Red", "Blue", …).
- Help lines (one per row, shown in the help panel):
  - Mic row: "USB Audio Device (2), input 1. Open it to change its color, level or latency."
  - Add a mic: "Choose a free input, or sing into the mic to find it."
  - Input: "The interface and input this mic is plugged into."
  - Color: "Pick the color of the ring on this mic."
  - Input level: "How loud this mic is, for scoring and through the speakers. Raise it if this mic barely moves the meter when you sing."
  - Calibrate latency: "Measure how late every mic hears the music, so your singing lines up. Takes about 10 seconds."
  - Latency: "Set by Calibrate latency. Change it only if your singing still shows up early or late. Shared by every mic on USB Audio Device (2)."
  - Remove mic: "The input becomes free again."
  - Music volume: "How loud the song plays. The guide vocal is set on Get Ready and in the pause menu."
  - Singers: "How loud the mics are through the speakers while you sing. 0 turns them off. Each mic's Input level sets it apart from the others."
  - UI sounds: "Sounds when you move around and choose."
  - Lanes: "One lane per part of the song, or one per mic."
  - Line rating messages: "Good, Great! and Perfect! after each line."
  - Music videos: "Play a song's video behind the lyrics when it has one."
  - Window mode: "Fullscreen covers the whole display, without borders."
  - Reduce motion: "Fewer animations and no zooming focus."
  - Song folder: the full path as the title, then "312 songs. Press X to remove the folder." (F with a keyboard).
  - Add folder: "Pick a folder with UltraStar songs. Its subfolders are included."
  - Rescan library: "Look for songs added, changed or removed in your folders."
  - Library section, with focus in the sections: "The folders your songs come from. The app's default folder is ~/Music/Encore."
- Input chooser: "Add a mic", "Change input", "Choose the interface and input your mic is plugged into.", "Interface", "30 of 32 free", "Input 5", "Find by singing", "Listening… sing into the mic", "Found X-USB Mixer · Input 17", "Add mic", "Use this input".
- Calibrate latency: "Calibrate latency", "Hold every mic close to a speaker. The app plays 8 clicks, which takes about 10 seconds.", "Start", "Listening…", "42 ms", "Looks good", "Didn't hear the clicks clearly. Move the mic closer to the speaker.", "Save", "Try again", "Calibrated", "Not calibrated".
- Toasts and dialogs: as in States, plus "That folder is already in your library." and "Add a mic first."
- Accessible names: "Settings sections", "Mic 2, USB Audio Device (2), input 2", "Remove folder Karaoke".

## Removals

- `ConsoleSettingsDeck.tsx`, its route in `LegacyScreenRouter`, and with it the router's last legacy route. Its "Players & Profiles" section is dropped: profiles come in Phase 5, and its players were only names in the frontend.
- `default_latency_ms`, `count_in_beats`, `ui_sfx_muted` from settings, `useSettings` and the bindings.

## Changes to other documents

Applied on 2026-11-07, when this spec was approved, except where noted.

| Document | Change |
| --- | --- |
| [UX Concept](../product/doc-1%20-%20UX-Concept.md) §5.7, §9 | Points to this spec for the Phase 2 screen. No Quit in the app; About holds the version. Latency calibration is in Mics, for every mic at once, with mics near the speaker (§5.1 First run step 3 too). Audio: guide vocal only in the pause menu. Display: Window mode. Mics: change a mic's interface and input. Mics: per-device latency is set on the mic. Audio: UI sounds at 0 are off |
| [Shell spec](doc-8%20-%20Shell-Screen-Spec.md) | "Quitting lives in Settings › About" becomes: quitting is the window's close button. Settings hint bar per this spec. LT/RT switch Settings sections. Back in Settings goes to the sections first, then to the Library |
| [Sing spec](doc-26%20-%20Sing-Screen-Spec.md) | "Settings until Phase 4": the Lanes row is in this screen, not a temporary row |
| [Design System](../design/doc-6%20-%20Design-System.md) | `MicColorPicker`, `InputGrid`, `ConfirmDialog`, `SettingRow` `detail`, `opens`, `lead` and `sub`, the `folder` icon, `SideNav` takes LT/RT, as planned |
| [Roadmap](../product/doc-2%20-%20Roadmap.md) | Phase 4 adds to Settings rather than building it. The latency test moves to Phase 2 |
| bd-p4.3 (Latency test spec) | Closed when this spec is approved: the latency test is specified here. First run (bd-p4.4) reuses the overlay |
| `AGENTS.md` | This spec in the approved list. Settings leaves the legacy list in the ticket that deletes `ConsoleSettingsDeck`, because until then it describes the code as it is |
| Legacy and superseded: doc-16, doc-22 | Point to this spec |

## Decisions (2026-11-07)


1. Phase 2 has six sections: Mics, Audio, Gameplay, Display, Library, About (only the version for now). No Quit: the window's close button quits. Controls waits for a later ticket, and Song sources and Players come with Phases 3 and 5. *(product owner, 2026-11-07: no Controls and no Quit)*
2. Mics are fully managed here: list with live level, add by choosing interface and input, change a mic's input, color, input level, latency per device, remove. *(product owner, 2026-11-07)*
3. The global latency setting is removed; each device's latency is set on its mics. *(product owner, 2026-11-07)*
4. The spec comes with an interactive prototype. *(product owner, 2026-11-07)*
5. Each mic opens a page instead of all mic settings being rows in the list, so the Mics list stays one row per mic.
6. UI sounds is one slider where 0 is off; the separate mute setting goes. Guide vocal is set in the pause menu *(product owner, 2026-11-07)* and on Get Ready *(2026-11-09, [Get Ready spec](doc-29%20-%20Get-Ready-Screen-Spec.md))*, never here.
7. Add folder uses the system folder dialog, which needs a mouse or keyboard. That's fine: folders are set up once, and the app already has a default folder (`Music/Encore`). *(product owner, 2026-11-07)*
8. Difficulty is per singer on Get Ready, where a new slot starts on Normal, so Settings has no Difficulty row and `default_difficulty` goes *(2026-11-09, [Get Ready spec](doc-29%20-%20Get-Ready-Screen-Spec.md) decision 26)*. Until Get Ready is built, the row stays in the app.
9. Back goes one level at a time: rows → sections → Library. Left can't always reach the sections, because it changes values.
10. Window mode is Windowed or Fullscreen; fullscreen is always borderless. *(product owner asked for window options, 2026-11-07)*
11. No output device choice in Phase 2: the app follows the system default. It stays in the concept for later, for setups where the default isn't the speakers the party hears (a headset for calls while the TV plays over HDMI, or a virtual device for streaming).
12. Interface and input are chosen in one dialog with a grid of input cells, so 32 inputs fit. Find by singing is a button there, for any interface. *(product owner, 2026-11-07: no long input lists; keep a button that detects singing)*
13. Latency is calibrated in this screen, for every mic at once, by holding the mics near a speaker while the app plays clicks. The latency test spec (bd-p4.3) is absorbed into this one. *(product owner, 2026-11-07)*
14. Song folders are setting rows with a folder icon tile, the full path (the folder's own name brightest) and the songs found there under it. Add folder and Rescan library are action rows after them; no row repeats its label in a button. *(product owner, 2026-11-07)*
15. Input level ranges 10–200 %. Calibration clicks play at the music volume, at least 50 %. *(product owner, 2026-11-07)*

## Open questions

None.
