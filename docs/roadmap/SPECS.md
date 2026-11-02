# Spec work

> **Status:** living list · 2026-11-02 · Part of [../ROADMAP.md](../ROADMAP.md).
> Specs need the product owner and are never done by an agent. Phases ([PHASE_0.md](PHASE_0.md), [PHASE_1.md](PHASE_1.md), …) contain implementation only; each spec here names the implementation step that waits for it, so specs are written while an agent works through the steps before that.

## How a spec gets done

1. Draft in `docs/screens/<screen>.md` from `_TEMPLATE.md`, derived from [../UX_CONCEPT.md](../UX_CONCEPT.md). An agent may prepare a draft, but the decisions are the product owner's.
2. Each spec lists the **design-system components** it needs and the **data it needs from Rust**.
3. The product owner approves it; the status line here moves to *approved* with the date.
4. Gaps the spec finds in steps that have already landed become new changesets in the current or next phase. They don't reopen a landed step.

---

## Phase 1 and 2

### S1.0 Input map and domain model — **confirmed 2026-11-02**

The decisions are made; applying them to the guidelines and to `glyphs` is implementation step 1.7 in [PHASE_1.md](PHASE_1.md).

Why it was needed: the guidelines, the concept and the code disagreed.

| Action | `UI_UX_GUIDELINES.md` §4 | `UX_CONCEPT.md` §9 | `useGameInput.ts` |
| --- | --- | --- | --- |
| Favorite | X / **F** | X / X | X / Tab / M / R |
| Search | Y / **/** | Y / **F** or / | Y / / |
| Menu button | Pause (in song) | **Mic check** (outside song), pause (in song) | Start / F1 |
| Typing a letter | — | **opens search** | — |
| Jump A–Z | LT/RT · PgUp/PgDn | hold Y · type a letter | LT/RT · PgUp/PgDn |

**Principles**

1. **The pad decides.** Every action has exactly one pad button. Keyboard and mouse get the same set of actions, never more. A party mostly uses one controller passed around, or a wireless keyboard on the couch.
2. **Buttons by position, labels by controller family.** Read buttons through the browser's standard gamepad mapping (bottom / right / left / top face, shoulders, triggers, View, Menu). Show the labels of the controller in hand.
3. **Each button means the same everywhere.** Context changes *what* gets confirmed or which list is jumped, never the meaning of a button. One exception: Menu pauses during a song.
4. **No holds, no combos, no stick clicks** in v1. They're hard to discover, and stick clicks are easy to hit by accident.
5. **Keyboard shortcuts are single, mnemonic keys.** Typing goes into a text field only when one is focused. The pad has to open search with a button anyway, so the keyboard does the same.

**Map**

| Action | Pad (position · Xbox / PlayStation / Nintendo) | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move focus | D-pad, left stick (with repeat) | Arrows | Hover moves logical focus (no ring) |
| Confirm / sing | Bottom face · A / ✕ / B¹ | Enter | Click (a single click on a song sings) |
| Back | Right face · B / ○ / A¹ | Esc, Backspace² | Back button, right-click |
| Secondary (favorite, remove mic, …) | Left face · X / □ / Y | F | The item's own button |
| Search | Top face · Y / △ / X | `/` or Cmd/Ctrl+F | Search field |
| Previous / next tab or section | LB / RB · L1 / R1 · L / R | Q / E | Click tab |
| Jump A–Z (previous / next letter) | LT / RT · L2 / R2 · ZL / ZR | PgUp / PgDn | Letter rail |
| Fast scroll | Right stick up/down | Home / End (top / bottom) | Wheel |
| Sort / options for the current list | View · ⧉ / Create / − | S | Sort button |
| Mic check (outside a song) | Menu · ☰ / Options / + | M | Mic strip |
| Pause (in a song) | Menu, or Back | Esc, Space, P | Click → pause button |

¹ **Nintendo controllers:** the button *labelled* A sits on the right. Confirm defaults to the right face for Nintendo-family pads and the bottom face for all others. The setting is **Confirm button: Automatic / Bottom / Right**, replacing a plain A/B swap. Back always takes the other of the two buttons, so they swap together.

² In a focused text field Backspace deletes text and only Esc goes back. An empty field ignores Backspace, so holding it never closes search.

**Controller handling**

- **Family detection:** from `gamepad.id` vendor IDs (`045e` Microsoft, `054c` Sony, `057e` Nintendo). Anything else is "generic" and shows Xbox labels. Glyphs follow the family of the controller that was used last.
- **Several controllers at once:** any connected controller drives the UI. There's no ownership: controllers don't belong to players, mics do.
- **Never used:** the Home/Guide button (the OS owns it), stick clicks, the PlayStation touchpad, rumble.
- **Repeat:** directions repeat after 320 ms, then every 110 ms. Left-stick dead zone 0.5. The right stick scrolls proportionally to how far it's pushed.
- **Steam controller / Steam Deck:** detected as its own family (`28de`), but v1 shows Xbox labels. Steam's own glyphs come later with the Steam keyboard.

**Rules from the review** (2026-11-02)

- **Top face is always Search.** No screen gives it another meaning. Get Ready's *Preview in this key* is an ordinary button; in Get Songs, A on a result opens its details, and *Get* is a button there.
- **On-screen keyboard:** X deletes (secondary) and LB/RB move the text cursor (previous/next). Space and *Done* are keys on the grid; Y stays Search and Menu stays Mic check. Right or *Done* moves into the results, Back closes search.
- **No keyboard combos** apart from Cmd/Ctrl+F. Get Ready has no Cmd/Ctrl+Enter: focus already starts on Start when the defaults are complete.
- **Pause menu:** Back and Menu both resume (with the count-in), the same as choosing *Resume*.

**Why not type-to-search?** It saves one key press, but only if no letter is a shortcut. The alternatives are moving shortcuts onto modifier combos, which can't show as single glyphs in the hint bar, or making letters behave differently by context. Neither is worth it: the pad already needs a button to open search, and `/`, Cmd/Ctrl+F and Y all open it with the field focused.

**Domain model** (from the concept): mics by number; singers = anonymous / guest / profile; parts A/B/…; difficulty easy/normal/hard; key −6…+6; no modes, no "next in line", no battle. Copy "tonight" → "this session".

- **Mic numbers are stable.** Removing Mic 2 of three leaves Mic 1 and Mic 3; the next new mic takes the lowest free number.
- **No cap on mics.** Layouts are designed and tested for up to 8.
- **Inputs and mics.** An *input* is one mono channel of one audio device (a 32-channel interface has 32 inputs, a stereo receiver for two wireless mics has 2). Several devices can be used at once. A *mic* is an input someone added to the game: only mics get a number and a color, appear in the mic strip, are listened to and are scored. Nothing becomes a mic automatically; with no mics the header says *Set up mics*.
- **Adding a mic** (First Run, Mic check, Settings › Mics): mainly **by sound**, "Sing into the mic you want to add": the app listens to every input of every device while this is open and offers the one that hears a voice ("Found: Focusrite 18i20 · Input 7"). Fallback: a list grouped by device and collapsed ("Focusrite 18i20 · 18 inputs ›"), each input with a live meter. Get Ready's "sing to add a mic" only picks among configured mics that aren't assigned yet; a new mic is added in Mic check (Menu, from Get Ready too).
- **Mic colors are chosen by the user** so they match the colored rings on the physical mics. Each mic keeps its color until someone changes it. The palette has about 12 colors named after common ring colors (red, blue, green, yellow, orange, purple, pink, cyan, white, grey, mint, magenta); the picker shows the names and preselects one no other mic uses. Shades stay clearly apart from lime (focus), gold (reward) and the warning amber. Past 12 mics colors may repeat; the number is always shown with the color. The exact colors are design work in the reference design system.
- **Latency belongs to the device**, not the machine: every mic on one device shares that device's offset, and the latency test measures each device in use.
- **Parts** are labelled *Part A*, *Part B*, …; a name from the song file (duet singer names) shows as a subtitle. "P1/P2" never appears in the UI. The model allows any number of parts; specs and tests cover 1 and 2 (UltraStar has only two, see [SONG_FORMAT.md](SONG_FORMAT.md)), and 3+ works without being polished.

### S1.1 Screen specs for the core loop — **open**

One file each in `docs/screens/`, replacing the old specs of the same name. Listed in the order they're needed.

| Spec | Needed by | Must settle | Status |
| --- | --- | --- | --- |
| `shell.md` (global frame) | Phase 2.4 Header frame | Header regions and widths, tab behaviour, mic strip states (connected / missing; level only on listening screens), download badge and session chip visibility rules (hidden until their phases), hint bar per route, overlay stack behaviour, back from a tab. | approved 2026-11-02 ([shell.md](../screens/shell.md)) |
| `library.md` | Phase 2.5 Library | Shelf list (which shelves, counts, empty shelves hidden or shown), grid size per row at 1080p, detail strip fields, preview timing (600 ms rest, crossfade), sort cycle, search overlay incl. on-screen keyboard placement next to live results, suggestions row and "Search online" row, empty / scanning / broken-song states. | open |
| `get_ready.md` | Phase 2.6 Get Ready | Layout for 1, 2 and 3+ parts; mic slot anatomy; "sing to add a mic" rules (threshold, which mic wins, timeout); singer picker contents; difficulty and key controls; default restoration rules; missing-mic notice; Start rules. | open |
| `singing.md` | Phase 2.7 Sing | Lane and lyric layout for 1 / 2 / 3+ parts and 1 / 4 / 8 mics; score bar; skip intro; pause menu; auto-pause copy; what the highway draws from Rust events. | open |
| `results.md` | Phase 2.8 Results | Card layout for 1–8 slots, duets, personal best highlight, "add a name", actions. | open |

The Rust data each spec needs feeds Phase 2's song and scoring events; anything the store (1.3), mic registry (1.5) or library API (1.6) turns out to be missing becomes a new changeset (see rule 4 above).

**Done when:** the five specs are approved by the product owner. Phase 1 doesn't wait for any of them; in Phase 2 each step waits only for its own spec.

---

## Later phases

Not started. Each must be approved before the phase step that builds it.

| Spec | Needed by |
| --- | --- |
| Plugin contract v2 (concept §8) | Phase 3 (3.1) |
| `get_songs.md`, downloads tray, toasts | Phase 3 (3.3) |
| `settings.md` (rewrite of the superseded one) | Phase 4 (4.1) |
| `mic_check.md` incl. mic identify | Phase 4 (4.2) |
| Latency test | Phase 4 (4.3) |
| `first_run.md` | Phase 4 (4.4) |
| Sessions, singer picker, Players overlay, profiles | Phase 5 |
