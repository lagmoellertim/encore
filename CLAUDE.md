# AuraKaraoke — Claude Guidelines & Protocols

This repository uses **`AGENTS.md`** as the single source of truth for architectural invariants, testing workflows, and the Atomic Changeset & Commit Protocol.

## Essential Instructions
1. **Read `AGENTS.md` first** before planning or applying changes.
2. **Consult domain documentation**:
   - UI/UX rules (single source of truth): `docs/UI_UX_GUIDELINES.md`
   - Design system in code ("After Hours" components & tokens): `docs/DESIGN_SYSTEM.md`, source in `apps/desktop/src/design-system/`
   - Screen specifications: `docs/screens/*.md` (new screens start from `docs/screens/_TEMPLATE.md`; `docs/screens/legacy/` describes pre-After-Hours screens only)
   - Audio DSP math: `docs/ARCHITECTURE_AND_LEARNINGS.md`
3. **Driving the running app (MCP)**: the `aurakaraoke_*` tools (screenshot, send keys, eval JS, inject pitch, …) are listed in `AGENTS.md` §5. They are registered for Claude Code in `.mcp.json` (approve the project server when prompted); if they aren't available in this session, verify with `./scripts/test-tauri-ui.sh` instead.
4. **Atomic Changeset & Commit Protocol** (`AGENTS.md` §3):
   - Work in discrete, self-contained units of work.
   - Run `./scripts/verify.sh` (Rust tests, frontend build, native UI test) before committing.
   - Commit immediately after verification with conventional commits (`feat:`, `fix:`, `refactor:`, `docs:`, `test:`).
   - Commit only your own changes: stage paths explicitly and leave other uncommitted work untouched.
