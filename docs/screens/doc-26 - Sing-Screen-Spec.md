---
id: doc-26
title: Sing Screen Spec
type: specification
created_date: '2026-11-07T12:00:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - spec
  - approved
---
# Screen: Sing

> Sing a song, with the pause menu and auto-pause. Derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md) §5.4 and decided by the product owner on 2026-11-07 in bd-p2.9, through prototype review. Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md). Where this spec differs from another document, see "Changes to other documents".

## Encore (2026-11-15)

Sing is built in Encore. Its reference is the workbench frame **Encore Sing**; **Encore Get Ready into Sing** shows how it arrives. Where the text below describes the After Hours look (the lime focus ring, the screen-colour ground, dimmed tiles, After Hours components and sizes), this section wins; behaviour not mentioned here is unchanged.

- **No grain and no song colour** on Sing: the cover isn't on screen, so nothing for the colour to refer to. Behind the lanes is the song's video, or its blurred cover, under a warm veil.
- **Lanes** are see-through warm panels with an ivory now-line. Notes are dark capsules with an ivory edge (dimmed once missed), golden notes yellow with a star, freestyle dashed. A singer's pitch is a round dot in the mic's colour with an ink ring and an ivory halo while on the note; the fading trail stays.
- **The pitch range is fixed for the whole song**, per part: from its lowest to its highest note with a semitone spare at each end, never fewer than 14 semitones. It no longer re-centres line by line; only a key change moves it.
- **Lanes setting:** combined (one lane per part, its singers sharing it) or split (one lane per singer), as before.
- **Top:** one score pill per mic (number disc in the mic's colour, name, score; a line rating replaces the name for a moment in the mic's colour), the time pill, and the overview strip under them (phrases, golden notes, click to seek).
- **Lyrics:** the line in Bricolage, wiping syllable by syllable from grey into ivory; the next line small under it; three lead-in dots after a rest.
- **Also:** the title with its cover lower left for the first seconds, the skip pill lower right during long gaps, the count-in, and the pause menu as a column of pills (Resume, Restart song, Key − +, Guide vocal − +, Singers − +, End song, Quit to library, with their confirmations).

**Changed by [Hear the Singers](doc-34%20-%20Hear-the-Singers-Spec.md) (doc-34, approved 2026-11-16):** the pause menu gets a **Singers** row after Guide vocal (`voice_volume`, 0 is off), adjusted like Guide vocal and heard on resume: the mics are muted while paused. The reference is Approved in the workbench; bd-p2.36.11 wires it.

**Status:** approved 2026-11-07 · planned (bd-p2.23) · **Reference:** the workbench at [`/?workbench=sing`](/?workbench=sing) (the After Hours HTML prototype was deleted on 2026-11-15). Test videos aren't committed: `scripts/still-workbench-videos.ts` makes the workbench's video stills from local files in `docs/screens/references/sing/local/` when a machine has them.

## Purpose

Sing. Nothing competes with the song and the video. There is no screen heading.

## Window sizes

Follows the [Library spec](doc-24%20-%20Library-Screen-Spec.md): no black bars, and `Stage` scales the same way. Sizes below are at the 1920×1080 reference size. Lanes, lyrics and the overview take extra width, and lanes take extra height. The background covers the whole window. The prototype's 16:9 frame with black around it is only a review frame.

## Layout

Full-bleed inside `<Stage>`, with no header and no hint bar during the song. Controls and text stay in the safe area (96 px left/right, 56 px top, 44 px bottom).

```
┌──────────────────────────────────────────────────────────────┐
│ ▌① Ana 4,120 Great!  ▌③ Chris 3,980     ▌② Ben 2,210    2:17/3:42 │
│ ▬▬▬ ▬▬▬▬ ▬▬▬ ▬▬│▬▬ ░░░ ░░░░            ░░░░ ░░░  (overview) │
│ Part A ①③                                                    │
│ ─ (ours) (to) ◉▶(know)      (Sing)(it)(out)    (lane)        │
│        Every light is ours to know                           │
│        Sing it out across the water                          │
│ Part B ②④                                                    │
│ ─ (ours) (to) ◉▶(know)      (Sing)(it)(out)    (lane)        │
│        Every light is ours to know                           │
│        Sing it out across the water          Ⓐ Skip break    │
└──────────────────────────────────────────────────────────────┘
```

**Background.**

