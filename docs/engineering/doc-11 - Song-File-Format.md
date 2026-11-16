---
id: doc-11
title: Song File Format
type: specification
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - library
---
# Song file format — options

> **Status:** decided 2026-11-02 · Part of [Roadmap](../product/doc-2%20-%20Roadmap.md); implemented in the Phase 1 epic (bd-p1.3, bd-p1.6).

## What we need from a song file

| Need | Why |
| --- | --- |
| Notes with pitch and timing per syllable, golden / freestyle / rap notes | Scoring and the highway |
| Parts (solo, duet, ideally 3+) with names | Get Ready is organised by part |
| Lyrics as lines | Lyric display |
| Media references: audio, optional separate vocals / instrumental stems, video + offset, cover, background | Playback, guide vocal, Sing background |
| Preview start, optional medley section | Library preview, later game modes |
| Metadata: title, artist, year, genre, language, edition, creator | Library shelves, search, version identity |
| **Availability** | People must be able to get songs (Get Songs plugins, existing collections) |

Things that do **not** belong in the song file: scores, favorites, the last key used, play counts. Those are ours and live in the database. The same goes for anything we compute (key detection, loudness, waveform), which goes in a DB cache keyed by song id.

## UltraStar `.txt` today

**For it**

- **It's the de-facto standard.** UltraStar Deluxe, Vocaluxe, Performous and UltraStar Play read it, and community databases (e.g. USDB, the planned first download source) serve tens of thousands of songs in it. Any other format means converting all of those.
- It now has an **official, versioned spec**: the UltraStar-Deluxe "format" project, version 1.1.0 (Nov 2023), with a `#VERSION` tag. Newer tags cover separate audio, vocals and instrumental files and preview/medley points (check the exact tag list when implementing).
- Plain text, easy to diff and fix by hand, and our parser and model already exist.

**Against it**

- **Timing is a beat grid** (BPM + GAP, optional BPM changes, "relative" mode in old files). That's fine for playback, but awkward for precise or machine-generated timing.
- **Only two parts** (P1/P2): no harmonies or 3+ part songs.
- Older files are messy: mixed encodings, legacy tags, broken BPM/GAP. Files written before `#VERSION` need lenient parsing.
- One song is spread over a folder of loose files (txt + mp3 + video + cover) that's matched by name, which is fragile for downloads and moves.
- No room for anything beyond the classic feature set, unless we use custom tags other games ignore.

## Options

| Option | What it means | Cost | Gains |
| --- | --- | --- | --- |
| **A. UltraStar only** | Read UltraStar (spec 1.x plus lenient legacy parsing). Nothing else. | Lowest; mostly exists | Whole ecosystem, zero conversion |
| **B. UltraStar + format-agnostic core** | Like A, but the core `Song` model knows nothing about UltraStar: the parser is one **importer** among possible others (e.g. Rock Band/MIDI vocals with harmonies later). Parts are indexed, not P1/P2. | Small; mostly a refactor of the model and parser boundary | Same as A, and keeps every door open |
| **C. Own sidecar next to UltraStar** | UltraStar stays the chart; an optional `song.encore.json` adds what UltraStar can't express (3+ parts, ms-precise timing, section markers). | Medium; we define and maintain a format only we read | Extra features for songs that have the sidecar |
| **D. Own primary format** | A versioned bundle (e.g. one archive with a JSON chart + media), with UltraStar import/export. | High: spec, converter, migration, tooling, and every download goes through conversion | Clean model, single-file songs, ms timing, harmonies |

## Decision

**Option B: UltraStar with a format-agnostic core.** We revisit the format only when one of the triggers below becomes a real goal. "More flexible" alone isn't worth the cost of D: B already keeps the core independent, so a second importer or our own format can be added later without touching scoring, the highway or the screens.

- Phase 1 already touches the model (parts instead of `player: u8`, song identity). Making the core format-agnostic costs little there, and nothing in v1's feature set needs more than UltraStar offers.
- Implement the **official 1.x spec** properly (including `#VERSION`) plus lenient legacy handling, and never rewrite users' files.
- **Revisit (C or D) when** one of these becomes a real goal:
  - an in-app song editor or AI-generated or AI-corrected charts (ms-precise timing);
  - harmonies or 3+ part songs;
  - our own song distribution, where single-file bundles matter;
  - a feature that needs data per section (verse/chorus) beyond preview/medley.

## Roadmap placement

- **Phase 1** (in bd-p1.3 / bd-p1.6, no extra step): the model uses indexed parts; `ultrastar/` is the only importer behind an `import(path) → Song` boundary; parse warnings are stored per song (`broken_reason` / warnings) instead of being dropped.
- **Later list:**
  - "Song format review: own format (sidecar or bundle), decided when an editor, AI-generated charts, harmonies or own distribution become a goal."
  - "`SongWriter` for header-only edits by plugins (video path, stem tags)." Downloaded songs (the song-source spec on top of the [Plugin Host](../screens/doc-31%20-%20Plugin-Host-Spec.md)) need only part of it: setting the media header lines of a new song in staging, before it enters the library, by the same rules below. Editing songs already in the library (stem splitting) stays on this list and reuses that code.

## Reading and writing

- **v1 only reads** UltraStar files and never changes them.
- **Downloads:** the plugin delivers a ready song folder in staging: the txt and the files its header lines name ([Get Songs Spec](../screens/doc-33%20-%20Get-Songs-Spec.md), decision 17, 2026-11-16; this reverses the superseded [Plugin Contract](../screens/superseded/doc-30%20-%20Plugin-Contract-Spec.md)). The app checks it with the library's parser and decoders, and only edits header lines when it drops a file that doesn't open (a broken video, cover or background).
- **Later, the app may write** to the header of a song in the library. Known case:
  - stem splitting adding separate vocals / instrumental files and their tags.
- When that comes, writes go through **one Rust `SongWriter`**. It changes only the named header tags and keeps encoding, line endings and every other line byte-for-byte. It writes atomically (temp file + rename), keeps a `.bak` of the original the first time, and triggers a rescan of that song.
- Header-only writes don't affect song identity: the notes fingerprint ignores the header (bd-p1.3), so scores stay attached.
