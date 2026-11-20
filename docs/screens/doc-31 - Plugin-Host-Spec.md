---
id: doc-31
title: Plugin Host Spec
type: specification
created_date: '2026-11-15T12:00:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - spec
  - approved
---
# Contract: Plugin host (v1)

> How the app finds, installs, trusts, starts and talks to plugins, without knowing what any plugin is for. It replaces the [Plugin Contract Spec](superseded/doc-30%20-%20Plugin-Contract-Spec.md) (doc-30), which is superseded. This is a contract, not a screen, so it follows the [Screen Spec Template](doc-7%20-%20Screen-Spec-Template.md) where it fits and replaces layout and focus with the format and the protocol. Where this spec differs from another document, see "Changes to other documents".

**Status:** approved 2026-11-15 (bd-p3.8) · **Reference:** none (no UI). The echo plugin (§ "Plugins for v1") is the executable reference.

**Changed by the [Get Songs Spec](doc-33%20-%20Get-Songs-Spec.md) (doc-33, approved 2026-11-16).** Where the two differ, doc-33 part 1 and part 7 hold, and they're built by the Get Songs epic:
- **Readiness:** a running plugin says whether it can serve, `{ ready, message?, progress?, action? }`, in its `initialize` answer and with the `readiness/changed` notification. `PluginInfo` gets `readiness`. The lifecycle states below don't change.
- **Setup step:** optional `[setup.<key>]` entries, chosen like `run`, run when the plugin is turned on and after an update; the setup command's file is hashed under "Trust" like the run command's.
- **`$/cancel`:** the host can cancel a request; the plugin answers it with `-32800`.
- **`tools.ffmpeg`** in `initialize`: the ffmpeg the app itself uses, for plugins that convert media.
- **The protocol's messages** become Rust types, published as an OpenRPC document (doc-33 part 8).

## Purpose

A first, simple plugin system: a plugin is a zip with a `plugin.toml` and the files it needs, and the app can install it, start the right program for this computer and exchange messages with it. The host is **generic**: it knows nothing about songs, sources or downloads. What a kind of plugin does (search songs, …) is a later spec built on top of this one. Stem splitting is not a plugin: it is part of the host (decision bd-deo).

## Scope

| In this spec | Not in this spec |
| --- | --- |
| The zip and `plugin.toml` format | What any kind of plugin does (song sources) |
| Choosing the program per OS and architecture | How Settings draws option forms (later, from the workbench) |
| Options: declared in the manifest, stored, sent to the plugin | Settings screen for plugins (later, from the workbench) |
| Plugins folder, zip install, update, remove | |
| Trust: off until turned on | Plugin store, auto-update, signing |
| Process lifecycle and the message transport | Download manager, library insert |
| The Rust API and Tauri commands of the host | |

## Terms

- **Plugin:** a folder with a `plugin.toml` and a program. The app starts the program as a child process.
- **Host:** the Rust side that runs plugins (new crate `encore-plugins`).
- **Target:** an `<os>-<arch>` pair, such as `macos-aarch64`.
- **Run entry:** the command, arguments and environment the host uses for one target.

## Package

A plugin is a **zip** with `plugin.toml` at its top level, or inside one top-level folder (so zipping a folder works). Everything else in the zip is the plugin's own: binaries, scripts, assets.

```
usdb-1.0.0.zip
└── plugin.toml
└── icon.png
└── bin/
    ├── usdb-macos
    ├── usdb-linux-x86_64
    └── usdb.exe
```

## Manifest (`plugin.toml`)

```toml
api = 1                           # host API version this plugin is written for

[plugin]
id          = "usdb"
name        = "USDB"
version     = "1.0.0"
description = "The UltraStar community song database"
homepage    = "https://usdb.animux.de"
icon        = "icon.png"

[run.macos]                       # one universal binary for both Mac architectures
command = "bin/usdb-macos"

[run.windows-x86_64]
command = "bin/usdb.exe"

[run.linux-x86_64]
command = "bin/usdb-linux-x86_64"
args    = ["--log", "info"]
env     = { RUST_LOG = "info" }

[run.default]                     # any other computer: a script and an interpreter from PATH
command = "python3"
args    = ["main.py"]

[[options]]
key      = "username"
type     = "text"
label    = "Username"
required = true

[[options]]
key      = "password"
type     = "password"
label    = "Password"
required = true

[[options]]
key     = "videoQuality"
type    = "select"
label   = "Video quality"
default = "1080"
choices = [
  { value = "1080", label = "1080p" },
  { value = "720",  label = "720p" },
  { value = "none", label = "No video" },
]

[[options]]
key     = "languages"
type    = "multiselect"
label   = "Languages"
help    = "Only show songs in these languages"
default = ["en", "de"]
choices = [
  { value = "en", label = "English" },
  { value = "de", label = "German" },
  { value = "fr", label = "French" },
]

[[options]]
key     = "duetsOnly"
type    = "checkbox"
label   = "Duets only"
default = false
```