- **With a video:** the whole picture always shows, fitted and never zoomed or cropped, over the soft blur. Its edges fade into the blur over 28 px, on the sides that have empty space.
- **Soft blur:** the same video, scaled to cover the screen, at the look of a 26 px blur and 55% brightness. Each frame blends into the last at about 5%, so a hard cut fades at the sides over about a second instead of flashing. Build it from a small copy of the frame or `VideoCanvas`'s shader, not a large CSS blur (guidelines §9).
- **With no video, or videos off in Settings:** the song's cover, blurred the same way and still.
- **Over either:** a scrim of 8%, no more. The video stays visible, and everything on it carries its own contrast.

**Score bar.** Top of the safe area, 88 px high, full safe width.

- One `ScoreCard` per active mic, in one row, ordered by part and then mic number, with a 26 px extra gap between parts. A card is at most 380 px wide, left aligned.
- A card has the mic's color strip, the mic number in a color chip, the singer's name, the score, and the line rating word to the right of the score. No rank, combo or difficulty.
- The time ("2:17 / 3:42") sits at the right end in its own 158 px chip.
- From 5 mics the cards are narrower: score 26 px and rating word 20 px. A score of 10,000 drops to 22 px so that it fits next to "Perfect!".

**Overview.** Right under the score bar, 14 px high, full safe width. It shows the whole song:

- Rounded blocks for each sung stretch, with all parts merged into one row.
- What has passed is solid ink, and what is coming is 38% ink. Gold notes are gold, 62% while still to come.
- A white marker, with a dark edge, shows the current position.

**Lanes.** Below the overview. The lane mode is a setting: **Per part** (one lane per part, every mic on that part draws in it) or **Per mic** (one lane per mic, grouped by part). Default Per part.

| Lanes on screen | Layout |
| --- | --- |
| 1 or 2 | Full width, stacked, with lyrics under the lane or under the part's group |
| 3, Per part | 2×2 with one empty cell, where the video shows. Each part keeps its lyrics under its own lane |
| 3 or more, Per mic | Two columns inside each part, with that part's lyrics full width below. An odd lane leaves an empty cell |

| Lane | Now line from its left edge | Speed | Read-ahead |
| --- | --- | --- | --- |
| Full width (1728 px) | 360 px | 300 px/s | About 4.5 s |
| Half width (857 px) | 130 px | 220 px/s | About 3.3 s |

- **Look:** a 14% dark tint and a 1 px, 20% ink outline. The now line is 3 px at 60% ink, not lime.
- **Part with no mic:** a dim lane at 50% with notes and no pointer, and dimmed lyrics.
- **Label:** top left inside the lane. With more than one part, "Part A" and the mic chips. In Per mic, the chip and the singer's name. With one part and Per part, no label.
- **Height:** a window of 14 semitones around the current line. It glides to the next line only between lines, and it doesn't move while a line is being sung.

**Notes.** Capsules scrolling right to left, 30–38 px high by lane height.

- **Empty:** a dark body at 55%, with a 3 px ink outline.
- **Gold:** gold outline, a dark gold body, and a star above the end.
- **Freestyle:** dashed outline, no score.
- **Missed:** dimmed outline once passed.
- **Syllable:** centered in the note at 20–24 px, ink with a dark edge. It never shrinks below 20 px, so a syllable longer than its note runs past the note's ends.
- **Fill:** bands. The note is divided into one horizontal band per mic in that lane, in a fixed order, and each band fills in its mic's color where that mic hit. A lone mic fills the whole note.

**Pointer.** One per mic, in the mic's color, with no number: a disc with a white rim and a tip pointing at the incoming notes.

- The disc is centered on the now line. Radius 13, 15 or 18 px by lane height.
- On pitch, it glows white and throws small sparks from the tip, gold on gold notes.
- A short fading trail in the mic's color follows it while voiced.
- Idle (not voiced): darker and greyer, fully opaque, so nothing shows through it.
- Pointers at the same height fan out to the left. In a crowded half-width lane they overlap rather than leave the lane.
- The whole symbol stays inside the lane even when the pitch is outside the window.

**Lyrics.** Under the lane or the part's group, with no box. Text has its own dark edge.

| Layout | Current line | Next line | Block height |
| --- | --- | --- | --- |
| 1 lane | 72 px | 40 px | 268 px |
| 2 lanes | 60 px | 32 px | 144 px |
| 2×2, Per part | 46 px | 26 px | 112 px |
| Per mic, 1 part | 60 px | 32 px | 144 px |
| Per mic, 2 parts | 50 px | 28 px | 124 px |
| Per mic, 3 parts | 40 px | 24 px | 104 px |

