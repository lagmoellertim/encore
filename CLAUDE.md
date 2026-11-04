# AuraKaraoke — Claude Guidelines & Protocols

This repository uses **`AGENTS.md`** as the single source of truth for architectural invariants, testing workflows, and the Atomic Changeset & Commit Protocol.

## Essential Instructions
1. **Read `AGENTS.md` first** before planning or applying changes.
2. **Consult domain documentation**:
   - Target UX architecture & concept: `docs/UX_CONCEPT.md`
   - Phased implementation roadmap: `docs/ROADMAP.md` (phases in `docs/roadmap/PHASE_*.md`, implementation only; owner-only spec work in `docs/roadmap/SPECS.md`)
   - Tickets and readiness: `backlog/` via the Backlog.md CLI (`AGENTS.md` §3)
   - Platform architecture & cross-platform review checklist: `docs/PLATFORMS.md`
   - UI/UX rules (single source of truth): `docs/UI_UX_GUIDELINES.md`
   - Design system in code ("After Hours" components & tokens): `docs/DESIGN_SYSTEM.md`, source in `apps/desktop/src/design-system/`
   - Screen specifications: `docs/screens/*.md` (superseded by `docs/UX_CONCEPT.md`; new screens start from `docs/screens/_TEMPLATE.md`; `docs/screens/legacy/` describes pre-After-Hours screens only)
   - Audio DSP math: `docs/ARCHITECTURE_AND_LEARNINGS.md`
3. **Driving the running app (Dev Harness MCP)**: The standalone Dev Harness in `tools/dev-harness/main.ts` exposes 15 MCP tools (`app_start`, `app_restart`, `app_stop`, `app_status`, `logs`, `screenshot`, `press`, `click`, `read_screen`, `eval_js`, `app_state`, `library`, `audio_devices`, `inject_pitch`, `record_voice_sample`) via stdio, registered in `.mcp.json` and `opencode.json`. It automates the Tauri app via WebDriver without requiring an embedded server in the app. Self-test with `pnpm harness:selftest` or verify with `pnpm verify`.
4. **Atomic Changeset & Commit Protocol** (`AGENTS.md` §3):
   - Work in discrete, self-contained units of work.
   - Run `pnpm verify` before committing.
   - Check the platform review checklist in `docs/PLATFORMS.md`.
   - Record the step's findings at the bottom of its `docs/roadmap/PHASE_*.md` file in the same commit.
   - Commit immediately after verification with conventional commits (`feat:`, `fix:`, `refactor:`, `docs:`, `test:`).
   - Commit only your own changes: stage paths explicitly and leave other uncommitted work untouched.