| Field | Required | Rule |
| --- | --- | --- |
| `api` | Yes | Integer. The host accepts `1`. Anything else: *unavailable*, "Made for a different version of the app". |
| `plugin.id` | Yes | `a-z0-9-`, 2–32 characters, starts with a letter. Names the plugin's folders and stored state, so it never changes. |
| `plugin.name` | Yes | Shown to people. 1–40 characters. |
| `plugin.version` | Yes | Semver (`1.0.0`, `1.1.0-beta.1`). |
| `plugin.description`, `plugin.homepage` | No | Shown in Settings. `homepage` is http(s). |
| `plugin.icon` | No | Path inside the plugin folder, see "Icon". |
| `run.<key>` | At least one | See "Choosing the program". |
| `run.<key>.command` | Yes | See below. |
| `run.<key>.args` | No | Strings, passed as is. No placeholders: folders and paths come in `initialize`. |
| `run.<key>.env` | No | String to string, added to the app's environment. |

| `options` | No | Array of option tables, see "Options". |

Other top-level tables are allowed and ignored by the host, so a later spec can add its own table (for example `[source]`) without changing this one. Unknown fields inside the tables above are ignored too, so newer plugins still load in older apps.

### Icon

- `plugin.icon` names a **PNG or SVG** inside the plugin (same path rules as a run `command`: `/`, never leaving the folder). A PNG is square and at least 256×256 px; an SVG has a square `viewBox`. At most 1 MB.
- The app draws it in a rounded square, the way Settings shows the plugin; the plugin draws its own background if it wants one, so a transparent icon sits on the app's tile colour.
- An SVG is shown as an image (`<img>`), never inlined, so its scripts and links don't run.
- No icon, or one that breaks a rule above: the app draws the plugin's first letter on a tile instead. A bad icon isn't a manifest error, so the plugin still loads; the log says why.
- From a zip that isn't installed yet (the update question), the host reads the icon out of the zip along with `plugin.toml` and keeps it in `<app_cache_dir>/plugins/.zips/`.
- The frontend gets the icon as a file URL it can show (Tauri's asset protocol), never the file's bytes over IPC.

### Choosing the program

- Run keys are `<os>-<arch>`, `<os>` or `default`, with `os` one of `macos`, `windows`, `linux` and `arch` one of `x86_64`, `aarch64` (Rust's `std::env::consts` names).
- The host takes the most specific match: `macos-aarch64`, then `macos`, then `default`. Any other key is a manifest error.
- A `command` with a `/` is a path inside the plugin folder (always `/`, also on Windows). The host adds `.exe` on Windows when it's missing and sets the executable bit on macOS and Linux when installing. A path that leaves the plugin folder (`..`, absolute) is a manifest error.
- A `command` without a `/` (`python3`, `node`) is looked up on `PATH` with the `which` crate.
- No matching entry: *unavailable*, "Not available on this computer". Command not found: *unavailable*, "Needs <command>".
- The working directory is the plugin folder.

## Options

A plugin declares its settings in the manifest, so Settings can draw the form without starting the plugin. The host stores the values and hands them to the plugin; what they mean is the plugin's business.

### Types

| `type` | Control | Value | `default` if missing |
| --- | --- | --- | --- |
| `checkbox` | Checkbox | `bool` | `false` |
| `text` | Text input | `string` | `""` |
| `password` | Password input | `string` | `""` |
| `select` | Select, one of `choices` | `string` | first choice |
| `multiselect` | Select, any number of `choices` | `string[]` | `[]` |

### Fields

| Field | Required | Rule |
| --- | --- | --- |
| `key` | Yes | `a-zA-Z0-9_`, starts with a letter, unique in the manifest. |
| `type` | Yes | One of the types above. Unknown type: manifest error. |
| `label` | Yes | Shown next to the control. 1–40 characters, sentence case. |
| `help` | No | One line under the control. |
| `required` | No | `text`, `password`, `select` and `multiselect` only: the value can't be empty (`""` or `[]`). Default `false`. |
| `default` | No | Must have the option's value type and, for `select` and `multiselect`, only values from `choices`. |
| `choices` | `select`, `multiselect` | At least one `{ value, label }`; values unique. |
| `placeholder` | No | `text` and `password` only. |

### Storing and sending

- Values are kept in `encore.db`, table `plugin_options` (`plugin_id`, `key`, `value` as JSON). A key the manifest doesn't declare any more is dropped on load; a missing key gets its default.
- **Passwords never reach the frontend.** `plugins_options_get` returns `{ "set": true | false }` for a `password` option instead of its value. `plugins_options_set` leaves a password unchanged when its key is missing, and clears it with `""`.
- The host checks values against the manifest before saving (type, `required`, `choices`); a wrong value is refused with the option's label, "Choose a video quality", "Fill in Username".
- A save may carry only some keys (Settings saves each change on its own, doc-32): the others keep their stored values, and `required` only refuses an empty value that is given, so required options can be filled one after the other.
- The plugin gets every value, passwords included, in `initialize` and, when the person saves the form, in `options/apply` (see "Protocol"). A plugin that refuses them answers with an error; the host keeps the new values and shows the message.
- Values survive updates. Remove deletes them. A plugin that's off can still be configured.

## Plugins folder and install

- Folders, one per plugin:

  ```
  <plugins_root>/<id>/              the unpacked zip, replaced on update
  <plugins_root>/.installing/<id>/  temporary, while a zip unpacks
  <app_data_dir>/plugin-data/<id>/  the plugin's own files, kept across updates
  <app_cache_dir>/plugins/<id>/     cache, may be deleted any time
  ```

- `<app_data_dir>` is the app's one data folder (`apps/desktop/src-tauri/src/paths.rs`); `<app_cache_dir>` is `dirs::cache_dir()` plus the app identifier, a new helper next to `app_data_dir()`. Both follow `ENCORE_DATA_DIR` in debug builds (the cache as `<ENCORE_DATA_DIR>/cache`).
- `<plugins_root>` is `<app_data_dir>/plugins` on macOS and Linux. On Windows it's `%LOCALAPPDATA%\de.lagmoellertim.encore\plugins`, because `<app_data_dir>` is in the Roaming profile, which some networks copy between computers at sign-in, and plugin programs are per computer and can be large.

  | OS | `<plugins_root>` | `<app_data_dir>` | `<app_cache_dir>` |
  | --- | --- | --- | --- |
  | macOS | `~/Library/Application Support/de.lagmoellertim.encore/plugins` | `~/Library/Application Support/de.lagmoellertim.encore` | `~/Library/Caches/de.lagmoellertim.encore` |
  | Windows | `%LOCALAPPDATA%\de.lagmoellertim.encore\plugins` | `%APPDATA%\de.lagmoellertim.encore` | `%LOCALAPPDATA%\de.lagmoellertim.encore\cache` |
  | Linux | `~/.local/share/de.lagmoellertim.encore/plugins` | `~/.local/share/de.lagmoellertim.encore` | `~/.cache/de.lagmoellertim.encore` |

  On Windows `dirs::cache_dir()` is `%LOCALAPPDATA%` itself, so the cache gets its own `cache` subfolder there.
- The host scans the folder at start and on `plugins_rescan`. A folder without a valid manifest is listed as *error* with the reason. Two folders with one `id`: both *error*, "Two plugins use the id <id>". Folders starting with `.` are skipped.
- **Choosing the zip:** *Install plugin* opens the system file dialog, filtered to `.zip`, and installs the file picked there. The app doesn't look in the Downloads folder or anywhere else on its own, and there's no drop target. The host itself only takes a path. This is the one plugin action that needs a keyboard and mouse (decision 13); the row says so.
- **Inspect:** the host reads `plugin.toml`, and the icon it names, from the zip without unpacking it. No manifest, or an invalid one, is refused with the reason ("This zip isn't a plugin", or the field that's wrong) and nothing is written.
- **Install:** unpack into `<plugins_root>/.installing/<id>/`, refusing entries with absolute paths or `..`, set the executable bit on every `run` command inside the folder, then replace `<plugins_root>/<id>/` in one rename. A running plugin of that id is stopped first.
- **Update:** installing an id that's already installed replaces its files and keeps its data folder. The frontend asks first, "Update <name> from 1.0.0 to 1.1.0?", or "Replace <name> with the same version?".
- **Remove:** stops it, then deletes its plugin folder, data folder, cache folder and stored state.
- Unzipping into the folder by hand works too; a rescan picks it up.

## Trust

- A new plugin is *off*. Turning it on is the person's choice, after: "Turn on <name>? It runs as a program on this computer and can read your files. Only turn on plugins you trust." (*Turn on* / *Cancel*).
- The host stores the SHA-256 of `plugin.toml` and of the chosen run command's file (when it's inside the folder). If either changes, through an update or by hand, the plugin is *off* again, "<name> changed. Turn it on again to use it."
- On and off, and the hashes, are kept in `encore.db` (new table `plugin_state`: `id`, `enabled`, `manifest_sha256`, `command_sha256`).

## States

| State | Meaning | Set by |
| --- | --- | --- |
| `off` | Installed, not turned on | Host |
| `ready` | On; starts when first used | Host |
| `running` | Its process is up | Host |
| `unavailable` | Wrong `api`, no run entry for this computer, or command not found; `message` says which | Host |
| `error` | Invalid manifest, duplicate id, or crashed too often; `message` says which | Host |

## Process model

- Each plugin runs as **one child process**, started on its first request, not at app start. A song source (`[source]`) is the exception: it starts at app start and as soon as it's turned on, because it has to get ready before anyone opens Get Songs ([Get Songs](doc-33%20-%20Get-Songs-Spec.md) decision 25).
- **Transport:** JSON-RPC 2.0 over stdin/stdout, one message per line (UTF-8 JSON, `\n`-terminated). stderr goes to the app log tagged with the plugin id, and to the plugin's log file (below), and is never parsed.
- Requests may run concurrently; answers are matched by `id` in any order. Both sides may send notifications.
- **Idle stop:** after 10 min with no request in flight, the host sends `shutdown`, closes stdin and kills the process after 2 s. Also on app quit, remove, update and turning off.
- **Crashes:** the process exiting unexpectedly fails every request in flight with `PluginCrashed`. The next request starts it again. After 3 crashes in 5 min the plugin is *error*, "Stopped working", until it's turned off and on, or the app restarts. *Turned on* stays usable for it (doc-33 decision 25).
- **Logs** ([Get Songs](doc-33%20-%20Get-Songs-Spec.md) decision 24): files in a `logs` folder in the app data folder, next to `plugins`, `plugin-data` and `encore.db`. Nothing in the app shows them.
  - `logs/encore.log`: the app's own log, at the same level as the console (`info`; debug builds `encore=debug`). On each start the last one becomes `encore.log.1`, so two runs are kept. It still goes to stderr as well.
  - `logs/plugins/<id>.log`: everything about one plugin, whatever the app log's level: each line of its setup command's stdout and stderr, each line of its stderr, each `log` message with its level, and the host's own lines about it (started, exited with its code, crashed, "Stopped working", "Setup failed", timed out). Each line starts with the local time and its kind (`setup`, `stderr`, `info`, `warn`, `error`, `host`); password option values are replaced by `***`, as in the app log. Past 1 MB the file becomes `<id>.log.1` and a new one starts. Removing the plugin deletes both.
- **Timeouts:** `initialize` 10 s; any other request 30 s unless the caller passes its own. A timeout fails that request; the process keeps running.

## Protocol

The host defines only the lifecycle. Every other method belongs to whatever uses the plugin, and the host passes it through untouched. Names are camelCase; both sides ignore unknown fields.

**`initialize`** (host → plugin, always first)

```json
{ "api": 1,
  "app": { "name": "Encore", "version": "0.9.0" },
  "platform": { "os": "macos", "arch": "aarch64" },
  "locale": "de-DE",
  "pluginDir": "<plugins_root>/usdb", "dataDir": "<app_data_dir>/plugin-data/usdb", "cacheDir": "<app_cache_dir>/plugins/usdb",
  "options": { "username": "ana", "password": "…", "videoQuality": "1080", "languages": ["en", "de"], "duetsOnly": false } }
```

→ `{ "api": 1 }`. Any other `api`, or no answer in 10 s: the process is stopped and the plugin is *unavailable*, "Made for a different version of the app" (or "Didn't start").

**`options/apply`** `{ "options": { … } }` → `null`, or an error whose `message` is shown as is ("Wrong username or password"). Sent to a running plugin when the person saves its form; a plugin that isn't running gets the new values in its next `initialize`.

**`shutdown`** `{}` → `null`. The plugin finishes up; the host then closes stdin.

**`log`** (plugin → host notification) `{ "level": "info" | "warn" | "error", "message": string }`, for messages that should reach the app log at a level; plain stderr lands at `debug`.

Errors use JSON-RPC error objects. The host's own failures reach callers as `PluginError`: `NotFound`, `Off`, `Unavailable(message)`, `Crashed`, `Timeout`, `Remote { code, message, data }`.

## Data from Rust

`encore-plugins` exposes:

```rust
pub struct PluginHost { /* registry, processes, store */ }

impl PluginHost {
    pub fn list(&self) -> Vec<PluginInfo>;
    pub fn rescan(&self) -> Result<()>;
    pub fn inspect_zip(&self, path: &Path) -> Result<ZipInfo>;        // manifest + cached icon path
    pub fn install_zip(&self, path: &Path) -> Result<PluginInfo>;
    pub fn remove(&self, id: &str) -> Result<()>;
    pub fn set_enabled(&self, id: &str, on: bool) -> Result<()>;
    pub fn options(&self, id: &str) -> Result<OptionValues>;          // passwords as { set }
    pub async fn set_options(&self, id: &str, values: OptionValues) -> Result<(), OptionsError>;

    pub async fn request(&self, id: &str, method: &str, params: Value,
                         timeout: Option<Duration>) -> Result<Value, PluginError>;
    pub fn notifications(&self, id: &str) -> broadcast::Receiver<Notification>;
}
```

`PluginInfo` = `{ id, name, version, description?, homepage?, icon?: string, state, message?, target?: string, options: OptionSpec[] }`, where `icon` is a URL the webview can load, where `OptionSpec` is an option from the manifest as is.

Tauri commands: `plugins_list`, `plugins_rescan`, `plugins_inspect_zip(path)`, `plugins_install(path)`, `plugins_remove(id)`, `plugins_set_enabled(id, on)`, `plugins_options_get(id)`, `plugins_options_set(id, values)` (→ `null`, or `{ key?, message }` when a value is refused or the plugin's `options/apply` failed), `plugins_open_folder`. Event `plugins_changed` with `PluginInfo[]`. `request` is Rust-only: the frontend never sends messages to a plugin directly; the feature that uses a plugin exposes its own commands.

The dev harness gets `app_start({ fake_plugins: true })` and `app_state` reports the plugin list.

## Plugins for v1

### Echo (for tests)

`plugins/echo/`, a small Rust binary in this workspace (`encore-echo-plugin`) with its own `plugin.toml`, loaded only by debug builds when `ENCORE_FAKE_PLUGINS=1` is set, trusted and on. It answers `initialize` and `shutdown`, plus `echo` (returns its params), `sleep { ms }`, `crash` (exits 1), `notify { method, params }` (sends that notification), `stderr { text }` and `options` (returns the values it last got). Its manifest declares one option of each type, and its `options/apply` fails with "Wrong password" when the password is `wrong`, so the whole option path can be tested. It's the reference implementation and what the host's tests use. Release builds never contain it.

No real plugins ship with the app.

## Repositories (later)

Not in v1. A later spec can add a `repository.toml`: a list of plugins with `id`, `name`, `version`, `api`, a zip `url` per target or one for all, and its `sha256`. This spec keeps it possible without changes:

- A zip from a repository goes through the same inspect, install and trust steps as one picked by hand; the repository only says where to download it.
- `id` is stable and `version` is semver, so the host can tell an update from a new plugin and a newer version from an older one.
- `api` lets the app skip versions it can't run before downloading.
- A per-target zip carries only its own `[run.*]` entry; run selection works the same.
- A repository entry may name an `icon` URL so the list shows icons before downloading; once installed, the zip's own icon is used.
- On install the host refuses a zip whose `plugin.toml` disagrees with the repository entry on `id` or `version`, or whose SHA-256 doesn't match.

## Components

None here. A Settings section for plugins (list, install, turn on, options, remove) comes with its own spec and workbench prototype. Its option form needs a text input and a password input (on a pad they open the `OnScreenKeyboard`), a checkbox, a select and a multiselect; that spec checks which exist in Encore.

## Copy

- States: "Off" · "Ready" · "Running" · "Not available on this computer" · "Needs <command>" · "Made for a different version of the app" · "Didn't start" · "Stopped working"
- Install: "This zip isn't a plugin" · "Update <name> from <a> to <b>?" · "Replace <name> with the same version?"
- Trust: "Turn on <name>? It runs as a program on this computer and can read your files. Only turn on plugins you trust." · "<name> changed. Turn it on again to use it."
- Duplicates: "Two plugins use the id <id>"
- Options: "Fill in <label>" · "Choose <label, lowercase>" · "Saved" (password set, shown instead of its value)

## Changes to other documents

Applied on approval, 2026-11-15.

- **doc-30 Plugin Contract Spec:** moved to `docs/screens/superseded/`, tagged `superseded`, with a banner pointing here. A song-source spec on top of this host replaces its source parts later.
- **AGENTS.md** §7 hard constraint 2: name the exception, installing a plugin needs a keyboard and mouse (doc-31).
- **AGENTS.md** §4 repository map: `crates/encore-plugins/` and `plugins/echo/` instead of `karaoke-sources` and `plugins/fake/`; the screen specs line names this spec instead of doc-30. §6.3: `plugin_state` and `plugin_options` in SQLite, passwords included, never sent to the frontend.
- **UX Concept** §8 and **Roadmap** "Downloads" row: song sources become a kind of plugin on this host, specified later.
- **Platforms** (doc-9) checklist: run key resolution `<os>-<arch>` → `<os>` → `default`; `.exe` and executable bit; `/` in commands on Windows; plugins under `%LOCALAPPDATA%` on Windows, not Roaming.
- **Song File Format:** drop the reference to plugin contract v2.
- **Beads:** epic bd-p3.7 and its subtasks are briefed against doc-30; they're retired (closed, `archived`) and replaced by this spec's follow-ups.

## Decisions

1. **`plugin.toml`, not `plugin.json`.** *(product owner, 2026-11-15)*
2. **The host is generic:** lifecycle only, every other method passed through. *(product owner, 2026-11-15)*
3. **`api` instead of `contract`,** starting again at 1. *(product owner asked for a new name, 2026-11-15; `api` proposed)*
4. **Run keys `<os>-<arch>` → `<os>` → `default`.** *(proposed)*
5. **Child process, JSON-RPC 2.0 over stdio, one line per message,** kept from doc-30. *(proposed)*
6. **Off until turned on, off again when it changes,** kept from doc-30. *(proposed)*
7. **Options in the manifest from v1,** with `checkbox`, `text`, `password`, `select` and `multiselect`, so plugins can be tried out with settings. *(product owner, 2026-11-15)*
8. **Passwords in `encore.db`, never sent to the frontend,** kept from doc-30. *(proposed)*
9. **Plugins in `%LOCALAPPDATA%` on Windows,** everywhere else in the app data folder. *(product owner, 2026-11-15)*
10. **Repositories come later** as a `repository.toml` on top of this manifest, which needs no change for it. *(product owner, 2026-11-15)*
11. **Plugins may bundle an icon** (PNG or SVG, square), with the first letter on a tile when there is none. *(product owner, 2026-11-15; format rules proposed)*
12. **Install by picking a file:** the system file dialog, nothing else; no Downloads list, no drop. *(product owner, 2026-11-15)*
13. **Installing a plugin needs a keyboard and mouse,** an exception to "pad alone reaches every action": it happens once, at the computer, and the system file dialog can't be driven by a pad. Everything else about plugins (turning on, options, remove) works with the pad. *(product owner, 2026-11-15)* Typing a plugin's text or password options needs a keyboard too ([Plugins Settings](doc-32%20-%20Plugins-Settings-Spec.md) decision 4).

## Follow-ups (created when this spec is approved)

An epic under bd-p3, "Plugin host", data only:

1. `encore-plugins` crate: manifest parsing and validation (options included), run selection, line codec, and the echo plugin.
2. Registry and install: folder scan, inspect, install, update, remove, trust, options storage and checks, `plugin_state` and `plugin_options` migrations. *(after 1)*
3. Process host: start, initialize, requests, notifications, timeouts, idle stop, crash handling. *(after 1; parallel with 2)*
4. Tauri commands and event, bindings, harness `fake_plugins` and `app_state`. *(after 2, 3)*

## Open questions

1. **`[source]` for now:** this draft leaves it out and lets later specs add their own tables. Should the first version already carry `[source]` (capabilities, filters) as a reserved table, even though the host ignores it?
2. **`min_app` version** in `[plugin]`, in addition to `api`? Not needed while `api` is 1.
