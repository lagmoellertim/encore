import assert from 'node:assert';
import { MARKER_HOLD_MS, MarkerHold } from './markerHold.ts';

const HOP = 10.7;
const reading = (i: number, voiced: boolean, pitch = 24) => ({
  song_ms: 1000 + i * HOP,
  is_voicing: voiced,
  display_pitch: pitch,
});

// A held note with a 3-hop dropout (32 ms): the marker keeps the last voiced reading throughout.
{
  const hold = new MarkerHold<ReturnType<typeof reading>>();
  const voiced = [0, 1, 2, 3, 4].map((i) => reading(i, true));
  hold.add(1, voiced);
  for (const i of [5, 6, 7]) {
    const r = reading(i, false, 23.6);
    hold.add(1, [r]);
    const shown = hold.shown(1, r);
    assert.strictEqual(shown, voiced[4], `hop ${i} of the dropout shows the last voiced reading`);
  }
  const back = reading(8, true, 24.1);
  hold.add(1, [back]);
  assert.strictEqual(hold.shown(1, back), back, 'a voiced reading is shown as it is');
}

// A pause longer than the hold: once past it, the marker shows the silent reading (dimmed).
{
  const hold = new MarkerHold<ReturnType<typeof reading>>();
  hold.add(1, [reading(0, true)]);
  const hops = Math.floor(MARKER_HOLD_MS / HOP);
  const last = reading(hops, false);
  assert.strictEqual(hold.shown(1, last)?.is_voicing, true, `still held after ${hops} hops`);
  const past = reading(hops + 1, false);
  assert.strictEqual(hold.shown(1, past), past, 'released after the hold');
}

// Each mic holds its own reading; a mic that never sang, or a seek back, shows the latest.
{
  const hold = new MarkerHold<ReturnType<typeof reading>>();
  hold.add(1, [reading(10, true)]);
  const other = reading(11, false);
  assert.strictEqual(hold.shown(2, other), other, 'mic 2 never voiced');
  const earlier = reading(2, false);
  assert.strictEqual(hold.shown(1, earlier), earlier, 'a reading before the voiced one is not held');
  hold.clear();
  const after = reading(11, false);
  assert.strictEqual(hold.shown(1, after), after, 'cleared');
}
