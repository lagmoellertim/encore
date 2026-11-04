---
type: C4 Component
title: Library search
status: stable
groma:
  id: library-search
  parent: native-app
  code:
    - scanner: rust
      file: crates/karaoke-store/src/search.rs
      symbol: search
  technology: SQLite FTS5
  group: Song library
description: Full-text and substring song search.
---

Queries the SQLite FTS5 and trigram indexes and reports which field matched for each hit, behind a search index interface.
