---
type: C4 Component
title: UltraStar format
status: stable
groma:
  id: ultrastar-format
  parent: native-app
  code:
    - scanner: rust
      file: crates/karaoke-core/src/ultrastar/mod.rs
    - scanner: rust
      file: crates/karaoke-core/src/ultrastar/model.rs
    - scanner: rust
      file: crates/karaoke-core/src/ultrastar/parser.rs
    - scanner: rust
      file: crates/karaoke-core/src/ultrastar/serializer.rs
      symbol: serialize_to_ultrastar_txt
    - scanner: rust
      file: crates/karaoke-core/src/lib.rs
  group: Song library
description: Parses and writes UltraStar song files.
---

The song model (beats, parts, golden, freestyle and rap notes, millisecond timing), plus text decoding, parsing and serialization of `.txt` files. Also holds the karaoke-core crate root that re-exports its public API.
