---
id: doc-8
title: Shell Screen Spec
type: specification
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - spec
  - approved
---
# Screen: Shell (global frame)

> The frame around every screen: header, hint bar, overlays and toasts. Derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md) §4 and §5.8, input map from [Input Map and Domain Model](../product/doc-3%20-%20Input-Map-and-Domain-Model.md). Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md).

## Encore (2026-11-15)

The shell renders every route inside the Encore `Stage` (doc-6). Where the text below describes the After Hours look (the lime focus ring, the screen-colour ground, dimmed tiles, After Hours components and sizes), this section wins; behaviour not mentioned here is unchanged.

- **The song stage:** Library, Get Ready and Sing render on one stage (`components/song-stage/SongStageScreen.tsx`), so moving between them plays instead of cutting. Sing on Library **glides** the song card to the left while the covers give way to the singers; Back on Get Ready glides it back. Start on Get Ready **flies** the card into the title's cover and each singer's row into their score pill, then the count-in starts. With Reduce motion the screens switch without moving. Library stays mounted under Get Ready (its preview stops); Get Ready stays until it has glided out or the flight has landed.
- **Routes and Back are unchanged:** the state machine, the routes and the Back contract stay as below; the stage only reads the route.
- **Results** renders inside the Stage like every other screen; there is no legacy router.
- **Search** is part of the Library (doc-24); the Library no longer opens the search overlay.
- **The main menu** ([Main Menu spec](doc-38%20-%20Main-Menu-Screen-Spec.md)) is where the app opens. **Library** and **Settings** open from it; **Get songs** opens from the Library with Menu (M) or its pill. Settings is no longer in the Library's top line.
- **Toasts** are Encore toasts inside the Stage, lower right in the safe area (lower left on Get Ready), at most three, 4 s.

**Status:** approved 2026-11-02 · planned (`apps/desktop/src/shell/`, bd-p1.11 + bd-p2.3) · **Design:** not designed — built from guidelines

## Purpose

Always show where you are, which mics are ready, and what the buttons do right now. The frame never competes with the screen's content and is gone while singing.

## Layout (1080p)

Everything inside `<Stage>`, within the safe area (96 px left/right, 56 px top, 44 px bottom), so the content width is 1728 px.

Three header variants, one per kind of route:

| Variant | Routes | Contents |
| --- | --- | --- |
| **Full** | Get songs, Settings | Tabs left · status right |
| **Library top line** | Library | Shelves left · sort, Search and Settings right; no tabs or status. See the [Library spec](doc-24%20-%20Library-Screen-Spec.md) |
| **Reduced** | Get Ready, Results | Back button + song title — artist left · status right. Get Ready shows "Who's singing?" instead of the song and no status (no mic strip, no Mic check: decision bd-snq; [Get Ready spec](doc-29%20-%20Get-Ready-Screen-Spec.md)) |
| **None** | Sing | No header and no hint bar; the pause overlay brings its own hints |

```
safe-top 56
┌──────────────────────────────────────────────────────────────────────────┐
│ ◖LB  LIBRARY  Get songs  Settings  RB◗      Session · 5   ①②③④   ↓ 2    │ header 88
├──────────────────────────────────────────────────────────────────────────┤ 32
│                                                                          │
│                              screen content                              │
│                                                                          │
├──────────────────────────────────────────────────────────────────────────┤
│ Ⓐ Sing  Ⓧ Favorite  Ⓨ Search  ⓁⓉⓇⓉ A–Z  ⧉ Sort  ☰ Mic check            │ hint bar
└──────────────────────────────────────────────────────────────────────────┘
safe-bottom 44                                                safe-x 96 ↔
```

**Header (88 px high, full content width)**

| Region | Width (1080p) | Component | Notes |
| --- | --- | --- | --- |
| Tabs (full) | auto, ≤ 760 px | `TabBar` with LB/RB glyphs at the ends | Replaces the screen title on top-level routes. Until Phase 3 only "Library · Settings" are shown. |
| Back + title (reduced) | rest of the row | `IconButton` back (m, 64 px) + `title-l` "Song title — Artist", one line, ellipsis | The back button is for the mouse; B / Esc do the same. |
| Free middle | flex | — | Empty. The mic strip may grow into it with more than 12 mics. |
| Session chip | auto | `SessionChip` (Phase 5) | Hidden until Phase 5. "Session · 5"; opens Players. |
| Mic strip | fixed 420 px | `MicStrip` | See below. |
| Download badge | auto | `DownloadBadge` (Phase 3) | Hidden until Phase 3, and hidden while no download is active or failed. "↓ 2"; opens the Downloads tray. |

