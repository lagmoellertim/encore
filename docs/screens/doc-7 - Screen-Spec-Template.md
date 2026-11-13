---
id: doc-7
title: Screen Spec Template
type: other
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - spec
---
# Screen: <Name>

> Copy this file for every new screen. A screen is not done until every section is filled in. Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md).

**Status:** planned | built (`path/to/Component.tsx`) · **Design:** artboard link or "not designed — built from guidelines"

**Prototype:** `apps/desktop/src/workbench/prototypes/<screen>/`, open at `/?workbench=<screen>`. While a draft: the ideas under review. Once approved: the chosen idea, promoted to `<Screen>View`, and the pinned frames the build has to match. Say which behavior the View already solves, so the implementation ticket only wires data.

**View props:** the props type of `<Screen>View`, which is the data this screen needs from Rust (see "Data from Rust" below).

## Purpose

One or two sentences: what the player comes here to do. Heading copy ("Choose a song", "Who's singing?").

## Layout (1080p)

- Wrapped in `<Stage>` + `<Screen>` (or say why it's full-bleed, e.g. singing).
- Regions top to bottom / left to right, with sizes in 1080p px and the design-system component used for each.
- Position each region by its layout relation, such as "right of the grid, top aligned with the first row". Absolute screen coordinates get copied into containers that are already offset.
- Name what must reach the window edges, and how the screen behaves at other window sizes.
- The one primary (lime) action.

## Components

| Region | Component(s) |
| --- | --- |
| Header status | `PartyStatus` |
| … | … |

New components needed: none / list them and add them to the design system first.

## Data from Rust

What the View gets as props and what it reports back, with the IPC command or event behind each. Name what is new work in Rust. The workbench scenarios fill exactly these props.

## Input mapping

Every action must work with pad alone and keyboard alone. The mouse is a convenience and needs no path of its own.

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
