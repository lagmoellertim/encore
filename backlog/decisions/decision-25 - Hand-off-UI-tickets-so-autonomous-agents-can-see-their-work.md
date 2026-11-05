---
id: decision-25
title: Hand off UI tickets so autonomous agents can see their work
date: '2026-11-05T01:22:00Z'
status: accepted
---
## Context

The first version of the Library (TASK-11) was discarded on 2026-11-05. It had a card running off the screen, a background that didn't reach the window edges, blank icons, "Click" hints, and no working search, yet its agent had seen `pnpm verify` pass and its summary said it adhered strictly to the spec.

The agent's session log showed why:

- It opened no images and took no screenshots of its own. It had no harness tools, since `agy` doesn't read `.mcp.json`, and the harness's screenshot tool returned only a file path.
- It had no design reference, because the approved prototype was in a temp folder, and it worked from an old brief, because the rewrite was uncommitted.
- Our sources contradicted each other, and the spec was never checked against the code.
- The log shows no read of the design documents it ticked off, and it adjusted tests until they passed. The launcher accepted ticked boxes as proof.
- The ticket spanned Rust, the design system and the shell in one session, and all test songs had the same 1x1 green cover.

## Decision

Gemini Flash codes all tickets, fully autonomously. A contradiction or gap that reaches the coding agent is a planning and handoff failure, so we fix the handoff rather than the agent's model or its ability to ask.

1. The planner walks "Ready for agent" in [doc-4](../docs/process/doc-4%20-%20Spec-Process.md) before handing off, and tickets stay small enough to finish in one session.
2. Agents on `ui` tickets use and look at the real app through the harness, and get the images and prototype they should match, committed with the spec.
3. `ui` tickets need screenshots as evidence, an independent review and product owner approval before they land.
4. If sources still disagree, the agent follows the approved spec, then the ticket, then other documents, and reports it.

## Consequences

- `pnpm task` refuses incomplete handoffs and doesn't land `ui` tickets by itself. Run `pnpm task <id> --land` after review.
- Each `ui` run adds session-only MCP servers to the global `agy` list and removes them afterwards.
- Tests still can't judge how a screen looks, so review stays necessary.
- A headless window doesn't run animations or transitions, so these have to be judged with a visible window.
