---
id: TASK-78
title: Installers per OS
status: To Do
assignee: []
created_date: '2026-11-04T14:34:00Z'
labels:
  - platform
  - needs-brief
milestone: m-7
dependencies: []
type: task
ordinal: 20000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
macOS: `.dmg`, signed and notarised. Windows: an MSI or NSIS installer with the WebView2 bootstrapper, signed. Linux: AppImage and Flatpak (SteamOS has a read-only root), plus `.deb`.
<!-- SECTION:DESCRIPTION:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
