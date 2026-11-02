# AuraKaraoke — Claude Guidelines & Protocols

This repository uses **`AGENTS.md`** as the single source of truth for architectural invariants, testing workflows, and the Atomic Changeset & Commit Protocol.

## Essential Instructions
1. **Read `AGENTS.md` first** before planning or applying changes.
2. **Consult domain documentation**:
   - UI/UX rules (single source of truth): `docs/UI_UX_GUIDELINES.md`
   - Design system in code ("After Hours" components & tokens): `docs/DESIGN_SYSTEM.md`, source in `apps/desktop/src/design-system/`
   - Screen specifications: `docs/screens/*.md` (new screens start from `docs/screens/_TEMPLATE.md`; `docs/screens/legacy/` describes pre-After-Hours screens only)
   - Audio DSP math: `docs/ARCHITECTURE_AND_LEARNINGS.md`
3. **Native MCP Agent Tools (`tools.aurakaraoke.*`)**:
   - `aurakaraoke_take_screenshot`: Capture 1080p Retina screenshots directly through the embedded driver.
   - `aurakaraoke_get_library`: Query parsed UltraStar library songs with real metadata.
   - `aurakaraoke_send_key`: Dispatch keyboard/gamepad navigation keys into the running webview.
   - `aurakaraoke_inject_pitch`: Inject synthetic vocal pitch packets into the scoring/highway engine for automated DSP regression testing.
4. **Atomic Changeset & Commit Protocol**:
   - Work in discrete, self-contained units of work.
   - Run `./scripts/verify.sh` to self-verify backend and frontend builds.
   - Commit immediately after verification with conventional commits (`feat:`, `fix:`, `refactor:`, `docs:`).
