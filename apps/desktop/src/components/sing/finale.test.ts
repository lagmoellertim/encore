import assert from 'node:assert';
import { crossedFinale, lastNoteEnd, sparkleAlpha, spawnFinale, stepSparkles } from './finale.ts';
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
const lanes = [
  { x: 0, y: 100, w: 1920, h: 300, nowX: 400 },
  { x: 0, y: 500, w: 1920, h: 300, nowX: 400 },
];
const sparkles = spawnFinale(lanes, { width: 1920, height: 1080 }, ['#4C7DFF'], rand);

// A burst from each lane's now-line, plus the stage's twinkles.
assert.strictEqual(sparkles.length, 2 * 34 + 42);
assert.ok(sparkles.slice(0, 34).every((s) => s.x === 400 && s.y > 100 && s.y < 400));
assert.ok(sparkles.every((s) => s.life === s.span && s.size > 0));

// Stepping: they move and age, and after 3 s every one is spent.
const later = stepSparkles(sparkles, 0.2);
assert.ok(later.length > 0 && later.length <= sparkles.length);
let all = sparkles;
for (let i = 0; i < 60; i++) all = stepSparkles(all, 0.05);
assert.strictEqual(all.length, 0);

// Brightness stays within 0 to 1, and a sparkle still waiting to show is dark.
for (const s of later) {
  const a = sparkleAlpha(s, 1.3);
  assert.ok(a >= 0 && a <= 1);
}
assert.strictEqual(sparkleAlpha({ ...sparkles[0], delay: 0.1 }, 0), 0);
