---
id: doc-5
title: UI/UX Guidelines
type: guide
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T19:59:00Z'
tags:
  - ui
---
# AuraKaraoke — UI & UX Guidelines

This is the **single source of truth for how the game looks, reads and responds**. It replaces the former "Royal Indigo" baseline. Every new screen, overlay and component must follow it.

- Visual values (colors, type, spacing, radii, sizes, focus): the **After Hours** design system — tokens in [`apps/desktop/src/design-system/tokens.json`](../apps/desktop/src/design-system/tokens.json), components documented in [Design System](doc-6%20-%20Design-System.md).
- Per-screen behaviour: [`docs/screens/`](./screens/). Start every new screen from [Screen Spec Template](../screens/doc-7%20-%20Screen-Spec-Template.md).
- Design references (concepts, not production code):
  - Screen concepts, 6 clickable 1920×1080 artboards: https://claude.ai/artifact/4qa8RsrrMbPu8w4e8wfa2K
  - Design system "After Hours" (tokens, brand book, component previews): https://claude.ai/artifact/SzxthTfULkiG6qjsbYFGZK

"After Hours" is the working name of the **look**, not of the game.

**Precedence:** `tokens.json` and the design system README win for visual values. This document wins for the product rules in §1. If code and docs disagree, fix the code, or ask.

> **Migration status.** Screens built before After Hours (`SongSelectionStage`, `ReadyLobbyScreen`, `GameplayView`, `ResultsView`, `SettingsView`, overlays) still use the old Royal Indigo look and the `aura-*` Tailwind colors. Their old specs live in [`screens/legacy/`](./screens/legacy/) and describe *current behaviour only*. Do not copy their visuals. When you touch one of them substantially, migrate it to the matching new spec instead of extending the old style.

---

## 1. Product rules (non-negotiable)

1. **Big screen first.** Built for a TV at 1920×1080, read from the couch (~3 m). Every layout is designed in 1080p pixels inside `<Stage>`, which scales it to the window and grows its canvas so there are no black bars. So a canvas is never smaller than 1920×1080, and a layout must use extra width or height sensibly. Nothing is designed phone-first.
2. **Pad alone and keyboard alone reach everything.** The mouse is a convenience and needs no path of its own, because anyone with a mouse has a keyboard nearby. Nothing is reachable only by mouse.
3. **Button hints follow the last pad or keyboard used.** They switch between pad (A/B/X/Y/LB/RB…) and keyboard (Enter/Esc/F/Q/E…). Using the mouse changes nothing about them: it has no glyphs, and the hints stay as they were. Never show two devices' glyphs at once. The mouse cursor hides 3 s after another input takes over. (`InputDeviceProvider` does this; see §4.)
4. **Any number of players.** Usually 2, often 4, sometimes more. The party is a list of any length. Never assume "Player 1 / Player 2".
5. **Players and microphones are separate things.**
   - A **player** is a person in this session's party: a name and initials. Players have **no color**.
   - A **mic** is a device with a fixed number and a fixed color (Mic 1 cyan, Mic 2 pink …).
   - Mics are passed around, so each song has a mapping *mic → player*. Only players holding a mic sing that song. A mic with nobody assigned sits the song out.
   - **Color belongs to the mic, the name belongs to the player.** On the singing screen, the mic's color and number identify who is who: cards and lane labels show both, and pointers show the color only.
6. **Scale by part by default.** One pitch lane per *part* (Duet: Part A + Part B), with every singer on a part drawing a pointer in that lane. The **Lanes** setting can give each mic its own lane instead. Score cards sit in one row, one per active mic. Layouts work for 1–8 singers ([Sing spec](../screens/doc-26%20-%20Sing-Screen-Spec.md)).
7. **One focus, always visible.** A single lime focus ring shows what the pad/keyboard acts on. In browse grids, unfocused items dim. Mouse hover only brightens; it never draws the ring.

### Never do

- No fixed P1/P2 (or "Player 1 color") anywhere: code, copy, layout.
- No per-player colors. Color comes from the mic.
- No hover-only actions; no action reachable only by mouse. Two exceptions on the Library: the empty heart shows only on mouse hover (X and F still work), and the mouse has no direct section jump (the wheel scrolls).
- No text under 20 px at 1080p (glyph/overline styles inside components excepted).
- No controls outside the TV-safe area (96 px left/right, 56 px top, 44 px bottom).
- No second lime highlight. Lime = "you are here / do this", aim for one lime thing per screen.
- No emoji. Use the `Icon` set.
- No hard-coded hex/rgba in screens. Use tokens (CSS vars, `ah-*` Tailwind classes, or components). The only exception is per-song art colors and the screen color taken from a cover, which are content data. `screen-default` and `card-veil` are tokens.
- No shadows for depth. Use surface steps (`stage` → `surface-row` → `surface` → `surface-raised`).
- No new one-off controls when a design-system component exists. Extend the component instead (§3).

