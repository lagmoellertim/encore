---
id: doc-29
title: Get Ready Screen Spec
type: specification
created_date: '2026-11-07T20:00:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - spec
  - approved
---
# Screen: Get Ready

> The single stop between choosing a song and singing it, rebuilt on After Hours. It replaces the legacy `ReadyLobbyScreen` in Phase 2. Derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md) §5.3 and §6, the scorer's slot model from bd-p2.4 and the key preview from bd-p2.2. Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md). Where this spec differs from another document, see "Changes to other documents".

## Encore (2026-11-15)

Get Ready is built in Encore. Its reference is the workbench frame **Encore Get Ready**, and **Encore Library into Get Ready** shows how it arrives. Where the text below describes the After Hours look (the lime focus ring, the screen-colour ground, dimmed tiles, After Hours components and sizes), this section wins; behaviour not mentioned here is unchanged.

- **Top:** the steps "Pick a song · Get ready · Sing", the current one in a pill.
- **The song card** (left, the song's colour): cover, genre · year · length · Solo/Duet, title, artist, then **Key** (− Original +, LT RT) and **Vocals** (the guide vocal: − 50% +, only for a song with split stems: a vocal track and an instrumental; hidden for the full mix alone), **Singers** (how loud the mics are through the speakers, doc-34), and **Preview** (View), which plays the chorus in the chosen key with the chosen guide vocal level.
- **Who sings what?** (right): one panel per part. A row is a grip, the mic tag in its colour, the singer (◀ ▶ cycles the names; **A opens the name picker**: the name list, Guest, Type a name, Remove from song; a name another mic has shows that mic and moves over), the difficulty (LB RB) and remove. Each part ends in "Add a singer", which gives the next free mic. The bench under the parts lists "Up next" names and **+ New player** (opens the name keyboard). Start sits at the right of the bench (Menu).
- **Moving singers:** X picks a row up and places it (arrows move it within and between parts, B puts it back); the mouse drags rows smoothly, with a gap where the row will land; Y removes.
- **Start** flies the card and the singers into Sing (doc-8, the flight).
- No sound card, mic-slot cards, add-mic list or singer picker overlay: the card, the rows and the name picker above replace them.

**Status:** approved 2026-11-09 (bd-p2.8) · **Reference:** the workbench at [`/?workbench=get-ready`](/?workbench=get-ready) (the After Hours HTML prototype was deleted on 2026-11-15).

**Changed by [Hear the Singers](doc-34%20-%20Hear-the-Singers-Spec.md) (doc-34, approved 2026-11-16):** the song card gets a **Singers** row under Vocals, on every song (`voice_volume`, the same setting as Settings › Audio and the pause menu). Focus on the card goes Key → Vocals → Singers → Start singing. The mics are heard through the speakers on Get Ready, Preview included. The reference is Approved in the workbench; bd-p2.36.11 wires it.

## Purpose

Check who sings on which mic, then start. It opens filled in with last time's mics, names and difficulties and this song's last key, so pressing Start right away is the common case. The reduced header asks "Who's singing?"; the Sound card shows the song.

**Scope.** Phase 2 has no profiles or sessions. These come later and slot into the layout without changing it:

| Later | Comes with |
| --- | --- |
| Singer picker sections *This session* and *All profiles*, profile badges, a profile's default difficulty | Phase 5 |
| Event mode (picker offers only names typed now and *Guest*) | Phase 5 |
| Original key name ("original: C major") | A later ticket: it needs key estimation in Rust |
| Mode selector | A later game mode |
| Mic check, and *Identify* for a mic that needs identifying | Mic check (bd-p4.2); out for now (decision bd-snq) |

Until Phase 5 a singer is a **name** or **no name** (anonymous, shown as **"Guest"**; the mic tag beside it tells two guests apart), the same two kinds Results uses.

## Window sizes

Follows the [Library spec](doc-24%20-%20Library-Screen-Spec.md): no black bars, and `Stage` scales the same way. Sizes below are at the 1920×1080 reference size. Extra width goes to the parts area; extra height shows more slots per part. The screen color covers the whole window.

## Layout

- `<Stage>` + `<Screen variant="reduced">`: back button and "Who's singing?", and the hint bar. **No mic strip:** every mic on this screen already shows in a slot or in the add list with its level, so the strip would only repeat them (no screen shows it, decision bd-snq). Menu does nothing here: Mic check is out for now (bd-snq).
- **Screen color:** the song's vivid color from the Library, through `ScreenColor` (Library spec: "The vivid color carries over to Get Ready"): the same full-screen gradient, with no dark veil over it.
- **Same look as the Library** (2026-11-09): every surface on the color is the Library's `card-veil` (`rgba(13,11,20,.56)`) with its 2 px white 16% border and 32 px radius (slots 24 px); glyphs, the back button and steppers use `glyph-on-color`; tags are the Library card's tags; secondary text is white at 82% and 62%, never the gray `ink-soft`/`ink-muted` made for the stage background. Overlays keep the shared `Overlay` styles.
- **Content area:** from 32 px under the header to 24 px above the hint bar (about 176 to 958 px), the full 1728 px width, in two regions:

```
safe 96 ┌──────────────────────────────────────────────────────────────────────┐
        │ ‹  Who's singing?                                                    │ header 88
        ├──────────────────────────────────────────────────┬───────────────────┤ 32
        │ MARA'S PART  Higher     LEO'S PART  Lower        │ ┌────┐ Two Hearts │
        │ ┌──────────────────────┐ ┌──────────────────────┐│ │art │ Apart      │
        │ ▌① Ana              ▾ ✕│ ▌③ Ben                ▾││ └────┘ Mara & Leo │
        │ ▌  Normal   ▁▃▅▃▁      │ ▌  Easy   ▁▁▂▁▁        ││ ┌───────────────┐ │
        │ └──────────────────────┘ └──────────────────────┘│ │ ▶ Preview     │ │
        │ ┌──────────────────────┐ ┌──────────────────────┐│ ├───────────────┤ │
        │ ▌② Guest              ▾│ │ + Add a mic          ││ │Key    Last −2 │ │
        │ ▌  Hard  ⚠ isn't conn… │ └──────────────────────┘│ │‹ Original key›│ │
        │ └──────────────────────┘                         │ ├───────────────┤ │
        │                                                  │ │Guide vocal 50%│ │
        │                                                  │ │− ━━━━●───── + │ │
        │                                                  │ └───────────────┘ │
        │                                                  │ ┌───────────────┐ │
        │                                                  │ │   ⓐ START     │ │
        │                                                  │ └──────464──────┘ │
        │        1216                                  48  │                   │
        ├──────────────────────────────────────────────────┴───────────────────┤
        │ Ⓐ Singer and difficulty  Ⓧ Pick up  Ⓨ Remove  Ⓑ Back                  │ hint bar
```

1. **Parts area** (left, 1216 px, grows with the window). One column per part, side by side, with 48 px between columns.
   - **Part heading:** the part's label (`SectionLabel`): "Mara's part" when the song file names the part, else "Part A"; then its voice label in white 62% when Rust finds one ("Higher voice"). See "Part names and voices". A solo song shows "Part A" alone, so the screen reads the same for every song.
   - **Mic slots** (`MicSlot`, 112 px tall, 16 px apart), in the order they were placed (mic number order on a first setup), then **+ Add a mic** last. The order is kept in the last setup.
   - **Columns:** 1 part → slots in a grid of 2 columns; 2 parts → one column each; 3 parts → three columns.
   - More slots than fit scroll their column by slot inside a `FocusRegion`, with *+ Add a mic* always last.
2. **Sound card** (right, 464 px, top aligned with the part headings; 2026-11-09). It answers "which song, and how will it sound", not the Library's "which song should we pick", so it drops the Library card's year, genre, best score and preview bar. A `Panel` on `card-veil`, 28 px padding, 24 px between its two parts:
   - **The song:** 112 px `SongArt`, beside it the title (34 px display type, up to 2 lines) and "Artist · Duet · 4:05" in white 82% ("3 parts" for three, nothing for one).
   - **Three rows**, 12 px apart, each one focus stop on a darker inset (`rgba(13,11,20,.5)`, radius 22 px), in the order people use them: hear it, then adjust it.
     1. **Preview** (88 px): a filled play glyph in a white circle and "Preview", nothing else. Playing: a filled pause glyph in a lime circle, "Stop preview" and bars at the right. A plays or stops it.
     2. **Key** (two lines): "Key", with "Last time −2" on the right only when this song was sung before at another key (no explanation otherwise); under it a full-width `Stepper` "‹ Original key ›". A starts adjusting it, Left/Right change it, A finishes (edit mode, UI/UX Guidelines §5 rule 3).
     3. **Guide vocal** (two lines, only when the song has a separate vocal track): "Guide vocal" with the value on the right ("50%", "Off" at 0); under it the design system's `Slider` across the row, as Settings uses for volumes: − button, track with fill and knob, + button. The fill turns lime while the row has focus. Adjusted the same way as Key, in 10% steps; a click on the track sets it. See "Guide vocal".
   - **Start** sits under the card, 24 px below it, at the card's width: the screen's one primary `Button`, 80 px, radius 24, lime, with the confirm glyph.

### Mic slot anatomy

```
▌ ③  Ben                        ▾
▌    Easy        ▁▁▂▃▅▃▂▁
```

- An 8 px strip in the mic's color on the left edge, then the mic's `MicTag` number badge (56 px).
- **Name**, 32 px, one line with an ellipsis; "Guest" in white 62% for no name. A `chevron-down` icon after it says A opens the picker.
- A `close` button at the right end, shown on hover and focus, removes the mic (see "Moving and removing").
- Second line: the **difficulty** word ("Easy", "Normal", "Hard"), and the mic's `MicLevel`, filling the rest of the line. The slot itself changes nothing with Left/Right; difficulty is set in the singer picker.
- **Missing mic:** the slot dims to 60%, and the meter's place shows a warn `Notice` line: "Mic 2 isn't connected — it won't be scored". It returns to normal when the mic reconnects.
- **Needs identifying:** the same, with "Mic 2 needs identifying — it won't be scored".
- **+ Add a mic** variant: dashed outline, `plus` icon, "Add a mic" over "Pick it from the list; singing shows which one". Focus alone never listens; A opens the *Add a mic* list (see "Adding a mic, and the voice hint").

## Rules

### Defaults on entry

Rust decides them (`get_ready_setup`), so every entry path gets the same answer: Library, search, *Sing again* from Results.

1. **Mics, names and difficulties** come from the **last setup**, the one machine-wide setup used last on any song. It holds, per mic: name or no name, difficulty, part index.
2. A mic of the last setup that's no longer configured is left out. One that is configured but missing is kept, with its notice.
3. **Parts:** when the song has the same number of parts as the last setup, each mic keeps its part. Otherwise mics are split across parts in mic order (Mic 1 → A, Mic 2 → B, Mic 3 → A …); a solo puts every mic in Part A.
4. **No last setup yet** (first song ever): every connected configured mic gets a slot, as guests on Normal, split as in rule 3.
5. **Configured mics that aren't in the last setup** stay out: someone took them out on purpose. They're one *+ Add a mic* away.
6. **Key:** this song's last key, else 0.
7. **Sing again** from Results: the setup of that result, including names given on Results ([Results spec](doc-28%20-%20Results-Screen-Spec.md)). This is the last setup anyway, unless names were added afterwards.

### Saving

- **Guide vocal:** saved as the setting at every step, like the pause menu.
- **Setup:** every change to mics, names, difficulties or parts saves the last setup at once. Backing out to pick another song keeps it, so the next song opens the same way.
- **Key:** saved for this song when Start is pressed, not on every step, so trying keys and backing out doesn't change the song's memory.

### Part names and voices

UltraStar duet files can name their parts: `#P1:` and `#P2:` in the header, or `#DUETSINGERP1:` / `#DUETSINGERP2:` in older files. They're usually the original singers ("Freddie Mercury", "David Bowie"), but they're optional, and many files leave them out.

- **Label** (product owner, 2026-11-09): when the file names the part, it is called after that singer: "Mara's part" ("Tomas' part" when the name ends in s). Without a name it is "Part A", "Part B", "Part C". Rust's fallbacks ("Part 1", "Lead") count as no name. The label is used everywhere a part is named: the heading, "Add a mic to Leo's part", "Nobody on Leo's part — the guide vocal sings it", toasts. Saying whose part it was keeps the original singer apart from tonight's singers.
- **Voice label:** Rust compares each part's median note pitch, weighted by note length. When every neighbouring pair of parts differs by **3 semitones or more**, and no pair differs by 10–14 semitones (an octave written off by the chart, since scoring ignores octaves; decision 21), the parts get "Higher voice" and "Lower voice" (three parts: "Highest voice", "Middle voice", "Lowest voice"). Otherwise no part gets a label, so a label is never a coin toss. Many duets are two similar voices trading lines, and those show no label.
- It helps people choose a part without knowing the song: the deeper voice takes the lower part. It names no gender.

### Singer picker

A on a slot opens the **singer picker** overlay (`Overlay` + a list), titled "Who's singing on Mic 3?", with Mic 3's tag.

0. **Difficulty**, first: a `Segmented` Easy · Normal · Hard. A starts adjusting it, Left/Right change it and save, A finishes, all without closing the picker.

1. **Names** from this machine's name list, most recently used first, from Rust. A name on another slot shows that slot's `MicTag` beside it.
2. **Type a name**: as in Results' *Add a name*. A physical keyboard types straight into the field. With a pad, the picker becomes a sheet titled "Type a name" beside the slot's mic tag, with generous padding (52 px top, 60 px sides, 24 px between field and keys): the field, then the search overlay's `OnScreenKeyboard` below it at the same width, keys 76 px tall: 9 columns, letters and digits layers, A types, X deletes, RT adds a space, LT switches to digits, LB/RB move the cursor, *Done* confirms, B returns to the list. Names are capitalised as typed (each word starts upper case), at most 24 characters; an empty field does nothing on confirm. A typed name joins the name list.
3. **Guest** (no name), with "· no name" in `ink-muted`.
4. **Remove Mic 3 from this song**, last, in `danger` text (see "Moving and removing").

- **Picking a name already on another slot moves it here**: that slot keeps its mic and becomes a guest. A singer holds at most one mic per song (Guidelines invariant 3).
- Picking a name or *Guest* closes the picker and keeps the slot's difficulty. Back closes it, keeping a difficulty already changed.
- Initial focus: the slot's current singer, so A on a slot then A again keeps everything as it was. Up reaches Difficulty.

### Difficulty

Per slot, set in the singer picker's first row (product owner, 2026-11-07: Left/Right on a slot move focus). Per singer, not per song (product owner, 2026-11-09). It stops at Easy and Hard, without wrapping. **A new slot starts on Normal**; after that the last setup keeps each slot's difficulty. Changing it costs A, Up, A, Left/Right, A, B; picking a singer is the common change and stays one press.

### Adding a mic, and the voice hint

Nothing listens until the player asks: focusing or hovering *+ Add a mic* does not listen (2026-11-08). **A voice never adds a mic by itself** (2026-11-08): in a loud room several mics hear voices at once, and the loudest would win over the one the player wants. A voice only shows which row is which; the player always picks.

1. **A on *+ Add a mic*** opens the *Add a mic* list, titled after the part ("Add a mic to Leo's part", "Add a mic to Part B"; "Add a mic" with one part). Under the title a pulsing `mic` line reads "Sing into your mic: its row lights up. Then pick it." Below it: the configured mics without a slot, by number, with tag, input name and live meter; missing ones are listed dimmed and can still be picked.
2. **Voice hint:** while the list is open, every connected mic without a slot is watched. A row whose mic is voiced gets a focus-coloured outline and "Singing" with a pulsing `mic` icon in place of its input name, and keeps it until 1 s after the voice stops. Any number of rows can light at once. **Focus never moves on its own**, and the rows keep their order by mic number, so a noisy room can't make the list jump.
3. **What counts as a voice** is Rust's `voiced` decision on `mic_levels`, the same as the meters show (the existing `mics_listen` level stream; `mic_first_voice` isn't needed here).
4. Mics with a slot in any part aren't in the list, so a singer in Part A can't be pulled into Part B.
5. **A on a row adds that mic:** a slot appears at its number's place in this part as a guest on Normal, and **the singer picker opens on it straight away**, titled "Mic 4 added. Who's singing?", with focus on the first name that isn't on another mic (else *Type a name*). Picking a name, *Guest*, or Back closes it; Back leaves the slot as a guest. A short `ui_sound` confirms the add.
6. The list stops the preview when it opens, so the speakers don't light rows.
7. **Every configured mic has a slot:** there is no *+ Add a mic* tile in any part (2026-11-08). Removing a slot brings the tiles back. When only missing mics are free, the tile stays and the list shows them dimmed, without the voice line.
8. **Get Ready never mentions setting up a mic** (2026-11-08): no "Set up a new mic" row, no link to Settings › Mics. Mics are set up in Settings.

