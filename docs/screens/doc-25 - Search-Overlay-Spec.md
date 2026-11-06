---
id: doc-25
title: Search Overlay Spec
type: specification
created_date: '2026-11-06T12:00:00Z'
updated_date: '2026-11-06T12:00:00Z'
tags:
  - spec
  - draft
---
# Screen: Search overlay

> Find a song in the whole library by typing, from the Library. Derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md) §5.2 and decided by the product owner on 2026-11-06 in bd-p2.18, through prototype review. Decision bd-m00 sets the typo rules. Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md). Where this spec differs from another document, see "Changes to other documents".

**Status:** draft, not approved · planned · **Reference:** [interactive prototype](references/search/index.html). Its source solves ranking and typo matching (`match.js`, to be rebuilt in Rust), keyboard navigation with wide keys, and focus and Back between the keyboard, field and results. Its Library and Get Ready are stand-ins, and it plays no sound. Serve it over http, for example with the `screen-references` entry in `.claude/launch.json`.

## Purpose

Find a song you already have in mind in a few presses. Results update after every letter, and there is no screen heading.

## Window sizes

Follows the [Library spec](doc-24%20-%20Library-Screen-Spec.md): no black bars, and `Stage` scales the same way. Key and row sizes stay the same at every window size. The field and results take the extra width, and extra height shows more rows. The screen color covers the whole window.

## Layout

A full-screen overlay inside `<Stage>` and the safe area (96 px left/right, 56 px top, 44 px bottom). The Library's top line, grid and card are not shown. Sizes below are at the 1920×1080 reference size.

**Pad layout** (last input was a pad):

```
┌ SearchField, full width ─────────────────────────────────────────┐
│ ⌕ queen                                              6 matches   │
└──────────────────────────────────────────────────────────────────┘
┌ keyboard, 712 px ───────────────┐  ┌ results, remaining width ───┐
│ A  B  C  D  E  F  G  H  I       │  │ ▢ Dancing Queen      ♥ 3:51 │
│ J  K  L  M  N  O  P  Q  R       │  │   ABBA · 1976               │
│ S  T  U  V  W  X  Y  Z  '       │  │ ▢ Another One Bites…   3:34 │
│ LT 123 RT Space X Delete Done   │  │   Queen · 1980              │
└─────────────────────────────────┘  │ …                           │
                                     └─────────────────────────────┘
Ⓐ Type  Ⓧ Delete  RT Space  LT 123  LB RB Cursor  Ⓑ Close
```

**Keyboard and mouse layout** (last input was a keyboard or mouse): the same field with a close button at its right end, no on-screen keyboard, and results at full width.

**Field.** Top of the safe area, full width, 104 px high (`SearchField`). It holds the search icon, the query, and the live count, which is left out for an empty query and when nothing matches. The background is `card-veil` so the screen color shows through, with the kit's border and its lime border while the field has focus.

**Keyboard.** 24 px below the field, against the left safe edge, 712 px wide. Keys are 72 px square with 8 px gaps and a 14 px radius. Key text is 28 px and wide-key labels 21 px. The background is 30% stage so the keys recede. A focused key fills lime and scales to 1.06, as `KeyButton` does today.

| Row | Letters layer | Digits layer |
| --- | --- | --- |
| 1 | A–I | 1–9 |
| 2 | J–R | `0 ' & - . , ! ? :` |
| 3 | S–Z, `'` | empty |
| 4 | `123` (2 columns), Space (3), Delete (2), Done (2) | the same, with `ABC` in place of `123` |

The bottom row stays in place on both layers, so the focused key doesn't jump. Accented letters aren't needed, because matching ignores accents.

**Results.** Right of the keyboard with a 40 px gap, or full width in the keyboard and mouse layout, with the first row level with the top of the keyboard. Rows are `SongRow`, 124 px high with 12 px between them. The list scrolls and fades out in the last 34 px above the hint bar. Each row shows the cover, title, artist and year, the favorite heart, and the song length, which the preview bars replace while its preview plays. Matched text uses the kit's highlight. Row backgrounds use `card-veil`.

**Primary action.** There is no lime button. The lime is the focused key, or the ring on the focused row or the field. The match highlight and text caret are existing kit behavior.

## Components

