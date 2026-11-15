---
id: doc-28
title: Results Screen Spec
type: specification
created_date: '2026-11-07T20:00:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - spec
  - draft
---
# Screen: Results

> The screen after a song ends, rebuilt on After Hours. It replaces the legacy `ResultsView` in Phase 2. Derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md) §5.5 and §6, and from the scorer that landed in bd-p2.4. Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md). Where this spec differs from another document, see "Changes to other documents".

## Encore (2026-11-15)

Results is built in Encore; its look was approved by the product owner on 2026-11-15, while the rest of this spec is still a draft. Its reference is the workbench frame **Encore Results**. Where the text below describes the After Hours look (the lime focus ring, the screen-colour ground, dimmed tiles, After Hours components and sizes), this section wins; behaviour not mentioned here is unchanged.

- **The song card** (left, the song's colour, since the cover is back on screen): cover, Solo/Duet · Key, title, artist, and for a duet the **Together** score.
- **Standings** (right): "Results", then per part a row per singer: big rank number, mic disc, name, difficulty · % of notes · golden notes, a score bar in the mic's colour and the score. The winner's row sits on a lighter surface with the mic's colour along its edge. "New record" and "Personal best" are yellow flags (shown once the Rust side reports them; until then none show). A singer who wasn't scored is dimmed.
- **Arrival:** the card slides in, the rows rise one after another, the scores count up and the winner pops once. Reduce motion shows the end state.
- **Bench:** Back to library (the ivory button, focus starts there) and Sing again. An anonymous singer's row says "Add a name" and opens the name picker.
- Results renders inside the Stage like every other screen.

**Status:** draft, not approved (bd-p2.10) · **Reference:** the workbench at [`/?workbench=results`](/?workbench=results), a draft for review. The older After Hours HTML prototype was deleted on 2026-11-15.

> **Draft marks.** *Decided* items were settled by the product owner on 2026-11-07. *Proposed* items are the planner's recommendation, to be confirmed or changed when the prototype is reviewed.

## Purpose

A short moment of celebration, then straight back to choosing the next song. No heading copy: the reduced header shows the song.

**Scope.** Phase 2 has no profiles, guests or sessions. These come later and slot into the layout without changing it:

| Later | Comes with |
| --- | --- |
| *Save as profile* for guests with a good score | Phase 5 (bd-p5.1) |
| Session leaderboard panel | Phase 5 |
| Personal bests by profile instead of by name | Phase 5 |
| Team totals | A later game mode |

## Window sizes

Follows the [Library spec](doc-24%20-%20Library-Screen-Spec.md): no black bars, `Stage` scales the same way, and sizes below are at the 1920×1080 reference size. Extra width widens the rows up to 960 px per column and centers the columns. Extra height stays empty under the rows; the actions stay at the bottom. The screen color covers the whole window.

## Layout

- `<Stage>` + `<Screen>` with the shell's **reduced header**: back button and "Song title — Artist" ([Shell spec](doc-8%20-%20Shell-Screen-Spec.md)). No mic strip (bd-snq). Results doesn't listen, so no input stream is open.
- **Screen color:** the song's stored screen color, the same as the Library and Get Ready, so the three screens read as one place. `screen-default` for songs without a cover. *Proposed.*
- Content area: from 32 px under the header to 24 px above the hint bar (about 176 to 958 px), the full 1728 px width.

```
safe 96 ┌────────────────────────────────────────────────────────────────────────┐
        │ ‹  Bohemian Rhapsody — Queen                                           │ header 88
        ├────────────────────────────────────────────────────────────────────────┤ 32
        │ ┌────────────────────────────────────────────────────────────────────┐ │
        │ │ ♛                                                                  │ │
        │ │(1) ① Ana  Normal  [NEW SONG RECORD]  ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓│   9,412    │ │ leader 180
        │ │    ◎ 87% notes  ★ 13/14 golden  ♪ 100% best line   ★★★★★ SUPERSTAR │ │
        │ ├────────────────────────────────────────────────────────────────────┤ │ 14
        │ │(2) ② Ben  Easy  [NEW PERSONAL BEST]  ▓▓▓▓▓▓▓▓▓▓▓▓▓│        8,101   │ │ row 120
        │ │    ◎ 75% notes  ★ 12/14 golden  ♪ 92% best line   ★★★★½ RISING STAR│ │
        │ ├────────────────────────────────────────────────────────────────────┤ │
        │ │(3) ④ Dee  Normal  ▓▓▓▓▓▓▓▓▓▓▓│                            7,344   │ │
        │ ├────────────────────────────────────────────────────────────────────┤ │
        │ │(4) ③ Mic 3  Hard  ▓▓▓▓▓▓▓│                                5,230   │ │
        │ │    [ Add a name to keep this score ]                ★★ WANNABE      │ │
        │ └────────────────────────────────────────────────────────────────────┘ │
        │                                        [ Back to library ]  Sing again │ actions 80
        ├────────────────────────────────────────────────────────────────────────┤
        │ Ⓐ Select   Ⓑ Back to library                                           │ hint bar
```

**Look.** *Proposed.* A game's results screen, built from After Hours: the song's screen color lit softly from above like a stage, with no pattern or moving background. Each row is a **score bar** that fills in the mic's color as its score counts up, so the ranking reads at a glance from the couch. The leader gets a crown and a gold rim. Gold appears only on rewards: the leader's badge, crown, rim and rating word, the stars, and the highlights. Lime stays the focus ring and the primary action.

**Summary line (48 px, duets only).** Only for a duet: the **Duet score** as a pill with a gold rim: label, score, stars and rating word (see "Scoring on this screen"). The key the song was sung in isn't shown (product owner, 2026-11-09). For a solo song the rows start at the top of the content area.

**Result rows.** *Proposed: ranked list.* One `ResultRow` per mic slot of the song, ranked by score.

| Part | Look |
| --- | --- |
| Rank badge | A 60 px circle with the rank, white outline. Rank 1 is a filled `gold` badge with a gold crown above it. Ties share a rank: 1, 1, 3, and every rank 1 is gold. No badge on a row that wasn't scored |
| Mic | The mic's color as an 8 px strip on the row's left edge, and `MicTag` with its number. Color and number belong to the mic, never to the singer |
| Score bar | Behind the row's content, from the left edge: a fill in the mic's color, faint at the left and stronger toward its end, with a 4 px bright edge. Its length is the score out of 10,000, over the row's width minus the score column, and it fades out before the score so it never runs under the numbers |
| Singer | Name, 34 px. An anonymous singer is "Mic 3" |
| Difficulty | `Tag`: Easy, Normal, Hard. Shown on every row, so scores are read fairly |
| Highlight | A gold pill with an icon, uppercase: a trophy and "New song record", or an up arrow and "New personal best" (see "Records"). A slow shine passes over it |
| Score | 60 px `display`, tabular figures, right aligned, with thousands separators |
| Stars and rating word | Under the score: 5 gold stars, then the rating word, 22 px uppercase with letter spacing. Stars follow the rating word: Tone Deaf ½, Amateur 1½, Wannabe 2, Hopeful 3, Rising Star 3½, Lead Singer 4½, Superstar 5. The leader's rating word is gold. *Decided: the seven words stay as they are.* |
| Stats | Chips under the name, 20 px: "◎ 87% notes", "★ 13/14 golden", "♪ 100% best line". Golden notes are left out when the part has none |
| Add a name | On anonymous rows that were scored: a secondary `Button` "Add a name to keep this score" in place of the stats chips, which return once the row has a name |

- **The leader** (first place of a solo song) has its own row form: 180 px high, badge 80 px, name 46 px, score 92 px, rating word 26 px, stars 28 px. Its rim turns gold once its count ends.
- **One singer:** a single large card, centered, 780 px wide and 640 px high, with badge, name, highlight, chips, a 132 px score, and its bar filling from the bottom.
- **2 to 4 singers:** the leader row, then full rows 120 px high, 14 px apart, one column 1728 px wide.
- **5 to 8 singers:** the leader row across the full width, then the others in two columns of small rows, 96 px high, ranked down the left column first. A small row has the score at 44 px and one chip, or its highlight in place of the chip.
- Best line: the chip shows its hit share. The line's text is in the row's `title` for the mouse and isn't shown, since a lyric doesn't fit beside the other stats at 3 m. *Proposed.*

**Duets and songs with more parts.** One column per part, headed with "Part A", "Part B", "Part C" and the part's name from the song when it has one ("Part A · Freddie"). Rows are ranked within their part, and each part's first place gets a 150 px leader row with its own crown. In a part column the highlight moves to the second line in place of the chips, and other rows show notes and golden notes only. A column with more than 4 rows uses **compact rows**: 80 px, on one line, no chips. Three parts give three columns 560 px wide with **narrow rows**: small rows without stars.

**Rows that weren't scored.** A slot that received no frames (its mic was lost the whole song, or nobody sang) is dimmed to 50%, has no badge or bar, shows "—" for the score and "Not scored" in place of the rating word, says why on its second line ("Mic lost for the whole song", "No singing heard"), and is listed last. It offers no *Add a name* and is never saved.

*Alternatives in the prototype, for comparison:* **Card row**, tall cards side by side whose bars fill from the bottom; **Winner and list**, the one-singer card for first place with small rows beside it. Both fall back to the ranked list for duets.

**Actions (80 px, bottom right of the content area).** *Back to library* is the one primary (lime) `Button`; *Sing again* is a secondary `Button` to its right. Both have their glyph-free labels; the hint bar carries the glyphs.

## Scoring on this screen

Rust decides every number here. The frontend only draws them.

- **Score, stats and rating word** per slot come from the scorer (bd-p2.4). The rating word is `RatingGrade` from the score; its thresholds stay as they are.
- **Rank:** by score, highest first; equal scores share a rank. Rows that weren't scored have none. In a song with several parts, rank is within the part.
- **Duet score:** the average of each part's best score, rounded, out of 10,000, so it reads on the same scale as a solo score. A part with no scored row doesn't count. Shown with its rating word. *Proposed.*
- **Line ratings and combo** aren't shown. Combo stays in the result for later. *Proposed.*

## Records

*Proposed.* Phase 2 matches by name, because there are no profiles yet. Only scores that are saved count: named singers, never anonymous ones, never guests.

| Highlight | When |
| --- | --- |
| **New song record** | The score is equal to or higher than every earlier saved score of this song, and the song had at least one. A tie counts. Only the highest row of this result gets it |
| **New personal best** | Not a song record, and the score is equal to or higher than every earlier saved score of this song by the same name, which had at least one |

A first score on a song is neither, so a new song doesn't light up every row. The comparison uses scores saved before this result, so two singers of the same result never beat each other's "earlier" score. Difficulty and key don't matter: a score in another key is still valid (concept §10). Phase 5 replaces "same name" with "same profile".

## Add a name

The concept's ladder, Phase 2 form: an anonymous singer can keep their score by giving it a name, after singing and never before.

1. Confirm on *Add a name to keep this score* opens the **name picker** overlay, titled "Who sang on Mic 3?".
2. It lists the names of this machine's players (the list Get Ready uses), leaving out names already on another row of this result, then **Type a name**.
3. Picking a name, or typing one and confirming, saves the score under that name and closes the picker. The row shows the name, and its highlight if the score is a record or best. A typed name joins the player list, so Get Ready offers it next time.
4. Back closes the picker without saving. The row stays anonymous and still offers it.

**Typing.** A physical keyboard types straight into the field. With a pad, the field opens the design system's `OnScreenKeyboard` beside it, as in search: X deletes, RT adds a space, LT switches to digits, LB/RB move the cursor, *Done* confirms. Names are at most 24 characters. Confirming an empty field does nothing.

**After naming,** focus moves to the next anonymous row's button, or to *Back to library* when none is left.

*Sing again* keeps the names given here, so the next Get Ready has them on their mics.

## Arrival

*Proposed.* The few seconds that make it feel like a game. Rust's numbers are final when the screen opens; this is presentation only.

- Rows rise into place in reverse rank order, last place first and first place last, 160 ms apart, each over 260 ms.
- 160 ms after a row arrives, its score counts up from 0 over 1 s with an ease-out, while its bar grows and its stars fill. The rating word appears when the count ends.
- When a row's count ends, its highlight pops in (scale up to 118%, then settle, 320 ms) with a burst of sparks: about 90 gold and white sparks for a song record, 40 for a personal best. The leader's badge turns gold, its crown appears, and a smaller burst of gold sparks comes off it.
- In a duet, the duet score counts up last, over 800 ms.
- All of it takes about 2 to 3.5 s, depending on the number of rows.
- The first press of any button during the arrival ends it and shows the final state, and does nothing else, so an eager press never leaves the screen by accident.
- No sounds of its own for now (see "Open questions"). The `confirm` UI sound plays on actions as everywhere else.
- **Reduce motion:** everything is shown at once, with no rising rows, count, sparks or shine.
- Toasts held during Sing are shown now, merged by kind ([Shell spec](doc-8%20-%20Shell-Screen-Spec.md)).

## Components

| Region | Component(s) |
| --- | --- |
| Header | `Screen` reduced header, `IconButton` back |
| Background | `ScreenColor`, plus a still radial light from the top (new, `ResultsBackdrop`) |
| Summary line | Duet score pill with `StarRating` |
| Rows | **`ResultRow`** (new): leader, part leader, full, small, compact and narrow forms; score bar; dimmed "Not scored" state; highlight slot; optional action slot. **`ResultHero`** (new) for one singer |
| In rows | `MicTag`, `Tag` (difficulty), **`RankBadge`** (new, with crown), **`RecordBadge`** (new, gold pill with shine), `StarRating` (half stars), **`StatChip`** (new), `Button` (secondary, *Add a name*) |
| Sparks | **`SparkBurst`** (new): a canvas over the stage, gold and white particles from an element |
| Part columns | `SectionLabel` for "Part A · name" |
| Actions | `Button` primary and secondary |
| Name picker | `Overlay`, `Menu` for the names, `SearchField` as a plain text field, `OnScreenKeyboard` |
| Hint bar | `HintBar` |

New components needed: `ResultRow`, `ResultHero`, `RankBadge`, `RecordBadge`, `StatChip`, `SparkBurst` and the `ResultsBackdrop` light, added to the design system and gallery first. `StarRating` must draw half stars in `gold`. `SearchField` may need a variant without the search icon for the name field. The bar's fill uses the mic color from `tokens.json` mixed with transparency, never a new hex.

## Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move focus | D-pad, left stick | Arrows | Hover (no ring) |
| Confirm the focused action | A | Enter | Click |
| Back to library | B | Esc, Backspace | Back button in the header, right-click |
| End the count-up | Any button | Any key | Click |
| Menu, Search, Secondary, LB/RB, LT/RT, Sort | Nothing | Nothing | — |

In the name picker: move and confirm as usual, Back closes it. With a physical keyboard, Backspace deletes in the field and only Esc goes back.

Hint bar (in order): Ⓐ Select · Ⓑ Back to library. In the name picker: Ⓐ Select · Ⓑ Cancel, plus the on-screen keyboard's own hints with a pad.

## Focus

- **Initial focus:** *Back to library*, so A / Enter goes straight back to choosing.
- **Order:** the actions row, and above it every *Add a name* button, in row order. Up from the actions goes to the nearest *Add a name* button; Down from a row's button goes to the next one, then to the actions. Rows themselves aren't focusable: there is nothing to do on them.
- **Return:** closing the name picker without saving puts focus back where it was.
- **Focused item disappears:** after naming, as in "Add a name".
- **Loops:** none.

## Scaling with players and mics

| Mics | Solo song | Duet |
| --- | --- | --- |
| 1 | The one-singer card, centered | One column per part; the part with no mic shows "Nobody sang this part" in its column and has no duet score share |
| 2 | Leader row and one full row | One full row per column |
| 4 | Leader row and three full rows | Up to 4 full rows per column |
| 8 | Leader row, then two columns of small rows | Columns with more than 4 rows use compact rows |

A party bigger than the number of mics doesn't change this screen: it shows mic slots of this song only.

## States

| State | What shows |
| --- | --- |
| Loading the result | The header and actions at once; the rows area empty until `result_get` answers, which is from memory and instant in practice |
| Result can't be loaded | `Notice`: "The results of this song couldn't be loaded. Your scores were saved." Actions stay. (Scores are saved at finish, before this screen opens.) |
| Nobody scored | All rows "Not scored", and a `Notice`: "No mic heard any singing, so nothing was saved." |
| Saving a name fails | The picker stays open with a `Notice`: "The name couldn't be saved. Try again." |

## Copy

- Header: "Song title — Artist".
- Summary: "Duet score".
- Parts: "Part A", "Part B", "Part C", "Part A · Freddie", "Nobody sang this part".
- Rows: "Mic 3", "Easy", "Normal", "Hard", "New song record", "New personal best", "87% of notes", "12 of 14 golden notes", "Best line 96%", "Not scored", "—".
- Rating words: "Tone Deaf", "Amateur", "Wannabe", "Hopeful", "Rising Star", "Lead Singer", "Superstar".
- Actions: "Back to library", "Sing again", "Add a name to keep this score".
- Name picker: "Who sang on Mic 3?", "Type a name", "Done".
- Hints: "Select", "Back to library", "Cancel".
- Notices: as in "States".

## Navigation

| From | To |
| --- | --- |
| Sing, at the song's end, *End song* or *Skip outro* | Results, with the result id from `sing_session_finish` |
| *Back to library*, B, the header's back button | Library, with focus on the song just sung, keeping the shelf and sort it had |
| *Sing again* | Get Ready for this song with the same setup: mics, parts, difficulties, key, and the names given here. Until bd-p2.8's screen is built, that's today's Get Ready |

Quit to library from the pause menu never reaches Results.

## Data from Rust

| Data | Source | Status |
| --- | --- | --- |
| Result: song id, key, per slot singer, mic, part, difficulty, stats, rating, best line, whether frames arrived | `result_get(id)` | Exists |
| Song title, artist, part names, screen color | Library song detail and the song's parts | Exist |
| Mic colors and numbers | Mic registry | Exists |
| Reduce motion | Setting `reduce_motion` | Exists |
| Player list for the name picker | `aura_players` (Phase 2's allowed `localStorage` key) | Exists |

**Rust changes this spec needs**

| Change | Why |
| --- | --- |
| `SingSlotResult` gains `slot_index`, `rank` (optional) and `highlight` (optional `SongRecord` or `PersonalBest`) | Rank and records are decisions, so Rust makes them |
| `SingSessionResult` gains `part_scores` (best score per part, optional) and `duet_score` (optional, songs with more than one part) | Same |
| `sing_session_finish` computes highlights from the scores saved before it, inside its transaction | So a result never competes with itself |
| `result_name_slot(result_id, slot_index, name) -> SingSessionResult`: for an anonymous slot that received frames, saves its scores row (`is_guest = false`, as for Phase 2 names), computes its highlight against scores saved before this result, and updates the cached result | *Add a name* |
| Library focus on a given song id when returning from Results | *Back to library* lands on the song just sung. Check whether the Library's focus memory already does it |

## Removals

- `ResultsView.tsx`, its confetti (`canvas-confetti`, if nothing else uses it) and its hard-coded mic colors.
- The `results` route's legacy rendering in `LegacyScreenRouter.tsx`.

## Changes to other documents

To apply when this spec is approved.

| Document | Change |
| --- | --- |
| [UX Concept](../product/doc-1%20-%20UX-Concept.md) | §5.5 points to this spec and summarizes it. Duet score as an average |
| `AGENTS.md` §7 | This spec is in the approved list; Results leaves the legacy list once built |
| [Shell spec](doc-8%20-%20Shell-Screen-Spec.md) | Results hint bar: "Ⓐ Select · Ⓑ Back to library" |
| [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md) | Results leaves "Not designed yet". Gold includes record highlights, the leader's badge, crown, rim and rating word. Results may use sparks, off under reduce motion |
| [Design System](../design/doc-6%20-%20Design-System.md) | The new components above, `StarRating` half stars |
| Legacy: doc-21 | Points to this spec |

## Decisions

Product owner's decisions in bd-p2.10, 2026-11-07:

1. Rating words stay as they are: Tone Deaf to Superstar, with today's thresholds.

Proposed by the planner, to confirm in the prototype review:

2. Ranked list of rows; two columns from 5 rows; one column per part in duets.
3. Duet score is the average of the parts' best scores, out of 10,000.
4. Records by name in Phase 2: song record and personal best, ties count, first scores don't.
5. Difficulty on every row. The key isn't shown (product owner, 2026-11-09).
6. Stats: notes hit, golden notes, best line share. No combo, no line ratings.
7. *Add a name* on scored anonymous rows, picking from the player list or typing.
8. Initial focus on *Back to library*; rows aren't focusable.
9. A game look: score bars in the mic's color, crown and gold rim for the leader, stars, stat chips, a still stage light. No striped or moving background (product owner, 2026-11-09).
10. Arrival: rows rise in reverse rank order and count up, highlights pop with sparks; the first press ends it; no sounds.
11. The song's screen color as the background.

## Open questions

- Which layout: ranked list, card row, or winner and list.
- Does Results need sounds of its own: a soft tick while counting, a fanfare for a song record? They'd make it feel more like a game, but may grate at a loud party.
- Should *Sing again* be the primary action instead, for groups that repeat songs? The concept says *Back to library*.
- Is a best line's text worth showing somewhere, for example under the leader's row only?
