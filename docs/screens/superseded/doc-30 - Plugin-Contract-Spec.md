---
id: doc-30
title: Plugin Contract Spec
type: specification
created_date: '2026-11-10T12:00:00Z'
updated_date: '2026-11-15T12:00:00Z'
tags:
  - spec
  - superseded
---
# Contract: Song source plugins (v2)

> [!WARNING]
> **Deprecated 2026-11-15, replaced by the [Plugin Host Spec](../doc-31%20-%20Plugin-Host-Spec.md) (doc-31) and, for song sources, downloads and Get Songs, the [Get Songs Spec](../doc-33%20-%20Get-Songs-Spec.md) (doc-33, 2026-11-16).** Don't build from this document.

> How the app talks to download sources, and what it does with what they deliver. This is a contract, not a screen, so it follows the [Screen Spec Template](../doc-7%20-%20Screen-Spec-Template.md) where it fits and replaces the layout and focus sections with the protocol. Derived from [UX Concept](../../product/doc-1%20-%20UX-Concept.md) §5.6, §8 and §10, the [Roadmap](../../product/doc-2%20-%20Roadmap.md) ("Downloads" row) and [Song File Format](../../engineering/doc-11%20-%20Song-File-Format.md). The legacy host (JSON-RPC, `search` and `download` only, Python USDB plugin) was removed in bd-p0.16; nothing of it is reused. The screens that use this contract (Get Songs, the Downloads tray, Settings › Song sources) are specified in bd-p3.2. Where this spec differs from another document, see "Changes to other documents".

**Status:** approved 2026-11-10 (bd-p3.1) · **Reference:** none (no UI). The fake plugin (§ "Plugins for v1") is the executable reference.

## Purpose

A source plugin only answers questions and delivers files. The app draws all the UI, runs the downloads, checks what arrives and puts it in the library, so every source looks and behaves the same. Supporting a new source means writing a plugin, never touching a screen.

## Scope

| In this spec | Not in this spec |
| --- | --- |
| Plugin packaging, discovery, trust and process lifecycle | Get Songs screen, Downloads tray, toasts (bd-p3.2) |
| The JSON-RPC protocol between app and plugin | Settings › Song sources layout and its form controls (bd-p3.2) |
| Option forms and where options and sign-ins are kept | Plugin store, auto-update of plugins, signing |
| Rust download manager: queue, steps, validation, library insert | Writing to existing song files (`SongWriter`, see Decisions) |
| Merging and de-duplicating results across sources and against the library | Licensing or attribution UI (concept §12: ignored for now) |
| The commands and events the frontend gets | Stem splitting or other non-source plugins |
| The fake plugin for tests, and what the USDB plugin must do | The USDB plugin's code (its own repository) |

## What stays out of the app

The app knows sources only through this contract. **No code of the app names a website, a video platform or a download tool** (YouTube, yt-dlp or any other) *(product owner, 2026-11-10)*. Two reasons:

- **More than one platform:** a source may get its media from anywhere, and the app shouldn't change when one does.
- **Legal isolation:** downloading from video platforms isn't clearly legal everywhere, so that code lives only in the plugin that needs it, outside the app's crates and binary.

What a plugin may use from the app is generic: folders to write to, the app's bundled ffmpeg (`tools.ffmpeg` in `initialize`) and the contract itself. Every plugin that needs a download tool brings and updates its own copy. `pnpm check-release` fails if the release binary of the app contains the strings `yt-dlp` or `youtube`.

## Terms

- **Source:** a place songs come from (USDB). One plugin provides one source.
- **Plugin:** a folder with a manifest and a program. The app starts the program as a child process.
- **Host:** the Rust side of the app that runs plugins (new crate `karaoke-sources`).
- **Result:** one song a source offers. A result has one or more **versions** (different charts or uploads of the same song).
- **Job:** one download of one version, owned by the download manager.
- **Step:** a named stage of a job ("Notes", "Audio", "Checking"). The tray shows the current step.

## Process model

