---
id: doc-32
title: Plugins Settings Spec
type: specification
created_date: '2026-11-15T12:00:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - spec
  - approved
---
# Screen: Settings › Plugins

> The Plugins section of Settings: the installed plugins, each plugin's page, installing from a zip, turning plugins on and their options. Built on the [Plugin Host Spec](doc-31%20-%20Plugin-Host-Spec.md) (doc-31) and inside [Settings](doc-27%20-%20Settings-Screen-Spec.md) (doc-27), whose layout, input and focus rules apply unless this spec says otherwise. Rules: [UI/UX Guidelines](../design/doc-5%20-%20UI-UX-Guidelines.md). Components: [Design System](../design/doc-6%20-%20Design-System.md). Where this spec differs from another document, see "Changes to other documents".

**Status:** approved 2026-11-15 (bd-p3.10) · built, on `main` since `fec2b63`

**Changed by the [Get Songs Spec](doc-33%20-%20Get-Songs-Spec.md) (doc-33, approved 2026-11-16):** a running plugin's readiness shows on its row (the message as the sub, with the percentage) and on its page (a notice, a progress bar, *Try again* for `retry`). The reference is the workbench idea *Readiness (doc-33)* on this prototype; the Get Songs epic builds it.

**Prototype:** `apps/desktop/src/workbench/prototypes/plugins/`, open at [`/?workbench=plugins`](/?workbench=plugins), idea *Section and pages*; one frame, **Settings › Plugins**, on the Encore page. The prototype keeps its own focus model and section list; the build puts the section into `SettingsView` and `useSettingsFocus` and keeps the prototype's drawing (rows, plugin page, dialogs, tiles).

**View props:** added to `SettingsViewProps` (see "Data from Rust").

## Purpose

See which plugins are installed and whether they work, install one from a zip, turn it on, set its options, remove it. Section label **Plugins**, between Library and About.

## Layout (1080p)

Inside Settings' three columns (sections 320 px, rows up to 960 px, help panel 400 px). Only the rows column changes.

**Plugin list**

- Overline **Installed**, then one row per plugin in install order:
  - Lead: the plugin's tile, 52 px, radius `--enc-r-m`. Its bundled icon (doc-31 "Icon") fills the tile; without one, the first letter of its name on ivory, Bricolage 26 px 800. A plugin that's off, unavailable or in error shows its tile quiet (icon at 55 % opacity and less saturated, letter on `--enc-raised-2`).
  - Label: the name. Sub: the plugin's message when it has one ("Needs python3", "Party Lights changed. Turn it on again to use it.", "Stopped working"), else "Version 1.0.0".
  - Right: the state chip (below), then the chevron.
- A 10 px gap, then three action rows: **Install plugin** (icon plus, sub "Choose a zip with a keyboard and mouse"), **Check again** (rotate), **Open plugins folder** (folder).
- No plugins: an info notice "No plugins yet. Plugins add things to the app, like places to get songs." instead of the overline, then the three action rows.

**State chip** (34 px pill, 16 px 700): On (ivory on ink) for ready and running · Off (raised) · Unavailable (raised, text-3) · Error (raised, the danger colour). Running isn't shown apart from On.

**Plugin page** (opens like a mic's page; the section list stays):

- Head: the tile at 96 px, then the name (Bricolage 44 px 800), "Version 1.0.0 · <homepage without https://>" and the description.
- The plugin's message as a notice (info when it's off, warn for unavailable and error), and under it the message of a refused option change ("Wrong username or password", warn).
- Rows: **Turned on** (Toggle; dimmed and inert when unavailable or error), then overline **Settings** and one row per option in manifest order, then, 18 px apart, **Remove plugin** (danger action row, icon trash). No Settings overline when the plugin declares no options.

**Option rows** (label; required options add " · Needed" in text-3; `help` as the sub):

| Type | Control on the right |
| --- | --- |
| `checkbox` | `Toggle` |
| `select` | `Picker` with the choices' labels |
| `multiselect` | one chip per choice, 44 px pills, picked ones ivory with a check; they wrap, right aligned, up to 520 px |
| `text` | the value in Bricolage 21 px 800, or the placeholder (or "Empty") in text-off; chevron |
| `password` | "••••••••" when one is saved, else "Not set"; chevron |

With a pad as the last device, text and password rows show the sub **"Type it with a keyboard"** instead of `help`.

**Typing card** (text and password, keyboard and mouse only): Encore's card on the veil, 860 px: overline the plugin's name, the option's label as the heading, one text field (84 px, Bricolage 40 px), and for a password the note "The saved password stays until you type a new one." The field takes the focus and the keys; hint bar *Enter Done · Esc Cancel*. A password field starts empty and shows dots.

**Questions** (dark card on the veil, the message in Bricolage 30 px, two 64 px buttons):

