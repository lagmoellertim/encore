---
id: decision-24
title: Backlog.md is the primary project knowledge base
date: '2026-11-04'
status: accepted
---
## Context

Owner decision on 2026-11-04. Knowledge was spread across roadmap, phase and spec files with hand-maintained ids and links that could drift from the tickets.

## Decision

Tickets, phases (as milestones), decisions and project documents live in `backlog/` and are managed through Backlog.md. `docs/` no longer holds project knowledge. `AGENTS.md` keeps only the handbook: commands, protocol, repository map and invariants.

## Consequences

Tickets are referenced only by their Backlog ID. A landed step records its findings in its final summary.
