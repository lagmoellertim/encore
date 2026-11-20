---
id: doc-34
title: Hear the Singers Spec
type: specification
created_date: '2026-11-16T12:00:00Z'
updated_date: '2026-11-19T12:00:00Z'
tags:
  - spec
  - approved
---
# Screens: hearing the singers (Settings › Audio, Get Ready, Sing pause)

> Where the party sets how loud the mics are through the speakers. No new screen: one value, **Singers**, added to three screens that already exist. How the engine plays the mics, protects against feedback and removes the song from the mics is decided in [Hearing the Singers](../engineering/doc-35%20-%20Hearing-the-Singers.md) (doc-35, approved 2026-11-16) and decision bd-yrh. The layout, input and focus rules of [Settings](doc-27%20-%20Settings-Screen-Spec.md) (doc-27), [Get Ready](doc-29%20-%20Get-Ready-Screen-Spec.md) (doc-29) and [Sing](doc-26%20-%20Sing-Screen-Spec.md) (doc-26) apply unless this spec says otherwise. Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md). Where this spec differs from another document, see "Changes to other documents".

**Status:** approved 2026-11-16 (bd-p2.36.2) · drawn in the Views, not wired (bd-p2.36.11)

**Prototype:** promoted into **Approved** on three prototypes. Their existing pinned frames show it:

| Screen | Open | Pinned frame |
| --- | --- | --- |
| Settings › Audio | [`/?workbench=settings&scenario=sec-audio`](/?workbench=settings&scenario=sec-audio) | *Audio section* |
| Get Ready | [`/?workbench=get-ready&scenario=duet`](/?workbench=get-ready&scenario=duet) | *Duet, two parts* |
| Sing, pause menu | [`/?workbench=sing&scenario=paused-menu`](/?workbench=sing&scenario=paused-menu) | *Paused, pause menu open* |

The rows are drawn in the real Views behind optional props:
- `SettingsView`: `singers` (`SingersControl`: `volume`, `onChange`), with `useSettingsFocus` and `AudioSection`.
- `GetReadyView`: `singersPct` and `onSingersChange`.
- `SingView`: `singersVolume` and `onSingersVolumeChange`, passed on to `SingPause`.

Each row appears only when its callback is given. The workbench's Approved holders pass them, starting at 50 %. The app's containers don't pass them yet. bd-p2.36.11 feeds them from the setting and makes them required (see "Data from Rust").

## Purpose

Let the party hear the singers over the song, and turn that down or off from wherever they are: before singing, while paused, or in Settings. There is one value for the whole party. A loud or quiet mic is evened out with that mic's existing **Input level**.

## Decisions (product owner, 2026-11-16)

1. **One value, `Singers`, 0–100 % in steps of 10; 0 shows "Off" and means off.** There is no separate on/off switch, the same as UI sounds.
2. **There is no separate level per mic for the speakers.** A mic's **Input level** (mic page, 10–200 %) sets both how loud it is for scoring and how loud it is through the speakers.
3. **Singers can be changed in three places:** Settings › Audio, the Get Ready song card, and Sing's pause menu. All three change the same saved setting, the same way Guide vocal does on Get Ready and in the pause menu.
4. **Mics are heard only while music plays:** on Get Ready while the Preview plays, and on Sing while the song plays (product owner, 2026-11-20; was: all the time on Get Ready). Get Ready with no Preview is silent, so nobody is surprised by an open mic.
5. **No automatic feedback protection for now** (product owner, 2026-11-20). The howl detector misfired on real singing, so it was removed. If a mic howls, the party turns Singers or that mic's Input level down. Nothing on screen changes. bd-p2.36.14 rebuilds it.
6. **On by default at 50 %** (decision bd-yrh). 100 % is the voice at the song's level, 50 % is −18 dB (same taper as Music volume; doc-35, component 5). It was +12 dB at 100 % ("singers can be louder than the song", 2026-11-19) and was capped on 2026-11-20 when the feedback protection was removed; it may go up again once bd-p2.36.14 is in.
7. **Muted while Sing is paused.** The music stops, so talk in the pause would stand out. A Singers change made in the pause menu is heard on resume, the same as a key change.
8. **Nothing is shown when the output is too slow** (Bluetooth or a TV adding more than 60 ms, doc-35). The voices just stay silent on that output.
9. **Heard while Get Ready's Preview plays**, with no special case, so the party can try the level against the music.

## Layout (1080p)

Nothing moves on any screen. Each screen gets one more row of a kind it already has.