---

## 2. Visual system (summary)

Full values live in `tokens.json` / `tokens.css`; this is the cheat sheet.

| Area | Rule |
| --- | --- |
| Look | Dark "stage after hours": near-black violet ground, playful and loud where it counts, never cluttered. |
| Ground & surfaces | `stage` #0D0B14 · `surface-row` · `surface` #17141F · `surface-raised` #211D2B (focused/hover) · `surface-sunken` (unused mic). |
| Text | `ink` primary · `ink-soft` secondary · `ink-muted` tertiary (still ≥ 6:1). `ink-disabled` only for disabled shortcuts and empty slots, never readable text. |
| Focus / primary | `focus` #D7FF3A lime with `on-focus` text. Focus ring, the one primary button, the selected value, the sung part of a lyric. Never decoration. |
| Reward | `gold` #FFC94D: golden notes, stars, the leader, the *Perfect!* rating word. Nothing else. |
| Warnings | `warn` #FFB547, always with an icon or in a sentence (so it's never confused with a mic color). Use `Notice`. |
| Mic colors | Each mic's color is **chosen by the user** to match the colored ring on the physical mic, from 12 named ring colors that stay clearly apart from lime, gold and `warn`: `mic-red` #FF4D5E · `mic-blue` #5B8CFF · `mic-green` #2FD45F · `mic-yellow` #FFF04D · `mic-orange` #FF8A3D · `mic-purple` #9B6BFF · `mic-pink` #FF8FC0 · `mic-cyan` #35D0F5 · `mic-white` #FFFFFF · `mic-grey` #8E8F99 · `mic-mint` #6FEDC4 · `mic-magenta` #F050E6. Never derive a color from a player. **The mic number is always shown with the color**, except on Sing's pointers, where the card and lane label beside them show it. |
| Over video | The video stays visible: see the [Sing spec](../screens/doc-26%20-%20Sing-Screen-Spec.md) for its light scrim and lane tint, and for text and notes that carry their own dark edge. `pause-scrim` behind dialogs. |
| Fonts | Bricolage Grotesque (`--font-display`): titles, lyrics, scores, primary labels. Manrope (`--font-sans`): everything else. Use the `ah-text-*` classes (`ah-text-title-l`, `ah-text-body`, …). |
| Sizes | Body ≥ 20 px. Controls 40 / 64 / 84 / 104 px (`control-s/m/l/xl`); nothing below 44 px except the A–Z rail. |
| Spacing | 4/8/12/16/24/32/48/64 (`space-1…8`). Safe margins `safe-x` 96, `safe-top` 56, `safe-bottom` 44. |
| Radii | 6 / 10 / 18 / 24 / 32 / pill. |
| Focus ring | 4 px lime, 8 px offset. Focused tile scales to 1.04; unfocused tiles dim to 0.72. |
| Motion | 180 ms `cubic-bezier(.2,.8,.2,1)`; rating pops 600 ms. Off under `prefers-reduced-motion` and the in-game "Reduce motion" setting (`<Stage reduceMotion>`). |
| Icons | 24 px stroke, 2.2 px round stroke, `currentColor`, from `Icon`. Missing icon? Add it to the `Icon` set in the same style; don't import a different family into new screens. |
| Artwork | Real cover art / videos when available. Otherwise `SongArt` (field, disc, band from the song's own bg/fg). |

### Screen anatomy (1080p)

```
┌ safe-top 56 ─────────────────────────────────────────────────────┐
│ Header 88px:  [‹]  Title (title-l) count      …status (Party/Mics)│
│ 32px                                                              │
│ Tabs or controls                                                  │
│ 32px                                                              │
│ Content                                                           │
│                                                                   │
│ HintBar (pinned)                                                  │
└ safe-bottom 44 ─────────────── safe-x 96 left and right ─────────┘
```

`<Screen>` implements this. Full-bleed screens (singing) still keep every control inside the safe area.

---

## 3. Building UI: components first

New screens are built from **`apps/desktop/src/design-system`** (import from `'../design-system'` or the relative equivalent):

```tsx
import { Stage, Screen, TabBar, SongTile, Button, PartyStatus } from '../design-system';

<Stage reduceMotion={settings.reduceMotion}>
  <Screen
    title="Choose a song"
    count={`${songs.length} songs`}
    onBack={goBack}
    status={<PartyStatus players={party.map((p) => p.name)} mics={micLevels} />}
    hints={[
      { action: 'move', label: 'Move' },
      { action: 'confirm', label: 'Sing this' },
      { action: 'favorite', label: 'Favorite' },
      { action: 'back', label: 'Back' },
    ]}
  >
    …
  </Screen>
</Stage>
```

Rules:

1. **Use the component if one exists** (catalog in [Design System](doc-6%20-%20Design-System.md)). Don't restyle it from outside with overrides that change its look.
2. **Need something new?** Add it to the design system (`design-system/components/<group>.tsx` + CSS in `after-hours.css`, `ah-` prefix, tokens only), export it from `index.ts`, add it to the gallery and the catalog. Then use it. Keep it presentational (§4).
3. **Layout glue** (grids, gaps, positioning) may use Tailwind with the `ah-*` token classes (`bg-ah-surface`, `text-ah-ink-soft`, `gap-ah-5`, `rounded-ah-xl`, `px-ah-safe-x`) or plain CSS using `var(--…)`. Never the legacy `aura-*` colors or arbitrary hex values.
4. **Check visually** in the gallery (`npm --prefix apps/desktop run dev`, open `/?ah-gallery`) and in the real app (§9).

---

## 4. Input handling contract

- **Device detection.** `InputDeviceProvider` (mounted in `main.tsx`) tracks the last-used device (`pad` | `key` | `mouse`) and hides the cursor. Components that show glyphs (`HintBar`, `InputGlyph`, `Button action=…`, `TabBar`, `KeyButton`) read the last pad or keyboard (`glyphDevice`) automatically. Read them yourself with `useInputDevice()`: `device` for how the screen behaves, such as the focus ring, and `glyphDevice` for which buttons to show. Never pass a hard-coded `device`.
- **Name actions, not keys.** Refer to semantic actions (`confirm`, `back`, `secondary`, `favorite`, `search`, `prev`, `next`, `jumpPrev`, `jumpNext`, `options`, `menu`, `pause`, `move`, `scroll`). Labels come from `glyphs[device][action]` or `getGlyph(action, device, family)`. Only use literal `keys` in a hint for an action outside this list.
- **Every screen defines its mapping** in its spec (pad / keyboard / mouse column for every action) and **shows a `HintBar`** with the actions that matter right now.
- **Every screen is fully operable with pad alone and with keyboard alone.** The mouse works where it fits and needs no path of its own. Shortcuts (shoulders, letters) are accelerators; everything is also reachable by moving focus + confirm.

### Principles

1. **The pad decides.** Every action has exactly one pad button. Keyboard and mouse get the same set of actions, never more. A party mostly uses one controller passed around, or a wireless keyboard on the couch.
2. **Buttons by position, labels by controller family.** Read buttons through the browser's standard gamepad mapping (bottom / right / left / top face, shoulders, triggers, View, Menu). Show the labels of the controller in hand.
3. **Each button means the same everywhere.** Context changes *what* gets confirmed or which list is jumped, never the meaning of a button. Four exceptions: Menu pauses during a song, Menu means Random on the Library, LT/RT are *123*/*ABC* and Space on the on-screen keyboard, and on Get Ready, which has no search, X picks a slot up and places it and Y removes a mic.
4. **No holds, no combos, no stick clicks** in v1. They're hard to discover, and stick clicks are easy to hit by accident.
5. **Keyboard shortcuts are single, mnemonic keys.** Typing goes into a text field only when one is focused. The pad has to open search with a button anyway, so the keyboard does the same.

### Input map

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
| Pause (in a song) | Menu, or Back | Esc, Backspace, Space, P | None |
| Skip 5 s (in a song, no hint shown) | D-pad Left / Right | Left / Right | Click the overview strip to jump |

¹ **Nintendo controllers:** the button *labelled* A sits on the right. Confirm defaults to the right face for Nintendo-family pads and the bottom face for all others. The setting is **Confirm button: Automatic / Bottom / Right**, replacing a plain A/B swap. Back always takes the other of the two buttons, so they swap together.

² In a focused text field Backspace deletes text and only Esc goes back. An empty field ignores Backspace, so holding it never closes search.

### Controller handling

- **Family detection:** from `gamepad.id` vendor IDs (`045e` Microsoft, `054c` Sony, `057e` Nintendo). Anything else is "generic" and shows Xbox labels. Glyphs follow the family of the controller that was used last.
- **Several controllers at once:** any connected controller drives the UI. There's no ownership: controllers don't belong to players, mics do.
- **Never used:** the Home/Guide button (the OS owns it), stick clicks, the PlayStation touchpad, rumble.
- **Repeat:** directions repeat after 320 ms, then every 110 ms. Left-stick dead zone 0.5. The right stick scrolls proportionally to how far it's pushed.
- **Steam controller / Steam Deck:** detected as its own family (`28de`), but v1 shows Xbox labels. Steam's own glyphs come later with the Steam keyboard.

### Rules & Text input

- **Top face is Search wherever there is search.** Get Ready has none, so there it removes a mic. Actions like *Preview* (Get Ready) or a result's details (Get Songs, opened with A) are ordinary controls.
- **On-screen keyboard:** X deletes (secondary), LB/RB move the text cursor (previous/next), LT switches between letters and digits, and RT adds a space. Space, Delete, *123*/*ABC* and *Done* are also keys on the grid. Y returns from results to the keyboard and does nothing on the grid. Menu does nothing in search. Right or *Done* moves into the results. Back from results returns to the keyboard, and Back from the keyboard closes search. See the [Search Overlay spec](../screens/doc-25%20-%20Search-Overlay-Spec.md).
- **No keyboard combos** apart from Cmd/Ctrl+F (no Cmd/Ctrl+Enter to start).
- **Pause menu:** Back and Menu both resume (with the count-in), like *Resume*. Left and Right change Key and Guide vocal on their rows.
- **Shoulder buttons** act from anywhere on the screen without moving focus.
- **In text fields:** a physical keyboard types directly; letter shortcuts and WASD movement must not fire while a text field has focus, and Backspace deletes instead of going back. With a pad, focusing a field opens the on-screen keyboard.
- **Why not type-to-search?** It saves one key press, but only if no letter is a shortcut. The alternatives are moving shortcuts onto modifier combos, which can't show as single glyphs in the hint bar, or making letters behave differently by context. Neither is worth it: the pad already needs a button to open search, and `/`, Cmd/Ctrl+F and Y all open it with the field focused.
- **Modifier safety:** never `preventDefault()` when Cmd/Ctrl/Alt is held; only consume keys a handler actually uses (except Cmd/Ctrl+F for search).

---

## 5. Focus handling contract

The app owns focus; components only render it (`focused` prop, plus `:focus-visible`).

1. **Exactly one focused element per screen**, drawn with the lime ring. Overlays/dialogs take focus and give it back on close.
2. **Spatial movement:** focus moves in straight lines to the nearest item in that direction. It **wraps only in looping lists** (pickers). Grids scroll row by row as focus moves (GPU `translate3d`, never `scrollIntoView`).
3. **Values change in place:** left/right on a focused setting changes its value. No edit mode.
4. **Focus memory:** returning to a screen restores the item that was focused when you left it.
5. **Focus is never lost:** when the focused item disappears (filtered out, deleted, unplugged mic), move focus to the nearest remaining item, or to the screen's primary action if the list is empty.
6. **Mouse:** hover brightens and may move the logical focus, but never draws the ring and never scrolls the content. `pnpm harness:screen-rules` checks that it never scrolls, and that the ring stays whole.
7. **Dimming:** in browse grids every unfocused tile dims (`SongTile` does this by default).

---

## 6. Players, mics and parts (domain model)

Confirmed 2026-11-02 from [UX Concept](../product/doc-1%20-%20UX-Concept.md) and [Input Map and Domain Model](../product/doc-3%20-%20Input-Map-and-Domain-Model.md).

```ts
// One mono channel of one audio device. Several devices can be used at once.
// An input is not a mic until someone adds it; unadded inputs never show during play.
Input {
  deviceId: string;         // stable device id, never the device name
  channel: number;          // a 32-channel interface has 32 inputs, a stereo receiver 2
}

// Per-device settings, shared by every mic on that device
InputDevice {
  deviceId: string;
  latencyMs: number;        // measured per device; default until measured
}

// An input someone added to the game: fixed number, user-chosen color
Mic {
  input: Input;
  number: number;           // 1-based; stable: removing Mic 2 leaves Mic 1 and Mic 3, a new mic takes the lowest free number
  color: MicColor;          // palette key picked to match the ring on the physical mic; defaults to one no other mic uses
  gain: number;
  state: 'connected' | 'missing' | 'needs_identifying';
  level: number;            // live input level (active on listening screens only)
}

// Three kinds of singer (the ladder: anonymous → guest → profile)
SingerKind = 'anonymous' | 'guest' | 'profile';

Singer {
  kind: SingerKind;
  id?: string;              // profile id when kind === 'profile'
  name: string;             // typed name for guest/profile; anonymous shows as "Guest" beside the mic tag
  badge?: string;           // profile only: initial monogram on a generated pattern (no color)
  defaultDifficulty?: Difficulty; // applied when picked in Get Ready
}

// Session: one sitting of singing (party, evening); starts automatically, ends manually
Session {
  lineup: Singer[];         // who has joined this session's party
  guests: Singer[];         // guests active in this session
  leaderboard: SessionScoreRecord[]; // session-scoped scores
}

// Song parts: scale by part, not by person (solo = 1 part, duet = 2 parts).
// Labelled "Part A", "Part B", …, or "Mara's part" when the song file names the part's singer. Never "P1/P2" in the UI.
// The model allows any number; specs and tests cover 1 and 2, 3+ works without being polished.
PartId = 'A' | 'B' | string;

// Difficulty per singer, on their mic slot; a new slot starts on normal (easy ±2 st, normal ±1 st, hard ±0.5 st)
Difficulty = 'easy' | 'normal' | 'hard';

// Slot on Get Ready: attaches a mic to a song part with a singer and difficulty
MicSlot {
  micNumber: number;        // fixed mic identity and color
  singer: Singer;           // chosen person or anonymous ("Guest")
  difficulty: Difficulty;   // per-singer difficulty
  part: PartId;             // song part assigned to
}

// Per-performance setup (Get Ready): single stop between choosing a song and singing
SongPerformance {
  song: Song;               // specific song version
  slots: MicSlot[];         // active mic slots assigned to parts
  key: number;              // transpose in semitones: -6 ... +6 (0 = original key)
}

// v1 game mode: Classic only (no battle, no teams, no party queue in v1)
GameMode = 'classic';

Song {
  id: string;               // stable per-version song identity
  title: string;
  artist: string;
  year?: number;
  duration?: string;
  isDuet: boolean;
  parts: { id: PartId; name?: string }[]; // [A] solo, [A, B] duet; name from the file (duet singer names)
  art?: SongArtSpec;
}

ScoreRecord {
  songId: string;
  singer: Singer;
  score: number;            // total points
  difficulty: Difficulty;
  key: number;              // key transpose at which it was sung
  date: string;
}
```

### Invariants

1. **Color belongs to the mic; the name belongs to the player.** Players and singers have **no color**. On the singing screen, the mic's color and number identify who is who.
2. **Scale by part by default.** One pitch lane per song part (Solo: Part A; Duet: Part A and Part B). Multiple mics assigned to the same part share that lane, each drawing their own pointer in their mic color. The **Lanes** setting can give each mic its own lane. Score cards sit in one row, one per active mic.
3. **Unique mics:** A mic can only be assigned to at most one part per song. Moving a mic to another part removes it from its previous part. A singer holds at most one mic per song.
4. **Multiple mics per part:** Allowed (group chorus); each mic is scored independently.
5. **Empty mics:** Mics with nobody assigned sit the song out and are not scored.
6. **Duet with an empty part:** The guide vocal covers that part.
7. **Start is always enabled.** With no mic assigned, the song plays with nobody singing ([Get Ready spec](../screens/doc-29%20-%20Get-Ready-Screen-Spec.md), 2026-11-09).
8. **Scope & copy:** All copy refers to **"this session"**, never "tonight".
9. **Inputs vs mics:** only inputs someone added are mics. Adding is mainly by sound ("Sing into the mic you want to add", listening to every input while that's open), with a list grouped by device as fallback. Nothing becomes a mic automatically; with no mics the header says *Set up mics*. On Get Ready, singing only lights the row of a configured mic that isn't assigned yet; the player picks it, and Get Ready never sets up mics.
10. **No cap on mics.** Layouts are designed and tested for up to 8; colors may repeat past the palette, the number never does.
11. **Latency belongs to the device**, not the machine; every mic on one device shares it.

---

## 7. Accessibility

- Text contrast ≥ 4.5:1 (the ink tokens already pass on every surface; don't invent dimmer text).
- Mic colors come with the mic number, which is what tells mics apart for color-blind players. Sing's pointers show color only, next to a card and lane label that show the number. The colors match the physical rings, so there are no alternate palettes.
- Respect reduced motion: `prefers-reduced-motion` and the in-game setting (`<Stage reduceMotion>`).
- Every icon-only button has a screen-reader name (`IconButton label` is required).
- High-contrast lyrics, menu text size and "Read menus aloud" are planned settings; don't build layouts that would break at a larger menu text size.

---

## 8. Voice & copy

Short, warm, spoken. It's a party, not a form.

| Do | Don't |
| --- | --- |
| "Sing this", "Start · 3 singers", "Swap singers & mics" (verb first, sentence case, no full stop) | "SUBMIT", "Confirm selection." |
| "Choose a song", "Who's singing?", "Get ready" | "Song Selection Module" |
| Perfect! · Great! · Good (and no word for a weak line) | "Accuracy: 43%" as the headline, "Missed" |
| "Hasn't sung yet" | "0 songs" |
| "Nobody is on Part B. The guide vocal will sing it." | "Error: part B unassigned" |
| 8,420 (locale grouping, tabular figures) | 8420 |

- `overline` (uppercase) only for short group labels ("DIFFICULTY", "MIC CHECK"), never sentences.
- No emoji. No exclamation marks outside the rating words.

---

## 9. Engineering rules (performance & verification)

Carried over from the previous baseline; they still apply to every screen.

- **16 ms input budget.** Every press produces visible feedback within one frame. No heavy synchronous work before moving focus.
- **Zero blocking.** No synchronous IPC disk reads on the UI thread; stream media via `convertFileSrc` / asset URLs. Scanning, downloads, stem separation and device init run in the background.
- **GPU-friendly.** No `filter: blur()` > 20 px on large elements; no per-item `backdrop-filter` in lists (a few pitch lanes are fine). Move tracks with `translate3d`, never `scrollIntoView({behavior:'smooth'})`.
- **Localized re-renders.** Repeating items are `React.memo` (the design-system tiles, rows, chips and score cards already are). Moving focus re-renders at most the two items that changed.
- **Custom controls only.** No native `<select>`, radios or scrollbars in game UI.
- **Verify in the full app.** Build (`pnpm --filter aura-desktop build`), then drive the real Tauri app (`pnpm test:e2e` or the dev harness MCP tools, AGENTS.md §5): navigate with keys/pad, take a 1080p screenshot, assert 0 console errors.

---

## 10. Definition of done for UI work

- [ ] Uses design-system components and tokens; no hex, no legacy `aura-*` colors, no emoji.
- [ ] Works with pad alone and keyboard alone; glyphs follow the last pad or keyboard used and stay while the mouse is in use.
- [ ] Has a `HintBar` and a spec in `docs/screens/` with the full pad/keyboard/mouse mapping.
- [ ] One lime focus, restored on return, never lost.
- [ ] Readable at 1080p from the couch: body ≥ 20 px, controls ≥ 44 px, everything inside the safe area.
- [ ] Checked with **1, 2, 4 and 8 singers** wherever players or mics appear (and a party larger than the mic count).
- [ ] Reduced motion respected.
- [ ] Built and verified in the full app with 0 console errors.

---

## 11. Open questions (ask, don't decide silently)

- **Pitch detection capacity:** how many simultaneous mics are realistic. The design allows 8+.
- **Phones as mics:** pairing method (the designs assume scanning a code).
- **Song content:** UltraStar is the current format; licensing for lyrics, videos and cover art is open.
- **Persistence:** player profiles across sessions vs. session-scoped guests (settled in [UX Concept](../product/doc-1%20-%20UX-Concept.md) §6 and [Input Map and Domain Model](../product/doc-3%20-%20Input-Map-and-Domain-Model.md)); online features (none designed).
- **Scoring:** exact scoring and rating thresholds (the mockups use placeholder logic).
- **Name and logo:** "AuraKaraoke" is the repository's working name; the final game name and logo are open. Until a logo exists, use the name in `title-l`.
- **Not designed yet:** Results/leaderboard (ranking any number of singers, optional team totals), player management, mic identify flow, first-run setup, loading screen, error states (e.g. mic disconnected mid-song). Build these from the rules above and flag the design gaps; don't invent a new visual language.
