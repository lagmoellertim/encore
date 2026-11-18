---
id: doc-33
title: Get Songs Spec
type: specification
created_date: '2026-11-16T12:00:00Z'
updated_date: '2026-11-16T12:00:00Z'
tags:
  - spec
  - approved
---
# Spec: Get Songs and song sources

> How songs get from a song source, USDB first, into the library: the changes to the plugin host, the song source contract, the download manager, the Get Songs screen and the USDB plugin, and the order to build them in. It collects what was decided while prototyping Get Songs (2026-11-15 and 16). One spec for the whole feature: the changes it makes to doc-31, doc-32 and other documents are applied there when it's approved (see "Changes to other documents"). It replaces the source parts of the [Plugin Contract Spec](superseded/doc-30%20-%20Plugin-Contract-Spec.md) (doc-30); the parts of doc-30 that carry over are named where they're used.

**Status:** approved 2026-11-16 (bd-p3.2) · planned · phase bd-p3, epic in "Follow-ups"

**Prototype:** `apps/desktop/src/workbench/prototypes/get-songs/`, open at [`/?workbench=get-songs`](/?workbench=get-songs), idea *Store*; one frame, **Get Songs · Store**, on the Get Songs page. Its data shapes (`types.ts`) follow this spec until Rust has types; on approval they become `GetSongsViewProps` (part 4, "Data from Rust").

**Builds on:** [Plugin Host](doc-31%20-%20Plugin-Host-Spec.md) (doc-31) and [Settings › Plugins](doc-32%20-%20Plugins-Settings-Spec.md) (doc-32). Both are approved and built, on `main` since the merge `fec2b63` (crate `encore-plugins`).

## Decisions so far

All the product owner's, confirmed on approval (2026-11-16).

1. **Every source has one interface:** `search` and `download`. How a source answers is its own business and hidden from the host. *(2026-11-16)*
2. **USDB keeps its whole song list in its own SQLite** (in its `dataDir`), and searches and sorts that copy itself. USDB's own search can't search artist and title together and isn't fuzzy; the local copy can. *(2026-11-16)*
3. **No fallback while USDB fetches its list the first time.** Search waits until the list is in, which takes a few minutes, once. *(2026-11-16)*
4. **A plugin's readiness is one generic shape,** `{ ready, message?, progress?, action? }`, not a list of named states. It's called readiness because `PluginStatus` already names the host's lifecycle states. *(2026-11-16)*
5. **Get Songs shows no plugin readiness.** A source that isn't ready is left out of the shelves and search; only Settings › Plugins says why. Nothing announces that a source became ready. *(2026-11-16)*
6. **The app owns the shelves, and keeps them simple:** New songs, Popular and Top rated, one per sort, filled by every source that supports that sort. Nothing personal and nothing configurable for now. *(2026-11-16)*
7. **Only `id`, `title` and `artist` are required on a result.** A result carries the other fields it knows and leaves out the rest; the screen draws without them. Nothing is declared in advance. *(2026-11-15, declaration dropped 2026-11-16)*
8. **Versions are the host's grouping:** results on one source with the same normalised title and artist are one song with several versions. USDB lists every upload as its own song. *(2026-11-16)*
9. **Kept from doc-30:** no app code names a website, video platform or download tool; the download queue is Rust's, 3 at once by default; songs download to staging and then move into a library folder; USDB lives in its own repository and fetches media with yt-dlp; plugins may use the app's bundled ffmpeg. *(2026-11-10)*
10. **The USDB plugin is written in Python,** run with uv, and installs its packages through the setup step. *(2026-11-16; doc-30 had it in Rust)*
11. **The way in is a *Get songs* pill next to Settings in the Library's top line, on Menu (M).** Settings keeps its pill there for the mouse; on the pad and keyboard it moves to Menu on Get Songs, so it's Menu twice from the Library. Library search's "Search online" can come later. *(2026-11-16, "for now")*
12. **Downloads is a tab of Get Songs** for now, not the UX Concept's tray. *(2026-11-16)*
13. **A song with a sample plays it while it has focus,** as the Library plays the chorus, when the sample can be streamed. doc-30's "no preview in v1" no longer holds. *(2026-11-16)*
14. **With no ready source, Get Songs says "No songs here yet."** *(2026-11-16)*
15. **Search results from several sources take turns,** each source in its own order. Good enough while USDB is the only source. *(2026-11-16)*
16. **Browsing is a search:** one `search` method, with a text, a sort or both. A shelf is a search with its sort and no text. *(2026-11-16)*
17. **The plugin delivers a ready song folder:** the txt plus the files its header lines name. The app checks it, names the folder and moves it into the library. This reverses doc-30's decision 6 and doc-11's "Plugins never write song files". *(2026-11-16)*
18. **The app probes, the plugin converts.** The app checks every delivered folder with the library's own parser and decoders. It converts nothing for now: audio must already be MP3, OGG Vorbis, FLAC or WAV (what the engine decodes today), and video can be any format ffmpeg reads, since playback transcodes it live (bd-3i1). Conversion in the app comes with vocal processing and stem splitting, which need it anyway. *(2026-11-16)*
19. **Vocal and instrumental tracks come through the song folder:** `#VOCALS` and `#INSTRUMENTAL` lines, which the parser already reads. Nothing extra in the contract. *(2026-11-16)*
20. **No download settings in v1:** 3 downloads at once, into the first library folder. doc-30's *Downloads at once* and *Download songs to* wait until they're asked for. *(proposed, confirmed 2026-11-16)*
21. **Plugins use the app's ffmpeg, never their own.** The host passes the ffmpeg it uses for video in `tools.ffmpeg` (`ffmpeg_path()`: `ENCORE_FFMPEG`, then one next to the app, then the system `PATH`), which today is the system's. When the app ships its own, plugins get that one with no change. Without any ffmpeg, `tools.ffmpeg` is left out and the USDB plugin isn't ready: "Needs ffmpeg". *(2026-11-16)*
22. **The host fetches covers itself, page by page:** when a page of results arrives, all its covers load at once, with no rate limit, as USDB's own list page loads its 30 images; each is cached for good. Samples load one at a time, when a song keeps focus. *(2026-11-16)*
23. **The protocol is published as an OpenRPC document, and plugins use stock tools.** The host's Rust types export to `sdk/plugin-protocol.openrpc.json`. A plugin in any language generates its types from that with a generic JSON Schema generator, and handles messages with any JSON-RPC library. The project maintains nothing per language. *(2026-11-16)*
24. **Logs are files, not UI.** The app writes its own log and one log per plugin to files in the app data folder (doc-31 "Logs"): a plugin's setup output, its stderr and its `log` messages, at every level. Nothing in the app shows or opens them; a person finds them in the data folder, next to the plugins folder that *Open plugins folder* opens. *(product owner, 2026-11-16, after the first live test)*
25. **Turning a plugin on again retries it.** After "Setup failed" or "Stopped working", *Turned on* stays usable: turning the plugin on runs setup again or starts it again. Only "Two plugins use the id <id>" and *unavailable* dim it. A song source that's turned on starts at once, without waiting for the app's next start. *(product owner, 2026-11-16, after the first live test)*
26. **A download can be cancelled where it was started.** While the focused song waits or comes in, the card's primary button reads *Cancel*, with the step and percentage beside it over the fill, and A cancels it, as X does in the Downloads tab. *(product owner, 2026-11-16, after the hand test)*
27. **Samples play whatever the decoder can read, AAC in MP4 included.** USDB serves many samples as AAC in an MP4 container under a `.mp3` name, so the format comes from the file's content, never its name. Song audio stays as decision 18 says. *(product owner, 2026-11-16, after the hand test)*