- Each plugin runs as **one child process**, speaking **JSON-RPC 2.0 over stdin/stdout**, one message per line (UTF-8 JSON, `\n`-terminated, no embedded newlines). stderr goes to the app log, tagged with the plugin id, and is never parsed.
- A plugin starts on first use (Settings opens Song sources, a search, a download), not at app start. It stops after **10 min** with no request and no running job, and when the app quits (stdin closed, then killed after 2 s).
- A plugin that crashes is restarted on the next request. After **3 crashes in 5 min** its status becomes *error* ("Stopped working. Try again in Settings.") until the user re-enables it or the app restarts. A crash during a job fails that job at its current step.
- Requests may run concurrently; the plugin answers them by `id` in any order. The download queue belongs to the app, not the plugin: the host decides how many downloads run at once (see "Download manager"), and a plugin must accept several `download` requests at the same time. A plugin may still pace its own requests to its site (USDB: one notes request per second); that makes a step slower, it never refuses or queues a download.
- Timeouts: `initialize` 10 s, `search`/`browse`/`details` 15 s, `status` and `options/apply` 30 s (sign-in may be slow). A download has no overall timeout but must send a progress notification at least every **60 s** or it fails with "Source stopped responding".
- Cancellation: the host sends the notification `$/cancel { id }`. The plugin stops the request and answers it with error code `-32800`. A plugin that ignores it is killed 5 s later if the request was a download.
- Each plugin gets its own folders, created by the host: `dataDir` (persists: tokens it chooses to keep, tools such as yt-dlp) and `cacheDir` (may be deleted at any time). Under `<app_data_dir>/plugin-data/<id>/` and `<app_data_dir>/plugin-cache/<id>/`. Downloads are written only to the job's `stagingDir`. The host doesn't enforce this (no sandbox); it's part of the contract.

## Packaging and discovery

### Where plugins come from

The app ships **no source plugins** *(product owner, 2026-11-10)*. Every plugin, USDB included, comes as a **zip** with `plugin.json` at its top level (or inside one top-level folder), and the app installs it *(product owner, 2026-11-10)*.

### Installing from a zip

