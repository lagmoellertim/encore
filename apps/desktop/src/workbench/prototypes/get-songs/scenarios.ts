import { SONG_SPECS } from '../../scenarios/songList';
import { coverAt, screenColorAt } from '../../scenarios/covers';
import type { Scenario } from '../../registry';
import type { BrowseSort, GetSongsScenarioProps, ResultField, StoreJob, StoreResult, StoreShelf, StoreSource, StoreVersion } from './types';

/*
 * Mock sources for Get Songs. The songs are the workbench's 40 base songs with their real covers (scenarios/covers.ts).
 * Deterministic: the same scenario gives the same store on every load, so pinned frames stay stable.
 *
 * - USDB gives what its list view shows (checked 2026-11-15): sample, cover, artist, title, genre, year, edition,
 *   golden notes, language, creator, rating, views. Genre and edition are often empty. No duet, length or video:
 *   those are only known from the notes file, after the download.
 * - "Community Charts" is made up: a source whose list gives title, artist and year only, no cover.
 * - Shelves are the app's own (types.ts StoreShelf): one fixed shelf per sort, New songs, Popular and Top rated, fed by
 *   every source that supports that sort. Nothing personal or configurable for now (product owner, 2026-11-16).
 * - "Every field" shows the card when a source knows everything, the best case.
 */

const USDB_FIELDS: ResultField[] = ['cover', 'genre', 'year', 'edition', 'goldenNotes', 'languages', 'creator', 'rating', 'views', 'preview'];
const SPARSE_FIELDS: ResultField[] = ['year'];
const ALL_FIELDS: ResultField[] = [...USDB_FIELDS, 'duet', 'durationMs', 'hasVideo'];

const ALL_SORTS: BrowseSort[] = ['newest', 'views', 'rating'];
const USDB: StoreSource = { id: 'usdb', name: 'USDB', readiness: { ready: true }, sorts: ALL_SORTS };
/** Lists newest first and nothing else, so it shows on New songs only. */
const SPARSE: StoreSource = { id: 'charts', name: 'Community Charts', readiness: { ready: true }, sorts: ['newest'] };

const CREATORS = ['SsX', 'Canni', 'Ceptic', 'mrsnow', 'karaokekim', 'notesbynina'];
const EDITIONS = ['SingStar Pop [US]', 'SingStar Party', 'SingStar Rocks!', 'SingStar Legends', 'SingStar 80s'];
const NEUTRAL = '#3a3430';

function durationMs(text: string): number {
  const [m, s] = text.split(':').map(Number);
  return (m * 60 + s) * 1000;
}

/** Song `i` of the base list, with only the fields `fields` names. */
function result(i: number, sourceId: string, fields: ResultField[]): StoreResult {
  const s = SONG_SPECS[i % SONG_SPECS.length];
  const has = (f: ResultField) => fields.includes(f);
  const versions = sourceId === 'usdb' ? (i % 7 === 0 ? 3 : i % 4 === 0 ? 2 : 1) : 1;
  return {
    id: `${sourceId}-${i}`,
    sourceId,
    title: s.title,
    artist: s.artist,
    cover: has('cover') ? coverAt(i) : null,
    color: has('cover') ? screenColorAt(i) : NEUTRAL,
    // A third of USDB's rows have no genre, and most have no edition, as on the site.
    genre: has('genre') && i % 3 !== 1 ? s.genre : undefined,
    year: has('year') ? s.year : undefined,
    edition: has('edition') && i % 3 === 0 ? EDITIONS[i % EDITIONS.length] : undefined,
    goldenNotes: has('goldenNotes') ? i % 6 !== 4 : undefined,
    languages: has('languages') ? ['English'] : undefined,
    creator: has('creator') ? CREATORS[i % CREATORS.length] : undefined,
    rating: has('rating') ? 0.4 + ((i * 37) % 60) / 100 : undefined,
    views: has('views') ? 600 + ((i * 2731) % 9400) : undefined,
    preview: has('preview') || undefined,
    duet: has('duet') ? !!s.duet : undefined,
    durationMs: has('durationMs') ? durationMs(s.duration) : undefined,
    hasVideo: has('hasVideo') ? !!s.video : undefined,
    versions,
    // A fifth of the store is in the mock library already.
    inLibrary: i % 5 === 0,
  };
}