- Turn on: "Turn on <name>? It runs as a program on this computer and can read your files. Only turn on plugins you trust." · **Turn on** (ivory) · **Not now** (raised). Focus starts on Not now.
- Update: "Update <name> from 1.0.0 to 1.1.0?" or "Replace <name> with the same version?", note "Its settings stay. You turn it on again after updating." · **Update** · **Cancel**.
- Remove: `ConfirmDialog`, "Remove <name>? Its settings are deleted. Songs it added stay in your library." · **Remove** (danger) · **Cancel**.

The one ivory action on each question is its first button; the section itself has none.

## Components

| Region | Component(s) |
| --- | --- |
| Section list | `SideNav` (new item Plugins, icon `plug`) |
| Plugin rows, action rows, option rows | `SettingRow` |
| Tiles | new `PluginTile` |
| State | new `StateChip` |
| Checkbox, select | `Toggle`, `Picker` |
| Multiselect | new `ChipGroup` |
| Text and password value | new `ValueText` (the row's right-hand value with an empty state) |
| Notices | `Notice` |
| Typing card | the `enck-names` card and field from `NamePicker`, as a new `TextEntryCard` |
| Turn on, Update | new `ChoiceDialog`: `ConfirmDialog`'s shape with an ivory first button instead of the danger one |
| Remove | `ConfirmDialog` |
| Toasts | `Toast` |

New components needed: `PluginTile`, `StateChip`, `ChipGroup`, `ValueText`, `TextEntryCard`, `ChoiceDialog`. They go into Encore first (`apps/desktop/src/design-system/encore/`), each taken from the prototype. The `plug` icon is already in Encore.

## Data from Rust

From the plugin host (bd-p3.9), in `ipc/bindings.ts`: `PluginInfo`, `OptionSpec`, `OptionsError`, `InspectZipResult`, and the commands `plugins_list`, `plugins_rescan`, `plugins_inspect_zip`, `plugins_install`, `plugins_set_enabled`, `plugins_options_get`, `plugins_options_set`, `plugins_remove`, `plugins_open_folder`, event `plugins_changed`.

Added to `SettingsViewProps`:

```ts
plugins: PluginInfo[];
/** Opens the system file dialog for a .zip and inspects it. null when cancelled; { error } when it isn't a plugin. */
onPickPluginZip: () => Promise<{ path: string; zip: InspectZipResult } | { error: string } | null>;
onInstallPlugin: (path: string) => Promise<PluginInfo>;
onSetPluginEnabled: (id: string, on: boolean) => Promise<void>;
onLoadPluginOptions: (id: string) => Promise<Record<string, Value>>;
/** Saves at once; resolves to the refusal (a value check, or the plugin's options/apply) or null. */
onSetPluginOptions: (id: string, values: Record<string, Value>) => Promise<OptionsError | null>;
onRemovePlugin: (id: string) => Promise<void>;
onRescanPlugins: () => void;
onOpenPluginsFolder: () => void;
```

The container (`SettingsScreen`) loads `plugins_list` on mount, keeps it current from `plugins_changed`, and opens the file dialog with `tauri-plugin-dialog` filtered to `zip`. The host emits `plugins_changed` also when a plugin's process starts, crashes or stops, so the chips stay true while Settings is open (added in review, `run/bd-p3.9` 565831d).

## Input mapping

As Settings (doc-27). Additions:

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Open a plugin's page | A | Enter | Click the row |
| Back from a plugin's page to the list | B | Esc | Back button, right-click |
| Install plugin (opens the system file dialog) | — (shows the toast "Use a keyboard and mouse to install a plugin") | Enter | Click |
| Turn on / off | A on Turned on | Enter | Click the toggle |
| Change a select | D-pad Left / Right, or A to step forward | Left / Right, or Enter | ‹ › |
| Multiselect: move between chips / pick | D-pad Left / Right / A | Left / Right / Enter | Click a chip |
| Edit a text or password option | — (shows the toast "Use a keyboard to type this") | Enter | Click the row |
| Remove plugin | A on Remove plugin | Enter | Click |

Rules:

- **Saves at once.** Every change (toggle, picker, chip, Enter in the typing card) saves and goes to the plugin straight away; there's no Save row. A refused change shows its message on the page, and the stored value stays (doc-31: the host keeps the new values).
- **Left to the sections** also from a multiselect's first chip.
- **Back, one level at a time:** typing card or a question → closes it; plugin page → the list, focus on that plugin; list → the sections.

**Hint bar:**

| Focus | Hints |
| --- | --- |
| Plugin row, action row | ◇ Move · Ⓐ Open / Choose · Ⓑ Back |
| Turned on | Ⓐ Turn on / Turn off · Ⓑ All plugins |
| Select | ◀▶ Change · Ⓑ All plugins |
| Multiselect | ◇ Move · Ⓐ Pick · Ⓑ All plugins |
| Checkbox | Ⓐ Switch · Ⓑ All plugins |
| Text, password (keyboard) | Enter Edit · Esc All plugins |
| Text, password (pad) | ◇ Move · Ⓑ All plugins |
| Typing card | Enter Done · Esc Cancel |
| Question | Ⓐ (focused button) · Ⓑ Cancel |

## Focus

- **Entry:** the first plugin row, or Install plugin when there's none.
- **Memory:** the list remembers its row for the session; leaving a plugin's page returns to that plugin's row.
- **When the focused item disappears:** a removed plugin moves focus to the next row, or the previous when it was last, or Install plugin.
- **After installing:** the new plugin's row, with the Turn on question open. After an update, the same.
- **Mouse:** hover moves the logical focus without a ring and never scrolls (Settings rule).

## Scaling with players and mics

Not affected.

## States

| State | Shows |
| --- | --- |
| No plugins | The info notice and the three action rows |
| Plugins | The list (prototype scenario *Five plugins*) |
| Off, changed since turned on | Off chip; the message under the name and on the page |
| Unavailable | Unavailable chip, "Needs python3" or "Not available on this computer"; Turned on dimmed |
| Error | Error chip, "Stopped working", "Setup failed" or "Two plugins use the id <id>". Turned on is dimmed only for "Two plugins use the id"; after "Stopped working" or "Setup failed" it stays usable, and turning the plugin on again retries ([Get Songs](doc-33%20-%20Get-Songs-Spec.md) decision 25) |
| Option refused | The page's warn notice with the plugin's message |
| Installing | Nothing extra; the host answers in well under a second for a normal zip |
| Not a plugin | Toast "This zip isn't a plugin" (warn) |

## Copy

- Section: "Plugins". Overlines: "Installed", "Settings". Rows: "Install plugin", "Check again", "Open plugins folder", "Turned on", "Remove plugin".
- Subs: "Choose a zip with a keyboard and mouse", "Version <v>", " · Needed", "Type it with a keyboard", "Not set", "Empty".
- Chips: "On", "Off", "Unavailable", "Error".
- Empty: "No plugins yet. Plugins add things to the app, like places to get songs."
- Toasts: "Plugins checked", "<name> is on", "<name> removed", "This zip isn't a plugin", "Use a keyboard and mouse to install a plugin", "Use a keyboard to type this".
- Questions and the typing card: as in Layout; host messages from doc-31 "Copy".
- Help panel: Plugins — "Programs that add to the app. Install them from a zip, then turn them on." · Install plugin — "Plugins come as zips. This opens a file dialog, so it needs a keyboard and mouse. Turning plugins on and their settings work with the pad." · Check again — "Looks for plugins you unzipped into the plugins folder by hand." · Open plugins folder — "Shows the folder plugins are installed in." · Turned on — "A plugin runs as a program on this computer. Only turn on plugins you trust." · Remove plugin — "Deletes the plugin and its settings. Songs it added stay in your library." · an option — its `help`, else "Needed for this plugin to work." when required.

## Changes to other documents

Applied on approval, 2026-11-15, on `features/plugin-support`.

- **AGENTS.md** §7 hard constraint 2: the exception grows to "installing a plugin and typing a plugin's text or password options need a keyboard and mouse".
- **Settings spec** (doc-27): Plugins joins the section list between Library and About; "Song sources" in its later-sections table becomes this section.
- **Plugin Host Spec** (doc-31) decision 13: add that typing text and password options also needs a keyboard (doc-32).
- **Design System** (doc-6): the six new components.

## Decisions

1. **A Settings section with a page per plugin,** like mics. *(product owner, 2026-11-15)*
2. **Options save on each change,** like the rest of Settings; no Save row. *(product owner, 2026-11-15)*
3. **State as a chip** on the right of each row. *(product owner, 2026-11-15)*
4. **Text and password options need a keyboard;** the on-screen keyboard isn't extended for them. *(product owner, 2026-11-15)*
5. **Install only by picking a zip** in the system file dialog (doc-31 decision 12, 13).
6. **Checkbox options draw as `Toggle`,** Encore's on/off control, not a check box. *(proposed)*

## Follow-ups (created when this spec is approved)

An epic under bd-p3, "Settings › Plugins":

1. Encore components from the prototype: `PluginTile`, `StateChip`, `ChipGroup`, `ValueText`, `TextEntryCard`, `ChoiceDialog`.
2. The Plugins section in `SettingsView` and `useSettingsFocus`, wired in `SettingsScreen`, with a harness check through the echo plugin. *(after 1, and after `run/bd-p3.9` is on main)*

## Open questions

None right now.