### Moving and removing

- **Pick up** (product owner, 2026-11-08): X lifts the focused slot, and **X places it again**: one button picks up and puts down. Lifted, it scales up 3% with a shadow and a white outline instead of the lime ring, with no label (the slot itself shows where it will land), and the arrows carry it through the layout live: Up/Down move it within its part (in a 2-column solo grid, Left/Right step through the grid), Left/Right move it to the neighbouring part at the same row. Other slots make room as it passes. B puts it back where it was picked up. A does nothing while a slot is lifted. Nothing is swapped: a slot only changes place, and keeps its mic, singer and difficulty. While a slot is lifted with X, the mouse doesn't move focus.
- **Mouse: drag and drop** (product owner, 2026-11-09). Press on a slot and move 8 px to lift it; it follows the same live reorder as the arrows, landing in the column under the pointer at the pointer's height. Releasing places it; Esc puts it back. The cursor is `grab` on slots and `grabbing` while dragging. There is no pick-up button.
- **Quick remove** (product owner, 2026-11-08): **Y** on a focused slot removes it, one press. Get Ready has no search, so the top face button is free here. Keyboard: Delete. Mouse: a `close` button at the slot's right end, shown on hover and focus. A toast says "Mic 3 (Ana) removed from this song."
- **Removing** from the picker: its last row, "Remove Mic 3 from this song", in `danger` text, for players who look there first. Removing takes the mic out of this setup; it isn't a destructive action (the mic stays configured), so there's no confirmation. Focus goes to the next slot in the column, or *+ Add a mic*. Swapping two singers is done in the singer picker too: picking a name that is on another mic moves it here.

