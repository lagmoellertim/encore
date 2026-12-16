import assert from 'node:assert/strict';
import { shelfColumn } from './storeScroll.ts';

// The same screen position lands on different songs in independently scrolled rows.
assert.equal(shelfColumn(550, 50, 150, 30), 5);
assert.equal(shelfColumn(550, -750, -650, 30), 13);
assert.equal(shelfColumn(550, 50, 150, 2), 2);
assert.equal(shelfColumn(274.5, 25, 75, 30), 5);
