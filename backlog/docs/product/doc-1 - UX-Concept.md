---
id: doc-1
title: UX Concept
type: specification
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - product
---
# UX Concept — Screens, Flow and Behaviour

> **Status:** agreed · updated 2026-11-02 · written from scratch, deliberately ignoring the old implementation and screen specs. Implementation order: [Roadmap](doc-2%20-%20Roadmap.md).
> Each screen below becomes its own spec in `backlog/docs/screens/` (from [Screen Spec Template](../screens/doc-7%20-%20Screen-Spec-Template.md), Phase 1), and this file stays as the map that ties them together.

The only things carried over are product facts, not UI: party karaoke on a TV, read from ~3 m, a group passing mics around, driven by pad, keyboard or mouse alone, players ≠ mics. It runs on macOS, Windows and Linux (including SteamOS) and behaves the same on all three.

---

## 1. What the app has to do

| # | Job | Where it happens |
| --- | --- | --- |
| J1 | Select a song | **Library** (+ Search overlay) |
| J2 | Choose who sings on which mic | **Get Ready** (+ Mic check overlay) |
| J3 | Adjust difficulty | **Get Ready**, per singer |
| J4 | Adjust the song's pitch (key) | **Get Ready**, per song; also in **Pause** |
| J5 | Adjust settings | **Settings** |
| J6 | Actually sing | **Sing** (+ Pause overlay) |
| J7 | Download new songs | **Get Songs** (+ Downloads tray) |

Plus the jobs the list implies: see how you did (**Results**), get set up the first time (**First Run**), and know which physical mic is which (**Mic check**).

---

## 2. Principles that shape every screen

1. **The song is the hero, setup is a single stop.** Pick a song → one "Get Ready" screen holds every per-song decision (singers, mics, difficulty, key) → sing. No wizard of five screens.
2. **Defaults so good you can skip setup.** Get Ready opens pre-filled with last time's singers, mics, difficulty and the key you last used for this song. Pressing *Start* immediately must be the common case.
3. **Mic first, player second.** A mic is a physical thing with a fixed number and a color picked to match the ring on it. A player is a name you attach to a mic for one song. The screen always shows mics; names are labels on them.
4. **One focus, one primary action.** Every screen has exactly one lime "go forward" action and one obvious way back. Back never loses work.
5. **Everything reachable by pad, keyboard or mouse alone.** Shortcuts exist for speed, never as the only path.
6. **Never block the party.** Downloads, library scans and calibration run in the background with a visible status; you can keep singing while they run.
7. **Leave and return to the same place.** Every screen remembers focus, scroll position and filters.
8. **Same app on every platform.** No screen or flow depends on the OS. The only visible differences are platform conventions: Cmd on macOS vs Ctrl elsewhere, and the controller's own button labels.
9. **Type as little as possible.** Search shows results after every letter; with a pad, typing happens on an on-screen keyboard right next to the results.

---

## 3. Screen map

```
                ┌───────────────┐
  first launch  │   FIRST RUN   │  mics, song folder, (optional) first download
 ─────────────► │   (one-time)  │
                └───────┬───────┘
                        ▼
 ┌──────────────────────────────────────────────────────────────┐
 │  TOP LEVEL  (tabs, switch with LB/RB · Q/E · click)          │
 │                                                              │
 │   ┌───────────┐       ┌─────────────┐       ┌────────────┐   │
 │   │  LIBRARY  │◄─────►│  GET SONGS  │◄─────►│  SETTINGS  │   │
 │   │  (home)   │       │  (online)   │       │            │   │
 │   └─────┬─────┘       └──────┬──────┘       └────────────┘   │
 └─────────┼────────────────────┼───────────────────────────────┘
           │ select song        │ "Sing now" on a finished download
           ▼                    │
     ┌───────────┐◄─────────────┘
     │ GET READY │  singers ↔ mics · difficulty · key · preview
     └─────┬─────┘
           │ Start
           ▼
     ┌───────────┐   Pause ──► ┌─────────┐
     │   SING    │◄──────────  │  PAUSE  │  resume · restart · key · quit
     └─────┬─────┘             └─────────┘
           │ song ends (or "End song")
           ▼
     ┌───────────┐
     │  RESULTS  │──► Back to library (primary; focus on the song just sung)
     └─────┬─────┘──► Sing again (→ Get Ready, same setup)
           ▼
        LIBRARY

 Global overlays (open from anywhere outside SING):
   SEARCH · MIC CHECK · PLAYERS · DOWNLOADS TRAY · TOASTS
```

