---
id: doc-4
title: Spec Process
type: guide
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - process
  - spec
---
# Spec Process

Specs are product decisions: they need the product owner, and an agent never writes or approves one alone. Every spec is its own ticket assigned to `product-owner`, and the implementation ticket that waits for it depends on it, so it cannot become ready before the spec is approved.

## How a spec gets done

1. Draft as a Backlog document under `screens/` from [Screen Spec Template](../screens/doc-7%20-%20Screen-Spec-Template.md), derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md). An agent may prepare a draft, but the decisions are the product owner's.
2. Each spec lists the **design-system components** it needs and the **data it needs from Rust**.
3. The product owner approves it: the spec document gets the `approved` tag and an *approved* status line with the date, and its ticket moves to Done.
4. Gaps the spec finds in steps that have already landed become new changesets in the current or next phase. They don't reopen a landed step.
