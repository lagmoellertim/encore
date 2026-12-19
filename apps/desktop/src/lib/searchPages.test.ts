import assert from 'node:assert/strict';
import { mergeSearchPages } from './searchPages.ts';

const exact: [number, number] = [0, 0];
const title: [number, number] = [3, 0];
const first = [
  { key: 'queen:one', searchRank: exact, views: 2226 },
  { key: 'abba:dancing queen', searchRank: title, views: 5000 },
  { key: 'alias', searchRank: null, views: 9000 },
];
const next = [
  { key: 'queen:innuendo', searchRank: exact, views: 2493 },
  { key: 'queen:one', searchRank: exact, views: 2226 },
];
assert.deepEqual(
  mergeSearchPages(first, next).map((s) => s.key),
  ['queen:innuendo', 'queen:one', 'abba:dancing queen', 'alias']
);
