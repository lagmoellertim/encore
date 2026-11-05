---
id: doc-19
title: Legacy Modals and Overlays
type: other
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - legacy
---
# Screen Spec: Modals & Overlays 🪟✨

Modals and overlays provide non-disruptive, focused workflows that appear over the Song Browser without losing navigation context.

---

## 1. Quick-Jump & Search Overlay (`QuickJumpOverlay.tsx`)

* **Purpose**: Fast-scroll through thousands of songs using an on-screen A-Z alphabet grid or keyboard text search.
* **Layout**:
  * Backdrop dim (`bg-black/60`).
  * Text search input with instant fuzzy filtering.
  * Direct alphabet scrubber row (`#`, `A`, `B`, `C` ... `Z`).
* **Navigation**:
  * Typing text instantly filters the visible song list.
  * <kbd>↑</kbd> / <kbd>↓</kbd> / <kbd>←</kbd> / <kbd>→</kbd> navigates between search input, alphabet pills, and matching songs.
  * <kbd>Enter</kbd> selects the song; <kbd>Esc</kbd> dismisses the overlay.

---

## 2. Community Plugin Downloader (`PluginDownloader.tsx` — Historical / Removed in aura-y5r.16)

*(Historical note: removed in aura-y5r.16 along with `karaoke-plugin-host` and community downloader plugins; song provider plugins will be rewritten from scratch in Phase 3 under plugin contract v2).*

* **Historical Purpose**: Browse and download community songs from providers such as UltraStar USDB via subprocess plugins.
* **Layout**:
  * Plugin selector header.
  * Search bar with search results table/cards.
  * Asynchronous download progress indicator with spinner.
* **UX Invariant**:
  * Downloads must execute asynchronously in the background via `karaoke-plugin-host`.
  * Background downloading must never freeze the UI or block audio playback.

---

## 3. AI Stem & Lyric Sync Modal (`AiSyncModal.tsx` — Historical / Removed in aura-y5r.10)

*(Historical note: removed in aura-y5r.10 along with `karaoke-ai-sync` and LRCLIB integration; UltraStar songs are parsed directly from disk).*

* **Historical Purpose**: Automatic lyric alignment and vocal stem separation using `karaoke-ai-sync` and LRCLIB.
* **Layout**:
  * Track metadata confirmation.
  * Progress steps: Lyrics lookup $\to$ Audio DSP alignment $\to$ UltraStar format generation.
  * Cancel and Save actions.