| Region | Component(s) |
| --- | --- |
| Frame | `Stage`, the Shell's `search` overlay, `ScreenColor` |
| Field | `SearchField` |
| Close button | `IconButton` |
| Keyboard | `OnScreenKeyboard` (new) from `KeyButton` |
| Results | `FocusRegion`, `SongRow`, `PreviewIndicator` |
| No results message | Plain text |
| Broken song message | `Toast` |
| Hint bar | `HintBar`, `InputGlyph` |

**New components needed:** `OnScreenKeyboard`: the grid, its two layers, focus movement over wide keys, and leaving to the right. `ScreenColor` is new in the Library spec, so this builds on bd-p2.11.

**Changes to existing components:**

- `KeyButton`: a compact 72 px size. Glyphs become LT on `123`/`ABC`, RT on Space and X on Delete. Y no longer means Space.
- `SearchField`: a controlled cursor position for LB/RB, a close button slot, the veil background, and no count when nothing matches.
- `SongRow`: a favorite heart (filled when favorited, empty only on mouse hover), a dimmed broken state, a playing state, and a veil background. Highlighting takes match ranges from Rust instead of a `query` string, because a substring search can't highlight accent-insensitive or typo matches.

## Search rules

**Scope.** The whole library, whichever shelf you came from. Title and artist only, with no lyrics in v1. The Library's sort doesn't apply.

**Normalizing.** Case, accents and apostrophes are ignored. Other punctuation separates words. Every word in the query must match, in any order.

**Ranking.** Each query word finds its best match, and a song takes the tier of its worst-matching word.

| Tier | Match | Ties |
| --- | --- | --- |
| 1 | Title word start | Play count, then title |
| 2 | Artist word start | Play count, then title |
| 3 | Part of a title or artist word | Play count, then title |
| 4 | Typo | Closeness, then play count, then title |

**Typos (bd-m00).** Allowed per query word, compared with whole title and artist words: under 4 letters none, 4 to 7 letters one, 8 or more two. A typo is a missing, extra or wrong letter, or two neighboring letters swapped. A correct query's exact matches never change order, and typo matches only follow them. Typo rows look like any other, with the closest word highlighted in full.

**Results.** All matches in a scrolling list with a live count and no cap.

## Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Open search | Y, or Up to the Search icon then A | `/`, Cmd/Ctrl+F | Search icon |
| Type | A on a key | Any key; the field takes every letter, including Q, E, F, S, R and M | None |
| Delete | X | Backspace; on an empty field it does nothing | None |
| Space | RT | Space | None |
| Switch `123`/`ABC` | LT | None | None |
| Move the text cursor | LB / RB | Left / Right | Click in the field |
| Move focus | D-pad, left stick | Up/Down in results | Hover moves logical focus in results, no ring |
| Enter results | Right from the rightmost key, or Done | Down, or Enter in the field | Not needed: rows respond directly |
| Back to the keyboard or field | B, Y or Left from results | Esc or Backspace in results; Up from the first result | Right-click with focus in results; click the field |
| Sing | A on a result | Enter on a result | Click a result |
| Favorite | X on a result | F on a result | Heart on a hovered row |
| Page results | LT / RT on a result | PgUp / PgDn | Wheel |
| Fast scroll | Right stick | Home / End | Wheel |
| Close search | B on the keyboard | Esc in the field | Close button, click outside the field and rows, right-click with focus in the field |

- **Y** in results returns to the keyboard, does nothing on the keyboard, and never closes search.
- **Menu** and **View** do nothing in search.
- Library shortcuts are off while search is open.
- With a keyboard, letters on a focused result don't type, apart from F. Up, Esc or a click returns to the field.
- With no results to enter, Right and Done leave focus where it is.

Page and fast scroll aren't all in the prototype: it has LT/RT, PgUp/PgDn and the wheel, but not the right stick or Home/End, which follow the Library.

**Hint bar**, in order:

| Where | Pad | Keyboard |
| --- | --- | --- |
| On-screen keyboard | Ⓐ Type · Ⓧ Delete · RT Space · LT 123 or ABC · LB RB Cursor · Ⓑ Close | Not shown |
| Field | Not shown | ↓ Results · Esc Close; no Results hint when nothing matches |
| Results | Ⓐ Sing · Ⓧ Favorite · LT RT Page · Ⓨ Ⓑ Keyboard | Enter Sing · F Favorite · ↑ Field · Esc Field |

Mouse-driven, hints show plain labels with no glyphs, as on the Library, and movement hints are left out.

