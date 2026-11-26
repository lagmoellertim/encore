---
id: doc-24
title: Library Screen Spec
type: specification
created_date: '2026-11-04T22:43:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - spec
  - approved
---
# Screen: Library

> The home screen: find a song and start it. Derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md) §5.2 and decided in product-owner prototype reviews on 2026-11-04. Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md). Where this spec differs from the [Shell spec](doc-8%20-%20Shell-Screen-Spec.md) or [Input Map](../product/doc-3%20-%20Input-Map-and-Domain-Model.md), see "Changes to other documents".

## Encore (2026-11-15)

The Library is built in Encore (decision bd-ve8, "Encore replaces After Hours"). Its reference is the workbench frame **Encore Library** (Encore page). Where the text below describes the After Hours look (the lime focus ring, the screen-colour ground, dimmed tiles, After Hours components and sizes), this section wins; behaviour not mentioned here is unchanged.

- **Top line:** a Search pill; the shelves as a tab track (LB RB, the pill slides and colours the label under it); a Get songs pill at the right. The top line is not a focus zone any more: Search is Y, Get songs is Menu (M), shelves are LB RB. **Changed by the [Main Menu spec](doc-38%20-%20Main-Menu-Screen-Spec.md) (2026-11-21):** Settings left the Library; it is on the main menu, and Back on the shelves goes to the main menu (hint "Main menu"). **Changed by the [Get Songs Spec](doc-33%20-%20Get-Songs-Spec.md) (decision 11, 2026-11-16):** a *Get songs* pill left of Settings takes the Menu glyph and Menu (M); the Settings pill keeps its gear for the mouse, and on a pad or keyboard Settings is Menu on Get Songs.
- **Left:** the shelf's name and song count, the Sort pill (View cycles it), then the covers seven to a row with title and artist (the focused tile lifts, outlines in the song's colour, and long text scrolls like a marquee). On Title A–Z and Artist A–Z an A–Z rail jumps a section (LT RT).
- **Right:** the song card in the song's colour (from its cover): cover with a "Previewing chorus" chip while the preview plays, genre · year · length, title, artist, the preview lane (below), difficulty, Sing as (Solo, Duet), your best score (from the song's history; "Not sung yet" otherwise), the Sing button and the heart (X).
- **Search is built in** and replaces the Search overlay (doc-25, superseded): Y opens it in place of the covers; on a keyboard you type into the field, on a pad an on-screen letter grid types (Space on Y, Delete on X); results list on the right of the grid; picking one (A, Enter or a click) opens Get Ready for that song, and Back from Get Ready returns to search with its query. The card shows the focused result, with its preview, preview lane and difficulty; while no result has focus (in the field or the letter grid, or no results) the card is empty and nothing previews. B closes search. *(Changed by the product owner, 2026-11-16, after the hand test: picking used to show the song focused on All songs.)*
- **Random** has its own button (the random action); Menu no longer picks a random song.
- **Preview lane (2026-11-15).** The song's real notes for the preview, scrolling right to left past a fixed ink playhead in time with the preview audio, like a small Sing lane. Notes left of the playhead are ink and the ones ahead are faint (0.32), so a note fills in as it crosses. 52 px high, about 10 s across, playhead 36% from the left. Pitch is scaled to fit the notes of the preview's first 40 s, so the lane doesn't rescale while it plays. Duets show Part A only; golden notes look like the others. Before the preview starts (the 150 ms rest), during fast scrolling and with Reduce motion, the lane holds still with the playhead at the preview's start; a new song swaps in its notes at once, without a fade. A broken song, or one whose notes haven't loaded yet, shows the empty lane. The lane is decorative (`aria-hidden`). It replaces the decorative bars. The lane follows the preview's clock, so it stops where the preview stops. Built in `PreviewLane` (2026-11-15); the workbench idea **Approved, preview playing** shows it moving. A whole-song outline was tried and not chosen.
- **Sing** glides the card across into Get Ready on the song stage (doc-8); Back on Get Ready glides it back with focus where it was.

**Status:** approved 2026-11-04 · planned (bd-p2.11) · **Reference:** the workbench at [`/?workbench=library`](/?workbench=library) (the After Hours HTML prototype was deleted on 2026-11-15). Search was first specified in the [Search Overlay spec](superseded/doc-25%20-%20Search-Overlay-Spec.md), now built into the Library; the empty, scanning and broken-song states by bd-p2.19.

## Purpose

Find something to sing in seconds, whether you know what you want or are browsing. There is no screen heading: the shelf names and the focused song say where you are.

## Window sizes

