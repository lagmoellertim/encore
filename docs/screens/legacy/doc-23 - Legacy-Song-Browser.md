---
id: doc-23
title: Legacy Song Browser
type: other
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - legacy
---
# Screen Spec: Song Browser & Carousel 🎵🕹️

The Song Browser (`SongSelectionStage.tsx`) is the primary menu where players explore their music library, filter playlists, preview audio, and select songs.

---

## 1. Visual Layout & Structure

* **Top Game Bar (`TopGameBar.tsx`)**:
  * Brand mark: `AURAKARAOKE` in clean tracking-wider uppercase with microphone emblem.
  * **Tier 1 (Primary Sorts)**: `RECOMMENDED`, `TITLE`, `ARTIST`, `YEAR`, `GENRE`.
  * **Tier 2 (Sub-Playlists)**: `For you`, `To begin`, `Timeless`, `Local Top`, `Duet Battles`, `All songs`.
  * **Right Utility**: Quick Search (`/`) and System Settings (`F1`).
* **Carousel Stage**:
  * Full-width 2-row horizontal GPU-translated carousel with generous breathing room.
  * Grouped dynamically with horizontal section headers above each group (A-Z letters, artists, years, or genres).
  * Smooth translation via `transform: translate3d(-${offset}px, 0, 0)` with cubic-bezier easing.
* **Scrub Slider**:
  * Interactive glowing progress slider bar below the 2-row cards allowing click-or-drag scrubbing across the library.
* **Bottom Controller Bar (`ControllerHintBar.tsx`)**:
  * Displays active key and gamepad shortcuts for the current context.

---

## 2. Navigation & Focus Hierarchy

The Song Browser implements seamless **4-zone vertical traversal**:

```
[ Tier 1: Primary Sorts, Search, Settings ]
                   ↑  ↓
[ Tier 2: Sub-Filter Playlists ]
                   ↑  ↓
[ Group Headers: A, B, C, ... (Fast-Skip) ]
                   ↑  ↓
[ Carousel Track: 2-Row Song Grid ]
```

### 1. Vertical Traversal Rules
* **Row 0 $\to$ Group Header**: Pressing <kbd>↑</kbd> on Row 0 leaps focus up into the group's title pill.
* **Group Header $\to$ Tier 2**: Pressing <kbd>↑</kbd> on a group header leaps focus up into the active Sub-Filter pill.
* **Tier 2 $\to$ Tier 1**: Pressing <kbd>↑</kbd> on Tier 2 moves focus up into Tier 1 (Primary Sorts, Search, Settings).
* **Stepping Downward**: Pressing <kbd>↓</kbd> steps down smoothly (Tier 1 $\to$ Tier 2 $\to$ Group Header $\to$ Carousel Row 0 $\to$ Row 1).
* **Cancel / Escape**: Pressing <kbd>Esc</kbd> / <kbd>B</kbd> returns focus directly to the song carousel from any upper tier.

### 2. Fast-Skip on Group Headers
* When focused on a group header pill, pressing <kbd>←</kbd> / <kbd>→</kbd> fast-skips across entire song groups (e.g. from `A` directly to `B` or `C`).
* The carousel glides to the group's starting column, and the first song immediately activates with instant audio preview.

### 3. Mouse & Trackpad Invariants
* **Zero-Jitter Hover Invariant**: Mouse hover (`onMouseEnter`) must **never** shift or scroll the carousel position. Hover solely activates visual card focus and audio preview without moving the stage.
* **Smooth Mouse Wheel**: Vertical and horizontal wheel/trackpad swipe scrolls horizontally with 1:1 direct responsiveness.
* **Click-and-Drag**: Click and drag horizontally across the stage to fluidly scrub the music grid. On release, dragging suppresses click triggers to prevent accidental song selection.

---

## 3. Card Visual State

* **Unselected Cards**:
  * Smooth rounded corners (`rounded-[20px]`).
  * No heavy outer box or border around unselected items.
  * Clean typography placed directly beneath artwork: artist name (`text-xs text-indigo-200/60 font-medium`) and title (`text-sm font-bold text-white`).
* **Selected Card**:
  * Elevated with smooth scale lift ($1.08\times$).
  * Luminous Ice & Electric Cyan rim light (`bg-gradient-to-b from-white via-cyan-300 to-cyan-500/90`) with soft electric cyan aura glow (`shadow-[0_0_25px_rgba(34,211,238,0.4)]`).
  * Deep indigo inner container (`bg-gradient-to-b from-[#18124C] to-[#0E0A2D]`).

---

## 4. Hotkeys & Gamepad Mappings

| Control | Gamepad | Keyboard | Function |
| :--- | :--- | :--- | :--- |
| **Step Item** | D-Pad / Stick | <kbd>←</kbd> / <kbd>→</kbd> / <kbd>↑</kbd> / <kbd>↓</kbd> | Move cursor across 2D grid & tiers |
| **Select Song** | <kbd>A</kbd> | <kbd>Enter</kbd> / <kbd>Space</kbd> | Open Theatrical Ready Room |
| **Back / Cancel** | <kbd>B</kbd> | <kbd>Esc</kbd> | Dismiss search / return focus to carousel |
| **Cycle Sort** | <kbd>LB</kbd> / <kbd>RB</kbd> | <kbd>Q</kbd> / <kbd>E</kbd> | Cycle Tier 1 Primary Sorts |
| **Cycle Filter** | <kbd>LT</kbd> / <kbd>RT</kbd> | <kbd>1</kbd> / <kbd>2</kbd> | Cycle Tier 2 Sub-Playlists |
| **Search** | <kbd>Y</kbd> | <kbd>/</kbd> or <kbd>F</kbd> | Open Search & A-Z Quick Scrubber |
| **Shuffle** | <kbd>X</kbd> | <kbd>R</kbd> | Surprise Me / Random Song |
| **Settings** | <kbd>Start</kbd> | <kbd>F1</kbd> | Open System Settings Console |
