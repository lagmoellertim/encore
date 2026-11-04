---
id: TASK-5
title: Mic ring colors in the reference design system
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-04T20:08:00Z'
labels:
  - design
milestone: m-2
dependencies: []
references:
  - https://claude.ai/artifact/F9guaoDveK1qWbqiAu2DTY
modified_files:
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
type: task
ordinal: 5000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Why:** a mic's color is picked by the user to match the colored ring on the physical mic ([Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md)). The eight `mic-1 … mic-8` tokens can't do that: there is no red, green or purple, and `mic-3` is exactly the `warn` color. This ticket settles the exact colors. **Blocks:** TASK-6, which brings them into the app.

**Scope:** the palette, the `project/tokens.json` of the [reference design system](https://claude.ai/artifact/SzxthTfULkiG6qjsbYFGZK) and doc-5. No app code: `tokens.json` in the app, `micColor`, the Rust palette and the picker belong to TASK-6.

**The 12 colors, as a starting point** (tune by eye, the limits below still apply):

| Key | Hex | Key | Hex |
| --- | --- | --- | --- |
| `red` | `#FF4D5E` | `cyan` | `#35D0F5` |
| `orange` | `#FF8A3D` | `blue` | `#5B8CFF` |
| `yellow` | `#FFF04D` | `purple` | `#9B6BFF` |
| `green` | `#2FD45F` | `magenta` | `#F050E6` |
| `mint` | `#6FEDC4` | `pink` | `#FF8FC0` |
| `white` | `#FFFFFF` | `grey` | `#8E8F99` |

This set passes every limit. Tightest values: `yellow` 10.8 from lime and 13.3 from gold, `orange` 15.5 from warn, `purple` and `magenta` 15.8 apart, `purple` 4.7:1 contrast.

**Decisions already made:**
- Yellow is a lemon yellow between lime and gold. Lime, gold and warn keep their values.
- Only lime, gold and warn are hard limits. `danger`, `success`, `ink` and `ink-muted` are measured and reported, but don't block: status colors always come with an icon or a sentence, and real rings do come in white and grey.
- Color blindness is not a palette requirement. The colors have to match the physical rings, which aren't color-blind safe either, and the mic number is always shown. So there are no alternate palettes and no simulation check.

**How to measure:** contrast is WCAG. Color distance is CIEDE2000 (ΔE) between the sRGB values.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The palette has 12 colors with the keys red, orange, yellow, green, mint, cyan, blue, purple, magenta, pink, white and grey
- [x] #2 Each color is at least 10 ΔE from lime (#D7FF3A), gold (#FFC94D) and warn (#FFB547)
- [x] #3 Every pair of palette colors is at least 15 ΔE apart
- [x] #4 Each color has at least 4.5:1 contrast on stage, surface, surface-raised, surface-row and surface-sunken
- [x] #5 A swatch sheet is published as a private artifact: each color as a mic number, a name in mic color and a score card on the solid surfaces and on the overlay token over a bright background, next to lime, gold and warn, with the measurements including danger, success, ink and ink-muted
- [x] #6 The product owner has approved the swatch sheet in chat before anything below happens
- [x] #7 project/tokens.json in the reference design system replaces mic-1 to mic-8 with mic-<key> tokens, the warn usage text no longer mentions Mic 3, and the mic component previews there still render
- [x] #8 doc-5 lists the final palette, no longer promises color-blind-safe mic palettes (section 7) and no longer names TASK-3 as the palette's ticket
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Final summary records the final values and measurements and any deviations from the starting point
- [x] #2 Ticket is marked Done in a conventional docs commit that names only your own paths
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Swatch sheet published as a private artifact: https://claude.ai/artifact/F9guaoDveK1qWbqiAu2DTY. Measured on the starting palette, unchanged: closest to lime, gold or warn 10.8 ΔE (yellow to lime), closest pair 15.8 ΔE (purple and magenta), lowest solid-surface contrast 4.7:1 (purple). Beyond the limits: over a pure white video frame with scrim and overlay, red 3.9, blue 4.0, purple 3.5, magenta 4.2 and grey 3.9 are under 4.5:1 for the colored MIC label. Waiting for product owner approval (AC 6) before touching the reference design system or doc-5.

Product owner approved the 12 colors unchanged in chat on 2026-11-04, including the white-frame MIC label contrast and the white and grey choices listed on the sheet.

Reference design system updated (version 1793822355-b363): tokens.json, bundle.js micColor, Cover preview, index.d.ts, README, MicTag README, design-system.json. Rendered previews not yet seen: the browser pane is not signed in to claude.ai, so AC 7 stays open until they are checked.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What landed:** the 12 mic ring colors are in the reference design system and doc-5, approved by the product owner on the swatch sheet (https://claude.ai/artifact/F9guaoDveK1qWbqiAu2DTY).

| Key | Hex | Key | Hex |
| --- | --- | --- | --- |
| `red` | `#FF4D5E` | `purple` | `#9B6BFF` |
| `blue` | `#5B8CFF` | `pink` | `#FF8FC0` |
| `green` | `#2FD45F` | `cyan` | `#35D0F5` |
| `yellow` | `#FFF04D` | `white` | `#FFFFFF` |
| `orange` | `#FF8A3D` | `grey` | `#8E8F99` |
| `mint` | `#6FEDC4` | `magenta` | `#F050E6` |

**Deviations:** the colors are unchanged from the starting point. Beyond the brief, `micColor` in the reference bundle had to change, because it built `var(--mic-N)` and removing those tokens would have left every mic preview colorless. It now takes a palette key, and a mic number gives a sample color in the order above, cycling after 12. The cover, types, README and MicTag README were updated to match. On the cover, amber became orange.

**Measurements:** closest to lime, gold or warn is 10.8 ΔE (yellow to lime; yellow to gold 13.3, orange to warn 15.5). Closest pair is 15.8 ΔE (purple and magenta). Lowest contrast on the solid surfaces is 4.7:1 (purple). Numbers on mic fills are at least 5.5:1.

**Accepted on approval:** on a pure white video frame under the scrim and overlay, the colored MIC label is under 4.5:1 for purple 3.5, red 3.9, grey 3.9, blue 4.0 and magenta 4.2. White is 5.1 ΔE from `ink` and grey 8.3 from `ink-muted`; mint is 5.4 from `success` and pink 6.8 from `danger`.

**Checked:** the cover, Avatar, MicTag, MicCard, PlayerChip, MicLevel, PartyStatus, Tag, ScoreCard, PitchLane and Panel previews and the Colors page render with the new colors in the published design system.

**Follow-ups:** TASK-6 brings the palette into the app. It must also replace the duplicate palettes in `lib.ts`, `ShellContext.tsx`, `ConsoleSettingsDeck.tsx` and the Rust `MIC_COLOR_PALETTE`, and retire the keys `amber`, `violet` and `coral`. `danger` and `success` exist in the app's `tokens.json` but not in the reference design system, and no ticket covers that yet. The reference design system also received a platform update to its runtime files during this work.
<!-- SECTION:FINAL_SUMMARY:END -->
