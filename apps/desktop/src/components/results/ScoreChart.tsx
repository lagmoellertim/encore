import { useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { cx, micColor } from '../../design-system/encore';
import type { MicColor } from '../viewTypes';
import { COLUMNS, gridLabel, sampleSeries, scaleTop, smoothPath, spread, springStep, valueAt } from './scoreChartMath';

/*
 * Results' score chart, in Encore's flat look: the rows' raised card, solid rules, and each singer in their mic's
 * colour as a solid shape, never a glow or a gradient. A sweep runs from the song's start to its end and the lines
 * grow behind it, so the points climb the way they did while singing; an ivory pill on the time line says where the
 * sweep is. `still` (Reduce motion, a canvas frame) draws the end state.
 *
 * One line per singer, their score through the song, each ending in a mic-coloured disc. Beside the heads the
 * scores stand in pills of the mic's colour (ink figures, as on the rows' fill), stacked by place: whoever has the
 * most points at the sweep is on top. The leader's line comes forward (on top, thicker, the others step back) and
 * their pill wears an ivory ring. When a singer passes another, their pills trade places on a quick spring, the one
 * moving up stepping out to the right as it passes, like an overtaking car.
 */

export interface ChartSeries {
  key: number;
  color: MicColor;
  name: string;
  /** The final score (the row's), which the line ends on. */
  final: number;
  /** [song ms, score] at each change, in song order. */
  points: Array<[number, number]>;
}

const time = (ms: number) => {
  const s = Math.max(0, Math.round(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
};
const thousands = (n: number) => Math.round(n).toLocaleString('en-US');
/** A pill's width for its text: the score's figures at 20 px (tabular, about 12.5 px each) plus padding. */
const pillW = (text: string) => 24 + text.length * 12.5;

/** The time line under the plot: the minutes, and while the sweep runs, an ivory pill where it is. */
function TimeAxis({
  x0,
  w,
  y,
  durationMs,
  p,
  running,
}: {
  x0: number;
  w: number;
  y: number;
  durationMs: number;
  p: number;
  running: boolean;
}) {
  const minutes = Math.floor(durationMs / 60000);
  const ticks = Array.from({ length: minutes + 1 }, (_, m) => m * 60000).filter((t) => t < durationMs - 20000);
  const at = x0 + p * w;
  return (
    <g className="encr-chart-axis">
      {ticks.map((t) => {
        const x = x0 + (t / durationMs) * w;
        // A minute under the moving pill gives way to it.
        const hidden = running && Math.abs(x - at) < 44;
        return (
          <text key={t} x={x} y={y} textAnchor={t === 0 ? 'start' : 'middle'} opacity={hidden ? 0 : 1}>
            {time(t)}
          </text>
        );
      })}
      <text x={x0 + w} y={y} textAnchor="end" opacity={running && Math.abs(x0 + w - at) < 60 ? 0 : 1}>
        {time(durationMs)}
      </text>
      {running ? (
        <g className="encr-chart-now" transform={`translate(${at.toFixed(1)} ${y})`}>
          <rect x={-30} y={-15} width={60} height={26} rx={13} />
          <text x={0} y={-2} textAnchor="middle" dominantBaseline="middle">
            {time(p * durationMs)}
          </text>
        </g>
      ) : null}
    </g>
  );
}

function useSize() {
  const box = useRef<HTMLDivElement | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const measure = () => setSize({ w: el.clientWidth, h: el.clientHeight });
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [box, size] as const;
}

export function ScoreChart({
  series,
  durationMs,
  p,
  still,
}: {
  series: ChartSeries[];
  durationMs: number;
  /** The sweep, 0 at the song's start to 1 at its end: Results runs it, so the rows count with the chart. */
  p: number;
  still: boolean;
}) {
  const [box, { w, h }] = useSize();
  const samples = useMemo(() => series.map((s) => sampleSeries(s.points, durationMs, s.final)), [series, durationMs]);
  const summary = series.map((s) => `${s.name} ${thousands(s.final)}`).join(', ');
  const done = p >= 1;
  return (
    <div
      ref={box}
      className={cx('encr-chart', done && 'is-done', still && 'is-still')}
      role="img"
      aria-label={`Score through the song: ${summary}`}
    >
      {w > 0 && h > 0 ? (
        <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} aria-hidden="true">
          <Plot series={series} samples={samples} durationMs={durationMs} p={p} w={w} h={h} still={still} />
        </svg>
      ) : null}
    </div>
  );
}

const PILL_H = 30;
const PAD = { left: 28, right: 140, top: 34, bottom: 48 };
/** Places hold in mic order until the leader has this share of the scale, so the start doesn't flicker. */
const HOLD_SHARE = 0.03;
/** How far (px) a pill on its way up steps out to the right while it passes. */
const SIDESTEP = 14;

function ScorePill({ text, lead, settle }: { text: string; lead: boolean; settle: boolean }) {
  const pw = pillW(text);
  return (
    <g className={cx('encr-chart-pill', lead && 'is-lead', settle && 'encr-chart-settle')}>
      <rect x={0} y={-PILL_H / 2} width={pw} height={PILL_H} rx={PILL_H / 2} />
      <text x={pw / 2} y={1} textAnchor="middle" dominantBaseline="middle">
        {text}
      </text>
    </g>
  );
}

function Plot({
  series,
  samples,
  durationMs,
  p,
  w,
  h,
  still,
}: {
  series: ChartSeries[];
  samples: number[][];
  durationMs: number;
  p: number;
  w: number;
  h: number;
  /** No motion: the pills sit in their places without springing. */
  still: boolean;
}) {
  const clip = `${useId().replace(/:/g, '')}-sweep`;
  const plotW = Math.max(0, w - PAD.left - PAD.right);
  const plotH = Math.max(0, h - PAD.top - PAD.bottom);
  const base = PAD.top + plotH;
  const done = p >= 1;
  const top = scaleTop(Math.max(...series.map((s) => s.final), 0));
  const Y = (v: number) => base - (Math.min(v, top) / top) * plotH;
  const grid = [1, 2, 3, 4].map((i) => (top * i) / 4);
  const values = series.map((s, k) => (done ? s.final : valueAt(samples[k], p)));

  // Places now, by the scores shown (ties keep series order), held in mic order until somebody is really ahead.
  const settled = Math.max(...values) > top * HOLD_SHARE;
  const place = settled
    ? values.map((v, k) => values.filter((u, j) => u > v || (u === v && j < k)).length)
    : values.map((_, k) => k);
  const leader = settled ? place.indexOf(0) : -1;

  const paths = useMemo(() => {
    const xs = Array.from({ length: COLUMNS + 1 }, (_, i) => PAD.left + (i / COLUMNS) * plotW);
    return samples.map((v) => smoothPath(xs, v.map(Y)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [samples, plotW, plotH, top]);

  const headX = PAD.left + p * plotW;
  const headYs = values.map(Y);
  // Lines back to front: the leader last, on top.
  const order = series.map((_, k) => k).sort((a, b) => (a === leader ? 1 : b === leader ? -1 : values[a] - values[b]));

  // The pills' slots: beside the heads, kept apart, top to bottom; the n-th place takes the n-th slot.
  const slots = spread(headYs, PILL_H + 4, PAD.top + PILL_H / 2, base - PILL_H / 2).sort((a, b) => a - b);
  // Each pill rides a spring to its slot, stepped on every render (the race renders every frame), so it keeps up
  // with the heads and a pass settles in about 150 ms. A pill on its way up steps out to the right while it passes
  // and draws on top. A long gap between renders (held, scrubbed, the end) just puts it in its slot.
  const springs = useRef(new Map<number, { x: number; v: number }>());
  const lastRender = useRef(0);
  const now = performance.now();
  const dt = (now - lastRender.current) / 1000;
  lastRender.current = now;
  const pillYs = series.map((s, k) => {
    const target = slots[place[k]] ?? 0;
    const st = springs.current.get(s.key);
    const next = !st || still || done || dt <= 0 || dt > 0.1 ? { x: target, v: 0 } : springStep(st.x, st.v, target, dt);
    springs.current.set(s.key, next);
    return next.x;
  });
  const sidestep = pillYs.map((y, k) => {
    const up = y - (slots[place[k]] ?? 0);
    return up > 0.5 ? Math.min(SIDESTEP, up * 0.6) : 0;
  });
  const pillOrder = [...order].sort((a, b) => sidestep[a] - sidestep[b]);
  const pillX = headX + 20;

  return (
    <>
      <defs>
        <clipPath id={clip}>
          <rect x={0} y={0} width={Math.max(0, headX)} height={h} />
        </clipPath>
      </defs>
      <line className="encr-chart-base" x1={PAD.left} x2={PAD.left + plotW} y1={base} y2={base} />
      {grid.map((g) => (
        <g key={g} className="encr-chart-grid">
          <line x1={PAD.left} x2={PAD.left + plotW} y1={Y(g)} y2={Y(g)} />
          <text x={PAD.left + 2} y={Y(g) - 12}>
            {gridLabel(g)}
          </text>
        </g>
      ))}
      <TimeAxis x0={PAD.left} w={plotW} y={h - 16} durationMs={durationMs} p={p} running={p > 0 && !done} />
      {p > 0 && !done ? (
        <line className="encr-chart-playhead" x1={headX} x2={headX} y1={PAD.top - 8} y2={base} />
      ) : null}

      <g clipPath={`url(#${clip})`}>
        {order.map((k) => (
          <g
            key={series[k].key}
            className={cx('encr-chart-run', leader >= 0 && (k === leader ? 'is-lead' : 'is-behind'))}
            style={{ '--c': micColor(series[k].color) } as CSSProperties}
          >
            <path className="encr-chart-cut" d={paths[k]} />
            <path className="encr-chart-line" d={paths[k]} />
          </g>
        ))}
      </g>

      {p > 0
        ? pillOrder.map((k) => {
            const s = series[k];
            const lead = k === leader;
            return (
              <g key={s.key} style={{ '--c': micColor(s.color) } as CSSProperties}>
                <circle
                  className={cx('encr-chart-head', lead && 'is-lead')}
                  cx={headX}
                  cy={headYs[k]}
                  r={lead ? 10 : 8}
                />
                <g transform={`translate(${(pillX + sidestep[k]).toFixed(1)} ${pillYs[k].toFixed(1)})`}>
                  <ScorePill text={thousands(values[k])} lead={lead} settle={done} />
                </g>
              </g>
            );
          })
        : null}
    </>
  );
}
