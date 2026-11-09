---
id: doc-6
title: Design System
type: guide
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:44:00Z'
tags:
  - ui
---
# After Hours — Design System in Code

The look of AuraKaraoke: dark like a stage after the house lights go down, one lime light that always shows where you are, and a color for every mic. This file covers **how to use it in code**. The rules for when and why are in [UI/UX Guidelines](doc-5%20-%20UI-UX-Guidelines.md).

- Source: [`apps/desktop/src/design-system/`](../apps/desktop/src/design-system/)
- Reference design system (previews, brand book): https://claude.ai/artifact/SzxthTfULkiG6qjsbYFGZK
- Gallery: `npm --prefix apps/desktop run dev`, then open `http://localhost:5173/?ah-gallery` (dev builds only).

## Files

| File | What it is |
| --- | --- |
| `tokens.json` | **Source of truth** for every visual value (copied from the reference design system). |
| `tokens.css` | Generated CSS custom properties (`--stage`, `--mic-red`, `--space-5`, …) and `ah-text-*` type classes. Don't edit by hand. |
| `after-hours.css` | Component styles (`ah-` prefix), ported from the reference `bundle.css`, plus app-side layout (`.ah-root`, `.ah-stage`, `.ah-screen`). |
| `lib.ts` | Types (`Device`, `PadFamily`, `MicColor`, `MicNumber`, `Song`, `Rating` …), `glyphs`, `padGlyphs`, `getGlyph()`, `micColor()`, `micHex()`, `cx()`. |
| `InputDevice.tsx` | Re-exports `InputDeviceProvider`, `useInputDevice()`, `useDevice()` (moved to `apps/desktop/src/input/` as part of the unified input router). |
| `components/*.tsx` | The components, one file per group. |
| `index.ts` | Public entry. Import everything from here. |
| `Gallery.tsx` | Dev-only visual check of the components. |

### Changing tokens

1. Edit `tokens.json` (keep it in sync with the reference design system; values there win).
2. Run `npm --prefix apps/desktop run tokens` to regenerate `tokens.css` (`apps/desktop/scripts/gen-tokens.mjs`). If you add a color token that screens should use from Tailwind, add its name to the `ah` list in `apps/desktop/tailwind.config.js`.
3. Check the gallery.

## Using tokens outside components

```tsx
// CSS / inline styles
style={{ background: 'var(--surface)', color: 'var(--ink-soft)', borderRadius: 'var(--radius-xl)' }}
style={{ color: micColor(color) }}                    // never index mic colors by player

// Tailwind (layout glue only)
className="bg-ah-surface text-ah-ink-soft rounded-ah-xl gap-ah-5 px-ah-safe-x"

// Type
className="ah-text-title-l"      // screen heading
className="ah-text-body"         // help text
className="ah-text-overline"     // "DIFFICULTY"
```

## Layout

| Component | Use |
| --- | --- |
| `Stage` | The canvas, scaled so that 1920×1080 fits the window, and grown in the longer direction so there are no black bars. Wrap every new screen (or the new-screen router) in one. `reduceMotion` mirrors the in-game setting. |
| `Screen` | Standard anatomy inside the safe area: header (variant: 'full' with tabs slot, 'reduced' with back + title — artist, or 'none') → content → `HintBar`. `hints` is required unless variant is 'none'. |

## Components

Every interactive component takes `focused` (draw the lime ring because *your* focus manager says so) and also shows the ring on `:focus-visible`. Components never move focus themselves; see the focus contract in the guidelines.

### Foundations
| Component | Notes |
| --- | --- |
| `Icon` | 24 px grid, 2.2 px round stroke, `currentColor`. Names in `iconNames`. `play`/`pause` are filled; `heart`/`star` fill with `filled`. Sizes in use: 18 (in-card arrows), 22–26 (chips, nav), 30–36 (buttons, search), 64 (empty states). Decorative unless `label`. Missing an icon? Add its path to the set, same style. `folder` is planned for Settings. |

### Input
| Component | Notes |
| --- | --- |
| `InputGlyph` | Pad button or key cap, see [Input glyphs](#input-glyphs). Pass `action` so the glyph follows the last-used device and pad family. On a lime fill use `tone="onAccent"`. |
| `HintBar` | Bottom legend, 4–6 hints, most important first (confirm, then favorite/search, then navigation, then back). Short verb labels. A hint takes `action`, or `actions` for a pair such as `jumpPrev` and `jumpNext`. `children` = passive status on the right. |

### Input glyphs

This look is decided. Screens use it as it is, and changing it is a design decision of its own, not part of building a screen. The reference is [the glyph sheet](references/input-glyphs/index.html), and `/?ah-gallery` shows the real component.

Shape says which kind of control, the legend says which one:

| Shape | Control | Examples |
| --- | --- | --- |
| Circle | Face button | A, B, X, Y · cross, circle, square, triangle |
| Wide shoulder, rounder toward the outside | Bumper | LB, RB · L1, R1 · L, R |
| Narrower, fully arched on top | Trigger | LT, RT · L2, R2 · ZL, ZR |
| Capsule with a drawn symbol | System button | Menu, View · Options, Create · +, − |
| Circle holding the control | D-pad and stick | D-pad, R-stick |
| Square cap that grows with its word | Key | F, /, Enter, PgUp |

Rules:

1. Every button prompt is an `InputGlyph`, a `HintBar` hint or a `Button` with `action`. Screens never draw their own chip.
2. Pass an action, never a button name, so the glyph follows the pad family. A literal `LT` is wrong on a PlayStation pad.
3. Screens never restyle a glyph. Sizes are `s` 30, `m` 42 and `l` 48; the one tone is `onAccent`. `pnpm harness:screen-rules` fails on inline styles and other heights.
4. All glyphs share one flat surface with no border: `--glyph-fill`, a light translucent fill that picks up the color behind it. Only the shape changes between devices. It reads on the stage, surfaces and screen colors, where doc-24 limits how bright a screen color can get (symbols measure at least 3.9:1 on the brightest ones). On a bright fill it does not read, so a glyph on lime uses `tone="onAccent"`, and a new bright surface needs the same check.
5. Symbols are drawn SVG in `components/input.tsx`, on a 24 px grid with a 2.6 px round stroke. Never use font characters or emoji for a button.
6. No brand logos and no colored face buttons: color means a mic and lime means focus.

Steam and unknown pads show the Xbox set. A new button goes into `padGlyphs` in `lib.ts` and into the shape and symbol tables in `components/input.tsx`, and onto the sheet.

### Actions
| Component | Notes |
| --- | --- |
| `Button` | `primary` (lime) once per screen for the thing the screen is for. `secondary` outline for the alternative, `ghost` for lists of choices. Sizes `m` 64, `l` 84, `xl` 104 (the one start button). Pass `action="confirm"` to put the confirm glyph inside the primary button. Disabled primary says what's missing ("Choose singers first"). |
| `IconButton` | Icon-only button; `label` is required (accessible name). `pressed` makes it a toggle (favorite). Sizes `s` 40, `m` 64 (header back), `l` 84. |

### Navigation
| Component | Notes |
| --- | --- |
| `TabBar` | Category pills with LB/RB (Q/E) glyphs at the ends. 5–8 short labels. Prev/next work from anywhere; changing tab resets grid focus to the first item. |
| `LetterRail` | No longer used by the Library; remove it when nothing else uses it. A–Z jump list. Letters with no songs are disabled and skipped; the focused song's letter is lime. The one control below 44 px, because it's never the only way. |
| `SideNav` | Vertical sections (Settings). Current section is an ink block with a lime icon. Reached with Left or B from a row; LT/RT or PgUp/PgDn switch sections from anywhere on the screen; LB/RB or Q/E always switch top-level tabs. |

### Songs
| Component | Notes |
| --- | --- |
| `SongArt` | Generative cover from the song's `bg`/`fg` (+ `cx`, `cy`, `cs`, `band`). Use real art when licensed. |
| `SongTile` | Browse-grid tile with title and artist. Unfocused covers dim, text doesn't; focused scales to 1.04, with the ring around the cover. Hover only brightens. A favorite shows a white heart, and an empty heart appears only on mouse hover; clicking it toggles without singing. Badges `duet`, `downloading` (0–1; focusable but can't be sung). Memoized. |
| `ShelfBar`, `CoverGrid`, `SectionLabel`, `SongDetailCard`, `ScreenColor`, `JumpFlash` | The Library's components, specified in the [Library spec](../screens/doc-24%20-%20Library-Screen-Spec.md). `ScreenColor` is the one place a screen takes its background from artwork. |
| `SongRow` | List row for search results/recents; match ranges from Rust highlight the match. Favorite heart, dimmed broken state and playing state ([Search Overlay spec](../screens/doc-25%20-%20Search-Overlay-Spec.md), bd-p2.22). Memoized. |
| `Tag` | Song facts and filters: `default`, `outline` (filter off), `light` (filter on), `overlay` (on art). `mics={[1,2]}` for Duet dots. |
| `DifficultyMeter` | 1–5 bars + word. Lime is a value here, so keep it inside a `StatTile`. |
| `StarRating` | 0–5 gold stars (best result). |
| `StatTile` | Overline label + value, a well inside a panel. |
| `PreviewIndicator` | Equalizer "Previewing" while the chorus plays; `playing={false}` freezes it. |
| `ProgressBar` | Song position / downloads. `size="s"` over video. Optional `start`/`end` labels. |

