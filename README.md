<h1 align="center">
  <img alt="Encore logo" src="apps/desktop/src-tauri/icons/128x128@2x.png" width="128"/>
  <br/>
  Encore
</h1>

_<p align="center">A karaoke game for singing with friends</p>_

<p align="center">
  <a href="https://github.com/lagmoellertim/encore/blob/main/LICENSE" target="_blank"><img src="https://img.shields.io/badge/license-MIT-blue.svg?style=flat" alt="MIT License Badge"/></a>
  <a href="https://github.com/lagmoellertim/encore/actions/workflows/ci.yml" target="_blank"><img src="https://github.com/lagmoellertim/encore/actions/workflows/ci.yml/badge.svg" alt="CI Badge"/></a>
  <a href="https://github.com/lagmoellertim/encore/releases/latest" target="_blank"><img src="https://img.shields.io/github/v/release/lagmoellertim/encore?style=flat" alt="Latest Release Badge"/></a>
  <a href="https://github.com/lagmoellertim/homebrew-tap" target="_blank"><img src="https://img.shields.io/badge/brew-lagmoellertim%2Ftap%2Fencore-orange?style=flat&logo=homebrew&logoColor=white" alt="Homebrew Badge"/></a>
  <a href="https://lagmoellertim.github.io/encore/flatpak/encore.flatpakref" target="_blank"><img src="https://img.shields.io/badge/flatpak-install-4a90d9?style=flat&logo=flatpak&logoColor=white" alt="Flatpak Badge"/></a>
</p>

---

## Introduction