**Preview.** Same as the Library: starts 600 ms after focus rests on a result, crossfades when focus moves, and never starts during fast scrolling. Broken songs have none. It stops when you type, return to the keyboard or field, open Get Ready or close search. With the field focused, hovering a row previews it without moving focus, so the field keeps taking letters, and the preview stops when the pointer leaves the results. Opening search stops the Library's preview, and closing search lets it start again after the usual rest.

**Screen color.** Stays the color the Library was showing, and doesn't follow the focused result, because results change on every letter. Get Ready uses its song's color as usual, and search returns to the fixed color after it.

**Motion.** Opening and closing search is a very short fade (about 120 ms) with no movement, over the screen color, which doesn't change. Input works from the first frame. Reduce motion turns the fade off.

## Focus

- **Initial focus:** pad: the A key on the letters layer. Keyboard or mouse: the field.
- **Regions:** keyboard and results on the pad, field and results otherwise. On the grid, Left and Right don't wrap; Right from the rightmost key enters the results at the first row. Left from a result returns to the key you left. Up on the top row does nothing.
- **Grid movement:** up and down keep the column, including across wide keys. `123`/`ABC` keeps focus in place, moving to the nearest row if that row doesn't exist on the new layer.
- **Switching input:** the keyboard and field swap as the layout changes, and the query is kept. Focus on a result stays there. Any key or click hides the pad keyboard, and any pad input shows it.
- **Return from Get Ready:** search reopens with its query and keyboard layer, with focus on that song. Otherwise, closing search returns to the Library exactly as it was: same shelf, sort, focus and scroll. Every other fresh open starts with an empty query on the letters layer.
- **Disappearing focus:** if a rescan removes the focused song, focus goes to the next song, else the previous one, else the keyboard or field.
- **Loops:** none.

## Scaling with players and mics

This overlay shows no mics or players, so 1, 2, 4 or 8 singers and any party size look the same.

## States

| State | Behavior |
| --- | --- |
| Empty query | The most recently played songs, as many as fit (5 rows at the reference size), under a "Recently played" label. No count. |
| Empty query, nothing played yet | The results area stays empty, and the field's "Start typing…" is the only prompt. No label. |
| No results | "No songs match ‘xyz’" in the results area, with no spelling hint and no count. Focus stays on the keyboard or field. |
| Only punctuation typed | Treated as no results. |
| Broken song | Stays listed and dimmed. Selecting it shows the Library's toast with the reason and doesn't open Get Ready. |
| Long title or artist | One line each, with an ellipsis |
| Long query | The field scrolls horizontally to keep the cursor visible |
| Search online | Not built before Phase 3: no row exists, hidden or focusable, until then. |

## Copy

- Field: "Start typing…" as the placeholder; "1 match", "6 matches".
- Keys: "123", "ABC", "Space", "Delete", "Done".
- List label: "Recently played".
- No results: "No songs match ‘xyz’".
- Hints: "Type", "Delete", "Space", "123", "ABC", "Cursor", "Close", "Results", "Sing", "Favorite", "Page", "Keyboard", "Field".
- Accessible names: "Search songs and artists", "Close search", "Favorite".

## Data from Rust

| Data | Source | Status |
| --- | --- | --- |
| Search results | `library_query { text, offset, limit }` | Exists; changes below |
| Recently played | `library_query` with the `recent` shelf, last played first | Exists; the last-30 limit comes from the Library spec |
| Broken reason | `broken_reason` on `SongSummary` | Exists |
| Toggle a favorite | `favorite_set` | Exists |
| Preview | `preview_play`, `preview_stop` | Exists |

**Rust changes this spec needs**

| Change | Why |
| --- | --- |
| Search ignores the shelf, or gets its own command | Search covers the whole library from any shelf |
| Rank by the four tiers above | Current ranking doesn't follow them |
| Accent-insensitive word-part matching | Parts use plain `LIKE`, which doesn't ignore accents |
| Typo tier for title and artist words, with measured response times at 10,000 songs | bd-m00 |
| Return match ranges for title and artist instead of `match_field` and `match_snippet` | Highlighting; the frontend doesn't compute matches |
| Return the total match count with each page | Live count with paging |
| Include broken songs; keep hiding duplicates | Search filters to `status = 'ok'` today |
| Remove lyrics from the v1 search | v1 is title and artist only |

