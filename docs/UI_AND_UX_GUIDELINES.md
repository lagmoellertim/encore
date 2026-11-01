# AuraKaraoke — UI & UX Guidelines 🎨🎮

This document defines the complete user experience (UX), interaction architecture, performance standards, animation rules, and visual style for AuraKaraoke. It is the single source of truth for all frontend, audio, and menu engineering.

---

## 1. Core UX Pillars: Always Snappy, Never Block

AuraKaraoke is a living-room entertainment product. Sluggish menus, UI stutter, or input delay completely destroy the party atmosphere. The application must feel as responsive, snappy, and rock-solid as a native console game.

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
  - Library scanning, community downloads, AI stem separation, and audio device initialization must run asynchronously in background tasks or threads.
  - A background operation must **never lock the UI or delay user navigation**.
- **The 16ms Input Budget**:
  - Every button press, D-pad tap, or keyboard keystroke must produce visual and audio feedback within a single frame ($< 16\text{ms}$).
  - No operation triggered by navigation may perform heavy synchronous work before moving the visual cursor.

### 2. The Anti-Blur & GPU Performance Rule (WebKit / Tauri Optimization)
- **Zero Heavy Full-Screen Blurs**:
  - Never use CSS `filter: blur(...)` $> 20\text{px}$ on full-screen or large elements (e.g. `blur-[140px]`). In WebKit (macOS Safari / Tauri webview), multi-layer large Gaussian blurs exhaust GPU fill rate and drop rendering from 120 FPS to 15 FPS.
  - Atmosphere backgrounds must be constructed from native CSS linear and radial gradients (`radial-gradient(circle at ...)`), which compile into zero-overhead GPU shaders with zero blur convolution passes.
- **Zero Per-Card Backdrop Blurs in Lists**:
  - Never use `backdrop-filter: blur(...)` (`backdrop-blur-xl`) on repeating items (cards, rows) in the carousel. Rendering 40+ simultaneous backdrop blurs freezes the WebKit compositor. Use solid or semi-translucent colors (`bg-[#130E40]`) instead.
- **Component-Level Memoization (`React.memo`)**:
  - All song cards must be wrapped in `React.memo`. Moving the selection cursor must re-render at most **2 components** (the departing card and the arriving card), never the entire 50-song carousel.
  - Focus state changes must remain localized to the stage and must not trigger full-tree re-renders in `App.tsx`.

### 3. Hardware-Accelerated Carousel Track (No `scrollIntoView`)
- **Prohibition of Browser Smooth Scroll**:
  - Never use `element.scrollIntoView({ behavior: 'smooth' })` in game menus. Browser-managed smooth scrolling queues conflicting animations during rapid button taps, triggering layout thrashing and input lag.
- **Hardware-Accelerated Translation (`translate3d`)**:
  - The carousel track must be shifted via CSS GPU transforms:
    `transform: translate3d(-${offset}px, 0, 0); transition: transform 220ms cubic-bezier(0.16, 1, 0.3, 1); will-change: transform;`
- **Full-Bleed Stage Breathing Room**:
  - Carousel items must span across the full width of the screen with balanced left and right margins.
  - Clamping rule: Columns 0 and 1 remain anchored at `offset = 0` so initial songs are never clipped.

---

## 2. Design Principles: Essence Over Copying

### The Anti-Slop Rule: Never Cargo-Cult Franchise Artifacts
Do not mindlessly copy specific design elements from reference games that make no functional sense in AuraKaraoke:
1. **No Fake Game Mode Labels**:
   - Reference rhythm games display titles like "CLASSIC" because they have multiple franchise game modes (Feat, Mixtape, Party). AuraKaraoke is a pure, focused singing game. Never label the screen "CLASSIC". Use our authentic brand identity `AURAKARAOKE` or keep the header clean.
2. **No Redundant Left Docks or Right Teasers**:
   - Do not waste horizontal screen real estate with floating left docks ("PLAYLISTS", "FOR YOU", "SEARCH") or clipped right-side teasers ("TO ...").
   - Sub-filters and playlists live cleanly in the **Tier 2 top navigation**, where players can seamlessly cycle through them using shoulder buttons (<kbd>L2/R2</kbd> or <kbd>1/2</kbd>).
   - The main stage belongs entirely to the song cards, giving them maximum horizontal breathing room.
