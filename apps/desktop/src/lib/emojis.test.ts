import assert from 'node:assert/strict';
import {
  EMOJIS,
  EMOJI_CATEGORIES,
  categoryOf,
  emojiOf,
  emojisIn,
  roundEmojis,
  searchEmojis,
  takenEmojis,
} from './emojis.ts';

/** Runs one check now; the unit runner fails this file when one throws. */
function test(name: string, run: () => void): void {
  try {
    run();
  } catch (error) {
    console.error(`failed: ${name}`);
    throw error;
  }
}

test('the list has no emoji twice, and each has words to find it by', () => {
  const seen = new Set<string>();
  for (const [emoji, words] of EMOJIS) {
    assert.ok(!seen.has(emoji), `${emoji} twice`);
    seen.add(emoji);
    assert.ok(words.trim().length > 0);
    assert.deepEqual(emojisIn(emoji), [emoji], `${emoji} reads as one emoji`);
  }
});

test('every category has emojis and a name of its own, and an emoji is found in its category', () => {
  const names = EMOJI_CATEGORIES.map((c) => c.name);
  assert.equal(new Set(names).size, names.length);
  for (const c of EMOJI_CATEGORIES) assert.ok(c.emojis.length > 0, `${c.name} is empty`);
  assert.equal(categoryOf('🐸'), names.indexOf('Animals'));
  assert.equal(categoryOf('🍕'), names.indexOf('Food'));
  assert.equal(categoryOf('🦦'), -1);
  assert.equal(categoryOf(undefined), -1);
});

test('emojis are read out of typed text, each once, flags and families whole', () => {
  assert.deepEqual(emojisIn('hi 🦄 and 🦄 🇩🇪 👨‍👩‍👧'), ['🦄', '🇩🇪', '👨‍👩‍👧']);
  assert.deepEqual(emojisIn('frog'), []);
});

test('search finds emojis by the start of their words', () => {
  assert.equal(searchEmojis('').length, EMOJIS.length);
  assert.deepEqual(searchEmojis('frog'), ['🐸']);
  assert.ok(searchEmojis('FRO').includes('🐸'));
  assert.ok(searchEmojis('heart').includes('💚'));
  assert.deepEqual(searchEmojis('heart green'), ['💚']);
  assert.deepEqual(searchEmojis('zzzz'), []);
});

test('an emoji typed into the search comes first, even one not on the list', () => {
  assert.deepEqual(searchEmojis('🦦'), ['🦦']);
  assert.deepEqual(searchEmojis('🐸 frog'), ['🐸']);
  assert.equal(searchEmojis('🦦 frog')[0], '🦦');
});

test("a name's emoji is found whatever the case", () => {
  const byName = { Ana: '🐸' };
  assert.equal(emojiOf(byName, 'Ana'), '🐸');
  assert.equal(emojiOf(byName, 'ana'), '🐸');
  assert.equal(emojiOf(byName, 'Ben'), undefined);
  assert.equal(emojiOf(byName, null), undefined);
});

test('in a round an emoji goes to the first singer who has it', () => {
  const byName = { Ana: '🐸', Anna: '🐸', Ben: '🦊' };
  const singers = [
    { mic: 3, name: 'Ana' },
    { mic: 1, name: 'Anna' },
    { mic: 2, name: 'Ben' },
    { mic: 4, name: null },
  ];
  assert.deepEqual(roundEmojis(singers, byName), { 3: '🐸', 2: '🦊' });
});

test("the picker can't give a singer an emoji another singer in the round has", () => {
  const byName = { Ana: '🐸', Ben: '🦊' };
  const singers = [
    { mic: 1, name: 'Ana' },
    { mic: 2, name: 'Ben' },
    { mic: 3, name: null },
  ];
  assert.deepEqual(takenEmojis(singers, byName, 'ana'), { '🦊': 'Ben' });
  assert.deepEqual(takenEmojis(singers, byName, 'Cleo'), { '🐸': 'Ana', '🦊': 'Ben' });
});