## Changes to other documents

To apply when this spec is approved.

| Document | Change |
| --- | --- |
| [UX Concept](../product/doc-1%20-%20UX-Concept.md) §5.2 and decisions table | Title and artist only, no lyrics; typo tolerance per bd-m00; no suggestions row; Search icon instead of a field to click; the "Search online" row arrives in Phase 3 instead of always being there |
| [Roadmap](../product/doc-2%20-%20Roadmap.md) | Drop typo tolerance from the Later list; add lyrics search and suggestions to it |
| [Input Map](../product/doc-3%20-%20Input-Map-and-Domain-Model.md) | On the on-screen keyboard, LT switches layers and RT types a space, as an exception to "each button means the same everywhere". Menu does nothing in search. Space and the layer switch have pad shortcuts as well as keys. |
| [Shell spec](doc-8%20-%20Shell-Screen-Spec.md) | The two search hint rows. Menu in Search no longer opens Mic check. Back from Get Ready can return to search. |
| [Design System](../design/doc-6%20-%20Design-System.md) | `KeyButton`, `SearchField`, `SongRow`, and new `OnScreenKeyboard` |
| [Library spec](doc-24%20-%20Library-Screen-Spec.md) | Point search at this spec, and remove the `QuickJumpOverlay` stand-in once this is built |
| `AGENTS.md` §6.7 | Back on `get-ready` returns to where you came from, not always the Library |

## Decisions (2026-11-06)

1. Search covers the whole library and returns you to the shelf you came from.
2. Title and artist only, with fixed ranking. All matches, no cap, with a live count.
3. Typos are tolerated in v1 (bd-m00, superseding bd-co7), with no label on typo matches.
4. Y in search returns to the keyboard or field and never closes search. Menu does nothing.
5. Back goes from results to the keyboard or field, then closes search.
6. A physical keyboard always types into the field. Library shortcuts are off in search.
7. Pad layout: field on top, keyboard on the left, results on the right. Keyboard and mouse layout: results at full width, with no on-screen keyboard.
8. The query is kept when returning from Get Ready and cleared on every other open.
9. An empty query shows Recently played. No results shows a message without a spelling hint.
10. No "Search online" row before Phase 3.
11. Preview behaves as on the Library.
12. Keyboard: 4 rows, digits behind `123`, 72 px keys.
13. Space, Delete and the layer switch each have a pad shortcut.
14. No suggestions row in v1.
15. The screen color stays fixed in search, for now.
16. With nothing played yet, an empty query shows an empty results area.
17. Opening and closing search has a very short, undistracting animation.
18. On the on-screen keyboard LT is `123`/`ABC` and RT is Space, even though they page in results. This is an accepted exception to "each button means the same everywhere".
19. Every word in a query must match, exactly or as a typo, and a song takes the tier of its worst-matching word. Partial matches aren't listed.

## To confirm in this review

Chosen while building the prototype and not yet decided by the product owner. Each stands unless changed.

| Choice | Reason |
| --- | --- |
| Enter in the field moves into the results | Enter has no other job there, and it doesn't start a song by accident. |
| LT/RT and PgUp/PgDn page five rows | About one screen of results |
| Rows and field use `card-veil`, not the kit's `surface` | Lets the screen color show through, like the Library's card |
| The fade lasts about 120 ms | "Very short": long enough to soften the cut, too short to delay typing |
| Keys are 72 px, not the kit's 88 px | The first, larger keys looked too big in review; 72 px hasn't been judged from 3 m |
| Right stick and Home/End scroll results; a removed song moves focus to the next one | Follows the Library's rules; not in the prototype |
| Hovering a row previews without taking focus from the field | Otherwise a resting pointer swallows typing |
| Symbols on the digits layer | Punctuation is ignored in matching, so these only make the query look right |

## Open questions

1. **Typos in a part-typed word.** Typos are compared with whole words, so `bohemain` finds Bohemian Rhapsody but `bohema`, on the way there, shows "No songs match". Matching typos against the start of a word would avoid that, at the cost of more loose matches and more work at 10,000 songs. Recommendation: keep whole words for v1, as bd-m00 says, and revisit if it feels wrong in play.
2. **Search on an empty library.** Should the Search icon and Y still open it? This overlaps bd-p2.19. Recommendation: leave them working, with an empty results area, until bd-p2.19 decides.