Decided 2026-11-05. The window has no black bars, at any size. 1920×1080 is the reference size that the numbers below use, not a fixed canvas.

- `Stage` scales by `min(window width / 1920, window height / 1080)`, and its canvas grows to fill the window at that scale. So a canvas is never smaller than 1920×1080: a 16:10 window gets a taller one, and a 21:9 window a wider one.
- The Library uses the extra space: more covers per row and more rows. Tile and card sizes stay the same.
- Everything stays inside the safe area, and the screen color covers the whole window.
- Very unusual aspect ratios may look wrong for now, which is accepted. Common ones must work: 16:9, 16:10, 21:9.
- The black bands in the reference images come from the prototype. The app doesn't have them.

## Layout

Inside `<Stage>` and the safe area (96 px left/right, 56 px top, 44 px bottom). All sizes below are at the reference size, where the content is 1728 px wide.

```
y 58   LB All songs Favorites Recently played New Duets Never sung RB    ↕ Relevance  ⌕  ⚙
y 154  ┌ song grid, x 96–1320 ───────────────────────────┐   ┌ card, x 1360–1824 ┐
       │ ▢ ▢ ▢ ▢ ▢ ▢                                     │   │ cover   ▮▮ Preview │
       │ ▢ ▢ ▢ ▢ ▢ ▢   vertical scroll                   │   │ Title              │
       │ ▢ ▢ ▢ ▢ ▢ ▢                                     │   │ Artist · tags      │
       └─────────────────────────────────────────────────┘   │ Best score · Sung  │
y 982  Ⓐ Sing  Ⓧ Favorite  Ⓨ Search  ☰ Random  ⧉ Sort  LT RT A–Z   └────────────┘
```

**Top line (52 px high, y 58).** Replaces the full Shell header on this screen. No tabs, mic strip or session chip.

- Left: LB glyph, shelf names as text, RB glyph. The selected shelf is white bold text on a dark translucent pill. Focus adds the lime ring.
- Right: sort button (icon + current sort name), Search icon, Settings gear.

**Grid (from the left safe edge to 40 px before the card, starting about 44 px below the top line).** Scrolls vertically, row by row. Tiles fade out within 24–48 px below the card's top line when scrolled, and in the last 34 px above the hint bar. The top fade is off when the list is at its top, so the focus ring isn't clipped.

| Sort | Layout | Tile width |
| --- | --- | --- |
| Relevance, Last played | No sections; 6 per row at the reference size, as many as fit otherwise | 180 px |
| Sorts with sections | 150 px side-label column, then 5 per row at the reference size, as many as fit otherwise | 192 px |

Tile: square cover, 14 px below it the title (23 px, one line, ellipsis), 5 px below that the artist (20 px, one line, ellipsis). Column gap 28 px, row gap 40 px. Unfocused covers dim to 0.82; text never dims. The focus ring goes around the cover only, as in the reference, with the title and artist below it.

**Sections.** A side label sits level with the top of its first cover, with no song counts. A 2 px line across the grid width separates sections, with 38 px of space above and below. Short sections stay separate and are never combined.

**Song card (464 px wide).** Fixed at the right edge of the safe area; its top edge lines up with the first row of covers. Height follows its content (about 565–615 px). 32 px padding, radius 32 px, background from a new `card-veil` token (`rgba(13,11,20,.56)`) so it inherits the screen color, 2 px white 16% border, no color or animation of its own.

