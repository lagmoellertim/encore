---
id: doc-9
title: Platforms
type: guide
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - platform
---
# Platform Architecture & Cross-Platform Guidelines

Encore is designed from the ground up for a 1080p TV party experience across **macOS, Windows, and Linux** (including SteamOS). Development and automated testing currently run on macOS, but every architectural decision and code change must operate identically across all three tier-1 platforms without OS-specific assumptions.

---

## 1. Supported Operating Systems & Runtimes

| Platform | Supported Versions | Architecture | Primary Target Environment |
| :--- | :--- | :--- | :--- |
| **macOS** | macOS 13+ (Ventura, Sonoma, Sequoia) | Apple Silicon (arm64), Intel (x86_64) | Living room Mac mini / MacBook on TV |
| **Windows** | Windows 10 (22H2+) & Windows 11 | x86_64 | Living room HTPC, gaming desktops |
| **Linux** | Ubuntu 22.04+, Fedora 40+, SteamOS 3+ | x86_64 | Steam Deck docked to TV, living room Linux PCs |

---

## 2. Platform Subsystem Matrix

| Subsystem | macOS | Windows | Linux / SteamOS |
| :--- | :--- | :--- | :--- |
| **Webview Engine** | WebKit (`WKWebView` via Tauri / Wry) | Microsoft Edge WebView2 (Chromium) | WebKitGTK (`webkit2gtk-4.1` via Tauri / Wry) |
| **Audio Backend** | Apple CoreAudio (`cpal`) | Windows Audio Session API (WASAPI, `cpal`) | ALSA directly, or PipeWire / PulseAudio via ALSA plugin (`cpal`) |
| **Native Dialogs** | Native macOS Cocoa Open Panels (`tauri-plugin-dialog`) | Native Windows IFileDialog (`tauri-plugin-dialog`) | Native XDG Desktop Portal / Zenity / GTK FileChooser (`tauri-plugin-dialog`) |
| **Video Decoding** | FFmpeg with `videotoolbox` HW acceleration | FFmpeg with `d3d11va` HW acceleration | FFmpeg with `vaapi` HW acceleration |
| **Process Handling** | POSIX signals (`SIGTERM`, `SIGKILL`) | Process tree termination (`taskkill /T /F`) | POSIX signals (`SIGTERM`, `SIGKILL`) |
| **Gamepad Input** | `IOKit` (`gilrs`) | XInput / WGI (`gilrs`) | evdev `/dev/input/event*` via udev (`gilrs`) |
| **Key Modifiers** | `Command` (`⌘`) as Primary Accelerator | `Ctrl` as Primary Accelerator | `Ctrl` as Primary Accelerator |
| **Line Endings** | Line Feed (`LF`, `\n`) | Line Feed via git (`* text=auto eol=lf`) | Line Feed (`LF`, `\n`) |
| **Filesystem Semantics** | Case-insensitive APFS (default) | Case-preserving, case-insensitive (NTFS) | Case-sensitive (`ext4`, `btrfs`) |

---

## 3. Subsystem Implementation Details

### 3.1 Audio Devices & Backend Handling

Encore uses `cpal` for cross-platform low-latency audio capture and playback:
- **macOS (CoreAudio):** Low latency (typically ~10–15 ms buffer). Devices identified by unique persistent UID.
- **Windows (WASAPI):** Uses shared or exclusive mode endpoints. Devices identified by endpoint GUID string.
- **Linux (ALSA / PipeWire):** PipeWire provides modern audio routing through its ALSA compatibility layer (`pipewire-alsa`). Devices identified by ALSA PCM device strings.
- **Microphone Permissions:**
  - **macOS:** System privacy dialog triggered automatically on stream start; requires `NSMicrophoneUsageDescription` in `Info.plist`.
  - **Windows:** Governed by Windows Privacy Settings (*Settings > Privacy & security > Microphone*). Applications must handle permission rejection gracefully without crashing.
  - **Linux:** Flatpak / sandboxed environments require `pulseaudio` or PipeWire portal access; bare-metal users must be members of the `audio` user group.

### 3.2 Video Pipeline & Hardware Decoding

All video rendering streams frames over a local WebSocket loopback connection to a canvas highway:
- **Executable Resolution (`ffmpeg_path`):**
  1. `ENCORE_FFMPEG` environment variable (explicit override for testing and custom sidecars).
  2. Binary adjacent to the running executable (`ffmpeg.exe` on Windows, `ffmpeg` on macOS/Linux). In CI release builds, static FFmpeg is automatically bundled adjacent to the executable in macOS `.dmg`, Windows `.exe`, Linux `.AppImage`, and Linux `.flatpak`.
  3. System `PATH` (used on Linux `.deb`, which declares `ffmpeg` in `deb.depends` so the package manager installs it).
  4. If unresolved: video playback is gracefully disabled for that song; a clear warning is logged with OS-specific installation hints (`brew install ffmpeg`, `winget install Gyan.FFmpeg`, or package manager commands), and audio playback proceeds uninterrupted.
