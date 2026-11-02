# AuraKaraoke 🎤✨

A modern, high-performance, and visually stunning Karaoke game built in **Rust** and **Tauri v2**. Designed to replace dated and clunky legacy karaoke players (like UltraStar Deluxe) with a sleek, 60+ FPS rhythm game experience, responsive library management, and decoupled plugin support.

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

2. **Decoupled Plugin Architecture (USDB / YouTube Downloader)**
   - External downloader and scraping plugins run in separate isolated processes over **JSON-RPC 2.0**.
   - **Zero Copyright / Legal Risk**: The core codebase contains no copyrighted scrapers or proprietary download hooks. Users can drop community plugins (Python, Node, Shell, or Rust binaries) into `plugins/` to search USDB and download tracks with `yt-dlp`.
   - Includes a working template in `plugins/usdb-downloader/`.

3. **High-Precision Pitch Detection (Pure Rust MPM)**
   - McLeod Pitch Method (MPM) running in real-time over `cpal` CoreAudio streams.
   - Sub-cent accuracy with parabolic peak interpolation and clarity thresholding.
   - Built-in octave tolerance (bass singers can comfortably sing soprano songs an octave down without penalty).
   - Dynamic noise gate to eliminate room background noise.

4. **Modern, Spotify-Grade UI & 60+ FPS Note Highway**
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
│   ├── karaoke-core/                # UltraStar parser/serializer, pitch detection (MPM), scoring
│   ├── karaoke-audio/               # cpal low-latency microphone capture, fake mics, Symphonia playback, DSP limiter
│   └── karaoke-plugin-host/         # Subprocess JSON-RPC plugin discovery and executor
├── apps/
│   └── desktop/                     # Tauri v2 desktop application
│       ├── src-tauri/               # Tauri backend handlers, commands, and app state
│       └── src/                     # React + TypeScript + Tailwind + Canvas Note Highway
├── tools/
│   └── dev-harness/                 # Standalone MCP test harness & WebDriver automation
└── plugins/
    └── usdb-downloader/             # Decoupled plugin for USDB search & media download
```

---

## Quick Start

### Prerequisites
- Rust 1.80+ (`cargo`)
- Node.js 18+ & npm

### Development Mode

1. **Install Frontend Dependencies:**
   ```bash
   cd apps/desktop
   npm install
   ```

2. **Run Application in Tauri:**
   ```bash
   cargo run --bin aura-karaoke
   ```
   *(Or run `npm run dev` in `apps/desktop` for browser preview mode)*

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

## Creating Custom Plugins

To add a new downloader or database plugin:
1. Create a folder inside `plugins/` (e.g. `plugins/my-plugin/`).
2. Add a `manifest.json`:
   ```json
   {
     "id": "my-downloader",
     "name": "My Downloader",
     "version": "1.0.0",
     "description": "Custom song provider",
     "entrypoint": "run.py",
     "capabilities": ["song_search", "song_download"]
   }
   ```
3. Implement JSON-RPC 2.0 on standard input/output for the `search` and `download` methods.

---

## Developer & AI Agent Documentation

- **[docs/UX_CONCEPT.md](docs/UX_CONCEPT.md)**: Target UX architecture, 1080p TV layout, and domain model (party vs. mics, song parts, scoring).
- **[docs/ROADMAP.md](docs/ROADMAP.md)**: Phased transition roadmap from legacy code to the After Hours design system.
- **[docs/PLATFORMS.md](docs/PLATFORMS.md)**: Platform architecture, supported OS versions, subsystem matrix, and cross-platform review checklist.
- **[AGENTS.md](AGENTS.md)**: Fast onboarding guide, architecture map, core invariants, dev harness commands, and verification protocols.
- **[docs/ARCHITECTURE_AND_LEARNINGS.md](docs/ARCHITECTURE_AND_LEARNINGS.md)**: Deep technical manual covering McLeod Pitch Method (MPM) DSP mathematics, human vocal tract physiology, latency compensation, and engineering post-mortems.
