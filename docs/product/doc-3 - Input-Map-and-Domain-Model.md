---
id: doc-3
title: Input Map and Domain Model
type: specification
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - product
  - input
---
# Input Map and Domain Model

> **Status:** confirmed 2026-11-02.

The decisions are made; applying them to the guidelines and to `glyphs` is implementation step bd-p1.7 in the Phase 1 epic.

Why it was needed: the guidelines, the concept and the code disagreed.

| Action | [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md) §4 | [UX Concept](doc-1%20-%20UX-Concept.md) §9 | `useGameInput.ts` |
| --- | --- | --- | --- |
| Favorite | X / **F** | X / X | X / Tab / M / R |
| Search | Y / **/** | Y / **F** or / | Y / / |
| Menu button | Pause (in song) | **Mic check** (outside song), pause (in song) | Start / F1 |
| Typing a letter | — | **opens search** | — |
| Jump A–Z | LT/RT · PgUp/PgDn | hold Y · type a letter | LT/RT · PgUp/PgDn |

**Principles**

1. **The pad decides.** Every action has exactly one pad button. Keyboard and mouse get the same set of actions, never more. A party mostly uses one controller passed around, or a wireless keyboard on the couch.
2. **Buttons by position, labels by controller family.** Read buttons through the browser's standard gamepad mapping (bottom / right / left / top face, shoulders, triggers, View, Menu). Show the labels of the controller in hand.
3. **Each button means the same everywhere.** Context changes *what* gets confirmed or which list is jumped, never the meaning of a button. Four exceptions: Menu pauses during a song, Menu opens Get Songs on the Library and Settings on Get Songs ([Get Songs Spec](../screens/doc-33%20-%20Get-Songs-Spec.md), decision 11, 2026-11-16), LT/RT are *123*/*ABC* and Space on the on-screen keyboard, and on Get Ready, which has no search, X picks a slot up and places it and Y removes a mic ([Get Ready spec](../screens/doc-29%20-%20Get-Ready-Screen-Spec.md), product owner 2026-11-08).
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
| Jump to the previous / next section or page | LT / RT · L2 / R2 · ZL / ZR | PgUp / PgDn | Wheel |
| Fast scroll | Right stick up/down | Home / End (top / bottom) | Wheel |
| Sort / options for the current list | View · ⧉ / Create / − | S | Sort button (on the Library it cycles the list in [Library spec](../screens/doc-24%20-%20Library-Screen-Spec.md)) |
| Mic check (outside a song and the Library) | Menu · ☰ / Options / + | M | Mic strip |
| Random (Library) | Menu · ☰ / Options / + | R | Random in the hint bar |
| Pause (in a song) | Menu, or Back | Esc, Backspace, Space, P | None |
| Skip 5 s (in a song, no hint shown) | D-pad Left / Right | Left / Right | Click the overview strip to jump |

¹ **Nintendo controllers:** the button *labelled* A sits on the right. Confirm defaults to the right face for Nintendo-family pads and the bottom face for all others. The setting is **Confirm button: Automatic / Bottom / Right**, replacing a plain A/B swap. Back always takes the other of the two buttons, so they swap together.

² In a focused text field Backspace deletes text and only Esc goes back. An empty field ignores Backspace, so holding it never closes search.

**Controller handling**

- **Family detection:** from `gamepad.id` vendor IDs (`045e` Microsoft, `054c` Sony, `057e` Nintendo). Anything else is "generic" and shows Xbox labels. Glyphs follow the family of the controller that was used last.
- **Several controllers at once:** any connected controller drives the UI. There's no ownership: controllers don't belong to players, mics do.
- **Never used:** the Home/Guide button (the OS owns it), stick clicks, the PlayStation touchpad, rumble.
- **Repeat:** directions repeat after 320 ms, then every 110 ms. Left-stick dead zone 0.5. The right stick scrolls proportionally to how far it's pushed.
- **Steam controller / Steam Deck:** detected as its own family (`28de`), but v1 shows Xbox labels. Steam's own glyphs come later with the Steam keyboard.

**Rules from the review** (2026-11-02)