### Key, guide vocal and preview

- **Key:** while adjusting, Left/Right step −6 … +6 and stop at the ends. "0" reads "Original key"; others read "−2", "+3". The target notes move with the key in Sing, so a transposed melody scores the same.
- **Preview** (A on Preview): plays the song from its preview section (`preview_start_ms`, else 30% in, as the Library) at the shown key and guide vocal level, **until it is stopped** or the song ends (product owner, 2026-11-09). No timer or countdown is shown.
- **Changing the key while it plays** retunes it live with `preview_set_key` (bd-p2.2's 300 ms crossfade), without restarting.
- **Guide vocal** (decision 22): the song's separate vocal track (the stem UltraStar files call `#VOCALS`), mixed under the music so singers can follow the original. It is the **same saved level as the pause menu's Guide vocal** (`guide_vocal_volume`, one level for every song), not a per-song value: Get Ready only adds a second place to set it, where people can hear it before singing. 0–100% in 10% steps; the setting's existing default is 50%. The preview plays the vocal stem at that level; changing it while the preview plays changes the mix at once. Songs without a vocal track have no row, and the preview plays the mixed song as it is.
- Start, Back, picking up a slot, opening any overlay or leaving the screen stops the preview.
- **No preview on entry.** The Library's preview stops when Get Ready opens, so the room is quiet for the meters and the voice hint.

### Start

- **Start is always enabled** (decision 19). With no slot, Sing plays the song with nobody singing (dim lanes, no cards), for "just play it". Guidelines invariant 7 ("Choose singers first") goes, because singers are optional.
- Missing mics don't block Start; Sing shows them as "Not scored" ([Sing spec](doc-26%20-%20Sing-Screen-Spec.md)).
- A part with no slot is fine: its heading shows "Nobody on Part B — the guide vocal sings it" (Guidelines invariant 6).
- Pressing Start saves the key, stops the preview and hands Sing the setup: song id, key, and per slot mic, part index, difficulty and singer, as `SingSlotConfig`.
- **Mics stay open into Sing:** Get Ready's level lease is released only after Sing's session has its own.

## Components

| Region | Component(s) |
| --- | --- |
| Frame | `Stage`, `Screen variant="reduced"` (title "Who's singing?", no mic strip), `HintBar` |
| Background | `ScreenColor` |
| Part heading | `SectionLabel` |
| Mic slot | `MicSlot` (new): `MicTag`, `Icon`, `MicLevel`, `Notice`, a `close` button; `lifted` and `dragging` states |
| Add a mic | `MicSlot` `variant="add"` (new) |
| Columns | `FocusRegion` |
| Sound card | `Panel` with `card-veil`, `SongArt`, `SoundRow` (new: inset row holding a label and note with a `Stepper` or a `Slider`, or the preview's filled play/pause glyph and `PreviewIndicator` bars) |
| Start | `Button` primary, 80 px, the card's width |
| Singer picker | `Overlay`, `SingerPicker` (new): `Segmented` difficulty, list rows with optional `MicTag`; with a pad, the name sheet: `SearchField`-style field and `OnScreenKeyboard` |
| Add-a-mic list | `Overlay`, the voice line (pulsing `mic` icon), list rows with `MicTag`, input name and `MicLevel`; a voiced row gets an outline and "Singing" |
| Messages | `Toast` |

**New components:** `MicSlot` (evolves `MicCard`, which is removed with `ReadyLobbyScreen` if nothing else uses it) and `SingerPicker` (sections are a list, so Phase 5's *This session* and *All profiles* add sections without a new component). `SoundRow` (new). Filled `play` and `pause` glyphs, if the icon set only has outlines. `Stepper` gets a signed display ("−2", "+3", a word for 0) if it lacks one. `Stepper` and `Slider` buttons use `glyph-on-color` on the screen color. The name field and its pad sheet are shared with Results' *Add a name*; whichever ticket lands first adds them to the design system.

## Data from Rust

| Data | Source | Status |
| --- | --- | --- |
| Song: title, artist, parts, length, preview start, screen color, vocal track (path, if any) | `library_song`, the song's `Song` | Exist |
| Mics: number, color, status, input name | `mics_list`, `mics_changed` | Exist |
| Live levels and voicing | `mics_listen` in `level` mode, `mic_levels` | Exist |
| Voice hint in the Add a mic list | `voiced` per mic from `mics_listen` / `mic_levels` | Exists; `mic_first_voice` is not used |
| Guide vocal level | setting `guide_vocal_volume` (read and write) | Exists; Get Ready writes it like the pause menu does |
| Preview with the vocal stem at a level | `preview_play(…, vocals_path, …)` already mixes the vocal file in; it gains `vocal_volume`, plus `preview_set_vocal_volume` for live changes | Partly exists |
| Preview until stopped | `preview_play` plays on until `preview_stop` or the song's end | Check: no built-in preview length may stop it |
| Preview at a key, live retune | `preview_play(…, key_shift)`, `preview_set_key`, `preview_stop` | Exist (bd-p2.2) |
| Start the song | `sing_session_start(song_id, song, key_shift, slots)` | Exists |

**Rust changes this spec needs**

| Change | Why |
| --- | --- |
| `get_ready_setup(song_id) -> GetReadySetup`: slots (mic, part index, singer, difficulty), key, `last_key` (optional, for "Last time"), and per part its file name (optional) and voice label (optional), applying the rules in "Defaults on entry" and "Part names and voices" | Defaults and voice labels are decisions, so Rust makes them |
| The parser reads `#DUETSINGERP1` / `#DUETSINGERP2` too (today only `#P1`, `#P2` and `#DUETARTISTP1/2`), and `#P3`; `SongPart` tells a name from the file apart from its fallback | Older duet files lose their names today, and the fallback must not be shown |
| `setup_save(slots)`: the machine-wide last setup, in the store | Saving on every change. `song_prefs.last_setup` exists per song but is never written; the last setup is machine-wide, so it needs its own row |
| `song_key_save(song_id, key)`, or saving the key in `sing_session_start` | The key is remembered at Start. Today only `sing_session_finish` writes `last_key`, so a quit song forgets it |
| `names_list() -> Vec<String>` (most recently used first) and adding a typed name | The picker's names come from Rust. Results' name picker uses the same list |
| `preview_play` takes a vocal level, and `preview_set_vocal_volume(level)` changes it live | The guide vocal is heard in the preview at the level the player sets |
| Voice labels skip octave gaps (decision 21) | Part of `get_ready_setup`'s voice labels |
| Remove `default_difficulty` from settings (decision 26) | New slots start on Normal |

## Input mapping

The global map is [Input Map and Domain Model](../product/doc-3%20-%20Input-Map-and-Domain-Model.md); the shell owns Back. Menu does nothing on Get Ready: Mic check is out for now (decision bd-snq).

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move between slots, parts and the song card | D-pad | Arrows | Hover |
| Open the singer picker on a slot | A | Enter | Click the name |
| Change a slot's difficulty | A, Up to Difficulty, A, D-pad Left / Right, A | Enter, Up, Enter, Left / Right, Enter | Click the name, then a segment |
| Pick up a slot, move it, place it, put it back | X, then D-pad, X, B | F, then arrows, F, Esc | Drag the slot and drop it; Esc while dragging puts it back |
| Remove a mic from this song | Y; or A, then the picker's last row | Delete; or Enter, then the last row | The slot's `close` button; or the picker's last row |
| Find which row is your mic | A on *+ Add a mic*, then sing: its row lights | Enter, then sing | Click it, then sing |
| Add a mic from the list | A on *+ Add a mic*, then A on a row | Enter, then Enter | Click it, then click a row |
| Change the key | A on Key, D-pad Left / Right, A | Enter, Left / Right, Enter | Click ‹ › |
| Preview | A on Preview | Enter | Click it |
| Change the guide vocal | A on Guide vocal, D-pad Left / Right, A | Enter, Left / Right, Enter | Click − / +, or a spot on the track |
| Start | A on Start | Enter on Start | Click Start |
| Back | B | Esc | Back button, right-click |

**Left and Right move focus**, spatially between columns and to the Sound card, on Key and Guide vocal too: those are value rows, adjusted with A first (edit mode, UI/UX Guidelines §5 rule 3).

- Up from a part's first slot goes nowhere (the header isn't in the focus graph).
- Down from a part's *+ Add a mic* goes to Start.
- Left/Right from a slot go to the nearest slot or tile of the neighbouring part, at the same height; Right from the last part goes to the Sound card row at that height.
- On the right, Up/Down move between Preview, Key, Guide vocal and Start; Left from any of them goes back to the last part.

**Hint bar**, in order:

| Focus | Hints |
| --- | --- |
| Slot | Ⓐ Singer and difficulty · Ⓧ Pick up · Ⓨ Remove · Ⓑ Back |
| Lifted slot | ✛ Move · Ⓧ Place · Ⓑ Put back |
| + Add a mic | Ⓐ Choose a mic · Ⓑ Back |
| Key | ✛ Move · Ⓐ Adjust · Ⓑ Back |
| Preview | Ⓐ Preview / Stop preview · Ⓑ Back |
| Guide vocal | ✛ Move · Ⓐ Adjust · Ⓑ Back |
| Key or Guide vocal (adjusting) | ✛ Adjust · Ⓐ Done · Ⓑ Cancel |
| Start | Ⓐ Start · Ⓑ Back |
| Singer picker | Ⓐ Select · Ⓑ Cancel; on Difficulty ◀▶ Difficulty · Ⓑ Close; on the name field with a pad, the search keyboard's hints |

## Focus

- **Initial focus on entry:** Start, when there is at least one slot with a connected mic. Otherwise the first part's *+ Add a mic*, so A opens the list; with no tile, Start.
- **Regions:** part columns ↔ Sound card, as in Input mapping. The header isn't in the focus graph.
- **Focus memory:** none across songs; each entry starts as above. Returning from an overlay (picker, Add a mic list) restores the focus it had, except after adding a mic, where focus is on the new slot.
- **When the focused item disappears:** a removed or moved slot moves focus to the next slot in its column, or *+ Add a mic*. A mic removed from Settings while open does the same.
- **Loops:** none; difficulty, key and guide vocal stop at their ends.
- **Focus looks like the Library's:** the lime ring only. A focused slot, card or control keeps its background; nothing darkens or lightens (2026-11-09).
- **Mouse:** hover moves the logical focus without a ring and never scrolls a column. Hovering *+ Add a mic* doesn't listen.

## Scaling with players and mics

| | 1 part | 2 parts | 3 parts |
| --- | --- | --- | --- |
| 1 mic | One slot + Add, in the 2-column grid | Mic 1 on A; B shows "Nobody on Part B" | Mic 1 on A |
| 2 mics | One row of two | One each | A and B; C empty |
| 4 mics | Two rows of two | Two each | 2, 1, 1 |
| 8 mics | Four rows of two + Add (fits) | Four each + Add (fits) | 3, 3, 2 |
| 12 mics | Scrolls by row | Six each, scrolls | Scrolls |

- **Party larger than the number of mics:** nothing to do. Names are labels; next song, pick other names.
- **No cap on mics** (Guidelines invariant 10); the layout is judged at up to 8.

## States

| State | Behavior |
| --- | --- |
| No mics configured | Parts show no slots and no *+ Add a mic* tile; focus starts on Start, which plays the song with nobody singing. |
| Mics configured, none connected | Slots restored as usual, each with its notice. Start works. |
| Mic unplugged while open | Its slot dims and shows the notice; a `Toast` also says so, from the shell. |
| Mic plugged back | Notice goes, meter returns. |
| Song broken | Never reaches Get Ready (Library and search refuse it). |
| Preview fails | The row returns to "Preview"; a toast "Couldn't play a preview". |
| Song has no vocal track | No Guide vocal row; the preview plays the song file as it is. |
| Long song title or name | One line with an ellipsis. |
| Reduce motion | No pulse on the voice line or a lit row; the added slot appears without sliding in; a lifted slot doesn't scale, it only gets its outline and shadow. |

## Copy

- Parts: "Mara's part", "Tomas' part", or "Part A", "Part B", "Part C"; "Higher voice", "Lower voice", "Highest voice", "Middle voice", "Lowest voice"; empty: "Nobody on Part B — the guide vocal sings it".
- Slot: "Guest" (no name), "Easy", "Normal", "Hard"; "Mic 2 isn't connected — it won't be scored", "Mic 2 needs identifying — it won't be scored".
- Add: "Add a mic", "Pick it from the list; singing shows which one".
- Picker: "Who's singing on Mic 3?", "Difficulty", "Type a name", "Guest · no name", "Remove Mic 3 from this song"; name sheet: "Type a name", "Done"; Add a mic list: "Add a mic to Leo's part", "Add a mic to Part B", "Add a mic", "Sing into your mic: its row lights up. Then pick it.", "Singing", "Mic 4 added. Who's singing?".
- Sound card: "Who's singing?" (header), "Artist · Duet · 4:05", "Preview", "Stop preview", "Key", "Original key", "Last time −2", "Guide vocal", "Off".
- Start: "Start".
- Toasts: "Couldn't play a preview", "Mic 3 (Ana) removed from this song.", "Ana (Mic 1) placed in Leo's part."
- Hints: "Singer and difficulty", "Pick up", "Remove", "Move", "Place", "Put back", "Choose a mic", "Key", "Preview", "Stop preview", "Guide vocal", "Start", "Select", "Cancel", "Close", "Difficulty", "Back".

## Navigation

| From | To |
| --- | --- |
| Library or search, A on a song | Get Ready for that song |
| Results, *Sing again* | Get Ready with that result's setup |
| Start | Sing |
| Back | Where it was opened from: the Library, or search with its query (Shell spec). From Results' *Sing again*: the Library |

## Removals

- `ReadyLobbyScreen.tsx`, and `SongCard.tsx` and `MicCard` if nothing else uses them.
- The `get-ready` route's legacy rendering in `LegacyScreenRouter.tsx`.
- Legacy `localStorage` player data once Results no longer reads it.

## Changes to other documents

Applied on 2026-11-09, except the Results row: doc-28 is a draft in another session, which takes it over. Also applied: legacy doc-20, the legacy index doc-17 and superseded doc-14 point here.

| Document | Change |
| --- | --- |
| [UX Concept](../product/doc-1%20-%20UX-Concept.md) | §5.3 points to this spec and summarizes it. The guide vocal is set on Get Ready and in the pause menu (§9's Audio row). Key: no key name in v1 until key estimation exists. Defaults: mics not in the last setup stay out. Video isn't on Get Ready: it's only the Settings switch. Parts read "Mara's part" when the file names them, else "Part A", with a voice label |
| `AGENTS.md` §6.3, §7 | This spec is in the approved list. |
| [Shell spec](doc-8%20-%20Shell-Screen-Spec.md) | Get Ready hint rows as above. The reduced header on Get Ready reads "Who's singing?"; Get Ready has no Mic check (bd-snq). The listening-screen row drops Get Ready |
| [Library spec](doc-24%20-%20Library-Screen-Spec.md) | The Get Ready row: drop "Owns the 'Set up mics' path" (Get Ready never offers mic setup). Get Ready uses the screen color and `card-veil` |
| [Input Map](../product/doc-3%20-%20Input-Map-and-Domain-Model.md) | On Get Ready, X picks up and places a slot (not "remove mic"), and Y removes a mic, since the screen has no search. Mouse: drag and drop |
| [Sing spec](doc-26%20-%20Sing-Screen-Spec.md) | Guide vocal is set in the pause menu **and on Get Ready**, still one level for every song (decision 15 there). A song started with no singers plays with dim lanes and no cards |
| [Settings spec](doc-27%20-%20Settings-Screen-Spec.md) | Music volume's help and decision 6: the guide vocal is set in the pause menu and on Get Ready. Remove the Gameplay › Difficulty row and `default_difficulty`, and its decision 8 (decision 26 here). Music videos is the only video choice |
| [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md) | Invariant 7 ("Choose singers first") is removed: Start is always enabled. Types: Phase 2 singers are name or no name |
| [Results spec](doc-28%20-%20Results-Screen-Spec.md) (draft) | Its name picker reads the Rust name list (decision 27). A singer with no name shows as "Guest" next to the mic tag, as here |
| [Design System](../design/doc-6%20-%20Design-System.md) | `MicSlot` (with `close`, `lifted`, `dragging`), `SingerPicker` and the name sheet, `SoundRow`, filled `play`/`pause` glyphs, signed `Stepper`; `MicCard` removed |
| Legacy: doc-20 | Points to this spec |

## Decisions

Product owner's decisions in bd-p2.8, from 2026-11-07 unless dated:

1. Left/Right on a slot move focus. Difficulty is the first row of the singer picker.
2. No mic strip in Get Ready's header: the slots already show every mic and its level.
3. No video choice on Get Ready. Videos are the Settings switch only.
4. Part headings show the file's part name and, when the ranges clearly differ, a voice label. Named parts read "Mara's part", unnamed ones "Part A" (2026-11-09).
5. X picks a slot up and X places it (one button); the arrows move it live, B puts it back. No swapping. Remove is the last row of the singer picker (2026-11-08).
6. In pad mode, *Type a name* turns the picker into a sheet: title, field and the on-screen keyboard at the same width (2026-11-08).
7. A singer with no name is shown as "Guest" (2026-11-08).
8. Nothing listens until A on *+ Add a mic*, and a voice never adds a mic: it only lights that mic's row in the list, and the player picks (2026-11-08).
9. Singers map to mics as **Slots by part**: each part lists its mic slots. No Mic board (2026-11-08), no Singers first (2026-11-09).
10. Adding a mic opens its singer picker straight away (2026-11-08).
11. Y on a slot removes its mic, one press (2026-11-08).
12. No *+ Add a mic* tile when every mic has a slot, and Get Ready never offers to set up a mic (2026-11-08).
13. Difficulty is per singer and a new slot starts on Normal (2026-11-09).
14. With a mouse, slots move by drag and drop. A lifted slot has no "Place here" label, and focus never changes a background (2026-11-09).
15. Preview is its own focus stop, not A on the Key control; play and pause are filled glyphs (2026-11-09).
16. The right side is a Sound card: the song, then Preview, Key and Guide vocal as rows, then Start. No header or bottom-bar placement (2026-11-09).
17. Preview plays until stopped; Preview, Key and Guide vocal carry no explanation text (2026-11-09).

Product owner's answers to the open questions, 2026-11-09:

18. Mics configured since the last setup stay out until someone adds them ("Defaults on entry" rule 5).
19. Start is always enabled, also with no mic on the song: the song then plays with nobody singing.
20. The key is shown in words only ("Original key", "−2"); no key name until Rust can estimate keys.
21. Voice labels need 3 semitones or more between neighbouring parts, and a gap of 10–14 semitones counts as an octave error and gets no label.
22. Guide vocal is also set on Get Ready, as the same single level as the pause menu, starting at the existing 50%.
23. No undo after Y removes a mic.
24. No action to swap two parts' singers; pick up and drag cover it.
25. No warning at Start for an unplugged mic: the slot's notice is enough.
26. Settings loses its Difficulty row and `default_difficulty`.
27. The singer picker reads a name list kept in Rust, shared with Results.
28. Removing names from that list is a later Settings ticket, not Phase 2 and not Get Ready.
29. The Sound card shows no best score.

## Open questions

None. All were answered on 2026-11-09 (decisions 18–29).
