import assert from 'node:assert/strict';
import type { StoreSong } from '../viewTypes.ts';
import { discoveryShelves, rankedDecade } from './collections.ts';
const duet: StoreSong = {
  key: 'first:1',
  sourceId: 'first',
  sourceName: 'First',
  title: 'Together',
  artist: 'The Band',
  color: '#333333',
  cover: null,
  hasPreview: false,
  duet: true,
  year: 1999,
  languages: ['English', 'German'],
  versions: [{ resultId: '1' }],
  inLibrary: null,
};
const alternate = {
  ...duet,
  key: 'another:2',
  artist: 'THE   BAND',
  sourceId: 'another',
  hasPreview: true,
  versions: [{ resultId: '2' }],
};
const owned = { ...duet, key: 'first:3', title: 'Another', duet: false, inLibrary: 'local', year: 2000 };
const shelves = discoveryShelves(
  [
    { sort: 'views', songs: [owned, duet], loading: false, more: true },
    { sort: 'rating', songs: [alternate], loading: false, more: false },
  ],
  [' the band '],
  ['missing', owned.key, alternate.key]
);

// The mixed rows keep the playable version's source and ID together. Owned tracks
// remain accessible in the source row but do not appear in artist recommendations.
assert.ok(!shelves.some((s) => s.id === 'duets'));
assert.deepEqual(shelves.find((s) => s.id === 'familiar')?.songs, [alternate]);
assert.deepEqual(shelves.find((s) => s.id === 'viewed')?.songs, [owned, alternate]);
assert.deepEqual(shelves[0].songs, [duet, owned]);
assert.equal(shelves[0].more, true);
const eighties = [1980, 1985, 1989, 1990, 1986].map((year) => ({
  ...duet,
  year,
  key: String(year),
  title: String(year),
}));
function decadePage(count: number, more: boolean) {
  return discoveryShelves([{ sort: 'views', songs: eighties.slice(0, count), more, loading: false }], [], []).find(
    (s) => s.id === 'decade-1980s'
  );
}
assert.equal(decadePage(4, true)?.sort, 'views');
assert.equal(decadePage(4, true)?.more, true);
assert.deepEqual(
  decadePage(5, false)?.songs.map((s) => s.year),
  [1980, 1985, 1989, 1986]
);
assert.equal(decadePage(5, false)?.more, false);

const mixed = discoveryShelves(
  [
    { sort: 'views', songs: [{ ...eighties[0], views: 100 }, eighties[3]], more: true, loading: false },
    { sort: 'newest', songs: [eighties[1], { ...eighties[2], views: 0 }], more: false, loading: false },
    { sort: 'rating', songs: [{ ...eighties[4], views: 500 }], more: false, loading: false },
  ],
  [],
  []
);
assert.deepEqual(
  mixed.find((s) => s.id === 'decade-1980s')?.songs.map((s) => s.year),
  [1986, 1980, 1989, 1985]
);

const decadeSongs = mixed.find((s) => s.id === 'decade-1980s')!.songs;
const popular = mixed.find((s) => s.sort === 'views' && !s.id)!;
assert.deepEqual(
  rankedDecade(decadeSongs, popular).map((s) => s.views),
  [500, 100]
);
const later = { ...popular, songs: [...popular.songs, { ...owned, views: 0 }] };
assert.deepEqual(
  rankedDecade(decadeSongs, later).map((s) => s.views),
  [500, 100, 0]
);
assert.deepEqual(rankedDecade(decadeSongs, { ...later, more: false }), decadeSongs);
assert.deepEqual(rankedDecade(decadeSongs, undefined), decadeSongs);

// Sparse 2020s: only one track in the first 120 popular results. Continue
// past empty pages without mixing the other decades into the visible grid.
const recent = Array.from({ length: 7 }, (_, i) => ({
  ...duet,
  year: 2020 + i,
  key: `recent:${i}`,
  title: `Recent ${i}`,
  views: 4000 - i * 300,
}));
const firstPage = { ...popular, songs: [recent[0], { ...owned, views: 3900 }] };
const preview = [...recent.slice(0, 1), { ...recent[1], views: 10 }, { ...recent[2], views: 5 }];
const extra = { ...firstPage, songs: recent.slice(1) };
assert.deepEqual(rankedDecade(preview, firstPage, extra), recent);