- **Top face is Search wherever there is search.** Get Ready has none, so there it removes a mic (exception above). Get Ready's *Preview* is an ordinary focus stop; in Get Songs, A on a result opens its details, and *Get* is a button there.
- **On-screen keyboard:** X deletes (secondary), LB/RB move the text cursor (previous/next), LT switches between letters and digits, and RT adds a space. Space, Delete, *123*/*ABC* and *Done* are also keys on the grid. Y returns from results to the keyboard and does nothing on the grid. Menu does nothing in search. Right or *Done* moves into the results. Back from results returns to the keyboard, and Back from the keyboard closes search. See the [Search Overlay spec](../screens/doc-25%20-%20Search-Overlay-Spec.md).
- **No keyboard combos** apart from Cmd/Ctrl+F. Get Ready has no Cmd/Ctrl+Enter: focus already starts on Start when the defaults are complete. On Get Ready, Delete removes a mic and the mouse moves slots by drag and drop.
- **Pause menu:** Back and Menu both resume (with the count-in), the same as choosing *Resume*. A on Key or Guide vocal starts adjusting it, as every value row does ([UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md) §5 rule 3): Left and Right change it, A finishes, B puts it back. Back resumes only when nothing is being adjusted. See the [Sing spec](../screens/doc-26%20-%20Sing-Screen-Spec.md).
- **The mouse is a convenience:** pad alone and keyboard alone reach everything, and anyone with a mouse has a keyboard nearby. So there's no pause button during a song.

**Why not type-to-search?** It saves one key press, but only if no letter is a shortcut. The alternatives are moving shortcuts onto modifier combos, which can't show as single glyphs in the hint bar, or making letters behave differently by context. Neither is worth it: the pad already needs a button to open search, and `/`, Cmd/Ctrl+F and Y all open it with the field focused.

**Domain model** (from the concept): mics by number; singers = anonymous / guest / profile; parts A/B/…; difficulty easy/normal/hard; key −6…+6; no modes, no "next in line", no battle. Copy "tonight" → "this session".

- **Mic numbers are stable.** Removing Mic 2 of three leaves Mic 1 and Mic 3; the next new mic takes the lowest free number.
- **No cap on mics.** Layouts are designed and tested for up to 8.
- **Inputs and mics.** An *input* is one mono channel of one audio device (a 32-channel interface has 32 inputs, a stereo receiver for two wireless mics has 2). Several devices can be used at once. A *mic* is an input someone added to the game: only mics get a number and a color, appear in the mic strip, are listened to and are scored. Nothing becomes a mic automatically; with no mics the header says *Set up mics*.
- **Adding a mic** (First Run, Mic check, Settings › Mics): mainly **by sound**, "Sing into the mic you want to add": the app listens to every input of every device while this is open and offers the one that hears a voice ("Found: Focusrite 18i20 · Input 7"). Fallback: a list grouped by device and collapsed ("Focusrite 18i20 · 18 inputs ›"), each input with a live meter. Get Ready's "sing to add a mic" only picks among configured mics that aren't assigned yet; a new mic is added in Mic check (Menu, from Get Ready too).
- **Mic colors are chosen by the user** so they match the colored rings on the physical mics. Each mic keeps its color until someone changes it. The palette has about 12 colors named after common ring colors (red, blue, green, yellow, orange, purple, pink, cyan, white, grey, mint, magenta); the picker shows the names and preselects one no other mic uses. Shades stay clearly apart from each other and read with dark digits on them (Encore's `MIC_COLORS`). Past 12 mics colors may repeat; the number is always shown with the color. The exact colors are design work in the reference design system.
- **Latency belongs to the device**, not the machine: every mic on one device shares that device's offset, and the latency test measures each device in use.
- **Parts** are labelled *Part A*, *Part B*, …; a name from the song file (duet singer names) shows as a subtitle. "P1/P2" never appears in the UI. The model allows any number of parts, and the parser reads three (P1–P3). The Sing spec lays out 1, 2 and 3 parts (see also [Song File Format](../engineering/doc-11%20-%20Song-File-Format.md)).