- **Settings › Song sources › Install plugin** lists the zip files in the OS downloads folder (`dirs::download_dir()`) that contain a valid `plugin.json`, newest first, with name and version, so a pad alone can install one. *Choose a file…* opens the system file dialog for a zip elsewhere. Dropping a zip on the window installs it too (a mouse convenience).
- The app reads the manifest from the zip before unpacking. A zip without a valid manifest, or whose `contract` isn't 2, is refused with the reason and nothing is written.
- It unpacks into `<app_data_dir>/plugins/.installing/<id>/`, refusing entries with absolute paths or `..` (so a zip can't write outside that folder), sets the executable bit on the `run` command for this platform, then replaces `<app_data_dir>/plugins/<id>/` in one rename. A running plugin of that id is stopped first.
- Installing a zip with an id that's already installed is an **update**: "Update USDB from 1.0.0 to 1.1.0?" (or "Replace … with the same version?"). Its options, passwords and data folder stay. An update changes the files, so the trust prompt comes again.
- A new plugin is off after installing, and the app asks right away whether to turn it on (the trust prompt below).
- **Remove** (in the plugin's settings) deletes its folder, options and data folder after a confirm. Songs it downloaded stay in the library.
- Unzipping into the folder by hand also works; *Check again* (`sources_rescan`) picks it up. *Open plugins folder* (`sources_open_folder`, through `tauri-plugin-opener`) shows the folder.
- With no plugin installed, Get Songs and Settings say so and offer *Install plugin* (copy in bd-p3.2).

Debug builds also load the fake plugin from the build's own output when `ENCORE_FAKE_SOURCES=1` is set (the dev harness sets it with `fake_sources: true`); it is trusted and needs no turning on. Release builds never contain it.

The host scans the folder when it starts and when Settings › Song sources opens. Two folders with the same `id`: neither loads, and Settings shows both as *error*, "Two plugins use the id <id>". A folder without a valid manifest shows in Settings as *error* with the reason, so a person who dropped it in sees why it doesn't work.

### Manifest (`plugin.json`)

```json
{
  "contract": 2,
  "id": "usdb",
  "name": "USDB",
  "description": "The UltraStar community song database",
  "homepage": "https://usdb.animux.de",
  "version": "1.0.0",
  "run": {
    "macos-aarch64":  { "command": "bin/usdb-macos-aarch64" },
    "macos-x86_64":   { "command": "bin/usdb-macos-x86_64" },
    "windows-x86_64": { "command": "bin/usdb.exe" },
    "linux-x86_64":   { "command": "bin/usdb-linux-x86_64" },
    "*":              { "command": "python3", "args": ["main.py"] }
  },
  "capabilities": ["search", "browse", "details", "download"],
  "filters": ["language", "duet", "hasVideo"],
  "options": [
    { "key": "username", "type": "text", "label": "Username", "required": true },
    { "key": "password", "type": "password", "label": "Password", "required": true },
    { "key": "videoQuality", "type": "choice", "label": "Video quality",
      "choices": [{ "value": "1080", "label": "1080p" }, { "value": "720", "label": "720p" }, { "value": "none", "label": "No video" }],
      "default": "1080" }
  ]
}
```

- **`id`:** lowercase `a-z0-9-`, 2–32 chars, unique. It names the folders, the stored options and the provenance of every downloaded song, so it never changes.
- **`run`:** keyed by `<os>-<arch>` with `os` ∈ `macos`, `windows`, `linux` and `arch` ∈ `x86_64`, `aarch64`. The host picks the exact key, then `"*"`. An entry is `{ command, args?, env? }`. A `command` that contains a `/` is a path relative to the plugin folder (the host adds `.exe` on Windows if it's missing and sets the executable bit on macOS and Linux). A bare name, such as `python3`, is looked up on `PATH`. This lets a plugin ship one binary per platform, one script for everything behind `"*"`, or both. No matching entry, or a command that isn't found: status *unavailable*, "Not available on this computer" or "Needs python3".
- **`capabilities`:** `search` and `download` are required, so a browse-only source isn't possible for now; `browse` and `details` are optional. The app hides what a source doesn't offer.
- **`filters`:** which of the common filters `search` understands. The host drops results that don't match a filter the source can't apply, when the result says enough to tell.
- **`options`:** the form Settings draws. Types: `text`, `password`, `toggle`, `choice`. Each has `key`, `label`, optional `help`, `required` and `default`. Options are in the manifest, not the protocol, so Settings can draw the form without starting the plugin. `password` values are never sent to the frontend (see Options and sign-ins).
- A manifest with `contract` other than `2` gets status *unavailable*: "Made for a different version of the app".

### Trust (user plugins)

- A user plugin appears in Settings › Song sources as *off*. Turning it on asks once: "Turn on <name>? It runs as a program on this computer and can read your files. Only turn on plugins you trust." (*Turn on* / *Cancel*).
- The host remembers the SHA-256 of `plugin.json` plus the file the chosen `run` entry points to (when it's inside the folder). If either changes, the plugin is off again with "<name> changed. Turn it on again to use it."

## Protocol

All method and field names are camelCase. Every result object may carry more fields than listed; the host ignores unknown fields, so plugins and app can add fields without breaking each other.

### Lifecycle

**`initialize`** (host → plugin, first request, always)

```json
{ "contract": 2, "app": { "name": "Encore", "version": "0.9.0" },
  "platform": { "os": "macos", "arch": "aarch64" }, "locale": "de-DE",
  "dataDir": "...", "cacheDir": "...", "tools": { "ffmpeg": "/…/ffmpeg" }, "options": { "username": "ana", "password": "…", "videoQuality": "1080" } }
```
→ `{ "contract": 2, "status": Status }`. A plugin answering another `contract` is stopped and shown as *unavailable*.

`tools.ffmpeg` is the path of the ffmpeg the app ships for video (bd-3i1), or missing if there is none. Plugins may run it, for example to convert or join streams; they never have to bring their own.

**`options/apply`** `{ options }` → `Status`. Sent when the user saves the plugin's form in Settings; this is where a plugin signs in. Options are only ever sent this way and in `initialize`.

**`status`** `{}` → `Status`. Asked when Settings or Get Songs opens and before a search when the last status is older than 5 min.

**`status/changed`** (plugin → host notification) `Status`. For example a session expired during a download.

**`shutdown`** `{}` → `null`, then the host closes stdin.

`Status` = `{ "state": "ready" | "needsSignIn" | "offline" | "error", "message"?: string }`. `message` is shown to the person as is, so it's short and in sentence case ("Wrong username or password"). The host adds *unavailable* and *off* itself; plugins never send them.

### Search and browse

**`search`** `{ query, filters?: { language?: string[], duet?: bool, hasVideo?: bool }, cursor?: string, limit: number }` → `{ results: Result[], nextCursor?: string }`. `limit` is 30. The host asks for the next page when the screen scrolls near the end.

**`browse/categories`** `{}` → `{ categories: [{ id, name }] }` (e.g. Popular, Recently added). Only with the `browse` capability.

**`browse`** `{ categoryId, cursor?, limit }` → same as `search`.

`Result`:

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `id` | string | Yes | Stable within the source; used for details, download and provenance |
| `title`, `artist` | string | Yes | |
| `languages` | string[] | No | BCP 47 (`en`, `de`) |
| `year` | number | No | |
| `duet` | bool | No | Two or more parts |
| `hasVideo` | bool | No | |
| `rating` | number | No | 0–1; the app shows stars |
| `versions` | number | No | How many versions `details` will list; 1 if missing |
| `coverUrl` | string | No | http(s); fetched and cached by the host, never by the webview |
| `durationMs` | number | No | |

### Details

**`details`** `{ resultId }` → `{ result: Result, versions: Version[], extra?: [{ label, value }] }`. `extra` is shown as label/value lines (Genre, Edition, Uploaded by), so a plugin can show more without source-specific UI.

`Version` = `{ id, label, rating?, hasVideo?, notes?: string }`, for example `"label": "by mrsnow, golden notes fixed"`.

No audio preview in v1 *(product owner, 2026-11-10)*. A later contract version can add an optional `preview` method; plugins that don't know it are unaffected.

### Download

**`download`** `{ resultId, versionId?, stagingDir }` → `Delivery`, with progress notifications while it runs. Without `versionId` the plugin picks its best version.

**`download/progress`** (plugin → host notification) `{ requestId, step: { id, name }, fraction?: number }`. `requestId` is the `download` request's JSON-RPC id. `name` is human-readable and shown in the tray ("Notes", "Audio", "Video", "Getting download tool"). `fraction` is 0–1 within the step, left out when unknown. A new `step.id` ends the previous step.

`Delivery` (paths relative to `stagingDir`, any file names the plugin likes):

```json
{ "notes": "dl-81723.txt", "audio": "a.m4a", "video": "v.mp4", "cover": "c.jpg", "background": null,
  "warnings": ["Video not available, added without it"] }
```

- `notes` and `audio` are required; the others are optional.
- **The plugin fetches, the app finishes.** The plugin delivers the notes file as the source gave it, without parsing or editing it, and the media files it fetched. It doesn't name the song's folder or files, and it never writes outside `stagingDir`, `dataDir` and `cacheDir`. The app parses the notes, names the files, fills in the header lines that point at them and moves the folder into the library (see "Writing the song folder").
- Audio must be a format the engine decodes (Symphonia): MP3, M4A/AAC, OGG Vorbis, FLAC or WAV. M4A/AAC is new: `encore-audio` enables Symphonia's `isomp4` and `aac` features for it (today only mp3, wav, ogg, flac, pcm). Video can be any format the bundled ffmpeg reads; H.264 plays without a transcode, everything else is transcoded as it plays (bd-3i1), so plugins should prefer H.264.
- `warnings` are shown on the finished job in the tray.

### Errors

Standard JSON-RPC codes for protocol faults. Source errors use these codes; `message` is shown to the person:

| Code | Meaning | What the app does |
| --- | --- | --- |
| `1` `needsSignIn` | Sign-in missing or rejected | Source status *needs sign-in*; tray: "Sign in to <source> in Settings" |
| `2` `offline` | Source can't be reached | Inline "<source> didn't answer"; job offers *Retry* |
| `3` `notFound` | Result or version gone | Job offers *Try another version* when `details` lists more |
| `4` `rateLimited` | `data.retryAfterMs` | Host waits and retries once, then fails the step |
| `5` `sourceError` | Anything else the plugin understands | Shown with the step |
| `-32800` | Cancelled | Job is *cancelled* |

Any other failure (bad JSON, timeout, crash) is "<source> stopped responding".

## Download manager

Rust owns every job; the frontend only shows them (§6.1.1).

### Steps of a job

1. **Waiting** (host): queued until the "Downloads at once" setting allows another one. Jobs start in the order Get was pressed, whatever source they're from.
2. **Plugin steps:** whatever the plugin reports.
3. **Checking** (host): validation, below.
4. **Adding to library** (host): write the song folder, move it into place, rescan, provenance.

**Downloads at once** is a setting in Settings › Song sources: 1, 2, 3, 5 or No limit, default 3. A limit exists only so the first song finishes, and can be sung, sooner: on a home connection, ten downloads at once share the bandwidth and all finish late. No limit starts every job right away.

A job ends *finished*, *failed* (with the step it failed in and the message) or *cancelled*. *Retry* starts the same job from the beginning. *Try another version* opens Details (bd-p3.2).

### Staging and destination

- **Where a song goes:** a song downloads into a temporary staging folder first (below) and only reaches its final place once it has passed Checking. Its final place is the **library folder itself**, with no subfolder for downloads *(product owner, 2026-11-10)*: the default library folder (`Encore` in the OS music folder, bd-rxb), where downloaded songs sit next to the others. With more than one library folder, the setting *Download songs to* in Settings › Song sources picks which one; it lists only library folders, so a download is always in the library. Changing it moves nothing; new songs go to the new choice. Below, *download folder* means that library folder.
- **Staging:** `<download folder>/.encore-staging/<job id>/`, on the same volume as the destination, so moving is an atomic rename. The library scan must skip folders whose name starts with `.` (new: `collect_scanned_files` in `crates/encore-store/src/scan.rs` doesn't yet), so a half-done download never shows up as a song. Staging folders left from an earlier run are deleted when the host starts.
- **Destination:** `<download folder>/<Artist> - <Title>/`, with characters invalid on any of the three OSes replaced (`<>:"/\|?*`, trailing dots and spaces), cut to 120 characters, and ` (2)`, ` (3)` added if the folder exists. Every version is its own song (bd-wmx), so a second version gets its own folder.

### Validation (Checking)

A job fails at Checking, with the message in quotes, when:

- a file the delivery names isn't in the staging folder: "<source> didn't deliver the song";
- the notes don't parse through the UltraStar importer without a fatal error: "The notes file is broken";
- audio is missing, or Symphonia can't open it or reads a duration of 0: "The audio file is missing or can't be played";
- the last note ends more than 5 s after the audio ends: "The notes don't match the audio";

A video or cover that fails to open is dropped, not fatal, and adds the warning "Added without video" / "Added without cover".

### Writing the song folder

The app writes every downloaded song the same way, whatever the source:

```
<download folder>/<Artist> - <Title>/
  <Artist> - <Title>.txt
  audio.m4a      (extension as delivered)
  video.mp4
  cover.jpg
  background.jpg
```

- Media files get fixed ASCII names, so they can be written in any encoding the notes file uses.
- In the notes file, the app sets `#MP3` (and `#AUDIO` when the file is UltraStar 1.1 or newer), `#VIDEO`, `#COVER` and `#BACKGROUND` to those names, and removes such a tag when that file wasn't delivered or was dropped. It changes only those lines: encoding, line endings and every other byte stay as the source gave them. This happens in staging, before the song is in the library, so the rule that the app never changes a song in the library (concept §12) still holds.
- Then the folder is moved into place in one rename.

### Adding to library

- Write the song folder (above), move it to the destination, rescan just that folder, and record provenance in a new table `song_sources { song_id, plugin_id, result_id, version_id, downloaded_at }`.
- Emit `song_added { songId, title, artist }`. The Library's "New" shelf and the "Song added" toast (bd-p3.2) use it.
- The download history is kept in memory until the app quits. A job running when the app quits is lost, and its staging folder is removed on the next start.

### Already in the library

The host marks each result with `inLibrary: songId | null`:

1. a `song_sources` row with the same plugin, result and version (or result alone when the result has one version) → that song;
2. otherwise title and artist, normalized the way library search normalizes them (case, accents, punctuation, "feat." parts, bracketed suffixes like "(Radio Edit)"), equal → the oldest such song.

A result already in the library still offers Get (another version is a different song), but Get Songs shows it as *In library* (bd-p3.2).

### Merging across sources

A search goes to every enabled source with status *ready* in parallel. Results reach the frontend per source as they arrive, each marked with its source. Results from different sources with the same normalized title and artist are grouped into one row with one entry per source, ordered by rating. A source that fails or times out adds "<source> didn't answer" for that search and never holds back the others.

## Options and sign-ins

- All option values, passwords included, are stored in SQLite (`plugin_options { plugin_id, key, value }`), with `plugin_state { plugin_id, enabled, trusted_hash }`. No OS credential store *(product owner, 2026-11-10)*: one code path on all three OSes, and nothing to fall back to on SteamOS.
- `password` values never reach the frontend: `sources_list` says only whether one is set, and saving the form with an empty password field keeps the stored one. They are sent to the plugin only in `initialize` and `options/apply`, and never written to the log.
- A plugin's own tokens (session cookies) are its business, kept in its `dataDir`.

## Data from Rust

Commands (Specta-generated, §6.5) and events the screens in bd-p3.2 use. Names are proposals.

| Command / event | Shape | Used by |
| --- | --- | --- |
| `sources_list()` | `SourceInfo[]`: id, name, description, homepage, state (ready, needsSignIn, offline, error, unavailable, off), message, capabilities, filters, option fields, option values except passwords, which passwords are set | Settings › Song sources, Get Songs source picker |
| `sources_set_enabled(id, enabled)` | → `SourceInfo`; asks for trust first on a user plugin (the frontend shows the confirm, then calls `sources_trust(id)`) | Settings |
| `sources_set_options(id, values)` | → `SourceInfo` after `options/apply` | Settings |
| `sources_rescan()` | re-reads the plugins folder | Settings |
| `sources_install_candidates()` | zips in the downloads folder with a valid manifest: path, id, name, version, installed version if any | Settings › Install plugin |
| `sources_install(zipPath)` | → `SourceInfo`, or an error with the reason; the frontend confirms updates first using `sources_install_candidates` or `sources_inspect_zip(zipPath)` | Settings, window drop |
| `sources_inspect_zip(zipPath)` | manifest of a zip without installing it | Settings, window drop |
| `sources_remove(id)` | deletes the plugin, its options and data | Settings |
| `sources_open_folder()` | opens `<app_data_dir>/plugins/` in the OS file manager, creating it first | Settings, Get Songs empty state |
| `sources_changed` event | `SourceInfo[]` | Settings, Get Songs |
| `online_search(query, filters, sourceIds?)` | → `searchId`; results arrive as `online_results` | Get Songs |
| `online_more(searchId, sourceId)` | next page | Get Songs |
| `online_results` event | `{ searchId, sourceId, groups: ResultGroup[], error?, done }` with `inLibrary` and a host-cached cover path | Get Songs |
| `online_categories()` / `online_browse(sourceId, categoryId)` | same shapes as search | Get Songs empty state |
| `online_details(sourceId, resultId)` | `Details` | Get Songs details |
| `downloads_start(sourceId, resultId, versionId?)` | → `jobId` | Get Songs |
| `downloads_cancel(jobId)` / `downloads_retry(jobId)` / `downloads_clear()` | | Downloads tray |
| `downloads_list()` | `Job[]`: id, source, title, artist, state, step name, fraction, message, warnings, songId when finished | Tray, download badge |
| `downloads_changed` event | `Job[]`, at most 10 per second | Tray, badge (doc-8: active + failed count) |
| `song_added` event | `{ songId, title, artist }` | Library "New" shelf, toast |
| `download_folder_get()` / `download_folder_set(libraryFolder)` | one of the library folders | Settings |
| `downloads_at_once_get()` / `downloads_at_once_set(n \| null)` | `null` is No limit | Settings |

The dev harness gets `app_start({ fake_sources: true })`, which loads only the fake plugin, and `app_state` reports sources and jobs.

## Plugins for v1

### Fake (for tests)

`plugins/fake/`, a small Rust binary in this workspace, loaded only by debug builds (`pnpm check-release` checks the release has none of it). It returns a fixed catalog of about 40 generated songs with every field filled and some left out, delivers a generated tone and a valid notes file, and fails on purpose when the query or song title says so: `fail:notes`, `fail:audio`, `fail:check`, `slow` (a step every 2 s), `hang` (no progress), `crash`, `signin`. It's the reference implementation of this contract, and the harness suites for the host and the Get Songs screen use it.

### USDB

USDB (UltraStar Database, usdb.animux.de) is the largest community collection of UltraStar note files, with tens of thousands of songs. It hosts only the notes and lyrics; each song links the YouTube video its timing was made for.

The USDB plugin is a Rust program of its own, never linked into the app: it talks to the app only through this contract, like any dropped-in plugin. It lives in **its own repository, outside this one, and the app's installer doesn't include it** *(product owner, 2026-11-10)*: the app download contains no video downloader. That repository builds a zip per release with one binary per `<os>-<arch>` and the manifest above; people install it with *Install plugin* in Settings. It has its own tickets and releases; this section is what it must do to work with the app.

- **Sign-in:** USDB needs an account to download notes. Options: username, password, video quality (1080p, 720p, no video). Video quality is this plugin's setting, not an app-wide one *(product owner, 2026-11-10)*. Status *needs sign-in* until the sign-in works.
- **Several downloads at once:** accepted as the host sends them; notes requests to USDB stay at one per second inside the plugin, the media downloads run in parallel.
- **Search:** title/artist, with language and duet filters if USDB supports them server-side; `hasVideo` from whether the song page links a video.
- **Notes:** the UltraStar text from USDB, delivered unchanged; the app fills in the media lines.
- **Media through yt-dlp (product owner, 2026-11-10):** the plugin fetches the audio and video linked on the song page with yt-dlp. On the first download it downloads the official yt-dlp release binary for the platform into its `dataDir` (step "Getting download tool"), and updates it when a download fails in a way that suggests an outdated extractor. Audio as M4A, video as H.264 MP4 up to the chosen quality, as separate streams so nothing needs joining (the app plays audio and video separately); when only other formats exist, the plugin converts with `tools.ffmpeg`. yt-dlp updates itself (`yt-dlp -U`) at most once a day before a download, and again once when a download fails, then retries. All of this is plugin code; the app never sees it. A song without a usable media link fails at the "Audio" step with "No audio found for this song".
- **Cover:** from USDB, or the video thumbnail.
- **Rate limits:** at most one request per second to USDB.

## Components

None of its own. The screens that use it (bd-p3.2) need, beyond today's design system: a **text field** and a **password field** for option forms (today there is only `SearchField`; on a pad they open the `OnScreenKeyboard`), the `DownloadBadge` already planned in the [Shell spec](../doc-8%20-%20Shell-Screen-Spec.md), and `Toggle`, `Picker`, `SettingRow`, `ConfirmDialog`, `ProgressBar`, `Notice` and `Toast`, which exist.

## Copy

Strings this contract defines; the screens in bd-p3.2 own the rest.

- Source states: "Ready" · "Sign in to use" · "Can't reach <source>" · "Stopped working. Try again in Settings." · "Not available on this computer" · "Needs <command>" · "Made for a different version of the app" · "Off"
- Install: "Install plugin" · "Choose a file…" · "No plugins in your Downloads folder" · "Update <name> from <old> to <new>?" · "Replace <name> <version> with the same version?" · "This zip isn't a plugin" · "Made for a different version of the app" · "Remove <name>? Songs you got with it stay in your library."
- Trust: "Turn on <name>? It runs as a program on this computer and can read your files. Only turn on plugins you trust." · *Turn on* · *Cancel* · "<name> changed. Turn it on again to use it."
- Host steps: "Waiting" · "Checking" · "Adding to library"
- Failures: "<source> didn't deliver the song" · "The notes file is broken" · "The audio file is missing or can't be played" · "The notes don't match the audio" · "<source> didn't answer" · "<source> stopped responding" · "Sign in to <source> in Settings"
- Warnings: "Added without video" · "Added without cover"

## Changes to other documents

Applied on approval, 2026-11-10.

- **AGENTS.md** §4 repository map: add `crates/karaoke-sources/` (manifest, protocol, host, download manager) and `plugins/fake/`; note that real source plugins, USDB included, live in their own repositories. §6.3: plugin options, passwords included, in SQLite. §6.7: the `get-songs` tab and `downloads` overlay come with bd-p3.2, unchanged here.
- **UX Concept** §8: options are declared in the plugin's manifest, so Settings draws them without starting the plugin; add the states *unavailable* and *off*; results carry versions as a count and `details` lists them. Details has no preview audio in v1 (also §5.6, "a preview if the source provides audio"). Search is required, browse optional. §12 "Song files": the app still never changes a song in the library; it writes a downloaded song's folder before the song enters it, and plugins never write song files.
- **Song File Format**: "Roadmap placement" says `SongWriter` comes with plugin contract v2. Contract v2 needs only part of it: setting the media header lines of a new file in staging, with the same rules (only the named tags change, encoding and line endings kept). Editing songs already in the library, for stem splitting, stays on the Later list and can reuse that code.
- **Roadmap** "Downloads" row: names `karaoke-sources`.
- **Platforms** (doc-9) checklist: a plugin's `run` entry per `<os>-<arch>`; executable bit and `.exe` handling; file names valid on all three OSes.

## Decisions

1. **Child process over stdio, JSON-RPC 2.0, one line per message.** A crash can't take the app down, and a plugin can run tools such as yt-dlp. *(product owner, 2026-11-10)*
2. **Per-platform entries in the manifest, with `"*"` for scripts.** A plugin chooses binaries per platform, a script with an interpreter, or both. *(proposed, after product owner's question on per-OS binaries)*
3. **USDB fetches media itself with yt-dlp;** the app knows nothing about YouTube. *(product owner, 2026-11-10)*
4. **Plugins load from `<app_data_dir>/plugins/`,** off until trusted, untrusted again when they change. The app ships none. *(product owner, 2026-11-10; the trust rule is proposed)*
5. **Passwords are stored in `encore.db`,** not the OS credential store, and never sent to the frontend. *(product owner, 2026-11-10)*
6. **The plugin fetches, the app finishes:** the plugin delivers the files as fetched; the app parses, names the files, sets the media header lines, moves and indexes. *(proposed, after product owner, 2026-11-10: the app manages the library)*
7. **Downloads go straight into a library folder,** the default one unless *Download songs to* picks another. *(product owner, 2026-11-10)*
8. **Options in the manifest** so Settings draws the form without starting the plugin. *(product owner, 2026-11-10)*
9. **The app owns the download queue,** across all plugins; plugins accept as many downloads as they're sent. How many run at once is the "Downloads at once" setting, which can be No limit. Default 3. *(product owner, 2026-11-10)*
10. **Video quality is a plugin option,** set in that plugin's settings. *(product owner, 2026-11-10)*
11. **No audio preview in v1.** *(product owner, 2026-11-10)*
12. **Every source must offer search;** browse-only sources (song packs, a friend's library) are not supported for now. *(product owner, 2026-11-10)*
13. **No platform or download tool in the app's code,** checked by `pnpm check-release`; each plugin brings and updates its own tools. *(product owner, 2026-11-10)*
14. **Plugins may use the app's bundled ffmpeg** through `tools.ffmpeg`. *(proposed)*
15. **USDB lives in its own repository and isn't in the installer;** the app ships no source plugins. *(product owner, 2026-11-10)*
16. **Plugins come as zips the app installs,** from the downloads folder (pad-friendly), a file dialog or a drop; installing the same id again updates it. *(product owner, 2026-11-10; the details are proposed)*
17. **Songs download to a temporary folder first,** then move into the library folder itself (decision 7). *(product owner, 2026-11-10)*

## Follow-ups (created when this spec is approved)

An epic under bd-p3, "Plugin host and download manager", with subtasks in this order (data only; the screens are bd-p3.2's follow-ups):

1. `karaoke-sources` crate with manifest parsing, protocol types and the fake plugin (foundation).
2. Host: discovery, zip install, update and remove, `run` selection, process lifecycle, timeouts, cancel, crash handling, status. *(after 1)*
3. Store: `plugin_state`, `plugin_options`, `song_sources` migrations, and the "Downloads at once" and download folder settings. *(parallel with 2)*
4. Online search, browse and details: fan-out, merging, `inLibrary`, cover cache. *(after 2, 3)*
5. Download manager: queue, staging (and the scanner skipping `.`-folders), validation, writing the song folder (media header lines), destination, rescan, `song_added`. *(after 2, 3; parallel with 4)*
7. `pnpm check-release`: the app binary contains no `yt-dlp` or `youtube`. *(parallel with 2)*
6. Tauri commands and events, bindings, harness `fake_sources` and `app_state`. *(after 4, 5)*

The USDB plugin is built in its own repository, with its own tickets there; it needs only this spec. To test against the real app it needs a build with subtasks 1–6.

## Open questions

None right now.
