---
trigger: always_on
---

# Agent runs

- **Worktrees:** every subagent gets its own git worktree, started with `workspace: "branch"`. The main agent works in the current checkout, and uses a worktree only when told.
- **Other steps:** the main agent runs `pnpm verify`, walks the platform checklist, commits or closes a ticket only when told. Subagents follow `AGENTS.md` §3 and their own instructions in `.agents/agents/`.
- **Running a ticket:** when asked to run a ticket, for example "Run bd-p2.11", start the `orchestrator` subagent with `workspace: "branch"` and give it the ticket ID plus any notes from the request, then wait for its report. Don't do the work yourself.
- **Model:** every agent uses the model the run was started with, which must be Gemini 3.8 Flash High.
- **Result:** a run ends in a `run/<ticket>` branch that the product owner tests by hand and merges. Agents never merge into or push `main`.