- The sung part of the current line wipes in lime, syllable by syllable.
- A coming line shows dimmed until it starts.
- **Lead-in:** three dots to the left of the line count its last 3 seconds, when it follows a rest of 3 s or more. There is no "Next line in" text.
- In a gap over 10 s, only the next line shows, small, until its last 5 seconds, when it moves to the main position with the dots.

**Song title.** Lower left, title 64 px and artist 32 px, for the first 4 seconds of the song, or until 1 s before the first line if that's sooner. It fades over 0.6 s. The next-line preview stays hidden while it shows.

**Skip prompt.** Bottom right, level with the last lyric block, while a skip is offered: the confirm glyph in lime plus the label, on a dark pill. It is the only control on screen during the song.

**Count-in.** After a resume, a 220 px number counts 3, 2, 1, centered over the first lane.

**Primary action.** During the song, only the Skip glyph when offered, plus the lyric wipe. In the pause menu, Resume.

## Pause menu and dialogs

Centered `Menu` over the 86% pause scrim. Width 680 px. The song and video stop.

| Row | Behavior |
| --- | --- |
| Title | "Paused", with the song and artist under it |
| Resume (primary) | Resumes with the count-in |
| Restart song | Asks first |
| Key ‹ −2 › | A starts adjusting it, Left/Right change it, −6 to +6, A finishes and B puts it back (edit mode, UI/UX Guidelines §5 rule 3). Applies when you resume, from the start of the current line. A note under the menu says so while it differs |
| Guide vocal ‹ ▬▬ › | Adjusted the same way as Key, in 10% steps, from 0 to 100%. Only shown when the song has a separate vocal track. It's one saved level for all songs, also set on Get Ready ([Get Ready spec](doc-29%20-%20Get-Ready-Screen-Spec.md)), so turning it off stays off in the next song until someone turns it up |
| End song | Saves the score and goes to Results |
| Quit to library | Asks first, then saves nothing |

Key and Guide vocal have no in-song shortcuts and no preview: they live in this menu, and people hear the change when they resume. Music volume stays in Settings, and difficulty can't change here.

**Confirmations** use the same `Menu`, with focus on the safe option:

- "Quit without saving scores?": Keep singing · Quit to library.
- "Restart the song?", "Scores so far are lost.": Keep singing · Restart song.

Back returns to the pause menu.

**Auto-pause** uses the same `Menu`, and stops the song like Pause:

| Cause | Title and text | Actions |
| --- | --- | --- |
| A mic in the song goes missing | "Mic 2 disconnected", "Plug it back in or continue without it." | Continue without Mic 2 · End song |
| That mic returns while this shows | "Mic 2 is back", "Scoring continues on Mic 2." | Continue · End song |
| No working sound output | "No sound output", "The speakers or TV stopped responding. Check the connection, then try again." | Try again · End song |

Continue, Try again and Back resume with the count-in. Switching outputs, for example through "Follow system default", does not pause: only having no working output does.

After Continue, a missing mic's card dims, shows "Not scored", and keeps the points it had, and its pointer is gone. If the mic returns later, scoring quietly picks up again.

## Timing and scoring rules

- **Resume:** the song goes back to 3 s before the current line, or 3 s before the pause point in a gap, and plays over the count-in. Pausing during a count-in restarts that same count-in.
- **Seeking:** Left/Right jump 5 s, and clicking the overview jumps there. Both clear the count-in.
- **Furthest point:** Rust keeps the furthest point the song has reached. Below it, resume or seek draws pointers and earns nothing, and no rating or line result is produced. Fills after the new position are removed. So pausing and seeking can never raise a score.
- **Forward:** a jump forward gives up the notes it passes.
- **Skip:** offered when no part sings for over 10 s, with more than 4 s of the gap left: "Skip intro", "Skip break", "Skip outro". Intro and break land 3 s before the next line. Outro goes to Results. The song's natural end also goes to Results.
- **Line ratings:** Rust rates each mic at the end of each line from the share of the line it hit: Good from 50%, Great! from 75%, Perfect! from 95%, and nothing below 50%. These are starting values for play tests. The word stays 1.6 s, and **Line rating messages** in Settings turns them off.
- **Silent mic:** a mic that voiced nothing during a whole line dims its card until it next sings. No message.
- **Combo:** not shown. Rust keeps counting it, and the Results spec decides whether to show it.
- **Score rules:** otherwise unchanged from bd-p2.4.

