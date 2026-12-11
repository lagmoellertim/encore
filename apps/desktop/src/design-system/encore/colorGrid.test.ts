import assert from 'node:assert';
import { moveColorGrid } from './colorGrid.ts';

// 12 colors, 6 to a row: 0–5 on top, 6–11 below.
const none = () => false;

// One step in each direction.
assert.strictEqual(moveColorGrid(7, 'left', 12, none, 6), 6);
assert.strictEqual(moveColorGrid(7, 'right', 12, none, 6), 8);
assert.strictEqual(moveColorGrid(7, 'up', 12, none, 6), 1);
assert.strictEqual(moveColorGrid(1, 'down', 12, none, 6), 7);

// Edges stop; nothing wraps.
assert.strictEqual(moveColorGrid(0, 'left', 12, none, 6), 0);
assert.strictEqual(moveColorGrid(5, 'right', 12, none, 6), 5);
assert.strictEqual(moveColorGrid(6, 'left', 12, none, 6), 6);
assert.strictEqual(moveColorGrid(3, 'up', 12, none, 6), 3);
assert.strictEqual(moveColorGrid(9, 'down', 12, none, 6), 9);

// Taken colors are skipped in the direction of the step.
const taken = (set: number[]) => (i: number) => set.includes(i);
assert.strictEqual(moveColorGrid(0, 'right', 12, taken([1, 2]), 6), 3);
assert.strictEqual(moveColorGrid(9, 'up', 12, taken([3]), 6), 9); // the only cell above is taken: stay
assert.strictEqual(moveColorGrid(11, 'left', 12, taken([6, 7, 8, 9, 10]), 6), 11); // all to the left taken: stay

// Every other color taken: the cursor can't move.
const allButFour = (i: number) => i !== 4;
for (const d of ['left', 'right', 'up', 'down'] as const) assert.strictEqual(moveColorGrid(4, d, 12, allButFour, 6), 4);

// A grid whose last row isn't full: cells past the count don't exist.
assert.strictEqual(moveColorGrid(4, 'down', 8, none, 6), 4);
assert.strictEqual(moveColorGrid(1, 'down', 8, none, 6), 7);