## 1. Plugin host: readiness and setup

A change to [doc-31](doc-31%20-%20Plugin-Host-Spec.md), and to [doc-32](doc-32%20-%20Plugins-Settings-Spec.md) for how Settings shows it. Not specific to song sources.

**Readiness.** Once a plugin runs, it says whether it can serve:

```json
{ "ready": false, "message": "Getting the song list", "progress": 0.4 }
{ "ready": false, "message": "Wrong username or password", "action": "options" }
{ "ready": true }
```

| Field | Rule |
| --- | --- |
| `ready` | Whether it can answer requests now. |
| `message` | Shown as is, in the plugin's words. |
| `progress` | 0–1, when the plugin knows how far it is. Settings draws a bar for it. |
| `action` | What the person can do: `options` opens the plugin's options, `retry` asks again. None: it sorts itself out. |

- `PluginInfo` gets `readiness: PluginReadiness | null` (null while the plugin isn't running), and `plugins_changed` fires when it changes.
- The plugin returns it in its `initialize` answer and sends `readiness/changed` whenever it changes. The host keeps the last one. A plugin that never reports one is `{ ready: true }`.
- When a request fails because of the plugin's state (a session expired), the plugin also sends `readiness/changed`, so the source is left out everywhere until it recovers.
- The host's own lifecycle states (*off*, *unavailable*, *error*, *ready*, *running*) don't change. They say whether the program can run; readiness says whether it can serve.
- `options/apply` stays as it is. A plugin that signs in there answers with the result and sends its new readiness.

**Setup step.** Optional manifest entries for work that has to happen before the plugin's own code can run, such as installing Python packages. They work exactly like `run`: keyed per target, so a plugin can have different setup programs for each OS and architecture, or one for all *(product owner, 2026-11-16)*:

```toml
[setup.macos]                     # a bundled setup program per target, if the plugin wants one
command = "bin/setup-macos"

[setup.windows-x86_64]
command = "bin/setup.exe"

[setup.default]                   # any other computer: the same tool from PATH
command = "uv"
args    = ["sync", "--frozen"]
```

- **Choosing the entry:** the same rules as `run` in doc-31, and the same `command`, `args` and `env` fields. The most specific key wins (`macos-aarch64`, then `macos`, then `default`); paths with `/` stay inside the plugin folder, `.exe` and the executable bit are handled, and a bare name is looked up on `PATH`. Any other key is a manifest error.
- **Chosen separately from `run`:** a target with no matching `setup` entry has no setup step there. A plugin can ship a ready binary for macOS and Windows and run `uv sync` only on the `default` target.
- **Command not found:** *unavailable*, "Needs <command>", as for `run`.
- **Trust:** the host also hashes the chosen setup command's file when it's inside the plugin folder, alongside `plugin.toml` and the run command (doc-31 "Trust"). A changed setup program turns the plugin off again.
- **When it runs:** when the plugin is turned on and after an update. It doesn't run at install, because the plugin isn't trusted yet then.
- While it runs, the host reports the readiness `{ ready: false, message: "Installing what it needs" }` itself. If it fails: *error*, "Setup failed", with its output in the plugin's log file (doc-31 "Logs"); turning the plugin on again retries (decision 25).
- With setup done, the run command (`uv run --frozen main.py`) starts within the 10 s `initialize` timeout.

**Settings › Plugins** (doc-32) is the only place that shows readiness. To be designed in the workbench before approval:
- **The plugin's row:** while it's on but not ready, the sub is the message, with the percentage when there's progress ("Getting the song list · 40%"). The state chip stays *On*.
- **The plugin's page:** under the head, the message as a notice (info when it sorts itself out, warn when it has an action), with an 8 px bar under it for progress. For `retry`, a *Try again* action row comes first; for `options`, the option rows below are the action.

## 2. Song source contract

A new spec on top of doc-31: what a plugin with a `[source]` table answers. It replaces doc-30's protocol.

**Manifest:**

```toml
[source]
sorts = ["newest", "views", "rating"]
```

- `sorts`: the orders `search` takes. The host needs them before the plugin starts, to know which shelves a source can fill. A source with none appears in text search only.

**Methods:**

| Method | Params → result | Notes |
| --- | --- | --- |
| `search` | `{ query?, sort?, cursor?, limit }` → `{ results, nextCursor?, total? }` | With `query`: the source's own matching (fuzzy, artist and title together) and ranking, or `sort` if given. Without `query`: every song in `sort` order, which fills a shelf. |
| `download` | `{ resultId, stagingDir }` → `{ notes }`, with `download/progress` | The plugin leaves a ready song folder in `stagingDir` (see "Delivery"); `notes` names its txt. |

doc-30's `details`, `browse/categories` and `browse` are gone: USDB's list gives everything the card shows, the shelves are the app's, and browsing is a search with a sort.

**Delivery** *(decision 17)*: `stagingDir` holds a song folder as the library would scan it:

```
stagingDir/
├── Queen - Bohemian Rhapsody.txt      #AUDIO, #VIDEO, #COVER… name the files below
├── audio.ogg
├── video.mp4
├── cover.jpg
├── vocals.ogg                         optional, #VOCALS
└── instrumental.ogg                   optional, #INSTRUMENTAL
```

- The txt's header lines name files in the same folder, by relative path. The notes and lyrics stay as the source gave them.
- Audio is MP3, OGG Vorbis, FLAC or WAV; video is any format ffmpeg reads, H.264 preferred *(decision 18)*.
- The plugin writes nothing outside `stagingDir`, `dataDir` and `cacheDir`.

**Result:**

| Field | Required | Notes |
| --- | --- | --- |
| `id` | Yes | Stable within the source; used for download and provenance. |
| `title`, `artist` | Yes | |
| `cover` | No | http(s) URL. The host fetches it when the page arrives, all of a page's covers at once, and caches it for good; the webview never loads it *(decision 22)*. |
| `genre`, `year`, `edition` | No | `edition`: the release it was charted from. |
| `goldenNotes` | No | |
| `languages` | No | BCP 47. The host shows display names. |
| `creator` | No | Who made the chart. |
| `rating` | No | 0–1. |
| `views` | No | |
| `preview` | No | http(s) URL of a short audio sample. The host streams it; the webview never loads it. |
| `duet`, `durationMs`, `hasVideo` | No | USDB doesn't give these before the download. |
| `addedAt` | No | ISO date; lets the host merge New songs across sources by date. |

**What the host does with the answers:**
- **Asks only ready sources.** A source that isn't ready is skipped, with no error shown.
- **Search:** the query goes to every ready source at once. The host answers when all of them have answered, or after the 15 s timeout without the ones that didn't; one source failing never holds up the others. Results from several sources take turns *(decision 15)*.
- **Shelves:** a `search` with the shelf's sort and no text goes to every ready source that declares that sort. New songs merges by `addedAt` when every source gives it, otherwise it takes turns between sources. Popular and Top rated always take turns, since views and ratings can't be compared across sources.
- **Versions:** groups results on one source with the same normalised title and artist (the Library search's normalisation). The best-rated one leads.
- **In library:** a `song_sources` row for the same source and result, otherwise a normalised title and artist match (doc-30 "Already in the library").
- **Preview** *(decision 13)*:
  - When a song with a `preview` keeps focus as long as the Library waits before its chorus, the host fetches the sample and plays it on the preview bus of the `AudioEngine`, from the start.
  - Moving focus stops it. Samples are cached in the app's cache folder.
  - A sample that can't be fetched or decoded (MP3, OGG Vorbis, FLAC, WAV, or AAC in MP4 or ADTS; the format is read from the content, decision 27) plays nothing, without a message.
  - Nothing plays while a song is being sung.

**Errors:** JSON-RPC errors; `message` is shown as is with the download step it failed in. Timeouts and crashes are "<source> stopped responding". doc-30's error codes (`needsSignIn`, `offline`, …) are replaced by readiness.

## 3. Download manager

Rust, in the `store` module on top of `encore-plugins` (part 4, "Data from Rust"). doc-30's "Download manager" section carries over almost unchanged:
- The queue across all sources, in the order Get was pressed, 3 at once *(decision 20)*.
- Steps: Waiting, the plugin's steps (from `download/progress`), Checking, Adding to library.
- **Checking** *(decision 18)*: the app's word on whether the song plays, with the library's own code:
  - The txt parses with the UltraStar parser the scan uses, has notes, and every file its header lines name exists in the folder.
  - Audio decodes and is long enough for the last note. If not: "Audio: can't be played", and the job fails.
  - Video opens with the bundled ffmpeg. If not, the app removes the `#VIDEO` line (a header-only edit with `SongWriter`) and the job finishes with "Added without video".
  - Cover and background are readable images, or their lines are removed the same way, with a warning.
  - Vocals and instrumental, when named, are checked like audio; one that fails loses its line, and the song has no guide vocal.
- **Adding to library:** the app names the folder ("Artist - Title", made unique), moves it into the first library folder *(decision 20)*, rescans it, and writes a `song_sources` row for provenance.
- Retry starts the job again. Cancel sends `$/cancel` for the download (part 7), deletes its staging folder and takes the job off the list.
- Events: `downloads_changed` (at most 10 per second) and `song_added`.

## 4. Get Songs screen

The screen spec for bd-p3.2, in the [Screen Spec Template](doc-7%20-%20Screen-Spec-Template.md)'s sections. The prototype is the UI: the *Store* idea becomes `GetSongsView` on approval.

### Purpose

Find songs that aren't in the library yet, get them without leaving the couch, and see them arrive. Headings: "New songs", "Popular", "Top rated", "Downloads".

### Layout (1080p)

The Library's frame: `.enc` stage, padding 48 px top, 96 px sides, 44 px bottom, 36 px between the top line, the main area and the hint bar.

- **Top line (64 px):**
  - Left: the *Library* pill with the B glyph.
  - Centre: the *Search* pill, a 2 px divider, then LB, the tab track *Discover · Downloads*, and RB. While jobs are running or waiting, the Downloads tab reads "Downloads · 3".
  - Right: the *Settings* pill with the Menu glyph, as on the Library *(decision 11)*. No source readiness (decision 5).
- **Main area:** the left column fills the width, 56 px from the card. The card is 440 px on the right, in the focused song's colour, as on the Library.
- **Discover:** the three shelves stacked, 30 px apart.
  - Each shelf has a 36 px heading line: the name (Bricolage 30 px 800), the source tags when more than one source fills it, and on the right the size ("48,210 songs") when known.
  - Under it, a row of 7 covers (the Library's `encl-tile`, 20 px apart) that scrolls sideways, ending in a *See all* tile (a dashed tile, "See all", the size or "More songs").
  - The focused shelf's heading sits at the top of the column. Shelves that aren't focused are at 62 % opacity. The shelf below fades out over the last 120 px, above the hint bar.
- **See all:** the shelf's heading with its size and a *Discover* back button on the right, then a 7-column grid of covers (26 px row gap). The focused row sits second from the top, and the bottom 100 px fade out. Pages load as focus nears the end.
- **Search:**
  - The Library's 76 px search field, ivory outline, with the result count ("3 from USDB") and *Close* (B).
  - On a pad: the letter grid (`OnScreenKeyboard`, 590 px) on the left and the results on the right. On a keyboard: the results take the full width.
  - Result rows are the Library's 80 px rows: cover, title, "artist · year · source", and on the right the state ("In library", "Audio 40%", "Failed", "Duet").
- **Downloads:** the heading "Downloads" with "2 getting · 1 failed · 3 at once", then one 80 px row per job: cover, title, "artist · source", and on the right a 420 px block with the step and percentage over an 8 px bar, or the waiting, failed or finished line.
- **Cover tiles:**
  - **In library:** a dark pill on the cover's lower left, with a check.
  - **Waiting:** a "Waiting" pill.
  - **Failed:** a "Failed" pill with the warning icon.
  - **Getting:** an 8 px bar across the cover's foot.
  - **Without a cover:** the title's first letter on `--enc-raised-2`.
- **The card:** the Library's `encl-card`, built from the fields the song has:
  - Cover 392 × 392, square like the Library card's (product owner, 2026-11-16, after the hand test), cropped to fill, with the source tag top left; while its sample plays, the Library's "Previewing" chip on the cover.
  - Meta line (genre · year · length), title, artist.
  - Chips: language, edition, golden notes, duet, video.
  - Up to three facts (rating as stars, views, charted by, versions).
  - "Length and duet parts show once the song is in your library." while those aren't known.
  - A failed job's reason.
  - The primary button and, with several versions, *Versions* (X).
- **The primary button** is the one ivory-on-song action:
  - *Get*; then *Cancel* while the song is queued or comes in, with "Waiting", or the step's name and percentage, beside it over the fill *(decision 26)*. A cancels.
  - *Sing* once the song is in the library, *Retry* when it failed.
- **Versions:** a 960 px card on the veil with the song's cover, title and artist. Then one row per version: "Charted by <creator>" (*Best* on the first), "edition · golden notes · views", and stars. Hint bar *A Get this version · B Close*.
- **Toasts:** lower right, as the Shell's.
- Other window sizes: the Library's `Stage` scaling, nothing reaches the window edges but the ground.
- **The way in** *(decision 11)*: the Library's top line gets a *Get songs* pill (download icon, Menu glyph) left of the Settings pill, 12 px apart; the Settings pill keeps its gear and loses its Menu glyph. Menu (M) on the Library, or a click on the pill, opens Get Songs on Discover; a click on the Settings pill still opens Settings. On Get Songs, LB on Discover and B go back to the Library, to the shelf and song you left, and Menu (M) opens Settings.

### Components

| Region | Component(s) |
| --- | --- |
| Frame, top line, tabs | the Library's `encl-` frame, `TabTrack`, `Glyph`, `enc-pill-btn` |
| Shelves, See all grid | new `StoreShelf` (a sideways row ending in a See all tile) and the Library's tile, extended to `StoreTile` (state pill, progress foot, letter tile) |
| Card | new `StoreCard`, from the Library's `SongCard` (facts built from what's known, primary button with progress) |
| Search | the Library's search field and result rows, `OnScreenKeyboard` |
| Downloads | new `JobRow` (the Library's result row with a step, bar and state) |
| Versions | `Overlay`, `SettingRow`, new `Stars` |
| Empty state | `Notice`-like block with `Button` (as in the prototype) |
| Toasts | `Toast` |

New components: `StoreShelf`, `StoreTile`, `StoreCard`, `JobRow`, `Stars`. They go into Encore first, taken from the prototype. The prototype's CSS (`get-songs.css`) moves with them under `enck-` names.

### Data from Rust

All new work in Rust, in a `store` module on top of `encore-plugins`. The host does the merging, grouping and matching ("Rust thinks"); the View gets finished rows.

```ts
/** One song as Get Songs shows it: a group of versions on one source. */
type StoreSong = {
  key: string;              // stable for the screen: sourceId + normalised title and artist
  sourceId: string;
  sourceName: string;
  title: string;
  artist: string;
  cover: string | null;     // host-cached file, as a URL the webview can load; null until it has loaded
  color: string;            // screen colour from the cached cover (extract_screen_color_from_file), neutral without
  genre?: string; year?: number; edition?: string; goldenNotes?: boolean;
  languages?: string[];     // display names
  creator?: string; rating?: number; views?: number;
  duet?: boolean; durationMs?: number; hasVideo?: boolean;
  hasPreview: boolean;
  versions: StoreVersion[]; // best first; at least one
  inLibrary: string | null; // song id
};
type StoreVersion = { resultId: string; creator?: string; edition?: string; goldenNotes?: boolean; rating?: number; views?: number };
type StoreShelfData = { sort: 'newest' | 'views' | 'rating'; songs: StoreSong[]; total?: number; more: boolean; loading: boolean };
type DownloadJob = {
  id: string; song: StoreSong; resultId: string;
  state: 'waiting' | 'running' | 'done' | 'failed';   // a cancelled job leaves the list
  step: string; fraction?: number; message?: string; warnings: string[]; songId?: string;
};
```

| What | Command or event | New |
| --- | --- | --- |
| The ready sources, with their names (for "3 from USDB") and sorts (which shelves show) | `store_sources()` → `{ id, name, sorts }[]`, ready ones only; event `store_sources_changed` | Yes |
| A shelf's first page and the next ones | `store_shelf(sort, cursor?)` → `StoreShelfData` page; it answers before the covers have loaded | Yes |
| Covers as they arrive | event `store_covers` (`{ key, cover, color }[]`), batched; a tile shows its placeholder until then | Yes |
| Search | `store_search(query, cursor?)` → `{ songs, more }`; the host asks every ready source and takes turns between their answers | Yes |
| The focused song's sample | `store_preview_play(sourceId, resultId)` (fetches to the cache, plays on the preview bus); `preview_stop()` | Play is new; stop exists |
| Get a song or a version | `downloads_start(sourceId, resultId)` → job id | Yes |
| Cancel, retry, remove, clear finished | `downloads_cancel(id)`, `downloads_retry(id)`, `downloads_remove(id)`, `downloads_clear_finished()` | Yes |
| The queue | `downloads_list()`; event `downloads_changed` (`DownloadJob[]`, at most 10 per second) | Yes |
| A song arrived | event `song_added { songId, title }` (toast; the Library's New shelf) | Yes |
| Sing a song that's in | the Shell's existing route to Get Ready with `songId` | No |

**View props** (`GetSongsViewProps`): `sources` (the ready ones), `shelves: StoreShelfData[]`, `searchResults`, `jobs`, `previewPlaying`, `reduceMotion`, and callbacks `onLoadMore(sort)`, `onSearch(query)`, `onLoadMoreResults()`, `onFocusSong(song | null)` (the container starts and stops the sample after the Library's rest), `onGet(song, resultId?)`, `onCancel(id)`, `onRetry(id)`, `onRemove(id)`, `onClearFinished()`, `onSing(songId)`, `onBack()`, `onOpenSettings()`. The prototype's `types.ts` becomes these.

### Input mapping

| Action | Pad | Keyboard | Mouse |
| --- | --- | --- | --- |
| Move | D-pad | Arrows | Hover sets focus, never scrolls |
| Get the focused song; Sing once it's in; Retry when it failed; open See all on its tile | A | Enter | Click the focused tile, or the card's button |
| Versions, when there are several | X | F | The card's *Versions* |
| Search | Y | / | The *Search* pill |
| Discover · Downloads; LB on Discover goes to the Library | LB · RB | Q · E | The tabs |
| Back: See all and search → Discover; Downloads → Discover; Discover → Library | B | Esc | The *Library* pill |
| Downloads: cancel a running or waiting job, remove a finished or failed one | X | F | — |
| Downloads: clear finished | View | — | — |
| Settings | Menu | M | The *Settings* pill |
| Letter grid: type, space, delete, done (Menu is Done while the grid has focus) | A, Y, X, Menu | — | Click the keys |

Hint bar, in order:
- **Discover and See all:** Ⓐ Get (or Cancel, Sing, Retry, See all) · Ⓧ Versions (when there are several) · Ⓨ Search · LB RB Discover · Downloads · Ⓑ Library on Discover, Ⓑ Discover on See all.
- **Search:** Ⓐ Get … · Ⓧ Versions · LB RB · Ⓑ Close search. On the letter grid: Ⓐ Type · Ⓨ Space · Ⓧ Delete · ☰ Done.
- **Downloads:** Ⓐ Sing or Retry (when the job allows) · Ⓧ Cancel or Remove · ⧉ Clear finished (when one is finished) · LB RB · Ⓑ Discover.
- **No source ready:** Ⓐ Open Settings · Ⓑ Library.

### Focus

- **On entry:** always Discover, on the shelf and cover it had before in this session; the first time, the first cover of the first shelf.
- **Regions:**
  - Discover: shelves top to bottom, covers left to right, with *See all* last in each shelf. Up and Down keep the column as far as the next shelf reaches.
  - See all: the grid.
  - Search: the letter grid, then the results (Right from the grid's last column; Menu, or *Done*). On a keyboard, the field takes the typing and Up and Down walk the results.
  - Downloads: the job list.
  - The top line and the card take no focus.
- **Focus memory:** each tab keeps its shelf, column, grid position and search query for the session. Back from Get Ready returns to the song that was sung.
- **Getting a song** leaves focus where it is. A finished download doesn't move focus. In Downloads, a removed job's focus goes to the next row, or the one before.
- **When songs disappear** (a source stops being ready): its songs leave the shelves, and focus goes to the same place in the shelf, or the shelf above. No source left: the empty state.
- No loops.

### Scaling with players and mics

The screen shows no players or mics: 1, 2, 4 or 8 singers look the same. Downloads continue during Sing; the Downloads tab and toasts aren't shown there.

### States

- **No ready source** (none installed, or none ready): "No songs here yet" · "Songs come from the source plugins in Settings › Plugins." · *Open Settings* (focused). The screen doesn't say why (decision 5).
- **Loading:** a shelf's placeholders (tiles without covers, a bar for the text) until its first page arrives.
- **A shelf no ready source can fill:** not shown.
- **Search:** empty field: "Type a title or an artist. Every song source is searched at once." Nothing found: "Nothing on <sources> matches “<query>”. Try the artist's name, or fewer words."
- **Downloads empty:** "Nothing downloading" · "Songs you get show up here. Go back to Discover with LB".
- **A failed job:** "<step>: <reason>" on the row and the card; *Retry*.
- **A finished job with warnings:** "In library · Added without video".

### Copy

- Tabs and headings: "Discover", "Downloads", "New songs", "Popular", "Top rated", "Search", "See all", "More songs", "<n> songs".
- Buttons: "Get", "Waiting", "Sing", "Retry", "Versions", "Library", "Search", "Close", "Open Settings", "Get this version", "Best".
- Pills and lines: "In library", "Waiting", "Failed", "Previewing", "Charted by <creator>", "Length and duet parts show once the song is in your library.", "<n> getting · <n> failed · <n> at once", "Waiting for a free slot".
- Steps (the host's): "Waiting", "Checking", "Adding to library"; the plugin names its own.
- Toast: "Song added: <title>".
- Errors: "<source> stopped responding", "Audio: can't be played".
- Accessible names: "Search online", "<title> by <artist>", "<n> versions", "Selected song".

## 5. USDB plugin

Its own repository, a **Python** program run with uv, never in the installer *(decision 10)*. Built against parts 2 and 7 once this spec is approved.

**Packaging:**

```toml
[setup.default]
command = "uv"
args    = ["sync", "--frozen", "--python-preference", "only-managed"]

[run.default]
command = "uv"
args    = ["run", "--frozen", "--python-preference", "only-managed", "usdb_plugin"]
```

- `pyproject.toml` and `uv.lock` in the zip pin the Python version and the packages; yt-dlp isn't among them, so it can update itself (below). The setup step installs them into the plugin folder's `.venv`, once per version.
- **uv-managed Python only:** its builds bring a recent SQLite with FTS5 and the trigram tokenizer (SQLite 3.34 or newer). A system Python can bring an older SQLite, and the search would then silently get worse.
- uv itself isn't bundled: without it the plugin is *unavailable*, "Needs uv". Its README says how to install it on each OS.

**Behaviour:**

- **Catalog:** fetches USDB's song list once into SQLite in its `dataDir`: the list view's columns (id, artist, title, genre, year, edition, golden notes, language, creator, rating, views) and the cover and sample URLs. Readiness during the fetch: "Getting the song list", with progress. Afterwards, on each start and every few hours, it fetches new songs as far as the newest known id. Views and ratings refresh about once a day.
- **Search:** SQLite FTS5 with the trigram tokenizer over artist and title together, so word order, partial words and small typos still match. Ranked by match, then views.
- **Browse:** `newest` by USDB id or date, `views`, `rating`, straight from the local copy.
- **Sign-in:** username and password options. When they're refused: "Wrong username or password", `action: options`.
- **Preview:** each result's `preview` is USDB's sample URL.
- **Download:** writes a ready song folder into `stagingDir` *(decision 17)*:
  - The notes from USDB; the plugin rewrites only the header lines that name files.
  - Audio and video through yt-dlp, which the plugin installs into its `dataDir` from PyPI and updates itself: at most once a day before a download, and once more after a failure that looks like an outdated yt-dlp, then that download is retried (product owner, 2026-11-16). yt-dlp needs a JavaScript runtime for YouTube; the plugin installs Deno from PyPI next to it, so nothing needs installing by hand. The plugin's plan (`usdb-plugin/docs/plan.md`) has the details.
  - The audio converted to OGG Vorbis or MP3 with ffmpeg (yt-dlp's audio extraction), since YouTube gives M4A or Opus. It uses the app's ffmpeg from `tools.ffmpeg` *(decision 21)*; when that's missing, its readiness is not ready, "Needs ffmpeg".
  - The video as it comes, H.264 MP4 preferred up to the chosen quality.
  - The cover from USDB, or the video thumbnail.
  - Steps: Notes, Audio, Video.
- **Politeness:** at most one request per second to USDB, the catalog fetch included. Notes downloads take part in the same limit.
- **The code:** types generated from Encore's OpenRPC document with a stock generator, `jsonrpcserver` for the messages, and an asyncio loop over stdin and stdout (part 8). Nothing Encore-specific beyond the document.

## 6. Fake source (for tests)

A test source in this repository, like the echo plugin, loaded only by debug builds:
- A fixed catalog of about 40 generated songs, with every field present on some songs and missing on others.
- All three sorts.
- A scripted readiness: not ready with progress (as if fetching its list), not ready with "Wrong password" and `action: options`, then ready.
- Delivered folders that test Checking: one with vocals and instrumental, one with M4A audio (refused), one with a broken video (added without video).
- Failures on purpose (`fail:notes`, `fail:audio`, `slow`, `hang`, `crash`).

It's the reference for the contract, and what the harness suites for the host and Get Songs use.

## 7. JSON-RPC reference

Every message between the app and a song source plugin, as an example. The transport is doc-31's:
- JSON-RPC 2.0 over stdin and stdout, one message per line (UTF-8 JSON, ending in `\n`). stderr is for logs and never parsed.
- Both sides may send requests and notifications at any time. Requests can run at once, and answers come back in any order, matched by `id`.
- Names are camelCase. Both sides ignore fields they don't know, so either side can add fields without breaking the other.

`→` is host to plugin, `←` is plugin to host. Each message is shown on several lines for reading; on the wire it's one line.

### Lifecycle (doc-31, with part 1's changes)

**`initialize`**: always the first request.

```json
→ { "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
      "api": 1,
      "app": { "name": "Encore", "version": "0.9.0" },
      "platform": { "os": "macos", "arch": "aarch64" },
      "locale": "de-DE",
      "pluginDir": "/Users/ana/Library/Application Support/de.lagmoellertim.encore/plugins/usdb",
      "dataDir": "/Users/ana/Library/Application Support/de.lagmoellertim.encore/plugin-data/usdb",
      "cacheDir": "/Users/ana/Library/Caches/de.lagmoellertim.encore/plugins/usdb",
      "tools": { "ffmpeg": "/Applications/Encore.app/Contents/MacOS/ffmpeg" },
      "options": { "username": "ana", "password": "secret", "videoQuality": "1080" } } }

← { "jsonrpc": "2.0", "id": 1, "result": {
      "api": 1,
      "readiness": { "ready": false, "message": "Getting the song list", "progress": 0 } } }
```

- `tools` is new in doc-31, taken over from doc-30. `ffmpeg` is the one the app itself uses (`ffmpeg_path()`), left out when there's none *(decision 21)*.
- `readiness` is new (part 1). Without it, the plugin is `{ "ready": true }`.
- The answer must come within 10 s. Long work, such as the first catalog fetch, starts after answering and is reported through `readiness/changed`.

**`readiness/changed`**: a notification, whenever the readiness changes.

```json
← { "jsonrpc": "2.0", "method": "readiness/changed", "params": { "ready": false, "message": "Getting the song list", "progress": 0.4 } }
← { "jsonrpc": "2.0", "method": "readiness/changed", "params": { "ready": true } }
← { "jsonrpc": "2.0", "method": "readiness/changed", "params": { "ready": false, "message": "Wrong username or password", "action": "options" } }
```

Send progress at most about once a second. The host keeps only the last one.

**`options/apply`**: when the person saves the plugin's options in Settings.

```json
→ { "jsonrpc": "2.0", "id": 7, "method": "options/apply", "params": { "options": { "username": "ana", "password": "new-secret", "videoQuality": "720" } } }
← { "jsonrpc": "2.0", "id": 7, "result": null }
← { "jsonrpc": "2.0", "method": "readiness/changed", "params": { "ready": true } }
```

Refused values are an error, and its `message` is shown next to the form:

```json
← { "jsonrpc": "2.0", "id": 7, "error": { "code": 1, "message": "Wrong username or password" } }
```

**`log`**: a notification, for messages that should reach the app log at a level. Plain stderr goes there at `debug`. Both always land in the plugin's own log file, whatever the app log's level (doc-31 "Logs").

```json
← { "jsonrpc": "2.0", "method": "log", "params": { "level": "warn", "message": "USDB answered 503, trying again in 30 s" } }
```

**`$/cancel`** (new): the host no longer needs a request's answer. Cancel in the Downloads tab sends it for the download.

```json
→ { "jsonrpc": "2.0", "method": "$/cancel", "params": { "id": 42 } }
← { "jsonrpc": "2.0", "id": 42, "error": { "code": -32800, "message": "Cancelled" } }
```

The plugin stops the work, removes what it wrote to the staging folder, and answers the request with `-32800`. A request that already finished is simply answered as usual.

**`shutdown`**: on idle stop, app quit, update, remove and turning the plugin off. The host closes stdin after the answer, and kills the process after 2 s.

```json
→ { "jsonrpc": "2.0", "id": 9, "method": "shutdown", "params": {} }
← { "jsonrpc": "2.0", "id": 9, "result": null }
```

### Song source methods

**`search`**

```json
→ { "jsonrpc": "2.0", "id": 12, "method": "search", "params": { "query": "queen bohemian", "limit": 30 } }
← { "jsonrpc": "2.0", "id": 12, "result": {
      "results": [
        { "id": "11873", "title": "Bohemian Rhapsody", "artist": "Queen",
          "cover": "https://usdb.animux.de/data/cover/11873.jpg",
          "genre": "Rock", "year": 1975, "edition": "SingStar Queen",
          "goldenNotes": true, "languages": ["en"], "creator": "SsX",
          "rating": 0.9, "views": 48211,
          "preview": "https://usdb.animux.de/data/sample/11873.mp3",
          "addedAt": "2009-04-12" },
        { "id": "20544", "title": "Bohemian Rhapsody", "artist": "Queen",
          "goldenNotes": false, "languages": ["en"], "creator": "Canni", "rating": 0.6, "views": 3120 }
      ],
      "nextCursor": "30" } }
```

- `query` is the text as typed. How it matches is the plugin's business.
- `limit` is 30. The next page sends `"cursor": "30"`, the `nextCursor` from before; no `nextCursor` means there's no more.
- A result carries only the fields it knows. Here, the second result is a second upload of the same song: the host groups the two as versions.
- The cover and sample URLs above are examples, not USDB's real addresses.

**`search` with a sort** (a shelf, or See all):

```json
→ { "jsonrpc": "2.0", "id": 13, "method": "search", "params": { "sort": "newest", "limit": 30 } }
← { "jsonrpc": "2.0", "id": 13, "result": { "results": [ … ], "nextCursor": "30", "total": 48210 } }
```

- `sort` is one of `newest`, `views` or `rating`, and only one the source declares in `[source] sorts`.
- Without `query` it lists every song in that order. With both, it's the text search in that order.
- `total` (optional) is shown as "48,210 songs" and on See all.

**`download`**

```json
→ { "jsonrpc": "2.0", "id": 42, "method": "download", "params": {
      "resultId": "11873",
      "stagingDir": "/Users/ana/Library/Caches/de.lagmoellertim.encore/staging/7f3c" } }

← { "jsonrpc": "2.0", "method": "download/progress", "params": { "requestId": 42, "step": { "id": "notes", "name": "Notes" } } }
← { "jsonrpc": "2.0", "method": "download/progress", "params": { "requestId": 42, "step": { "id": "audio", "name": "Audio" }, "fraction": 0.35 } }
← { "jsonrpc": "2.0", "method": "download/progress", "params": { "requestId": 42, "step": { "id": "video", "name": "Video" }, "fraction": 0.1 } }

← { "jsonrpc": "2.0", "id": 42, "result": { "notes": "Queen - Bohemian Rhapsody.txt" } }
```

- `resultId` is the id of the chosen version, so Versions passes that upload's id.
- **Progress:** `requestId` is the `download` request's `id`. `step.name` is shown in the Downloads tab. A new `step.id` ends the step before it, and `fraction` (0–1) is left out when unknown. At least one progress message every 60 s, or the job fails with "USDB stopped responding".
- **The answer:** `notes` is the txt's path relative to `stagingDir`. Everything else is in the txt's header lines (part 2, "Delivery").
- **What the plugin may write:** nothing outside `stagingDir`, `dataDir` and `cacheDir`.

A failed download:

```json
← { "jsonrpc": "2.0", "id": 42, "error": { "code": 1, "message": "No audio found for this song" } }
```

The Downloads tab shows the message with the step it failed in: "Audio: No audio found for this song".

### Errors

| Code | When | What the app shows |
| --- | --- | --- |
| `-32700`, `-32600` | A line that isn't JSON-RPC | "<source> stopped responding" |
| `-32601` | A method the plugin doesn't have | The same; the host only calls methods the manifest promises |
| `-32602` | Bad params | The same |
| `-32800` | Cancelled with `$/cancel` | The job is cancelled |
| `1` | Anything the plugin understands | `message` as is, with the step for downloads |

There are no more source error codes: a plugin that can't serve sends `readiness/changed` instead (part 1).

### Timeouts

| Request | Timeout |
| --- | --- |
| `initialize` | 10 s |
| `options/apply` | 30 s (signing in may be slow) |
| `search` | 15 s; a late answer is dropped and that source is left out of that search or shelf |
| `download` | none overall, but a `download/progress` at least every 60 s |
| `shutdown` | 2 s, then the process is killed |

### A first start, in order

1. The person turns USDB on in Settings › Plugins. The host runs `[setup.default]` (`uv sync`); the row says "Installing what it needs".
2. Get Songs opens. The host starts the plugin and sends `initialize`. The plugin answers right away with `ready: false`, "Getting the song list", and starts fetching.
3. `readiness/changed` about once a second while it fetches: progress 0.1, 0.2, … The Settings row shows the bar; Get Songs says "No songs here yet".
4. `readiness/changed` `{ "ready": true }`. The next time Get Songs draws, the host sends `search` three times, once per shelf with its sort, and the shelves fill.
5. Typing "queen" sends `search` with the text. A gets a song: `download`, `download/progress` for each step, then the answer naming the txt. The host checks the folder and adds the song, and a toast says "Song added: Bohemian Rhapsody".

## 8. Plugin protocol document

Typed stubs for plugin authors in any language, without an SDK of our own *(decision 23)*.

**One source of truth:** a `protocol` module in `encore-plugins` with one Rust type per message in part 7:
- **Lifecycle:** `InitializeParams` and `InitializeResult`, `PluginReadiness`, `OptionsApplyParams`, `LogParams`, `CancelParams`.
- **Song sources:** `SearchParams` and `SearchResult`, `SourceResult`, `DownloadParams` and `DownloadResult`, `DownloadProgressParams`.

The host uses these types instead of untyped JSON (today only the envelope is typed, in `codec.rs`), so the host and the published document can't disagree. They derive `serde` and `schemars::JsonSchema`, with part 7's camelCase names and optional fields.

**The document:** `cargo run --bin export_plugin_protocol` writes `sdk/plugin-protocol.openrpc.json`. [OpenRPC](https://open-rpc.org) is the standard description format for JSON-RPC APIs:
- each method with its params and result, and whether the plugin or the host answers it;
- notifications as methods without a result;
- every type under `components.schemas`, as plain JSON Schema;
- `info.version` is the `api` version.

OpenRPC's own tools show it as browsable documentation, and the schemas feed any JSON Schema generator.

**What a plugin author does, in any language:**
1. **Generate types** from the document's schemas with a stock generator, for example [quicktype](https://quicktype.io) (Python, TypeScript, Go, Rust, C#, Swift, Kotlin and more, from one tool), or the language's usual one (Python's `datamodel-code-generator`, TypeScript's `json-schema-to-typescript`).
2. **Handle messages** with a stock JSON-RPC library that doesn't care about transport, such as `jsonrpcserver` for Python or `json-rpc-2.0` for Node. Feed it one line of stdin at a time and write each answer as one line to stdout (doc-31's framing). That loop is about ten lines in any language.

Not part of this project: SDKs, base classes or generated code for any particular language. The echo plugin and the fake source are Rust and use the `protocol` types directly.

**Staying in step:**
- `pnpm verify` regenerates the document and fails if it changed, as it does for `bindings.ts` today.
- Changing a message means changing the Rust type, regenerating and committing both.
- A change that breaks old plugins raises `api` (doc-31).

## Approval

Approved 2026-11-16 with these workbench ideas as the reference:

- **Library:** idea *Get songs next to Settings* (`/?workbench=library&idea=get-songs-entry`), pin `l-get-songs-entry`. Menu (M) or a click on the pill opens Get Songs in the same frame; LB or B comes back to the shelf it left, and Menu there opens Settings.
- **Settings › Plugins:** idea *Readiness (doc-33)* (`/?workbench=plugins&idea=readiness`), pins `pl-ready-list`, `pl-ready-progress`, `pl-ready-options` and `pl-ready-retry`. It builds the Settings frame from Encore's parts and forks the plugin list and page, because the real View has no place for readiness yet; subtask 3 adds it to `PluginsSection` and `PluginPageView`.
- **Get Songs:** idea *Store* with the "Previewing" chip (it shows once a song with a sample keeps focus; the knob *Sample playing* holds it for a frame), and pins for Discover, the sample, two sources, See all, search, nothing found, Versions, downloads running, Downloads and no source ready.

On promotion (subtasks 3 and 9) the chosen ideas become the real Views and the other ideas and their pins go, as doc-4 "From prototype to app" says.

## Follow-ups (created when this spec is approved)

An epic under bd-p3, **Get Songs**, with these subtasks, each briefed per doc-4 "Ready for agent":

1. **Plugin protocol types and document** (data): the `protocol` module (part 8) with every message in part 7, the host moved onto it, `export_plugin_protocol` writing the OpenRPC document, its freshness check in `pnpm verify`, and `AGENTS.md` §2 and §4 for both.
2. **Plugin readiness and setup** (data, after 1): readiness in `initialize` and `readiness/changed`, `PluginInfo.readiness`, `$/cancel`, `tools.ffmpeg`, `[setup.<key>]` with its hash under trust, and the echo plugin and tests for each.
3. **Readiness in Settings › Plugins** (ui, after 2): the row and page from the approved idea.
4. **`SongWriter`** (data): header-only edits of a song's txt, in `encore-core` (bd-p3.6 was retired before it was built).
5. **Song sources** (data, after 2): the `[source]` table, `search` fan-out to ready sources, shelf merging, versions, in-library matching, the cover cache and its screen colour, the sample fetch, and a fake source plugin next to echo.
6. **Download manager** (data, after 4 and 5): the queue, staging, Checking, adding to the library, `song_sources` provenance (a store migration), cancel and retry.
7. **Store commands and events** (data, after 5 and 6): part 4's commands and events, bindings, and the harness (`fake_sources`, `app_state` reporting sources and jobs).
8. **Get Songs components** (ui): `StoreShelf`, `StoreTile`, `StoreCard`, `JobRow` and `Stars` into Encore, from the prototype.
9. **Get Songs screen** (ui, after 7 and 8): `GetSongsView` promoted from the prototype, its container, the route, the Library's *Get songs* pill on Menu, toasts, and its capture steps.

The USDB plugin's tickets go into `usdb-plugin`'s own beads once this spec is approved, built against parts 2 and 7 and the OpenRPC document (subtask 1).

## Open questions

None. Decision 11 is provisional and decision 20 is proposed; both are the product owner's to confirm on approval.

## Changes to other documents

Applied on approval, 2026-11-16, except `AGENTS.md`, which subtask 1 changes together with the folder and command it describes.

- **doc-30 Plugin Contract Spec:** fully superseded; the banner points here.
- **doc-31 Plugin Host:** readiness in the `initialize` answer, `readiness/changed`, `$/cancel`, `tools.ffmpeg` in `initialize`, `[setup.<key>]` with run's key rules, and the setup command's hash under Trust (part 1, part 7).
- **doc-32 Settings › Plugins:** shows readiness on the row and page (part 1). *Turned on* stays usable after "Setup failed" and "Stopped working" (decision 25, 2026-11-16).
- **doc-31 Plugin Host, 2026-11-16:** "Logs" (decision 24); a song source starts when it's turned on (decision 25).
- **doc-11 Song File Format:** downloaded songs arrive as song folders written by the plugin; the app only edits header lines when Checking drops a file (decision 17).
- **UX Concept** §5.6 and §8: shelves are the app's; sources are one interface (search and download) with optional fields; downloads arrive as song folders; no source status in Get Songs; Downloads is a tab; samples play as previews.
- **Roadmap**, "Downloads" row: points to this spec.
- **AGENTS.md** §4 repository map: `sdk/` (the plugin protocol's OpenRPC document); §2 commands: `export_plugin_protocol` and its check in `pnpm verify` (with subtask 1).
- **Library** (doc-24) and **Shell** (doc-8): the *Get songs* pill next to Settings, on Menu; the Settings pill loses its Menu glyph and is reached from Get Songs' Menu on a pad or keyboard.
- **Input Map** (doc-3) rule 3: Menu means Get songs on the Library and Settings on Get Songs.
