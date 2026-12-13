import {
  COLUMNS,
  gridLabel,
  raceOrder,
  sampleSeries,
  scaleTop,
  smoothPath,
  spread,
  springStep,
  valueAt,
} from './scoreChartMath.ts';

/** Unit check for the Results chart's math: sampling the score through the song, the smooth line and the labels. */

function assert(ok: boolean, message: string) {
  if (!ok) throw new Error(message);
}

// Sampling: 0 before the first change, holds between changes, ends on the final score, never falls.
{
  const v = sampleSeries(
    [
      [1000, 500],
      [5000, 2000],
      [9000, 4000],
    ],
    10_000,
    4200
  );
  assert(v.length === COLUMNS + 1, `expected ${COLUMNS + 1} samples, got ${v.length}`);
  assert(v[0] === 0, `starts at 0, got ${v[0]}`);
  assert(v[Math.round(COLUMNS * 0.3)] === 500, `holds 500 at 30%, got ${v[Math.round(COLUMNS * 0.3)]}`);
  assert(v[Math.round(COLUMNS * 0.6)] === 2000, `holds 2000 at 60%, got ${v[Math.round(COLUMNS * 0.6)]}`);
  assert(v[COLUMNS] === 4200, `ends on the final score, got ${v[COLUMNS]}`);
  for (let i = 1; i < v.length; i++) assert(v[i] >= v[i - 1], `never falls: ${v[i - 1]} then ${v[i]} at ${i}`);
}

// No events (a singer who scored nothing until the end): a flat line that rises to the final score at the end.
{
  const v = sampleSeries([], 10_000, 0);
  assert(
    v.every((x) => x === 0),
    'no events and a final of 0 is flat at 0'
  );
}

// The smooth line never leaves the band of its points (no overshoot above the top or below the bottom).
{
  const xs = [0, 10, 20, 30, 40];
  const ys = [100, 100, 40, 40, 0];
  const d = smoothPath(xs, ys);
  const nums = d.match(/-?\d+(\.\d+)?/g)!.map(Number);
  const yVals = nums.filter((_, i) => i % 2 === 1);
  assert(Math.max(...yVals) <= 100.05 && Math.min(...yVals) >= -0.05, `line stays within 0..100: ${d}`);
}

// Labels: kept apart by the gap, in their order, inside the bounds.
{
  const out = spread([50, 52, 51, 200], 26, 0, 300);
  const order = [0, 2, 1, 3].map((i) => out[i]);
  for (let i = 1; i < order.length; i++) assert(order[i] - order[i - 1] >= 25.99, `labels apart: ${out.join(', ')}`);
  const top = spread([290, 295], 26, 0, 300);
  assert(Math.max(...top) <= 300, `labels stay inside the bottom: ${top.join(', ')}`);
}

// Never above the final score: a line whose events ran past it climbs to it and stays.
{
  const v = sampleSeries(
    [
      [1000, 3000],
      [2000, 9000],
    ],
    10_000,
    4000
  );
  assert(Math.max(...v) === 4000 && v[COLUMNS] === 4000, `capped at the final score: max ${Math.max(...v)}`);
}

// The scale: the best score fills most of the height; 10,000 at most.
{
  assert(scaleTop(909) === 1000, `909 → 1000, got ${scaleTop(909)}`);
  assert(scaleTop(4800) === 6000, `4800 → 6000, got ${scaleTop(4800)}`);
  assert(scaleTop(10000) === 10000, `10000 → 10000, got ${scaleTop(10000)}`);
  assert(gridLabel(2500) === '2.5k' && gridLabel(750) === '750' && gridLabel(0) === '0', 'grid labels');
}

// The race order: a clear lead overtakes; a near-tie keeps the order it had.
{
  const v: Record<number, number> = { 1: 1000, 2: 1100, 3: 300 };
  const clear = raceOrder([1, 2, 3], [1, 2, 3], (k) => v[k], 50);
  assert(clear.join() === '2,1,3', `a lead of 100 over a margin of 50 overtakes: ${clear.join()}`);
  const close = raceOrder([1, 2, 3], [1, 2, 3], (k) => v[k], 150);
  assert(close.join() === '1,2,3', `a lead of 100 under a margin of 150 holds: ${close.join()}`);
  const far = raceOrder([3, 1, 2], [1, 2, 3], (k) => v[k], 50);
  assert(far.join() === '2,1,3', `a row can climb more than one place: ${far.join()}`);
  const joined = raceOrder([1], [1, 2], (k) => v[k], 50);
  assert(joined.join() === '2,1', `a new key joins and is placed: ${joined.join()}`);
}

// The value on the sweep: the line's samples, between two of them on a straight line.
{
  const vals = Array.from({ length: COLUMNS + 1 }, (_, i) => i * 10);
  assert(valueAt(vals, 0) === 0 && valueAt(vals, 1) === COLUMNS * 10, 'ends of the sweep');
  assert(Math.abs(valueAt(vals, 0.5) - (COLUMNS / 2) * 10) < 1e-9, 'middle of the sweep');
}

// Labels: one held at the top edge pushes the next one down instead of landing on it.
{
  const ys = spread([10, 20, 100], 30, 15, 200);
  assert(ys[0] === 15 && ys[1] === 45 && ys[2] === 100, `spread at the top edge: ${ys.join(',')}`);
}

// The pill spring: settles on its target within a fifth of a second, overshooting only a little.
{
  let s = { x: 0, v: 0 };
  let peak = 0;
  for (let t = 0; t < 0.2; t += 1 / 60) {
    s = springStep(s.x, s.v, 100, 1 / 60);
    peak = Math.max(peak, s.x);
  }
  assert(Math.abs(s.x - 100) < 3, `settles near the target: ${s.x.toFixed(1)}`);
  assert(peak < 112, `overshoots a little: ${peak.toFixed(1)}`);
}
