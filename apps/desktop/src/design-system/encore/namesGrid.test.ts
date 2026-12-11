import assert from 'node:assert';
import { afterDelete, moveNames, startOfNames } from './namesGrid.ts';

// 0 New name, 1 Guest; then 10 names, 4 to a row: 2–5, 6–9, 10–11.
const n = 10;

// The actions: left and right between them; down to the names under each (New name over columns 0–1, Guest 2–3).
assert.strictEqual(moveNames(0, 'right', n), 1);
assert.strictEqual(moveNames(1, 'left', n), 0);
assert.strictEqual(moveNames(0, 'left', n), 0);
assert.strictEqual(moveNames(1, 'right', n), 1);
assert.strictEqual(moveNames(0, 'up', n), 0);
assert.strictEqual(moveNames(0, 'down', n), 2);
assert.strictEqual(moveNames(1, 'down', n), 4);
// No names: down stays; one name: Guest goes down to it.
assert.strictEqual(moveNames(1, 'down', 0), 1);
assert.strictEqual(moveNames(1, 'down', 1), 2);

// The first row goes up to the action over it.
assert.strictEqual(moveNames(2, 'up', n), 0);
assert.strictEqual(moveNames(3, 'up', n), 0);
assert.strictEqual(moveNames(4, 'up', n), 1);
assert.strictEqual(moveNames(5, 'up', n), 1);

// In the grid: one cell a step, no wrapping at the row's ends.
assert.strictEqual(moveNames(7, 'up', n), 3);
assert.strictEqual(moveNames(3, 'down', n), 7);
assert.strictEqual(moveNames(6, 'left', n), 6);
assert.strictEqual(moveNames(5, 'right', n), 5);
assert.strictEqual(moveNames(6, 'right', n), 7);

// The last row is short: down from above an empty cell lands on the last name; from the last row it stays.
assert.strictEqual(moveNames(9, 'down', n), 11);
assert.strictEqual(moveNames(6, 'down', n), 10);
assert.strictEqual(moveNames(11, 'down', n), 11);
assert.strictEqual(moveNames(11, 'right', n), 11);

// Starting place: the current singer, else the first name, else New name.
assert.strictEqual(startOfNames(['Ann', 'Bo'], 'Bo'), 3);
assert.strictEqual(startOfNames(['Ann', 'Bo'], null), 2);
assert.strictEqual(startOfNames(['Ann'], 'Zed'), 2);
assert.strictEqual(startOfNames([], null), 0);

// After a delete: the same place, the new last name, or New name when the list is empty.
assert.strictEqual(afterDelete(3, 5), 3);
assert.strictEqual(afterDelete(6, 5), 5);
assert.strictEqual(afterDelete(2, 1), 0);

// Three actions (Get Ready adds Change mic): 0 New name, 1 Guest, 2 Change mic; names from 3, 4 to a row.
assert.strictEqual(moveNames(1, 'right', n, 3), 2);
assert.strictEqual(moveNames(2, 'right', n, 3), 2);
assert.strictEqual(moveNames(0, 'down', n, 3), 3); // column 0
assert.strictEqual(moveNames(1, 'down', n, 3), 5); // column 2 (1.33 → 2)
assert.strictEqual(moveNames(2, 'down', n, 3), 6); // column 3 (2.67 → 3)
assert.strictEqual(moveNames(3, 'up', n, 3), 0);
assert.strictEqual(moveNames(4, 'up', n, 3), 0);
assert.strictEqual(moveNames(5, 'up', n, 3), 1);
assert.strictEqual(moveNames(6, 'up', n, 3), 2);
assert.strictEqual(startOfNames(['Ann'], null, 3), 3);
assert.strictEqual(afterDelete(4, 2, 3), 3);