3. **Clean Search Integration**:
   - Search is accessible via controller shortcut <kbd>Y</kbd>, keyboard <kbd>/</kbd>, or a discreet header search pill — not a giant floating dock widget.

### The Arrow-Only Navigation Rule (100% Directional Reachability)
In living-room entertainment and console gaming, players may only have a 4-way D-pad, analog stick, or keyboard arrow keys. Every interactive element must be reachable without requiring special shoulder buttons or hotkeys:
1. **Universal Directional Traversal**:
   - Every single interactive control (primary sort tabs, sub-playlist pills, Search button, Settings button, song cards, steppers, and confirmation CTAs) **MUST be reachable using ONLY directional inputs (`Up`, `Down`, `Left`, `Right`) + `Confirm` (<kbd>Enter</kbd> / <kbd>A</kbd>) + `Cancel` (<kbd>Esc</kbd> / <kbd>B</kbd>)**.
   - No feature or control may be an inaccessible "island" reachable only through a dedicated hotkey.
2. **Shortcuts as Accelerators, Never Exclusive Gates**:
   - Shoulder buttons and shortcuts (<kbd>Q/E</kbd>, <kbd>1/2</kbd>, <kbd>F1</kbd>, <kbd>/</kbd>, <kbd>R</kbd>) exist as rapid accelerators for experienced players.
   - However, a player navigating with only arrow keys must be able to explore the full UI with zero friction.
3. **Seamless Vertical Zone Traversal on Main Stage**:
   - **Carousel (Row 0) $\to$ Sub-Filters (Tier 2)**: Pressing <kbd>↑</kbd> on Row 0 of the Song Carousel moves focus smoothly up into the Sub-Filter tier.
   - **Sub-Filters (Tier 2) $\to$ Primary Sorts (Tier 1)**: Pressing <kbd>↑</kbd> on Sub-Filters moves focus up into Primary Sort tabs, Search, and Settings.
   - **Stepping Downwards**: Pressing <kbd>↓</kbd> steps smoothly back down (Tier 1 $\to$ Tier 2 $\to$ Carousel).
   - **Lateral Stepping**: Pressing <kbd>→</kbd> / <kbd>←</kbd> within Tier 1 or Tier 2 cycles across all buttons in that tier.
   - **Confirm / Apply**: Pressing <kbd>Enter</kbd> / <kbd>A</kbd> applies the selected filter/sort or launches the modal, then returns focus to the carousel.
   - **Cancel / Escape**: Pressing <kbd>Esc</kbd> / <kbd>B</kbd> returns focus directly to the song carousel.
4. **Radiant Focus Confirmation**:
   - Any focused header tab or action button must display a distinctive, radiant focus outline (`ring-2 ring-cyan-400 bg-white/25 text-white scale-105 shadow-[0_0_15px_rgba(34,211,238,0.5)]`), giving unmistakable visibility from across the room.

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

### 1. Atmosphere & Spatial Breathing Room
- **Background**: Silky Royal Indigo to deep Ultramarine radial canvas (`#06051A` edge to `#1E176E` center) with clean contrast and zero muddy blur artifacts.
- **Negative Space**: Generous vertical and horizontal margins. Full-bleed 2-row horizontal layout across the entire viewport width.

### 2. Card Silhouette & Focus Hierarchy
- **Unselected Cards**:
  - Pure visual artwork with smooth rounded corners (`rounded-[20px]`).
  - No clunky outer box or thick dark border around unselected items.
  - Clean typography placed directly beneath the artwork: subtle artist name (`text-xs text-indigo-200/60 font-medium`) and crisp track title (`text-sm font-bold text-white`).
  - **Zero Ugly Badges**: Strictly forbid camera icons (`<Video />`) on song cards. Only subtle, optional micro-indicators for Duet battles.
