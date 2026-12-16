import assert from 'node:assert/strict';
import type { StoreSong } from '../viewTypes.ts';
import { sameArtist, similarFilter, similarSongs } from './artists.ts';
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
assert.ok(sameArtist(duet.artist, alternate.artist));
assert.ok(!sameArtist('Queen', 'Queens of the Stone Age'));
assert.equal(similarFilter(duet, [{ ...alternate, genre: ' Rock, Pop' }])?.genre, 'Rock');
assert.equal(similarFilter(duet, [])?.decade, '1990s');
assert.equal(similarFilter({ ...duet, year: undefined }, []), undefined);

assert.deepEqual(similarSongs(duet, [alternate, owned, { ...owned, artist: 'Other', year: 1994 }])?.songs, [
  { ...owned, artist: 'Other', year: 1994 },
]);
