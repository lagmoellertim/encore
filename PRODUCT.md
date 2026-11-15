# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

The interface is web technology (React in a Tauri v2 webview) shipped as a desktop app for macOS 13+, Windows 10/11 and Linux including SteamOS. It is never opened in a browser and never on a phone. WebKit, WebView2 and WebKitGTK all have to render it the same way ([Platforms](docs/engineering/doc-9%20-%20Platforms.md)).

## Users

People who host karaoke at home, and the group singing with them. The host owns a library of UltraStar-format songs and a few microphones, and runs the app on a computer connected to a TV: a Mac mini or laptop, a living-room PC, or a docked Steam Deck.

The situation is a party. Everyone reads the screen from the couch, about 3 m away. Mics are passed around, people join and leave, and whoever holds the gamepad or keyboard drives the app for the group. Usually 2 singers, often 4, sometimes more.

Corporate and similar events are a second, confirmed setting (Event mode: guests only, nothing kept afterwards).

## Product Purpose

A karaoke game: pick a song, sing it into real microphones, get scored on pitch, celebrate, pick the next one. It exists to replace dated karaoke players such as UltraStar Deluxe with something that feels like a modern game.

Success is a returning group getting from the Library to singing in a few presses, and a first-time install getting to its first song in under two minutes.

The jobs, in the product's own numbering ([UX Concept](docs/product/doc-1%20-%20UX-Concept.md)):

| Job | Where |
| --- | --- |
| Select a song | Library, Search overlay |
| Choose who sings on which mic, difficulty, key | Get Ready |
| Sing | Sing, Pause overlay |
| See how you did | Results |
| Adjust settings | Settings |
| Download new songs | Get Songs (Phase 3) |
| Get set up the first time | First Run |

## Positioning

A free, open-source replacement for UltraStar Deluxe that plays the UltraStar song libraries people already have.

What sets it apart from the players it replaces:

- **Built for the TV and the couch.** Every screen is designed at 1920×1080 for reading from 3 m and is fully usable with a gamepad alone or a keyboard alone.
- **Mics are the fixed thing, players are labels.** A mic is a physical object with a number and a colour matching the ring on it. A player is a name attached to a mic for one song. There is no "Player 1".
- **Setup is one stop that is usually skipped.** Get Ready opens pre-filled with the last singers, mics, difficulty and the key last used for that song.
- **Song sources are plugins.** The app draws all UI; a source plugin only answers questions and delivers files, so no source is special.

## Operating Context

- **Screen:** a TV at 1080p, viewed from about 3 m. The window scales the 1080p layout and never shows black bars. Controls stay inside the TV-safe area.
- **Input:** gamepad first (Xbox, PlayStation, Nintendo labels by controller; buttons by position), keyboard with the same actions, mouse as a convenience only. Button hints follow the last pad or keyboard used.
- **Hardware:** USB or wireless microphones, often several identical ones, sometimes a multi-input audio interface. Mics are identified by stable device id and input channel, never by name.
- **Content:** the user's own UltraStar song folders (notes and lyrics, audio, optional video and cover). The app reads them and never changes them.
- **Room:** loud, social, attention is split. Background work (scans, downloads, calibration) never blocks singing.
- **Sessions:** one sitting of singing, started by the first song and ended only by hand. Singers are anonymous, guests or saved profiles, and each step up is offered after singing, never before.
- **Development process:** each screen gets a spec in `docs/screens/` before it is built; tickets, phases and decisions live in beads (`bd`).

## Capabilities and Constraints

**In v1**

- Core loop: Library → Get Ready → Sing → Results.
- One game mode, Classic. A duet is Classic on a song with two parts.
- Difficulty per singer: Easy, Normal, Hard. Key per song, −6 to +6 semitones, remembered per song; target notes move with the key.
- Real-time pitch detection and scoring in Rust; all audio comes from the app's own audio engine.
- Any number of singers; layouts work for 1 to 8.
- Search matches word starts and parts of title and artist, ignores accents and case, tolerates typos. Lyrics are not searched.
- Every version of a song is its own song with its own scores and favourite.

**Rules future work must keep**

