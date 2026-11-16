/*
 * The data Get Songs draws (exploration, 2026-11-15). No Rust types exist yet: these follow the source protocol
 * sketched in doc-30 ("Search and browse", "Details", "Download manager") on top of the plugin host (doc-31). When the
 * Song Source spec is written, the View's props come from ipc/bindings.ts like every other screen's.
 */

/**
 * The optional fields a result can carry. Nothing is declared in advance: a result carries what its source knows
 * (doc-33 decision 7). The scenarios use this list to build sources that know more or less. USDB's list view gives
 * everything here but `duet`, `durationMs` and `hasVideo`.
 */
export type ResultField =
  | 'cover'
  | 'genre'
  | 'year'
  | 'edition'
  | 'goldenNotes'
  | 'languages'
  | 'creator'
  | 'rating'
  | 'views'
  | 'preview'
  | 'duet'
  | 'durationMs'
  | 'hasVideo';

/**
 * Whether a plugin can serve now, in one generic shape instead of named states (product owner, 2026-11-16): the
 * plugin reports it in its `initialize` answer and with `readiness/changed`; for a `[setup]` step (uv, npm) that runs
 * before the plugin's own code can, the host reports it in the same shape. The host's own lifecycle states (off,
 * unavailable, error, ready, running: doc-31) stay as they are.
 *
 * Only Settings › Plugins shows it (message, a bar for `progress`, a button for `action`). Get Songs shows nothing:
 * a source that isn't ready is left out of the shelves and search, and nothing is announced when it becomes ready
 * (product owner, 2026-11-16).
 */
export interface PluginReadiness {
  ready: boolean;
  /** Shown as is: "Getting the song list", "Wrong username or password". */
  message?: string;
  /** 0–1 when the plugin knows how far it is. */
  progress?: number;
  /** What the person can do about it: open the plugin's options, or try again. None: it sorts itself out. */
  action?: 'options' | 'retry';
}

/**
 * A song source: one plugin with the `[source]` table. The host adds `off` and `unavailable`; those never show here.
 *
 * Every source has the same interface (`search`, `browse`, `download`); how it answers is its own business and opaque
 * to the host (product owner, 2026-11-16). USDB, for example, keeps its whole song list (about 50,000 songs) in its
 * own SQLite in its `dataDir`, fetched once and then kept up to date, and searches and sorts that copy itself, fuzzy
 * and across artist and title, which USDB's own search can't do.
 */
export interface StoreSource {
  id: string;
  name: string;
  /** What the plugin last said about itself (`initialize`, then `readiness/changed`). */
  readiness: PluginReadiness;
  /** The sorts its `search` takes, from the manifest; they decide which shelves it fills. None: text search only. */
  sorts: BrowseSort[];
}

/**
 * One song a source offers (doc-30 `Result`, with the host's `inLibrary` and cached cover). Only `id`, `title` and
 * `artist` are required: everything else is left out when the source doesn't know it, and the screen draws without it.
 */
export interface StoreResult {
  id: string;
  sourceId: string;
  title: string;
  artist: string;
  /** The host-cached cover, a URL the webview can show. */
  cover?: string | null;
  /** The cover's screen colour, as the library computes it; a neutral tile colour without a cover. */
  color: string;
  genre?: string;
  year?: number;
  /** The release it was charted from: "SingStar Pop [US]". */
  edition?: string;
  goldenNotes?: boolean;
  /** Display names, already localised by the host. */
  languages?: string[];
  /** Who made the chart. */
  creator?: string;
  /** 0–1; the card shows five stars. */
  rating?: number;
  views?: number;
  /** A short audio sample the host fetches and plays (USDB's "Sample"). */
  preview?: boolean;
  duet?: boolean;
  durationMs?: number;
  hasVideo?: boolean;
  /**
   * How many results the host grouped into this one: the same title and artist on one source (USDB lists each
   * upload as its own song). 1 when missing.
   */
  versions?: number;
  /** Already in the library (the host's match by provenance or by normalised title and artist). */
  inLibrary?: boolean;
}

/** One version of a grouped result: one upload, with what its own list row said. */
export interface StoreVersion {
  id: string;
  creator?: string;
  edition?: string;
  goldenNotes?: boolean;
  rating?: number;
  views?: number;
}

/** The orders a source can list its songs in, declared in its manifest (`[source] sorts = [...]`). */
export type BrowseSort = 'newest' | 'views' | 'rating';

/**
 * A shelf on Discover. The app owns its shelves: it names them (in the app's language) and asks every source that
 * supports the shelf's sort with one `browse { sort, filters, cursor, limit }`. Each source's answer fills the same
 * shelf, merged by the host (newest by date; views and rating can't be compared across sources, so those interleave).
 * Personal shelves are built by the app from the library: a search per artist you sing, a filter by your languages.
 */
export interface StoreShelf {
  id: string;
  /** The app's own name: "New songs", "Popular", "From artists you sing". */
  name: string;
  /** Why a personal shelf is here: "You sang ABBA, Queen and Adele". */
  why?: string;
  /** What the app asked the sources: shown nowhere, it documents the shelf. */
  query: { sort: BrowseSort; language?: string; artists?: string[] };
  /** The sources whose answers are on the shelf. */
  from: string[];
  /** The shelf's size, when the sources say (USDB's page count gives it). */
  total?: number;
  results: StoreResult[];
}

/** A download job, owned by Rust (doc-30 "Steps of a job"). */
export interface StoreJob {
  resultId: string;
  /** Waiting for a free slot, running a plugin or host step, finished, failed or cancelled. */
  state: 'waiting' | 'running' | 'done' | 'failed';
  /** The step's human name: "Notes", "Audio", "Video", "Checking", "Adding to library". */
  step: string;
  /** 0–1 within the step, when known. */
  fraction?: number;
  /** Failure reason, shown with the step. */
  message?: string;
  /** Warnings on a finished job: "Added without video". */
  warnings?: string[];
}

/** Where the screen opens: Discover, one category's full list, search with a query, or Downloads. */
export type StoreStart =
  | { view: 'discover' }
  | { view: 'category'; shelfId: string }
  | { view: 'search'; query: string }
  | { view: 'downloads' };

/** A Get Songs scenario: the sources, what they offer, the running jobs and where the screen opens. */
export interface GetSongsScenarioProps {
  sources: StoreSource[];
  shelves: StoreShelf[];
  /** Everything search can find, across sources. */
  catalog: StoreResult[];
  /** Versions by result id; a result without an entry has one version. */
  versions: Record<string, StoreVersion[]>;
  jobs: StoreJob[];
  start: StoreStart;
  /** Opens with this result's versions list showing (a pinned frame). */
  openVersions?: string;
  /** The first page of every shelf is still on its way. */
  loading?: boolean;
  /** Result ids whose download fails at a step, for the failure path: resultId → [step, message]. */
  failures?: Record<string, [string, string]>;
  /** Plays mock sample (Previewing chip on card). */
  samplePlaying?: boolean;
}