## Components

| Region | Component(s) |
| --- | --- |
| Frame | `Stage`, the Shell's `sing` route |
| Background | `VideoBackdrop` (new), `VideoCanvas` logic |
| Score bar | `ScoreCard`, `RatingPop` |
| Overview | `SongOverview` (new) |
| Lanes, notes, pointers | `HighwayCanvas` (new) |
| Lyrics | `LyricLine` |
| Skip | `SkipPrompt` (new), `InputGlyph` |
| Title, count-in | Plain text on the design system's type tokens |
| Pause, confirmations, auto-pause | `Menu`, `Overlay`, `Stepper` (new), `Slider` |
| Hints in menus | `HintBar`, `InputGlyph` |

**New components:**

- `HighwayCanvas`: the production renderer for lanes, notes, pointers and sparks. It draws only, in one canvas, and follows invariant 6.2.5 (HiDPI).
- `SongOverview`: the strip and its click target, which is 28 px high so it's easy to hit.
- `VideoBackdrop`: the fitted video, edge fade, soft blur and no-video cover.
- `SkipPrompt`: the pill and glyph.
- `Stepper`: a signed value with arrows. Get Ready expects one too.

**Changes to existing components:**

- `ScoreCard`: remove rank and avatar. Rating word beside the score. Narrow form. "Not scored" state.
- `RatingPop`: Good, Great!, Perfect! as plain words, Perfect! in gold and not lime. Remove Golden! and Missed. Stays 1.6 s.
- `LyricLine`: no box, a dark edge on the text, sizes from the table, ink dots, no part badge.
- `Menu`: rows that hold a `Stepper` or `Slider`, and a note line.
- `PitchLane`: stays as a gallery reference only, updated to match `HighwayCanvas`, or removed if that's simpler.

## Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Pause | Menu, B | Esc, Backspace, Space, P | None |
| Skip, when offered | A | Enter | Click the prompt |
| Back or forward 5 s | D-pad Left / Right | Left / Right | None |
| Jump anywhere | None | None | Click the overview |
| Menu: move focus | D-pad Up / Down | Up / Down | Hover moves logical focus, no ring |
| Menu: change Key or Guide vocal | A, then D-pad Left / Right, then A (B cancels) | Enter, Left / Right, Enter (Esc cancels) | Click the row's left or right side |
| Menu: choose | A | Enter | Click |
| Resume or cancel | B, Menu | Esc, Backspace; also Space and P in the pause menu | Right-click |

Everything is reachable by pad alone and keyboard alone. The mouse is a convenience and has no pause control during a song, because anyone with a mouse has a keyboard nearby. Other buttons do nothing during a song, and Mic check doesn't open. Toasts stay suppressed.

**Hint bar:** none during the song. In menus: Ⓐ Select · Ⓑ Resume, or Cancel in a confirmation and Continue in auto-pause; Ⓐ Adjust on a Key or Guide vocal row, and while adjusting: ◂ ▸ Adjust · Ⓐ Done · Ⓑ Cancel.

## Focus

- **Initial focus:** none during the song. In any menu, the primary item, or the safe option in a confirmation.
- **Focus order:** top to bottom in the menu, with no wrap.
- **Return:** Back from a confirmation returns to the pause menu.
- **Disappearing focus:** if the song has no vocal track, the Guide vocal row doesn't exist. An auto-pause over the pause menu replaces it, and the pause menu doesn't return behind it.
- **Loops:** none.

## Scaling with players and mics

| | Per part | Per mic |
| --- | --- | --- |
| 1 part, 1 mic | One lane, one pointer, one card | The same |
| 1 part, 2 mics | One lane, two-band notes | Two full-width lanes |
| 1 part, 4 mics | One lane, four-band notes | 2×2 |
| 1 part, 8 mics | One lane, eight-band notes | 2 columns of 4 rows |
| 2 parts, 8 mics | Two lanes, four bands each | Two sections, 2×2 each |
| 3 parts | 2×2 with an empty cell | Three sections, in two columns |

- The parser reads at most 3 parts (P1–P3), so that is the largest layout.
- Eight bands get thin, so that case needs judging on a TV.
- A party larger than the number of mics changes nothing here. Names come from the setup.

## States

