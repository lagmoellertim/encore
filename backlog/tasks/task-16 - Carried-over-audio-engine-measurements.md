---
id: TASK-16
title: Carried-over audio engine measurements
status: To Do
assignee:
  - human
created_date: '2026-11-04T14:04:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - audio
  - hardware
milestone: m-2
dependencies: []
type: task
ordinal: 16000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Owner:** a human with the hardware · **Blocks:** nothing. From the Phase 1 review: measure clock drift over 60 s of song position against wall time, switch the macOS output device mid-song, and measure UI sound latency from key press to audible sound (needs an audio loopback). Record the results in this ticket's final summary. Best done alongside TASK-2.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Clock drift is measured over 60 s of song position against wall time
- [ ] #2 Switching the macOS output device mid-song is tested
- [ ] #3 UI sound latency from key press to audible sound is measured with an audio loopback (target under 30 ms)
<!-- AC:END -->
