# Screen: <Name>

> Copy this file for every new screen. A screen is not done until every section is filled in. Rules: [../UI_UX_GUIDELINES.md](../UI_UX_GUIDELINES.md). Components: [../DESIGN_SYSTEM.md](../DESIGN_SYSTEM.md).

**Status:** planned | built (`path/to/Component.tsx`) · **Design:** artboard link or "not designed — built from guidelines"

## Purpose

One or two sentences: what the player comes here to do. Heading copy ("Choose a song", "Who's singing?").

## Layout (1080p)

- Wrapped in `<Stage>` + `<Screen>` (or say why it's full-bleed, e.g. singing).
- Regions top to bottom / left to right, with sizes in 1080p px and the design-system component used for each.
- The one primary (lime) action.

## Components

| Region | Component(s) |
| --- | --- |
| Header status | `PartyStatus` |
| … | … |

New components needed: none / list them and add them to the design system first.

## Input mapping

Every action must work with each input alone.

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move focus | D-pad | Arrows | Hover |
| Confirm | A | Enter | Click |
| Back | B | Esc | Back button / right-click |
| … | | | |

Hint bar (in order): …

## Focus

- Initial focus on entry:
- Focus order / spatial regions:
- Where focus goes when returning to this screen (focus memory):
- What happens when the focused item disappears:
- Loops (only pickers):

## Scaling with players and mics

How the screen looks with 1, 2, 4 and 8 singers / mics, and with a party larger than the number of mics. No fixed P1/P2.

## States

Empty, loading, error, disabled (with the copy for each). Warnings use `Notice` and say what will happen.

## Copy

All visible strings, verb-first sentence case.

## Open questions

Anything not covered by the design or guidelines. Ask, don't guess.
