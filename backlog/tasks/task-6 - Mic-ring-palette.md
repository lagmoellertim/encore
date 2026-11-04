---
id: TASK-6
title: Mic ring palette
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-04T20:08:00Z'
labels:
  - ui
  - design
milestone: m-2
dependencies:
  - TASK-5
references:
  - apps/desktop/src/design-system/tokens.json
  - apps/desktop/src/design-system/lib.ts
  - apps/desktop/src/design-system/components/people.tsx
  - apps/desktop/src/design-system/components/in-song.tsx
  - apps/desktop/src/design-system/components/songs.tsx
  - apps/desktop/src/design-system/Gallery.tsx
  - apps/desktop/src/shell/MicCheckOverlay.tsx
  - apps/desktop/src/shell/ShellContext.tsx
  - apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx
  - apps/desktop/src-tauri/src/mics/mod.rs
  - apps/desktop/src-tauri/src/commands/mics.rs
documentation:
  - backlog/docs/design/doc-6 - Design-System.md
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
  - backlog/docs/product/doc-3 - Input-Map-and-Domain-Model.md
type: feature
ordinal: 6000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Why:** a mic's color should match the ring on the physical mic, but today the user's choice barely reaches the screen. TASK-5 settled the 12 colors in the [reference design system](https://claude.ai/artifact/SzxthTfULkiG6qjsbYFGZK) and doc-5 (hex values in TASK-5's final summary). The app still has the old colors, including `mic-3`, which is exactly `warn`. **Size:** medium.

**What's wrong today:**
- **Color follows the number.** `MicTag`, `MicLevel`, `MicCard`, `Avatar`, `PlayerChip`, `ScoreCard`, `PitchLane`, `Tag` and `PartyStatus` take a mic number, and `micColor` (`design-system/lib.ts`) turns it into `--mic-1 … --mic-8`. In `MicCheckOverlay.tsx`, the strip uses `m.color` while the `MicTag` and `MicLevel` beside it use `m.number`, so a picked color and its badge can disagree. Only `MicStrip` (`components/people.tsx`) gets this right.
- **Four copies of the palette:** `PALETTE_HEX` in `lib.ts`, `ShellContext.tsx` and `ConsoleSettingsDeck.tsx`, and `MIC_COLOR_PALETTE` in `mics/mod.rs`. They use the old keys (`amber`, `violet`, `coral`) and old hex values, and they have no `red`, `green` or `purple`.
- **Any string is accepted.** `Mic.color` is a `String`, so `mic_add` and `mic_set_color` take any value, and the frontend still handles `#hex` colors.
- **Duplicate defaults.** The registry computes `used_colors` once while loading (`mics/mod.rs`), so two mics without a stored color get the same default.
- **Short picker.** The Settings deck offers only the first 8 colors (`.slice(0, 8)`).

**Brief:**
1. **Tokens:** copy the 12 `mic-<key>` tokens and the new `warn` usage text from the reference `project/tokens.json` into `design-system/tokens.json`, remove `mic-1 … mic-8`, and regenerate with `pnpm --filter aura-desktop tokens`.
2. **Rust owns the keys:** add a `MicColor` enum with the 12 lowercase keys, and use it in `Mic`, `mic_add` and `mic_set_color`, then regenerate the bindings. Order: red, blue, green, yellow, orange, purple, pink, cyan, white, grey, mint, magenta. `mic_add` without a color takes the first key no other mic uses. Past 12 mics, colors may repeat.
3. **Old data:** migrate nothing (decision-6). The store keeps its text column. A stored value that isn't a key (`amber`, `#06B6D4`) counts as no color, must not fail the load, and gets an unused default. Mics with no valid color must end up with different keys.
4. **Components take the color:** every design-system component that draws a mic color gets a `color: MicColor` prop next to `mic`. `mic` stays the number that is shown. `micColor(key)` returns `var(--mic-<key>)` and no longer accepts a number, hex or arbitrary string. Update `Gallery.tsx` and `MicCheckOverlay.tsx`. `PartyStatus` and `Tag` need colors for their dots and bars too.
5. **One frontend source:** remove the `PALETTE_HEX` copies. Legacy code that needs a real hex value (the `ShellContext` mapping feeding the `GameplayView` canvas, and the Settings deck) reads it from a single helper derived from `tokens.json`, with no hard-coded hex.
6. **Settings deck:** offer all 12 colors, with the key as the title. Don't restyle it: the named picker is TASK-63.
7. **Docs:** in doc-5, remove the note that the app still has the old tokens. In doc-6, update the `--mic-3` and `micColor(mic)` examples, and add to "Differences from the reference bundle" that app components take `color`, while reference previews pick a sample color from the mic number.

**Out of scope:** the named color picker and Settings screen (TASK-63), mic identify (TASK-64), the hard-coded `#06B6D4` and `#EC4899` player defaults in `ShellContext.tsx` and `GameplayView.tsx` (they go with the legacy screens in TASK-15), and the `danger` and `success` tokens missing from the reference design system.

**Tests:** the harness suites use `cyan` and `pink`, which stay valid. The Rust test expecting `amber` as the third default changes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 tokens.json has the 12 mic-<key> tokens with the same values as the reference design system, has no mic-1 to mic-8 tokens, and tokens.css is regenerated
- [ ] #2 Mic.color, mic_add and mic_set_color use a Rust MicColor enum, the generated bindings expose it, and an unknown key is rejected
- [ ] #3 mic_add without a color picks the first unused key in palette order, and a Rust test covers it including the repeat past 12 mics
- [ ] #4 A database with stored colors amber and #06B6D4 loads without error, and those mics get different valid keys (Rust test)
- [ ] #5 Every design-system component that draws a mic color uses a color prop, and micColor accepts only palette keys
- [ ] #6 In the running app, setting mic 1 to purple with mic_set_color shows purple on its MicStrip dot, MicTag and MicLevel in the Mic check overlay, proven through the dev harness with a harness test
- [ ] #7 The Settings deck offers all 12 colors and saving one persists across an app restart
- [ ] #8 The gallery shows the 12 colors, and doc-5 and doc-6 are updated as the brief says
- [ ] #9 No PALETTE_HEX copy, mic color key amber, violet or coral, or mic hex value is left in the frontend or Rust outside tokens.json and generated files, except the player defaults listed as out of scope (Tailwind classes such as text-amber-400 don't count)
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