**Why the Library is home (no separate main menu):** at a party the first thing anyone wants is a song. A main menu with "Sing / Download / Settings" tiles costs a click every time and adds nothing a tab bar doesn't give.

---

## 4. Global frame

Every top-level screen shares the same frame so the user always knows where they are.

```
┌────────────────────────────────────────────────────────────────────────┐
│  LIBRARY   Get songs   Settings     Session: 5     ● ● ● ○   ↓ 2       │ ← header
├────────────────────────────────────────────────────────────────────────┤
│                                                                        │
│                         screen content                                 │
│                                                                        │
├────────────────────────────────────────────────────────────────────────┤
│  Ⓐ Select   Ⓧ Favorite   Ⓨ Search   ⧉ Sort   ☰ Mic check   Ⓑ Back    │ ← hint bar
└────────────────────────────────────────────────────────────────────────┘
```

- **Tabs** (left): Library · Get songs · Settings. LB/RB, Q/E or click.
- **Mic strip** (right): one dot per configured mic in its color, with its number: filled = connected, crossed = missing, ringed = needs identifying (see Mic check). Mics are only listening on screens that need them (Get Ready, Sing, Mic check, Settings › Mics); there the dots also show a live level. Elsewhere no mic is open, so the OS's mic-in-use indicator stays off. Clicking it or pressing *Menu* (☰ / M) opens **Mic check**.
- **Session** chip: how many people are in this session's line-up (see §6); opens the **Players** overlay.
- **Download badge** `↓ 2`: active downloads; opens the **Downloads tray**.
- **Hint bar** (bottom): the 3–5 actions available *right now*, glyphs match the last input device used.

The frame is hidden on **Sing**; Get Ready and Results show a reduced header (no tabs).

---

## 5. Screens

### 5.1 First Run (one-time)

**Purpose:** get from "just installed" to "singing" in under two minutes.

| Step | What happens | Skippable |
| --- | --- | --- |
| 1. Welcome | Name/logo, "Let's set up your mics". | No |
| 2. Mics | "Sing into the mic you want to add": the app listens to every input (one mono channel) of every device and offers the one that hears a voice. The user confirms, it gets the next number, and they pick the color of its ring (one no other mic uses is preselected). Repeat per mic. Fallback: a list of inputs grouped by device and collapsed, so a 32-input interface is one row. Identical devices are told apart by a suffix ("USB Audio Device (2)"). Inputs nobody adds are ignored. | Yes ("Set up later") |
| 3. Latency | 10-second clap/sing test per device in use that measures mic delay automatically; shows result, "Looks good" or "Try again". | Yes (uses default) |
| 4. Songs | Pick a song folder **or** "Get songs online" (jumps into Get Songs after setup) **or** "Use the demo songs". | No |
| 5. Done | Lands in the Library. | — |

Everything here is re-runnable from Settings. No player names are asked for: names are given lazily the first time someone sings.

---

### 5.2 Library (home) — *J1 Select a song*

**Purpose:** find something to sing in seconds, whether you know exactly what you want or you're browsing.

```
┌────────────────────────────────────────────────────────────────────────┐
│ header                                                                 │
├──────────────┬─────────────────────────────────────────────────────────┤
│ SHELVES      │  ┌────┐ ┌────┐ ┌────┐ ┌────┐ ┌────┐ ┌────┐             │
│ ▸ All songs  │  │    │ │ ▣  │ │    │ │    │ │    │ │    │             │
│   Favorites  │  └────┘ └────┘ └────┘ └────┘ └────┘ └────┘             │
│   Recently   │  ┌────┐ ┌────┐ ┌────┐ ...   cover grid, sorted         │
│   New        │                                                         │
│   Duets      ├─────────────────────────────────────────────────────────┤
│   Never sung │  FOCUSED SONG                                           │
│   By decade  │  Title — Artist · 1987 · 3:42 · Duet · ★ best 8,420 (Ana)│
│   By genre   │  Preview plays after 600 ms of focus, chorus section     │
│   By language│                                                         │
└──────────────┴─────────────────────────────────────────────────────────┘
 Ⓐ Sing  Ⓧ Favorite  Ⓨ Search  ⓁⓇ Tabs  ⓉⓉ A–Z  ⧉ Sort  ☰ Mic check
```

**Behaviour**

