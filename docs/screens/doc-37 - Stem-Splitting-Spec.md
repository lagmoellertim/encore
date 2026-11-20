---
id: doc-37
title: Stem Splitting Spec
type: specification
created_date: '2026-11-17T18:00:00Z'
updated_date: '2026-11-17T18:00:00Z'
tags:
  - spec
  - stems
  - approved
---
# Screens: vocal splitting (Settings › Audio › Vocal splitting, Get Ready)

> Splitting a song into its singer and its music in the app, so every song gets a guide vocal that can be turned down. The host does it (decision bd-deo), with downloadable ONNX models measured in [Stem Separation Models](../engineering/doc-36%20-%20Stem-Separation-Models.md) (doc-36, spike bd-p3.13). The concept was worked out with the product owner in the workbench on 2026-11-17. Split while singing is part of this build (decision bd-8im below), which changes bd-deo's points 4 and 5.

**Status:** approved 2026-11-17 (bd-p3.14) · not built (epic bd-p3.15)

**Prototype:** two prototypes in the worktree branch `claude/stems-ui-concept` (merged to `main` together with this spec):

| Screen | Open | Pinned frames |
| --- | --- | --- |
| Settings › Audio › Vocal splitting | `/?workbench=vocal-splitting` (idea *Settings page*) | *Audio, not set up yet* · *First time: no model yet* · *Vocal splitting, splitting a song fast* · *All songs, library being split* · *Downloading a model* · *After the speed test* · *Slow computer, split while singing turned on by hand* · *Performance sub-page* |
| Get Ready, Vocals row | `/?workbench=get-ready&idea=vocal-splitting` | *Vocals: original singer, split in 3 min* · *Vocals: ready soon, split while singing* · *Vocals: Split vocals, splitting by hand* |

The workbench page *Vocal splitting* on the overview (`board.json`) lays these out in the order of the flow. The prototype is the reference for every layout, state, hint and help text; this document names what it decides and what Rust has to deliver.

## Purpose

Most songs come as one full mix, so they have no Guide vocal row and the singer can't be turned down. Vocal splitting gives them one: the app splits a song into `vocals.ogg` and `instrumental.ogg` in its folder, and from then on the song has a guide vocal like a song that came with stems. The person chooses a model, which songs are split, and how much of the computer it may use. The app measures how fast the model runs here and suggests settings, but never decides for them.

## Decisions (product owner, 2026-11-17)

