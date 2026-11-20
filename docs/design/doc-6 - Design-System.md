---
id: doc-6
title: Design System
type: guide
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - ui
---
# Encore — Design System in Code

The look of Encore: a warm black stage with a soft film grain, ivory type, the song's cover colour on the song card, and a colour for every mic. Bricolage Grotesque for anything big, Inter for the rest. Encore replaced After Hours (decision bd-ve8, "Encore replaces After Hours"). This file covers **how to use it in code**; the rules for when and why are in [UI/UX Guidelines](doc-5%20-%20UI-UX-Guidelines.md).

- Source: [`apps/desktop/src/design-system/encore/`](../../apps/desktop/src/design-system/encore/), imported as `design-system/encore` (or `design-system`, which re-exports it).
- Reference: the workbench (`/` on the dev server), page **Encore**: one frame per screen. The workbench is the only UI source (doc-4).

## Files

| File | What it is |
| --- | --- |
| `encore.css` | **Source of truth** for every visual value: the `--enc-*` tokens on `.enc`, the grain, base styles (buttons, glyphs, hints, tabs, marquee). |
| `kit.css` | Styles of the screen and control components (`enck-` prefix), the name picker, the on-screen keyboard and the Stage. |
| `components.tsx` | `Glyph`, `Hint` (and the `Hint` type), `Marquee`, `TabTrack`, `SearchIcon`, `SortIcon`, `HeartIcon`, `cx`. |
| `kit.tsx` | `Screen`, `ScreenColor` (draws nothing), `Panel`, `SideNav`, `Button`, `IconButton`, `MicTag`, `SettingRow`, `Toggle`, `Slider`, `Picker`, `Stepper`, `MicColorGrid`, `MicColorPicker` (superseded by `MicColorGrid`, kept for the workbench's *Mic color* comparison), `InputGrid`, `HintBar`, `Notice`, `Overlay`, `ConfirmDialog`, `Toast`. |
| `names.tsx` | `NamePicker` (who sings on a mic, Type a name, Remove) and `OnScreenKeyboard` (the letter grid for pad text entry). |
| `stage.tsx` | `Stage` and `StageSizeContext`: the 1920×1080 canvas scaled to the window. |
| `slots.tsx` | `ScreenSlots` and `InSlots`: how a screen draws its pieces into the song stage's frame. |
| `song.ts` | `cardColor()` (the song card's colour) and `minutes()`. |
| `mics.ts` | `MIC_COLORS` (key → hex) and `micColor()`. |
| `icons.tsx` | `Icon`: 24 px stroke icons in `currentColor`. |
| `logic.ts` | `stepMicColor()`, `moveInputGrid()`: pure helpers the controls share. |
| `colorGrid.ts` | `moveColorGrid()`: a step through the mic color grid, skipping taken colors, stopping at the edges. No imports, so `colorGrid.test.ts` runs on plain node. |
| `valueEdit.ts` | `useValueEdit` (adjust/finish/cancel state for value controls) and `adjustHints`. |
| `plugins.css` | Styles for Settings › Plugins (`PluginTile`, `StateChip`, `ChipGroup`, `ValueText`). |
| `plugins.tsx` | Settings › Plugins components and dialogs. |
| `stems.css` | Styles for vocal splitting (`FitMeter`, `ModelChip`, `SplitStatus`, `SuggestionDialog`, `TimePill`, `ActionPill`). |
| `stems.tsx` | Vocal splitting components for Settings › Audio › Vocal splitting and Get Ready (doc-37). |
| `store.css` | Styles for Get Songs (`enck-` prefix): `StoreTile`, `StoreShelf`, `StoreCard`, `JobRow`, `Stars`. |
| `store.tsx` | `StoreTile`, `StoreShelf`, `SeeAllTile`, `StoreCard`, `JobRow`, `Stars`, `StateBadge`, `NoCover`. |
| `index.ts` | Public entry; also loads the bundled faces (`@fontsource-variable/inter`, `@fontsource-variable/bricolage-grotesque`). |
| `../lib.ts` | Not visual: glyph tables (`getGlyph`, `padGlyphs`), the mic colour list, `meterLevel`, `clamp`. |
| `../softBlur.ts` | The soft blur Sing draws a song's cover with when it has no video. |

Screens keep their own CSS next to them with a prefix per screen: `encl-` Library, `encg-` Get Ready, `encs-` Sing, `encr-` Results, `enck-settings-` Settings, `encf-` the song stage frame, `encrs-` the flight into Sing.

## Tokens

All on `.enc` (every screen's root is an `.enc`; a nested `.enc` draws no second ground or grain).

| Token | Value | Use |
| --- | --- | --- |
| `--enc-stage` | `#14110f` | The ground |
| `--enc-ink` | `#14110f` | Text on light surfaces (the song card, ivory buttons) |
| `--enc-ivory` | `#f4efe6` | Main text, the focus ring, the one main button |
| `--enc-panel` | `#1b1714` | Cards on a veil (dialogs, pickers) |
| `--enc-raised` | `#211d1a` | Rows, tiles, pills |
| `--enc-raised-2` | `#2e2925` | A raised thing that is current or one level up |
| `--enc-text` … `--enc-text-off` | `#f4efe6`, `#cfc7bc`, `#a39b91`, `#8c847a`, `#5e5750` | Text, strongest first |
| `--enc-line` / `--enc-rule` | `#6e675f` / `#2e2925` | Outlines of round buttons / dividers |
| `--enc-r-xs` … `--enc-r-card`, `--enc-r-pill` | 6, 9, 12, 16, 20, 28 px, 999 px | Radii |
| `--enc-display` / `--enc-body` | Bricolage Grotesque / Inter (variable, bundled) | Faces |
| `--enc-ease-out` | `cubic-bezier(0.2, 0.8, 0.2, 1)` | Things arriving |
| `--enc-camera` | `cubic-bezier(0.65, 0, 0.25, 1)` | Moves of the whole view (the glide, the flight) |
| `--song` | from `cardColor()` | The song card's colour, set by the screen |

Other hex values live only in `encore.css`, `kit.css`, `mics.ts` and `song.ts`. Screen CSS uses the tokens; the warning yellow (`#ffc23d`), danger red (`#ff6b4a`) and success green (`#2fbf8f`) are the mic palette's own colours.

Tailwind maps the tokens as `enc-*` colours (`bg-enc-raised`, `text-enc-text-3`) and `font-display`; they resolve inside an `.enc` screen. Tailwind is layout glue only.

**No CSS relative colours** (`oklch(from …)`, `rgb(from …)`): the app's macOS webview doesn't draw them. Work colours out in code, as `cardColor()` does. `color-mix()` is fine.

## Ground, grain and the song's colour

- **The ground** is `--enc-stage` everywhere, with a soft grain (`encore.css`, `.enc::before`, the board texture at 42%). There is no song light and no coloured ground.
- **Sing** has no grain and no song colour (`data-bg="plain"`): the cover art isn't on screen there, so nothing for the colour to refer to. Behind the lanes is the song's video, or its blurred cover under a warm veil.
- **The song's colour** appears only on the song card (Library, Get Ready, Results), where the cover is. `cardColor()` lifts the song's screen colour to OKLCH lightness 0.78 with its chroma tripled (at most 0.17), so dark ink reads on it. No screen colour: ivory.

## Mics

A mic's colour and number belong to the mic; the name belongs to the player. `MIC_COLORS` in `mics.ts`: red `#FF6B4A`, blue `#4C7DFF`, green `#2FBF8F`, yellow `#FFC23D`, orange `#FF9A3D`, purple `#9C7BFF`, pink `#FF6FB5`, cyan `#3CC8E0`, white `#F4EFE6`, grey `#A39B91`, mint `#7FE0B8`, magenta `#E05CE0`. Mic numbers are a disc in the mic's colour with ink digits (`MicTag variant="number"`); a missing mic is a dashed outline.

## Focus

One ivory ring (`outline: 3px solid var(--enc-ivory)`, 3 px offset) on the one thing the pad or keyboard is on. The focused element gets the class `is-focus` and the attribute `data-focus`, which the harness counts (`tools/dev-harness/measure.ts`: exactly one, never cut off). With the mouse in use the ring is hidden; hover never draws it. A focused tile in a grid (the Library's covers) lifts and outlines in the song's colour instead of a ring.

## Input glyphs

Every button prompt is a `Glyph`, a `Hint` or a `HintBar` entry; pass an **action**, never a button name, so it follows the pad family and the keyboard (`getGlyph`).

| Shape | Control |
| --- | --- |
| Ring with the letter or symbol | Face buttons (A B X Y, cross circle square triangle) |
| Rounded box | Bumpers, triggers, system buttons (Menu, View), every key |
| Filled ivory | The main action of a hint bar or a button (`kind="filled"`, `Hint main`) |

The glyph says which device it shows (`data-device="key" | "pad"`) and its label (`data-glyph`). Only the shape changes between devices; heights are 28, 30, 32, 34 or 42 px (42 inside a big button, 32 beside the heart) and screens never style a glyph inline (`pnpm harness:screen-rules`). Symbols are drawn SVG on a 24 px grid; no font characters, emoji or brand logos.

## Layout

| Component | Use |
| --- | --- |
| `Stage` | The canvas, scaled so that 1920×1080 fits the window, grown in the longer direction so there are no bars; any spare window shows the warm black. `reduceMotion` mirrors the setting (`enc-reduce-motion`). Every route renders inside one (`shell/NewStageRouter.tsx`). |
| `Screen` | A screen of its own (Settings): top line (back, title, status) → content → `HintBar`, padding 48/96/44 px. Screens with their own layout (Library, Get Ready, Sing, Results) draw an `.enc` root themselves. |
| `SongStage` (`components/song-stage/`) | Library and Get Ready as one frame: top band, content, the card, the hint band. Screens draw into it with `frame` (`InSlots`). |

The hint bar is one slim row (30 px) at the bottom of the safe area: what the input does on the left, screen-wide actions (Key, Preview, Start) on the right.

## Motion

Calm, quick menus; big on moments (entering a song, the flight into Sing, Results).

- **The glide** (Library ↔ Get Ready, `song-stage.css`): the card moves across in 0.62 s on `--enc-camera`; the covers drift out and the singers drift in a short way; the grain drifts a little behind (parallax); bands crossfade in place.
- **The flight** (Get Ready → Sing, `useReadyToSingFlight`): the card shrinks into the title's cover, each singer's row into their score pill, staggered 45 ms; the lanes rise in; about 1.2 s, then the count-in.
- **Arrivals**: shelves slide in from the side they sit on; Results rows rise one after another and scores count up.
- Lifted rows (Get Ready) glide with `translate`, so the lift (`transform`) is never undone mid-move.
- `still` (canvas frames) and Reduce motion switch without moving.

## Components

Highlights; the source is the reference.

- **`SettingRow`**: label (and sub) left, one control right; `opens` adds a chevron, `action` an icon disc, `tone="danger"` a red title. Takes `adjusting`: while set, its focus ring steps back to `--enc-text-3`.
- **Controls** share the Get Ready card's shape: `−  value  +` with 40 px round steps (`Stepper`, `Slider` with an ivory track, `Picker` with dots). `MicColorGrid` is the mic color: a chip (dot and name) that opens a 6 × 2 grid of 56 px dots under the row, with the cursor's name beneath; colors other mics use are darkened and can't be picked, and the current one has an ivory ring and grows 12%. `Toggle` is a pill that turns ivory when on. Value controls take `adjusting`: in edit mode the control lifts into an ivory pill with filled ivory steps and ink glyphs (no transition under Reduce motion). `useValueEdit` manages the adjust/finish/cancel state and `adjustHints` provides *Adjust · Done · Cancel* hints.
- **`Button`**: `primary` is ivory with ink (one per screen, where it commits something), `secondary` warm grey, `ghost` text only, `danger` red.
- **`Overlay`**: a warm veil with blur over the screen, its own input scope; B and Esc close it. Cards on it use `--enc-panel`.
- **`NamePicker`**: names in three columns, Guest, Type a name, Remove from song; typing uses the field on a keyboard and `OnScreenKeyboard` on a pad (Space on Y, Delete on X, Done on Menu).
- **Settings › Plugins** ([Plugins Settings](../screens/doc-32%20-%20Plugins-Settings-Spec.md)) adds `PluginTile` (a plugin's icon or first letter), `StateChip` (On, Off, Unavailable, Error), `ChipGroup` (multiselect chips), `ValueText` (a row's text value with an empty state), `TextEntryCard` (one keyboard-only text field on a card) and `ChoiceDialog` (`ConfirmDialog`'s shape with an ivory first button). Built from the workbench prototype `prototypes/plugins/`.
- **Vocal splitting** ([Stem Splitting Spec](../screens/doc-37%20-%20Stem-Splitting-Spec.md)) adds `FitMeter` (and `stemFit`, four-step level meter and word for measured speed), `ModelChip` (subtitle-sized chip with a 16 px icon), `SplitStatus` (icon, status text, progress bar, percentage and library count), `SuggestionDialog` (title, optional rating line, body lines, "Suggested change" list, optional notice and two buttons), `TimePill` (hourglass and time left) and `ActionPill` (outlined icon + label pill), plus the `split`, `gauge` and `hourglass` icons.
- **Get Songs** ([Get Songs Spec](../screens/doc-33%20-%20Get-Songs-Spec.md)) adds `StoreTile` (cover, state pill, progress foot, letter tile without a cover, placeholder while loading), `StoreShelf` (heading line, a sideways row ending in a See all tile, the focused row's scroll), `StoreCard` (built from the fields a song has, the primary button with progress, the Previewing chip, Versions), `JobRow` (downloads queue row with step, progress bar, error or finished status) and `Stars` (0–5 stars from 0–1 rating).
- **`Toast`**: a dark pill with an icon, lower right inside the safe area (lower left on Get Ready), never focused, 4 s.
