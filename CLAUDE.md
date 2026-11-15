# AuraKaraoke — Claude Guidelines & Protocols

This repository uses **`AGENTS.md`** as the single source of truth for architectural invariants, testing workflows, and the Atomic Changeset & Commit Protocol.

## Essential Instructions
1. **Read `AGENTS.md` first** before planning or applying changes.
2. **Search beads and `docs/` first** (`AGENTS.md` §11). Tickets, phases (epics) and decisions are beads; documents are files in `docs/`.
   - Search tickets and decisions: `bd search "<query>"`; search documents: `rg -il "<query>" docs`
   - Tickets and readiness: `bd ready -a agent`
   - Phases: `bd epic status`
   - Decisions: `bd list -t decision --all`
   - Documents: `ls -R docs` (UX concept doc-1, roadmap doc-2, input map doc-3, spec process doc-4, UI/UX guidelines doc-5, design system doc-6, screen spec template doc-7, platforms doc-9, audio DSP and post-mortems doc-10)
   - Design system source: `apps/desktop/src/design-system/encore/` (Encore, doc-6)
   - **The workbench is the only source for UI and components** (`AGENTS.md` §7, doc-4 "The one UI source"). Design and brainstorm there, in code. No external design tools: no Figma, Pencil/OpenPencil, Superdesign, image generators, design MCP servers or design skills.
3. **Driving the running app (Dev Harness MCP)**: The standalone Dev Harness in `tools/dev-harness/main.ts` exposes MCP tools (`app_start`, `app_restart`, `app_stop`, `app_status`, `logs`, `screenshot`, `press`, `press_pad`, `click`, `move_mouse`, `wheel`, `resize_window`, `read_screen`, `eval_js`, `app_state`, `library`, `audio_devices`, `inject_pitch`, `record_voice_sample`) via stdio, registered in `.mcp.json` and `opencode.json`. It automates the Tauri app via WebDriver without requiring an embedded server in the app. Self-test with `pnpm harness:selftest` or verify with `pnpm verify`.
4. **Atomic Changeset & Commit Protocol** (`AGENTS.md` §3):
   - Work in discrete, self-contained units of work.
   - Every subagent works in its own git worktree and follows this protocol, except where its instructions in `.agents/agents/` say otherwise. In Claude Code the same agents are `.claude/agents/implementer.md` and `.claude/agents/reviewer.md`, and "Run <bead-id>" uses the `run-ticket` skill (`.claude/skills/run-ticket/`), with this session as the orchestrator. Keep both copies in step when one changes.
   - The main agent works in the current checkout, and does each of these only when told: use a worktree, run `pnpm verify`, check the platform review checklist in the Platforms document (doc-9), commit, close a ticket.
   - Commits are conventional (`feat:`, `fix:`, `refactor:`, `docs:`, `test:`) and name the bead ID. A closed ticket has its findings as the final summary (`bd close <id> --reason "..."`).
   - Commit only your own changes: stage paths explicitly and leave other uncommitted work untouched.