Status order, right to left: download badge, mic strip, session chip. Gaps 24 px (`space-5`).

**Mic strip.** One dot per configured mic, in mic-number order, in the mic's chosen color with its number on it (`MicTag variant="number"`).

| State | Look |
| --- | --- |
| Connected | Filled dot, number on it |
| Missing | Outlined dot with a cross, number still shown |
| Needs identifying | Dot with a pulsing outer ring (static ring under reduced motion) |
| Listening screens (Settings › Mics, Mic check) | Connected dots also show a live level: a thin bar under each dot, from `mic_levels` |
| No mics configured | The whole strip is one warn-toned chip: Menu glyph + "Set up mics" |

Up to 8 dots render at full size (40 px). From 9 mics on, dots shrink to fit the 420 px (down to 28 px at 12 mics); beyond 12 the strip grows left into the free middle. The number stays on every dot. The whole strip is one click target that opens Mic check.

The header never takes its own mic lease: levels show only while the screen underneath holds one (concept §4, bd-p1.5).

**Hint bar.** `HintBar` pinned at the bottom, 4–6 hints in this order: the screen's confirm action, secondary / search, jumps / sort, Mic check, Back. Back is left out where it does nothing (Library). Tab switching isn't listed: the `TabBar` shows its own LB/RB glyphs.

**Primary action.** The shell has none of its own; the lime action belongs to the screen.

## Components

| Region | Component(s) |
| --- | --- |
| Frame | `Stage`, `Screen` (needs a `tabs` slot for the full header and a reduced variant) |
| Tabs | `TabBar` |
| Mic strip | `MicStrip` (new, from `MicTag`; replaces the avatar stack in `PartyStatus`) |
| Session chip | `SessionChip` (new, Phase 5) |
| Download badge | `DownloadBadge` (new, Phase 3) |
| Hint bar | `HintBar`, `InputGlyph` |
| Overlays | `Overlay` (new, generalises `Menu`: scrim, focus scope, B/Esc close) |
| Confirm dialog | `Overlay` + `Button` ×2 |
| Toasts | `Toast` (new) |

New components needed: `MicStrip`, `Overlay`, `Toast` and the `Screen` header variants in bd-p2.3; `DownloadBadge` with Phase 3, `SessionChip` with Phase 5.

**Data from Rust**

| Data | Source | Used for |
| --- | --- | --- |
| Configured mics: number, color key, state (connected / missing / needs identifying) | `mics_list`, `mics_changed` (bd-p1.5) | Mic strip dots |
| Live levels | `mic_levels` while the screen holds a lease (bd-p1.5) | Level bars on listening screens |
| Active + failed download count | Phase 3 | Download badge |
| Session line-up size | Phase 5 | Session chip |

Gap for bd-p1.5: `mics_changed` currently carries `connected: bool`; the strip needs the three-way state including *needs identifying*.

## Input mapping