- **Selected Card**:
  - Unified glowing card container elevated with smooth scale lift ($1.08\times$).
  - **Anti-Rainbow Rule**: Strictly forbid multi-hue pastel/neon rainbow gradients (e.g. pink, green, yellow mixes). Focus outlines must use a pristine **Luminous Ice & Electric Cyan** rim light (`bg-gradient-to-b from-white via-cyan-300 to-cyan-500/90`) with soft electric cyan aura glow (`shadow-[0_0_25px_rgba(34,211,238,0.4)]`).
  - Deep indigo inner container (`bg-gradient-to-b from-[#18124C] to-[#0E0A2D]`) holding the bright cover art and confident typography:
    - Line 1: `text-xs text-white/70 font-semibold truncate`
    - Line 2: `text-base text-white font-black italic tracking-tight truncate`

### 3. Strict Zero-Emoji Rule
- **Absolute Prohibition**: Never use Unicode emojis anywhere in the application. Emojis cheapen game feel and render unpredictably across OS platforms.
- **Standard Vector Iconography**: All icons must use coherent, standardized Lucide React vector icons with unified stroke weight (`1.75px` to `2.0px`) and semantic color tinting.

---

## 4. Screen Specifications

### Screen 1: Song Selection Stage (`SongSelectionStage.tsx`)
- **Stage Layout**: Full-width 2-row horizontal GPU-translated carousel with generous breathing room. Grouped dynamically with horizontal section headers above each group.
- **Horizontal Group Title & Keyboard Fast-Skip Standard**:
  - **Horizontal Position**: Group titles are rendered horizontally directly above each group of 2-row song cards, left-aligned with the group's first column.
  - **Keyboard / Controller Fast Skipping (`group_headers` tier)**:
    - Pressing <kbd>↑</kbd> on Row 0 of any song group leaps focus up into its horizontal group title pill.
    - Pressing <kbd>←</kbd> / <kbd>→</kbd> while focused on a group header **fast-skips directly across entire groups** (letters `A` $\leftrightarrow$ `B` $\leftrightarrow$ `C`, artists, years, genres).
    - As you skip through groups, the carousel smoothly glides to that group's start position, and the first song immediately activates with instant audio preview.
    - Pressing <kbd>↓</kbd> or <kbd>Enter</kbd> drops focus directly into Row 0 of the selected group.
    - Pressing <kbd>↑</kbd> moves focus up into Tier 2 (Sub-Filters).
  - **Visual Design**:
    - Unfocused: Sleek translucent pill (`bg-white/[0.06] hover:bg-white/15 text-white/70 border border-white/10 px-3.5 py-1.5 rounded-full`) with category icon (`Mic`, `Calendar`, `Disc`) and track count badge.
    - Focused: Radiant focus ring (`ring-2 ring-cyan-400 bg-white/25 text-white scale-105 shadow-[0_0_18px_rgba(34,211,238,0.6)]`).
  - **`RECOMMENDED`**: Continuous stream with zero dividers. Sub-filters drop directly into the carousel.
- **Smooth 2D Group Navigation & Mouse Slider Controls**:
  - `Left` / `Right` steps across columns within the same group, and smoothly leaps across group boundaries into adjacent groups.
  - `Up` / `Down` toggles between Row 0 and Row 1 without horizontal drift.
  - **Zero-Jitter Mouse Invariant**: Mouse hover (`onMouseEnter`) must **never** shift or scroll the carousel position. Shifting on hover causes the card underneath the cursor to change, triggering an infinite recursive jitter loop. Hover solely activates visual card focus and audio preview without moving the stage.
  - **Smooth Mouse Wheel & Trackpad Scrolling**: Supports vertical/horizontal wheel and trackpad swipe gestures to scroll horizontally with 1:1 direct responsiveness.
  - **Direct Mouse Drag-to-Slide**: Click and drag horizontally across the stage to fluidly scrub the music grid. On release, dragging suppresses click triggers to prevent accidental song selection.
  - **Interactive Scrub Track (Slider)**: Sleek glowing cyan/indigo progress slider bar below the 2-row cards allows clicking or dragging to scrub across the entire song library in seconds.
  - Focused cards calculate precise pixel translation on the GPU (`translate3d`), keeping active songs and their section header comfortably visible.