- **Shelves** (left column) are saved filters, not folders. "New" = downloaded/added in the last 14 days. "Never sung" helps discovery at parties.
- **Grid** of covers; focus moves spatially. Holding a direction repeats. **A–Z jump**: LT/RT (PgUp/PgDn, or the letter rail with the mouse) jump to the previous/next letter of the current sort. The right stick (Home/End, mouse wheel) scrolls fast.
- **Versions:** every version of a song is its own tile (solo and duet versions, other editions or charts), each with its own scores and favorite. Tiles show what sets them apart (Duet tag, edition); the detail strip shows edition and creator. Identical copies of the same file appear once.
- **Detail strip** below the grid updates with focus: metadata, flags (Duet, Rap, has video), best score and who holds it.
- **Audio preview** starts after ~600 ms of rest on a song, fades in at the song's preview/chorus position, crossfades when focus moves. Never starts while scrolling fast.
- **Select (A/Enter/click)** → **Get Ready**.
- **Favorite (X)** toggles a heart. Favorites are shared by the machine; per-profile favorites are listed under Later (§13).
- **Sort** (View ⧉ / S / sort button) cycles Title · Artist · Year · Recently added · Most sung.

**Search overlay** (Y / `/` / Cmd/Ctrl+F / click the search field):
- Full-width field on top, results replace the grid live as you type. Matches word starts and parts of titles and artists, plus words in the lyrics (marked "in lyrics"), ignoring accents and case. No typo tolerance in v1 (Later).
- **Physical keyboard:** types straight into the field. Typing elsewhere in the Library does *not* open search: letters like F, Q, E, S and M are shortcuts.
- **Pad:** an on-screen keyboard (alphabetical grid, not QWERTY: fewer moves with a D-pad) sits beside the live results, with a suggestions row above it. X deletes, LB/RB move the cursor; Space and *Done* are keys on the grid. Right or *Done* moves into the results, Back closes search. It's hidden as soon as the last input is a keyboard or mouse.
- **No local result?** The last row is always *"Search 'xyz' online"* → opens Get Songs with the query prefilled. This is the bridge between J1 and J7.

**States**
- Empty library: big centered card "No songs yet" with *Get songs online* (primary) and *Add a song folder*.
- Scanning: thin progress line under the header "Scanning library · 412 songs found"; grid fills incrementally.
- Broken song (missing audio, bad file): shown greyed with a warning icon; selecting it explains what's wrong instead of failing at start.

---

### 5.3 Get Ready — *J2 who sings on which mic, J3 difficulty, J4 key*

**Purpose:** the single stop between choosing a song and singing it. Pre-filled, so most of the time you just press Start.

```
┌────────────────────────────────────────────────────────────────────────┐
│ ‹ Back      SONG TITLE — Artist                     Duet · 3:42        │
├────────────────────────────────────────────────────────────────────────┤
│   PART A  "Lead"                        PART B  "Response"             │
│  ┌──────────────────────────┐          ┌──────────────────────────┐    │
│  │ ● MIC 1   Ana          ▾ │          │ ● MIC 3   Ben          ▾ │    │
│  │   Difficulty  ◂ Normal ▸ │          │   Difficulty  ◂ Easy   ▸ │    │
│  │   level meter ▁▃▅▃▁      │          │   level meter ▁▁▂▁▁      │    │
│  ├──────────────────────────┤          ├──────────────────────────┤    │
│  │ ● MIC 2   Chris        ▾ │          │ + Add a mic              │    │
│  │   Difficulty  ◂ Hard   ▸ │          └──────────────────────────┘    │
│  ├──────────────────────────┤                                          │
│  │ + Add a mic              │                                          │
│  └──────────────────────────┘                                          │
├────────────────────────────────────────────────────────────────────────┤
│  KEY   ◂  −2  ▸   (original: C major)    ▶ Preview in this key         │
│  Video  ◂ On ▸                                                         │
├────────────────────────────────────────────────────────────────────────┤
│                                                     [  START  ]        │
└────────────────────────────────────────────────────────────────────────┘
 Ⓐ Change  Ⓑ Back  Ⓧ Remove mic  ☰ Mic check   START ▶
```

**Singers ↔ mics (J2)**