| State | Behavior |
| --- | --- |
| Song starts | The intro plays with the title. Nothing else appears until the first line nears |
| Mic missing at the start | Its card shows "Not scored" from the start, with no auto-pause |
| No mic on a part | Dim lane and dimmed lyrics |
| No mics at all | No cards. Lanes are dim, and the song plays with the overview and time. Get Ready's Start is always enabled, so this is how "just play the song" looks |
| Video fails to play | The no-video background, with no message |
| Song has no vocal track | No Guide vocal row |
| Long name | One line with an ellipsis |
| Reduce motion | No sparks, rating pop or title fade, and the soft blur doesn't change during the song |

## Copy

- Skip: "Skip intro", "Skip break", "Skip outro".
- Ratings: "Good", "Great!", "Perfect!". Card: "Not scored".
- Pause: "Paused", "Resume", "Restart song", "Key", "Guide vocal", "Singers", "End song", "Quit to library".
- No note under the pause menu: a changed key is heard on resume, and nothing explains it (product owner, 2026-11-07).
- Confirmations: "Quit without saving scores?", "Keep singing", "Restart the song?", "Scores so far are lost."
- Auto-pause: as in the table above.
- Lane labels: "Part A", "Part B", "Part C". Anonymous singer: "Mic 4".
- Settings: "Lanes", "Per part", "Per mic".
- Hints: "Select", "Change", "Resume", "Cancel", "Continue".

## Data from Rust

| Data | Source | Status |
| --- | --- | --- |
| Clock | `playback-tick` (`position_ms`, `duration_ms`, `finished`, `vocal_volume`) | Exists |
| Chart | `Song` with parts, lines and notes, from the setup | Exists |
| Per-mic pitch, voicing, hit, active note | `sing_frame` (`display_pitch`, `is_voicing`, `is_hit`, `active_note`) | Exists |
| Score | `sing_score` | Exists |
| Mic lost and returned, and so "Not scored" on its card | `mics_changed` status for a mic in this session | Exists |
| Pause, resume, seek playback | `pause_media_playback`, `resume_media_playback`, `seek_media_playback` | Exists |
| Guide vocal level | `set_media_vocal_volume`, setting `guide_vocal_volume`, `initial_vocal_volume` on `start_media_playback` | Exist, but today's Sing ignores the setting: the pause menu must save to it, and new songs must start from it |
| Line ratings on or off, reduce motion, video default | Settings `line_ratings`, `reduce_motion`, `video_default` | Exist |
| Start, restart, finish, stop a session | `sing_session_start`, `sing_session_restart`, `sing_session_finish`, `sing_session_stop` | Exist |

**Rust changes this spec needs**

| Change | Why |
| --- | --- |
| `sing_session_seek(position_ms)`, with a furthest-point gate in `ScoreCalculator`, and seeking the audio and video | Resume, Left/Right, overview and Skip. Today's per-note cap would let re-sung notes earn points |
| `sing_session_set_key(key_shift)`: retranspose the session and restart playback at the new key and position | Key in pause. `start_media_playback` takes a key, and only the preview can retune mid-stream |
| `sing_line_end` gains `rating` (optional Good, Great, Perfect) and `silent` | Rust decides ratings and silent lines; today it sends only `hit_ratio` |
| A timeline from `sing_session_start`: gaps with their kind and landing point | Skip offers are logic, so they belong in Rust |
| New setting `lane_mode` (`part` or `mic`), default `part` | The lane setting |
| An event when no output can be reopened, and when one returns | The engine only logs output errors and reopens silently today |

`sing_frame` already carries what the bands need, so the frontend paints fills from `is_hit` and `active_note`. It computes nothing about scoring.

**Settings.** The first Sing build added a temporary **Lanes** row to `ConsoleSettingsDeck`. The new Settings screen ([Settings spec](doc-27%20-%20Settings-Screen-Spec.md), Phase 2) has Lanes in Gameplay. Guide vocal is only in the pause menu.

## Removals

- `GameplayView.tsx`, and with it the legacy highway layout localStorage key and its legacy controls: the mic monitor and vocal hotkeys, and the progress bar's seeking.
- **Debug tools:** the telemetry HUD (D), the glitch flight recorder's display and the F9 key are removed for now. The Rust voice recording command stays, because the harness tool `record_voice_sample` and its self-test use it. Glitch detection stays in `pipeline.rs`, per invariant 6.2.6. The checks in `scripts/check-release.ts` and `scripts/verify.ts` that look for the HUD's text stay harmless until they're next edited.
- Any of `PlaybackProgressBar.tsx` and `AmbientBackdrop.tsx` that nothing else uses.

