import assert from 'node:assert';
import { PlaybackClock } from './playbackClock.ts';

// Ticks every 40 ms with ±8 ms jitter and audio-buffer rounding, drawn at 120 Hz: the drawn
// position must move every frame, never backwards, and stay within a few ms of real time.
const clock = new PlaybackClock();
clock.sync(10_000, true, 0);
let last = -Infinity;
let maxErr = 0;
let nextTick = 40;
for (let t = 0; t <= 5000; t += 1000 / 120) {
  while (t >= nextTick) {
    const jitter = Math.sin(nextTick) * 8;
    const reported = Math.floor((10_000 + nextTick + jitter) / 10) * 10;
    clock.sync(reported, true, nextTick);
    nextTick += 40;
  }
  const p = clock.now(t);
  if (t > 0) assert.ok(p > last, `position must advance every frame at t=${t}: ${p} <= ${last}`);
  last = p;
  maxErr = Math.max(maxErr, Math.abs(p - (10_000 + t)));
}
assert.ok(maxErr < 25, `drawn position drifted ${maxErr.toFixed(1)} ms from real time`);

// A seek is taken at once, in either direction.
clock.sync(2_000, true, 5040);
assert.strictEqual(Math.round(clock.now(5040)), 2_000);

// Paused: the position holds.
clock.sync(3_000, false, 6000);
assert.strictEqual(clock.now(6500), 3_000);
assert.strictEqual(clock.now(7000), 3_000);

console.log(`✓ PlaybackClock: smooth at 120 Hz (max error ${maxErr.toFixed(1)} ms), jumps on seek, holds when paused`);
