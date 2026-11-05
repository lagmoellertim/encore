---
trigger: always_on
---

# Agent runs

- **Editing files:** any agent that edits files works in a git worktree, never in the main checkout. Read-only work can stay in the main checkout. To edit, start a subagent with `workspace: "branch"`.
- **Running a ticket:** when asked to run a ticket, for example "Run aura-abc.1", start the `orchestrator` subagent with `workspace: "branch"` and give it the ticket ID plus any notes from the request, then wait for its report. Don't do the work yourself.
- **Model:** every agent uses the model the run was started with, which must be Gemini 3.8 Flash High.
- **Result:** a run ends in a `run/<ticket>` branch that the product owner tests by hand and merges. Agents never merge into or push `main`.