1. **Nothing happens until a model is chosen.** No model is downloaded or tested on its own. Without a model, Get Ready shows nothing new and Settings › Audio › Vocal splitting invites the person to choose one.
2. **The catalog has three models, all with clean licences:** SCNet (13 MB, *Any computer*), Duality Karaoke (the kara2 student, 242 MB, *Fast computer*), Duality (464 MB, *Very fast computer*). Kim Vocal 2 is left out until its licence is settled; HTDemucs FT and Duality (student) are left out as no better than these. Files come from the pinned upstream URLs in doc-36, checked by SHA-256. There is no mirror.
3. **No model is recommended.** Before the speed test the app doesn't know the computer, so the list shows each model's quality and what computer it needs, and the person picks.
4. **Choosing a model downloads it and then tests it.** One download at a time, cancelled by choosing it again; no confirm. After the download the app runs a quick speed test on this computer (about 10 to 20 seconds). The download, the test and putting the model in use finish in the background, also when the person leaves the page (product owner, 2026-11-19). A finished test only makes the model the one in use when no model was in use or it was already the one in use (Test speed again). Otherwise its rating appears in the list and the person picks it with *Use this model*.
5. **The speed test suggests, it doesn't decide.** It only suggests *Split while singing* (on when the model runs great or well, off otherwise), and only as a dialog when that differs from now. The buttons name the change (*Turn on Split while singing* / *Keep it off*). *Split automatically* is the person's choice and never suggested. For a model that struggles, the dialog notes the lightest other model.
6. **How well a model runs is a word and a four-step meter, never a number:** *Runs great* (≥ 1.3× real time), *Runs well* (≥ 1.0×), *Ahead of time only* (≥ 0.5×), *Struggles here* (< 0.5×). The test measures every Run on option this computer has that works with the model, with the current Speed; the rating shows the option in effect (Best: the fastest). Splitting waits while the test runs and then carries on where it was. A test that can't measure any option shows "Couldn't test <model> on this computer. Try again, or choose another model." on the model's row (product owner, 2026-11-19).
7. **Split automatically: Off · Picked and new songs · All songs.** Off: only songs split by hand on Get Ready. Picked and new songs: the song opened on Get Ready and songs added by Get Songs. All songs: also the rest of the library, bit by bit. Default: Picked and new songs once a model is chosen.
8. **A song plays the way it starts.** A song started with the original singer keeps it to the end. A song started with the guide vocal from a live split follows the split (decision 17); one started with split files keeps the guide vocal.
9. **Split while singing (on or off) is the person's choice, even when it can't keep up.** On: during Sing the separator first splits the song being sung, then the others waiting; a song can start with the guide vocal before it's fully split, but only when the split can stay ahead to the end. Off: nothing is split while Sing is on screen. The app warns (the rating, the suggestion) but never locks a setting.
10. **Performance is the only place that names hardware.** *Run on* lists Best and only the options this computer has that work with the model in use (Processor, Graphics card, AI accelerator). A saved choice that doesn't work with a new model falls back to Best and the page says so. *Speed*: Slow · Balanced · Fast (default Balanced). *Pause on battery* (laptops only, default on).
11. **Changing the model asks about songs already split:** "Split N songs again?" with *Keep them* focused. New songs use the new model either way.
12. **Removing a model happens only in Choose a model,** with the secondary action and a confirm. Songs already split keep their guide vocal. Removing the model in use stops splitting until another is chosen.
13. **Remove guide vocals** (on the Vocal splitting page, only when the app has split songs) deletes the files the app made and the header lines it wrote. Vocal tracks and instrumentals that came with a song are never touched. With *All songs*, the confirm says Split automatically becomes *Picked and new songs*, so the songs aren't split again straight away.
14. **Get Ready, Vocals row:** the slider when the song has a guide vocal (as today). While the song is waiting or being split: an hourglass pill with the time left ("13 s", "3 min"), and a note next to Start, "Starts with the original singer". With Split automatically Off: a *Split vocals* pill that puts the song first in the queue. Nothing when no model is chosen or the song's folder isn't writable.
15. **A song whose folder isn't writable is skipped** (no app-data fallback, bd-deo): no Vocals row, and the job is logged as skipped, not shown as an error.
16. **Get Songs is unchanged.** A download finishes at *Added to library*; its split is a separate job in the stems queue, not a row in the Downloads tab.
17. **A live split follows the playhead** (product owner, 2026-11-18). It starts where Sing's intro skip lands (3 s before the first sung line, for an intro over 10 s), and when it falls behind it carries on 12 s ahead of the playhead; the parts it skipped are split last. Where the split isn't there yet the full mix plays, and the guide vocal comes back with a short crossfade once the next 5 s are split. **A seek (including Sing's intro skip) into a part that isn't split yet waits** (product owner, 2026-11-20): playback and the video hold at the seek point, silent, the split restarts right at the playhead, and playback goes on with the stems once the next 5 s are split; after 30 s without it, the full mix plays instead. Each switch is logged. The saved `vocals.ogg` and `instrumental.ogg` are separator output from start to end, written once the whole song is split. With a key change, a live split plays the full mix in the new key until the files are written.

## Layout (1080p)

No new screen. Settings › Audio gets one row that opens a sub-page with two sub-pages of its own, built like the mic and plugin pages: `SettingRow` rows on the left, the help panel on the right.

- **Settings › Audio:** Music volume, Singers, UI sounds, **Vocal splitting** (`opens`). Its subtitle is the model and the mode ("Duality Karaoke · Split automatically: Picked and new songs"), or "Gives every song a guide vocal you can turn down" without a model.
- **Vocal splitting page,** top to bottom:
  - A status line: what is being split, how many wait and how long they take, a progress bar, and "126 of 312 songs have a guide vocal". While a model downloads or is tested, that instead. With no model, no status line.
  - When work waits on the battery: a row "Waiting until the laptop is plugged in", which opens Performance.
  - **Model:** the model's name and its rating meter (or "Not tested yet"), `opens` Choose a model.
  - When the model struggles: **Try <lighter model>**, which downloads and tests it.
  - **Split automatically:** a `Picker` (Off · Picked and new songs · All songs); dimmed without a model.
  - **Performance** (`opens`).
  - **Remove guide vocals**, only when the app has split songs.
- **Choose a model:** one row per catalog model, sorted by what it needs, then quality. Each row: name; chips for quality (speaker icon: Good / Very good / Best quality) and what it needs (gauge icon: Any computer / Fast computer / Very fast computer); on the right the size (models not downloaded), the progress while downloading or testing, or the rating meter. The model in use is marked. While one model downloads, the others are dimmed.
- **Performance:** Split while singing (`Toggle`), Pause on battery (`Toggle`, laptops only), Run on (`Picker`), Speed (`Picker`), Test speed again (only with a model). Subtitles are static (prototype).
- **Dialogs** (`ConfirmDialog` or the suggestion dialog): suggestion after a test, Split N songs again?, Remove <model>?, Remove guide vocals.
- **Get Ready card:** the Vocals row sits after Key, as today. Its pill is right-aligned in the value column. The Start note sits left of *Start singing*, in the style of "All mics in use".

## Components

| Region | Component(s) |
| --- | --- |
| Rows, pages, help | `SettingRow`, `Toggle`, `Picker`, `Notice`, `Icon`, the settings help panel |
| Dialogs | `ConfirmDialog`, `Button` (the suggestion dialog is a dialog with a rating line and a "Suggested change" list) |
| Get Ready | `encg-setting` row, `Slider` (ready), new pill |

New components, moved from the prototype into the design system first (`apps/desktop/src/design-system/encore/`):

- **`FitMeter`**: the four-step level meter with its word (decision 6).
- **`ModelChip`**: subtitle-sized chip with a 16 px icon (quality, needs).
- **`SplitStatus`**: the status line (icon, text, progress bar, percentage, library count).
- **`SuggestionDialog`**: title, rating line, lines, "Suggested change" list (label, why, from → to), optional notice, two buttons.
- **`TimePill`**: the Get Ready hourglass pill; and the *Split vocals* action pill.
- Icons: `split` (two waveforms), `gauge`, `hourglass` (from `prototypes/vocal-splitting/icons.tsx`) into `icons.tsx`.

## Data from Rust

All of it is new work. The settings fields are saved like the others; everything else lives in a new crate, `encore-stems`, and the store.

| What | Where | Notes |
| --- | --- | --- |
| Catalog: `models.toml` embedded in the crate, three entries (decision 2), format of doc-36 appendix A plus `quality` and `needs` | `crates/encore-stems` | Families needed: `roformer-core` and `scnet`. The adapters come from the spike branch (`claude/stem-spike-53cafb`, commit `245067d`, `src/separate.rs`). |
| Separation of one song: decode (Symphonia), chunked overlap-add, vocals and instrumental = mix − vocals, Ogg Vorbis q0.5 with `vorbis_rs` | `crates/encore-stems` | Streams finished chunks to a callback, for Split while singing. |
| Run on: Best, Processor (CPU), Graphics card (WebGPU), AI accelerator (CoreML, macOS); what this computer has; what works with a model (the catalog's `runs_on`) | `crates/encore-stems` | Best = the provider that was fastest in this model's speed test. |
| Speed: Slow = a quarter of the cores, Balanced = half, Fast = all; on a GPU, Slow and Balanced idle between chunks (25 % and 50 % duty) | `crates/encore-stems` | |
| Models folder: `<app_data_dir>/models/<id>/`; download with progress and cancel, SHA-256 check, remove | `crates/encore-stems` | One download at a time. |
| Speed test: generated audio through the model on each Run on option this computer has that works with the model (one warm-up and one measured chunk each); options that fail are skipped; result in × real time per option, the fastest is the model's speed and `tested_on` | `crates/encore-stems` | Refused while the song being sung splits live. |
| Settings: `stems_model: Option<String>`, `stems_mode: Off \| PickedAndNew \| All`, `stems_live: bool` (default off until tested), `stems_pause_on_battery: bool` (true), `stems_run_on: Best \| Processor \| GraphicsCard \| AiAccelerator`, `stems_speed: Slow \| Balanced \| Fast` | `crates/encore-store/src/settings.rs`, bindings | |
| Store: per model `downloaded`, `speed`, `tested_on`, `provider_speeds` (× real time per option); per song `stems_by` (model id, set only for stems the app made), `stems_vocals_file` / `stems_instrumental_file` (the files the app wrote) and `stems_skipped` (folder not writable) | `crates/encore-store` (migrations) | A song with its own `#VOCALS` is never split. A song with its own `#INSTRUMENTAL` but no `#VOCALS` is split for its guide vocal only (product owner, 2026-11-19): the app writes `vocals.ogg` and `#VOCALS`, and the song's instrumental, line and file, is never changed or removed. |
| Queue: one job at a time, in the order and with the interruptions of *Queue rules* below | `apps/desktop/src-tauri/src/stems/` | Writes `vocals.ogg`, `instrumental.ogg` (a free name if taken; no instrumental when the song has its own) and `#VOCALS` / `#INSTRUMENTAL` with SongWriter. Removing and splitting again touch only the files and lines the app recorded. |
| Commands: `stems_overview`, `stems_download_model`, `stems_cancel_model`, `stems_remove_model`, `stems_use_model`, `stems_test_speed`, `stems_split_song`, `stems_song_state`, `stems_resplit`, `stems_remove_generated`, and settings through `save_settings` | `apps/desktop/src-tauri/src/commands/stems.rs` | `stems_overview` returns the catalog with per-model state, the hardware (`battery`, `options`), the status line, and the library count. |
| Events: `stems_changed` (overview), `stems_song_changed { song_id, state }` | same | |
| Song state for Get Ready: `None` (no model, read-only, own stems), `Ready`, `Waiting { ready_in_s, split_by_hand: false }`, `NotQueued` (mode Off) | same | `ready_in_s`: with Split while singing, until the split can stay ahead to the end (first window when speed ≥ 1.1×, otherwise when the done part ≥ length × (1 − speed) + 10 %); without, until the song is done. |
| Live: while Sing plays a song started during a live split, playback reads vocals and instrumental from the separator's buffers where they are split and the full mix elsewhere, switching both ways (decision 17); the separator follows the playhead with one model session per song; files are written when the whole song is split | `crates/encore-audio/src/playback.rs`, `apps/desktop/src-tauri/src/commands/playback.rs` | Separator threads run below the audio and pitch threads. |

The Views get all of this as props and report actions through callbacks; they never call IPC (`test-view-purity`).

### Queue rules (product owner, 2026-11-19)

One song is split at a time, below the audio and pitch threads. A song is split only when a model is chosen and downloaded, it has no vocal track of its own, it isn't split already, its folder is writable (otherwise it's skipped for good, decision 15), and it didn't fail earlier in this session.

**Order.** When the worker is free it takes the first song from:

1. The song being sung: only with Sing on screen and Split while singing on; with Split automatically Off, only if it was queued by hand.
2. Songs on Get Ready and songs queued by hand (*Split vocals*). Opening a song on Get Ready puts it at the very front; with Split automatically Off, only a song already queued by hand moves.
3. Songs added by Get Songs while the app runs (not with Off).
4. Get Songs songs in the library added after a model was first chosen, newest first (not with Off).
5. The rest of the library, newest first (*All songs* only).
6. Songs to split again with a new model (decision 11), always last.

**Interruptions.**

| Event | The running split |
| --- | --- |
| Another song opened on Get Ready | Stops; the new song goes first, the stopped one right behind it. A song being sung is never stopped this way. |
| Sing on screen, Split while singing off | Everything waits until Sing is left. |
| Sing on screen, Split while singing on | Another song's split stops; the sung song goes first. |
| On battery with Pause on battery (checked every 5 s) | Everything waits until plugged in. |
| Model, Run on or Speed changed | Stops and starts again with the new setting. |
| Speed test running | Everything waits until the test ends (a live split of the song being sung isn't stopped; the test is refused then). |
| Split while singing turned on during the Get Ready or sung song's split | Restarts as a live split, so playback can use it. |
| Playback starts a song whose live split is paused | That split goes first again; playback waits up to 3 s for it. |

A stopped split goes back where it came from: a Get Ready, hand-queued or sung song to the front of the queue (right behind the song that took its place), a new Get Songs song to the front of those, a library song needs nothing. A stop takes effect at the end of the chunk being split.

**Work kept.** A stopped split keeps what it had split on disk, per song, in `<app cache>/stems/partial/<song id>/`, and continues from there the next time that song is split with the same model, also after the app is quit normally (not after a crash). It's deleted when the song's files are written, the model changes or is removed, *Remove guide vocals* runs, the audio file changes, after 30 days, and when the folder passes 2 GB (oldest first).

**Live splits** (Split while singing, decision 17): only for the song on Get Ready or the song being sung. The split starts where Sing's intro skip lands and follows the playhead, 12 s ahead of it after a seek or when it falls behind; the parts it skipped are split last.

**The Get Ready wait** follows *Song state* above, plus the start (model load, decoding), measured on each split, counted in whole chunks of about 8 s, with what's ahead in the queue. The pill counts down every second, ignores small upward corrections, and shows a spinner when the time is up before the song is ready.

## Input mapping

The pages work like the other Settings sub-pages:

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move | D-pad | Arrows | Hover |
| Open a row, toggle, start adjusting, choose a model | A | Enter | Click |
| Change a picker | ◂ ▸ while adjusting | ← → | Click the arrows |
| Back (to Vocal splitting, then Audio), cancel adjusting or a dialog | B | Esc, Backspace | Right-click |
| Remove the focused model (Choose a model) | X | F | — |
| Dialog choice | ◂ ▸, A | ← →, Enter | Click |

Hints (prototype): on a model not downloaded *Download*, downloading *Cancel download*, testing *Cancel test*, not tested *Test speed*, tested *Use this model*, downloaded *Remove* (secondary). In dialogs *Select* and *Cancel*.

**Get Ready:** the Vocals row is in the card's column (Key → Vocals → Singers → Start singing). On the *Split vocals* pill, A / Enter / click puts the song first in the queue; the row then shows the hourglass. The hourglass row takes focus but has no action. Hint on it: none beyond Move.

## Focus

- **Audio:** Vocal splitting is the fourth row. B on the Vocal splitting page returns to it.
- **Vocal splitting page:** opens on the Model row (on the status row when work waits on the battery). Back from Choose a model returns to Model; from Performance to Performance.
- **Choose a model:** opens on the model in use, or the first. A finished download or test doesn't move focus.
- **Dialogs:** the suggestion opens on its first button; Split again on *Keep them*; confirms on Cancel.
- **When the focused row disappears** (Try <model> after switching, Remove guide vocals after removing): focus goes to the row above.
- **Get Ready:** if the Vocals row turns into the slider while focused, focus stays on it.

## Scaling with players and mics

Nothing depends on singers or mics. Library size matters: the count and "N waiting, about X" scale to 10,000 songs, and the queue never loads all songs into memory at once.

## States

| Where | State | Shows |
| --- | --- | --- |
| Audio row | No model | Subtitle "Gives every song a guide vocal you can turn down" |
| Vocal splitting | No model | Model row "Choose one to give your songs a guide vocal"; Split automatically dimmed |
| | Downloading / testing | Status line "Downloading <model>" / "Checking <model>" with progress |
| | Splitting | "Splitting <title> · N waiting, about X", progress, library count |
| | Nothing to do | "Nothing to split right now", library count |
| | Paused on battery | Row "Waiting until the laptop is plugged in" |
| | Struggles here | *Try <lighter model>* row |
| Choose a model | Not downloaded / downloading / not tested / tested / in use | Size / progress / "Not tested yet" / meter / marked |
| | Download fails or the hash doesn't match | `Notice` (warning) on the row: "Couldn't download <model>. Check the connection and try again." The partial file is deleted. |
| | Speed test can't measure any option | `Notice` (warning) on the row: "Couldn't test <model> on this computer. Try again, or choose another model." |
| Performance | Saved Run on doesn't work with the model | `Notice`: "<option> doesn't work with <model>, so Best is used." |
| | Desktop | No Pause on battery row |
| Get Ready | See decision 14 | |

## Copy

All visible strings, the help texts included, are in the prototype (`prototypes/vocal-splitting/VocalSplittingPage.tsx`, `helpFor`, and `prototypes/get-ready/VocalSplitting.tsx`). The prototype's copy is the spec's copy. Key strings:

- Audio row: "Vocal splitting"; help "How loud the music, the singers and the menu sounds are, and vocal splitting."
- Ratings: "Runs great", "Runs well", "Ahead of time only", "Struggles here"; "Not tested yet".
- Suggestion title: "<Model> runs great on this computer" (well / "only works ahead of time here" / "struggles on this computer"); "It takes about N minutes per song."; "Suggested change"; buttons "Turn on Split while singing" / "Keep it off" (and the reverse).
- Split again: "Split N songs again?", "Splitting them again with <new> takes about X, in the background." (it doesn't name the old model: songs can have been split with several, product owner 2026-11-19), "Kept songs work as they are. New songs are split with the new model either way."
- Remove model: "Remove <model>? It frees N MB. Songs already split keep their guide vocal."
- Remove guide vocals: "Remove the guide vocals the app made for N songs? It frees N MB. Vocal tracks that came with a song stay." With All songs, add: "Split automatically is set to Picked and new songs, so they aren't split again."
- Get Ready: row label "Vocals"; pill "13 s" / "3 min" (accessible name "Vocals ready in 3 min"); note "Starts with the original singer"; action "Split vocals".

## Changes to other documents

| Document | Change |
| --- | --- |
| Decision bd-deo | Points 4 and 5 are replaced by decision bd-8im: splitting may run during Sing (Split while singing), in this build. |
| [Settings](doc-27%20-%20Settings-Screen-Spec.md) (doc-27) | Audio has a fourth row, Vocal splitting, which opens the pages of this spec. |
| [Get Ready](doc-29%20-%20Get-Ready-Screen-Spec.md) (doc-29) | The Vocals row has the states of decision 14, and the Start note. |
| [Get Songs](doc-33%20-%20Get-Songs-Spec.md) (doc-33) | A song added to the library joins the stems queue (decision 16). |
| [Stem Separation Models](../engineering/doc-36%20-%20Stem-Separation-Models.md) (doc-36) | The shipped catalog is decision 2. |

## Open questions

None. Windows and Linux speed (doc-36 "Not measured") is measured by the speed test on each computer; separation alongside pitch detection is measured by the live ticket.