- **Top Header**:
  - Brand Mark: `AURAKARAOKE` in clean tracking-wider uppercase with subtle microphone emblem.
  - Tier 1 Primary Sorts (<kbd>L1/R1</kbd> or <kbd>Q/E</kbd>): `RECOMMENDED`, `TITLE`, `ARTIST`, `YEAR`, `GENRE`.
  - Tier 2 Sub-Playlists (<kbd>L2/R2</kbd> or <kbd>1/2</kbd>): `For you`, `To begin`, `Timeless`, `Local Top`, `Duet Battles`, `All songs`.
  - Right Utility: Quick Search (<kbd>/</kbd>) and System Settings (<kbd>F1</kbd>). No unneeded player profile bubbles on the library stage.
- **Ergonomics & Keyboard / Hotkey Standard**:
  - **Zero Modifier Hijacking**: Never call `preventDefault()` or intercept keystrokes when `metaKey` (Cmd), `ctrlKey`, or `altKey` are pressed. Standard OS shortcuts (Cmd+Q, Ctrl+Q, Cmd+W, etc.) must always pass unhindered.
  - **Strict Handler-Gated Consumption**: Only call `preventDefault()` if the specific handler is registered and actively consuming the event. Unregistered keys must not be swallowed.
  - `Left` / `Right` / `A` / `D`: Steps through columns with zero-latency audio feedback.
  - `Up` / `Down` / `W` / `S`: Steps between Row 0 and Row 1 without horizontal jitter.
  - `LB` / `RB` (<kbd>Q</kbd>/<kbd>E</kbd>): Cycles primary sorts.
  - `LT` / `RT` (<kbd>1</kbd>/<kbd>2</kbd>): Cycles sub-playlists.
  - `Y` (<kbd>/</kbd> or <kbd>F</kbd>): Opens on-screen search and D-Pad A-Z alphabet scrubber.
  - `X` (<kbd>R</kbd>): Surprise Me / Shuffle.
  - `B` (<kbd>Esc</kbd>): Contextual Back / Cancel / Reset filter.
  - `Start` (<kbd>F1</kbd>): System Settings deck.
  - `A` (<kbd>Enter</kbd> / <kbd>Space</kbd>): Transitions into Theatrical Singer Ready Room.

### Screen 2: Theatrical Singer Ready Room (`ReadyLobbyScreen.tsx`)
- Full-screen takeover with dedicated theatrical header and floating controller HUD.
- Pre-show setup with real-time VU level meters and pitch detection inside Singer 1 (Cyan) and Singer 2 (Pink) matchup cards.
- Custom console steppers for Player Profile, Microphone, Key Transpose, and Pitch Accuracy (Zero native `<select>` dropdowns).
- 100% controller and keyboard 2D navigable (Up/Down across options, Left/Right adjusts value).
- Glowing `START PERFORMANCE (A / ENTER)` CTA.

### Screen 3: System Control Center (`ConsoleSettingsDeck.tsx`)
- 10-foot TV settings menu with left navigation rail and right interactive deck.
- Multi-mic soundcheck, studio Vocal FX presets, speaker monitor volume, room delay calibration, and AV latency steppers.

---

## 5. Engineering Compliance Checklist

Before submitting any code changes to AuraKaraoke menus:
- [ ] **No Fake Mode Labels**: No "CLASSIC" or franchise mode gimmicks.
- [ ] **No Redundant Docks or Teasers**: No space-wasting left side dock or clipped right teaser. Full-width carousel.
- [ ] **Zero Native Input Elements**: Custom console steppers for all selectors.
- [ ] **Zero Heavy Full-Screen Blurs**: Background uses native CSS radial/linear gradients without high-radius `filter: blur(...)`.
- [ ] **Zero Per-Card Backdrop Blurs**: No `backdrop-filter: blur(...)` in repeating list elements.
- [ ] **Hardware-Accelerated Carousel (`translate3d`)**: Carousel movement uses CSS `translate3d` transforms; no `scrollIntoView`.
- [ ] **React.memo Applied**: All card items are memoized; selection changes re-render at most 2 items.
- [ ] **No Video Badges**: No redundant camera icons plastered over song covers.
- [ ] **100% Gamepad & Keyboard Operable**: Fully navigable with Gamepad or Keyboard alone.
- [ ] **Zero Emojis**: All icons are imported from `lucide-react`.
- [ ] **Verified Build**: `npm --prefix apps/desktop run build` compiles with 0 TypeScript errors.
- [ ] **Verified Tests**: `cargo test --workspace` passes 100%.
