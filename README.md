# Encore 🎤✨

A modern, high-performance, and visually stunning Karaoke game built in **Rust** and **Tauri v2**. Designed to replace dated and clunky legacy karaoke players (like UltraStar Deluxe) with a sleek, 60+ FPS rhythm game experience, and responsive library management.

---

## Key Features

1. **Full UltraStar Format Support**
   - Seamless parsing and serialization of standard `.txt` UltraStar files.
   - Handles BPM tempo changes, gaps, relative/absolute timings, line breaks, and all note types:
     - `:` Regular notes
     - `*` Golden notes (2x score multiplier + particle bursts)
     - `F` Freestyle notes
     - `R` Rap notes
     - `G` Golden rap notes
   - Instant calculation of millisecond timings for sample-accurate note rendering.

2. **High-Precision Pitch Detection (Pure Rust MPM)**
   - McLeod Pitch Method (MPM) running in real-time over `cpal` CoreAudio streams.
   - Sub-cent accuracy with parabolic peak interpolation and clarity thresholding.
   - Built-in octave tolerance (bass singers can comfortably sing soprano songs an octave down without penalty).
   - Dynamic noise gate to eliminate room background noise.

3. **Modern, Spotify-Grade UI & 60+ FPS Note Highway**
   - **Song Browser**: Instant fuzzy search across titles, artists, and genres, with cover art cards, BPM badges, and duration.
   - **Note Highway**: Fluid horizontally scrolling note ribbons with syllable text, golden note shimmers, and player vocal pitch cursor.
   - **Dynamic Hit Effects**: Real-time particle spark emissions upon hitting notes and combo streak tracker.
   - **Karaoke Lyrics Wipe**: Bottom bar highlighting words as they are sung.
   - **Results & Highscores**: Score breakdown (out of 10,000), accuracy %, rating grades (*Superstar*, *Lead Singer*, *Rising Star*), and confetti celebrations.
   - **Settings & Calibration**: Input device selector, live frequency & cents meter, and latency compensation slider.

---

## Project Structure

```
karaoke_ai/
├── Cargo.toml                       # Cargo Workspace configuration
├── crates/
│   ├── encore-core/                 # UltraStar parser/serializer, pitch detection (MPM), scoring
│   ├── encore-audio/                # cpal low-latency microphone capture, fake mics, Symphonia playback, DSP limiter
│   ├── encore-store/                # SQLite library, settings and mic persistence (encore.db)
│   └── encore-stretch/              # Vendored Signalsmith Stretch pitch shift library
├── apps/
│   └── desktop/                     # Tauri v2 desktop application (encore)
│       ├── src-tauri/               # Tauri backend handlers, commands, and app state
│       └── src/                     # React + TypeScript + Tailwind + Canvas Note Highway
└── tools/dev-harness/               # Standalone MCP test harness & WebDriver automation
```

---

## Quick Start

### Prerequisites
- Rust 1.80+ (`cargo`)
- Node.js 18+ & npm / pnpm

### Development Mode

1. **Install Frontend Dependencies:**
   ```bash
   cd apps/desktop
   pnpm install
   ```

2. **Run Application in Tauri:**
   ```bash
   cargo run --bin encore
   ```
   *(Or run `pnpm dev` in `apps/desktop` for browser preview mode)*

### Running Automated Tests & Dev Harness

```bash
# Run full verification suite (Rust tests + frontend build/leak check + harness self-test + native UI test)
pnpm verify

# Run only Rust workspace tests
cargo test --workspace

# Run standalone Dev Harness self-test (exercises app lifecycle, screenshot, and console inspection)
pnpm harness:selftest

# Run Dev Harness E2E smoke walk (exercises lobby, playback, fake mic streaming, and pitch tracking)
pnpm harness:smokewalk
```

The Dev Harness (`tools/dev-harness/main.ts`) runs as a standalone Model Context Protocol (MCP) server over stdio for AI agent automation and interactive testing via WebDriver.

---

## Developer & AI Agent Documentation

- **Beads (`bd`)**: Tickets, phases and decisions. Run `bd bootstrap` once after cloning, then `bd ready` or `bd list --status open`. See `AGENTS.md` §11.
- **[UX Concept](docs/product/doc-1%20-%20UX-Concept.md)**: Target UX architecture, 1080p TV layout, and domain model (party vs. mics, song parts, scoring).
- **[Roadmap](docs/product/doc-2%20-%20Roadmap.md)**: Phased transition roadmap from legacy code to the Encore design system.
- **[Platforms](docs/engineering/doc-9%20-%20Platforms.md)**: Platform architecture, supported OS versions, subsystem matrix, and cross-platform review checklist.
- **[AGENTS.md](AGENTS.md)**: Fast onboarding guide, architecture map, core invariants, dev harness commands, and verification protocols.
- **[Architecture and Learnings](docs/engineering/doc-10%20-%20Architecture-and-Learnings.md)**: Deep technical manual covering McLeod Pitch Method (MPM) DSP mathematics, human vocal tract physiology, latency compensation, and engineering post-mortems.
