import assert from 'node:assert';
import { withChangedMic } from './slotMics.ts';

const slots = [
  { mic_number: 1, part_index: 0, singer: 'Anna', difficulty: 'easy' },
  { mic_number: 2, part_index: 1, singer: 'Ben', difficulty: 'hard' },
  { mic_number: 3, part_index: 0, singer: null, difficulty: 'normal' },
];

// A free mic: Anna takes mic 4; her name, part, difficulty and place stay.
assert.deepStrictEqual(withChangedMic(slots, 1, 4), [{ ...slots[0], mic_number: 4 }, slots[1], slots[2]]);

// A mic someone sings on: Anna and Ben trade mics, each keeping their own part and difficulty.
assert.deepStrictEqual(withChangedMic(slots, 1, 2), [
  { ...slots[0], mic_number: 2 },
  { ...slots[1], mic_number: 1 },
  slots[2],
]);

// The guest swaps the same way.
assert.deepStrictEqual(withChangedMic(slots, 3, 1)[0], { ...slots[0], mic_number: 3 });

// The same mic: nothing changes.
assert.strictEqual(withChangedMic(slots, 2, 2), slots);
