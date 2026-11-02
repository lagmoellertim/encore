# UX Concept — Screens, Flow and Behaviour

> **Status:** draft for discussion · 2026-11-02 · written from scratch, deliberately ignoring the current implementation and screen specs.
> Once agreed, each screen below becomes its own spec in `docs/screens/` (from `_TEMPLATE.md`) and this file stays as the map that ties them together.

The only things carried over are product facts, not UI: party karaoke on a TV, read from ~3 m, a group passing mics around, driven by pad, keyboard or mouse alone, players ≠ mics.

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
3. **Mic first, player second.** A mic is a physical thing with a fixed number and color. A player is a name you attach to a mic for one song. The screen always shows mics; names are labels on them.
4. **One focus, one primary action.** Every screen has exactly one lime "go forward" action and one obvious way back. Back never loses work.
5. **Everything reachable by pad, keyboard or mouse alone.** Shortcuts exist for speed, never as the only path.
6. **Never block the party.** Downloads, library scans and calibration run in the background with a visible status; you can keep singing while they run.
7. **Leave and return to the same place.** Every screen remembers focus, scroll position and filters.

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
│  Ⓐ Select   Ⓑ Back   Ⓨ Search   Ⓧ Favorite   ☰ Mic check              │ ← hint bar
└────────────────────────────────────────────────────────────────────────┘
```

- **Tabs** (left): Library · Get songs · Settings. LB/RB, Q/E or click.
- **Mic strip** (right): one dot per configured mic in its color; filled = connected and hearing signal, hollow = connected but silent, crossed = missing. Clicking/pressing *Menu* opens **Mic check**.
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
| 2. Mics | Lists detected input devices/channels. "Sing or tap each mic" — the one hearing sound lights up; the user confirms and it gets its number + color (Mic 1 blue, Mic 2 orange, …). Unused inputs can be ignored. | Yes ("Set up later") |
| 3. Latency | 10-second clap/sing test that measures mic delay automatically; shows result, "Looks good" or "Try again". | Yes (uses default) |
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
 Ⓐ Sing  Ⓧ Favorite  Ⓨ Search  ⓁⓇ Tabs  Ⓜ Sort  ☰ Mic check
```

**Behaviour**

- **Shelves** (left column) are saved filters, not folders. "New" = downloaded/added in the last 14 days. "Never sung" helps discovery at parties.
- **Grid** of covers; focus moves spatially. Holding a direction accelerates. Pressing a letter on the keyboard or *Quick jump* (pad: hold Y) jumps to the first artist/title starting with that letter.
- **Detail strip** below the grid updates with focus: metadata, flags (Duet, Rap, has video), best score and who holds it.
- **Audio preview** starts after ~600 ms of rest on a song, fades in at the song's preview/chorus position, crossfades when focus moves. Never starts while scrolling fast.
- **Select (A/Enter/click)** → **Get Ready**.
- **Favorite (X)** toggles a heart. Favorites are shared by the machine; per-profile favorites are listed under Later (§13).
- **Sort** cycles Title · Artist · Year · Recently added · Most sung.

**Search overlay** (Y / F / `/` / click the search field):
- Full-width field on top, results replace the grid live as you type. Matches title, artist, and lyrics snippets (marked "in lyrics").
- On a pad: on-screen keyboard with a predictive row; typing on a physical keyboard works anytime, from any Library state, and opens search automatically.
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
 Ⓐ Change  Ⓑ Back  Ⓧ Remove mic  Ⓨ Preview  ☰ Mic check   START ▶
```

**Singers ↔ mics (J2)**

- The screen is organised **by part** (solo songs have one column, duets two, rare multi-part songs more). Each part holds **mic slots**.
- A mic slot shows: mic number + color (fixed), a **player name** (chosen), a difficulty, and a **live level meter** so people see "that's my mic" without a separate check.
- **Assigning a mic:** the fastest way is physical — *"Sing into a mic to add it here"*: when focus is on "+ Add a mic", whichever unassigned mic gets voice first is assigned. Fallback: pick from a list of mics.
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

**Start** is the only lime action; on a pad it's also on *Start/Menu+A*, keyboard *Enter* from anywhere on the screen when focus isn't on a control, or *Ctrl+Enter* always.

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
- **Controls during song** (only these): *Pause* (Start/Esc/Space/click), *Skip intro/outro* (A/Enter, only when offered). Everything else lives in Pause.

**Pause overlay**

```
          ┌──────────────────────────┐
          │       Paused             │
          │  ▸ Resume                │
          │    Restart song          │
          │    Key  ◂ −2 ▸           │   applies on resume, restarts the current line
          │    Mic volumes / echo    │
          │    End song → results    │
          │    Quit to library       │   asks: "Quit without saving scores?"
          └──────────────────────────┘