Encore is a karaoke game for singing with friends. Pick a song from your [UltraStar](https://usdx.eu/format/) library,
grab a mic and sing. You're scored as you go, and at the end you see who sang best.

You can sing alone, in pairs or with the whole group, duets included. Encore works with a gamepad, a keyboard or a
mouse.

<p align="center">
  <img alt="The song library" src=".github/screenshots/library.png" width="100%"/>
</p>
<p align="center">
  <img alt="Singing a duet" src=".github/screenshots/sing.png" width="49%"/>
  <img alt="Results after a song" src=".github/screenshots/results.png" width="49%"/>
</p>

<sub>The songs, artists and singers in these screenshots are made up.</sub>

### Features

- **UltraStar songs**: reads `.txt` charts with BPM changes, gaps, relative timings, multi-part duets and every note
  type (normal, golden, freestyle, rap and golden rap)
- **Pitch scoring**: real-time pitch detection in Rust, octave-independent scoring up to 10,000 points per part, combos
  and line ratings
- **Any number of mics**: each mic has its own color, gain and latency calibration
- **Audio and video**: key shifting, optional vocal splitting into stems, and music video playback through FFmpeg
- **Library**: recursive folder scanning, shelves, favorites, search and cover art
- **Plugins**: song sources can be added as plugins that talk to Encore over JSON-RPC

### Songs

**No songs are included with Encore.** Point it at your own UltraStar song folders in **Settings → Library** (default:
`~/Music/Encore`), or add songs through a song-source plugin.

## Installation

Download the file for your system from the [Release Page](https://github.com/lagmoellertim/encore/releases). Music video
playback uses the FFmpeg build that ships with every release.

### macOS

macOS 13.4 or newer, on Apple Silicon or Intel.

**With [Homebrew](https://brew.sh)** (recommended; `brew upgrade` keeps it up to date):

```sh
brew install lagmoellertim/tap/encore
```

**By hand:**

1. Download `encore-<version>-macos-universal.dmg` and drag **Encore** into **Applications**.
2. Encore is not notarized yet, so macOS blocks it on the first start. Open it once, then choose **Open Anyway** in
   **System Settings → Privacy & Security**, or run
   ```sh
   xattr -dr com.apple.quarantine /Applications/Encore.app
   ```

### Windows

Windows 10 (22H2 or newer) or Windows 11, on x64 or ARM64.

1. Download `encore-<version>-windows-<arch>-setup.exe` and run it. It installs for your user only.
2. If SmartScreen warns about an unknown publisher, choose **More info → Run anyway**.

### Linux

Supports Ubuntu 22.04+, Fedora 40+ and SteamOS 3+, on x86_64 and aarch64.

- **AppImage**: download `encore-<version>-linux-<arch>.AppImage`, make it executable and run it
  ```sh
  chmod +x encore-*.AppImage
  ./encore-*.AppImage
  ```
- **Flatpak** (e.g. SteamOS; recommended, since updates come through `flatpak update` and the software centre):
  ```sh
  flatpak install --user https://lagmoellertim.github.io/encore/flatpak/encore.flatpakref
  ```
  Or open that link in your software centre. A single `.flatpak` file is on the release page too, but it doesn't update.
- **Tarball**: `encore-<version>-linux-<arch>.tar.gz` unpacks to a folder with `./encore`, FFmpeg and uv. It needs
  WebKitGTK 4.1 and ALSA from your distribution, and uses PipeWire when it is installed; its `README.txt` says how
  to add it to the app menu.

## Building from Source

### Prerequisites

- [Rust](https://rustup.rs/): the version in `rust-toolchain.toml` is picked up automatically
- [Node.js](https://nodejs.org/) >= 22.18 and [pnpm](https://pnpm.io/) (`corepack enable`)
- [just](https://just.systems/man/en/packages.html), the command runner for every build, check and test
- [FFmpeg](https://ffmpeg.org/) on your `PATH` (or set `ENCORE_FFMPEG`) for music videos during development
- Platform build tools:
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
  - **Windows**: Visual Studio C++ Build Tools and WebView2
  - **Linux (Debian/Ubuntu)**:
    ```sh
    sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libssl-dev libayatana-appindicator3-dev librsvg2-dev libasound2-dev libpipewire-0.3-dev libclang-dev libudev-dev libfuse2
    ```

### Build and run

```sh
# Clone the repository
git clone https://github.com/lagmoellertim/encore.git
cd encore

# Install the JavaScript dependencies
just install

# Build the frontend and start Encore
just run

# Or build the release binary
just build
```

Run `just` to list every recipe, and `just ci` to run the checks CI runs.

### Repository layout

```text
encore/
├── apps/desktop/        # Tauri v2 app: src-tauri/ (Rust backend) and src/ (React/TypeScript frontend)
├── crates/
│   ├── encore-audio/    # Mic capture, playback, video, DSP and key shifting
│   ├── encore-bindings/ # TypeScript IPC binding generator
│   ├── encore-core/     # UltraStar parser, pitch detection and scoring
│   ├── encore-plugins/  # JSON-RPC plugin host (test-plugins/ holds the fake plugins its tests run)
│   ├── encore-stems/    # Vocal splitting
│   ├── encore-store/    # SQLite storage for library, settings, mics and scores
│   └── encore-stretch/  # Wrapper around the vendored Signalsmith Stretch
├── packaging/           # macOS, Flatpak and Arch packaging
├── protocol/            # OpenRPC specification of the plugin protocol
├── scripts/             # Build, verification and release-check scripts
├── tests/               # App test suites that drive the real app through the harness
└── tools/               # WebDriver test harness, screen capture and the UI sound generator
```

### Plugins

A plugin is a folder with a `plugin.toml` manifest and an executable. Encore starts the executable as a child process
and talks to it over JSON-RPC on stdin and stdout, so a plugin can be written in any language. The protocol is
described in [`protocol/plugin-protocol.openrpc.json`](protocol/plugin-protocol.openrpc.json).

The fake song source that Encore's tests run,
[`crates/encore-plugins/test-plugins/fake-source`](crates/encore-plugins/test-plugins/fake-source), shows a complete
manifest and the requests a song source answers.

## Contributing

If you are missing a feature or have a new idea, go for it! That is what open-source is for! 😃

Please read [CONTRIBUTING.md](CONTRIBUTING.md) for the setup and the checks a pull request has to pass.

## Author

**Tim-Luca Lagmöller** ([@lagmoellertim](https://github.com/lagmoellertim))

## Donations / Sponsors

I'm part of the official GitHub Sponsors program where you can support me on a monthly basis.

<a href="https://github.com/sponsors/lagmoellertim" target="_blank"><img src="https://github.com/lagmoellertim/shared-repo-files/raw/main/github-sponsors-button.png" alt="GitHub Sponsors" height="35px" ></a>

You can also contribute by buying me a coffee (this is a one-time donation).

<a href="https://ko-fi.com/lagmoellertim" target="_blank"><img src="https://github.com/lagmoellertim/shared-repo-files/raw/main/kofi-sponsors-button.png" alt="Ko-Fi Sponsors" height="35px" ></a>

Thank you for your support!

## License

The code is licensed under the [MIT License](LICENSE). Third-party licenses and notices are listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Copyright © 2026-present, [Tim-Luca Lagmöller](https://github.com/lagmoellertim)

## Have fun :tada:
