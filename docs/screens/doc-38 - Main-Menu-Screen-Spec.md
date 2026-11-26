---
id: doc-38
title: Main Menu Screen Spec
type: specification
created_date: '2026-11-21T12:00:00Z'
updated_date: '2026-11-21T12:00:00Z'
tags:
  - spec
  - approved
---
# Screen: Main Menu

**Status:** built (`apps/desktop/src/components/main-menu/MainMenuView.tsx`, container `MainMenuScreen.tsx`) · **Design:** the workbench prototype `/?workbench=main-menu` (pins `mm-ready`, `mm-few-covers`, `mm-first-run`) and the flow, which starts here.

**Prototype:** `apps/desktop/src/workbench/prototypes/main-menu/`. The chosen look is the *Stage* exploration; the Marquee, Split and card explorations and their frames were deleted (Spec Process, "Prototypes and the workbench").

**View props:** `MainMenuViewProps`: `covers` (cover image URLs of the library's songs), `appVersion`, `emptyLibrary`, `initialFocus`, `still`, `onFocusChange`, `onSing`, `onSettings`, `onQuit`.

## Purpose

The first screen the app opens on and its root. The brand is the statement; the choices are few. One way to sing for now, so there is one main button.

## Layout (1080p)

- `<Stage>` + `<Screen variant="reduced">`: no top line, the hint bar at the bottom.
- **Background:** a wall of the library's covers, ten columns, tilted as one block in perspective (30° lean, −10° turn), each column drifting slowly up or down at its own speed and looping without a seam. A column holds three copies of its tiles and moves by exactly one copy, so there is never an empty tile, even where the tilt shows plane beyond the screen's edge. A cover that fails to load is dropped. A dark veil keeps it a backdrop: darkest behind the logo, clearest in a ring around it, fading to the stage black at the edges. The stage's grain lies over it. With no covers (an empty library) there is no wall, only the stage and the spotlight.
- **Logo:** the Encore spotlight symbol (280 px) over the wordmark (230 px, 800, −0.015 em), centered, on a dark halo so the symbol reads against the covers.
- **Buttons**, one centered row 72 px under the wordmark: **Sing** (the one ivory main button, 108 px high), **Settings** and **Quit** (84 px, `raised-2`), each with its icon and its name.
- Hint bar: Choose, Open; the app version at the right.

## Components

| Region | Component(s) |
| --- | --- |
| Screen, hint bar | `Screen` (`reduced`), `HintBar` |
| Buttons | `enc-btn` pills with `Icon` (`play`, `gear`, `close`) |
| Background | `CoverWall` (in the View), the stage grain (`--enc-grain`) |

New components needed: none.

## Data from Rust

Nothing new. The container takes the song list the shell already loads, uses up to 60 distinct covers in library order (so the wall is the same on every launch until the library changes), and the app version from Tauri. Quit closes the main window; Rust's `ExitRequested` handler then does the orderly shutdown (stems worker, plugins).

## Transitions

The move between the menu and the screens it opens is one overlapping motion (440 ms), not a cut. The app changes route at once; the shell (`RouteTransition`) draws the screen being left once more, inert, for the length of the move.

- **Going in** (Sing, Settings): the menu plays out on top, the wall zooms in (scale 1.45 to 2.3), the logo lifts away and the buttons sink, all fading, while the whole layer crossfades into the screen arriving underneath, which rises from 94% to 100%. Nothing goes to black.
- **Coming back** (Back from the Library or Settings): the screen being left fades and shrinks away on top, while the menu arrives underneath: the wall zooms back out to its place, then the logo and buttons settle in. The wall keeps drifting through both: a menu drawn again for the move starts its columns at the same moment, so the wall never jumps.
- **Quit** has no next screen: the wall zooms in and the stage goes to black over 320 ms, then the window closes.
- **Other moves** keep the plain 340 ms fade-in (the shell wraps each route group in `.enc-screen-in`). Library, Get Ready and Sing are one group, so moving among them doesn't replay it; the song stage glides between those itself.
- Reduce motion turns all of it off.

## Input mapping

| Action | Pad | Keyboard | Mouse | Result |
| --- | --- | --- | --- | --- |
| Move | ◀ ▶ (or ▲ ▼) | arrows | hover | Moves focus through Sing, Settings, Quit |
| Open | Ⓐ | Enter | click | Sing → Library, Settings → Settings, Quit → closes the app |
| Back | Ⓑ | Esc | | Nothing: this is the root |

## Focus

- Focus starts on **Sing**; with an empty library (nothing to sing) it starts on **Settings**.
- The last focused button is kept for the session, like the other screens.
- One ivory focus ring; hover moves focus without drawing it.

## States

- **Library with covers:** the wall as above. Fewer covers than the wall holds: they repeat.
- **Empty library / first launch:** no wall, focus on Settings.
- **Reduce motion** (Settings, or the OS): the wall holds still.
- **Quit fails:** a toast says to use the window's close button.

## Copy

Sing · Settings · Quit. No tagline, no status. Hints: Choose, Open (Quit on the Quit button).

## Open questions

- Which covers the wall shows once libraries are large (most recent, random, favorites). Now: library order.
- The wall decodes about 180 full-size cover images. Small thumbnails should replace them, and the wall could drop duplicates beside each other.

## Decisions

1. **The app opens on the main menu** (2026-11-21, product owner). Library and Settings are reached from it.
2. **Settings moved here from the Library's top line.** The Library keeps its Get songs pill (and Menu).
3. **There is a Quit button** (2026-11-21, product owner), which replaces "no Quit in the app". The window's close button still quits.
4. **Back on the Library goes to the main menu;** Back on Settings goes to the main menu; Back on the main menu does nothing.
