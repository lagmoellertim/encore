import assert from 'node:assert';
import { PitchTrail, TRAIL_SECONDS, traceSmooth, withAlpha } from './pitchTrail.ts';

// Readings every 10.7 ms of song time, delivered in uneven batches (0–16 ms late, sometimes
// two at once) and drawn at 120 Hz: the trail must keep one point per reading, evenly spaced,
// with no repeated values. The old trail stamped points at draw time, which made steps.
{
  const trail = new PitchTrail();
  const hop = 10.7;
  const songStart = 20_000;
  const drawLead = 0.05; // drawing clock runs 50 ms ahead of the readings' clock
  let next = 0;
  for (let drawMs = 0; drawMs <= 1000; drawMs += 1000 / 120) {
    const batch = [];
    // Arrival delay jitters between 0 and 16 ms.
    while (next * hop + 8 + 8 * Math.sin(next * 1.7) <= drawMs) {
      batch.push({ song_ms: songStart + next * hop, is_voicing: true, display_pitch: 60 + Math.sin(next / 5) });
      next++;
    }
    trail.add(batch, (songStart + drawMs) / 1000 + drawLead);
  }
  const [run, ...rest] = trail.runs();
  assert.strictEqual(rest.length, 0, 'one unbroken run');
  assert.ok(run.length >= Math.floor((TRAIL_SECONDS * 1000) / hop) - 2, `keeps every reading (${run.length})`);
  const gaps = run.slice(1).map((p, i) => (p.t - run[i].t) * 1000);
  // Within 1.5 ms, about 0.3 px at the highway's 220 px/s. The old trail's spacing followed
  // arrival jitter: 0 to 16 ms (up to 3.5 px).
  for (const g of gaps) assert.ok(Math.abs(g - hop) < 1.5, `points evenly spaced, got ${g.toFixed(2)} ms`);
  const repeats = run.slice(1).filter((p, i) => p.p === run[i].p).length;
  assert.strictEqual(repeats, 0, 'no reading added twice');
  // The newest point sits close to the drawing clock (within the arrival jitter).
  const head = run[run.length - 1].t;
  const now = (songStart + 1000) / 1000 + drawLead;
  assert.ok(now - head >= 0 && now - head < 0.03, `head ${((now - head) * 1000).toFixed(1)} ms behind`);
}

// Readings drained late — a 2 s backlog at song start, then a window that only draws every
// 0.5 s (hidden) — must never land ahead of the drawing clock, and stay evenly spaced.
{
  const trail = new PitchTrail();
  const hop = 10.7;
  const r = (i: number) => ({ song_ms: i * hop, is_voicing: true, display_pitch: 60 + (i % 7) });
  const backlog = Array.from({ length: 187 }, (_, i) => r(i)); // ~2 s of readings
  let now = 2.0 + 0.01;
  trail.add(backlog, now);
  let next = 187;
  for (let drawMs = 0; drawMs <= 3000; drawMs += 500) {
    now = 2.0 + drawMs / 1000 + 0.01;
    const batch = [];
    while (next * hop <= now * 1000 - 5) batch.push(r(next++));
    trail.add(batch, now);
    const pts = trail.runs().flat();
    assert.ok(
      pts.every((p) => p.t <= now + 1e-9),
      'no point ahead of the drawing clock'
    );
  }
  const run = trail.runs()[0];
  const gaps = run.slice(1).map((p, i) => (p.t - run[i].t) * 1000);
  for (const g of gaps) assert.ok(Math.abs(g - hop) < 1.5, `late batches stay evenly spaced, got ${g.toFixed(2)} ms`);
  assert.ok(now - run[run.length - 1].t < 0.03, 'newest point next to the marker');
}

// Silence longer than the gap limit splits the line; the same reading twice is ignored.
{
  const trail = new PitchTrail();
  const r = (ms: number, voiced = true) => ({ song_ms: ms, is_voicing: voiced, display_pitch: 62 });
  trail.add([r(0), r(10), r(10), r(20)], 0.03);
  trail.add([r(30, false), r(150, false), r(200), r(210)], 0.22);
  const runs = trail.runs();
  assert.strictEqual(runs.length, 2, 'unvoiced stretch breaks the line');
  assert.deepStrictEqual(
    runs.map((x) => x.length),
    [3, 2]
  );
}

// Points older than the trail length are dropped; clear() forgets everything.
{
  const trail = new PitchTrail();
  for (let ms = 0; ms <= 2000; ms += 10) trail.add([{ song_ms: ms, is_voicing: true, display_pitch: 60 }], ms / 1000);
  const pts = trail.runs().flat();
  assert.ok(pts[0].t >= 2 - TRAIL_SECONDS - 1e-9, 'old points trimmed');
  trail.clear();
  assert.strictEqual(trail.runs().length, 0);
}

// Colours and path tracing.
assert.strictEqual(withAlpha('#35D0F5', 0.5), 'rgba(53,208,245,0.5)');
assert.strictEqual(withAlpha('#fff', 0), 'rgba(255,255,255,0)');
assert.strictEqual(withAlpha('rgb(1,2,3)', 0.5), 'rgb(1,2,3)');
{
  const calls: string[] = [];
  const ctx = {
    moveTo: () => calls.push('M'),
    lineTo: () => calls.push('L'),
    quadraticCurveTo: () => calls.push('Q'),
  };
  traceSmooth(ctx, [
    { x: 0, y: 0 },
    { x: 1, y: 1 },
    { x: 2, y: 0 },
    { x: 3, y: 1 },
  ]);
  assert.deepStrictEqual(calls, ['M', 'Q', 'Q', 'L'], 'one path: move, curves through midpoints, line to the end');
}

console.log('pitchTrail tests passed');
