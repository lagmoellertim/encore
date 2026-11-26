# Encore

Encore is a party karaoke application for a TV. A group on the couch passes microphones around and sings UltraStar songs, controlled by gamepads or a keyboard (with mouse support), designed for 1920x1080 displays.

## Features

- **UltraStar song format**: Parses `.txt` UltraStar charts with BPM changes, gaps, relative timings, line breaks, multi-part duets, and regular (`:`), golden (`*`), freestyle (`F`), rap (`R`), and golden rap (`G`) notes.
- **Pitch detection and scoring**: Real-time McLeod Pitch Method (MPM) in Rust, octave-independent scoring up to 10,000 points per part, combo tracking, and line ratings.
- **Audio and video playback**: Rust audio engine with key shifting, optional stem-based vocal splitting, and FFmpeg video playback.
- **Library management**: Recursive folder scanning, shelves, favorites, search, and cover art.
- **Microphone setup**: Multi-mic registry with per-mic colors, gain, and audio latency calibration.
- **Plugins**: Extensible song-source plugin host over JSON-RPC.

## Supported Platforms

- **macOS**: macOS 13+ (Apple Silicon and Intel)
- **Windows**: Windows 10 (22H2+) and Windows 11 (x86_64, ARM64)
- **Linux**: Ubuntu 22.04+, Fedora 40+, SteamOS 3+

## Songs

No songs are included with Encore. Point Encore at your own UltraStar song folders in **Settings -> Library** (default: `~/Music/Encore`), or install song-source plugins.

## Requirements

- **Rust**: Managed by `rust-toolchain.toml` (`1.99`, with `rustfmt` and `clippy`)
- **Node.js**: 22.18 or newer
- **pnpm**: Enabled via Corepack (`corepack enable`)
- **FFmpeg** (optional for local development): Available on `PATH` or via `ENCORE_FFMPEG` for music video playback
- **Platform build dependencies**:
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
  - **Windows**: Visual Studio C++ Build Tools and WebView2
  - **Linux (Debian/Ubuntu)**:
    ```sh
    sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libssl-dev libayatana-appindicator3-dev librsvg2-dev libasound2-dev libudev-dev libfuse2
    ```

## Commands

Install dependencies:

```sh
pnpm install
```

Run the desktop app in development:

```sh
pnpm start
```

Build the release binary:

```sh
pnpm build
```

Run tests and checks:

```sh
cargo test --workspace
pnpm typecheck
pnpm lint
pnpm format:check
pnpm test:unit
pnpm verify
```

## Repository Layout

```text
encore/
├── apps/
│   └── desktop/               # Tauri v2 desktop app (src-tauri/ backend, src/ React/TypeScript frontend)
├── crates/
│   ├── encore-audio/          # CPAL mic capture, Symphonia playback, FFmpeg video, DSP, key shift
│   ├── encore-bindings/       # Specta TypeScript IPC binding generator
│   ├── encore-core/           # UltraStar parser, MPM pitch pipeline, scoring
│   ├── encore-plugins/        # JSON-RPC plugin host
│   ├── encore-stems/          # Vocal splitting pipeline
│   ├── encore-store/          # SQLite persistence (library, settings, mics, scores, plugins)
│   └── encore-stretch/        # Vendored Signalsmith Stretch wrapper
├── packaging/                 # Platform packaging scripts and manifests (macOS, Linux Flatpak/Arch)
├── plugins/
│   ├── echo/                  # Reference echo plugin (debug builds)
│   └── fake-source/           # Fake song-source plugin for tests
├── scripts/                   # Build, verification, and release-check scripts
├── sdk/                       # OpenRPC plugin protocol specification
├── tests/                     # WebdriverIO end-to-end tests
└── tools/
    ├── dev-harness/           # WebDriver test harness and capture tools
    └── render-ui-sounds/      # UI sound asset generator
```

## Plugins

Plugins run as child processes communicating with Encore over JSON-RPC. The protocol is defined in `sdk/plugin-protocol.openrpc.json`, and `plugins/echo/` provides a minimal reference implementation.

## License

Encore is licensed under the MIT License; see [LICENSE](LICENSE). Third-party licenses and notices are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
