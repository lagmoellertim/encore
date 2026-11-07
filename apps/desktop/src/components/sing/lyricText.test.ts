import assert from 'node:assert';
import { displayLine, displaySyllable } from './lyricText.ts';

// Held notes show no tilde; a tilde with a sound ends the word it continues.
assert.strictEqual(displaySyllable('~'), '');
assert.strictEqual(displaySyllable('~ve '), 've ');
assert.strictEqual(displayLine(['lo', '~ve ', 'you']).join(''), 'love you');

// The file for "Schon okay" forgets the space after the held "Gier": a capital after the held
// run starts a new word.
assert.strictEqual(
  displayLine(['mei', 'ne ', 'Gier', '~', '~', '~', 'Ey', '~ ']).join(''),
  'meine Gier Ey '
);
// One entry per note, so the wipe still lines up with the notes.
assert.strictEqual(displayLine(['Gier', '~', 'Ey']).length, 3);
// "I" after a held word that ended in a space keeps its single space.
assert.strictEqual(displayLine(['so ', '~ ', 'I ']).join(''), 'so  I ');
// A lower-case syllable after a hold continues the word.
assert.strictEqual(displayLine(['ti', '~', 'red ']).join(''), 'tired ');

console.log('lyricText tests passed');