```

- Resuming plays a 3-second count-in from just before the current line.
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
 Ⓐ Get  Ⓨ Details  ⓁⓇ Tabs
```

**Behaviour**

- **Sources** are plugins behind one unified interface (§8). The app only knows that interface, so any source that implements it works, and this screen never has source-specific UI. Users enable sources in Settings; this screen searches all enabled sources at once and merges results, marking which source each comes from.
- **Results** show what matters for a party: language, duet, has video, community rating, and whether it's **already in the library** (no duplicate downloads). Fields a source doesn't provide are simply left out.
- **Get** starts a download and returns focus to the list right away, so you can get ten songs in a row.
- **Details** (Y) shows the full metadata, versions from different sources (pick the best one), and a preview if the source provides audio.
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
| **Mics** | List of mics with number/color, assigned input device + channel, input gain with live meter, *Identify* (lights it up on screen when you sing), add/remove, re-run detection. |
| **Audio** | Output device, music/voice/effects volumes, hear-yourself (monitoring) level and echo/reverb, **latency calibration** (re-run the clap test, manual ±ms). |
| **Gameplay** | Default difficulty for guests, line rating messages on/off, skip-intro behaviour, count-in length. |
| **Display** | Show video by default, lyrics size, colour-blind friendly note shapes, reduce motion, safe-area / overscan adjust for TVs. |
| **Library** | Song folders (add/remove, rescan), duplicate detection, hidden songs, reset scores. |
| **Song sources** | Installed source plugins: enable/disable, each plugin's own options (rendered by the app from what the plugin declares, §8), sign-in where needed, download location, download video yes/no, max parallel downloads. |
| **Players** | Profiles: edit, merge duplicates, delete (with their scores). *Event mode* on/off (§6). *End session*. |
| **Controls** | Shows pad/keyboard mapping; optional rebinding. |
| **About** | Version, licences, debug tools (telemetry HUD toggle, diagnostics export). |

Destructive actions (reset scores, delete player, remove folder) always ask once, naming exactly what will be lost.

---

### 5.8 Global overlays

| Overlay | Opens from | Does |
| --- | --- | --- |
| **Search** | Library (Y / F / `/` / typing) | Live local search, bridge to online search. |
| **Mic check** | Header mic strip, Menu button, Get Ready | Big tiles, one per mic: color, number, input name, live meter, name currently attached. "Sing into a mic to find it." Fix-ups: gain, swap, remove. Close returns exactly where you were. |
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

| Intent | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move focus | D-pad / left stick | Arrows | Hover moves nothing; point & click |
| Confirm / primary | A | Enter | Click |
| Back / close overlay | B | Esc / Backspace | Back button, right-click |
| Secondary action (favorite, remove) | X | X | Context button on item |
| Search / details | Y | F or `/` | Search field / info button |
| Switch tab / section | LB / RB | Q / E | Click tab |
| Mic check / menu | Menu (☰) | M | Mic strip |
| Pause (Sing) | Start | Esc / Space | Click anywhere → pause button |
| Quick jump | Hold Y | Type a letter | Scroll bar letters |

- Any keyboard typing on Library opens search with that character.
- Back from a top-level tab goes to Library; Back from Library does nothing (no accidental exit — Quit lives in Settings › About and the window close button).

---

## 10. Data the UX relies on (remembered between sessions)

| What | Scope | Used by |
| --- | --- | --- |
| Mics (device, channel, number, color, gain) | Machine | Everywhere |
| Latency offset | Machine | Sing |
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

**A. The common case (returning group, ~3 presses).** App opens on Library → type "bohe" → Enter on result → Get Ready already has Ana on Mic 1 / Ben on Mic 2, Normal, original key → Start → sing → Results → *Back to library*.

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

## 13. Later (designed for, not built in v1)

Party queue · game modes from §7 · phones as mics (QR pairing in Mic check) · per-profile favorites · voice range and key suggestions · wider key range.

## 14. Open questions

None right now. Next step: turn each screen into its own spec in `docs/screens/`.