- **Hardware Acceleration:**
  - Auto-detected per OS: `videotoolbox` (macOS), `d3d11va` (Windows), `vaapi` (Linux).
  - **Seamless Fallback:** If hardware decoding fails on stream initialization (e.g., driver incompatibility or headless VM), the video engine automatically terminates the failed process and restarts FFmpeg in pure software decoding mode.

### 3.3 Song Parsing & Case-Insensitive Media Resolution

UltraStar songs authored on Windows frequently contain mixed-case filenames (`Track.MP3` vs `track.mp3`) and Windows-style path separators (`Audio\Music.mp3` or `Videos\Clip.mp4`):
- **Path Normalization:** When parsing `#MP3:`, `#AUDIO:`, `#VOCALS:`, `#COVER:`, `#BACKGROUND:`, and `#VIDEO:` headers, backslashes (`\`) are normalized to forward slashes (`/`), and surrounding quotes are stripped.
- **Case-Insensitive Traversal:** Files are resolved using `resolve_path_case_insensitive`. On case-sensitive Linux filesystems (`ext4`), directory segments are traversed case-insensitively, guaranteeing that songs load identically across all platforms.

### 3.4 Build and Automation Tooling

All automation scripts are written in Node.js TypeScript (`scripts/*.ts`) and executed with `node` (Node ≥ 23 native type stripping):
- No bash scripts (`.sh`) or batch files (`.bat`) remain in the build and test lifecycle.
- Executables are referenced platform-neutrally (`encore.exe` on Windows vs `encore` on Unix).
- Process termination on Windows uses process tree killing (`taskkill /T /F`) to prevent orphaned headless browser or driver instances.

### 3.5 Gamepad Subsystem (`gilrs` & evdev Permissions)

Gamepads are read directly in the Rust backend via `gilrs` at ~250 Hz rather than relying on the browser Gamepad API (which varies across webview engines, requires active window focus, and has inconsistent support in WebKitGTK on Linux/SteamOS):
- **macOS:** Uses `IOKit` / GameController framework via `gilrs-core` without requiring special user permissions.
- **Windows:** Uses XInput and Windows Gaming Input (`windows_wgi`).
- **Linux & SteamOS:** `gilrs` reads Linux evdev devices directly (`/dev/input/event*`). This requires read access to event character devices, which is standard on SteamOS and all modern systemd-based Linux desktops through udev's `uaccess` tag for logged-in seat sessions. Sandboxed environments (Flatpak) require `--device=all` or `/dev/input` device access.

---

## 4. Platform Checklist for Changesets

Subagents review their changeset against this checklist; a main agent does so when told (`AGENTS.md` §3):

- [ ] **Paths:** Are all filesystem paths constructed using `PathBuf`, `path.join()`, or Tauri path APIs? (Never hard-code `/`, `\`, `/Users/`, `C:\`, or home directory strings).
- [ ] **No Shell Execution to OS-Specific Utilities:** No shelling out to platform binaries (`osascript`, `powershell`, `cmd`, `xdg-open`, `open`, `which`, `grep`, `strings`). Use Rust standard libraries or Tauri plugins (`tauri-plugin-dialog`, `tauri-plugin-opener`).
- [ ] **Case-Insensitive Media Matching:** Are user-provided song files, covers, videos, and audio stems resolved case-insensitively using `resolve_path_case_insensitive`?
- [ ] **Path Separators:** Are paths parsed from external files normalized (`replace('\\', "/")`)?
- [ ] **Executable Names:** Are binary paths resolved with `.exe` extensions on Windows (`process.platform === 'win32'`)?
- [ ] **Process Management:** Does process termination kill the entire process tree on Windows?
- [ ] **Plugins:** Does the plugin host pick the `run` entry for `<os>-<arch>`, then `<os>`, then `default`, accept `/` in commands on Windows and add `.exe` there, set the executable bit on macOS and Linux, keep plugins under `%LOCALAPPDATA%` on Windows (not Roaming), and refuse zip entries with absolute paths or `..`? Are downloaded song folder names valid on all three OSes (`<>:"/\|?*`, trailing dots and spaces)? ([Plugin Host](../screens/doc-31%20-%20Plugin-Host-Spec.md))
- [ ] **Line Endings:** Are all newly created text fixtures and JSON files configured with LF endings (enforced by `.gitattributes`)?
- [ ] **Platform Isolation:** Is platform-specific Rust code compile-gated with `#[cfg(target_os = "...")]` behind a platform-neutral abstraction?
- [ ] **Accelerators & Keys:** Are primary keyboard shortcuts mapped to `Command` on macOS and `Ctrl` on Windows/Linux?
- [ ] **Verification:** Does `pnpm verify` (Rust tests, frontend build + bundle leak check, dev harness self-test, and native desktop UI test) pass cleanly?

---

## 5. Distribution, Packaging & Installers (Zero-Cost / Certificate-Free)

Encore builds native standalone packages and installers without requiring paid commercial certificates (\$0 setup):

### 5.1 Packaging Commands (`just bundle`)

`just bundle` (or `pnpm bundle`) forwards all flags directly to Tauri CLI:

| Target | Command | Output Artifact |
| :--- | :--- | :--- |
| **Current host OS (default)** | `just bundle` | `.dmg` + `.app` (macOS), NSIS `.exe` (Windows), `.AppImage` + `.deb` (Linux) |
| **macOS `.dmg` installer** | `just bundle -b dmg` | `target/release/bundle/dmg/Encore_0.1.0_*.dmg` |
| **macOS `.app` bundle** | `just bundle -b app` | `target/release/bundle/macos/Encore.app` |
| **macOS Universal (Fat) binary** | `just bundle -t universal-apple-darwin` | Universal binary (arm64 + x86_64, requires both rustup targets) |
| **Linux portable AppImage** | `just bundle -b appimage` | `target/release/bundle/appimage/Encore_0.1.0_*.AppImage` |
| **Linux Debian package** | `just bundle -b deb` | `target/release/bundle/deb/encore_0.1.0_*_amd64.deb` |
| **Linux RPM package** | `just bundle -b rpm` | `target/release/bundle/rpm/encore-0.1.0-1.*.rpm` |
| **Linux Flatpak bundle** | `pnpm flatpak` | `Encore.flatpak` (via `flatpak-builder` and `build-bundle`) |
| **Linux Arch package** | `makepkg -d` in `packaging/arch/` | `packaging/arch/encore-bin-0.1.0-1-x86_64.pkg.tar.zst` |
| **Linux Portable Tarball** | `tar -czf Encore-*-linux-x64.tar.gz encore/` | `Encore_0.1.0_linux_x64.tar.gz` |
| **Windows NSIS installer** | `just bundle -b nsis` | `target/release/bundle/nsis/Encore_0.1.0_*_setup.exe` |

### 5.2 Zero-Cost Distribution Guidelines

- **macOS (Ad-Hoc Signed):**
  - Configured with `signingIdentity: "-"` in `tauri.conf.json` and `Entitlements.plist`.
  - Enables local execution and microphone permission prompts (`NSMicrophoneUsageDescription`).
  - Downloaded web binaries trigger Gatekeeper's quarantine dialog. Users clear quarantine with:
    ```bash
    xattr -cr /Applications/Encore.app
    ```
    or Right-click $\rightarrow$ Open on first launch.
  - Distributing via a free community **Homebrew Cask** automatically manages quarantine for users.
- **Windows (NSIS Installer):**
  - Free standalone NSIS installer bundles the Visual C++ runtime and uses the online WebView2 bootstrapper.
  - Initial downloads show Windows SmartScreen (*"More info"* $\rightarrow$ *"Run anyway"*).
  - Can be submitted to Microsoft's official free package manager **Winget** (`microsoft/winget-pkgs`).
- **Linux & SteamOS (AppImage, Flatpak & DEB):**
  - Portable AppImage runs anywhere (`chmod +x Encore_*.AppImage`) without needing root or modifying SteamOS's read-only system partition.
  - On Steam Deck, users can add the AppImage as a Non-Steam Game to launch in Game Mode.
  - Flatpak bundle (`Encore.flatpak`) runs sandboxed across all Linux distributions with portal permissions configured in `packaging/flatpak/de.lagmoellertim.encore.yml`.

### 5.3 Automated GitHub Actions CI/CD Pipeline (`.github/workflows/artifacts.yml`)

The repository includes a GitHub Action workflow (`.github/workflows/artifacts.yml`) that builds and packages all tier-1 platform artifacts in parallel:

1. **`build-macos` (macOS Runner):**
   - Builds DMG for Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`).
   - Produces `Encore-macOS-dmg` artifact.
2. **`build-windows` (Windows Runner):**
   - Builds standalone NSIS installer executable.
   - Produces `Encore-Windows-exe` artifact (`Encore_0.1.0_x64-setup.exe`).
3. **`build-linux` (Ubuntu 22.04 Runner):**
   - Installs WebKitGTK 4.1, ALSA, udev, Flatpak, and `flatpak-builder`.
   - Compiles the Rust backend and React frontend once.
   - Packages all six Linux formats: portable AppImage, Flatpak bundle, Debian package (`.deb`), Fedora/openSUSE RPM (`.rpm`), Arch Linux package (`.pkg.tar.zst`), and standalone tarball (`.tar.gz`).
   - Produces `Encore-Linux-AppImage`, `Encore-Linux-Flatpak`, `Encore-Linux-deb`, `Encore-Linux-rpm`, `Encore-Linux-pacman`, and `Encore-Linux-tar-gz` artifacts.
4. **`release` (Publishing):**
   - Triggered on version tags (`v*`) or manual `workflow_dispatch` with `create_release: true`.
   - Collects all `.dmg`, `.exe`, `.AppImage`, `.flatpak`, `.deb`, `.rpm`, `.pkg.tar.zst`, and `.tar.gz` bundles and attaches them to the GitHub Release.