## Changes to other documents

Applied on 2026-11-07, when this spec was approved.

| Document | Change |
| --- | --- |
| [UX Concept](../product/doc-1%20-%20UX-Concept.md) | §5.4 points to this spec and summarizes it. §2 and §9: the mouse is a convenience, Left/Right seek during a song. §5.3: no difficulty badge during singing. §5.7: add Lanes, remove the count-in length and telemetry toggle. Decisions table |
| `AGENTS.md` §1, §7 | Input rule: pad alone and keyboard alone reach everything. "Scale by part" becomes the default of a setting. This spec is in the approved list |
| [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md) | The same two rules. Mic number with color: pointers are the exception, since cards and lane labels show the number. Gold includes *Perfect!*. Over-video rule. Rating copy |
| [Screen Spec Template](doc-7%20-%20Screen-Spec-Template.md) | "Every action must work with each input alone" becomes pad alone and keyboard alone |
| [Input Map](../product/doc-3%20-%20Input-Map-and-Domain-Model.md) | Left/Right seek during a song. Pause and Resume keys. Parts: the parser reads three |
| [Design System](../design/doc-6%20-%20Design-System.md) | `ScoreCard`, `RatingPop`, `LyricLine`, `Menu`, and the new components, as planned |
| Legacy and superseded: doc-15, doc-18 | Point to this spec |

**Applied by the ticket that deletes `GameplayView`**, because until then they describe the code as it is:

| Document | Change |
| --- | --- |
| `AGENTS.md` §4, §6.3, §6.7, §7, §8 | Update the map. Remove the highway layout key. Sing renders on `Stage`, and leaves the legacy list. Remove the HUD and F9 sections, keeping the harness recording tool |
| [Architecture and Learnings](../engineering/doc-10%20-%20Architecture-and-Learnings.md) §8 | Note that the HUD and F9 key were removed, and keep the post-mortems |

## Decisions (2026-11-07)

Product owner's decisions in bd-p2.9:

1. Lanes per part or per mic, as a setting.
2. Two columns from 3 lanes upward, kept for higher mic counts in Per mic.
3. Cards show name and score, with the rating on the card and never over the name. No difficulty, rank or combo.
4. The pointer is a color-only disc with a white rim and a tip, centered on the now line, and solid when idle.
5. Whole-song overview: Phrases, on top. Clicking it jumps there.
6. Left/Right skip 5 s, with no buttons shown.
7. No count-in text. Lead-in dots stay.
8. The video always shows whole. The space around it is the soft blur.
9. Open look: video visible, no boxes behind lyrics.
10. Syllables inside notes.
11. Note fill: bands.
12. A part with no mic gets a dim lane.
13. Song title lower left, for a few seconds at the start.
14. Pause: centered list. Key and Guide vocal stay in the menu, with no in-song shortcuts and no preview. No Music row.
15. Guide vocal is one level across all songs, set with a slider. Get Ready sets the same level (2026-11-09).
16. Line window height.
17. Rating words and thresholds as above, as starting values.
18. Skip intro, break and outro on any gap over 10 s.
19. Combo and rank aren't shown during a song.
20. Debug HUD and F9 removed for now.
21. There are no mouse-only users.

Recommended by the planner and accepted with the approval:

22. A song with no video shows its cover, blurred and still.
23. The lane setting goes in a temporary row on the current Settings screen until the new Settings screen replaces it (moved to Phase 2 on 2026-11-07).
24. The first build connects to the existing Get Ready and Results screens, so Sing doesn't wait for bd-p2.8 and bd-p2.10.
25. Restart and Quit ask first. End song saves the score. Quit saves nothing.
26. A key change applies on resume, from the start of the current line.
27. A returning mic quietly resumes scoring and keeps its points. A silent line dims the card.
28. The Rust voice recording command stays for the harness.
29. Count-in is a fixed 3 s in v1, and the existing `count_in_beats` setting isn't used here.
30. Rating words last 1.6 s, not the kit's 600 ms.
31. Half-width lanes use 220 px/s and show about 3.3 s ahead.

## Open questions

To judge on a real song and a TV, since the prototype has invented songs and no audio:

- Syllables on fast songs, especially in half-width lanes.
- Eight bands in one note, and telling similar mic colors apart without numbers.
- Whether the soft blur holds frame rate on a Steam Deck or weak laptop. The ticket measures it. If it doesn't, the fallback is the blurred cover behind the video.
- Whether the overview strip reads from 3 m.