- Rust computes, decides and remembers; the frontend draws.
- Same behaviour on all three operating systems. Only platform conventions differ (Cmd vs Ctrl, the controller's own labels).
- Nothing is reachable by mouse only. Every action has exactly one pad button; no holds, combos or stick clicks.
- No fixed "Player 1 / Player 2" in code, copy or layout. Colour belongs to the mic, the name to the player, and a mic's number is shown with its colour.
- No in-app Quit: the window's close button quits. Back from the Library does nothing.
- Every screen remembers focus, scroll position and filters.
- A silent or weak singer is never shamed: no penalty messages, no word for a weak line.

**Current decisions that differ from older spec text** (bd-snq, 2026-11-08)

- No mic strip in any header.
- Mic check overlay is out for now.
- Settings opens from the Library and is not a tab. Get Songs is absent until Phase 3.

**Terminology**

Library, Get Ready, Sing, Results, Get Songs, Settings, First Run · mic, player, singer, guest, profile, session, line-up · part (of a duet), lane, shelf, golden note, key, guide vocal. Copy says "this session", never "tonight".

**Not in v1**

Party queue, other game modes (Battle, Teams, Pass the mic, Medley, Practice and others), phones as mics, lyrics search, voice search, per-profile favourites, key suggestions, licensing or attribution UI.

**Undecided**

- The product name (see Brand Commitments).
- Bundling and distribution: listed as "later" in the Roadmap. No store, installer or update channel is decided.

## Brand Commitments

- **Name:** "AuraKaraoke" is a working title, not a decided name. Do not design a logo or wordmark around it or build anything that depends on it.
- **"After Hours"** is the working name of the look, not of the game.
- **Voice:** short, warm, spoken. "It's a party, not a form." Verb first, sentence case, no full stop on labels ("Sing this", "Who's singing?"). Plain sentences for problems ("Nobody is on Part B. The guide vocal will sing it."), never error codes. Rating words are Perfect!, Great!, Good; those are the only exclamation marks. No emoji.
- **Language:** English in v1. More languages come later, so copy and layouts must not block translation: no text baked into images, room for longer strings, numbers and dates formatted by locale.
- **Licence:** open source, MIT OR Apache-2.0 (`Cargo.toml`).

## Evidence on Hand

- Product and process documents: [UX Concept](docs/product/doc-1%20-%20UX-Concept.md), [Roadmap](docs/product/doc-2%20-%20Roadmap.md), [Input Map and Domain Model](docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md), [UI/UX Guidelines](docs/design/doc-5%20-%20UI-UX-Guidelines.md), [Design System](docs/design/doc-6%20-%20Design-System.md).
- Approved screen specs in `docs/screens/`: Shell, Library, Search overlay, Sing, Settings, Results, Get Ready, Plugin Contract. Their references are in the workbench.
- Design system source and gallery: `apps/desktop/src/design-system/`.
- The workbench (`apps/desktop/src/workbench/`, `/` on the dev server) is the only source for UI and components. Older design explorations in `docs/design/references/` are history only.
- The running app, driven through the Dev Harness MCP (`tools/dev-harness/`).

Absent, and not to be invented: users other than the author, testimonials, download or usage numbers, press, a logo, a website, pricing, a release date.

## Product Principles

1. **The song is the hero.** Everything between choosing a song and singing it fits in one stop, and good defaults make that stop skippable.
2. **Mic first, player second.** The physical mic is the anchor on every screen; people are names on mics.
3. **One focus, one way forward, one way back.** Each screen has a single primary action, and Back never loses work.
4. **Never block the party.** Nothing makes the room wait, and nothing embarrasses a singer.
5. **The same app everywhere.** Pad alone, keyboard alone, any of three operating systems: same screens, same flow.

## Accessibility & Inclusion

- Read from 3 m: no text under 20 px at 1080p; text contrast at least 4.5:1.
- Colour is never the only signal for a mic. The mic number carries it for colour-blind players, because mic colours match the physical rings and so have no alternate palette.
- Reduced motion is respected, from both the operating system and the in-app setting.
- Full pad-only and keyboard-only operation is a product rule, not an accommodation.
- Icon-only buttons have an accessible name.
- Planned settings: high-contrast lyrics, larger menu text, "Read menus aloud", colour-blind-friendly note shapes. Layouts must not break at a larger menu text size.