const usdb = (ids: number[], fields = USDB_FIELDS) => ids.map((i) => result(i, 'usdb', fields));
const sparse = (ids: number[]) => ids.map((i) => result(i, 'charts', SPARSE_FIELDS));

/** One result from each list in turn: how the host merges answers it can't order against each other. */
function interleave(...lists: StoreResult[][]): StoreResult[] {
  const out: StoreResult[] = [];
  for (let k = 0; k < Math.max(...lists.map((l) => l.length)); k++) for (const l of lists) if (l[k]) out.push(l[k]);
  return out;
}

const SPARSE_NEW = sparse([37, 9, 23, 15, 2, 32, 26, 1]);

/**
 * The app's shelves, the same for every set of sources: one per sort. `withSparse` mixes Community Charts into New songs.
 */
function shelvesFor(fields: ResultField[], opts: { withSparse?: boolean } = {}): StoreShelf[] {
  const usdbNew = usdb([33, 6, 19, 27, 12, 38, 2, 24, 9, 31, 16, 4], fields);
  return [
    {
      id: 'new',
      name: 'New songs',
      query: { sort: 'newest' },
      from: opts.withSparse ? ['usdb', 'charts'] : ['usdb'],
      results: opts.withSparse ? interleave(usdbNew, SPARSE_NEW) : usdbNew,
    },
    { id: 'popular', name: 'Popular', query: { sort: 'views' }, from: ['usdb'], total: 48210, results: usdb([0, 14, 1, 24, 8, 20, 36, 11, 29, 5, 17, 39], fields) },
    { id: 'rated', name: 'Top rated', query: { sort: 'rating' }, from: ['usdb'], total: 48210, results: usdb([22, 3, 25, 13, 30, 7, 18, 34, 26, 10, 21, 37], fields) },
  ];
}
const USDB_SHELVES = shelvesFor(USDB_FIELDS);

const ALL = SONG_SPECS.map((_, i) => result(i, 'usdb', USDB_FIELDS));

/** The uploads behind a grouped result: each its own USDB row with its own creator, rating and views. */
function versionsOf(results: StoreResult[]): Record<string, StoreVersion[]> {
  const out: Record<string, StoreVersion[]> = {};
  for (const r of results) {
    if ((r.versions ?? 1) < 2) continue;
    const n = Number(r.id.split('-').pop());
    out[r.id] = Array.from({ length: r.versions ?? 1 }, (_, v) => ({
      id: `${r.id}-v${v + 1}`,
      creator: CREATORS[(n + v * 2) % CREATORS.length],
      edition: v === 1 ? EDITIONS[(n + 1) % EDITIONS.length] : r.edition,
      goldenNotes: v !== 2,
      rating: Math.max(0.2, (r.rating ?? 0.7) - v * 0.18),
      views: Math.max(90, Math.round((r.views ?? 1000) / (v * 3 + 1))),
    }));
  }
  return out;
}

const VERSIONS = versionsOf(ALL);

function scenario(extra: Partial<GetSongsScenarioProps> = {}): GetSongsScenarioProps {
  return {
    sources: [USDB],
    shelves: USDB_SHELVES,
    catalog: ALL,
    versions: VERSIONS,
    jobs: [],
    start: { view: 'discover' },
    failures: { 'usdb-31': ['Audio', 'No audio found for this song'] },
    ...extra,
  };
}

