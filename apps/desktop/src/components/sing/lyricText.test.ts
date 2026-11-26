import assert from 'node:assert';
import { displayLine, displaySyllable } from './lyricText.ts';

// Held notes show no tilde; a tilde with a sound ends the word it continues.
assert.strictEqual(displaySyllable('~'), '');
assert.strictEqual(displaySyllable('~ve '), 've ');
assert.strictEqual(displayLine(['lo', '~ve ', 'you']).join(''), 'love you');

// A song file that forgets the space after the held "Lum": a capital after the held run starts a
// new word.
assert.strictEqual(displayLine(['da', 'ba ', 'Lum', '~', '~', '~', 'Po', '~ ']).join(''), 'daba Lum Po ');
// One entry per note, so the wipe still lines up with the notes.
assert.strictEqual(displayLine(['Lum', '~', 'Po']).length, 3);
// "I" after a held word that ended in a space keeps its single space.
assert.strictEqual(displayLine(['so ', '~ ', 'I ']).join(''), 'so  I ');
// A lower-case syllable after a hold continues the word.
assert.strictEqual(displayLine(['ti', '~', 'red ']).join(''), 'tired ');
