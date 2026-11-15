---
type: C4 Component
title: Mic capture
status: stable
groma:
  id: mic-capture
  parent: native-app
  code:
    - scanner: rust
      file: crates/encore-audio/src/input.rs
  technology: cpal
  group: Audio and video
description: Turns microphone input into pitch readings.
---

Opens input streams on real devices or fake test mics, measures level and voicing, and runs pitch detection on captured audio. Also lists input devices and records debug voice samples.

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [crates/encore-audio/src/input.rs](../../../../../../crates/encore-audio/src/input.rs) | [crates/encore-core/src/pitch/mod.rs](../../../../../../crates/encore-core/src/pitch/mod.rs) | Detects sung pitch | Rust call |
| [crates/encore-audio/src/input.rs](../../../../../../crates/encore-audio/src/input.rs) | [audio-devices](../../../../../externals/audio-devices.md) | Captures microphone audio | cpal |