- The screen is organised **by part** (solo songs have one column, duets two, rare multi-part songs more). Each part holds **mic slots**.
- A mic slot shows: mic number + color (fixed), a **player name** (chosen), a difficulty, and a **live level meter** so people see "that's my mic" without a separate check. Get Ready is a listening screen: mics open when it opens and stay open into Sing.
- **Assigning a mic:** the fastest way is physical — *"Sing into a mic to add it here"*: when focus is on "+ Add a mic", whichever configured mic that isn't assigned yet gets voice first is assigned. Fallback: pick from a list of mics. A mic that isn't set up yet is added in Mic check (Menu).
- **Choosing a singer:** press A on the name → the **singer picker** (see §6): this session's line-up first, then saved profiles, then *New guest* (type a name) and *Leave anonymous* ("Mic 2" is fine). Picking a profile also applies its default difficulty.
- **Multiple mics per part** is allowed (a group chorus); **one mic in two parts** is not. A mic moved to the other part leaves its old slot.
- **Fewer mics than people:** nothing to do — names are just labels; next song, re-assign.
- **Defaults:** on entry, the last used mics/names/difficulties are restored. For a duet after a solo, mics are split across parts in mic order.
- **Missing mic:** a slot whose mic got unplugged shows a warning "Mic 2 isn't connected — it won't be scored"; Start still works.

**Difficulty (J3)** — per mic slot, because one person is a pro and another is shy.

| Level | Pitch tolerance | Octave | Notes |
| --- | --- | --- | --- |
| Easy | ±2 semitones | any octave counts | rhythm-forgiving, golden notes easier |
| Normal | ±1 semitone | any octave counts | default |
| Hard | ±0.5 semitone | any octave counts | tight timing |

Exact tolerances are tuned in play tests.

The difficulty shows as a small badge next to the name during singing and on results, so scores are read fairly.

**Key / pitch of the song (J4)** — per performance, not per player (everyone hears the same backing track).

- Stepper **−6 … +6 semitones** (enough for now), shows original key and the new key name.
- **Preview in this key** plays 10 s of the chorus transposed, so people choose by ear.
- The **target notes move with the key**: singing the transposed melody correctly scores the same as the original.
- **Remembered per song**: the next time this song is opened, the last key is preselected (with a small "last time: −2" hint).
- Hint text when relevant: "Lower keys help deeper voices" — no jargon.

**Video** on/off is the only other option (default from Settings). There is no mode selector in v1: every song is played in Classic mode (§7).

**Start** is the only lime action. When the restored defaults are complete, focus starts on Start, so A / Enter starts right away.

---

### 5.4 Sing — *J6 actually play the song*

**Purpose:** sing. Nothing else competes for attention.

```
┌────────────────────────────────────────────────────────────────────────┐
│ ● Ana 4,120  ● Chris 3,980                     ● Ben 2,210    1:42/3:42│ ← slim score bar
├────────────────────────────────────────────────────────────────────────┤
│                                                                        │
│  PART A lane   ━━━━   ━━━━━━━     ━━━  ━━━━  (needles: mic 1, mic 2)  │
│                                                                        │
├────────────────────────────────────────────────────────────────────────┤
│               And I will ALWAYS love you                               │ ← lyrics A
├────────────────────────────────────────────────────────────────────────┤
│  PART B lane   ━━━━━━     ━━━━  ━━━━━━━━━  (needle: mic 3)            │
├────────────────────────────────────────────────────────────────────────┤
│               next line preview, dimmed                                │ ← lyrics B
└────────────────────────────────────────────────────────────────────────┘
               background: song video or animated cover art
```

**Behaviour**

- **One lane per part**, never per person. Several mics in one lane each draw a needle in their mic color.
- **Lyrics**: current line large, syllables fill in sync; next line dimmed underneath. Long instrumental gaps show a countdown ("Next line in 5 … 4 …") and a "Skip intro" hint if the gap is > 10 s.
- **Feedback**: notes fill in mic color when hit; golden notes sparkle; line ratings ("Great!", "Perfect line!") appear briefly near the lane, never over lyrics.
- **Score bar** at the top: one compact card per active mic, name + score + small difficulty badge.
- **Silent mic for a whole line** → its card dims; no penalty messages, no shaming.
- **Controls during song** (only these): *Pause* (Menu or B / Esc, Space, P / click), *Skip intro/outro* (A / Enter, only when offered). Everything else lives in Pause.

**Pause overlay**

```
          ┌──────────────────────────┐
          │       Paused             │
          │  ▸ Resume                │
          │    Restart song          │
          │    Key  ◂ −2 ▸           │   applies on resume, restarts the current line
          │    Guide vocal volume    │
          │    End song → results    │
          │    Quit to library       │   asks: "Quit without saving scores?"
          └──────────────────────────┘
```