/** A queue in every state: three running, two waiting, one failed, one finished. */
const BUSY: StoreJob[] = [
  { resultId: 'usdb-6', state: 'running', step: 'Audio', fraction: 0.62 },
  { resultId: 'usdb-19', state: 'running', step: 'Video', fraction: 0.18 },
  { resultId: 'usdb-27', state: 'running', step: 'Notes', fraction: 0.4 },
  { resultId: 'usdb-12', state: 'waiting', step: 'Waiting' },
  { resultId: 'usdb-38', state: 'waiting', step: 'Waiting' },
  { resultId: 'usdb-2', state: 'failed', step: 'Audio', message: 'No audio found for this song' },
  { resultId: 'usdb-24', state: 'done', step: 'Added', warnings: ['Added without video'] },
];

const RICH = shelvesFor(ALL_FIELDS);

export const GET_SONGS_SCENARIOS: Scenario<GetSongsScenarioProps>[] = [
  { id: 'usdb', label: 'USDB, signed in', props: scenario() },
  { id: 'preview', label: 'Discover, sample playing', props: scenario({ samplePlaying: true }) },
  { id: 'downloading', label: 'Downloads running', props: scenario({ jobs: BUSY }) },
  // The focused song (the first of the first shelf) is getting: its card reads Cancel, with the step beside it (doc-33 decision 26)
  { id: 'downloading-card', label: 'Discover, the focused song getting', props: scenario({ jobs: [{ resultId: USDB_SHELVES[0].results[0].id, state: 'running', step: 'Audio', fraction: 0.4 }] }) },
  { id: 'downloads', label: 'Downloads view', props: scenario({ jobs: BUSY, start: { view: 'downloads' } }) },
  { id: 'search', label: 'Search: "queen"', props: scenario({ start: { view: 'search', query: 'queen' } }) },
  { id: 'search-none', label: 'Search: nothing found', props: scenario({ start: { view: 'search', query: 'zzyzx' } }) },
  { id: 'versions', label: 'Versions of Dancing Queen', props: scenario({ openVersions: 'usdb-0' }) },
  { id: 'category', label: 'See all: New songs', props: scenario({ start: { view: 'category', shelfId: 'new' } }) },
  {
    id: 'two-sources',
    label: 'Two sources, one sparse',
    props: scenario({
      sources: [USDB, SPARSE],
      shelves: shelvesFor(USDB_FIELDS, { withSparse: true }),
      catalog: [...ALL, ...SPARSE_NEW],
    }),
  },
  {
    id: 'sparse',
    label: 'Sparse source only',
    // A source with only `newest`: New songs alone.
    props: scenario({
      sources: [SPARSE],
      shelves: [{ id: 'new', name: 'New songs', query: { sort: 'newest' }, from: ['charts'], results: SPARSE_NEW }],
      catalog: SPARSE_NEW,
      versions: {},
      failures: {},
    }),
  },
  {
    id: 'every-field',
    label: 'A source with every field',
    props: scenario({
      shelves: RICH,
      catalog: SONG_SPECS.map((_, i) => result(i, 'usdb', ALL_FIELDS)),
    }),
  },
  {
    id: 'one-offline',
    label: 'Second source not ready',
    props: scenario({
      // Get Songs shows nothing about it: Community Charts is simply left out until it answers again.
      sources: [USDB, { ...SPARSE, readiness: { ready: false, message: "Community Charts didn't answer", action: 'retry' } }],
      shelves: shelvesFor(USDB_FIELDS, { withSparse: true }),
      catalog: [...ALL, ...SPARSE_NEW],
    }),
  },
  { id: 'loading', label: 'Loading', props: scenario({ loading: true }) },
  {
    id: 'preparing',
    label: 'USDB not ready: getting its song list',
    props: scenario({ sources: [{ ...USDB, readiness: { ready: false, message: 'Getting the song list', progress: 0.4 } }] }),
  },
  {
    id: 'sign-in',
    label: 'USDB not ready: wrong password',
    props: scenario({ sources: [{ ...USDB, readiness: { ready: false, message: 'Wrong username or password', action: 'options' } }] }),
  },
  { id: 'no-sources', label: 'No song sources', props: scenario({ sources: [], shelves: [], catalog: [] }) },
];
