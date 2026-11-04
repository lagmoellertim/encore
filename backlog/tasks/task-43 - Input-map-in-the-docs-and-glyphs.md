---
id: TASK-43
title: Input map in the docs and glyphs
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - docs
  - input
milestone: m-1
dependencies: []
type: docs
ordinal: 7000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Applies the confirmed input map and domain model ([Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md)). No decisions left to make; if something in [Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md) turns out ambiguous, write it down as a finding instead of deciding it.

| Change | Detail |
| --- | --- |
| [UI/UX Guidelines](../docs/design/doc-5%20-%20UI-UX-Guidelines.md) §4 | The map, principles and controller handling from [Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md); the "Known gap" note is removed once TASK-45 lands. |
| [UI/UX Guidelines](../docs/design/doc-5%20-%20UI-UX-Guidelines.md) §6 domain model | Replaced with the [Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md) domain model. |
| [UX Concept](../docs/product/doc-1%20-%20UX-Concept.md) §4 header, §5.2, §9 | Already aligned (2026-11-02); only check that they match. |
| `lib.ts` `glyphs` | Families `xbox`, `playstation`, `nintendo`, `generic` for the pad; actions `options` (sort) and `menu` (Mic check / pause); every action has pad/key/mouse labels. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 the three documents and `glyphs` describe the same map.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- `glyphs` in `lib.ts` has the pad families `xbox`, `playstation`, `nintendo`, `generic` and the actions `options` and `menu`; [UI/UX Guidelines](../docs/design/doc-5%20-%20UI-UX-Guidelines.md) §4 and §6 took the [Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md) map and domain model; gallery updated.
- **Follow-up (docs, same day):** TASK-43 was written against an earlier [Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md). The guidelines were brought in line with the final [Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md) in a separate commit: single click on a song sings, Backspace deletes in text fields, Confirm and Back swap together, Steam pads show Xbox labels, the review rules (Y always Search, on-screen keyboard keys, no combos, Back resumes from pause), inputs vs mics, user-chosen ring colors, stable mic numbers, no mic cap, per-device latency, Part A/B labels.
- For TASK-44/TASK-45: the Rust family `steam` maps to `generic` glyphs.
<!-- SECTION:FINAL_SUMMARY:END -->