### People & mics
| Component | Notes |
| --- | --- |
| `Avatar` | Neutral initials. **People have no color**; the ring appears only while holding a mic, in the mic's color. Sizes `s` 40, `m` 56, `l` 72. No name = dashed "nobody". |
| `MicTag` | Mic by number + color. `variant="number"` is the round badge (meters, bubbles). |
| `MicCard` | One per connected mic on Who's singing: holder, Part A/B toggle (Duet only), ‹ › to step through people. Empty = "Sits this one out". Grid up to 4 columns; `compact` above 4 mics. Goes with `ReadyLobbyScreen` when Get Ready is rebuilt, if nothing else uses it. |
| `MicSlot` | Get Ready's mic slot: color strip, `MicTag`, singer name ("Guest" for no name) with a `chevron-down`, difficulty word and `MicLevel`; a `close` button on hover and focus; a warn `Notice` when the mic is missing; `lifted` and `dragging` states; `variant="add"` is the dashed *+ Add a mic* tile (planned, [Get Ready spec](../screens/doc-29%20-%20Get-Ready-Screen-Spec.md)). |
| `SingerPicker` | Overlay list: a `Segmented` difficulty row, names (with the `MicTag` of a slot using one), *Type a name*, *Guest*, and a danger *Remove* row. With a pad, *Type a name* turns it into a sheet: field over `OnScreenKeyboard`, shared with Results' *Add a name* (planned, Get Ready). |
| `PlayerChip` | A party member. Shows the mic held (in its color) or "Sang N× this session"; "Hasn't sung yet" is highlighted. `add="Guest"` / `add="New player"` chips end the roster. Memoized. |
| `MicLevel` | Live meter per mic. A silent mic shows an empty track, not a missing row. |
| `PartyStatus` | Header: avatar stack + player count (opens player management), and one level bar per connected mic. |
| `MicStrip` | One dot per configured mic with its number; connected / missing (with cross) / needs identifying (pulsing ring), live level when listening. Sizing: 40 px up to 8, down to 28 px at 12, grows left beyond. Whole strip is one click target opening Mic check. |

### Controls
| Component | Notes |
| --- | --- |
| `Segmented` | Mutually exclusive choices. `tone="light"` for modes, `tone="accent"` (lime) for a tuned value like difficulty. Optional per-option `description`. |
| `Toggle` | On = lime track. `label` required. |
| `Slider` | −/+ stepper, 0–100 in steps of 10 by default, no drag. Fill turns lime while its row is focused. |
| `Picker` | ‹ value › for 2–5 named options, with position dots. Wraps. |
| `SettingRow` | Label left, one control right. One row focused; up/down between rows, left/right changes the value in place. Help goes in a side panel. Optional `detail` (text right, `ink-soft`), `opens` (adds the `forward` icon), `lead` (icon tile or `MicTag` before the label) and `sub` (a second line), and an action form: leading icon and label only (planned, [Settings spec](../screens/doc-27%20-%20Settings-Screen-Spec.md)). |
| `MicColorPicker` | ‹ swatch + color name ›, 12 mic colors, no dots, wraps, skips colors other mics use (planned, Settings). |
| `InputGrid` | An interface's inputs as numbered 56 × 64 cells, 16 per row, each with a thin live level; free, selected, used (mic color dot, dimmed) and lit states (planned, Settings). |
| `SearchField` | 104 px search input; keyboard types directly. Shows the match count, with a close button in the keyboard and mouse layout (bd-p2.22). |
| `KeyButton` | On-screen keyboard key, with a compact 72 px size for search (bd-p2.22). Wide keys show the pad shortcut glyph (LT = 123/ABC, RT = Space, X = Delete). |
| `OnScreenKeyboard` | 4-row, 9-column alphabetical grid with letters and digits layers (planned, bd-p2.22). |

