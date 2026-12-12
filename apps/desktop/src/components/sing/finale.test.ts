import assert from 'node:assert';
import {
  BURST_PER_LANE,
  FINALE_SECONDS,
  TWINKLES,
  WAVE_PER_LANE,
  crossedFinale,
  lastNoteEnd,
  spawnFinale,
  GLOW_MS,
  finaleGlow,
} from './finale.ts';
import type { SingSong } from './singModel.ts';

const line = (start_ms: number, end_ms: number) => ({
  start_ms,
  end_ms,
  notes: [{ note_type: 'Regular' as const, pitch: 0, lyric: 'la', start_ms, duration_ms: end_ms - start_ms, end_ms }],
});
const song: SingSong = {
  total_duration_ms: 0,
  parts: [
    { name: 'P1', lines: [line(1000, 2000), line(5000, 9000)] },
    { name: 'P2', lines: [line(3000, 9500), { start_ms: 12_000, end_ms: 13_000, notes: [] }] },
  ],
};

// The last note across every part; a line without notes doesn't count.
assert.strictEqual(lastNoteEnd(song), 9500);
assert.strictEqual(lastNoteEnd({ total_duration_ms: 0, parts: [] }), null);

// Playing past the last note fires once; a seek past it, going back, or no notes don't.
assert.strictEqual(crossedFinale(9480, 9510, 9500), true);
assert.strictEqual(crossedFinale(9500, 9520, 9500), false); // already past
assert.strictEqual(crossedFinale(9400, 9499, 9500), false); // not yet
assert.strictEqual(crossedFinale(4000, 14_000, 9500), false); // a seek
assert.strictEqual(crossedFinale(9600, 9400, 9500), false); // backwards
assert.strictEqual(crossedFinale(9480, 9510, null), false);

// A fixed sequence instead of Math.random.
let seed = 1;
const rand = () => {
  seed = (seed * 16807) % 2147483647;
  return (seed - 1) / 2147483646;
};
const lane = (y: number) => ({ x: 0, y, w: 1920, h: 300, nowX: 400 });
const perLane = 1 + BURST_PER_LANE + WAVE_PER_LANE;

// Each lane: a flash and two rings of stars from its now-line; then the twinkles over the lanes.
const two = spawnFinale([lane(100), lane(500)], ['#4C7DFF'], rand);
assert.strictEqual(two.length, 2 * perLane + TWINKLES);
const first = two.slice(0, perLane);
assert.strictEqual(first[0].kind, 'flash');
assert.ok(first.every((s) => s.x === 400 && s.y === 250));
assert.ok(first.slice(1).every((s) => s.kind === 'fly' && Math.hypot(s.dx, s.dy) <= 330));
const twinkles = two.filter((s) => s.kind === 'twinkle');
assert.strictEqual(twinkles.length, TWINKLES);
assert.ok(twinkles.every((s) => s.y >= 100 && s.y <= 800 && s.dx === 0 && s.dy === 0));

// Everything is over by FINALE_SECONDS, when the sparkles are taken off the page.
assert.ok(two.every((s) => s.delay + s.duration <= FINALE_SECONDS && s.size > 0));

// Many lanes stay cheap: at most three lanes sparkle; no lanes, nothing at all.
assert.strictEqual(
  spawnFinale(
    [0, 1, 2, 3, 4].map((i) => lane(i * 100)),
    [],
    rand
  ).length,
  3 * perLane + TWINKLES
);
assert.strictEqual(spawnFinale([], [], rand).length, 0);

// The lane panel lights up with the finale: up fast, held, then eased back to its grey.
assert.strictEqual(finaleGlow(-1), 0);
assert.strictEqual(finaleGlow(0), 0);
assert.ok(finaleGlow(75) > 0.5 && finaleGlow(75) < 1);
assert.strictEqual(finaleGlow(150), 1);
assert.strictEqual(finaleGlow(499), 1);
assert.ok(finaleGlow(1000) > 0 && finaleGlow(1000) < 1);
assert.ok(finaleGlow(1200) < finaleGlow(1000));
assert.strictEqual(finaleGlow(GLOW_MS), 0);
assert.strictEqual(finaleGlow(NaN), 0);
