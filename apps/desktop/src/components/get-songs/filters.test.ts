import assert from 'node:assert/strict';
import type { StoreSong } from '../viewTypes.ts';
import { clearFilters, matches, filterChoices, sourceFilters } from './filters.ts';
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
const owned = { ...duet, key: 'first:3', title: 'Another', duet: false, inLibrary: 'local', year: 2000 };
assert.deepEqual(filterChoices([duet, owned]).decade, ['2000s', '1990s']);
const filters = { ...clearFilters, language: 'German', decade: '1990s', missing: true, duet: true };
assert.ok(matches(duet, filters));
assert.ok(!matches({ ...duet, year: 2000 }, filters));
assert.ok(!matches({ ...duet, inLibrary: 'local' }, filters));
assert.ok(!matches({ ...duet, languages: undefined }, filters));
const combined = { ...filters, genre: 'Pop' };
assert.ok(matches({ ...duet, genre: 'Soundtrack, Pop' }, combined));
assert.ok(!matches({ ...duet, genre: 'Pop Rock' }, combined));
assert.deepEqual(
  filterChoices([
    { ...duet, genre: 'Soundtrack, Pop' },
    { ...owned, genre: 'Pop' },
  ]).genre,
  ['Pop', 'Soundtrack']
);
assert.deepEqual(sourceFilters(combined), { language: 'German', genre: 'Pop', decade: 1990 });
assert.equal(sourceFilters(clearFilters), undefined);
