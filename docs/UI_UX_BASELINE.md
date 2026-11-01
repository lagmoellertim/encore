# AuraKaraoke — Universal UI & UX Baseline 🎨🎮

This document defines the **universal** user experience (UX), interaction architecture, performance standards, animation rules, and visual style for AuraKaraoke.

These principles apply universally across **every screen, modal, deck, and component** in the application. For screen-specific layouts, focus hierarchies, and state machines, consult the respective documents in [`docs/screens/`](./screens/).

---

## 1. Core UX Pillars: Always Snappy, Never Block

AuraKaraoke is a living-room entertainment product. Sluggish menus, UI stutter, or input delay destroy the party atmosphere. The application must feel as responsive, snappy, and rock-solid as a native console game.

```mermaid
graph LR
    A[User Input: Gamepad / Key] -->|Instant Feedback < 16ms| B[Sound & Focus State]
    B -->|GPU Accelerated translate3d| C[Compositor Transform 60/120 FPS]
    D[Disk I/O / Stems / Images] -->|Background Asset Streaming| E[Zero Main-Thread Blocking]
    F[React Memoization] -->|Re-render <= 2 items| G[Zero Full-Tree Re-render]
```

### 1. The Zero-Blocking Rule (NON-NEGOTIABLE)
- **No Synchronous IPC Disk Reads on UI Thread**:
  - Never read media files from disk and serialize them into giant base64 strings over IPC (e.g. `get_media_base64`).
  - Always use native background asset streaming (`convertFileSrc` to `asset://localhost/...`) paired with synchronous in-memory URL caches (`getMediaUrlSync`).
  - Images, videos, and audio must decode asynchronously off the main thread.
- **Asynchronous Background Operations**:
  - Library scanning, community downloads, AI stem separation, and audio device initialization must run asynchronously in background tasks or worker threads.
  - A background operation must **never lock the UI or delay user navigation**.
- **The 16ms Input Budget**:
  - Every button press, D-pad tap, or keyboard keystroke must produce visual and audio feedback within a single frame ($< 16\text{ms}$).
  - No operation triggered by navigation may perform heavy synchronous work before moving the visual cursor.

### 2. The Anti-Blur & GPU Performance Rule (WebKit / Tauri Optimization)
- **Zero Heavy Full-Screen Blurs**:
  - Never use CSS `filter: blur(...)` $> 20\text{px}$ on full-screen or large elements (e.g. `blur-[140px]`). In WebKit (macOS Safari / Tauri webview), multi-layer large Gaussian blurs exhaust GPU fill rate and drop rendering from 120 FPS to 15 FPS.
  - Atmosphere backgrounds must be constructed from native CSS linear and radial gradients (`radial-gradient(circle at ...)`), which compile into zero-overhead GPU shaders with zero blur convolution passes.
- **Zero Per-Card Backdrop Blurs in Lists**:
  - Never use `backdrop-filter: blur(...)` (`backdrop-blur-xl`) on repeating items (cards, rows) in lists or carousels. Rendering 40+ simultaneous backdrop blurs freezes the WebKit compositor. Use solid or semi-translucent colors (`bg-[#130E40]`) instead.
- **Component-Level Memoization (`React.memo`)**:
  - All repeating items (song cards, list rows) must be wrapped in `React.memo`. Moving the selection cursor must re-render at most **2 components** (the departing item and the arriving item), never the entire list.
  - Focus state changes must remain localized and must not trigger full-tree re-renders in `App.tsx`.

### 3. Hardware-Accelerated Layout Transforms (No `scrollIntoView`)
- **Prohibition of Browser Smooth Scroll**:
  - Never use `element.scrollIntoView({ behavior: 'smooth' })` in game menus. Browser-managed smooth scrolling queues conflicting animations during rapid button taps, triggering layout thrashing and input lag.
- **Hardware-Accelerated Translation (`translate3d`)**:
  - Carousel and list tracks must be shifted via CSS GPU transforms:
    `transform: translate3d(-${offset}px, 0, 0); transition: transform 220ms cubic-bezier(0.16, 1, 0.3, 1); will-change: transform;`

---

## 2. Interaction Standards: 100% Directional Reachability

In living-room entertainment and console gaming, players may only have a 4-way D-pad, analog stick, or keyboard arrow keys. Every interactive element must be reachable without requiring special shoulder buttons or hotkeys.

### 1. Universal Directional Traversal
- Every single interactive control (primary sort tabs, sub-playlist pills, Search button, Settings button, cards, steppers, and confirmation CTAs) **MUST be reachable using ONLY directional inputs (`Up`, `Down`, `Left`, `Right`) + `Confirm` (<kbd>Enter</kbd> / <kbd>A</kbd>) + `Cancel` (<kbd>Esc</kbd> / <kbd>B</kbd>)**.
- No feature or control may be an inaccessible "island" reachable only through a dedicated hotkey.

### 2. Shortcuts as Accelerators, Never Exclusive Gates
- Shoulder buttons and shortcuts (<kbd>Q/E</kbd>, <kbd>1/2</kbd>, <kbd>F1</kbd>, <kbd>/</kbd>, <kbd>R</kbd>) exist as rapid accelerators for experienced players.
- A player navigating with only arrow keys or a basic D-pad must be able to explore the full UI with zero friction.

