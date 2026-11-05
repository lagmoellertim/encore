---
id: TASK-85
title: Move agent work to git worktrees and an Antigravity orchestrator
status: Done
assignee:
  - agent
created_date: '2026-11-05T00:56:00Z'
updated_date: '2026-11-05T19:30:00Z'
labels:
  - tooling
  - docs
milestone: m-2
dependencies: []
modified_files:
  - .gitignore
  - .cursorrules
  - AGENTS.md
  - CLAUDE.md
  - package.json
  - backlog/config.yml
  - scripts/task-agent.ts
  - scripts/check-handoff.ts
  - scripts/setup-worktree.ts
  - scripts/verify.ts
  - .agents/agents/orchestrator.md
  - .agents/agents/implementer.md
  - .agents/agents/reviewer.md
  - .agents/rules/runs.md
  - .agents/mcp_config.json
  - tools/dev-harness/test-library.ts
  - tools/dev-harness/tools.ts
  - tools/dev-harness/main.ts
  - tools/dev-harness/png.ts
  - backlog/docs/screens/references/library/index.html
  - backlog/docs/screens/references/library/data.js
  - backlog/docs/process/doc-4 - Spec-Process.md
  - backlog/docs/screens/doc-7 - Screen-Spec-Template.md
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
  - >-
    backlog/decisions/decision-25 -
    Hand-off-UI-tickets-so-autonomous-agents-can-see-their-work.md
ordinal: 26000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-11 was discarded after a Flash agent shipped a Library it never looked at. Its session log shows 0 images opened, no harness tools, no design reference, and an old brief. Then jj proved a poor fit for agents. So the project moves to git and retires pnpm task and agy: an orchestrator in Antigravity delegates subtasks to Gemini 3.8 Flash High implementers in their own worktrees, and a run ends in one branch for the product owner to test by hand. Post-mortem and rules are in decision-25.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The repo uses git only: all earlier jj heads have branches, and no project instruction or script needs jj, agy or pnpm task
- [x] #2 pnpm check-handoff refuses needs-brief, briefs differing from main, ui tickets without references, missing links, no acceptance criteria, unfinished outside dependencies and cycles, and prints the rounds
- [x] #3 pnpm verify passes with the new harness tools and test songs
- [x] #4 In Antigravity with Flash 3.8 High, an implementer gets its own worktree, inherits the model, drives the harness in that worktree, and receives screenshots as images, without asking for permission
- [x] #5 A dry run with subtasks 1 and 2 in parallel and 3 needing both ends in one branch containing all three
- [x] #6 A reviewer finds the misplaced card, the background not filling the window, the blank icons and the Click hints in archive/library-attempt, unprompted
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 pnpm verify passes
- [x] #2 Platform checklist in the Platforms doc is walked
- [x] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [x] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [x] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Launcher gates tested in a throwaway repo with a fake agent. pnpm verify passed; one earlier failure in test-score came from the machine sleeping during the run. The pilot has to be run by the product owner, because the sandbox blocks starting agy with --dangerously-skip-permissions and npx downloads; Playwright MCP flags are untested until then.

Moved from jj on 2026-11-05. Branches agent-handoff and archive/* hold all earlier heads; .jj is backed up at ../karaoke_ai.jj-backup. The launcher's handoff gates moved to check-handoff, tested in a throwaway repo. Backlog's CLI reads only the local checkout, so a status on another branch doesn't show in task view or list even with checkActiveBranches on. Antigravity runs have to be started by the product owner.

Groma is not used for now, at the product owner's request: its instructions are removed from AGENTS.md, CLAUDE.md and the implementer agent. The groma/ folder stays as it is.

Spike 1 in Antigravity: the worktree was created and Flash 3.8 High was inherited, with no permission prompts. The subagent had no terminal, because the tools field defaults to an empty list, and MCP stdio servers start in /, so a relative harness path fails and the config can't name a worktree. Agents now list their tools, and use tools/dev-harness/cli.ts from their worktree's shell. Tool names come from the docs, because a wrong one can hang a subagent.

Dry run passed on Antigravity in about 25 minutes for three trivial subtasks, using 13 GB of worktrees. Worktrees now share a Cargo build-dir, pnpm verify runs once per run, and the orchestrator frees each merged worktree's target. A cold worktree build took 11 s instead of 80 s in a test using the equivalent environment variable.

Second dry run also passed, in 28.5 minutes, with worktrees using 1.3 GB instead of 13 GB. Time went to 10 API connection resets, setup failing in the sandbox and being retried, and two Rust versions on the machine (Homebrew 1.99, rustup 1.96) that can't share build files. Agents now skip the sandbox from the first try for setup, pnpm, cargo and the harness.

Review pilot passed on quality: it found the four known defects unprompted, plus a blank Library on first launch, two lime focus rings and a clipped first column. But it took 33 minutes and 109 steps, 70% of it waiting on the model. Added pnpm capture (56 s on the discarded Library) and a reviewer budget of 25 steps with no debugging, with one review per run.

Implementers now keep tools/dev-harness/capture.ts up to date with their code. Reference images and prototypes are committed, so every worktree has them; the playwright tools for clicking through a prototype are still unproven in a subagent, so implementers fall back to the images and source.

Timed pilot: the review took about 4 minutes, but missed the misplaced card and made two false claims, and pnpm capture hit a permission prompt under Auto, so allow rules or Turbo are needed. Capture now measures safe area, window edges, icons, full-window backgrounds, focus rings and Click hints. It runs hidden with motion off, after the product owner pointed out visible windows disturb the desktop.

For the TASK-11 rewrite: the app's own reduce-motion rule removes animations entirely, so a transient flash like JumpFlash, which disappears by fading out, would stay on screen for anyone using Reduce motion.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Moved the project from jj to git, and retired pnpm task and the agy launcher. Antigravity now runs tickets through orchestrator, implementer and reviewer agents in .agents/, each in its own worktree, ending in a run/<ticket> branch to test by hand. Added: harness tools for mouse, wheel and resizing; a harness CLI that works per worktree; screenshots agents can see; varied test covers; pnpm check-handoff; pnpm capture, which measures layout problems hidden in about 40 s; a shared Cargo build folder; the Library reference with generated covers. Groma is not used for now.

Measured: a new worktree builds in about 11 s instead of 80 s and uses 68 MB instead of 2.4 GB. A review went from 33 minutes to about 4. Two dry runs passed but took about 25 minutes each, and the dry run was not re-timed after the later fixes.

Deviations: the MCP harness doesn't work for subagents, because Antigravity starts servers in /, so agents use the CLI. pnpm verify runs once per run, so failures show up late. The final review pilot was confirmed by the product owner, not re-checked against its images by me. Clicking through prototypes with Playwright is still unproven in a subagent. Unattended runs need allow rules in Antigravity's permission settings.

Follow-ups: TASK-86 for load-sensitive tests. For the TASK-11 rewrite: reflow prototype, applying doc-24's document changes such as doc-3's R = Favorite, linking references, the reduce-motion flash bug. Archive branches, ../karaoke_ai.jj-backup and leftover Antigravity worktrees still need a decision.
<!-- SECTION:FINAL_SUMMARY:END -->