- **Settings › Audio:** rows are *Music volume*, **Singers**, *UI sounds*. Singers is a `SettingRow` with a `Slider`, the same as the other two. The help panel shows its help (see "Copy").
- **Get Ready song card:** under *Key* and *Vocals*, above *Preview*: **Singers** with the same `Slider` as Vocals (− button, track, + button, value on the right). The card has room for it at 16:9 and at 1280×720 (checked in the workbench). The row shows on every song, including songs without a vocal track; there, Singers comes straight after Key.
- **Sing pause menu:** *Resume, Restart song, Key, Guide vocal* (only with a vocal track), **Singers**, *End song, Quit to library*. A `SettingRow` with a `Slider`, the same as Guide vocal. The menu grows by one row and stays centred.

## Components

| Where | Component(s) |
| --- | --- |
| Settings › Audio | `SettingRow`, `Slider` |
| Get Ready card | `encg-setting` row, `Slider` (as Vocals) |
| Pause menu | `SettingRow`, `Slider` (as Guide vocal) |

New components: none.

## Data from Rust

| What | Where | New work |
| --- | --- | --- |
| `voice_volume` (0–1, 0 is off, default 0.5) in `Settings` and `SettingsPatch`, saved like `music_volume` | Settings, Get Ready and Sing containers read and save it | Yes: `crates/encore-store/src/settings.rs`, bindings |
| The engine plays the mics at `VOICE_MAX_GAIN × voice_volume³` × each mic's `gain` (`VOICE_MAX_GAIN` = 1, 0 dB) | Rust only | Yes: doc-35, bd-p2.36.6–8, 13 |
| Mics are heard while Get Ready or Sing holds a listen lease | Rust only | Yes: Get Ready's lease must also feed the voice bus (doc-35 "Lifecycle") |

The Views get the value and a callback; they never call IPC (`test-view-purity`).

## Input mapping

Each Singers row works exactly like the row next to it (Music volume, Vocals, Guide vocal):

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Start adjusting | A | Enter | Click the row |
| Change | ◂ ▸ | ← → | − and + buttons, click the track |
| Done | A | Enter | Click the row |
| Cancel (back to the value before) | B | Esc, Backspace | — |

Hint bar: Ⓐ Adjust on the row; while adjusting ◂ ▸ Adjust · Ⓐ Done · Ⓑ Cancel (unchanged).

## Focus

- **Settings › Audio:** Up and Down go Music volume ↔ Singers ↔ UI sounds. The section remembers its row as before.
- **Get Ready:** the card's column is Key → Vocals (with a vocal track) → Singers → Start singing. Moving across from the singer list lands on the row at the same height, as it does today.
- **Pause menu:** Up and Down through the list. The menu opens on Resume as before.
- Nothing disappears while focused. Get Ready's Vocals row can be missing, but it doesn't change while the screen is open.

## Scaling with players and mics

The value is the same for 1, 2, 4 or 8 mics: it is the party's level, not a mic's. With no mics configured, the rows still show; there is nothing to hear until a mic is added.

## States

- **Off:** the slider at 0 shows "Off". Mics are then not played back at all, but still listened to for scoring.
- **Output too slow:** the engine mutes the voices, and the rows look as usual (decision 8).
- **Paused:** voices are muted until Resume (decision 7).
- **Get Ready Preview playing:** voices are heard over it (decision 9).

## Copy

- Row label: "Singers" (all three screens). The value is "Off" at 0, otherwise "50%".
- Settings help, Singers: "How loud the mics are through the speakers while you sing. 0 turns them off. Each mic's Input level sets it apart from the others."
- Settings help, mic page Input level (changed): "How loud this mic is, for scoring and through the speakers. Raise it if this mic barely moves the meter when you sing."
- Accessible names: "Singers" on each slider.

## Changes to other documents

| Document | Change |
| --- | --- |
| [Settings](doc-27%20-%20Settings-Screen-Spec.md) (doc-27) | Audio has three rows: Music volume, Singers (`voice_volume`), UI sounds. The Input level help on the mic page changes as in "Copy". |
| [Get Ready](doc-29%20-%20Get-Ready-Screen-Spec.md) (doc-29) | The song card has a Singers row under Vocals, on every song. Mics are heard on Get Ready while the Preview plays. |
| [Sing](doc-26%20-%20Sing-Screen-Spec.md) (doc-26) | The pause menu has Singers after Guide vocal. |
| [Hearing the Singers](../engineering/doc-35%20-%20Hearing-the-Singers.md) (doc-35) | One setting, `voice_volume`, where 0 is off, replaces `hear_singers` + `voice_volume`. There is no separate voice level per mic: the voice send uses the mic's `gain`. Voices are heard while Get Ready or Sing holds a lease. Until bd-p2.36.10, the default is 0 (off) rather than a separate switch. |
| Tickets bd-p2.36.7 and bd-p2.36.10 | Follow the doc-35 change above. |

## Open questions

None.