### 3. Radiant Focus Confirmation
- Any focused control, header tab, or action button must display a distinctive, radiant focus outline:
  `ring-2 ring-cyan-400 bg-white/25 text-white scale-105 shadow-[0_0_15px_rgba(34,211,238,0.5)]`
- Focus visibility must be unmistakable from a 10-foot TV viewing distance.

### 4. Input Handling & Modifier Safety
- **Zero Modifier Hijacking**: Never call `preventDefault()` or intercept keystrokes when `metaKey` (Cmd), `ctrlKey`, or `altKey` are pressed. Standard OS shortcuts (Cmd+Q, Ctrl+Q, Cmd+W, etc.) must always pass unhindered.
- **Strict Handler-Gated Consumption**: Only call `preventDefault()` if the specific handler is registered and actively consuming the event. Unregistered keys must not be swallowed.

---

## 3. Visual Design System: Royal Indigo Living Room Stage

```
+-------------------------------------------------------------------------+
| Stage Canvas: Royal Indigo to Deep Cobalt Radial Aura                   |
| #06051A (Deep Navy Edge) -> #140E52 (Royal Indigo) -> #1E176E (Stage Glow) |
+-------------------------------------------------------------------------+
| Focused Luminous Rim Light (Anti-Rainbow Rule):                         |
| Pure White (#FFFFFF) -> Electric Cyan (#67E8F9) -> Cyan 500 (#06B6D4)   |
+-------------------------------------------------------------------------+
```

### 1. Palette & Atmosphere
- **Canvas Edge**: `#06051A` (Deep Obsidian Navy)
- **Canvas Body**: `#140E52` (Royal Indigo)
- **Canvas Highlight**: `#1E176E` (Cobalt Stage Glow)
- **Focused Highlight Accent**: `#67E8F9` (Electric Cyan) with `#06B6D4` (Cyan 500)
- **Player 2 / Secondary Accent**: `#EC4899` (Electric Pink / Neon Magenta)
- **Player 3 Accent**: `#8B5CF6` (Vivid Purple)
- **Player 4 Accent**: `#F59E0B` (Amber Gold)

### 2. Anti-Rainbow Rule
- Strictly forbid multi-hue pastel/neon rainbow gradients (e.g. pink, green, yellow mixes) on borders and focus states.
- Focus outlines must use the pristine **Luminous Ice & Electric Cyan** rim light (`bg-gradient-to-b from-white via-cyan-300 to-cyan-500/90`) with soft electric cyan aura glow (`shadow-[0_0_25px_rgba(34,211,238,0.4)]`).

### 3. Strict Zero-Emoji Rule
- **Absolute Prohibition**: Never use Unicode emojis anywhere in the application. Emojis cheapen game feel and render unpredictably across OS platforms.
- **Standard Vector Iconography**: All icons must use coherent, standardized Lucide React vector icons with unified stroke weight (`1.75px` to `2.0px`) and semantic color tinting.

### 4. Custom Console Controls Over Native Browser Widgets
- Never use unstyled native browser controls (native `<select>` dropdowns, standard scrollbars, default radio buttons).
- Use tactile console steppers (`< Left / Right >`), custom slider tracks, and radiant toggle pills suitable for 10-foot viewing.

---

## 4. Screen Specification Map

Specific layouts, state transitions, and hotkeys for each screen are documented in:
* **[Song Browser & Carousel](screens/song_browser.md)**: 2-tier navigation, horizontal grouping, GPU carousel track, audio preview.
* **[Gameplay Highway](screens/gameplay_highway.md)**: 60 FPS Retina canvas, pitch needle, scoring rules, telemetry HUD (<kbd>D</kbd>), voice debug (<kbd>F9</kbd>).
* **[Theatrical Ready Lobby](screens/ready_lobby.md)**: Pre-game setup, singer matchup, VU level meters, console steppers.
* **[Results Screen](screens/results_screen.md)**: Post-match score breakdown, pitch accuracy rating, confetti celebration.
* **[Settings Console Deck](screens/settings_console.md)**: Audio device selection, input/output latency calibration, vocal FX, echo cancellation.
* **[Modals & Overlays](screens/modals_and_overlays.md)**: AI stem sync modal, USDB downloader, quick-jump overlay.

---

## 5. Full-App UI Verification Standard (NON-NEGOTIABLE)

Whenever modifying frontend UI code (`apps/desktop`):
1. **Always Test the Full Application**: Never test only an isolated browser mock. The test must validate the actual Tauri application environment with backend IPC and hardware systems active.
2. **DevTools Available for Inspection**: The Tauri app runs with native DevTools enabled (`open_devtools()`) to inspect DOM, styles, and console events.
3. **Playwright & Native MCP Automation**: Drive and verify the UI using WebDriver (`./scripts/test-tauri-ui.sh`) or native MCP (`tools.aurakaraoke.*` in OpenCode):
   - Drive keyboard/directional navigation across screens (<kbd>Arrow</kbd>, <kbd>Enter</kbd>, <kbd>Esc</kbd>, <kbd>Q/E</kbd>, <kbd>F1</kbd>).
   - Capture live 1080p Retina screenshots via `aurakaraoke_take_screenshot` to verify visual layout.
   - Assert **0 unhandled JavaScript exceptions or console errors**.
   - Assert 16ms input responsiveness without layout stalls.
4. **Mandatory Check Before Commit**: Every UI changeset must pass `./scripts/test-tauri-ui.sh` or native MCP verification before it can be committed.