1. 176 px cover; beside it the preview indicator on top, then the preview progress bar and song length.
2. 24 px gap, title (44 px display type, up to 2 lines).
3. 8 px gap, artist (28 px, one line).
4. 20 px gap, tags: year, genre, Duet when it applies.
5. 24 px gap, two `StatTile`s: **Best score** (value in gold + holder's name) and **Sung** (count + ×). Empty values are muted: "None yet" and "Never".

There is no Sing button on the card. Pressing A or clicking a tile sings.

**Background.** One full-screen color from the focused song's cover (see "Screen color"), a little darker toward the bottom. No pattern, image or moving effect.

**Primary action.** Sing the focused song. The screen has no lime button; the lime ring marks the song A will sing.

## Screen color

Computed in Rust when a song is scanned, stored with the song and reused until its cover changes.

1. Scale the cover to 32×32 and group its pixels into 6 clusters in OKLab.
2. Keep clusters with chroma ≥ 0.028, at least 4% of the pixels and lightness from 0.18 to 0.92.
3. Pick the highest score, where score = share^0.7 × chroma.
4. Keep the cluster's hue. Raise chroma only up to 0.07 and at most ×1.6. Clamp lightness to 0.34–0.56, then lower it until text at 80% white reaches at least 4.6:1.
5. **Covers with no qualifying cluster** (black-and-white or near gray) use a neutral charcoal from their own tones: lightness 0.72 × their average, clamped to 0.30–0.42, chroma at most 0.018. Never an invented color.
6. **Songs with no cover** use a new `screen-default` charcoal token.

**Transition.** Wait 120 ms after focus settles, then blend in a straight line through OKLab, never around the hue wheel. Duration is 280 ms + 1400 ms × color distance, at most 700 ms, with smoothstep easing. A new target starts from the color currently on screen. With reduced motion, change instantly.

The vivid color carries over to Get Ready. The bottom of the gradient is the same color with lightness −0.055.

## Components

| Region | Component(s) |
| --- | --- |
| Frame | `Stage`, `Screen` (new `library` header variant: top line slot, no status) |
| Shelves | `ShelfBar` (new) |
| Sort, Search, Settings | `IconButton`, `Button` |
| Grid | `CoverGrid` (new) with `FocusRegion`, `SongTile` |
| Section labels | `SectionLabel` (new) |
| Song card | `SongDetailCard` (new) from `Panel`, `SongArt`, `PreviewIndicator`, `ProgressBar`, `Tag`, `StatTile` |
| Background | `ScreenColor` (new) |
| Sort or Random feedback | `JumpFlash` (new; the short label shown after a sort or jump). A timer removes it, not a CSS animation, because Reduce motion turns animations off. |
| Hint bar | `HintBar`, `InputGlyph` |

**New components needed:** `ShelfBar`, `CoverGrid`, `SectionLabel`, `SongDetailCard`, `ScreenColor`, `JumpFlash`, plus a `library` variant of `Screen`. Search components are in the [Search Overlay spec](doc-25%20-%20Search-Overlay-Spec.md), and state components come from bd-p2.19.

**Changes to existing components:**

- `Stage`: fills the window, see "Window sizes".
- `Icon`: add `gear` and `sliders`, used by Settings and the sort button. They don't exist yet.
- `HintBar`, `InputGlyph`: moving the mouse never changes or hides glyphs, on every screen. They stay on whichever of pad or keyboard was used last, including LB and RB beside the shelves. There is never a "Click" badge. Key and pad glyphs share one style and differ only in shape; on the screen color their fill is `glyph-on-color`.

- `SongTile`: filled white heart when favorited, empty heart only on mouse hover, and the heart click toggles without singing. Replaces the lime favorite badge, which breaks "one lime". Year leaves the subtitle.
- `LetterRail`: no longer used here. Remove it when nothing else uses it.

## Data from Rust

| Data | Source | Status |
| --- | --- | --- |
| Song pages | `library_query { shelf, sort, text?, offset, limit }` | Exists; changes below |
| Shelf list and counts | `library_shelves` | Exists; used to hide empty shelves, counts aren't shown |
| Song details and best score | `library_song` | Exists |
| Toggle a favorite | `favorite_set` | Exists |
| Preview | `preview_play`, `preview_stop` | Exists |
| Preview lane notes and position | The focused song's notes from `load_song_file` (Part A), loaded with its difficulty; the preview position from the preview's playback clock (the source behind the progress) | Exists; loading notes only for the focused song, after the rest |

**Rust changes this spec needs**

| Change | Why |
| --- | --- |
| Sort stops `relevance` (from `most_sung`), `title`, `artist`, `year_desc`, `year_asc`, `added`, `last_played` | Direction and Last played don't exist; `year` is newest-first only |
| Ignore a leading "The" or "A" when sorting Title and Artist, and sort accented letters with their base letter | Current order is raw `COLLATE NOCASE` |
| Section query for shelf + sort: label, first offset, row-layout input | Grid layout and LT/RT jumps at 10,000 songs |
| Position of a song in shelf + sort | Restoring focus after Results or a rescan |
| Random song id for a shelf, excluding broken songs and the focused song | Random |
| `recent` returns the last 30 played | `library_shelves` counts 30, but `library_query` returns every played song |
| `edition`, `has_video` and part names on `SongSummary`; play count on `SongDetail`; a `creator` field on the song record | Tile and card details; UltraStar's creator is parsed but not stored |
| Store the screen color per song; compute it during scan | Screen color |

`library_letters` and the `decade:`, `genre:` and `language:` shelves aren't used by this screen. Keep or remove them in bd-p2.11.

## Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move focus | D-pad, left stick | Arrows | Hover moves logical focus, with no ring and no scrolling |
| Sing focused song | A | Enter | Click tile |
| Back | B: closes the overlay; otherwise nothing | Esc | Right-click: same |
| Favorite | X | F | Heart on hovered tile |
| Search ([spec](doc-25%20-%20Search-Overlay-Spec.md)) | Y | `/`, Cmd/Ctrl+F | Search icon |
| Random | Menu | R | Click "Random" in the hint bar |
| Previous / next shelf | LB / RB | Q / E | Click a shelf |
| Next sort | View | S | Sort button |
| Previous / next section (page in Relevance and Last played) | LT / RT | PgUp / PgDn | None: wheel only |
| Fast scroll | Right stick | Home / End | Wheel |
| Settings | Up to top line, then the gear | Up to top line, then the gear | Gear |

Pressing A on a top-line item selects it.

**Hint bar**, in order: Ⓐ Sing · Ⓧ Favorite · Ⓨ Search · ☰ Random · ⧉ Sort · LT/RT with the current jump (A–Z, Decade, Section or Page).

- Top line focused: Ⓐ Select · Ⓨ Search · ☰ Random · ⧉ Sort.
- Mouse-driven: the same hints, with the glyphs of the last pad or keyboard used. Random is a clickable entry here, and only here.

**Keys.** The Library's keyboard map needs these changes to the input router:

- A new `random` action, fired by R. The Library treats it and `menu` (Menu on the pad, M on the keyboard) as Random, and its hint shows R. It does nothing on other screens.
- F is the only key for `secondary`, as the Input Map says. X, R and Tab stop triggering it.

**Sort.** One press moves to the next stop, wrapping around, and the new name flashes briefly on screen. Stops: **Relevance → Title A–Z → Artist A–Z → Newest first → Oldest first → Recently added**. Focus and scroll go to the first song.

- Relevance orders by play count, then title.
- The sort stays the same across shelves for the session and resets to Relevance on launch.
- Exception: **Recently played** opens on **Last played**, most recent first, with no sections. It is an extra stop only on that shelf.

| Sort | Side labels | LT/RT |
| --- | --- | --- |
| Relevance, Last played | None | One page of rows |
| Title A–Z, Artist A–Z | `#`, then letters that have songs | Previous / next letter |
| Newest first, Oldest first | Decade, such as 1980s; "Unknown year" comes last | Previous / next decade |
| Recently added | This week, This month, Earlier | Previous / next group |

A jump focuses the group's first song and briefly flashes its label.

**Random.** Picks a song from the current shelf, excluding broken songs and the one in focus, then moves focus and scroll to it and starts its preview after the usual rest. It doesn't open Get Ready. Press again to re-roll.

**Preview.** Starts after 150 ms of rest on a song, fading in from the song's preview position. If the song has none, it starts 30% of the way in. Moving focus crossfades to the next preview. It never starts during fast scrolling (held direction, right stick, wheel), and it stops when leaving the screen or opening any overlay. Broken songs have no preview.

## Focus

- **Initial focus:** the first song; when returning, per "Focus memory".
- **Regions:** top line and grid. Up from the top row goes to the Search icon, so Search is one press away from any column. Left and Right move along the top line; Down returns to the grid at the song last focused. Top-line focus doesn't wrap. The card isn't focusable.
- **Grid movement:** straight lines, no wrapping. Down into a shorter row goes to the nearest column, and the original column is remembered for the next move. Left at the start of a row and Right at its end do nothing.
- **Focus memory:** shelf, sort, focus and scroll are kept for the session across Settings and Get Songs.
  - Back from Get Ready returns to where you came from, including search with its query.
  - After Results, return to the same shelf and focus the song just sung if it's on that shelf; otherwise focus the song that was last focused there.
  - Changing the shelf or sort goes to the first song.
- **Disappearing focus:** next song, else previous song, else the shelf's empty state (bd-p2.19). Unfavoriting on Favorites follows this rule; the shelf stays selected until you leave it.
- **Empty shelves:** hidden from the top line and skipped by LB/RB, except a shelf you are currently on. All songs always shows.
- **Loops:** LB/RB don't wrap, matching Shell tabs.

## Scaling with players and mics

This screen shows no mics or players, so 1, 2, 4 or 8 singers and any party size look the same. A disconnected mic still shows a toast. Mic setup happens in Settings, and a missing mic is reported on Get Ready.

## States

Empty library, scanning, empty shelves and broken songs are specified by bd-p2.19. Search states are in the [Search Overlay spec](doc-25%20-%20Search-Overlay-Spec.md), built by bd-p2.22. Until those land, the first version does this:

- **No songs, scanning, empty shelf:** one plain centered line of text saying so.
- **Broken song:** selecting it shows a toast with the reason.
- **Search:** Y, `/` and the Search icon open the existing `QuickJumpOverlay`, moved onto the new route. `SongSelectionStage` is deleted.
- **Scan finished:** when `libraryScanProgress` reports the scan is done, the shelves and songs reload, so a first launch doesn't stay empty.

| State | Behaviour |
| --- | --- |
| Missing cover | Generated `SongArt`, `screen-default` screen color |
| Long title or artist | Tile ellipsis; card up to 2 title lines, then ellipsis |
| Unknown year or genre | Tag left out |

Mic Check isn't reachable from this screen, and mic setup is in Settings.

## Copy

- Shelves: "All songs", "Favorites", "Recently played", "New", "Duets", "Never sung". `library_shelves` labels ("All Songs", "Recently Added") change to match.
- Sorts: "Relevance", "Title A–Z", "Artist A–Z", "Newest first", "Oldest first", "Recently added", "Last played".
- Section labels: `#`, letters, "1980s", "Unknown year", "This week", "This month", "Earlier".
- Card: "Preview", "Best score", "None yet", "Sung", "Never", "Duet".
- Hints: "Sing", "Favorite", "Search", "Random", "Sort", "A–Z", "Decade", "Section", "Page", "Select".
- Accessible names: "Search", "Settings", "Sort: Relevance", "Favorite".

## Changes to other documents

Approved by the product owner on 2026-11-04. The document changes were applied on 2026-11-05, and the two tickets carry notes.

| Document or ticket | Change |
| --- | --- |
| [Shell spec](doc-8%20-%20Shell-Screen-Spec.md) and bd-p2.3's header | The Library replaces the full header with the top line: no tabs or mic strip, top line in the focus graph, LB/RB switch shelves. Settings is reached from the gear. Settings' own header and how Get Songs is reached in Phase 3 need updating. |
| [Input Map](../product/doc-3%20-%20Input-Map-and-Domain-Model.md), [UX Concept](../product/doc-1%20-%20UX-Concept.md) §4, §5.2, §9 | Menu means Random on the Library and Mic check elsewhere. View cycles a new sort list. No letter rail. Decade, genre and language shelves are out of v1. |
| [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md) | Exceptions: hover-only empty heart (X and F remain); no direct section jump for mouse users. A screen color comes from artwork, outside `tokens.json`; `screen-default` and `card-veil` are added to it. |
| [Design System](../design/doc-6%20-%20Design-System.md) | New components, the `SongTile` change and the screen-color rule. |
| [Get Ready spec](doc-29%20-%20Get-Ready-Screen-Spec.md) (bd-p2.8) | Uses the Library's screen color and `card-veil`. Mic setup stays in Settings, and Get Ready has no Mic check (decision bd-snq). |
| bd-p6.2 | Include sectioned scrolling and screen-color performance at 10,000 songs and on TV-level hardware. |

## Decisions (2026-11-04, 11 and 12 on 2026-11-05, 13 on 2026-11-06)

1. No tabs or mic status on the Library. Search and Settings are icons at the top right.
2. Shelves are six named text items, not a sidebar. Decade comes through the Year sorts; genre and language shelves are out of v1. Playlists get their own view later.
3. Title and artist on every tile. Hearts show only for favorites or on mouse hover.
4. Relevance (play count) is the default sort. Sort is a one-button cycle, not a dropdown or a swapped row. Direction is built into the stops. Z–A and Least sung are out.
5. Side labels with dividers; no letter rail, no song counts, short groups stay separate.
6. Compact see-through card at the top right, aligned with the first row. No Sing button.
7. Vivid full-screen color from the actual cover, neutral for black-and-white covers, and a direct OKLab blend.
8. Random on Menu for now; it moves focus and previews. Mouse users click its hint-bar entry, for now.
9. A song with no preview position starts its preview 30% of the way in.
10. Existing kit text below the 20 px minimum stays unchanged here: `StatTile` overline at 16 px, `Tag` at 19 px and the "DUET" badge at 14 px.
11. Search moves to bd-p2.18, and empty, scanning and broken-song states to bd-p2.19, each with its own prototype.
12. The window fills with no black bars and no separate prototype; unusual aspect ratios may look wrong for now.
13. (2026-11-06) Glyphs stay on the last pad or keyboard while the mouse is in use, replacing "plain labels for the mouse". Key and pad glyphs look alike. The mouse scrolls only with the wheel.

## Open questions

The screen states are open in bd-p2.19.
