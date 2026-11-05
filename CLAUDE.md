# AuraKaraoke — Claude Guidelines & Protocols

This repository uses **`AGENTS.md`** as the single source of truth for architectural invariants, testing workflows, and the Atomic Changeset & Commit Protocol.

## Essential Instructions
1. **Read `AGENTS.md` first** before planning or applying changes.
2. **Search Backlog.md first** (`AGENTS.md` §11). It is the primary project knowledge base: tickets, phases (milestones), decisions and documents, all in `backlog/`.
   - Search everything: `backlog search "<query>" --plain`
   - Tickets and readiness: `backlog task list --ready -s "To Do" -a agent --plain`
   - Phases: `backlog milestone list --plain --show-completed`
   - Decisions: `backlog decision list --plain`
   - Documents: `backlog doc list --plain` (UX concept doc-1, roadmap doc-2, input map doc-3, spec process doc-4, UI/UX guidelines doc-5, design system doc-6, screen spec template doc-7, platforms doc-9, audio DSP and post-mortems doc-10)
   - Design system source: `apps/desktop/src/design-system/`
3. **Driving the running app (Dev Harness MCP)**: The standalone Dev Harness in `tools/dev-harness/main.ts` exposes MCP tools (`app_start`, `app_restart`, `app_stop`, `app_status`, `logs`, `screenshot`, `press`, `press_pad`, `click`, `move_mouse`, `wheel`, `resize_window`, `read_screen`, `eval_js`, `app_state`, `library`, `audio_devices`, `inject_pitch`, `record_voice_sample`) via stdio, registered in `.mcp.json` and `opencode.json`. It automates the Tauri app via WebDriver without requiring an embedded server in the app. Self-test with `pnpm harness:selftest` or verify with `pnpm verify`.
4. **Atomic Changeset & Commit Protocol** (`AGENTS.md` §3):
   - Work in discrete, self-contained units of work.
   - Run `pnpm verify` before committing.
   - Check the platform review checklist in the Platforms document (doc-9).
   - Record the ticket's findings in its final summary and mark it Done in the same commit.
   - Commit immediately after verification with conventional commits (`feat:`, `fix:`, `refactor:`, `docs:`, `test:`).
   - Commit only your own changes: stage paths explicitly and leave other uncommitted work untouched.
   - Edit files only in a git worktree, never in the main checkout.

<!-- groma:start -->
## Groma

This project uses Groma. Before you scan, inspect, or curate architecture, or change files for a Backlog task, run `groma agent-instructions` and read the guide it names for that job. When it reports a first scan, ask the user whether they want you to curate the architecture. Do not edit Groma-owned architecture files directly.
<!-- groma:end -->
