---
id: TASK-25
title: Delete dead code
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels: []
milestone: m-0
dependencies:
  - TASK-24
type: chore
ordinal: 9000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Checked on the clean tree (2026-11-02): not imported anywhere.

| Delete | Note |
| --- | --- |
| `apps/desktop/src/components/SettingsView.tsx` | 1.4k lines; replaced by `ConsoleSettingsDeck` long ago. |
| `apps/desktop/src/components/ui/GameControls.tsx` | Only used by `SettingsView`. |
| `apps/desktop/src/components/Navbar.tsx` | |
| `plugins/example-downloader/` | Empty folder. |
| Exports in `api.ts` / `types.ts` only those files used | Check with the TypeScript build after deleting. |

Not dead (still used, removed later with their screens): `AiSyncModal` (cut in TASK-26), `QuickJumpOverlay`, `TopGameBar`.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 build and e2e pass; `npx ts-prune` (or a grep) shows no new unused exports introduced by the deletion.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Deleted `apps/desktop/src/components/SettingsView.tsx` (1.4k lines, superseded by `ConsoleSettingsDeck.tsx`).
- Deleted `apps/desktop/src/components/ui/GameControls.tsx` (only used by `SettingsView.tsx`).
- Deleted `apps/desktop/src/components/Navbar.tsx` (unused).
- Removed untracked empty folder `plugins/example-downloader/`.
- Verified no unused exports or broken imports were introduced in `api.ts` or `types.ts`.
- Full verification passed (`cargo test --workspace`, frontend build, dev harness self-test, and native Tauri e2e test) as well as the dev harness smokewalk with fake mic with 0 errors.
<!-- SECTION:FINAL_SUMMARY:END -->