- Back and Menu resume, like *Resume*. Resuming plays a 3-second count-in from just before the current line.
- Changing **key** in pause is allowed (someone realises it's too high); difficulty is not (keeps scores fair).
- Unplugged mic or audio device failure **auto-pauses** with a clear explanation and options.

---

### 5.5 Results

**Purpose:** a short moment of celebration, then straight back to choosing the next song.

- One card per mic slot, ranked by score, with name, difficulty badge, score, rating word ("Superstar"), and small stats (notes hit %, golden notes, best line).
- **New personal best / song record** gets a highlight and is saved; ties are fine.
- Duet: cards grouped by part plus a combined "duet score".
- **Actions:** *Back to library* (primary; focus lands on the song just sung) · *Sing again* (returns to Get Ready with the same setup).
- Anonymous singers ("Mic 2") get the prompt "Add a name to keep this score": one press to pick or type a name.
- Guests with a good score get a quiet second option, "Save as profile" (§6). Never a pop-up, never required.

---

### 5.6 Get Songs — *J7 download new songs*

**Purpose:** find songs that aren't in the library yet, and get them without leaving the couch.

```
┌────────────────────────────────────────────────────────────────────────┐
│ header (tab: Get songs)                                                │
├────────────────────────────────────────────────────────────────────────┤
│  [ Search songs online …  ]                   Source: All sources ▾    │
├────────────────────────────────────────────────────────────────────────┤
│  RESULTS                                                                │
│  Title — Artist          Lang  Duet  Video  Rating  [ Get ]            │
│  Title — Artist          EN          ✓      ★★★★   [ In library ✓ ]    │
│  Title — Artist          DE    ✓            ★★★    [ ███░░ 60% ]       │
│  …                                                                     │
├────────────────────────────────────────────────────────────────────────┤
│  (no query) → Browse: Popular · Recently added · Party classics · …    │
└────────────────────────────────────────────────────────────────────────┘
 Ⓐ Details  ⓁⓇ Tabs
```

**Behaviour**

- **Sources** are plugins behind one unified interface (§8). The app only knows that interface, so any source that implements it works, and this screen never has source-specific UI. Users enable sources in Settings; this screen searches all enabled sources at once and merges results, marking which source each comes from.
- **Results** show what matters for a party: language, duet, has video, community rating, and whether it's **already in the library** (no duplicate downloads). Fields a source doesn't provide are simply left out.
- **Get** (a button on the row and in Details) starts a download and returns focus to the list right away, so you can get ten songs in a row.
- **Details** (A on a result) shows the full metadata, versions from different sources (pick the best one), and a preview if the source provides audio.
- **What a download does:** the plugin delivers the files (notes/lyrics, audio, optional video, cover) and reports progress in steps; the app then validates (timing sanity, audio present) and adds the song to the library. Each step shows in the Downloads tray; failure says *which* step failed and offers *Retry* or *Try another version*.
- **Sources needing an account or options** are configured in Settings › Song sources, never typed into this screen.
- Entering from Library search ("Search 'xyz' online") pre-fills the query.

**Downloads tray** (overlay, from the `↓` badge anywhere):
- List of active/finished/failed downloads with progress; *Cancel*, *Retry*, *Sing now* (→ Get Ready) on finished ones.
- Finished downloads appear on the Library's "New" shelf and trigger a small toast "Song added — Sing now".
- Downloads continue while singing; the tray is not accessible during Sing, and toasts are suppressed there.

---

### 5.7 Settings — *J5 adjust settings*

**Purpose:** everything that's set once, not per song. Two-column layout: sections on the left, options on the right; every change applies immediately (no Save button) and shows a short "what this does" line.

| Section | Contents |
| --- | --- |
| **Mics** | List of mics with number/color (color changeable), assigned input device + channel, input gain with live meter, latency of its device, *Identify* (lights it up on screen when you sing), add (by sound, or from the inputs grouped by device, identical devices included: "USB Audio Device (2)") and remove. A mic whose device was replaced by an identical one shows "needs identifying" until someone sings into it. |
| **Audio** | Output device ("Follow system default" or a chosen device; switching, e.g. to a TV on HDMI, never stops a song), music / guide vocal / UI sound volumes, **latency calibration** per device (re-run the clap test, manual ±ms). UI sounds come from audio files and can be replaced by dropping files with the same names into the app's `ui-sounds` folder; picking a sound pack here comes later. |
| **Gameplay** | Default difficulty for guests, line rating messages on/off, skip-intro behaviour, count-in length. |
| **Display** | Show video by default, lyrics size, colour-blind friendly note shapes, reduce motion, safe-area / overscan adjust for TVs. |
| **Library** | Song folders (add/remove, rescan), duplicate detection, hidden songs, reset scores. |
| **Song sources** | Installed source plugins: enable/disable, each plugin's own options (rendered by the app from what the plugin declares, §8), sign-in where needed, download location, download video yes/no, max parallel downloads. |
| **Players** | Profiles: edit, merge duplicates, delete (with their scores). *Event mode* on/off (§6). *End session*. |
| **Controls** | Shows the pad / keyboard mapping with the connected controller's own labels. *Confirm button: Automatic / Bottom / Right* (Automatic = right face on Nintendo controllers, bottom face on all others). Optional rebinding. |
| **About** | Version, licences, debug tools (telemetry HUD toggle, diagnostics export). |

Destructive actions (reset scores, delete player, remove folder) always ask once, naming exactly what will be lost.

---

### 5.8 Global overlays

| Overlay | Opens from | Does |
| --- | --- | --- |
| **Search** | Library (Y / `/` / Cmd/Ctrl+F / click) | Live local search with on-screen keyboard for pads, bridge to online search. |
| **Mic check** | Header mic strip, Menu button, Get Ready | Big tiles, one per mic: color, number, input name, live meter, name currently attached. "Sing into a mic to find it." Fix-ups: add a mic (by sound), color, gain, swap, remove. Mics marked "needs identifying" (identical devices that moved ports) are resolved here by singing into each one. Close returns exactly where you were. |
| **Players** | Header "Session" chip | The session's line-up: add a guest or profile, remove someone who left, turn a guest into a profile, open a profile page, end the session. See §6. |
| **Downloads tray** | Header `↓` badge, toasts | See 5.6. |
| **Toasts** | System | Non-blocking, bottom-right, 4 s, never during Sing: song added, download failed, mic disconnected/reconnected. |
| **Confirm dialog** | Destructive or lossy actions | One sentence saying what happens, default focus on the safe option. |

---

## 6. Players: profiles, guests and sessions

> Decided 2026-11-02. A **session** is one sitting of singing: a party, an evening, a corporate event, a whole weekend. It usually has one stable group, but people come and go, and nobody should have to create anything to sing.

### Three kinds of singer

| | **Anonymous** | **Guest** | **Profile** |
| --- | --- | --- | --- |
| What it is | Just the mic ("Mic 2") | A typed name, for this session | A saved person on this machine |
| Effort to create | None | Type a name (or pick from a few suggested fun names) | Created from a guest in one step, or in Settings |
| Lives for | One song | The session (until someone ends it) | Until deleted |
| Scores | Shown on Results, then gone | **Session leaderboard only**; never in all-time song records | Session leaderboard, all-time song records, personal bests |
| Remembers | Nothing | Last difficulty in this session | Everything below |

The ladder is the key idea: **anonymous → guest → profile**, each step optional and one press away, always offered *after* singing (on Results), never before. A guest who saves a profile takes their session scores with them into the all-time records.

### What a profile holds

Kept small for v1; everything in it must make the next song quicker or more fun.

| Field | Why it's there | How it's set |
| --- | --- | --- |
| **Name** | Shown on the score card | Typed |
| **Badge** | Recognisable from the couch; an initial monogram on one of ~12 generated patterns. No photos, no colors (color belongs to the mic). | Picked, random by default |
| **Default difficulty** | Applied when picked in Get Ready | Picked, or the last one used |
| **Personal bests** | Per song, with difficulty and key | Automatic |
| **Activity** | A timeline of what they sang: song, date, score, difficulty, key, who they sang with. Makes "sing that one again" easy and is the part that makes the profile feel like theirs. | Automatic |

The profile page (opened from the Players overlay or Settings › Players) shows badge and name on top, then personal bests and the activity timeline; selecting a song in either list jumps to its Get Ready with this person on the first free mic.

Not in a profile (for now): voice range / key suggestions, passwords/PINs, online accounts, avatars from photos, per-profile favorites, settings beyond difficulty.

### The session

- **Starts by itself** the first time someone sings, and **ends only when someone ends it** (*End session* in the Players overlay or Settings). Closing and reopening the app continues the open session; the Library shows a short notice on launch: "Continuing your session · 5 singers · End session".
- **Line-up:** a list of who's in this session, built automatically: anyone picked in Get Ready joins it. It can also be filled up front from the **Players** overlay ("Who's singing this session?" with a grid of profiles to tick) for groups that like that.
- The singer picker in Get Ready shows **This session** first, then **All profiles**, then **New guest** / **Anonymous**. With a stable group this means picking the same 4 faces all session.
- **Session leaderboard:** a small panel on the Library detail strip and on Results: best score per song in this session, guests included.
- **End session:** shows a short recap (songs sung, top scores, most active singer), then clears the line-up, guests and the session leaderboard; profiles and their records stay. Guests are offered *Save as profile* one last time in that recap.

### Event mode

A switch in Settings › Players for corporate events and similar: the picker only offers *New guest* and *Anonymous*, profiles are hidden, and nothing about guests is kept after End session. Profiles' existing data is untouched.

---

## 7. Game modes

**v1 ships one mode: Classic.** Everyone on a mic sings along, sees the pitch guide and the lyrics, and is scored on how well they hit the notes. Duets are not a separate mode; they're Classic on a song with two parts (Get Ready is organised by part already).

Modes that exist in karaoke games, for later (each would add a mode selector to Get Ready):

| Mode | Idea |
| --- | --- |
| **Battle** | Two mics sing the same part; the score bar becomes a tug-of-war. |
| **Teams** | Mics grouped into teams; team totals over several songs. |
| **Pass the mic** | One mic, the screen says whose turn it is at each line change. |
| **Medley** | Choruses of several songs back to back. |
| **Blind / memory** | Lyrics fade out for some lines; bonus for singing them anyway. |
| **Sing-along / lyrics only** | No scoring, just lyrics. |
| **Practice** | Slower tempo, loop a section, no high score. |
| **Party challenges** | Random modifiers per song (hidden pitch guide, double golden notes…). |

---

## 8. Download sources: the plugin contract (UX view)

The app renders **all** UI; a source plugin only answers questions and delivers files. That way every source looks and behaves the same, and supporting a new source means writing a plugin, not touching screens.

What a source plugin must be able to tell the app:

| Capability | Required | Used by |
| --- | --- | --- |
| **Identity**: name, short description, homepage | Yes | Settings › Song sources, Get Songs results |
| **Options it needs** (e.g. sign-in, quality, language filter), declared as a simple form description: text, password, toggle, choice | No | Settings › Song sources: the app draws the form |
| **Status**: ready / needs sign-in / offline / error with message | Yes | Settings, Get Songs (source disabled with reason) |
| **Search** (query + common filters: language, duet, has video) → list of results in a common shape: id, title, artist, language, year, duet, has video, rating, versions | Yes | Get Songs results |
| **Browse categories** (Popular, New, …) | No | Get Songs empty state |
| **Details** for a result: versions, extra metadata, preview audio URL | No | Get Songs details |
| **Download** a result → progress events per step (with a human-readable step name) → finished files, or a failure with reason | Yes | Downloads tray |

Rules for the UX: results from different sources are merged and de-duplicated against the library by title + artist (fuzzy); the source name is always visible on a result; a failing source never breaks search for the others (it shows "Source X didn't answer" inline).

---

## 9. Input model (all screens)

Confirmed 2026-11-02. **The pad decides:** every action has exactly one pad button, and keyboard and mouse get the same actions, never more. Buttons work by **position**; labels follow the controller in hand (Xbox, PlayStation, Nintendo; Steam and generic controllers show Xbox labels in v1). Each button means the same on every screen; the only exception is that Menu pauses during a song. No holds, combos or stick clicks.

| Action | Pad (position · Xbox / PlayStation / Nintendo) | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move focus | D-pad, left stick | Arrows | Hover moves logical focus (no ring) |
| Confirm / sing | Bottom face · A / ✕ / B¹ | Enter | Click (a single click on a song sings) |
| Back / close overlay | Right face · B / ○ / A¹ | Esc, Backspace² | Back button, right-click |
| Secondary (favorite, remove mic, …) | Left face · X / □ / Y | F | The item's own button |
| Search | Top face · Y / △ / X | `/` or Cmd/Ctrl+F | Search field |
| Previous / next tab or section | LB / RB · L1 / R1 · L / R | Q / E | Click tab |
| Jump A–Z | LT / RT · L2 / R2 · ZL / ZR | PgUp / PgDn | Letter rail |
| Fast scroll | Right stick | Home / End | Wheel |
| Sort / options | View · ⧉ / Create / − | S | Sort button |
| Mic check (outside a song) | Menu · ☰ / Options / + | M | Mic strip |
| Pause (in a song) | Menu, or Back | Esc, Space, P | Click → pause button |

¹ Nintendo controllers have the button labelled A on the right, so confirm defaults to the right face for them and the bottom face for all others (*Settings › Controls › Confirm button*). Back always takes the other button.

² In a focused text field Backspace deletes; only Esc goes back there.

The only keyboard combo is Cmd/Ctrl+F. Details from the review of the map: [Input Map and Domain Model](doc-3%20-%20Input-Map-and-Domain-Model.md).

- **Any connected controller** drives the app; controllers don't belong to anyone (mics do).
- **Text fields:** a physical keyboard types straight into a focused field. With a pad, focusing a field opens the on-screen keyboard (§5.2). Letters never open search on their own.
- Back from a top-level tab goes to Library; Back from Library does nothing (no accidental exit). Quit lives in Settings › About and the window's close button.

---

## 10. Data the UX relies on (remembered between sessions)

| What | Scope | Used by |
| --- | --- | --- |
| Mics (stable device id + input channel, number, color, gain; never identified by name) | Machine | Everywhere |
| Latency offset | Per input device | Sing |
| Profiles (name, badge, default difficulty, personal bests, activity) | Machine | Get Ready, Results, Settings |
| Session line-up, guests, session leaderboard | Session (until ended) | Get Ready picker, Players overlay |
| Last setup (mic → singer, difficulty, part split) | Machine | Get Ready defaults |
| Last key per song | Per song | Get Ready |
| Scores & records (singer, guest/profile, difficulty, key, date) | Per song | Library detail, Results |
| Favorites, play count, date added | Per song | Library shelves |
| Library focus/scroll/filter/sort | Session | Library |
| Source plugin options and sign-ins | Machine | Settings, Get Songs |

A score sung at a different key is still valid; the key is stored with it and shown as a small "−2" next to the score.

---

## 11. Key end-to-end walkthroughs

**A. The common case (returning group, a few presses).** App opens on Library → `/` (or Y) and type "bohe" → Enter on result → Get Ready already has Ana on Mic 1 / Ben on Mic 2, Normal, original key → Start → sing → Results → *Back to library*.

**B. Song not in library.** Library search "dancing queen" → no result → *Search online* → Get Songs prefilled → Get on the top result → toast "Song added — Sing now" a few seconds later → Get Ready.

**C. Too high for the singer.** In Get Ready, Key ◂ −3 → *Preview* → sounds right → Start. Next time the song opens at −3.

**D. New person grabs a mic mid-party.** Get Ready → focus "+ Add a mic" in Part B → they sing into Mic 3 → slot appears → singer: *New guest* → type "Dana" → difficulty Easy → Start. Dana is now in the session's line-up; on Results they can *Save as profile*.

**E. Mic dies mid-song.** Auto-pause: "Mic 2 disconnected. Plug it back in or continue without it." → Continue → Mic 2's card shows "not scored".

---

## 12. Decisions

| Topic | Decision (2026-11-02) |
| --- | --- |
| Party queue | Later. v1 has no queue; Results goes back to the library. |
| Difficulty | Three levels: Easy, Normal, Hard. |
| Key range | ±6 semitones for now. |
| Phones as mics | Not for now. |
| Game modes | v1 = Classic only (§7). |
| Download sources | Plugins behind one unified interface (§8); no source-specific UI. |
| Practice mode, lyrics-only | Not in v1. |
| Licensing / attribution | Ignored for now; no special attribution UI. |
| Player identity | Anonymous → guest → profile, grouped by sessions that end manually; guest scores stay in the session (§6). |
| Input map | Pad-first, buttons by position with the controller's own labels; no type-to-search (§9). |
| Text input | Physical keyboard types directly; pad gets an alphabetical on-screen keyboard beside live results; platform keyboards (Steam) later (§9). |
| Song versions | Every version of a song is its own song with its own scores and favorites; identical copies appear once (§5.2). |
| Mic identity | A mic = stable device id + input channel, never the device name; identical devices all show up (§5.1, §5.7). Only inputs someone added are mics; colors are chosen to match the mic's ring; latency is per device. |
| Mic listening | Mics are open only on screens that listen (§4). |
| Audio | Every sound comes from the app's own audio engine; UI sounds are replaceable audio files (§5.7). |
| Platforms | macOS, Windows and Linux (incl. SteamOS), same UX on all three. |
| Search | Word starts, parts and lyrics, accent-insensitive; no typo tolerance in v1. |
| Song files | UltraStar format, only read, never changed by the app in v1. |

## 13. Later (designed for, not built in v1)

Party queue · game modes from §7 · phones as mics (QR pairing in Mic check) · per-profile favorites · voice range and key suggestions · wider key range · typo-tolerant search · **voice search through the karaoke mics** (hold Search and say a title or artist; recognised on the device and matched against the library) · typing on a phone as a remote keyboard · Steam's own on-screen keyboard and controller labels on SteamOS · picking a UI sound pack in Settings.

## 14. Open questions

None right now. Next step: turn each screen into its own spec in `backlog/docs/screens/`.
