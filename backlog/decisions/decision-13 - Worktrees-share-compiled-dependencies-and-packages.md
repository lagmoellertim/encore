---
id: decision-13
title: Worktrees share compiled dependencies and packages
date: '2026-11-02'
status: accepted
---
## Context

Agreed during the 2026-11-02 roadmap review.

## Decision

Worktrees share compiled Rust dependencies (sccache) and npm packages (pnpm store); each worktree keeps its own `target/` and binary (TASK-31).

## Consequences

None recorded.
