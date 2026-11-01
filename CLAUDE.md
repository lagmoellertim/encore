# AuraKaraoke — Claude Guidelines & Protocols

This repository uses **`AGENTS.md`** as the single source of truth for architectural invariants, testing workflows, and the Atomic Changeset & Commit Protocol.

## Essential Instructions
1. **Read `AGENTS.md` first** before planning or applying changes.
2. **Consult domain documentation**:
   - Universal UI/UX: `docs/UI_UX_BASELINE.md`
   - Screen specifications: `docs/screens/*.md`
   - Audio DSP math: `docs/ARCHITECTURE_AND_LEARNINGS.md`
3. **Atomic Changeset & Commit Protocol**:
   - Work in discrete, self-contained units of work.
   - Run `./scripts/verify.sh` to self-verify backend and frontend builds.
   - Commit immediately after verification with conventional commits (`feat:`, `fix:`, `refactor:`, `docs:`).