The global map is [Input Map and Domain Model](../product/doc-3%20-%20Input-Map-and-Domain-Model.md); the shell owns these:

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Previous / next tab | LB / RB | Q / E | Click a tab |
| Open Mic check | Menu | M | Click the mic strip |
| Back | B | Esc (Backspace outside text fields) | Back button, right-click |
| Open Players (Phase 5) | — (from Settings › Players and Get Ready's singer picker) | — | Click the session chip |
| Open Downloads tray (Phase 3) | — (from Get songs) | — | Click the badge |

Rules:

- **The header is not in the focus graph**, except the Library's top line, which its spec defines. Up from the top row of content does nothing. Tabs switch only with LB/RB · Q/E · click; the mic strip opens only with Menu · M · click.
- **Tabs don't wrap.** LB on the first tab and RB on the last do nothing.
- **Back** pops the top overlay first. With no overlay: on Settings or Library → the main menu; on Get songs → Library; on the main menu → nothing (it is the root); on Get Ready → where it was opened from: the Library, or search with its query; on Results → Library (same as *Back to library*). No exit by Back; quitting is the main menu's Quit button or the window's close button. In Settings, Back goes from a row to the sections first ([Settings spec](doc-27%20-%20Settings-Screen-Spec.md)).
- While an overlay is open, LB/RB/Q/E and the screen's shortcuts go to the overlay, never to the screen underneath.

**Hint bar per route** (the screen specs refine their own rows; this is the frame's default):

| Route / overlay | Hints, in order |
| --- | --- |
| Library | Ⓐ Sing · Ⓧ Favorite · Ⓨ Search · LT/RT A–Z · ⧉ Sort · ☰ Mic check |
| Library, empty | Ⓐ (focused button's verb) · ☰ Mic check |
| Get songs (Phase 3) | See the [Get Songs Spec](doc-33%20-%20Get-Songs-Spec.md) (doc-33), "Input mapping": it's reached from the Library's *Get songs* pill on Menu, not a tab |
| Settings | Per focused row, see the [Settings spec](doc-27%20-%20Settings-Screen-Spec.md): ◀▶ Change or Ⓐ (verb) · LT/RT Section · ☰ Mic check · Ⓑ Back |
| Get Ready | Per focus, see the [Get Ready spec](doc-29%20-%20Get-Ready-Screen-Spec.md). On a slot: Ⓐ Singer and difficulty · Ⓧ Pick up · Ⓨ Remove · Ⓑ Back. No Mic check |
| Sing | none |
| Pause overlay | Ⓐ Select · Ⓑ Resume |
| Results | Ⓐ (focused action) · ☰ Mic check · Ⓑ Back to library |
| Search overlay, on-screen keyboard | Ⓐ Type · Ⓧ Delete · RT Space · LT 123 or ABC · LB/RB Cursor · Ⓑ Close |
| Search overlay, results | Ⓐ Sing · Ⓧ Favorite · LT/RT Page · Ⓨ Ⓑ Keyboard |
| Mic check overlay | Ⓐ (focused action) · Ⓑ Close |
| Confirm dialog | Ⓐ (focused option) · Ⓑ Cancel |

Glyphs follow the last input used. For mouse users the bar shows the same labels without glyphs where an action has a visible control.

## Focus

- **Initial focus on entry:** owned by each screen; the shell never holds focus.
- **Focus order / regions:** header excluded. Content region, then overlays as their own focus scope.
- **Focus memory:** each tab keeps its focus, scroll, filters and sort for the session (concept principle 7). Switching tabs restores them; it doesn't reset.
- **Overlays:** one at a time, plus a confirm dialog on top of it. An overlay takes focus on open and gives it back to exactly where it was on close. Opening another overlay from inside one **replaces** it; Back then returns to the screen underneath, not to the replaced overlay. Menu in Mic check closes it. A confirm dialog blocks every other overlay until answered.
- **Disappearing focus:** if the focused item vanishes under an overlay (a song removed by a rescan), the screen applies its own nearest-neighbour rule when the overlay closes.

## Toasts

- Bottom-right inside the safe area, above the hint bar. 4 s each, never take focus, no buttons that need focus; clicking one opens what it's about (e.g. the Downloads tray).
- At most 3 stacked; a 4th pushes out the oldest.
- **During Sing** none are shown. They're held and shown once on Results, merged by kind ("2 songs added"). If the song is quit to the library, they show there.
- Not shown while a confirm dialog is open; they wait until it's closed.

## Scaling with players and mics

The header shows mics, never people. 1, 2 and 4 mics: full-size dots. 8 mics: 8 full-size dots fill most of the strip. 12 mics: 28 px dots. More: the strip grows left. Party size shows only in the session chip (Phase 5).

## States

| State | Shell behaviour |
| --- | --- |
| No mics configured | Mic strip is the "Set up mics" chip |
| Mic unplugged outside Sing | Its dot turns *missing*; toast "Mic 2 disconnected" |
| Mic reconnected | Dot back to connected; toast "Mic 2 is back" |
| Needs identifying | Ringed dot; Mic check resolves it |
| No downloads (Phase 3) | Badge hidden |
| Library scanning | Owned by the Library spec (bd-p2.7) (progress line under the header) |

## Copy

- Tabs: "Library", "Get songs", "Settings"
- Mic strip, no mics: "Set up mics"
- Mic dot accessible names: "Mic 2, connected" · "Mic 2 isn't connected" · "Mic 2 needs identifying"
- Session chip (Phase 5): "Session · 5"
- Download badge accessible name (Phase 3): "2 downloads"
- Toasts: "Mic 2 disconnected" · "Mic 2 is back" · "Song added" · "2 songs added" · "Download failed: Song title"
- Hint labels as in the table above.

## Decisions (2026-11-02)

1. **LB/RB in Settings** always switch top-level tabs. Settings sections are a list in the left column, reached with Left; `SideNav` no longer takes LB/RB (its note in [Design System](../design/doc-6%20-%20Design-System.md) changes in bd-p2.3).
2. **Menu in Mic check closes it**, so Menu toggles the overlay.
3. **The Library has no tabs:** LB/RB switch its shelves, and Settings is reached from the main menu (since 2026-11-21; before that from the Library's gear). LB/RB in Settings still switch to the Library.
4. **Players and the Downloads tray with the pad:** Players opens from Settings › Players and from the singer picker; the tray from the Get songs tab. The Phase 3 and 5 specs confirm the details.

## Open questions

None.
