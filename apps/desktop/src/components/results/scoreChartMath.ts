/* The Results chart's math, apart from the drawing so it can be checked on its own (scoreChart.test.ts). */

/** The steps the song is sampled in; the line runs through COLUMNS + 1 points. */
export const COLUMNS = 140;

/** The score at each of COLUMNS + 1 even steps through the song: it holds its last value between changes. */
export function sampleSeries(points: Array<[number, number]>, durationMs: number, final: number): number[] {
  const out: number[] = [];
  let k = 0;
  let v = 0;
  for (let i = 0; i <= COLUMNS; i++) {
    const t = (i / COLUMNS) * durationMs;
    while (k < points.length && points[k][0] <= t) v = points[k++][1];
    // Never above the final score: the line climbs to it and stays.
    out.push(Math.min(final, Math.max(0, v)));
  }
  // The line ends on the row's score (the last event can come a moment before the song's end).
  out[COLUMNS] = final;
  for (let i = 1; i <= COLUMNS; i++) out[i] = Math.max(out[i], Math.min(out[i - 1], final));
  return smooth(out);
}

/**
 * The solid areas under the lines, stacked: at every moment each singer's colour fills from their line down to the
 * next lower singer's line (or the bottom), so every singer shows as their own band and the bands swap where the
 * lines cross. Per series, the runs of columns that share the same singer below, each as [from, to, below]
 * (below: a series index, or -1 for the bottom). Ties go to the lower index being below.
 */
export function bandRuns(series: number[][]): Array<Array<[number, number, number]>> {
  const n = series.length ? series[0].length - 1 : 0;
  return series.map((own, s) => {
    const runs: Array<[number, number, number]> = [];
    for (let i = 0; i < n; i++) {
      const mid = (own[i] + own[i + 1]) / 2;
      let below = -1;
      let at = -Infinity;
      series.forEach((other, o) => {
        if (o === s) return;
        const v = (other[i] + other[i + 1]) / 2;
        const under = v < mid || (v === mid && o < s);
        if (under && v > at) {
          at = v;
          below = o;
        }
      });
      const last = runs[runs.length - 1];
      if (last && last[2] === below && last[1] === i) last[1] = i + 1;
      else runs.push([i, i + 1, below]);
    }
    return runs;
  });
}

/** How many samples on each side `smooth` averages over: about 3% of the song. */
const SMOOTH = 4;

/**
 * The score rises in steps (a line scores at its end) and would make the bars jump: an average over the samples
 * around each one turns the steps into a climb. The window narrows to nothing at both ends, so the line still
 * starts where it started and ends on the final score, and it never falls.
 */
export function smooth(vals: number[]): number[] {
  const n = vals.length - 1;
  const out = vals.map((_, i) => {
    const r = Math.min(SMOOTH, i, n - i);
    let sum = 0;
    for (let k = i - r; k <= i + r; k++) sum += vals[k];
    return sum / (2 * r + 1);
  });
  for (let i = 1; i <= n; i++) out[i] = Math.max(out[i], out[i - 1]);
  return out;
}

/** The score at sweep position p (0 at the song's start, 1 at its end), between two samples on a straight line. */
export function valueAt(vals: number[], p: number): number {
  const at = Math.min(1, Math.max(0, p)) * COLUMNS;
  const i = Math.floor(at);
  const a = vals[Math.min(COLUMNS, i)] ?? 0;
  const b = vals[Math.min(COLUMNS, i + 1)] ?? a;
  return a + (b - a) * (at - i);
}

/** The sweep's pace: slow off the start, quick through the middle, settling into the end. */
export const easeInOut = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);

/**
 * The race order on Results: a row moves up past the one above it only when it leads by more than `margin`, so two
 * singers neck and neck don't swap back and forth. Keys missing from `prev` join at the end; gone keys drop out.
 */
export function raceOrder(prev: number[], keys: number[], value: (key: number) => number, margin: number): number[] {
  const order = [...prev.filter((k) => keys.includes(k)), ...keys.filter((k) => !prev.includes(k))];
  for (let moved = true; moved;) {
    moved = false;
    for (let i = 0; i < order.length - 1; i++) {
      if (value(order[i + 1]) > value(order[i]) + margin) {
        [order[i], order[i + 1]] = [order[i + 1], order[i]];
        moved = true;
      }
    }
  }
  return order;
}

/** The chart's top: the first round step over the best score (with a little headroom), so the best line fills most
 *  of the height whether it ends at 900 or 9,000; 10,000 at most. */
export function scaleTop(best: number): number {
  const steps = [1000, 2000, 3000, 4000, 5000, 6000, 8000, 10000];
  return steps.find((s) => s >= best * 1.06) ?? 10000;
}

/** A grid line's label: 2,500 is "2.5k", 750 is "750". */
export const gridLabel = (v: number) => (v === 0 ? '0' : v >= 1000 ? `${+(v / 1000).toFixed(2)}k` : `${v}`);

/** A smooth path through the points that never overshoots them (monotone cubic, Fritsch–Carlson). */
export function smoothPath(xs: number[], ys: number[]): string {
  const n = xs.length;
  if (n < 2) return '';
  const d: number[] = [];
  const m: number[] = [];
  for (let i = 0; i < n - 1; i++) d.push((ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i] || 1));
  m.push(d[0]);
  for (let i = 1; i < n - 1; i++) m.push(d[i - 1] * d[i] <= 0 ? 0 : (d[i - 1] + d[i]) / 2);
  m.push(d[n - 2]);
  for (let i = 0; i < n - 1; i++) {
    if (d[i] === 0) {
      m[i] = 0;
      m[i + 1] = 0;
      continue;
    }
    const a = m[i] / d[i];
    const b = m[i + 1] / d[i];
    const h = a * a + b * b;
    if (h > 9) {
      const t = 3 / Math.sqrt(h);
      m[i] = t * a * d[i];
      m[i + 1] = t * b * d[i];
    }
  }
  let p = `M${xs[0].toFixed(1)},${ys[0].toFixed(1)}`;
  for (let i = 0; i < n - 1; i++) {
    const dx = (xs[i + 1] - xs[i]) / 3;
    p += `C${(xs[i] + dx).toFixed(1)},${(ys[i] + m[i] * dx).toFixed(1)} ${(xs[i + 1] - dx).toFixed(1)},${(
      ys[i + 1] -
      m[i + 1] * dx
    ).toFixed(1)} ${xs[i + 1].toFixed(1)},${ys[i + 1].toFixed(1)}`;
  }
  return p;
}

/** Moves labels apart so no two are closer than `gap`, keeping their order and staying inside [lo, hi]. */
export function spread(ys: number[], gap: number, lo: number, hi: number): number[] {
  const order = ys.map((y, i) => ({ y, i })).sort((a, b) => a.y - b.y);
  for (let k = 1; k < order.length; k++) order[k].y = Math.max(order[k].y, order[k - 1].y + gap);
  const over = order.length ? order[order.length - 1].y - hi : 0;
  if (over > 0) for (const o of order) o.y -= over;
  for (let k = order.length - 2; k >= 0; k--) order[k].y = Math.min(order[k].y, order[k + 1].y - gap);
  const out = new Array<number>(ys.length);
  for (const o of order) out[o.i] = Math.max(lo, o.y);
  return out;
}
