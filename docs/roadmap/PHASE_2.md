# Phase 2 — The core loop

> **Status:** not planned in detail yet · 2026-11-02 · Part of [../ROADMAP.md](../ROADMAP.md) (step list there). Spec work: [SPECS.md](SPECS.md).
> This file holds the parts of Phase 2 that are already worked out, starting with the header frame and design-system components moved here from Phase 1.
> Tickets, readiness and dependencies: [PHASE_2_BACKLOG.md](PHASE_2_BACKLOG.md).

## Rules

**Findings for every step.** When a step lands, the same commit adds an entry at the bottom of this file under *Findings*: `### <step> <title> (<date>)` with what was done, anything that deviates from the plan, measurements, and follow-ups for later steps. A step without its entry isn't done.

### Components come with their screen

Each screen step (2.5 Library, 2.6 Get Ready, 2.7 Sing, 2.8 Results) starts by adding the design-system components its **approved** spec lists: typed, in the gallery with their states, `focused` prop, tokens only, sizes per the guidelines. A screen step waits only for its own spec, never for the others. The lists below are the expectation from the concept and the current kit; the specs' component lists are final.

---

## 2.4 Header frame and shared components

> **Spec:** [`shell.md`](../screens/shell.md), approved 2026-11-02. Needs Phase 1's mic registry (1.5), focus manager (1.10) and shell (1.11).

**Header frame** (per `shell.md`): full header with `TabBar` on Library / Get songs / Settings, reduced header on Get Ready / Results, none on Sing; mic strip from `mics_list` / `mics_changed` / `mic_levels`; download badge and session chip hidden until Phases 3 and 5; `HintBar` content per route. Fills the slots left empty in 1.11. Legacy screens keep rendering full-window until their replacement lands.

| Component | Note |
| --- | --- |
| `Overlay` | Modal container with scrim, focus scope and B/Esc close (generalises `Menu`). |
| `Toast` | Non-blocking, bottom-right, 4 s; suppressed during Sing. |
| `MicStrip` | One dot per configured mic: connected / missing, plus a live level on listening screens; replaces the avatar stack in `PartyStatus`. |
| `Screen` | A `tabs` slot for the full header and a reduced variant (back + song title). |
| Mic palette | The `mic-1…8` tokens become ~12 named ring colors ([SPECS.md](SPECS.md) S1.0), taken from the reference design system once they are designed there; `micColor` takes the mic's palette key instead of its number. |
| `SideNav` | No longer takes LB/RB (they always switch tabs, `shell.md`). |
| Copy updates | `KeyButton` wide keys drop the "Y = Space" glyph; `PlayerChip` "Sang N× tonight" → "this session"; `MicCard` Part toggle naming A/B/…; remove "next in line" wording. |

**Done when:** the header frame matches `shell.md` on every route, and each component above is in the gallery and passes the guidelines' Definition of Done items that apply to components.

## Components expected per screen step

**2.5 Library** (`library.md`):

| Component | Note |
| --- | --- |
| `CoverGrid` | Virtualised grid of `SongTile`, row-by-row `translate3d` scrolling, integrates with `FocusRegion`. |
| `ShelfList` | Vertical shelf list with counts (may be a `SideNav` variant). |
| `SongDetailStrip` | Metadata, flags, best score + holder, `PreviewIndicator`. |
| `OnScreenKeyboard` | Alphabetical grid (9 columns, from `KeyButton`), not QWERTY: fewer moves with a D-pad and no typing skill needed. Rows: letters, digits, then Space / Delete / accents & symbols page / Done. Pad shortcuts: X = Delete, LB/RB move the text cursor; Y and Menu keep their global meaning (S1.0). Sits beside the live results, so Right (or Done) moves from the keyboard into them; Back closes search. A suggestions row above it (top matching titles/artists). Hidden whenever the last input is the keyboard or mouse. |
| `ScanProgress` | Thin line under the header with text. |

**2.6 Get Ready** (`get_ready.md`):

| Component | Note |
| --- | --- |
| `MicSlot` | `MicTag` + singer name + difficulty `Segmented` + `MicLevel`; empty "+ Add a mic" variant. Likely evolves `MicCard`. |
| `Stepper` | Signed numeric ‹ −2 › with a secondary label ("original: C major"); `Slider` and `Picker` don't fit. |
| `SingerPicker` | List with sections (This session · All profiles · New guest · Anonymous); profiles section empty until Phase 5. |

**2.8 Results** (`results.md`):

| Component | Note |
| --- | --- |
| `ResultCard` | Rank, singer, difficulty badge, score, rating word, stats, personal-best highlight. |

**2.7 Sing** (`singing.md`): `ScoreCard`, `PitchLane`, `LyricLine` and `Menu` exist; the spec says what changes.
