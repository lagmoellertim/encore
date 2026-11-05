---
id: decision-25
title: Run tickets through autonomous agents that can see their work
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

Gemini 3.8 Flash High does all agent work, fully autonomously. A contradiction or gap that reaches an agent is a planning and handoff failure, so we fix the handoff rather than asking the agent to stop and ask.

1. We use git and worktrees. jj didn't work well for agents, and `pnpm task` and the `agy` launcher are retired.
2. Any agent that edits files works in a worktree, created by Antigravity. An orchestrator delegates each subtask to an implementer, in the order set by Backlog dependencies.
3. A run ends in a `run/<ticket>` branch. The product owner tests it by hand and merges it.
4. The planner walks "Ready for agent" in [doc-4](../docs/process/doc-4%20-%20Spec-Process.md) before a run, and tickets stay small enough to finish in one session.
5. Agents on `ui` tickets use and look at the real app through the harness, and get the images and prototype they should match, committed with the spec. A separate reviewer checks the result.
6. If sources still disagree, the agent follows the approved spec, then the ticket, then other documents, and reports it.

## Consequences

- Agent behavior lives in `.agents/`, and `pnpm check-handoff` refuses incomplete briefs.
- Without the launcher, nothing forces agents to follow these steps. The branch only reaches `main` through the product owner's manual test, which is the final gate.
- Worktrees share one Cargo build folder, set in `.cargo/config.toml` and watched by `prune-target`. Each keeps its own app in `target/`. Measured on 2026-11-05: a new worktree builds in about 11 s instead of 80 s, and uses 68 MB instead of 2.4 GB.
- Implementers run quick checks, and `pnpm verify` runs once per run on the final branch, so a failure shows up late.
- Agent steps are the main cost, at about 13 s each. An open-ended review took 33 minutes and 109 steps, 70% of it waiting on the model. So `pnpm capture` gets the screenshots in about a minute with no model, the reviewer has a budget of 25 steps and doesn't debug, and there is one review per run.
- Tests still can't judge how a screen looks, so review stays necessary.
- Tests and agents always run hidden, so they never disturb the desktop. A hidden window doesn't run animations or transitions, so the capture shows final states, and motion is for a person to judge.
- A fast Flash review missed the most obvious defect and made two false claims, so what a script can measure is measured, and the review only judges the rest.
