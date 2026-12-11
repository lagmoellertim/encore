import { useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { cx, micColor } from '../../design-system/encore';
import type { MicColor } from '../viewTypes';
import { COLUMNS, gridLabel, sampleSeries, scaleTop, smoothPath, spread, valueAt } from './scoreChartMath';

/*
 * Results' score chart: each singer's score through the song, one line in the mic's colour. A sweep runs from the
 * song's start to its end and the lines grow behind it, each with a glowing head that carries its score up, so the
 * points climb the way they did while singing; at the end the heads settle on the final scores. `still` (Reduce
 * motion, a canvas frame) draws the end state.
 */

const PAD = { left: 64, right: 190, top: 18, bottom: 34 };
const LABEL_GAP = 26;
/** The fade under each line: how deep it reaches (px), in how many strips, and how strong it starts. */
const FADE_DEPTH = 90;
const FADE_STRIPS = 14;
const FADE_TOP = 0.34;
const time = (ms: number) => {
  const s = Math.max(0, Math.round(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
};
const thousands = (n: number) => Math.round(n).toLocaleString('en-US');

export interface ChartSeries {
  key: number;
  color: MicColor;
  name: string;
  /** The final score (the row's), which the line ends on. */
  final: number;
  /** [song ms, score] at each change, in song order. */
  points: Array<[number, number]>;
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
  const uid = useId().replace(/:/g, '');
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

  const samples = useMemo(() => series.map((s) => sampleSeries(s.points, durationMs, s.final)), [series, durationMs]);
  // The scale follows the best score, so the climb fills the chart; four grid steps.
  const yMax = scaleTop(Math.max(...series.map((s) => s.final), 0));
  const grid = [0, 1, 2, 3, 4].map((i) => (yMax * i) / 4);

  const { w, h } = size;
  const plotW = Math.max(0, w - PAD.left - PAD.right);
  const plotH = Math.max(0, h - PAD.top - PAD.bottom);
  const Y = (v: number) => PAD.top + plotH - (Math.min(v, yMax) / yMax) * plotH;
  const xs = useMemo(() => Array.from({ length: COLUMNS + 1 }, (_, i) => i), []);

  const paths = useMemo(() => {
    if (plotW <= 0 || plotH <= 0) return [];
    const px = (i: number) => PAD.left + (i / COLUMNS) * plotW;
    const py = (v: number) => PAD.top + plotH - (Math.min(v, yMax) / yMax) * plotH;
    const base = PAD.top + plotH;
    return samples.map((vals) => {
      const ys = vals.map(py);
      // The fade under the line: thin strips that follow it down, each a little fainter, so the colour stays close
      // to the line instead of filling down to the bottom.
      const strips = Array.from({ length: FADE_STRIPS }, (_, k) => {
        const from = (k / FADE_STRIPS) * FADE_DEPTH;
        const to = ((k + 1) / FADE_STRIPS) * FADE_DEPTH;
        const edge = (off: number) => xs.map((i) => `${px(i).toFixed(1)},${Math.min(base, ys[i] + off).toFixed(1)}`);
        const d = `M${edge(from).join('L')}L${edge(to).reverse().join('L')}Z`;
        return { d, opacity: FADE_TOP * Math.pow(1 - k / FADE_STRIPS, 1.6) };
      });
      return { line: smoothPath(xs.map(px), ys), strips };
    });
  }, [samples, xs, plotW, plotH, yMax]);

  // Each head: where the sweep is, on its line, with the score there.
  const heads = samples.map((vals) => {
    const v = valueAt(vals, p);
    return { v, y: Y(v) };
  });
  const labelYs = spread(
    heads.map((hd) => hd.y),
    LABEL_GAP,
    PAD.top + 8,
    PAD.top + plotH
  );
  const headX = PAD.left + p * plotW;
  const done = p >= 1;

  const summary = series.map((s) => `${s.name} ${thousands(s.final)}`).join(', ');

  return (
    <div
      ref={box}
      className={cx('encr-chart', done && 'is-done', still && 'is-still')}
      role="img"
      aria-label={`Score through the song: ${summary}`}
    >
      {w > 0 && h > 0 ? (
        <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} aria-hidden="true">
          <defs>
            <clipPath id={`${uid}-sweep`}>
              <rect x={0} y={0} width={Math.max(0, headX)} height={h} />
            </clipPath>
            <linearGradient id={`${uid}-beam`} x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor="#f4efe6" stopOpacity={0} />
              <stop offset="100%" stopColor="#f4efe6" stopOpacity={0.14} />
            </linearGradient>
          </defs>

          {grid.map((g) => (
            <g key={g} className="encr-chart-grid">
              <line x1={PAD.left} x2={PAD.left + plotW} y1={Y(g)} y2={Y(g)} />
              <text x={PAD.left - 14} y={Y(g)} textAnchor="end" dominantBaseline="middle">
                {gridLabel(g)}
              </text>
            </g>
          ))}
          <text className="encr-chart-time" x={PAD.left} y={h - 8}>
            {time(0)}
          </text>
          <text className="encr-chart-time" x={PAD.left + plotW} y={h - 8} textAnchor="end">
            {time(durationMs)}
          </text>

          {/* The sweep's trail: a soft light behind the heads while they climb */}
          {!done ? (
            <rect
              className="encr-chart-beam"
              x={Math.max(PAD.left, headX - 90)}
              y={PAD.top}
              width={Math.max(0, Math.min(90, headX - PAD.left))}
              height={plotH}
              fill={`url(#${uid}-beam)`}
            />
          ) : null}

          <g clipPath={`url(#${uid}-sweep)`}>
            {/* A soft fade just under each line */}
            {paths.map((pp, k) => (
              <g key={`a${series[k].key}`} fill={micColor(series[k].color)}>
                {pp.strips.map((st, j) => (
                  <path key={j} d={st.d} fillOpacity={st.opacity} />
                ))}
              </g>
            ))}
            {/* The lines on top, each with a dark edge so it stays apart from the areas around it */}
            {paths.map((pp, k) => (
              <path key={`e${series[k].key}`} className="encr-chart-edge" d={pp.line} />
            ))}
            {paths.map((pp, k) => (
              <path
                key={`l${series[k].key}`}
                className="encr-chart-line"
                d={pp.line}
                style={{ '--c': micColor(series[k].color) } as CSSProperties}
              />
            ))}
          </g>

          {p > 0 && !done ? (
            <line className="encr-chart-playhead" x1={headX} x2={headX} y1={PAD.top} y2={PAD.top + plotH} />
          ) : null}

          {series.map((s, k) => (
            <g key={`h${s.key}`} style={{ '--c': micColor(s.color) } as CSSProperties}>
              {p > 0 ? (
                <>
                  <circle className="encr-chart-halo" cx={headX} cy={heads[k].y} r={14} />
                  <circle className="encr-chart-head" cx={headX} cy={heads[k].y} r={7} />
                  <text className="encr-chart-score" x={headX + 18} y={labelYs[k]} dominantBaseline="middle">
                    {thousands(done ? s.final : heads[k].v)}
                    {done ? (
                      <tspan className="encr-chart-name">
                        {' '}
                        {s.name.length > 11 ? `${s.name.slice(0, 10)}…` : s.name}
                      </tspan>
                    ) : null}
                  </text>
                </>
              ) : null}
            </g>
          ))}
        </svg>
      ) : null}
    </div>
  );
}