### In song

Components for the [Sing spec](../screens/doc-26%20-%20Sing-Screen-Spec.md):

| Component | Notes |
| --- | --- |
| `ScoreCard` | One per active mic in a single row. Mic color strip and number chip, name, score, and the rating word beside the score, never over the name. No rank or avatar. A narrow form from 5 mics, and a "Not scored" state. Memoized. |
| `RatingPop` | Perfect! (gold) · Great! / Good (ink), as plain words. No word for a weak line. Pops over 600 ms and stays 1.6 s. |
| `HighwayCanvas` | The production lanes in one canvas: notes with syllables, bands per mic, color-only pointers, sparks. Per part or per mic (planned, bd-p2.23.3). |
| `SongOverview` | The whole song on a thin strip, with a click target to jump (planned, bd-p2.23.3). |
| `VideoBackdrop` | The whole video, fitted and never cropped, over a soft blur. The song's blurred cover when there's no video (planned, bd-p2.23.3). |
| `SkipPrompt` | The confirm glyph and label on a dark pill, while a skip is offered. |
| `Stepper` | A signed value with arrows, for Key. |
| `SoundRow` | An inset row on `card-veil`: label and note on one line over a `Stepper` or `Slider`, or the preview's play/pause glyph in a circle with `PreviewIndicator` bars. Used on Get Ready's Sound card (planned, Get Ready). |
| `PitchLane` | Gallery reference only. |
| `LyricLine` | No box, a dark edge on the text, current line with a lime syllable wipe, next line small, 3-dot lead-in. Sizes depend on the layout. |

### Surfaces
| Component | Notes |
| --- | --- |
| `Panel` | `surface` card, 2 px `line` border, 32 px corners. `tone="sunken"` for a darker well with an overline `label`. |
| `Menu` | Modal action list (pause menu). Primary item focused on open. Order: continue → change this song → leave. Rows can hold a `Stepper` or `Slider`, with a note line under them. `scrim` dims behind; B/Esc closes. Built on `Overlay`. |
| `Overlay` | Modal container with scrim, its own focus scope (`ScopeProvider`), B/Esc close, gives focus back on close. Generalises `Menu`. |
| `ConfirmDialog` | `Overlay` with one sentence naming what's lost, a danger button and Cancel; focus starts on Cancel (planned, Settings). |
| `Toast` | Non-blocking bottom-right notification inside safe area, 4 s, never takes focus. Suppressed during Sing. |
| `EmptyState` | Icon + what happened + what to do. Never blame the player. |
| `Notice` | Inline `warn`/`info` next to what it's about. Say what will happen. Never blocks Start. |

## Differences from the reference bundle

The reference components are React 18 globals (`window.AfterHours`). Here they are typed ES modules for React 19 with the same class names and markup, plus:

- `InputDeviceProvider` & `useInputDevice`: Moved to `apps/desktop/src/input/` (integrated with the input router, Rust gamepad events, repeat timers, and scope stack). Re-exported from `design-system` for backward compatibility. Glyph components read the last pad or keyboard used from context; `device` props are optional overrides.
- `Button` gained `action` (glyph from the last pad or keyboard used) next to the literal `glyph`.
- `SongTile`, `SongRow`, `PlayerChip`, `ScoreCard` are `React.memo`.
- `ScoreCard` formats numbers in the player's locale (reference: en-US).
- `Stage` and `Screen` (layout) are app-side additions.
- Global `body` styles were dropped so legacy screens are unaffected; styles apply inside `.ah-root`.
- App components that draw a mic color take an explicit `color: MicColor` prop next to `mic`, while reference previews pick a sample color from the mic number.

If the reference design system changes, port the change here (tokens first), keeping these differences.
